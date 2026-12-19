use super::*;
use serde::{Deserialize, Serialize};
use std::{fs, io, path::PathBuf};

pub const COLORS: [Color32; 3] = [
    Color32::from_rgb(255, 121, 63),
    Color32::from_rgb(34, 211, 238),
    Color32::from_rgb(167, 139, 250),
];
pub const NAMES: [&str; 3] = ["REFLEX", "FLOW", "SCOPE"];
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub mode: usize,
    pub strength: [u8; 3],
    pub reach: [u8; 3],
    pub smooth: [u8; 3],
    pub prediction: bool,
    pub light: bool,
    pub keys: [u8; 2],
}
impl Default for Config {
    fn default() -> Self {
        Self {
            mode: 1,
            strength: [36, 88, 75],
            reach: [5, 14, 6],
            smooth: [18, 62, 43],
            prediction: false,
            light: true,
            keys: [118, 7],
        }
    }
}
impl Config {
    pub fn options(self) -> i32 {
        (self.mode as i32 + 1)
            | ((self.strength[self.mode] as i32) << 8)
            | ((self.prediction as i32) << 16)
            | ((self.reach[self.mode] as i32) << 17)
            | ((self.smooth[self.mode] as i32) << 24)
    }
    pub fn conflicts(self, c: Settings) -> bool {
        self.keys.contains(&c.toggle) || self.keys.contains(&c.hotkey)
    }
    fn repair(&mut self, c: Settings) {
        for i in 0..2 {
            if [c.toggle, c.hotkey, self.keys[1 - i]].contains(&self.keys[i]) {
                self.keys[i] = (112..=122)
                    .find(|k| ![c.toggle, c.hotkey, self.keys[1 - i]].contains(k))
                    .unwrap();
            }
        }
    }
}
fn path() -> io::Result<PathBuf> {
    Ok(std::env::current_exe()?.with_file_name("Stabilization.json"))
}
fn read() -> io::Result<Config> {
    decode(&fs::read(path()?)?)
}
fn decode(bytes: &[u8]) -> io::Result<Config> {
    let c: Config = serde_json::from_slice(bytes)?;
    if c.mode >= 3
        || c.strength.iter().any(|&n| n > 100)
        || c.reach.iter().any(|&n| n == 0 || n > 100)
        || c.smooth.iter().any(|&n| n > 100)
        || !c.keys.into_iter().all(keys::valid)
    {
        return Err(io::Error::other("Invalid stabilization settings"));
    }
    Ok(c)
}
fn save(c: Config) -> io::Result<()> {
    save_at(c, path()?)
}
fn save_at(c: Config, p: PathBuf) -> io::Result<()> {
    let tmp = p.with_extension(format!("{}.tmp", std::process::id()));
    fs::write(&tmp, serde_json::to_vec_pretty(&c)?)?;
    fs::rename(tmp, p)
}
#[derive(Clone, Default, PartialEq)]
pub struct Control {
    pub cfg: Config,
    pub on: bool,
    pub note: String,
    pub epoch: u64,
}
impl Control {
    pub fn new(c: Settings) -> Self {
        let mut a = Self::default();
        if !cfg!(test) {
            match read() {
                Ok(v) => a.cfg = v,
                Err(e) if e.kind() == io::ErrorKind::NotFound => (),
                Err(e) => a.note = format!("Using defaults. {e}"),
            }
        }
        let before = a.cfg.keys;
        a.cfg.repair(c);
        if before != a.cfg.keys {
            a.note = "Binding conflict resolved. Check shortcuts.".into();
        }
        a
    }
    pub fn reset(&mut self, c: Settings) {
        self.on = false;
        self.cfg = Config::default();
        self.cfg.repair(c);
        self.note = "Defaults restored".into();
    }
    fn cycle(&mut self) {
        if !self.on {
            self.cfg.mode = 1;
            self.on = true;
        } else if self.cfg.mode == 0 {
            self.on = false;
        } else {
            self.cfg.mode = (self.cfg.mode + 1) % 3;
        }
    }
    pub fn request(&self) -> i32 {
        if self.on && self.cfg.strength[self.cfg.mode] > 0 {
            self.cfg.options()
        } else {
            0
        }
    }
}
extern "C" {
    fn ob_preview(opts: i32, data: *mut f32);
}
pub fn preview(c: Config) -> [f32; 384] {
    let mut a = [0.; 384];
    // C writes exactly 192 pairs, synchronously.
    unsafe { ob_preview(c.options(), a.as_mut_ptr()) };
    a
}
pub fn focused() -> bool {
    #[cfg(windows)]
    { unsafe { ob_focused() != 0 } }
    #[cfg(not(windows))]
    { true }
}
#[cfg(windows)]
extern "C" {
    fn ob_request(v: i32);
    fn ob_active() -> i32;
    fn ob_fault() -> i32;
    fn ob_focused() -> i32;
    fn ob_run();
    fn ob_icon(frame: i32);
}
#[cfg(windows)]
#[derive(Default)]

