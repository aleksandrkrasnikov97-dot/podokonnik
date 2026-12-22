//! «Окна»: стеклянные и прозрачные окна других программ.
//!
//! Стекло — так же, как Mica For Everyone (MIT) и DWMBlurGlass/ExplorerBlurMica (LGPL-3.0) делают это
//! штатными средствами Windows, без внедрения в чужие процессы:
//!  • Windows 11 22H2+ — `DwmSetWindowAttribute(DWMWA_SYSTEMBACKDROP_TYPE)`: акрил, Mica или Mica Alt на рамке;
//!  • Windows 11 21H2 — `DWMWA_MICA_EFFECT`;
//!  • Windows 10 — `SetWindowCompositionAttribute(ACCENT_ENABLE_ACRYLICBLURBEHIND)`;
//!  • прозрачность всего окна — слой `WS_EX_LAYERED` + `SetLayeredWindowAttributes` (работает везде);
//!  • тёмный заголовок — `DWMWA_USE_IMMERSIVE_DARK_MODE`.
//!
//! В самом Проводнике — настоящее стекло, как в Подоконнике 5.x: ExplorerBlurMica (см. `ebm.rs`) делает фон
//! окон Проводника прозрачным, а под ним размытие. Эффект 4 «Стекло» — чистое размытие, как было в 5.x.
//!
//! Всё, что поменяли, запоминаем и возвращаем при выключении и выходе. Чужие окна с собственной
//! попиксельной прозрачностью (уже WS_EX_LAYERED) не трогаем.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::LazyLock;
use std::time::Duration;

use seelen_core::state::PodokonnikWindows;
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DWMWINDOWATTRIBUTE, DwmGetWindowAttribute, DwmSetWindowAttribute};
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows::Win32::System::Threading::{GetCurrentProcessId, OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW};
use windows::Win32::UI::WindowsAndMessaging::{DispatchMessageW, GA_ROOT, GWL_EXSTYLE, GWL_STYLE, GetAncestor, GetClassNameW, GetLayeredWindowAttributes, GetWindowLongPtrW, GetWindowRect, GetWindowThreadProcessId, IsWindow, IsWindowVisible, LAYERED_WINDOW_ATTRIBUTES_FLAGS, LWA_ALPHA, MSG, SMTO_ABORTIFHUNG, SendMessageTimeoutW, SetLayeredWindowAttributes, SetWindowLongPtrW, WM_NULL, WS_CAPTION, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW};
use windows::core::{s, w};

use crate::error::{Result, ResultLogExt};
use crate::utils::lock_free::TracedMutex;

static SETTINGS: LazyLock<TracedMutex<PodokonnikWindows>> = LazyLock::new(|| TracedMutex::new(load()));
/// что мы поменяли у каждого окна
static APPLIED: LazyLock<TracedMutex<HashMap<isize, Applied>>> = LazyLock::new(|| TracedMutex::new(HashMap::new()));
static EXE_CACHE: LazyLock<TracedMutex<HashMap<u32, String>>> = LazyLock::new(|| TracedMutex::new(HashMap::new()));

const DWMWA_USE_IMMERSIVE_DARK_MODE: DWMWINDOWATTRIBUTE = DWMWINDOWATTRIBUTE(20);
const DWMWA_SYSTEMBACKDROP_TYPE: DWMWINDOWATTRIBUTE = DWMWINDOWATTRIBUTE(38);
const DWMWA_MICA_EFFECT: DWMWINDOWATTRIBUTE = DWMWINDOWATTRIBUTE(1029);

#[derive(Default, Clone, Copy)]
struct Applied {
    /// слой WS_EX_LAYERED поставили мы
    layered_added: bool,
    backdrop: bool,
    mica_old: bool,
    accent: bool,
    dark: bool,
}

// ------------------------------------------------------------------ настройки

fn path() -> PathBuf {
    crate::utils::constants::SEELEN_COMMON.app_data_dir().join("podokonnik").join("windows.json")
}

