//! Горячие клавиши, как в Подоконнике 5.x: Ctrl+Alt+→ / ← — следующие / прошлые обои, Ctrl+Alt+P — пауза обоев,
//! Ctrl+Alt+H — эффекты, Ctrl+Alt+M — музыка. Свой поток с RegisterHotKey: если сочетание уже занято
//! другой программой, оно просто не сработает.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    HOT_KEY_MODIFIERS, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, RegisterHotKey, UnregisterHotKey, VK_LEFT, VK_RIGHT,
};
use windows::Win32::UI::WindowsAndMessaging::{GetMessageW, MSG, PostThreadMessageW, WM_HOTKEY, WM_QUIT};

use crate::error::ResultLogExt;

static RUNNING: AtomicBool = AtomicBool::new(false);
static THREAD: AtomicU32 = AtomicU32::new(0);

const KEYS: [(i32, u32); 5] = [(1, VK_RIGHT.0 as u32), (2, VK_LEFT.0 as u32), (3, 'P' as u32), (4, 'H' as u32), (5, 'M' as u32)];

/// включить или выключить (по настройке)
pub fn sync(on: bool) {
    if on && !RUNNING.swap(true, Ordering::SeqCst) {
        std::thread::spawn(run);
    } else if !on && RUNNING.swap(false, Ordering::SeqCst) {
        let t = THREAD.swap(0, Ordering::SeqCst);
        if t != 0 {
            unsafe {
                let _ = PostThreadMessageW(t, WM_QUIT, Default::default(), Default::default());
            }
        }
    }
}

fn run() {
    unsafe {
        THREAD.store(GetCurrentThreadId(), Ordering::SeqCst);
        let mods: HOT_KEY_MODIFIERS = MOD_CONTROL | MOD_ALT | MOD_NOREPEAT;
        for (id, vk) in KEYS {
            if RegisterHotKey(None, id, mods, vk).is_err() {
                log::warn!("горячая клавиша {id} занята другой программой");
            }
        }
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            if msg.message == WM_HOTKEY {
                on_key(msg.wParam.0 as i32);
            }
        }
        for (id, _) in KEYS {
            let _ = UnregisterHotKey(None, id);
        }
    }
}

fn on_key(id: i32) {
    match id {
        1 => crate::tauri_handlers::Handlers::wallpaper_next(),
        2 => crate::tauri_handlers::Handlers::wallpaper_prev(),
        3 => super::wallpapers::toggle_pause().log_error(),
        4 => super::toggle_effects().log_error(),
        5 => {
            tauri::async_runtime::spawn(async { super::music::action("toggle", 0).await.log_error() });
        }
        _ => {}
    }
}
