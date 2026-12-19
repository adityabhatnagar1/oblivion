use serde::{Deserialize, Serialize};
#[derive(Copy, Clone, Serialize, Deserialize, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    #[serde(default = "toggle_default")]
    pub toggle: u8,
    #[serde(default = "yes")]
    pub tips: bool,
    #[serde(default = "yes")]
    pub edge_light: bool,
    pub version: u8,
    #[serde(default = "default_key")]
    pub hotkey: u8,
    pub horizontal: f64,
    pub vertical: f64,
    pub ramp_ms: f64,
    #[serde(default)]
    pub burst_ms: f64,
    #[serde(default)]
    pub gain: f64,
    #[serde(default = "radius_default")]
    pub radius: f64,
}
fn radius_default() -> f64 {
    45.
}
fn toggle_default() -> u8 {
    119
}
fn yes() -> bool {
    true
}
fn default_key() -> u8 {
    8
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            toggle: 119,
            tips: true,
            edge_light: true,
            version: 1,
            hotkey: default_key(),
            horizontal: 0.,
            vertical: 38.,
            ramp_ms: 90.,
            burst_ms: 900.,
            gain: 0.,
            radius: 45.,
        }
    }
}
impl Settings {
    pub fn valid(&self) -> bool {
        self.version == 1
            && crate::keys::valid(self.toggle)
            && self.toggle != self.hotkey
            && crate::keys::valid(self.hotkey)
            && (-600.0..=600.).contains(&self.horizontal)
            && (-600.0..=600.).contains(&self.vertical)
            && (0.0..=2000.).contains(&self.ramp_ms)
            && (self.burst_ms == 0. || (100.0..=3000.).contains(&self.burst_ms))
            && (0.0..=8.).contains(&self.gain)
            && (5.0..=120.).contains(&self.radius)
    }
    // Integral of a linear rise to constant relative velocity.
    pub fn path(&self, ms: f64) -> [f64; 2] {
        let t = if self.burst_ms == 0. {
            ms.max(0.)
        } else {
            ms.clamp(0., self.burst_ms)
        };
        let r = self.ramp_ms;
        let dt = if t < r { t * t / (2. * r) } else { t - r * 0.5 } / 1000.;
        [self.horizontal, self.vertical].map(|n| dt * n)
    }
}
#[derive(Clone, Copy)]
pub struct Sample {
    pub window: usize,
    pub pointer: Option<[f64; 2]>,
    pub held: bool,
}
#[derive(Default)]
pub struct Motion {
    ready: bool,
    window: usize,
    origin: Option<[f64; 2]>,
    pub age: f64,
    path_sum: [f64; 2],
    residual: [f64; 2],
    pub running: bool,
}
impl Motion {
    pub fn focus_changed(&self, window: usize) -> bool {
        self.window != window
    }
    pub fn step(&mut self, c: Settings, s: Sample, ms: f64) -> [i32; 2] {
        if !s.held {
            *self = Self {
                ready: true,
                ..Default::default()
            };
            return [0; 2];
        }
        if !c.valid() || s.window == 0 || !(0.0..=40.).contains(&ms) {
            *self = Self::default();
            return [0; 2];
        }
        if self.ready {
            *self = Self {
                running: true,
                window: s.window,
                origin: s.pointer,
                ..Default::default()
            };
            return [0; 2];
        }
        if !self.running || self.window != s.window {
            self.running = false;
            return [0; 2];
        }
        let prev = c.path(self.age);
        let active_ms = if c.burst_ms == 0. {
            ms
        } else {
            ms.min(c.burst_ms - self.age)
        };
        self.age += active_ms;
        let next = c.path(self.age);
        let mut correction = [0.; 2];
        if c.gain > 0. {
            if let (Some(o), Some(p)) = (self.origin, s.pointer) {
                // Follow the programmed path, damping small departures from it.
                let e = [
                    o[0] + self.path_sum[0] - p[0],
                    o[1] + self.path_sum[1] - p[1],
                ];
                if e[0].hypot(e[1]) > c.radius {
                    self.running = false;
                    return [0; 2];
                }
                for i in 0..2 {
                    correction[i] = if e[i].abs() < 1.5 {
                        0.
                    } else {
                        (c.gain * e[i]).clamp(-100., 100.) * active_ms / 1000.
                    };
                }
            } else {
                self.origin = None;
            }
        }
        let mut out = [0; 2];
        for i in 0..2 {
            self.path_sum[i] += next[i] - prev[i];
            self.residual[i] += next[i] - prev[i] + correction[i];
            out[i] = self.residual[i].round().clamp(-6., 6.) as i32;
            self.residual[i] = (self.residual[i] - out[i] as f64).clamp(-0.5, 0.5);
        }
        if c.burst_ms > 0. && self.age >= c.burst_ms {
            self.running = false
        }
        out
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn sample(held: bool) -> Sample {
        Sample {
            held,
            window: 1,
            pointer: Some([0., 0.]),
        }
    }
    fn start(m: &mut Motion, c: Settings) {
        m.step(c, sample(false), 4.);
        m.step(c, sample(true), 4.);
    }
    #[test]
    fn requires_release() {
        let mut m = Motion::default();
        for _ in 0..100 {
            assert_eq!(m.step(Settings::default(), sample(true), 4.), [0; 2]);
        }
        assert!(!m.running);
    }
    #[test]
    fn rate_independent() {
        let c = Settings {
            horizontal: -17.,
            ..Default::default()
        };
        for dt in [1., 2., 4., 8., 10., 16.] {
            let mut m = Motion::default();
            start(&mut m, c);
            let mut sum = [0, 0];
            for _ in 0..3500 {
                let d = m.step(c, sample(true), dt);
                sum[0] += d[0];
                sum[1] += d[1];
            }
            assert_eq!(sum, [-15, 32]);
            assert!(!m.running);
        }
    }
    #[test]
    fn focus_change() {
        let mut m = Motion::default();
        let c = Settings::default();
        start(&mut m, c);
        let mut s = sample(true);
        s.window = 2;
        m.step(c, s, 5.);
        assert!(!m.running);
        m.step(c, sample(true), 5.);
        assert!(!m.running);
    }
    #[test]
    fn drift() {
        let mut m = Motion::default();
        let c = Settings {
            vertical: 0.,
            gain: 5.,
            ..Default::default()
        };
        start(&mut m, c);
        let mut s = sample(true);
        s.pointer = Some([20., 0.]);
        assert_eq!(m.step(c, s, 10.), [-1, 0]);
        s.pointer = Some([46., 0.]);
        assert_eq!(m.step(c, s, 10.), [0, 0]);
        assert!(!m.running);
    }
    #[test]
    fn hidden_cursor() {
        let mut m = Motion::default();
        let c = Settings {
            vertical: 0.,
            gain: 5.,
            ..Default::default()
        };
        start(&mut m, c);
        let mut s = sample(true);
        s.pointer = None;
        assert_eq!(m.step(c, s, 16.), [0, 0]);
    }
    #[test]
    fn invalid() {
        let c = Settings {
            ramp_ms: f64::NAN,
            ..Default::default()
        };
        assert!(!c.valid());
        assert!(!Settings {
            version: 2,
            ..Default::default()
        }
        .valid());
    }
    #[test]
    fn stall_or_release() {
        let c = Settings::default();
        let mut m = Motion::default();
        start(&mut m, c);
        assert_eq!(m.step(c, sample(true), 80.), [0, 0]);
        assert!(!m.running);
        start(&mut m, c);
        m.step(c, sample(false), 4.);
        assert!(!m.running);
    }
}

#[derive(Default)]
pub struct Switch {
    pressed: bool,
}
impl Switch {
    pub fn sample(&mut self, down: bool) -> bool {
        let edge = down && !self.pressed;
        self.pressed = down;
        edge
    }
}
impl Settings {
    pub fn direction(&self) -> &'static str {
        if self.vertical == 0. {
            "Off"
        } else if self.vertical > 0. {
            "Down"
        } else {
            "Up"
        }
    }
    pub fn reverse(&mut self) -> String {
        self.vertical = -self.vertical;
        if self.vertical == 0. {
            return "Vertical strength is zero. No vertical plan.".to_string();
        }
        format!(
            "Planned vertical direction switched to {}.",
            self.direction().to_lowercase()
        )
    }
}
#[cfg(test)]
mod direction_tests {
    use super::*;
    #[test]
    fn key_is_edge_triggered() {
        let mut key = Switch::default();
        let mut c = Settings::default();
        for pressed in [false, true, true, true, false] {
            if key.sample(pressed) {
                assert!(c.reverse().contains("up."));
            }
        }
        assert_eq!(c.vertical, -38.);
        assert!(key.sample(true));
        assert!(c.reverse().contains("down."));
        assert_eq!(c.vertical, 38.);
    }
    #[test]
    fn compatible() {
        let mut v = serde_json::to_value(Settings::default()).unwrap();
        v.as_object_mut().unwrap().remove("hotkey");
        let mut c: Settings = serde_json::from_value(v).unwrap();
        assert_eq!(c.hotkey, 8);
        c.hotkey = 10;
        assert!(!c.valid());
        c.vertical = 0.;
        c.reverse();
        assert_eq!(c.direction(), "Off");
    }
    #[test]
    fn mid_burst() {
        let mut m = Motion::default();
        let mut c = Settings {
            vertical: 100.,
            ramp_ms: 0.,
            gain: 4.,
            radius: 6.,
            ..Default::default()
        };
        let mut s = Sample {
            window: 1,
            pointer: Some([0., 0.]),
            held: false,
        };
        m.step(c, s, 10.);
        s.held = true;
        m.step(c, s, 10.);
        let mut y = 0;
        for i in 0..90 {
            if i == 45 {
                c.reverse();
            }
            s.pointer = Some([0., y as f64]);
            let delta = m.step(c, s, 10.);
            assert_eq!(delta[1], if i < 45 { 1 } else { -1 });
            y += delta[1];
        }
        assert_eq!(y, 0);
        assert!(!m.running);
        assert_eq!(m.step(c, s, 10.), [0, 0]);
    }
}
#[test]
fn continuous_output_and_cap() {
    let mut m = Motion::default();
    let c = Settings {
        vertical: 600.,
        burst_ms: 0.,
        ramp_ms: 0.,
        ..Default::default()
    };
    let mut s = Sample {
        held: false,
        window: 1,
        pointer: None,
    };
    m.step(c, s, 4.);
    s.held = true;
    m.step(c, s, 4.);
    for _ in 0..31000 {
        assert!(m.step(c, s, 4.)[1] <= 6);
    }
    assert!(m.running);
    assert_eq!(m.step(c, s, 40.)[1], 6);
    s.held = false;
    assert_eq!(m.step(c, s, 4.), [0, 0]);
    assert!(!m.running);
}
