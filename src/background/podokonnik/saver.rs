//! Заставка Windows (как в 5.x): копия программы `%LOCALAPPDATA%\Sugrob\Podokonnik.scr` прописана в
//! «Control Panel\Desktop\SCRNSAVE.EXE». Windows запускает её с `/s` — она будит работающий Подоконник
//! (событие Windows) и ждёт, пока заставка идёт. Сам Подоконник показывает на всех мониторах ваши обои
//! во весь экран с часами (нет обоев — ночное небо), а любое движение мыши или клавиша её убирают.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::Manager;

use crate::error::Result;

const EV_START: &str = "Local\\PodokonnikSaverStart";
const EV_ON: &str = "Local\\PodokonnikSaverOn";
const DESKTOP: &str = r"Control Panel\Desktop";

static SHOWING: AtomicBool = AtomicBool::new(false);

fn scr_path() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("Sugrob")
        .join("Podokonnik.scr")
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

// ------------------------------------------------------------------ процесс .scr

/// как нас запустили: 's' — показать заставку, 'c' — настройки, 'p' — превью (не показываем); None — не заставка
pub fn scr_mode() -> Option<char> {
    let mut args = std::env::args();
    let me = args.next()?.to_lowercase();
    if !me.ends_with(".scr") {
        return None;
    }
    let a1 = args.next().unwrap_or_default().to_lowercase();
    Some(if a1.starts_with("/p") || a1.starts_with("-p") || a1.starts_with("/l") {
        'p'
    } else if a1.starts_with("/s") || a1.starts_with("-s") {
        's'
    } else {
        'c'
    })
}

/// `.scr /s`: попросить Подоконник показать заставку и ждать, пока она идёт
pub fn scr_show_and_wait() {
    use windows::Win32::Foundation::{CloseHandle, WAIT_OBJECT_0};
    use windows::Win32::System::Threading::{
        EVENT_MODIFY_STATE, OpenEventW, SYNCHRONIZATION_SYNCHRONIZE, SetEvent, WaitForSingleObject,
    };
    use windows::core::PCWSTR;
    unsafe {
        let start = wide(EV_START);
        let Ok(ev) = OpenEventW(EVENT_MODIFY_STATE, false, PCWSTR(start.as_ptr())) else {
            return; // Подоконник не запущен — показывать некому
        };
        let _ = SetEvent(ev);
        let _ = CloseHandle(ev);
        std::thread::sleep(Duration::from_millis(1500));
        let on = wide(EV_ON);
        let Ok(on) = OpenEventW(SYNCHRONIZATION_SYNCHRONIZE, false, PCWSTR(on.as_ptr())) else { return };
        while WaitForSingleObject(on, 0) == WAIT_OBJECT_0 {
            std::thread::sleep(Duration::from_millis(300));
        }
        let _ = CloseHandle(on);
    }
}

// ------------------------------------------------------------------ в работающем Подоконнике

struct Ev(windows::Win32::Foundation::HANDLE);
unsafe impl Send for Ev {}
unsafe impl Sync for Ev {}

static ON_EVENT: std::sync::OnceLock<Ev> = std::sync::OnceLock::new();

fn set_on(on: bool) {
    use windows::Win32::System::Threading::{ResetEvent, SetEvent};
    if let Some(e) = ON_EVENT.get() {
        unsafe {
            let _ = if on { SetEvent(e.0) } else { ResetEvent(e.0) };
        }
    }
}

/// ждём сигнала от `.scr`; копию-заставку после обновления программы обновляем
pub fn start() {
    use windows::Win32::System::Threading::{CreateEventW, INFINITE, WaitForSingleObject};
    use windows::core::PCWSTR;
    refresh_copy();
    std::thread::spawn(|| unsafe {
        let on = wide(EV_ON);
        if let Ok(h) = CreateEventW(None, true, false, PCWSTR(on.as_ptr())) {
            let _ = ON_EVENT.set(Ev(h));
        }
        let start = wide(EV_START);
        let Ok(ev) = CreateEventW(None, false, false, PCWSTR(start.as_ptr())) else { return };
        loop {
            WaitForSingleObject(ev, INFINITE);
            show();
        }
    });
}

#[derive(Serialize)]
struct Page {
    /// "video" | "image" | "web" | "" (ночное небо)
    kind: String,
    path: String,
    lang: String,
}

