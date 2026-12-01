//! «Окна»: стеклянные и прозрачные окна других программ и анимация появления окон (как на Mac).
//!
//! Стекло — так же, как Mica For Everyone (MIT) и DWMBlurGlass/ExplorerBlurMica (LGPL-3.0) делают это
//! штатными средствами Windows, без внедрения в чужие процессы:
//!  • Windows 11 22H2+ — `DwmSetWindowAttribute(DWMWA_SYSTEMBACKDROP_TYPE)`: акрил, Mica или Mica Alt на рамке;
//!  • Windows 11 21H2 — `DWMWA_MICA_EFFECT`;
//!  • Windows 10 — `SetWindowCompositionAttribute(ACCENT_ENABLE_ACRYLICBLURBEHIND)`;
//!  • прозрачность всего окна — слой `WS_EX_LAYERED` + `SetLayeredWindowAttributes` (работает везде);
//!  • тёмный заголовок — `DWMWA_USE_IMMERSIVE_DARK_MODE`.
//!
//! Анимация появления — как в WobblyWindows: окно на миг делаем невидимым (alpha 0), снимаем его картинку
//! (`PrintWindow`, `PW_RENDERFULLCONTENT`), проигрываем увеличение/проявление в своём прозрачном окне поверх
//! (`UpdateLayeredWindow`) и показываем настоящее окно. Сторож возвращает окно, даже если что-то зависло.
//!
//! Всё, что поменяли, запоминаем и возвращаем при выключении и выходе. Чужие окна с собственной
//! попиксельной прозрачностью (уже WS_EX_LAYERED) не трогаем.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::LazyLock;
use std::time::{Duration, Instant};

use seelen_core::state::PodokonnikWindows;
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, POINT, RECT, SIZE, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DWMWINDOWATTRIBUTE, DwmGetWindowAttribute, DwmSetWindowAttribute,
};
use windows::Win32::Graphics::Gdi::{
    AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION, CreateCompatibleDC, CreateDIBSection,
    COLORONCOLOR, DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC, HALFTONE, HBITMAP, HDC, HGDIOBJ, ReleaseDC, SRCCOPY,
    SelectObject, SetStretchBltMode, StretchBlt,
};
use windows::Win32::Storage::Xps::{PRINT_WINDOW_FLAGS, PrintWindow};
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows::Win32::System::Threading::{
    GetCurrentProcessId, OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
    QueryFullProcessImageNameW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, DispatchMessageW, GA_ROOT, GWL_EXSTYLE, GWL_STYLE, GetAncestor,
    GetClassNameW, GetLayeredWindowAttributes, GetWindowLongPtrW, GetWindowRect, GetWindowThreadProcessId,
    IsHungAppWindow, IsWindow, IsWindowVisible, LAYERED_WINDOW_ATTRIBUTES_FLAGS, LWA_ALPHA, MSG, PM_REMOVE, PeekMessageW,
    SMTO_ABORTIFHUNG, SW_SHOWNOACTIVATE, SendMessageTimeoutW, SetLayeredWindowAttributes, SetWindowLongPtrW,
    ShowWindow, ULW_ALPHA, UpdateLayeredWindow, WM_NULL, WS_CAPTION, WS_EX_LAYERED, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};
use windows::core::{PCWSTR, s, w};

use crate::error::Result;
use crate::utils::lock_free::TracedMutex;

static SETTINGS: LazyLock<TracedMutex<PodokonnikWindows>> = LazyLock::new(|| TracedMutex::new(load()));
/// что мы поменяли у каждого окна
static APPLIED: LazyLock<TracedMutex<HashMap<isize, Applied>>> = LazyLock::new(|| TracedMutex::new(HashMap::new()));
/// окна, которые сейчас проигрывают появление
static ANIMATING: LazyLock<TracedMutex<HashSet<isize>>> = LazyLock::new(|| TracedMutex::new(HashSet::new()));
static EXE_CACHE: LazyLock<TracedMutex<HashMap<u32, String>>> = LazyLock::new(|| TracedMutex::new(HashMap::new()));

