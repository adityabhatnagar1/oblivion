use crate::engine::{Desktop, Poll};
use windows_sys::Win32::Foundation::{GetLastError, SetLastError};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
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
        let held = down(if unsafe { GetSystemMetrics(SM_SWAPBUTTON) } != 0 {
            VK_RBUTTON
        } else {
            VK_LBUTTON
        });
        let window = if held { foreground() } else { 0 };
        Poll {
            window,

            left: held,

            reverse: down(crate::keys::vk(key)),
            stop: stop(),
        }
    }
    fn send(&mut self, delta: [i32; 2]) -> Result<(), u32> {
        if foreground() == 0 || stop() {
            return Err(0);
        }
        move_visible(delta)
    }
}
// Read the visible cursor immediately before and after each bounded move.
// Never move a hidden cursor or retry against a confinement boundary.
pub fn move_visible(delta: [i32; 2]) -> Result<(), u32> {
    unsafe {
        let mut info = CURSORINFO {
            cbSize: std::mem::size_of::<CURSORINFO>() as u32,
            ..Default::default()
        };
        SetLastError(0);
        if GetCursorInfo(&mut info) == 0 {
            return Err(GetLastError());
        }
        if info.flags != CURSOR_SHOWING {
            return Err(u32::MAX);
        }
        let p = info.ptScreenPos;
        if stop() || SetCursorPos(p.x.saturating_add(delta[0]), p.y.saturating_add(delta[1])) == 0 {
            return Err(GetLastError());
        }
        let mut end = p;
        if GetCursorPos(&mut end) == 0 {
            return Err(GetLastError());
        }
        if end.x == p.x && end.y == p.y {
            return Err(u32::MAX - 1);
        }
        Ok(())
    }
}
use windows_sys::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_INFO, NIF_TIP, NIIF_INFO, NIM_ADD, NIM_DELETE, NIM_MODIFY,
    NOTIFYICONDATAW,
};
#[derive(Default)]
pub struct Tray {
    owner: usize,
    added: bool,
}
fn text<const N: usize>(s: &str) -> [u16; N] {
    let mut a = [0; N];
    for (out, c) in a.iter_mut().take(N - 1).zip(s.encode_utf16()) {
        *out = c;
    }
    a
}
impl Tray {
    pub fn capture(&mut self) {
        // SAFETY: GetActiveWindow takes no arguments and returns a borrowed handle
        // belonging to the calling UI thread. Retain only the app window.
        if self.owner == 0 {
            self.owner = unsafe { GetActiveWindow() } as usize;
        }
    }
    fn data(&self) -> NOTIFYICONDATAW {
        NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.owner as _,
            uID: 1,
            ..Default::default()
        }
    }
    pub fn show(&mut self, message: &str) -> bool {
        if self.owner == 0 {
            return false;
        }
        let mut d = self.data();
        // SAFETY: d is a properly sized x64 structure with NUL-terminated inline
        // strings. LoadIconW returns a shared stock icon needing no destruction.
        // The shell copies the data synchronously and no callback is registered.
        unsafe {
            d.uFlags = NIF_INFO;
            d.dwInfoFlags = NIIF_INFO;
            d.szInfoTitle = text("Oblivion");
            d.szInfo = text(message);
            if self.added && Shell_NotifyIconW(NIM_MODIFY, &d) != 0 {
                return true;
            }
            d.uFlags = NIF_TIP | NIF_ICON;
            d.szTip = text("Oblivion");
            d.hIcon = LoadIconW(GetModuleHandleW(std::ptr::null()), 1usize as _);
            self.added = Shell_NotifyIconW(NIM_ADD, &d) != 0;
            d.uFlags = NIF_INFO;
            self.added && Shell_NotifyIconW(NIM_MODIFY, &d) != 0
        }
    }
}
impl Drop for Tray {
    fn drop(&mut self) {
        // SAFETY: a stack-local initialized notification identifier is valid for
        // this synchronous call. The shell tolerates a removed window or icon.
        if self.added {
            unsafe {
                Shell_NotifyIconW(NIM_DELETE, &self.data());
            }
        }
    }
}