/// показать заставку на всех мониторах
pub fn show() {
    if SHOWING.swap(true, Ordering::SeqCst) {
        return;
    }
    set_on(true);
    // 6.1.4: живые обои выключены или без файла — берём обои рабочего стола Windows, а не тёмное небо
    let (kind, path) = super::wallpapers::current_file()
        .or_else(|| windows_wallpaper().map(|p| ("image".to_string(), p)))
        .unwrap_or_default();
    // картинку без расширения (TranscodedWallpaper) или .bmp страница не откроет — кладём копию во временную папку
    let path = if kind == "image" && !has_web_image_ext(&path) {
        let tmp = std::env::temp_dir().join("pk-saver-wall.jpg");
        match std::fs::copy(&path, &tmp) {
            Ok(_) => tmp,
            Err(_) => path,
        }
    } else {
        path
    };
    let lang = crate::state::FULL_STATE.load().settings.language.clone();
    let page = Page { kind, path: path.to_string_lossy().to_string(), lang };
    let script = format!("window.__PK_SAVER = {};", serde_json::to_string(&page).unwrap_or_else(|_| "{}".into()));
    let app = crate::app::get_app_handle().clone();
    let app2 = app.clone();
    std::thread::spawn(move || {
        let mons = app2.available_monitors().unwrap_or_default();
        let mut made = Vec::new();
        for (i, m) in mons.iter().enumerate() {
            let label = format!("pk-saver-{i}");
            let b = tauri::WebviewWindowBuilder::new(&app2, &label, tauri::WebviewUrl::App("react/settings/pk/saver.html".into()))
                .title("Подоконник — заставка")
                .decorations(false)
                .shadow(false)
                .skip_taskbar(true)
                .resizable(false)
                .always_on_top(true)
                .visible(false)
                .background_color(tauri::window::Color(0, 0, 0, 255))
                .initialization_script(&script);
            match b.build() {
                Ok(w) => {
                    let _ = w.set_position(*m.position());
                    let _ = w.set_size(*m.size());
                    let _ = w.show();
                    let _ = w.set_focus();
                    made.push(label);
                }
                Err(e) => log::warn!("заставка: окно не открылось: {e}"),
            }
        }
        log::info!("заставка: показана на {} мониторах", made.len());
    });
    // любое касание мыши или клавиатуры — убрать
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(1200));
        let first = last_input();
        let began = Instant::now();
        loop {
            std::thread::sleep(Duration::from_millis(120));
            if last_input() != first || began.elapsed() > Duration::from_secs(12 * 3600) {
                break;
            }
        }
        hide(&app);
    });
}

fn has_web_image_ext(p: &std::path::Path) -> bool {
    let ext = p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    matches!(ext.as_str(), "jpg" | "jpeg" | "png" | "webp" | "gif")
}

