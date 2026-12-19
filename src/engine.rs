use crate::{
    model::{Motion, Sample, Switch},
    State,
};
use std::time::{Duration, Instant};

#[derive(Default, Clone)]
pub struct Stats {
    pub requested: [i64; 2],

    pub accepted: u64,
    pub failed: u64,
    pub last: [i32; 2],
    pub api: String,
}
fn add(total: &mut [i64; 2], d: [i32; 2]) {
    for (sum, v) in total.iter_mut().zip(d) {
        *sum += i64::from(v)
    }
}
#[derive(Clone, Copy, Default)]
pub struct Poll {
    pub left: bool,

    pub reverse: bool,
    pub stop: bool,
    pub window: usize,
}
pub const RELEASED: u32 = u32::MAX - 1;
pub const EMERGENCY: u32 = u32::MAX;
pub fn output_error(code: u32) -> String {
    match code {
        EMERGENCY => "F12 pressed".into(),
        0 => "Windows rejected movement. No error code returned.".into(),
        _ => format!("Windows rejected movement (error {code})"),
    }
}
pub const FOCUS_LOST: u32 = u32::MAX - 2;
pub trait Desktop {
    fn now(&self) -> Instant;
    fn poll(&mut self, key: u8) -> Poll;
    fn send(&mut self, d: [i32; 2], _expected: usize) -> Result<(), u32>;
}
#[derive(Default)]
pub struct Engine {
    motion: Motion,
    last: Option<Instant>,
    session: Option<Instant>,
    switch: Switch,
    ready: bool,
    emitted: bool,
}
fn expired(s: &mut State, now: Instant, stop: bool) -> bool {
    if stop {
        s.stop("F12 pressed")
    } else if now.duration_since(s.heartbeat) > Duration::from_millis(700) {
        s.stop("UI heartbeat exceeded 700 ms")
    } else {
        return false;
    }
    true
}
impl Engine {
    fn cancel(&mut self, s: &mut State, reason: &'static str) {
        self.motion = Motion::default();
        self.ready = false;
        s.running = false;
        s.last_stop = reason.into();
        s.live = "Release left, then press again";
    }
    pub fn tick(&mut self, s: &mut State, io: &mut impl Desktop) {
        if !s.armed {
            return;
        }
        let key = s.settings.hotkey;
        let p = io.poll(key);
        let now = io.now();
        if expired(s, now, p.stop) {
            return;
        }
        if self.session != Some(s.started) {
            *self = Self {
                session: Some(s.started),
                ..Default::default()
            };
            self.switch.sample(p.reverse);
        }
        let dt = now.duration_since(self.last.replace(now).unwrap_or(now));
        if self.switch.sample(p.reverse) {
            s.reverse()
        }
        let input = Sample {
            held: p.left,
            window: p.window,
            pointer: None,
        };
        if !p.left {
            if s.running {
                s.last_stop = if self.emitted {
                    "Left released"
                } else {
                    "Released before first whole delta"
                }
                .into()
            }
            self.motion.step(s.settings, input, 0.);
            s.running = false;
            self.ready = true;
            s.live = "Ready";
            return;
        }
        if p.window == 0 {
            if self.ready || s.running {
                self.cancel(s, "Own or unavailable foreground window")
            }
            s.live = "Paused here";
            return;
        }
        if !self.ready && !s.running {
            s.live = "Release before a fresh press";
            return;
        }
        if dt > Duration::from_millis(40) {
            self.cancel(s, "Poll gap exceeded 40 ms");
            return;
        }
        if self.ready {
            self.emitted = false;
            self.ready = false
        }
        let d = self
            .motion
            .step(s.settings, input, dt.as_secs_f64() * 1000.);
        s.running = self.motion.running;
        s.live =
            if s.settings.horizontal == 0. && s.settings.vertical == 0. && s.settings.gain == 0. {
                "Active, zero strength"
            } else {
                "Moving"
            };
        if d != [0, 0] {
            self.emitted = true;
            s.stats.last = d;
            add(&mut s.stats.requested, d);
            let check = io.poll(key);
            let end = io.now();
            if expired(s, end, check.stop) {
                return;
            }
            if end.duration_since(now) > Duration::from_millis(40) {
                self.cancel(s, "Final check exceeded 40 ms");
                return;
            }
            if !check.left {
                self.cancel(s, "Trigger lost before output");
                return;
            }
            if check.window != p.window {
                self.cancel(s, "Focus changed before output");
                return;
            }
            {
                match io.send(d, p.window) {
                    Ok(()) => {
                        s.stats.accepted += 1;
                        if s.stats.api.is_empty() {
                            s.stats.api = "1/1 accepted".into()
                        }
                    }
                    Err(RELEASED) => {
                        self.cancel(s, "Released before output");
                        return;
                    }
                    Err(EMERGENCY) => {
                        s.stop("F12 pressed");
                        return;
                    }
                    Err(FOCUS_LOST) => {
                        self.cancel(s, "Focus changed before output");
                        return;
                    }
                    Err(code) => {
                        s.stats.failed += 1;
                        s.stats.api = if code == 0 {
                            "0/1, cause unknown".into()
                        } else {
                            format!("0/1, Win32 {code}")
                        };
                        s.stop(&output_error(code));
                        return;
                    }
                }
            }
        }
        if !s.running {
            let reason = if s.settings.burst_ms > 0. && self.motion.age >= s.settings.burst_ms {
                "Burst complete"
            } else if self.motion.focus_changed(input.window) {
                "Foreground changed"
            } else {
                "Release radius exceeded"
            };
            self.cancel(s, reason)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Mock {
        now: Instant,
        p: Poll,
        next_window: Option<usize>,
        calls: Vec<[i32; 2]>,
        error: Option<u32>,
    }
    impl Desktop for Mock {
        fn now(&self) -> Instant {
            self.now
        }
        fn poll(&mut self, key: u8) -> Poll {
            assert_eq!(key, 8);
            let p = self.p;
            if let Some(w) = self.next_window.take() {
                self.p.window = w
            }
            p
        }
        fn send(&mut self, d: [i32; 2], _expected: usize) -> Result<(), u32> {
            self.calls.push(d);
            self.error.map_or(Ok(()), Err)
        }
    }
    struct Rig {
        e: Engine,
        s: State,
        m: Mock,
    }
    impl Rig {
        fn new() -> Self {
            let mut s = State::new();

            s.settings = Default::default();

            s.arm();
            let m = Mock {
                now: s.started,
                p: Poll {
                    window: 1,

                    ..Default::default()
                },
                next_window: None,
                calls: vec![],
                error: None,
            };
            Self {
                e: Engine::default(),
                s,
                m,
            }
        }
        fn tick(&mut self, ms: u64) {
            self.m.now += Duration::from_millis(ms);
            self.s.heartbeat = self.m.now;
            self.e.tick(&mut self.s, &mut self.m)
        }
        fn press(&mut self) {
            self.m.p.left = false;
            self.tick(4);
            self.m.p.left = true;
            self.tick(4)
        }
        fn hold(&mut self, n: usize) {
            for _ in 0..n {
                self.tick(10)
            }
        }
    }
    #[test]
    fn both_directions_accepted() {
        for sign in [1, -1] {
            let mut r = Rig::new();
            r.tick(4);
            r.m.p.reverse = sign < 0;
            r.press();
            assert!((r.s.settings.path(900.)[1] - 32.49 * sign as f64).abs() < 1e-9);
            r.hold(100);
            assert_eq!(r.s.stats.requested, [0, 32 * sign]);
            assert_eq!(r.s.stats.accepted, 32);
            assert_eq!(r.s.last_stop, "Burst complete");
            assert_eq!(r.m.calls.len(), 32);
        }
    }
    #[test]
    fn no_modifier_required() {
        let mut r = Rig::new();
        r.press();
        r.hold(10);
        assert!(!r.m.calls.is_empty());
    }
    #[test]
    fn no_session_expiry() {
        let mut r = Rig::new();
        r.tick(121000);
        assert!(r.s.armed);
    }
    #[test]
    fn own_window_and_focus_change() {
        let mut r = Rig::new();
        r.m.p.window = 0;
        r.press();
        r.m.p.window = 1;
        r.hold(10);
        assert!(r.m.calls.is_empty());
        r.press();
        r.m.p.window = 2;
        r.hold(10);
        assert_eq!(r.s.last_stop, "Foreground changed");
        assert!(r.m.calls.is_empty())
    }
    #[test]
    fn timeout_and_stale_heartbeat() {
        for ms in [701, 120000] {
            let mut r = Rig::new();
            r.press();
            r.m.now += Duration::from_millis(ms);
            r.e.tick(&mut r.s, &mut r.m);
            assert!(!r.s.armed);
            assert!(r.m.calls.is_empty());
            assert!(r.s.last_stop.contains("heartbeat"))
        }
    }
    #[test]
    fn release_short_click_stall_and_repress() {
        let mut r = Rig::new();
        r.press();
        r.hold(4);
        r.m.p.left = false;
        r.tick(4);
        assert!(r.s.last_stop.contains("before first"));
        r.press();
        r.tick(41);
        r.hold(20);
        assert!(r.s.last_stop.contains("40 ms"));
        assert!(r.m.calls.is_empty());
        r.press();
        r.hold(5);
        assert_eq!(r.m.calls, vec![[0, 1]]);
    }
    #[test]
    fn mid_hold_edge_and_f12() {
        let mut r = Rig::new();
        r.s.settings.vertical = 100.;
        r.s.settings.ramp_ms = 0.;
        r.press();
        r.hold(10);
        r.m.p.reverse = true;
        r.hold(10);
        assert_eq!(r.s.changes, 1);
        assert_eq!(r.s.stats.requested, [0, 0]);
        assert_eq!(r.m.calls[..10], [[0, 1]; 10]);
        assert_eq!(r.m.calls[10..], [[0, -1]; 10]);
        assert_eq!(r.s.stats.accepted, 20);

        r.m.p.stop = true;
        r.hold(10);
        assert!(!r.s.armed);
        assert_eq!(r.m.calls.len(), 20)
    }
    #[test]
    fn relative_motion_matches_attachment() {
        for sign in [-1, 1] {
            let mut r = Rig::new();
            r.s.settings.burst_ms = 0.;
            r.s.settings.vertical = 38. * sign as f64;
            r.press();
            r.hold(90);
            assert_eq!(r.s.stats.requested, [0, 32 * sign]);
            assert!(r.s.armed && r.s.running);
            r.hold(10);
            assert_eq!(r.s.stats.requested, [0, 36 * sign]);
            assert!(r.m.calls.iter().all(|d| d[0] == 0 && d[1] == sign as i32));
        }
    }
    #[test]
    fn emergency_at_commit_disarms() {
        let mut r = Rig::new();
        r.m.error = Some(EMERGENCY);
        r.press();
        r.hold(10);
        assert!(!r.s.armed);
        assert_eq!(r.s.last_stop, "F12 pressed");
        assert_eq!(r.m.calls.len(), 1);
    }
    #[test]
    fn focus_loss_at_send_cancels_only_press() {
        let mut r = Rig::new();
        r.m.error = Some(FOCUS_LOST);
        r.press();
        r.hold(10);
        assert!(r.s.armed && !r.s.running);
        assert_eq!(r.m.calls.len(), 1);
        assert_eq!(r.s.stats.failed, 0);
    }
    #[test]
    fn late_release_requires_new_press_and_never_retries() {
        let mut r = Rig::new();
        r.m.error = Some(RELEASED);
        r.press();
        r.hold(100);
        assert!(r.s.armed && !r.s.running);
        assert_eq!(r.m.calls.len(), 1);
        r.m.error = None;
        r.hold(10);
        assert_eq!(r.m.calls.len(), 1);
        r.press();
        r.hold(10);
        assert!(r.s.stats.accepted > 0);
    }
    #[test]
    fn repeated_window_switches_preserve_arm_and_isolate_presses() {
        let mut r = Rig::new();
        for id in 1..=100 {
            r.m.p.window = id;
            r.press();
            r.hold(15);
            let sent = r.s.stats.accepted;
            assert!(sent > 0);
            r.m.p.window = id + 1;
            r.hold(10);
            assert!(r.s.armed && !r.s.running);
            assert_eq!(sent, r.s.stats.accepted);
            r.press();
            r.hold(10);
            assert!(r.s.stats.accepted > sent);
        }
    }
    #[test]
    fn rejected_send_disarms() {
        for code in [0, 5] {
            let mut r = Rig::new();
            r.m.error = Some(code);
            r.press();
            r.hold(90);
            assert!(!r.s.armed);
            assert_eq!(r.m.calls.len(), 1);
            assert_eq!(r.s.stats.failed, 1);
            assert_eq!(r.s.stats.accepted, 0);
            assert!(r
                .s
                .stats
                .api
                .contains(if code == 0 { "unknown" } else { "Win32 5" }))
        }
    }
    #[test]
    fn zero_strength() {
        let mut r = Rig::new();
        r.s.settings.vertical = 0.;
        r.press();
        r.hold(40);
        assert!(r.s.live.contains("zero"));
        assert!(r.m.calls.is_empty())
    }

    #[test]
    fn focus_lost_at_commit_requires_release() {
        let mut r = Rig::new();
        r.press();
        r.hold(4);
        r.m.next_window = Some(2);
        r.tick(10);
        assert_eq!(r.s.last_stop, "Focus changed before output");
        assert_eq!(r.s.stats.requested, [0, 1]);
        r.m.p.window = 1;
        r.hold(10);
        assert!(r.m.calls.is_empty());
        r.press();
        r.hold(5);
        assert_eq!(r.m.calls, vec![[0, 1]]);
    }
    #[test]
    fn held_on_arm_and_direction_requires_edge() {
        let mut r = Rig::new();
        r.m.p.left = true;
        r.m.p.reverse = true;
        r.hold(20);
        assert!(r.m.calls.is_empty());
        assert_eq!(r.s.changes, 0);
        r.m.p.reverse = false;
        r.press();
        r.m.p.reverse = true;
        r.hold(10);
        assert_eq!(r.s.changes, 1);
        assert_eq!(r.m.calls[0], [0, -1])
    }
}