const DWMWA_USE_IMMERSIVE_DARK_MODE: DWMWINDOWATTRIBUTE = DWMWINDOWATTRIBUTE(20);
const DWMWA_SYSTEMBACKDROP_TYPE: DWMWINDOWATTRIBUTE = DWMWINDOWATTRIBUTE(38);
const DWMWA_MICA_EFFECT: DWMWINDOWATTRIBUTE = DWMWINDOWATTRIBUTE(1029);
const PW_RENDERFULLCONTENT: u32 = 2;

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
    std::fs::write(&p, serde_json::to_string_pretty(&s)?)?;
    restore_all();
    *SETTINGS.lock() = s;
    apply_all();
    Ok(())
}

/// при запуске: вернуть окна, оставшиеся невидимыми после сбоя, и применить стекло к открытым окнам
pub fn start() {
    recover_hidden();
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

/// при выходе: всё как было
pub fn stop() {
    restore_all();
}

/// событие от хука окон: окно показалось (`opened`) или вернулось на экран (смена рабочего стола и т. п.)
pub fn on_shown(h: isize, opened: bool) {
    let s = get();
    if !s.glass && s.anim == 0 {
        return;
    }
    if opened && s.anim > 0 && eligible(h, &s).is_some_and(|e| e.can_alpha) && !ANIMATING.lock().contains(&h) {
        ANIMATING.lock().insert(h);
        std::thread::spawn(move || {
            animate(h, &s);
            ANIMATING.lock().remove(&h);
        });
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
        Some(Elig { can_alpha: !layered_by_app && class != "ApplicationFrameWindow" })
    }
}

/// окно отвечает (не зависло) — тогда можно слать ему сообщения
fn responsive(h: isize) -> bool {
    unsafe {
        let mut res = 0usize;
        SendMessageTimeoutW(hwnd(h), WM_NULL, WPARAM(0), LPARAM(0), SMTO_ABORTIFHUNG, 150, Some(&mut res)).0 != 0
    }
}

fn exe_name(pid: u32) -> String {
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

fn build() -> u32 {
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
    let w = hwnd(h);
    let mut a = APPLIED.lock().get(&h).copied().unwrap_or_default();
    unsafe {
        let b = build();
        if s.effect > 0 {
            if b >= 22621 {
                let v: i32 = match s.effect {
                    2 => 2, // Mica
                    3 => 4, // Mica Alt (вкладки)
                    _ => 3, // акрил
                };
                a.backdrop |= DwmSetWindowAttribute(w, DWMWA_SYSTEMBACKDROP_TYPE, &v as *const _ as *const _, 4).is_ok();
            } else if b >= 22000 {
                let v: i32 = 1;
                a.mica_old |= DwmSetWindowAttribute(w, DWMWA_MICA_EFFECT, &v as *const _ as *const _, 4).is_ok();
            } else {
                // Windows 10: акриловое размытие позади окна
                let tint: u32 = if s.dark_titles { 0x6020_2020 } else { 0x40F0_F0F0 };
                a.accent |= set_accent(w, 4, tint);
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
fn set_accent(w: HWND, state: u32, tint: u32) -> bool {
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

// ------------------------------------------------------------------ анимация появления

/// список окон, спрятанных на время анимации (на случай сбоя — вернём при следующем запуске)
fn hidden_file() -> PathBuf {
    std::env::temp_dir().join("podokonnik-anim-hidden.txt")
}

fn mark_hidden(h: isize, on: bool) {
    let p = hidden_file();
    let mut list: Vec<isize> = std::fs::read_to_string(&p)
        .unwrap_or_default()
        .lines()
        .filter_map(|l| l.trim().parse().ok())
        .collect();
    list.retain(|x| *x != h);
    if on {
        list.push(h);
    }
    let _ = std::fs::write(&p, list.iter().map(|x| x.to_string()).collect::<Vec<_>>().join("\n"));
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

/// масштаб, прозрачность и сдвиг вниз (в долях высоты) на шаге t ∈ 0..1
fn curve(style: i32, t: f32) -> (f32, f32, f32) {
    let t = t.clamp(0.0, 1.0);
    let ease_out = 1.0 - (1.0 - t).powi(3);
    match style {
        // «Растворение»: только проявляется
        2 => (1.0, ease_out, 0.0),
        // «Всплытие»: выезжает снизу
        3 => (0.97 + 0.03 * ease_out, ease_out, 0.06 * (1.0 - ease_out)),
        // «Пружина»: увеличивается с лёгким перелётом
        4 => {
            let c1 = 1.70158 * 1.2;
            let c3 = c1 + 1.0;
            let back = 1.0 + c3 * (t - 1.0).powi(3) + c1 * (t - 1.0).powi(2);
            (0.8 + 0.2 * back, (t * 3.0).min(1.0), 0.0)
        }
        // «Как на Mac»: вырастает из чуть меньшего и проявляется
        _ => (0.86 + 0.14 * ease_out, ease_out, 0.0),
    }
}

fn animate(h: isize, s: &PodokonnikWindows) {
    // зависшее окно не трогаем (IsHungAppWindow не ждёт ответа окна)
    if unsafe { IsHungAppWindow(hwnd(h)).as_bool() } {
        return;
    }
    // 1) сразу спрятать (alpha 0) — без пауз, иначе окно успевает показаться целиком и «моргает».
    //    Сторож вернёт окно через 1,5 с при любом сбое.
    set_alpha(h, Some(0));
    mark_hidden(h, true);
    let done = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    {
        let done = done.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(1500));
            if !done.load(std::sync::atomic::Ordering::SeqCst) {
                let s = get();
                apply(h, &s);
                set_alpha_final(h, &s);
                mark_hidden(h, false);
            }
        });
    }
    // 2) снять картинку и проиграть появление
    let ok = unsafe { play(h, s) };
    // 3) показать настоящее окно
    done.store(true, std::sync::atomic::Ordering::SeqCst);
    apply(h, s);
    set_alpha_final(h, s);
    mark_hidden(h, false);
    if !ok {
        log::trace!("окно {h:x}: анимация не вышла — показали сразу");
    }
}

/// после анимации: стекло включено — его прозрачность, иначе — полностью видно
fn set_alpha_final(h: isize, s: &PodokonnikWindows) {
    if s.glass && s.opacity < 100 && eligible(h, s).is_some_and(|e| e.can_alpha) {
        set_alpha(h, Some(alpha_of(s)));
    } else {
        set_alpha(h, None);
    }
}

unsafe fn play(h: isize, s: &PodokonnikWindows) -> bool {
    let w = hwnd(h);
    unsafe {
        let mut wr = RECT::default();
        if GetWindowRect(w, &mut wr).is_err() {
            return false;
        }
        // видимая рамка без невидимых краёв
        let mut fr = wr;
        let _ = DwmGetWindowAttribute(w, DWMWA_EXTENDED_FRAME_BOUNDS, &mut fr as *mut _ as *mut _, std::mem::size_of::<RECT>() as u32);
        if fr.right - fr.left < 50 || fr.bottom - fr.top < 50 || fr.left < wr.left - 2 || fr.top < wr.top - 2 {
            fr = wr;
        }
        let (ww, wh) = (wr.right - wr.left, wr.bottom - wr.top);
        let (fw, fh) = (fr.right - fr.left, fr.bottom - fr.top);
        if ww <= 0 || wh <= 0 || (ww as i64 * wh as i64) > 40_000_000 {
            return false;
        }
        let screen = GetDC(None);
        let cap = Dib::new(screen, ww, wh);
        let frame = Dib::new(screen, fw, fh);
        let out = Dib::new(screen, fw, fh);
        let (Some(cap), Some(frame), Some(out)) = (cap, frame, out) else {
            ReleaseDC(None, screen);
            return false;
        };
        // только что показанное окно могло ещё не нарисоваться — тогда пробуем ещё пару раз
        let mut printed = false;
        for attempt in 0..3 {
            printed = PrintWindow(w, cap.dc, PRINT_WINDOW_FLAGS(PW_RENDERFULLCONTENT)).as_bool();
            if !printed || !cap.looks_blank() {
                break;
            }
            if attempt < 2 {
                std::thread::sleep(Duration::from_millis(35));
            }
        }
        if !printed {
            ReleaseDC(None, screen);
            return false;
        }
        // вырезать видимую рамку
        let _ = StretchBlt(frame.dc, 0, 0, fw, fh, Some(cap.dc), fr.left - wr.left, fr.top - wr.top, fw, fh, SRCCOPY);
        drop(cap);

        let ov = match CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            w!("Static"),
            PCWSTR::null(),
            WS_POPUP,
            fr.left,
            fr.top,
            fw,
            fh,
            None,
            None,
            None,
            None,
        ) {
            Ok(o) => o,
            Err(_) => {
                ReleaseDC(None, screen);
                return false;
            }
        };
        let ms = s.anim_ms.clamp(100, 800) as f32;
        let start = Instant::now();
        let mut shown = false;
        loop {
            let t = start.elapsed().as_secs_f32() * 1000.0 / ms;
            let (k, a, dy) = curve(s.anim, t);
            let sw = ((fw as f32 * k).round() as i32).max(1);
            let sh = ((fh as f32 * k).round() as i32).max(1);
            let x = fr.left + (fw - sw) / 2;
            let y = fr.top + (fh - sh) / 2 + (dy * fh as f32) as i32;
            // во время движения — быстрое масштабирование (кадры ровнее), в конце — сглаженное
            SetStretchBltMode(out.dc, if k > 0.985 { HALFTONE } else { COLORONCOLOR });
            let _ = StretchBlt(out.dc, 0, 0, sw, sh, Some(frame.dc), 0, 0, fw, fh, SRCCOPY);
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                BlendFlags: 0,
                SourceConstantAlpha: (a.clamp(0.0, 1.0) * 255.0) as u8,
                AlphaFormat: 0,
            };
            let _ = UpdateLayeredWindow(
                ov,
                Some(screen),
                Some(&POINT { x, y }),
                Some(&SIZE { cx: sw, cy: sh }),
                Some(out.dc),
                Some(&POINT { x: 0, y: 0 }),
                COLORREF(0),
                Some(&blend),
                ULW_ALPHA,
            );
            if !shown {
                let _ = ShowWindow(ov, SW_SHOWNOACTIVATE);
                shown = true;
            }
            let mut msg = MSG::default();
            while PeekMessageW(&mut msg, Some(ov), 0, 0, PM_REMOVE).as_bool() {
                DispatchMessageW(&msg);
            }
            if t >= 1.0 {
                break;
            }
            std::thread::sleep(Duration::from_millis(8));
        }
        // настоящее окно — сначала показать, потом убрать картинку (без мигания)
        apply(h, s);
        set_alpha_final(h, s);
        std::thread::sleep(Duration::from_millis(16));
        let _ = DestroyWindow(ov);
        ReleaseDC(None, screen);
        true
    }
}

/// картинка в памяти (32 бита) со своим DC
struct Dib {
    dc: HDC,
    bmp: HBITMAP,
    old: HGDIOBJ,
    bits: *mut u32,
    w: i32,
    h: i32,
}

impl Dib {
    unsafe fn new(screen: HDC, w: i32, h: i32) -> Option<Self> {
        unsafe {
            let dc = CreateCompatibleDC(Some(screen));
            if dc.is_invalid() {
                return None;
            }
            let bi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: w,
                    biHeight: -h,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut bits = std::ptr::null_mut();
            let Ok(bmp) = CreateDIBSection(Some(dc), &bi, DIB_RGB_COLORS, &mut bits, None, 0) else {
                let _ = DeleteDC(dc);
                return None;
            };
            let old = SelectObject(dc, bmp.into());
            Some(Self { dc, bmp, old, bits: bits as *mut u32, w, h })
        }
    }
}

impl Dib {
    /// картинка пустая: все пиксели на сетке 8×8 одного цвета
    fn looks_blank(&self) -> bool {
        if self.bits.is_null() || self.w <= 0 || self.h <= 0 {
            return true;
        }
        let px = unsafe { std::slice::from_raw_parts(self.bits, (self.w * self.h) as usize) };
        let first = px[(self.h / 2 * self.w + self.w / 2) as usize] & 0x00FF_FFFF;
        for gy in 1..8 {
            for gx in 1..8 {
                let (x, y) = (self.w * gx / 8, self.h * gy / 8);
                if px[(y * self.w + x) as usize] & 0x00FF_FFFF != first {
                    return false;
                }
            }
        }
        true
    }
}

impl Drop for Dib {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            let _ = DeleteObject(self.bmp.into());
            let _ = DeleteDC(self.dc);
        }
    }
}
