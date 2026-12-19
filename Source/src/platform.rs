use crate::engine::{Desktop, Poll, FOCUS_LOST, RELEASED};
use windows_sys::Win32::Foundation::{GetLastError, SetLastError};

use windows_sys::Win32::{
    System::Threading::GetCurrentProcessId,
    UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};
pub fn down(key: u16) -> bool {
    // SAFETY: only the high bit for the configured button and key codes is used.
    unsafe { GetAsyncKeyState(key as i32) < 0 }
}
pub fn stop() -> bool {
    down(VK_F12)
}
pub fn foreground() -> usize {
    let mut id = 0;
    // SAFETY: the handle is borrowed for the duration of a query, id is writable.
    // A stale or missing window is treated as a stop.
    unsafe {
        let w = GetForegroundWindow();
        if w.is_null() || GetWindowThreadProcessId(w, &mut id) == 0 || id == GetCurrentProcessId() {
            return 0;
        }
        w as usize
    }
}
pub struct Windows;
impl Desktop for Windows {
    fn now(&self) -> std::time::Instant {
        std::time::Instant::now()
    }
    fn poll(&mut self, key: u8) -> Poll {
        let held = primary_down();
        let window = if held { foreground() } else { 0 };
        Poll {
            window,

            left: held,

            reverse: down(crate::keys::vk(key)),
            stop: stop(),
        }
    }
    fn send(&mut self, delta: [i32; 2], expected: usize) -> Result<(), u32> {
        if expected == 0 || foreground() != expected {
            return Err(FOCUS_LOST);
        }
        if !primary_down() {
            return Err(RELEASED);
        }
        relative(delta)
    }
}
fn primary_down() -> bool {
    // Respect Windows primary-button swapping.
    down(if unsafe { GetSystemMetrics(SM_SWAPBUTTON) } != 0 {
        VK_RBUTTON
    } else {
        VK_LBUTTON
    })
}
// Deadshot platform::send, with error reporting retained for Oblivion.
fn relative(delta: [i32; 2]) -> Result<(), u32> {
    let event = INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dx: delta[0],
                dy: delta[1],
                dwFlags: MOUSEEVENTF_MOVE,
                ..Default::default()
            },
        },
    };
    if stop() {
        return Err(crate::engine::EMERGENCY);
    }
    // SAFETY: the mouse tag matches the initialized union, and event lives
    // through the synchronous call. Only relative motion is requested.
    unsafe {
        SetLastError(0);
        if SendInput(1, &event, std::mem::size_of::<INPUT>() as i32) == 1 {
            Ok(())
        } else {
            Err(GetLastError())
        }
    }
}
pub fn position() -> Option<[i32; 2]> {
    let mut p = windows_sys::Win32::Foundation::POINT::default();
    // SAFETY: writable POINT storage remains valid for the call.
    (unsafe { GetCursorPos(&mut p) } != 0).then_some([p.x, p.y])
}
pub fn check() -> Result<[i32; 2], String> {
    let start = position().ok_or("Cannot read desktop cursor")?;
    let mut info = CURSORINFO {
        cbSize: std::mem::size_of::<CURSORINFO>() as u32,
        ..Default::default()
    };
    // Only offer a test while this app has keyboard focus and the cursor is visible.
    unsafe {
        if GetForegroundWindow().is_null()
            || GetForegroundWindow() != GetActiveWindow()
            || GetCursorInfo(&mut info) == 0
            || info.flags != CURSOR_SHOWING
        {
            return Err("Focus Oblivion with the pointer visible".into());
        }
    }
    relative([0, 24]).map_err(crate::engine::output_error)?;
    Ok(start)
}