pub struct Service {
    thread: Option<thread::JoinHandle<()>>,
    previous: [Option<(u8, bool)>; 2],
    blocked: bool,
}
#[cfg(windows)]
impl Service {
    pub fn poll(&mut self, s: &mut State, stop: bool) {
        let a = &mut s.stab;
        if self.thread.is_none() && !self.blocked {
            self.thread = thread::Builder::new()
                .name("pointer".into())
                .spawn(|| unsafe { ob_run() })
                .ok();
            self.blocked = self.thread.is_none();
        }
        if self.thread.as_ref().is_some_and(|t| t.is_finished()) {
            self.blocked = true;
        }
        let failed = unsafe { ob_fault() != 0 };
        if stop || self.blocked || failed {
            a.on = false;
            self.previous = [None; 2];
            if failed || self.blocked {
                a.note = "Pointer unavailable. Check desktop access or restart.".into();
            }
            if stop {
                a.epoch = a.epoch.wrapping_add(1);
                s.capture = 0;
            }
        } else if s.booting || s.capture != 0 || s.page == 2 || s.probe.is_some() {
            self.previous = [None; 2];
        } else {
            for (i, key) in a.cfg.keys.into_iter().enumerate() {
                let down = platform::down(keys::vk(key));
                if self.previous[i] == Some((key, false)) && down {
                    if i == 0 {
                        a.on = !a.on;
                    } else {
                        a.cycle();
                    }
                    a.epoch = a.epoch.wrapping_add(1);
                }
                self.previous[i] = Some((key, down));
            }
        }
        unsafe { ob_request(a.request()) };
    }
}
#[cfg(windows)]
impl Drop for Service {
    fn drop(&mut self) {
        unsafe { ob_request(-1) };
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}
#[cfg(windows)]
#[derive(Default)]
pub struct Display {
    saved: Option<Config>,
    last: Option<(bool, usize, bool)>,
    edge: crate::left::Edge,
    anim: f32,
    stamp: Option<Instant>,
}
#[cfg(windows)]
impl Display {
    pub fn new(c: Config) -> Self {
        let mut display = Self::default();
        display.saved = Some(c);
        display.last = Some((false, c.mode, c.light));
        display
    }
    pub fn update(&mut self, shared: &Shared) {
        let Ok(s) = shared.lock() else { return };
        let c = s.stab.cfg;
        let on = s.stab.on && (s.stab.request() == 0 || unsafe { ob_active() } != 0);
        let lit = s.armed || on;
        drop(s);
        if self.saved != Some(c) {
            if self.saved.is_some() {
                if let Err(e) = save(c) {
                    if let Ok(mut s) = shared.lock() {
                        s.stab.note = format!("Save failed. {e}");
                    }
                }
            }
            self.saved = Some(c);
        }
        let next = (on, c.mode, c.light);
        if self.last != Some(next) {
            if let Some((old, m, _)) = self.last {
                if c.light && (old != on || m != c.mode || on) {
                    self.edge.flash(on, COLORS[c.mode].to_array());
                }
            }
            self.last = Some(next);
        }
        self.edge.update(on, c.light);
        let now = Instant::now();
        let dt = self
            .stamp
            .replace(now)
            .map_or(0., |t| (now - t).as_secs_f32());
        self.anim = (self.anim + dt * if lit { 2. } else { -2. }).clamp(0., 1.);
        unsafe { ob_icon((self.anim * 12.).round() as i32) };
    }
}
#[cfg(windows)]
impl Drop for Display {
    fn drop(&mut self) {
        unsafe { ob_icon(-1) };
    }
}
#[test]
fn sequence() {
    let mut a = Control::default();
    assert_eq!(a.request(), 0);
    for expected in [Some(1), Some(2), Some(0), None] {
        a.cycle();
        assert_eq!(a.on.then_some(a.cfg.mode), expected);
    }
    a.on = true;
    a.cfg.strength[a.cfg.mode] = 0;
    assert_eq!(a.request(), 0);
    let data = preview(a.cfg);
    assert!(data.chunks_exact(2).all(|v| v[0] == v[1]));
}
#[test]
fn binding_isolation() {
    let mut s = State::new();
    let original = s.settings;
    s.capture = 3;
    for k in [119, 8, 7, 123] {
        keys::bind(&mut s, k);
        assert_eq!(s.capture, 3);
    }
    keys::bind(&mut s, 120);
    assert_eq!(s.stab.cfg.keys, [120, 7]);
    assert_eq!(s.settings, original);
    s.capture = 1;
    keys::bind(&mut s, 120);
    assert_eq!(s.capture, 1);
    assert_eq!(s.settings, original);
}
#[test]
fn persistence_and_restart() {
    let p = std::env::temp_dir().join(format!("ob-config-{}.json", std::process::id()));
    let mut c = Config::default();
    save_at(c, p.clone()).unwrap();
    c.mode = 2;
    c.prediction = true;
    c.strength = [0, 31, 100];
    save_at(c, p.clone()).unwrap();
    let bytes = fs::read(&p).unwrap();
    fs::remove_file(&p).unwrap();
    let a = Control {
        cfg: decode(&bytes).unwrap(),
        ..Default::default()
    };
    assert!(a.cfg == c);
    assert_eq!(a.request(), 0);
    assert_eq!(
    a.cfg.options(),
    3 | (100 << 8) | 65536 | ((c.reach[2] as i32) << 17) | ((c.smooth[2] as i32) << 24)
);
}
#[test]
fn reject_bad_profiles() {
    for data in [
        r#"{"mode":3}"#,
        r#"{"strength":[100,101,0]}"#,
        r#"{"keys":[123,7]}"#,
        "{",
    ] {
        assert!(decode(data.as_bytes()).is_err());
    }
}
#[test]
fn restore_without_conflicting_with_motion() {
    let c = Settings {
        toggle: 118,
        hotkey: 7,
        ..Default::default()
    };
    let mut a = Control {
        on: true,
        ..Default::default()
    };
    a.reset(c);
    assert!(!a.cfg.conflicts(c));
    assert_ne!(a.cfg.keys[0], a.cfg.keys[1]);
    assert_eq!(a.request(), 0);
}