/// обои рабочего стола Windows (то, что стоит в «Персонализации»)
fn windows_wallpaper() -> Option<PathBuf> {
    use windows::Win32::UI::WindowsAndMessaging::{
        SPI_GETDESKWALLPAPER, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW,
    };
    let mut buf = [0u16; 1024];
    unsafe {
        SystemParametersInfoW(
            SPI_GETDESKWALLPAPER,
            buf.len() as u32,
            Some(buf.as_mut_ptr() as *mut _),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
        .ok()?;
    }
    let n = buf.iter().position(|&c| c == 0).unwrap_or(0);
    let p = PathBuf::from(String::from_utf16_lossy(&buf[..n]));
    if n > 0 && p.exists() {
        return Some(p);
    }
    // слайд-шоу и обои из «Интересного» Windows хранит копией здесь
    let t = PathBuf::from(std::env::var_os("APPDATA")?).join(r"Microsoft\Windows\Themes\TranscodedWallpaper");
    t.exists().then_some(t)
}

fn hide(app: &tauri::AppHandle) {
    for (label, w) in app.webview_windows() {
        if label.starts_with("pk-saver-") {
            let _ = w.destroy();
        }
    }
    set_on(false);
    SHOWING.store(false, Ordering::SeqCst);
    log::info!("заставка: убрана");
}

fn last_input() -> u32 {
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
    let mut li = LASTINPUTINFO { cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    unsafe {
        let _ = GetLastInputInfo(&mut li);
    }
    li.dwTime
}

// ------------------------------------------------------------------ настройки

fn reg_value() -> String {
    winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
        .open_subkey(DESKTOP)
        .and_then(|k| k.get_value::<String, _>("SCRNSAVE.EXE"))
        .unwrap_or_default()
}

pub fn installed() -> bool {
    reg_value().to_lowercase().contains("podokonnik.scr")
}

fn spi(action: u32, value: u32) {
    use windows::Win32::UI::WindowsAndMessaging::{
        SPIF_SENDCHANGE, SPIF_UPDATEINIFILE, SYSTEM_PARAMETERS_INFO_ACTION, SystemParametersInfoW,
    };
    unsafe {
        let _ = SystemParametersInfoW(
            SYSTEM_PARAMETERS_INFO_ACTION(action),
            value,
            None,
            SPIF_UPDATEINIFILE | SPIF_SENDCHANGE,
        );
    }
}

const SPI_GETSCREENSAVETIMEOUT: u32 = 0x000E;
const SPI_SETSCREENSAVETIMEOUT: u32 = 0x000F;
const SPI_SETSCREENSAVEACTIVE: u32 = 0x0011;

pub fn minutes() -> u32 {
    use windows::Win32::UI::WindowsAndMessaging::{
        SYSTEM_PARAMETERS_INFO_ACTION, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW,
    };
    let mut secs: u32 = 0;
    unsafe {
        let _ = SystemParametersInfoW(
            SYSTEM_PARAMETERS_INFO_ACTION(SPI_GETSCREENSAVETIMEOUT),
            0,
            Some(&mut secs as *mut u32 as *mut _),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        );
    }
    if secs == 0 { 10 } else { (secs / 60).clamp(1, 120) }
}

/// включить/выключить заставку, через сколько минут
pub fn set(on: bool, mins: u32) -> Result<()> {
    let mins = mins.clamp(1, 120);
    if on {
        let scr = scr_path();
        if let Some(d) = scr.parent() {
            std::fs::create_dir_all(d)?;
        }
        std::fs::copy(std::env::current_exe()?, &scr)?;
        let (k, _) = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER).create_subkey(DESKTOP)?;
        k.set_value("SCRNSAVE.EXE", &short_path(&scr))?;
        spi(SPI_SETSCREENSAVETIMEOUT, mins * 60);
        spi(SPI_SETSCREENSAVEACTIVE, 1);
        log::info!("заставка: включена, {mins} мин");
    } else {
        if installed() {
            if let Ok(k) = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
                .open_subkey_with_flags(DESKTOP, winreg::enums::KEY_SET_VALUE)
            {
                let _ = k.delete_value("SCRNSAVE.EXE");
            }
            spi(SPI_SETSCREENSAVEACTIVE, 0);
        }
        let _ = std::fs::remove_file(scr_path());
        log::info!("заставка: выключена");
    }
    Ok(())
}

/// путь без пробелов (как в 5.x): «Control Panel\Desktop» его не всегда понимает
fn short_path(p: &std::path::Path) -> String {
    use windows::Win32::Storage::FileSystem::GetShortPathNameW;
    use windows::core::PCWSTR;
    let w = wide(&p.to_string_lossy());
    let mut buf = vec![0u16; 1024];
    let n = unsafe { GetShortPathNameW(PCWSTR(w.as_ptr()), Some(&mut buf)) } as usize;
    if n > 0 && n < buf.len() {
        String::from_utf16_lossy(&buf[..n])
    } else {
        p.to_string_lossy().to_string()
    }
}

/// после обновления программы (или заставки из 5.x) — обновить копию
fn refresh_copy() {
    if !installed() {
        return;
    }
    let scr = scr_path();
    let Ok(me) = std::env::current_exe() else { return };
    let size = |p: &std::path::Path| std::fs::metadata(p).map(|m| m.len()).unwrap_or(0);
    if size(&scr) != size(&me) {
        if std::fs::copy(&me, &scr).is_ok() {
            if let Ok((k, _)) = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER).create_subkey(DESKTOP) {
                let _ = k.set_value("SCRNSAVE.EXE", &short_path(&scr));
            }
            log::info!("заставка: копия обновлена");
        }
    }
}