fn load() -> PodokonnikWindows {
    std::fs::read_to_string(path()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

pub fn get() -> PodokonnikWindows {
    SETTINGS.lock().clone()
}

pub fn set(s: PodokonnikWindows) -> Result<()> {
    let p = path();
    if let Some(d) = p.parent() {
        std::fs::create_dir_all(d)?;
    }
    crate::utils::atomic_write_file(&p, serde_json::to_string_pretty(&s)?.as_bytes())?;
    let state = crate::state::FULL_STATE.load();
    let old_look = explorer_look(&get(), &state);
    let new_look = explorer_look(&s, &state);
    if get().sel_color != s.sel_color
        && let Err(e) = super::selcolor::apply(&s.sel_color)
    {
        log::error!("Подоконник: цвет выделения: {e:?}");
    }
    super::wobbly::set(s.wobbly);
    let xs_changed = {
        let cur = get();
        cur.old_taskbar != s.old_taskbar || cur.old_start != s.old_start || cur.old_taskbar_theme != s.old_taskbar_theme
    };
    restore_all();
    *SETTINGS.lock() = s;
    apply_all();
    if xs_changed {
        super::xstyle::refresh();
    }
    if old_look != new_look {
        // перезапуск Проводника занимает секунды — не держим окно настроек
        std::thread::spawn(move || super::ebm::set(new_look, true));
    }
    Ok(())
}

/// стекло для окон Проводника (ExplorerBlurMica): None — выключено. Оттенок — из «Оформления», как у дока
fn explorer_look(s: &PodokonnikWindows, state: &crate::state::AppSettings) -> Option<super::ebm::Look> {
    // 6.1.4: «Эффекты прозрачности» в Windows выключены — вместо размытия DWM рисует сплошной чёрный, и окна
    // Проводника становились чёрными. Тогда оставляем обычный Проводник
    if !s.glass || s.effect == 0 || !transparency_on() {
        return None;
    }
    let effect = match s.effect {
        1 => 1, // акрил
        2 => 2, // Mica
        3 => 4, // Mica Alt
        _ => 3, // стекло: чистое размытие, как в 5.x
    };
    let panel = super::xstyle::panel_look(state);
    let mica = matches!(effect, 2 | 4);
    Some(super::ebm::Look {
        effect,
        light: super::xstyle_body::explorer_tint(&panel, true, mica),
        dark: super::xstyle_body::explorer_tint(&panel, false, mica),
    })
}

/// 6.1.4: поменялось «Оформление» — оттенок стекла Проводника вслед за ним
pub fn refresh_explorer(state: &crate::state::AppSettings) {
    if let Some(look) = explorer_look(&get(), state) {
        super::ebm::update_config(&look);
    }
}

/// один раз после обновления: окна снова стеклянные, как в 5.x, — размытие вместо прозрачности всего окна
fn migrate_glass_v2() {
    let marker = path().with_file_name("glass-v2.txt");
    if marker.exists() {
        return;
    }
    if let Some(d) = marker.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let _ = std::fs::write(&marker, "1");
    if !path().exists() {
        return; // настроек ещё не было — и так возьмутся новые по умолчанию
    }
    let mut s = load();
    if s.effect != 0 {
        s.effect = 4;
    }
    s.opacity = 100;
    if let Ok(text) = serde_json::to_string_pretty(&s) {
        crate::utils::atomic_write_file(&path(), text.as_bytes()).log_error();
    }
    *SETTINGS.lock() = s;
}

/// при запуске: вернуть окна, оставшиеся невидимыми после сбоя, и применить стекло к открытым окнам
pub fn start() {
    recover_hidden();
    super::wobbly::set(get().wobbly);
    migrate_glass_v2();
    // 6.1.4: свой цвет выделения (например, после «Вернуть» из резервной копии на другом компьютере)
    let sel = get().sel_color;
    if !sel.is_empty() {
        std::thread::spawn(move || {
            if let Err(e) = super::selcolor::apply(&sel) {
                log::error!("Подоконник: цвет выделения: {e:?}");
            }
        });
    }
    let look = explorer_look(&get(), &crate::state::FULL_STATE.load());
    std::thread::spawn(move || super::ebm::set(look, false));
    std::thread::spawn(apply_all);
    start_show_hook();
}

/// Свой хук «окно показалось» на отдельном потоке: общий поток событий программы занят многим другим,
/// а окно надо спрятать в первые же миллисекунды, иначе оно успевает показаться целиком.
fn start_show_hook() {
    use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook};
    use windows::Win32::UI::WindowsAndMessaging::{
        EVENT_OBJECT_SHOW, GetMessageW, OBJID_WINDOW, TranslateMessage, WINEVENT_OUTOFCONTEXT, WINEVENT_SKIPOWNPROCESS,
    };
    unsafe extern "system" fn cb(_: HWINEVENTHOOK, _: u32, h: HWND, id_object: i32, id_child: i32, _: u32, _: u32) {
        if id_object == OBJID_WINDOW.0 && id_child == 0 && !h.is_invalid() {
            on_shown(h.0 as isize, true);
        }
    }
    std::thread::spawn(|| unsafe {
        let hook = SetWinEventHook(
            EVENT_OBJECT_SHOW,
            EVENT_OBJECT_SHOW,
            None,
            Some(cb),
            0,
            0,
            WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
        );
        if hook.is_invalid() {
            log::warn!("окна: хук показа окон не поставился");
            return;
        }
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    });
}

/// после сна: применить стекло заново (окна могли пересоздаться)
pub fn reapply() {
    if get().glass {
        std::thread::spawn(apply_all);
    }
}

/// при выходе: всё как было
pub fn stop() {
    restore_all();
}

/// событие от хука окон: окно показалось (`opened`) или вернулось на экран (смена рабочего стола и т. п.)
pub fn on_shown(h: isize, opened: bool) {
    let s = get();
    let _ = opened;
    if !s.glass {
        return;
    }
    if s.glass && eligible(h, &s).is_some() {
        // не на потоке хука: зависшее окно не должно задерживать всё остальное
        std::thread::spawn(move || {
            if !responsive(h) {
                return;
            }
            apply(h, &s);
            // некоторые программы сами переставляют свои атрибуты сразу после показа
            std::thread::sleep(Duration::from_millis(400));
            let s = get();
            if s.glass {
                apply(h, &s);
            }
        });
    }
}

pub fn on_destroyed(h: isize) {
    APPLIED.lock().remove(&h);
}

// ------------------------------------------------------------------ какие окна трогаем

struct Elig {
    /// можно менять прозрачность (окно не было слоистым само)
    can_alpha: bool,
    /// окно Проводника: стекло в нём делает ExplorerBlurMica
    explorer: bool,
}

fn hwnd(h: isize) -> HWND {
    HWND(h as *mut core::ffi::c_void)
}

fn eligible(h: isize, s: &PodokonnikWindows) -> Option<Elig> {
    unsafe {
        let w = hwnd(h);
        if !IsWindow(Some(w)).as_bool() || !IsWindowVisible(w).as_bool() || GetAncestor(w, GA_ROOT) != w {
            return None;
        }
        let style = GetWindowLongPtrW(w, GWL_STYLE) as u32;
        let ex = GetWindowLongPtrW(w, GWL_EXSTYLE) as u32;
        if style & WS_CAPTION.0 != WS_CAPTION.0 || ex & (WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0) != 0 {
            return None;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(w, Some(&mut pid));
        if pid == 0 || pid == GetCurrentProcessId() {
            return None;
        }
        let mut cloaked = 0u32;
        if DwmGetWindowAttribute(w, DWMWA_CLOAKED, &mut cloaked as *mut _ as *mut _, 4).is_ok() && cloaked != 0 {
            return None;
        }
        let mut r = RECT::default();
        if GetWindowRect(w, &mut r).is_err() || r.right - r.left < 120 || r.bottom - r.top < 80 {
            return None;
        }
        let mut buf = [0u16; 128];
        let n = GetClassNameW(w, &mut buf) as usize;
        let class = String::from_utf16_lossy(&buf[..n]);
        if matches!(class.as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" | "Windows.UI.Core.CoreWindow") {
            return None;
        }
        let exe = exe_name(pid);
        if s.exclude.iter().any(|x| !x.is_empty() && x.trim().eq_ignore_ascii_case(&exe)) {
            return None;
        }
        // окна, которые сами прозрачные (попиксельно), и UWP-рамки прозрачностью не трогаем
        let layered_by_app = ex & WS_EX_LAYERED.0 != 0 && !APPLIED.lock().get(&h).is_some_and(|a| a.layered_added);
        Some(Elig { can_alpha: !layered_by_app && class != "ApplicationFrameWindow", explorer: exe == "explorer.exe" })
    }
}

/// окно отвечает (не зависло) — тогда можно слать ему сообщения
pub(super) fn responsive(h: isize) -> bool {
    unsafe {
        let mut res = 0usize;
        SendMessageTimeoutW(hwnd(h), WM_NULL, WPARAM(0), LPARAM(0), SMTO_ABORTIFHUNG, 150, Some(&mut res)).0 != 0
    }
}

pub(super) fn exe_name(pid: u32) -> String {
    if let Some(n) = EXE_CACHE.lock().get(&pid) {
        return n.clone();
    }
    let name = unsafe {
        OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid)
            .ok()
            .and_then(|hp| {
                let mut buf = [0u16; 512];
                let mut len = buf.len() as u32;
                let ok = QueryFullProcessImageNameW(hp, PROCESS_NAME_WIN32, windows::core::PWSTR(buf.as_mut_ptr()), &mut len).is_ok();
                let _ = windows::Win32::Foundation::CloseHandle(hp);
                ok.then(|| String::from_utf16_lossy(&buf[..len as usize]))
            })
            .map(|p| p.rsplit(['\\', '/']).next().unwrap_or_default().to_lowercase())
            .unwrap_or_default()
    };
    let mut c = EXE_CACHE.lock();
    if c.len() > 512 {
        c.clear();
    }
    c.insert(pid, name.clone());
    name
}

pub(super) fn build() -> u32 {
    static B: LazyLock<u32> = LazyLock::new(|| {
        use winreg::RegKey;
        use winreg::enums::HKEY_LOCAL_MACHINE;
        RegKey::predef(HKEY_LOCAL_MACHINE)
            .open_subkey(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion")
            .ok()
            .and_then(|k| k.get_value::<String, _>("CurrentBuildNumber").ok())
            .and_then(|v| v.trim().parse().ok())
            .unwrap_or(19045)
    });
    *B
}

// ------------------------------------------------------------------ стекло

fn apply_all() {
    let s = get();
    if !s.glass {
        return;
    }
    for h in top_windows() {
        if eligible(h, &s).is_some() && responsive(h) {
            apply(h, &s);
        }
    }
}

fn top_windows() -> Vec<isize> {
    unsafe extern "system" fn cb(h: HWND, lp: LPARAM) -> windows::core::BOOL {
        let v = unsafe { &mut *(lp.0 as *mut Vec<isize>) };
        v.push(h.0 as isize);
        true.into()
    }
    let mut v: Vec<isize> = Vec::new();
    unsafe {
        let _ = windows::Win32::UI::WindowsAndMessaging::EnumWindows(Some(cb), LPARAM(&mut v as *mut _ as isize));
    }
    v
}

/// поставить стекло окну по настройкам
fn apply(h: isize, s: &PodokonnikWindows) {
    if !s.glass {
        // стекло выключено — после анимации просто вернуть окну полную видимость
        set_alpha(h, None);
        return;
    }
    let Some(e) = eligible(h, s) else { return };
    if e.explorer && s.effect != 0 {
        // окна Проводника — настоящее стекло от ExplorerBlurMica; своё сверху не ставим, только тёмный заголовок
        if s.dark_titles {
            let v: i32 = 1;
            let ok = unsafe { DwmSetWindowAttribute(hwnd(h), DWMWA_USE_IMMERSIVE_DARK_MODE, &v as *const _ as *const _, 4).is_ok() };
            APPLIED.lock().entry(h).or_default().dark |= ok;
        }
        set_alpha(h, None);
        return;
    }
    let w = hwnd(h);
    let mut a = APPLIED.lock().get(&h).copied().unwrap_or_default();
    unsafe {
        let b = build();
        if s.effect > 0 {
            if b >= 22621 {
                let v: i32 = match s.effect {
                    2 => 2, // Mica
                    3 => 4, // Mica Alt (вкладки)
                    _ => 3, // акрил (и «Стекло»: ближе всего к размытию)
                };
                a.backdrop |= DwmSetWindowAttribute(w, DWMWA_SYSTEMBACKDROP_TYPE, &v as *const _ as *const _, 4).is_ok();
            } else if b >= 22000 {
                let v: i32 = 1;
                a.mica_old |= DwmSetWindowAttribute(w, DWMWA_MICA_EFFECT, &v as *const _ as *const _, 4).is_ok();
            } else {
                // Windows 10: акриловое размытие позади окна
                let tint: u32 = if s.dark_titles { 0x6020_2020 } else { 0x40F0_F0F0 };
                // «Стекло» — чистое размытие (ACCENT_ENABLE_BLURBEHIND), остальное — акрил
                let state = if s.effect == 4 { 3 } else { 4 };
                a.accent |= set_accent(w, state, tint);
            }
        }
        if s.dark_titles {
            let v: i32 = 1;
            a.dark |= DwmSetWindowAttribute(w, DWMWA_USE_IMMERSIVE_DARK_MODE, &v as *const _ as *const _, 4).is_ok();
        }
    }
    APPLIED.lock().insert(h, a);
    if e.can_alpha && s.opacity < 100 {
        set_alpha(h, Some(alpha_of(s)));
    } else {
        set_alpha(h, None);
    }
}

fn alpha_of(s: &PodokonnikWindows) -> u8 {
    ((s.opacity.clamp(40, 100) as f32 / 100.0) * 255.0).round() as u8
}

/// прозрачность окна: Some — поставить (слой добавим сами), None — убрать то, что ставили мы.
/// Замок держим только пока решаем: сами вызовы шлют сообщения чужому окну.
fn set_alpha(h: isize, alpha: Option<u8>) {
    let w = hwnd(h);
    let ex = unsafe { GetWindowLongPtrW(w, GWL_EXSTYLE) as u32 };
    // что сделать: (добавить слой, поставить прозрачность, убрать слой)
    let plan = {
        let mut apl = APPLIED.lock();
        let a = apl.entry(h).or_default();
        match alpha {
            Some(v) => {
                if ex & WS_EX_LAYERED.0 == 0 {
                    a.layered_added = true;
                    Some((true, v, false))
                } else if a.layered_added {
                    Some((false, v, false))
                } else {
                    None // слоистое само по себе — не наше
                }
            }
            None if a.layered_added => {
                a.layered_added = false;
                Some((false, 255, true))
            }
            None => None,
        }
    };
    let Some((add, v, remove)) = plan else { return };
    unsafe {
        if add {
            SetWindowLongPtrW(w, GWL_EXSTYLE, (ex | WS_EX_LAYERED.0) as isize);
        }
        let _ = SetLayeredWindowAttributes(w, COLORREF(0), v, LWA_ALPHA);
        if remove {
            let ex = GetWindowLongPtrW(w, GWL_EXSTYLE) as u32;
            SetWindowLongPtrW(w, GWL_EXSTYLE, (ex & !WS_EX_LAYERED.0) as isize);
        }
    }
}

fn restore_all() {
    let list: Vec<(isize, Applied)> = APPLIED.lock().iter().map(|(h, a)| (*h, *a)).collect();
    for (h, a) in list {
        let w = hwnd(h);
        unsafe {
            if !IsWindow(Some(w)).as_bool() {
                continue;
            }
            if a.backdrop {
                let v: i32 = 0; // как решит сама программа
                let _ = DwmSetWindowAttribute(w, DWMWA_SYSTEMBACKDROP_TYPE, &v as *const _ as *const _, 4);
            }
            if a.mica_old {
                let v: i32 = 0;
                let _ = DwmSetWindowAttribute(w, DWMWA_MICA_EFFECT, &v as *const _ as *const _, 4);
            }
            if a.accent {
                set_accent(w, 0, 0);
            }
            if a.dark {
                let v: i32 = 0;
                let _ = DwmSetWindowAttribute(w, DWMWA_USE_IMMERSIVE_DARK_MODE, &v as *const _ as *const _, 4);
            }
        }
        if responsive(h) {
            set_alpha(h, None);
        }
    }
    APPLIED.lock().clear();
}

/// SetWindowCompositionAttribute — недокументированная, но с Windows 10 ей пользуются TranslucentTB и другие
pub(crate) fn set_accent(w: HWND, state: u32, tint: u32) -> bool {
    #[repr(C)]
    struct AccentPolicy {
        state: u32,
        flags: u32,
        color: u32,
        anim: u32,
    }
    #[repr(C)]
    struct WinCompAttrData {
        attr: u32,
        data: *mut core::ffi::c_void,
        size: usize,
    }
    type Swca = unsafe extern "system" fn(HWND, *mut WinCompAttrData) -> i32;
    unsafe {
        let Ok(user32) = GetModuleHandleW(w!("user32.dll")) else { return false };
        let Some(f) = GetProcAddress(user32, s!("SetWindowCompositionAttribute")) else { return false };
        let f: Swca = std::mem::transmute(f);
        let mut policy = AccentPolicy { state, flags: 2, color: tint, anim: 0 };
        let mut data = WinCompAttrData {
            attr: 19, // WCA_ACCENT_POLICY
            data: &mut policy as *mut _ as *mut _,
            size: std::mem::size_of::<AccentPolicy>(),
        };
        f(w, &mut data) != 0
    }
}

// ------------------------------------------------------------------ окна, спрятанные анимацией прошлых версий

/// список окон, которые прятала анимация появления из 6.0.20–6.0.23 (если программа упала — вернём при запуске)
fn hidden_file() -> PathBuf {
    std::env::temp_dir().join("podokonnik-anim-hidden.txt")
}

/// 6.1.4: «желейные» окна прячут настоящее окно, пока колышется его картинка; при сбое программы окно вернёт
/// recover_hidden при следующем запуске
pub(super) fn mark_hidden(h: isize, on: bool) {
    static LOCK: TracedMutex<()> = TracedMutex::new(());
    let _g = LOCK.lock();
    let p = hidden_file();
    let mut list: Vec<String> = std::fs::read_to_string(&p).unwrap_or_default().lines().map(|l| l.trim().to_string()).collect();
    list.retain(|l| !l.is_empty() && *l != h.to_string());
    if on {
        list.push(h.to_string());
    }
    if list.is_empty() {
        let _ = std::fs::remove_file(&p);
    } else {
        let _ = std::fs::write(&p, list.join("\n"));
    }
}

fn recover_hidden() {
    let p = hidden_file();
    for l in std::fs::read_to_string(&p).unwrap_or_default().lines() {
        let Ok(h) = l.trim().parse::<isize>() else { continue };
        let w = hwnd(h);
        unsafe {
            if !IsWindow(Some(w)).as_bool() {
                continue;
            }
            let mut a = 0u8;
            let mut flags = LAYERED_WINDOW_ATTRIBUTES_FLAGS(0);
            if GetLayeredWindowAttributes(w, None, Some(&mut a as *mut u8), Some(&mut flags as *mut _)).is_ok() && a < 10 {
                let _ = SetLayeredWindowAttributes(w, COLORREF(0), 255, LWA_ALPHA);
                let ex = GetWindowLongPtrW(w, GWL_EXSTYLE) as u32;
                SetWindowLongPtrW(w, GWL_EXSTYLE, (ex & !WS_EX_LAYERED.0) as isize);
            }
        }
    }
    let _ = std::fs::remove_file(p);
}

// ------------------------------------------------------------------ размытие под «Пуском»

/// размытие Windows сейчас рисуется: включены «Эффекты прозрачности» и не включена экономия заряда
/// 6.1.4: размытие Windows под окнами Подоконника (меню «Пуск», виджеты). На Windows 11 24H2 и новее
/// (сборки 26100+) старое размытие «accent blur behind» под окнами WebView2 рисуется сплошным чёрным,
/// а обрезка формы окна не всегда срабатывает — за меню и виджетами были чёрные прямоугольники и углы.
/// Там размытие не включаем: окна остаются прозрачными, а стекло рисует сама страница.
pub(crate) fn dwm_blur_ok() -> bool {
    build() < 26100 && blur_available()
}

/// «Эффекты прозрачности» в параметрах Windows
fn transparency_on() -> bool {
    winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
        .open_subkey("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize")
        .and_then(|k| k.get_value::<u32, _>("EnableTransparency"))
        .map(|v| v != 0)
        .unwrap_or(true)
}

pub(crate) fn blur_available() -> bool {
    use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
    if !transparency_on() {
        return false;
    }
    let mut ps = SYSTEM_POWER_STATUS::default();
    let saver = unsafe { GetSystemPowerStatus(&mut ps).is_ok() } && ps.SystemStatusFlag == 1;
    !saver
}

/// Подоконник 6.0.9: под меню «Пуск» — настоящее размытие рабочего стола (как в 5.x), а не просто
/// полупрозрачная заливка, которая на светлой теме выглядела белой. Размытие Windows (accent «blur behind»)
/// работает и на Windows 10, и на 11. Окно меню на 10 px больше самой панели (место под тень), поэтому
/// окно обрезаем по форме панели — скруглённым прямоугольником; на весь экран — без обрезки.
/// 6.1.4: форма панели «Пуска», которую сообщает сама страница (x, y, ширина, высота, радиус — пиксели окна).
/// Раньше отступ и скругление были зашиты под масштаб 100 %: при 125–150 % и при своём скруглении
/// размытие вылезало за панель — за меню был тёмный прямоугольник.
static START_MENU_SHAPE: std::sync::Mutex<Option<(i32, i32, i32, i32, i32)>> = std::sync::Mutex::new(None);

pub fn set_start_menu_shape(x: i32, y: i32, w: i32, h: i32, radius: i32) {
    if let Ok(mut s) = START_MENU_SHAPE.lock() {
        *s = Some((x, y, w.max(1), h.max(1), radius.max(0)));
    }
}

pub fn start_menu_blur(h: isize) {
    use windows::Win32::Graphics::Gdi::{CreateRectRgn, CreateRoundRectRgn, HRGN, SetWindowRgn};
    use windows::Win32::UI::HiDpi::GetDpiForWindow;
    std::thread::spawn(move || {
        let w = hwnd(h);
        let mut last: Option<((i32, i32, i32, i32), Option<(i32, i32, i32, i32, i32)>)> = None;
        let mut accent = false;
        let mut tick = 0u32;
        loop {
            std::thread::sleep(Duration::from_millis(100));
            unsafe {
                if !IsWindow(Some(w)).as_bool() {
                    break;
                }
                if !IsWindowVisible(w).as_bool() {
                    continue;
                }
                let mut r = RECT::default();
                if GetWindowRect(w, &mut r).is_err() {
                    continue;
                }
                // 6.1.2: когда в Windows выключены «Эффекты прозрачности» (или включена экономия заряда),
                // DWM вместо размытия рисует сплошной чёрный фон. Тогда размытие не включаем (или снимаем).
                if tick % 20 == 0 {
                    let want = dwm_blur_ok();
                    if want && !accent {
                        accent = set_accent(w, 3, 0);
                    } else if !want && accent {
                        set_accent(w, 0, 0);
                        accent = false;
                    }
                }
                tick = tick.wrapping_add(1);
                if !accent {
                    // без размытия обрезать окно незачем — вокруг панели и так прозрачно
                    if last.is_some() {
                        let _ = SetWindowRgn(w, None, true);
                        last = None;
                    }
                    continue;
                }
                let shape = START_MENU_SHAPE.lock().ok().and_then(|s| *s);
                let key = ((r.left, r.top, r.right, r.bottom), shape);
                if last == Some(key) {
                    continue;
                }
                last = Some(key);
                let (ww, wh) = (r.right - r.left, r.bottom - r.top);
                let rgn: HRGN = match shape {
                    // радиус 0 — меню во весь экран
                    Some((x, y, sw, sh, 0)) => CreateRectRgn(x, y, x + sw, y + sh),
                    Some((x, y, sw, sh, rad)) => CreateRoundRectRgn(x, y, x + sw + 1, y + sh + 1, rad * 2, rad * 2),
                    None => {
                        // страница ещё не сообщила форму — считаем по масштабу окна (отступ 10, радиус ~16 CSS px)
                        let k = GetDpiForWindow(w).max(96) as f32 / 96.0;
                        let pad = (10.0 * k).round() as i32;
                        let rad = (32.0 * k).round() as i32;
                        CreateRoundRectRgn(pad, pad, ww - pad + 1, wh - pad + 1, rad, rad)
                    }
                };
                let _ = SetWindowRgn(w, Some(rgn), true);
            }
        }
    });
}
