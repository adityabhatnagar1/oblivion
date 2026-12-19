// Compact, non-interactive signal on the foreground monitor. No hook or input capture.
use std::time::Instant;
const W: i32 = 22;
const H: i32 = 230;
const MS: f32 = 460.;
#[derive(Default)]
struct Pulse {
    armed: bool,
    start: Option<Instant>,
}
impl Pulse {
    fn frame(&mut self, now: Instant, armed: bool, enabled: bool) -> Option<(f32, u8)> {
        if self.armed != armed {
            self.armed = armed;
            self.start = Some(now);
        }
        if !enabled {
            self.start = None;
        }
        let t = now.duration_since(self.start?).as_secs_f32() * 1000. / MS;
        if t >= 1. {
            self.start = None;
            return None;
        }
        let progress = t * t * (3. - 2. * t);
        let y = if armed { 1. - progress } else { progress };
        Some((y, ((t * std::f32::consts::PI).sin() * 248.) as u8))
    }
}
// Premultiplied BGRA, strongest at the outermost two pixels.
fn pixels() -> Vec<u32> {
    let mut image = Vec::with_capacity((W * H) as usize);
    for y in 0..H {
        let falloff = (std::f32::consts::PI * y as f32 / (H - 1) as f32)
            .sin()
            .powi(2);
        for x in 0..W {
            let depth = (W - 1 - x) as f32;
            let a = (255.
                * falloff
                * if depth < 2. {
                    1.
                } else {
                    0.69 * (-depth / 5.).exp()
                }) as u32;
            image.push((a << 24) | (a << 16) | ((a * 46 / 255) << 8) | (a * 69 / 255));
        }
    }
    image
}
#[cfg(windows)]
pub use native::Edge;
#[cfg(windows)]
mod native {
    use super::*;
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::{
        Foundation::{HWND, POINT, SIZE},
        Graphics::Gdi::*,
        UI::WindowsAndMessaging::*,
    };
    #[derive(Default)]
    pub struct Edge {
        pulse: Pulse,
        window: HWND,
        dc: HDC,
        bitmap: HBITMAP,
        old: HGDIOBJ,
        area: Option<MONITORINFO>,
        visible: bool,
    }
    impl Edge {
        fn init(&mut self) -> bool {
            if !self.window.is_null() {
                return !self.old.is_null();
            }
            // SAFETY: all handles belong to the UI thread. The stock STATIC class needs
            // no custom wndproc. The layered window passes clicks through to the desktop.
            unsafe {
                self.window = CreateWindowExW(
                    WS_EX_LAYERED
                        | WS_EX_NOACTIVATE
                        | WS_EX_TOOLWINDOW
                        | WS_EX_TRANSPARENT
                        | WS_EX_TOPMOST,
                    windows_sys::w!("STATIC"),
                    null(),
                    WS_POPUP,
                    0,
                    0,
                    W,
                    H,
                    null_mut(),
                    null_mut(),
                    null_mut(),
                    null(),
                );
                if self.window.is_null() {
                    return false;
                }
                self.dc = CreateCompatibleDC(null_mut());
                if self.dc.is_null() {
                    return false;
                }
                let mut info = BITMAPINFO::default();
                info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
                info.bmiHeader.biWidth = W;
                info.bmiHeader.biHeight = -H;
                info.bmiHeader.biPlanes = 1;
                info.bmiHeader.biBitCount = 32;
                let mut bits = null_mut();
                self.bitmap =
                    CreateDIBSection(self.dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
                if self.bitmap.is_null() || bits.is_null() {
                    return false;
                }
                let data = pixels();
                std::ptr::copy_nonoverlapping(data.as_ptr(), bits.cast::<u32>(), data.len());
                self.old = SelectObject(self.dc, self.bitmap);
                !self.old.is_null()
            }
        }
        fn hide(&mut self) {
            if self.visible {
                unsafe {
                    ShowWindow(self.window, SW_HIDE);
                }
                self.visible = false;
            }
        }
        pub fn update(&mut self, armed: bool, enabled: bool) {
            let changed = self.pulse.armed != armed;
            let Some((y, alpha)) = self.pulse.frame(Instant::now(), armed, enabled) else {
                self.hide();
                return;
            };
            if !self.init() {
                return;
            }
            // SAFETY: window lifetime and selected DIB are maintained by Edge.
            unsafe {
                if changed {
                    let mut m = MONITORINFO {
                        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                        ..Default::default()
                    };
                    let monitor =
                        MonitorFromWindow(GetForegroundWindow(), MONITOR_DEFAULTTOPRIMARY);
                    self.area = (GetMonitorInfoW(monitor, &mut m) != 0).then_some(m);
                }
                let Some(area) = self.area.as_ref() else {
                    self.hide();
                    return;
                };
                let r = area.rcMonitor;
                let travel = (r.bottom - r.top - H).clamp(0, 450);
                let pos = POINT {
                    x: r.right - W,
                    y: r.top + (r.bottom - r.top - H - travel) / 2 + (y * travel as f32) as i32,
                };
                let blend = BLENDFUNCTION {
                    BlendOp: AC_SRC_OVER as u8,
                    BlendFlags: 0,
                    SourceConstantAlpha: alpha,
                    AlphaFormat: AC_SRC_ALPHA as u8,
                };
                if UpdateLayeredWindow(
                    self.window,
                    null_mut(),
                    &pos,
                    &SIZE { cx: W, cy: H },
                    self.dc,
                    &POINT { x: 0, y: 0 },
                    0,
                    &blend,
                    ULW_ALPHA,
                ) == 0
                {
                    self.hide();
                    return;
                }
                if !self.visible {
                    ShowWindow(self.window, SW_SHOWNOACTIVATE);
                    self.visible = true;
                }
            }
        }
    }
    impl Drop for Edge {
        fn drop(&mut self) {
            unsafe {
                if !self.window.is_null() {
                    DestroyWindow(self.window);
                }
                if !self.old.is_null() {
                    SelectObject(self.dc, self.old);
                }
                if !self.bitmap.is_null() {
                    DeleteObject(self.bitmap);
                }
                if !self.dc.is_null() {
                    DeleteDC(self.dc);
                }
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;
    #[test]
    fn swipe_once_and_disable() {
        let t = Instant::now();
        let mut p = Pulse::default();
        assert!(p.frame(t, false, true).is_none());
        assert_eq!(p.frame(t, true, true), Some((1., 0)));
        assert!(
            p.frame(t + Duration::from_millis(230), true, true)
                .unwrap()
                .1
                > 240
        );
        let later = t + Duration::from_millis(470);
        assert!(p.frame(later, true, true).is_none());
        assert_eq!(p.frame(later, false, true), Some((0., 0)));
        assert!(p.frame(later, false, false).is_none());
        assert!(p.frame(later, true, false).is_none());
        assert!(p.frame(later, true, true).is_none());
    }
    #[test]
    fn valid_alpha() {
        let p = pixels();
        assert_eq!(p.len(), (W * H) as usize);
        assert!(p.iter().all(|v| {
            let [b, g, r, a] = v.to_le_bytes();
            b <= a && g <= a && r <= a
        }));
        assert!(p[p.len() / 2 + W as usize - 1] >> 24 > 245);
    }
}
