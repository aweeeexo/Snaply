use super::*;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering::Relaxed};
pub const DEFAULT: [u32; 5] = [44, 0xc53, 0x645, 0x648, 0x42c];
pub const ACTIONS: [&str; 5] = [
    "Весь экран",
    "Прямоугольник",
    "Изменить последний",
    "История",
    "Лассо",
];
static KEYS: [AtomicU32; 5] = [const { AtomicU32::new(0) }; 5];
static TARGET: AtomicUsize = AtomicUsize::new(0);
pub static RECORD: AtomicBool = AtomicBool::new(false);
static HELD: [AtomicBool; 256] = [const { AtomicBool::new(false) }; 256];
pub fn set(keys: [u32; 5]) {
    for (dst, k) in KEYS.iter().zip(keys) {
        dst.store(k, Relaxed)
    }
}
pub fn record(on: bool) {
    RECORD.store(on, Relaxed)
}
pub fn valid(k: u32) -> bool {
    let v = k & 255;
    let mods = k >> 8;
    mods < 16
        && (v == 44
            || (112..=123).contains(&v)
            || ((65..=90).contains(&v) || (48..=57).contains(&v)) && mods & 11 != 0)
}
pub fn name(k: u32) -> String {
    let mut a = vec![];
    for (m, s) in [(8, "Win"), (2, "Ctrl"), (1, "Alt"), (4, "Shift")] {
        if k & (m << 8) != 0 {
            a.push(s.to_string())
        }
    }
    a.push(match k & 255 {
        44 => "Print Screen".into(),
        n @ 112..=123 => format!("F{}", n - 111),
        v => (v as u8 as char).to_string(),
    });
    a.join(" + ")
}
unsafe extern "system" fn hook(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    if code == 0 {
        let e = &*(l as *const KBDLLHOOKSTRUCT);
        let k = e.vkCode;
        if k < 256 && !matches!(k,16..=18|91|92|160..=165|232) {
            let held = &HELD[k as usize];
            if matches!(w as u32, WM_KEYUP | WM_SYSKEYUP) {
                if held.swap(false, Relaxed) {
                    return 1;
                }
            } else if held.load(Relaxed) {
                return 1;
            } else {
                let down = |v| GetAsyncKeyState(v) < 0;
                let mods = down(18) as u32
                    + 2 * down(17) as u32
                    + 4 * down(16) as u32
                    + 8 * (down(91) || down(92)) as u32;
                let key = k | (mods << 8);
                let hwnd = TARGET.load(Relaxed) as HWND;
                let rec = RECORD.load(Relaxed) && GetForegroundWindow() == hwnd;
                let cmd = if rec {
                    Some(5)
                } else {
                    KEYS.iter().position(|v| v.load(Relaxed) == key)
                };
                if let Some(action) = cmd {
                    held.store(true, Relaxed);
                    // An unassigned virtual key prevents opening Start on release of the Windows key.
                    if mods & 9 != 0 {
                        keybd_event(232, 0, 0, 0);
                        keybd_event(232, 0, KEYEVENTF_KEYUP, 0);
                    }
                    PostMessageW(hwnd, HOT, action, key as _);
                    return 1;
                }
            }
        }
    }
    CallNextHookEx(null_mut(), code, w, l)
}
pub unsafe fn listen(hwnd: HWND) -> bool {
    TARGET.store(hwnd as usize, Relaxed);
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let handle = SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook), GetModuleHandleW(null()), 0);
        let _ = tx.send(!handle.is_null());
        if handle.is_null() {
            return;
        }
        let mut msg = zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            DispatchMessageW(&msg);
        }
        UnhookWindowsHookEx(handle);
    });
    rx.recv().unwrap_or(false)
}
