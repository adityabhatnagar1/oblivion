#![cfg_attr(not(windows), allow(dead_code, unused_imports))]
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
mod boot;
mod edge;
mod engine;
mod keys;
#[cfg(windows)]
mod left;
mod panel;
mod profile;
mod stabilization;
mod suspension;
use panel::ui;
mod model;
#[cfg(windows)]
mod platform;
use egui::*;
use miniquad as mq;
use model::Settings;
use std::{
    sync::{Arc, Mutex},
    thread,
    time::{Duration, Instant},
};
const INDIGO: Color32 = Color32::from_rgb(130, 143, 255);
const WHITE: Color32 = Color32::from_rgb(247, 248, 248);
const MUTED: Color32 = Color32::from_rgb(154, 161, 174);
const BG: Color32 = Color32::from_rgb(8, 9, 10);
const PANEL: Color32 = Color32::from_rgb(20, 21, 22);
#[derive(Clone)]
struct State {
    stab: stabilization::Control,
    page: usize,
    json: String,
    capture: u8,
    booting: bool,
    seed: u64,
    born: Instant,
    settings: Settings,

    armed: bool,
    quit: bool,
    started: Instant,
    heartbeat: Instant,
    probe: Option<(Instant, [i32; 2])>,
    status: String,
    stats: engine::Stats,
    live: &'static str,
    last_stop: String,
    changes: u64,
    running: bool,
}
impl State {
    fn new() -> Self {
        let saved = if cfg!(test) {
            Err(std::io::Error::from(std::io::ErrorKind::NotFound))
        } else {
            profile::read()
        };
        let status = match &saved {
            Ok(_) => "Profile loaded".to_string(),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => "Default profile".into(),
            Err(e) => format!("Profile error: {e}"),
        };

        let settings = saved.unwrap_or(Settings {
            burst_ms: 0.,
            ..Default::default()
        });
        Self {
            stab: stabilization::Control::new(settings),
            settings,
            capture: 0,
            booting: false,
            seed: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos() as u64,
            born: Instant::now(),
            page: 0,
            json: String::new(),

            armed: false,
            quit: false,
            started: Instant::now(),
            heartbeat: Instant::now(),
            probe: None,
            status,
            stats: Default::default(),
            live: "Disarmed",
            last_stop: "None".into(),
            changes: 0,
            running: false,
        }
    }
    fn reverse(&mut self) {
        self.changes += 1;
        self.status = self.settings.reverse();
    }
    fn stop(&mut self, reason: &str) {
        self.armed = false;
        self.running = false;
        self.last_stop = reason.into();
        self.status = reason.into();
        self.live = "Disarmed";
    }
    fn arm(&mut self) {
        if self.probe.is_some() || self.capture != 0 || self.booting || self.page == 2 {
            return;
        }
        if !self.settings.valid() {
            self.stop("Invalid settings");
            return;
        }
        self.stats = Default::default();
        self.live = "Waiting for release";
        self.armed = true;
        self.started = Instant::now();
        self.heartbeat = self.started;
    }
}
fn toggle(s: &mut State, previous: &mut Option<(u8, bool)>, pressed: bool, stop: bool) {
    let key = s.settings.toggle;
    let edge = *previous == Some((key, false)) && pressed;
    *previous = Some((key, pressed));

    if s.booting || s.capture != 0 {
        *previous = None;
        return;
    }
    if stop && s.armed {
        s.stop("F12 pressed");
    } else if edge && !stop {
        if s.armed {
            s.stop("Paused");
        } else if s.heartbeat.elapsed() <= Duration::from_millis(700) && s.page != 2 {
            s.arm();
        }
    }
}
type Shared = Arc<Mutex<State>>;
#[cfg(windows)]
fn worker(shared: Shared) {
    let mut engine = engine::Engine::default();
    let mut service = stabilization::Service::default();
    let mut previous = None;
    loop {
        let delay = {
            let Ok(mut s) = shared.lock() else { return };
            if s.quit {
                return;
            }
            let key = s.settings.toggle;
            let pressed = platform::down(keys::vk(key));
            let emergency = platform::stop();
            service.poll(&mut s, emergency);
            toggle(&mut s, &mut previous, pressed, emergency);
            if s.armed {
                engine.tick(&mut s, &mut platform::Windows);
            }

            if s.armed || s.stab.on {
                4
            } else {
                20
            }
        };
        thread::sleep(Duration::from_millis(delay));
    }
}
fn style(ctx: &Context) {
    let mut fonts = FontDefinitions::default();
    fonts.font_data.insert(
        "Inter".into(),
        FontData::from_static(include_bytes!("../fonts/UI450.ttf")).into(),
    );
    fonts
        .families
        .get_mut(&FontFamily::Proportional)
        .unwrap()
        .insert(0, "Inter".into());
    fonts.font_data.insert(
        "Title".into(),
        FontData::from_static(include_bytes!("../fonts/UI590.ttf")).into(),
    );
    fonts.families.insert(
        FontFamily::Name("Title".into()),
        vec!["Title".into(), "Inter".into()],
    );
    ctx.set_fonts(fonts);
    let mut v = Visuals::dark();
    v.panel_fill = BG;
    v.override_text_color = Some(Color32::from_rgb(208, 214, 224));
    v.extreme_bg_color = BG;
    v.widgets.inactive.weak_bg_fill = Color32::from_rgb(35, 35, 38);
    v.widgets.hovered.weak_bg_fill = Color32::from_rgb(52, 52, 58);
    v.widgets.active.weak_bg_fill = INDIGO;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1., Color32::from_rgb(40, 40, 44));
    v.selection.bg_fill = Color32::from_rgb(94, 106, 210);
    v.widgets.inactive.bg_fill = Color32::from_rgb(40, 40, 44);
    v.widgets.hovered.bg_fill = Color32::from_rgb(55, 56, 65);
    v.widgets.active.bg_fill = INDIGO;
    v.widgets.inactive.fg_stroke = Stroke::new(1., Color32::from_rgb(208, 214, 224));
    v.slider_trailing_fill = true;
    ctx.set_visuals(v);
    ctx.style_mut(|s| {
        s.text_styles
            .insert(TextStyle::Body, FontId::proportional(14.));
        s.text_styles
            .insert(TextStyle::Button, FontId::proportional(14.));
        s.spacing.item_spacing = vec2(12., 10.);
        s.spacing.button_padding = vec2(10., 6.);
    });
}
#[cfg(windows)]
struct App {
    shared: Shared,
    worker: Option<thread::JoinHandle<()>>,
    display: stabilization::Display,
    edge: edge::Edge,
    gpu: Box<dyn mq::RenderingBackend>,
    gui: egui_miniquad::EguiMq,
}
#[cfg(windows)]
impl App {
    fn shutdown(&mut self) {
        if let Ok(mut s) = self.shared.lock() {
            s.quit = true;
            s.stop("Closing");
        }
        if let Some(j) = self.worker.take() {
            let _ = j.join();
        }
    }
}
#[cfg(windows)]
impl Drop for App {
    fn drop(&mut self) {
        self.shutdown()
    }
}
#[cfg(windows)]
impl mq::EventHandler for App {
    fn update(&mut self) {}
    fn draw(&mut self) {
        if !stabilization::focused() { thread::sleep(Duration::from_millis(30)); }
        self.gpu
            .begin_default_pass(mq::PassAction::clear_color(0., 0., 0., 1.));
        self.gpu.end_render_pass();
        self.gui.run(&mut *self.gpu, |_, ctx| {
            // Paint and save settings outside the worker lock. Discard stale frames after a worker transition.
            let Ok(mut frame) = self.shared.lock().map(|s| s.clone()) else {
                return;
            };
            if self.worker.as_ref().is_some_and(|w| w.is_finished()) {
                frame.stab.on = false;
                frame.stop("Worker offline");
                frame.page = 2;
                frame.status = "Worker offline. Restart Oblivion.".into();
            }
            let stab_before = frame.stab.clone();
            let was_armed = frame.armed;
            let changes = frame.changes;
            let session = frame.started;
            if frame.booting
                && frame.born.elapsed().as_secs_f32() < 4.
                && !ctx.input(|i| i.pointer.any_pressed() || i.key_pressed(Key::Escape))
            {
                boot::draw(ctx, frame.born.elapsed().as_secs_f32());
            } else {
                frame.booting = false;
                ui(ctx, &mut frame);
            }
            if let Ok(mut state) = self.shared.lock() {
                let now = Instant::now();
                if state.stab != stab_before {
                    frame.stab = state.stab.clone();
                    frame.capture = state.capture;
                } else if was_armed && state.armed && state.started == session {
                    state.stab = frame.stab.clone();
                }
                if platform::stop() {
                    frame.stab.on = false;
                    state.stab.on = false;
                    frame.armed = false;
                    frame.capture = 0;
                }
                if !was_armed && !state.armed && state.started == session {
                    *state = frame;
                } else if was_armed && state.armed && state.started == session {
                    // Never copy an old snapshot over a worker stop, reversal or counter.
                    state.page = frame.page;
                    if !frame.armed {
                        state.stop("Paused")
                    } else if now.duration_since(state.heartbeat) > Duration::from_millis(700) {
                        state.stop("UI heartbeat exceeded 700 ms")
                    } else if changes != frame.changes {
                        state.reverse()
                    }
                }
                state.heartbeat = now;
            }
        });
        let pulse = self
            .shared
            .lock()
            .ok()
            .map(|s| (s.armed, s.settings.edge_light));
        if let Some((armed, enabled)) = pulse {
            self.edge.update(armed, enabled);
        }
        self.display.update(&self.shared);
        self.gui.draw(&mut *self.gpu);
        self.gpu.commit_frame();
    }
    fn mouse_motion_event(&mut self, x: f32, y: f32) {
        self.gui.mouse_motion_event(x, y)
    }
    fn mouse_wheel_event(&mut self, x: f32, y: f32) {
        self.gui.mouse_wheel_event(x, y)
    }
    fn mouse_button_down_event(&mut self, b: mq::MouseButton, x: f32, y: f32) {
        self.gui.mouse_button_down_event(b, x, y)
    }
    fn mouse_button_up_event(&mut self, b: mq::MouseButton, x: f32, y: f32) {
        self.gui.mouse_button_up_event(b, x, y)
    }
    fn char_event(&mut self, c: char, _: mq::KeyMods, _: bool) {
        self.gui.char_event(c)
    }
    fn key_down_event(&mut self, k: mq::KeyCode, m: mq::KeyMods, repeat: bool) {
        if let Ok(mut s) = self.shared.lock() {
            if s.capture != 0 {
                if repeat {
                    return;
                }
                if k == mq::KeyCode::Escape {
                    s.capture = 0;
                    s.stab.note.clear();
                    s.status.clear();
                    return;
                }
                let code = match k as u32 {
                    n @ 48..=57 => n - 48,
                    n @ 65..=90 => n,
                    n @ 0xffbe..=0xffc8 => n - 0xffbe + 112,
                    _ => {
                        if s.capture >= 3 {
                            s.stab.note = "Reserved or unsupported key".into();
                        }
                        s.status = "Use A-Z, 0-9 or F1-F11. Esc cancels.".into();
                        return;
                    }
                };
                keys::bind(&mut s, code as u8);
                return;
            }
        }

        self.gui.key_down_event(k, m)
    }
    fn key_up_event(&mut self, k: mq::KeyCode, m: mq::KeyMods) {
        self.gui.key_up_event(k, m)
    }
    fn quit_requested_event(&mut self) {
        self.shutdown();
    }
}
#[cfg(windows)]
fn main() {
    mq::start(
        mq::conf::Conf {
            window_title: "Oblivion".into(),
            icon: Some(mq::conf::Icon {
                small: *include_bytes!("../assets/16.rgba"),
                medium: *include_bytes!("../assets/32.rgba"),
                big: *include_bytes!("../assets/64.rgba"),
            }),
            window_width: 960,
            window_height: 600,
            high_dpi: true,
            ..Default::default()
        },
        || {
            let mut gpu = mq::window::new_rendering_backend();
            let gui = egui_miniquad::EguiMq::new(&mut *gpu);
            style(gui.egui_ctx());
            let mut initial = State::new();
            initial.booting = true;
            let display = stabilization::Display::new(initial.stab.cfg);
            let shared = Arc::new(Mutex::new(initial));
            let state = shared.clone();
            let worker = Some(thread::spawn(move || worker(state)));
            Box::new(App {
                display,
                edge: edge::Edge::default(),
                shared,
                worker,
                gpu,
                gui,
            })
        },
    )
}
#[cfg(not(windows))]
fn main() {
    eprintln!("Desktop output requires Windows 11. Run cargo test for offline validation.")
}
#[cfg(test)]
mod offscreen;
#[cfg(test)]
#[test]
fn safe_start() {
    let mut s = State::new();
    assert!(!s.armed);
    s.arm();
    assert!(s.armed);
    s.stop("test");
    assert!(!s.armed && !s.running);
}
#[test]
fn toggle_edges() {
    let mut s = State::new();
    let mut last = None;
    for down in [true, true, false] {
        toggle(&mut s, &mut last, down, false);
        assert!(!s.armed);
    }
    for down in [true, true, false] {
        toggle(&mut s, &mut last, down, false);
        assert!(s.armed);
    }
    toggle(&mut s, &mut last, true, false);
    assert!(!s.armed);
    s.page = 2;
    toggle(&mut s, &mut last, false, false);
    toggle(&mut s, &mut last, true, false);
    assert!(!s.armed);
    s.page = 0;
    toggle(&mut s, &mut last, false, false);
    toggle(&mut s, &mut last, true, true);
    assert!(!s.armed);
}
#[test]
fn boot_and_capture_suppress_toggle() {
    let mut s = State::new();
    let mut key = None;
    for (boot, capture) in [(true, 0), (false, 1), (false, 2)] {
        s.booting = boot;
        s.capture = capture;
        toggle(&mut s, &mut key, false, false);
        toggle(&mut s, &mut key, true, false);
        s.arm();
        assert!(!s.armed);
        s.booting = false;
        s.capture = 0;
        toggle(&mut s, &mut key, true, false);
        assert!(!s.armed);
    }
}
