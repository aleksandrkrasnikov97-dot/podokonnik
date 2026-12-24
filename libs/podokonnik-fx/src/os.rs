//! Windows: прозрачное окно поверх всего, сбор окон для сугробов, полноэкранные игры, отправка кадра на экран.
//! Перенос setupScreen/virtualArea/present/presentFrame/eligible/gatherWindows/isFullscreenForeground из sugrob.cpp.

use std::ffi::c_void;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Dwm::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::Media::{timeBeginPeriod, timeEndPeriod};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::SystemInformation::{GetLocalTime, GetTickCount};
use windows_sys::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows_sys::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForSystem, SetThreadDpiAwarenessContext,
};
use windows_sys::Win32::UI::Shell::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use windows_sys::core::BOOL;

use crate::caps::{Rect, Wi};
use crate::draw::Canvas;
use crate::engine::{Engine, World, auto_season};
use crate::{FxSettings, Shared};

static WINS_DIRTY: AtomicBool = AtomicBool::new(true);
/// игра мышкой сейчас возможна (не спрятано игрой на весь экран)
static PLAY_ON: AtomicBool = AtomicBool::new(false);

/// Мышь для игры со снегом/листьями. Раньше хук мыши жил в потоке эффектов: каждое движение и клик по всей
/// системе ждали, пока дорисуется кадр (на слабых ПК мышь «не слушалась»), а клики по снегу на заголовках
/// окон забирались себе — окно нельзя было взять мышкой. Теперь:
/// - хук в отдельном потоке, который только передаёт события и никогда не ждёт отрисовку;
/// - клик забираем себе, только если попали в снежок или в снег на окне (6.1.4: снова без Alt, как раньше);
/// - на рабочем столе клик и проходит дальше, и достаётся эффектам (снег, листья, цветы — как раньше).
#[derive(Clone, Copy)]
enum Btn {
    LDown,
    LUp,
    RDown,
    RUp,
}
static MOUSE_Q: std::sync::Mutex<Vec<(Btn, i32, i32)>> = std::sync::Mutex::new(Vec::new());
/// снежки, за которые можно схватить: (x, y, радиус) в экранных координатах — обновляет поток эффектов
static GRAB: std::sync::Mutex<Vec<(f32, f32, f32)>> = std::sync::Mutex::new(Vec::new());
/// 6.1.4: где лежит снег, из которого можно слепить снежок (лево, верх, право, низ) — снова без Alt
static SNOW_SPOTS: std::sync::Mutex<Vec<(f32, f32, f32, f32)>> = std::sync::Mutex::new(Vec::new());
/// 6.1.4: где питомец (x, y, радиус) — его можно взять мышкой
static PET_SPOT: std::sync::Mutex<Option<(f32, f32, f32)>> = std::sync::Mutex::new(None);
/// в руке снежок — правая кнопка бросает его в экран
static HOLDING: AtomicBool = AtomicBool::new(false);
static SWALLOW_L: AtomicBool = AtomicBool::new(false);
static SWALLOW_R: AtomicBool = AtomicBool::new(false);
static FORWARD_L: AtomicBool = AtomicBool::new(false);
static FX_THREAD: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
static HOOK_THREAD: AtomicBool = AtomicBool::new(false);
const WM_FX_MOUSE: u32 = WM_APP + 0x77;

fn push_mouse(b: Btn, x: i32, y: i32) {
    if let Ok(mut q) = MOUSE_Q.try_lock()
        && q.len() < 64
    {
        q.push((b, x, y));
    }
    let tid = FX_THREAD.load(Ordering::Relaxed);
    if tid != 0 {
        unsafe { PostThreadMessageW(tid, WM_FX_MOUSE, 0, 0) };
    }
}

/// под курсором рабочий стол (а не окно программы)
fn over_desktop(x: i32, y: i32) -> bool {
    unsafe {
        let w = WindowFromPoint(POINT { x, y });
        if w.is_null() {
            return true;
        }
        let root = GetAncestor(w, GA_ROOT);
        let c = class_of(if root.is_null() { w } else { root });
        c == "Progman" || c == "WorkerW"
    }
}

unsafe extern "system" fn mouse_hook(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        if code == HC_ACTION as i32 && PLAY_ON.load(Ordering::Relaxed) {
            let m = &*(lp as *const MSLLHOOKSTRUCT);
            let (x, y) = (m.pt.x, m.pt.y);
            let swallow = match wp as u32 {
                WM_LBUTTONDOWN => {
                    let on_ball = GRAB
                        .try_lock()
                        .map(|g| {
                            g.iter().any(|&(bx, by, r)| {
                                let (dx, dy) = (x as f32 - bx, y as f32 - by);
                                dx * dx + dy * dy <= r * r
                            })
                        })
                        .unwrap_or(false);
                    let on_snow = SNOW_SPOTS
                        .try_lock()
                        .map(|g| {
                            let (fx, fy) = (x as f32, y as f32);
                            g.iter().any(|&(l, t, r, b)| fx >= l && fx < r && fy >= t && fy <= b)
                        })
                        .unwrap_or(false);
                    // 6.1.4: Alt+клик больше не забираем — он ломал Alt+клик во всех программах (выбор клипов
                    // в Premiere и т. п.): снег и снежки и так берутся обычным кликом
                    let on_pet = PET_SPOT
                        .try_lock()
                        .map(|g| {
                            g.is_some_and(|(px, py, r)| {
                                let (dx, dy) = (x as f32 - px, y as f32 - py);
                                dx * dx + dy * dy <= r * r
                            })
                        })
                        .unwrap_or(false);
                    if on_ball || on_snow || on_pet {
                        SWALLOW_L.store(true, Ordering::Relaxed);
                        push_mouse(Btn::LDown, x, y);
                        true
                    } else {
                        if over_desktop(x, y) {
                            FORWARD_L.store(true, Ordering::Relaxed);
                            push_mouse(Btn::LDown, x, y);
                        }
                        false
                    }
                }
                WM_LBUTTONUP => {
                    if SWALLOW_L.swap(false, Ordering::Relaxed) {
                        push_mouse(Btn::LUp, x, y);
                        true
                    } else {
                        if FORWARD_L.swap(false, Ordering::Relaxed) {
                            push_mouse(Btn::LUp, x, y);
                        }
                        false
                    }
                }
                WM_RBUTTONDOWN => {
                    if HOLDING.load(Ordering::Relaxed) {
                        SWALLOW_R.store(true, Ordering::Relaxed);
                        push_mouse(Btn::RDown, x, y);
                        true
                    } else {
                        false
                    }
                }
                WM_RBUTTONUP => {
                    if SWALLOW_R.swap(false, Ordering::Relaxed) {
                        push_mouse(Btn::RUp, x, y);
                        true
                    } else {
                        false
                    }
                }
                _ => false,
            };
            if swallow {
                return 1;
            }
        }
        CallNextHookEx(std::ptr::null_mut(), code, wp, lp)
    }
}

/// отдельный поток только для хука мыши: отвечает Windows мгновенно, что бы ни рисовалось
fn ensure_mouse_hook_thread() {
    if HOOK_THREAD.swap(true, Ordering::SeqCst) {
        return;
    }
    let _ = std::thread::Builder::new().name("podokonnik-fx-mouse".into()).spawn(|| unsafe {
        let hook = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_hook), GetModuleHandleW(std::ptr::null()), 0);
        if hook.is_null() {
            log::warn!("podokonnik-fx: хук мыши не поставился");
            HOOK_THREAD.store(false, Ordering::SeqCst);
            return;
        }
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        UnhookWindowsHookEx(hook);
    });
}

static WINS_MOVING: AtomicBool = AtomicBool::new(false);

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn class_of(h: HWND) -> String {
    let mut buf = [0u16; 96];
    let n = unsafe { GetClassNameW(h, buf.as_mut_ptr(), 95) };
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
}

fn rect(r: RECT) -> Rect {
    Rect {
        l: r.left,
        t: r.top,
        r: r.right,
        b: r.bottom,
    }
}

const SHELL_CLASSES: [&str; 4] = [
    "Progman",
    "WorkerW",
    "Shell_TrayWnd",
    "Shell_SecondaryTrayWnd",
];

struct Surface {
    hwnd: HWND,
    mem_dc: HDC,
    dib: HBITMAP,
    old: HGDIOBJ,
    vx: i32,
    vy: i32,
    w: i32,
    h: i32,
    /// 6.1.4: рисовать нечего — окно спрятано, память картинки отдана
    asleep: bool,
}

impl Surface {
    fn free(&mut self) {
        unsafe {
            if !self.mem_dc.is_null() {
                SelectObject(self.mem_dc, self.old);
                DeleteDC(self.mem_dc);
            }
            if !self.dib.is_null() {
                DeleteObject(self.dib);
            }
        }
        self.mem_dc = std::ptr::null_mut();
        self.dib = std::ptr::null_mut();
    }
}

/// виртуальный экран; при автоскрытии панели задач окно не закрывает строку пикселей у её края —
/// иначе Windows считает окно полноэкранным и спрятанная панель перестаёт выезжать
fn virtual_area() -> (i32, i32, i32, i32) {
    unsafe {
        let mut vx = GetSystemMetrics(SM_XVIRTUALSCREEN);
        let mut vy = GetSystemMetrics(SM_YVIRTUALSCREEN);
        let mut w = GetSystemMetrics(SM_CXVIRTUALSCREEN).max(1);
        let mut h = GetSystemMetrics(SM_CYVIRTUALSCREEN).max(1);
        let mut ab: APPBARDATA = std::mem::zeroed();
        ab.cbSize = std::mem::size_of::<APPBARDATA>() as u32;
        let (mut cl, mut ct, mut cr, mut cb) = (0, 0, 0, 0);
        if SHAppBarMessage(ABM_GETSTATE, &mut ab) as u32 & ABS_AUTOHIDE != 0 {
            cb = 1;
            if SHAppBarMessage(ABM_GETTASKBARPOS, &mut ab) != 0 {
                match ab.uEdge {
                    ABE_LEFT => (cl, cb) = (1, 0),
                    ABE_TOP => (ct, cb) = (1, 0),
                    ABE_RIGHT => (cr, cb) = (1, 0),
                    _ => {}
                }
            }
        }
        vx += cl;
        vy += ct;
        w = (w - cl - cr).max(1);
        h = (h - ct - cb).max(1);
        (vx, vy, w, h)
    }
}

unsafe extern "system" fn mon_enum(_m: HMONITOR, _dc: HDC, r: *mut RECT, lp: LPARAM) -> BOOL {
    let v = unsafe { &mut *(lp as *mut Vec<Rect>) };
    v.push(rect(unsafe { *r }));
    1
}

fn monitors() -> Vec<Rect> {
    let mut v: Vec<Rect> = Vec::new();
    unsafe {
        EnumDisplayMonitors(
            std::ptr::null_mut(),
            std::ptr::null(),
            Some(mon_enum),
            &mut v as *mut _ as LPARAM,
        )
    };
    v
}

/// где держать окно эффектов: весь экран, а если на мониторе игра на весь экран — только остальные мониторы.
/// None — окно прячем совсем (игра на единственном мониторе).
/// 6.1.4: прозрачное окно поверх игры мешало играм: в Доте камера не двигалась от верхнего и боковых краёв
/// (внизу работала — там окно оставляло строку пикселей для панели задач)
fn target_area(hole: Option<Rect>, mons: &[Rect]) -> Option<(i32, i32, i32, i32)> {
    let va = virtual_area();
    let Some(h) = hole else {
        return Some(va);
    };
    let inter = |a: &Rect, b: &Rect| a.l < b.r && b.l < a.r && a.t < b.b && b.t < a.b;
    let mut bb: Option<Rect> = None;
    for m in mons.iter().filter(|m| !inter(m, &h)) {
        bb = Some(match bb {
            None => *m,
            Some(b) => Rect {
                l: b.l.min(m.l),
                t: b.t.min(m.t),
                r: b.r.max(m.r),
                b: b.b.max(m.b),
            },
        });
    }
    let b = bb?;
    if inter(&b, &h) {
        return None;
    }
    // строки пикселей у спрятанной панели задач оставляем так же, как для всего экрана
    let l = b.l.max(va.0);
    let t = b.t.max(va.1);
    let r = b.r.min(va.0 + va.2);
    let bt = b.b.min(va.1 + va.3);
    if r <= l || bt <= t {
        return None;
    }
    Some((l, t, r - l, bt - t))
}

fn setup_surface(sf: &mut Surface, cv: &mut Canvas, area: (i32, i32, i32, i32)) {
    sf.free();
    let (vx, vy, w, h) = area;
    sf.vx = vx;
    sf.vy = vy;
    sf.w = w;
    sf.h = h;
    if sf.asleep {
        cv.pix = std::ptr::null_mut();
        return;
    }
    unsafe {
        let mut bi: BITMAPINFO = std::mem::zeroed();
        bi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        bi.bmiHeader.biWidth = w;
        bi.bmiHeader.biHeight = -h;
        bi.bmiHeader.biPlanes = 1;
        bi.bmiHeader.biBitCount = 32;
        bi.bmiHeader.biCompression = BI_RGB;
        let screen = GetDC(std::ptr::null_mut());
        sf.mem_dc = CreateCompatibleDC(screen);
        let mut bits: *mut c_void = std::ptr::null_mut();
        sf.dib = CreateDIBSection(
            screen,
            &bi,
            DIB_RGB_COLORS,
            &mut bits,
            std::ptr::null_mut(),
            0,
        );
        ReleaseDC(std::ptr::null_mut(), screen);
        sf.old = SelectObject(sf.mem_dc, sf.dib);
        cv.pix = bits as *mut u32;
        cv.w = if bits.is_null() { 0 } else { w };
        cv.h = if bits.is_null() { 0 } else { h };
        cv.reset_tiles();
        cv.clear_all();
        SetWindowPos(sf.hwnd, HWND_TOPMOST, vx, vy, w, h, SWP_NOACTIVATE);
    }
    present(sf, None);
}

/// 6.1.4: прозрачное окно во весь экран поверх всего стоит видеокарте работы, даже когда на нём пусто: Windows
/// смешивает его с каждым кадром игры или видео. Рисовать нечего — прячем и отдаём память
fn fall_asleep(sf: &mut Surface, cv: &mut Canvas) {
    sf.asleep = true;
    unsafe { ShowWindow(sf.hwnd, SW_HIDE) };
    sf.free();
    cv.pix = std::ptr::null_mut();
}

fn wake_up(sf: &mut Surface, cv: &mut Canvas, hidden: bool) {
    sf.asleep = false;
    let area = (sf.vx, sf.vy, sf.w, sf.h);
    setup_surface(sf, cv, area);
    if !hidden {
        unsafe { ShowWindow(sf.hwnd, SW_SHOWNOACTIVATE) };
    }
}

/// поставить окно эффектов на нужное место (или спрятать, если рисовать негде)
fn place(sf: &mut Surface, cv: &mut Canvas, eng: &mut Engine, hidden: &mut bool, area: Option<(i32, i32, i32, i32)>) {
    match area {
        None => {
            if !*hidden {
                *hidden = true;
                unsafe { ShowWindow(sf.hwnd, SW_HIDE) };
            }
        }
        Some(a) => {
            if a != (sf.vx, sf.vy, sf.w, sf.h) {
                setup_surface(sf, cv, a);
                eng.caps.clear();
                WINS_DIRTY.store(true, Ordering::Relaxed);
            }
            if *hidden {
                *hidden = false;
                if !sf.asleep {
                    unsafe { ShowWindow(sf.hwnd, SW_SHOWNOACTIVATE) };
                }
            }
        }
    }
}

fn present(sf: &Surface, dirty: Option<RECT>) {
    if sf.mem_dc.is_null() {
        return;
    }
    unsafe {
        let dst = POINT { x: sf.vx, y: sf.vy };
        let src = POINT { x: 0, y: 0 };
        let sz = SIZE { cx: sf.w, cy: sf.h };
        let bf = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        let mut info: UPDATELAYEREDWINDOWINFO = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<UPDATELAYEREDWINDOWINFO>() as u32;
        info.pptDst = &dst;
        info.psize = &sz;
        info.hdcSrc = sf.mem_dc;
        info.pptSrc = &src;
        info.pblend = &bf;
        info.dwFlags = ULW_ALPHA;
        let d = dirty.unwrap_or(RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        });
        info.prcDirty = if dirty.is_some() {
            &d
        } else {
            std::ptr::null()
        };
        if UpdateLayeredWindowIndirect(sf.hwnd, &info) == 0 && dirty.is_some() {
            info.prcDirty = std::ptr::null();
            UpdateLayeredWindowIndirect(sf.hwnd, &info);
        }
    }
}

/// на экран — только прямоугольник вокруг плиток, которые изменились; true — на экране что-то нарисовано
fn present_frame(sf: &Surface, cv: &mut Canvas) -> bool {
    let (used, changed) = cv.finish_frame();
    if let Some((left, top, right, bottom)) = changed {
        present(sf, Some(RECT { left, top, right, bottom }));
    }
    used
}

struct WinCtx<'a> {
    overlay: HWND,
    s: f32,
    set: &'a FxSettings,
    out: Vec<Wi>,
}

fn eligible(h: HWND, cx: &WinCtx) -> Option<Wi> {
    unsafe {
        if h == cx.overlay || IsIconic(h) != 0 {
            return None;
        }
        let cls = class_of(h);
        let tb = cls == "Shell_TrayWnd" || cls == "Shell_SecondaryTrayWnd";
        // 6.1.4: панель задач, которую спрятал док Подоконника (скрыта или полностью прозрачна), — как
        // автоскрытая: снег копится у самого низа экрана, а не пропадает за краем
        // 6.1.4: панель задач доком (стиль Подоконника 5) — снег на её фигурах, см. NATIVE_TB_SHAPED
        if tb && crate::NATIVE_TB_SHAPED.load(Ordering::Relaxed) {
            return None;
        }
        let hidden_tb = tb && (IsWindowVisible(h) == 0 || see_through(h));
        if IsWindowVisible(h) == 0 && !hidden_tb {
            return None;
        }
        let no_snow = if tb {
            !cx.set.caps_taskbar
        } else {
            !cx.set.caps_windows
        };
        if no_snow && !cx.set.bg_only {
            return None;
        }
        if !tb {
            if matches!(
                cls.as_str(),
                "Progman" | "WorkerW" | "Windows.UI.Core.CoreWindow" | "#32768"
            ) {
                return None;
            }
            // свои окна без рамки (док, верхняя панель, обои, виджеты — они прозрачные и больше, чем видно)
            // не окна: на их невидимом краю снег лёг бы полосой посреди экрана
            let mut pid: u32 = 0;
            GetWindowThreadProcessId(h, &mut pid);
            if pid == windows_sys::Win32::System::Threading::GetCurrentProcessId()
                && (GetWindowLongW(h, GWL_STYLE) as u32) & WS_CAPTION != WS_CAPTION
            {
                return None;
            }
            let ex = GetWindowLongPtrW(h, GWL_EXSTYLE) as u32;
            if ex & WS_EX_TOOLWINDOW != 0
                || (ex & WS_EX_TRANSPARENT != 0 && ex & WS_EX_LAYERED != 0)
            {
                return None;
            }
            if GetWindowTextLengthW(h) == 0 {
                return None;
            }
        }
        let mut wr: RECT = std::mem::zeroed();
        if GetWindowRect(h, &mut wr) == 0 {
            return None;
        }
        let s = cx.s;
        if !tb
            && (((wr.right - wr.left) as f32) < 100.0 * s
                || ((wr.bottom - wr.top) as f32) < 50.0 * s)
        {
            return None;
        }
        let mut cloaked: u32 = 0;
        if !hidden_tb
            && DwmGetWindowAttribute(
                h,
                DWMWA_CLOAKED as u32,
                &mut cloaked as *mut _ as *mut c_void,
                4,
            ) >= 0
            && cloaked != 0
        {
            return None;
        }
        // рамка без невидимых краёв; если ответ странный — обычная
        let mut r: RECT = std::mem::zeroed();
        let ok = DwmGetWindowAttribute(
            h,
            DWMWA_EXTENDED_FRAME_BOUNDS as u32,
            &mut r as *mut _ as *mut c_void,
            std::mem::size_of::<RECT>() as u32,
        ) >= 0;
        if !ok
            || r.left < wr.left - 2
            || r.top < wr.top - 2
            || r.right > wr.right + 2
            || r.bottom > wr.bottom + 2
            || r.right - r.left < (wr.right - wr.left) / 2
            || r.bottom - r.top < (wr.bottom - wr.top) / 2
        {
            r = wr;
        }
        let w = r.right - r.left;
        let hh = r.bottom - r.top;
        if w <= 0 || hh <= 0 || (!tb && ((w as f32) < 100.0 * s || (hh as f32) < 50.0 * s)) {
            return None;
        }
        let mut out = Wi {
            h: h as isize,
            tb,
            no_snow,
            radius: -1.0,
            ..Default::default()
        };
        if tb {
            // автоскрываемая панель: снег копится у самого низа экрана
            let mut mi: MONITORINFO = std::mem::zeroed();
            mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
            if GetMonitorInfoW(MonitorFromRect(&r, MONITOR_DEFAULTTONEAREST), &mut mi) == 0 {
                return None;
            }
            let m = mi.rcMonitor;
            let vis_w = r.right.min(m.right) - r.left.max(m.left);
            let vis_h = r.bottom.min(m.bottom) - r.top.max(m.top);
            let shown = !hidden_tb && vis_w > 0 && vis_h > 0 && (vis_w.min(vis_h) as f32) >= 12.0 * s;
            let mut ab: APPBARDATA = std::mem::zeroed();
            ab.cbSize = std::mem::size_of::<APPBARDATA>() as u32;
            ab.hWnd = h;
            let auto_hide = SHAppBarMessage(ABM_GETSTATE, &mut ab) as u32 & ABS_AUTOHIDE != 0;
            let bottom = r.top > (m.top + m.bottom) / 2 && (r.right - r.left) > (r.bottom - r.top);
            if auto_hide || !shown {
                if !bottom {
                    return None;
                }
                out.auto_hid = true;
                out.tb_shown = shown;
                r = RECT {
                    left: m.left,
                    top: m.bottom,
                    right: m.right,
                    bottom: m.bottom + 1,
                };
            }
        }
        out.r = rect(r);
        out.topmost = GetWindowLongPtrW(h, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST != 0;
        out.zoomed = IsZoomed(h) != 0;
        if !tb && !out.zoomed {
            // на Win10 атрибута нет — углы прямые; на Win11 круглые, если окно само не попросило иначе
            let mut pref: u32 = 0;
            out.round = DwmGetWindowAttribute(
                h,
                DWMWA_WINDOW_CORNER_PREFERENCE as u32,
                &mut pref as *mut _ as *mut c_void,
                4,
            ) >= 0
                && pref != DWMWCP_DONOTROUND as u32;
        }
        Some(out)
    }
}

/// окно сделано полностью прозрачным и сквозным для мыши (так служба прячет панель задач под доком)
unsafe fn see_through(h: HWND) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetLayeredWindowAttributes, LWA_ALPHA};
    unsafe {
        let ex = GetWindowLongPtrW(h, GWL_EXSTYLE) as u32;
        if ex & WS_EX_LAYERED == 0 || ex & WS_EX_TRANSPARENT == 0 {
            return false;
        }
        let mut alpha: u8 = 255;
        let mut flags: u32 = 0;
        GetLayeredWindowAttributes(h, std::ptr::null_mut(), &mut alpha, &mut flags) != 0
            && flags & LWA_ALPHA != 0
            && alpha == 0
    }
}

unsafe extern "system" fn win_enum(h: HWND, lp: LPARAM) -> BOOL {
    let cx = unsafe { &mut *(lp as *mut WinCtx) };
    if let Some(w) = eligible(h, cx) {
        cx.out.push(w);
    }
    1
}

/// игра или видео на весь экран — возвращает монитор, где прятать эффекты
fn fullscreen_monitor(overlay: HWND, maximized_too: bool) -> Option<Rect> {
    unsafe {
        let f = GetForegroundWindow();
        let mut fs = false;
        if !f.is_null() && f != overlay {
            let cls = class_of(f);
            if !SHELL_CLASSES.contains(&cls.as_str()) {
                let mut mi: MONITORINFO = std::mem::zeroed();
                mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
                if GetMonitorInfoW(MonitorFromWindow(f, MONITOR_DEFAULTTONEAREST), &mut mi) != 0 {
                    let m = mi.rcMonitor;
                    let covers = |x: RECT| {
                        x.left <= m.left
                            && x.top <= m.top
                            && x.right >= m.right
                            && x.bottom >= m.bottom
                    };
                    let st = GetWindowLongW(f, GWL_STYLE) as u32;
                    let caption = st & WS_CAPTION == WS_CAPTION;
                    let zoomed = IsZoomed(f) != 0;
                    if zoomed && maximized_too && IsWindowVisible(f) != 0 && IsIconic(f) == 0 {
                        fs = true;
                    } else if zoomed && caption {
                        // развёрнутое окно с заголовком — смотрим на «рабочую» часть: видео на весь экран в браузере
                        let mut c: RECT = std::mem::zeroed();
                        if GetClientRect(f, &mut c) != 0 {
                            let mut a = POINT {
                                x: c.left,
                                y: c.top,
                            };
                            let mut b = POINT {
                                x: c.right,
                                y: c.bottom,
                            };
                            ClientToScreen(f, &mut a);
                            ClientToScreen(f, &mut b);
                            fs = covers(RECT {
                                left: a.x,
                                top: a.y,
                                right: b.x,
                                bottom: b.y,
                            });
                        }
                    } else {
                        let mut r: RECT = std::mem::zeroed();
                        if GetWindowRect(f, &mut r) != 0 {
                            fs = covers(r);
                        }
                    }
                }
            }
        }
        // так же, как Windows решает, прятать ли уведомления
        let mut q: QUERY_USER_NOTIFICATION_STATE = 0;
        if SHQueryUserNotificationState(&mut q) >= 0
            && (q == QUNS_RUNNING_D3D_FULL_SCREEN || q == QUNS_PRESENTATION_MODE)
        {
            fs = true;
        }
        if !fs {
            return None;
        }
        let mut mi: MONITORINFO = std::mem::zeroed();
        mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        let hw = if f.is_null() { GetDesktopWindow() } else { f };
        if GetMonitorInfoW(MonitorFromWindow(hw, MONITOR_DEFAULTTOPRIMARY), &mut mi) != 0 {
            return Some(rect(mi.rcMonitor));
        }
        None
    }
}

/// 6.1.4: слушать события окон других программ. Без снега и украшений на окнах они не нужны, а Windows присылает
/// их сотнями: каждое движение любого окна и даже курсора
unsafe fn hook_windows() -> Vec<HWINEVENTHOOK> {
    [
        (EVENT_SYSTEM_MOVESIZESTART, EVENT_SYSTEM_MOVESIZEEND),
        (EVENT_OBJECT_CREATE, EVENT_OBJECT_HIDE),
        (EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_LOCATIONCHANGE),
        (EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND),
        (EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND),
    ]
    .into_iter()
    .map(|(first, last)| unsafe {
        SetWinEventHook(first, last, std::ptr::null_mut(), Some(win_event), 0, 0, WINEVENT_OUTOFCONTEXT)
    })
    .filter(|h| !h.is_null())
    .collect()
}

unsafe fn unhook_windows(hooks: &mut Vec<HWINEVENTHOOK>) {
    for h in hooks.drain(..) {
        unsafe { UnhookWinEvent(h) };
    }
    WINS_MOVING.store(false, Ordering::Relaxed);
}

unsafe extern "system" fn win_event(
    _h: HWINEVENTHOOK,
    ev: u32,
    _hwnd: HWND,
    id_obj: i32,
    _child: i32,
    _tid: u32,
    _t: u32,
) {
    match ev {
        EVENT_SYSTEM_MOVESIZESTART => WINS_MOVING.store(true, Ordering::Relaxed),
        EVENT_SYSTEM_MOVESIZEEND => {
            WINS_MOVING.store(false, Ordering::Relaxed);
            WINS_DIRTY.store(true, Ordering::Relaxed);
        }
        _ => {
            if id_obj == OBJID_WINDOW {
                WINS_DIRTY.store(true, Ordering::Relaxed);
            }
        }
    }
}

fn local_time() -> (i32, i32) {
    let mut t: windows_sys::Win32::Foundation::SYSTEMTIME = unsafe { std::mem::zeroed() };
    unsafe { GetLocalTime(&mut t) };
    (t.wMonth as i32, t.wHour as i32)
}

/// местные дата и время (для праздников)
fn now_local() -> crate::holidays::LocalTime {
    let mut t: windows_sys::Win32::Foundation::SYSTEMTIME = unsafe { std::mem::zeroed() };
    unsafe { GetLocalTime(&mut t) };
    crate::holidays::LocalTime {
        year: t.wYear as i32,
        month: t.wMonth as i32,
        day: t.wDay as i32,
        hour: t.wHour as i32,
        minute: t.wMinute as i32,
        sec: t.wSecond as f64 + t.wMilliseconds as f64 / 1000.0,
    }
}

/// рабочие области мониторов (без панели задач), в том же порядке
fn work_areas(mons: &[Rect]) -> Vec<Rect> {
    mons.iter()
        .map(|m| unsafe {
            let c = POINT { x: (m.l + m.r) / 2, y: (m.t + m.b) / 2 };
            let hm = MonitorFromPoint(c, MONITOR_DEFAULTTONEAREST);
            let mut mi: MONITORINFO = std::mem::zeroed();
            mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
            if GetMonitorInfoW(hm, &mut mi) != 0 {
                let r = mi.rcWork;
                Rect { l: r.left, t: r.top, r: r.right, b: r.bottom }
            } else {
                *m
            }
        })
        .collect()
}

/// рабочая область главного монитора
fn work_area() -> Rect {
    let mut r: RECT = unsafe { std::mem::zeroed() };
    unsafe { SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut r as *mut RECT as *mut c_void, 0) };
    Rect { l: r.left, t: r.top, r: r.right, b: r.bottom }
}

/// надпись шрифтом Segoe UI: белая маска на прозрачном
fn gdi_text(txt: &str, px: i32, bold: bool) -> Option<crate::holidays::TextMask> {
    if txt.is_empty() || px <= 0 {
        return None;
    }
    let w16: Vec<u16> = txt.encode_utf16().collect();
    let w = (px as f32 * 0.75 * (w16.len() + 2) as f32) as i32 + 16;
    let h = (px as f32 * 1.6) as i32 + 4;
    unsafe {
        let dc = CreateCompatibleDC(std::ptr::null_mut());
        if dc.is_null() {
            return None;
        }
        let mut bi: BITMAPINFO = std::mem::zeroed();
        bi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        bi.bmiHeader.biWidth = w;
        bi.bmiHeader.biHeight = -h;
        bi.bmiHeader.biPlanes = 1;
        bi.bmiHeader.biBitCount = 32;
        let mut bits: *mut c_void = std::ptr::null_mut();
        let bmp = CreateDIBSection(dc, &bi, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0);
        if bmp.is_null() || bits.is_null() {
            DeleteDC(dc);
            return None;
        }
        let old_bmp = SelectObject(dc, bmp as HGDIOBJ);
        let face = wide("Segoe UI");
        let font = CreateFontW(
            -px,
            0,
            0,
            0,
            if bold { FW_BOLD as i32 } else { FW_SEMIBOLD as i32 },
            0,
            0,
            0,
            DEFAULT_CHARSET as u32,
            0,
            0,
            ANTIALIASED_QUALITY as u32,
            0,
            face.as_ptr(),
        );
        let old_font = SelectObject(dc, font as HGDIOBJ);
        SetBkMode(dc, TRANSPARENT as i32);
        SetTextColor(dc, 0x00FF_FFFF);
        let mut sz: SIZE = std::mem::zeroed();
        GetTextExtentPoint32W(dc, w16.as_ptr(), w16.len() as i32, &mut sz);
        let mut r = RECT { left: 2, top: 2, right: w, bottom: h };
        DrawTextW(dc, w16.as_ptr(), w16.len() as i32, &mut r, DT_SINGLELINE | DT_LEFT | DT_TOP | DT_NOPREFIX);
        GdiFlush();
        let uw = (sz.cx + 4).min(w).max(1);
        let uh = (sz.cy + 4).min(h).max(1);
        let pix = std::slice::from_raw_parts(bits as *const u32, (w * h) as usize);
        let mut data = vec![0u8; (uw * uh) as usize];
        for y in 0..uh {
            for x in 0..uw {
                data[(y * uw + x) as usize] = ((pix[(y * w + x) as usize] >> 8) & 255) as u8;
            }
        }
        SelectObject(dc, old_font);
        SelectObject(dc, old_bmp);
        DeleteObject(font as HGDIOBJ);
        DeleteObject(bmp as HGDIOBJ);
        DeleteDC(dc);
        Some(crate::holidays::TextMask { w: uw, h: uh, data })
    }
}

fn season_for(set: &FxSettings) -> i32 {
    if (0..4).contains(&set.season_mode) {
        set.season_mode
    } else if set.weather_on && crate::sky::snow(set.weather_code) {
        crate::caps::SEA_WINTER // на улице снег — значит зима
    } else {
        auto_season(local_time().0)
    }
}

/// поток эффектов: окно, цикл кадров, до команды «стоп»
pub fn run(shared: Arc<Shared>) {
    unsafe {
        SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        // 6.1.4: снег — украшение: под нагрузкой (игра, сборка, браузер) процессор сначала получают они
        windows_sys::Win32::System::Threading::SetThreadPriority(
            windows_sys::Win32::System::Threading::GetCurrentThread(),
            windows_sys::Win32::System::Threading::THREAD_PRIORITY_BELOW_NORMAL,
        );
        let inst = GetModuleHandleW(std::ptr::null());
        let cls = wide("PodokonnikFx");
        let mut wc: WNDCLASSEXW = std::mem::zeroed();
        wc.cbSize = std::mem::size_of::<WNDCLASSEXW>() as u32;
        wc.lpfnWndProc = Some(DefWindowProcW);
        wc.hInstance = inst;
        wc.lpszClassName = cls.as_ptr();
        RegisterClassExW(&wc);
        let title = wide("");
        let hwnd = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            cls.as_ptr(),
            title.as_ptr(),
            WS_POPUP,
            0,
            0,
            1,
            1,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            inst,
            std::ptr::null(),
        );
        if hwnd.is_null() {
            log::error!("podokonnik-fx: не удалось создать окно эффектов");
            return;
        }
        // окно эффектов не должно попадать в снимки экрана «для себя» и в Alt+Tab
        ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        shared.thread_id.store(
            windows_sys::Win32::System::Threading::GetCurrentThreadId(),
            Ordering::SeqCst,
        );

        // события окон нужны, только пока что-то лежит на окнах (см. want_wins)
        let mut hooks: Vec<HWINEVENTHOOK> = Vec::new();

        let s = GetDpiForSystem() as f32 / 96.0;
        let mut set = shared
            .settings
            .lock()
            .map(|g| g.clone())
            .unwrap_or_default();
        let mut eng = Engine::new(s, 8.0 * s, set.clone(), 0x9E37_79B9 ^ GetTickCount());
        eng.apply_season(season_for(&set));
        let mut cv = Canvas::empty();
        let mut sf = Surface {
            hwnd,
            mem_dc: std::ptr::null_mut(),
            dib: std::ptr::null_mut(),
            old: std::ptr::null_mut(),
            vx: 0,
            vy: 0,
            w: 0,
            h: 0,
            asleep: false,
        };
        setup_surface(&mut sf, &mut cv, virtual_area());
        let mut hidden = false;
        let mut mons = monitors();
        let mut works = work_areas(&mons);
        let mut period = false;
        let mut last = Instant::now();
        let mut win_age = 1e9f32;
        let mut fs_age = 1e9f32;
        let mut top_age = 0f32;
        let mut scr_age = 0f32;
        let mut sea_age = 0f32;
        let mut hole: Option<Rect> = None;
        let (_, mut hour) = local_time();
        let mut drew = true;
        let mut empty_for = 0f32;
        FX_THREAD.store(windows_sys::Win32::System::Threading::GetCurrentThreadId(), Ordering::SeqCst);
        eng.hol.text_fn = Some(gdi_text);

        'main: loop {
            let mut msg: MSG = std::mem::zeroed();
            while PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
                if msg.message == WM_QUIT {
                    break 'main;
                }
                if msg.message == WM_DISPLAYCHANGE || msg.message == WM_SETTINGCHANGE {
                    scr_age = 1e9;
                }
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            if shared.quit.load(Ordering::SeqCst) {
                break;
            }
            let now = Instant::now();
            let dt = now.duration_since(last).as_secs_f32().min(0.1);
            last = now;

            if shared.shake.swap(false, Ordering::SeqCst) {
                eng.shake_everything();
            }
            if shared.dozer_now.swap(false, Ordering::SeqCst) {
                eng.dozer.requested = true;
            }
            if shared.fireworks.swap(false, Ordering::SeqCst) {
                eng.hol.fw_manual = 25.0;
            }
            if shared.ny_demo.swap(false, Ordering::SeqCst) {
                eng.hol.ny_demo = 0.0;
            }
            if shared.dirty.swap(false, Ordering::SeqCst) {
                if let Ok(g) = shared.settings.lock() {
                    set = g.clone();
                }
                eng.set = set.clone();
                eng.apply_season(season_for(&set));
                WINS_DIRTY.store(true, Ordering::Relaxed);
            }

            // экран поменялся (подключили монитор, сменили масштаб, панель стала прятаться)
            scr_age += dt;
            if scr_age > 1.0 {
                scr_age = 0.0;
                mons = monitors();
                works = work_areas(&mons);
                place(&mut sf, &mut cv, &mut eng, &mut hidden, target_area(hole, &mons));
            }
            sea_age += dt;
            if sea_age > 60.0 {
                sea_age = 0.0;
                eng.apply_season(season_for(&set));
                hour = local_time().1;
            }

            // игра на весь экран — на её мониторе не рисуем; если монитор один — спим
            fs_age += dt;
            if fs_age > 0.25 {
                fs_age = 0.0;
                let was = hole;
                hole = if set.hide_fullscreen || set.hide_maximized {
                    fullscreen_monitor(hwnd, set.hide_maximized)
                } else {
                    None
                };
                if hole != was {
                    place(&mut sf, &mut cv, &mut eng, &mut hidden, target_area(hole, &mons));
                }
            }
            let w = World {
                vx: sf.vx,
                vy: sf.vy,
                w: sf.w,
                h: sf.h,
                mons: mons.clone(),
                cursor: {
                    let mut p = POINT {
                        x: -100000,
                        y: -100000,
                    };
                    GetCursorPos(&mut p);
                    (p.x, p.y)
                },
                hour,
                now: now_local(),
                work: work_area(),
                works: works.clone(),
            };
            let covered = hidden
                || hole.is_some_and(|h| {
                    h.l <= sf.vx && h.t <= sf.vy && h.r >= sf.vx + sf.w && h.b >= sf.vy + sf.h - 1
                });
            // игра мышкой: зимой снежки, весной-летом цветы и трава, осенью листва
            // 6.1.4: питомца можно взять мышкой — хук нужен и ради него
            let want_play = (set.interact && (set.enabled || eng.any_snow() || eng.play.any())) || (set.pet && eng.pet.alive);
            if want_play {
                ensure_mouse_hook_thread();
            } else if PLAY_ON.load(Ordering::Relaxed) {
                eng.play.release();
            }
            PLAY_ON.store(want_play && !covered, Ordering::Relaxed);
            // нажатия из потока хука
            let events: Vec<(Btn, i32, i32)> = MOUSE_Q.lock().map(|mut q| std::mem::take(&mut *q)).unwrap_or_default();
            for (b, x, y) in events {
                match b {
                    Btn::LDown => {
                        eng.mouse_down(x, y);
                    }
                    Btn::LUp => {
                        eng.mouse_up(x, y);
                    }
                    Btn::RDown => {
                        eng.right_down(x, y);
                    }
                    Btn::RUp => {
                        eng.right_up();
                    }
                }
            }
            // за какие снежки можно схватить и есть ли снежок в руке — для потока хука
            if PLAY_ON.load(Ordering::Relaxed) {
                let s2 = 2.0 * eng.s;
                let list: Vec<(f32, f32, f32)> = eng
                    .play
                    .balls
                    .iter()
                    .filter(|b| !b.dead && b.state == crate::play::BallState::Rest)
                    .map(|b| (b.x, b.y, b.r + s2))
                    .collect();
                if let Ok(mut g) = GRAB.lock() {
                    *g = list;
                }
                let spots = eng.snow_spots();
                if let Ok(mut g) = SNOW_SPOTS.lock() {
                    *g = spots;
                }
                HOLDING.store(eng.play.holding(), Ordering::Relaxed);
                if let Ok(mut g) = PET_SPOT.lock() {
                    *g = eng.pet_spot();
                }
            } else {
                HOLDING.store(false, Ordering::Relaxed);
                if let Ok(mut g) = PET_SPOT.lock() {
                    *g = None;
                }
                if let Ok(mut g) = SNOW_SPOTS.lock() {
                    g.clear();
                }
            }

            let on_windows = set.enabled || set.pet || eng.any_snow() || eng.play.any();
            let want_wins = (on_windows && (eng.any_caps() || set.bg_only)) || eng.holiday_needs_windows();
            if want_wins && hooks.is_empty() {
                hooks = hook_windows();
                WINS_DIRTY.store(true, Ordering::Relaxed);
            } else if !want_wins && !hooks.is_empty() {
                unhook_windows(&mut hooks);
            }
            if !covered {
                win_age += dt;
                if want_wins
                    && (WINS_DIRTY.swap(false, Ordering::Relaxed)
                        || WINS_MOVING.load(Ordering::Relaxed)
                        || win_age > 0.25)
                {
                    win_age = 0.0;
                    let mut cx = WinCtx {
                        overlay: hwnd,
                        s,
                        set: &set,
                        out: Vec::new(),
                    };
                    EnumWindows(Some(win_enum), &mut cx as *mut _ as LPARAM);
                    let mut list = std::mem::take(&mut cx.out);
                    // док Подоконника — поверх всех окон, как панель задач
                    let docks = shared.docks.lock().map(|d| d.clone()).unwrap_or_default();
                    if set.caps_taskbar || set.bg_only {
                        for (i, d) in docks.iter().enumerate() {
                            if d.r - d.l < 8 || d.b - d.t < 8 {
                                continue;
                            }
                            list.insert(
                                i,
                                Wi {
                                    h: d.id,
                                    r: Rect { l: d.l, t: d.t, r: d.r, b: d.b },
                                    tb: true,
                                    topmost: true,
                                    no_snow: !set.caps_taskbar,
                                    radius: d.radius,
                                    ..Default::default()
                                },
                            );
                        }
                    }
                    eng.set_windows(list, &w);
                } else if !want_wins && !eng.wins.is_empty() {
                    eng.set_windows(Vec::new(), &w);
                }
                eng.update(dt, &w);
                shared.bolts.store(eng.sky.strikes, Ordering::Relaxed);
            }

            top_age += dt;
            if top_age > 2.0 && !hidden && !sf.asleep {
                top_age = 0.0;
                SetWindowPos(
                    hwnd,
                    HWND_TOPMOST,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                );
            }

            // кадр
            let active = !covered && (set.enabled || eng.any_snow() || eng.trail_busy(&w) || eng.play.any());
            if active {
                empty_for = 0.0;
                if sf.asleep {
                    wake_up(&mut sf, &mut cv, hidden);
                }
            } else if !drew && !sf.asleep {
                empty_for += dt;
                if empty_for > 3.0 {
                    fall_asleep(&mut sf, &mut cv);
                }
            }
            if active || drew {
                cv.clear_dirty();
                cv.hole = match hole {
                    Some(h) => (h.l - sf.vx, h.t - sf.vy, h.r - sf.vx, h.b - sf.vy),
                    None => (0, 0, 0, 0),
                };
                if active {
                    eng.draw(&mut cv, &w);
                }
                drew = present_frame(&sf, &mut cv) && active;
            }

            // темп: пока что-то движется — fps из настроек, иначе редко
            let fps = eng.calm_fps(&w).map_or(set.effective_fps(), |c| c.min(set.effective_fps()));
            let ms = if active { 1000 / fps } else { 250 };
            if ms < 30 && !period {
                timeBeginPeriod(1);
                period = true;
            } else if ms >= 30 && period {
                timeEndPeriod(1);
                period = false;
            }
            let spent = now.elapsed().as_millis() as u32;
            let wait = ms.saturating_sub(spent).max(1);
            MsgWaitForMultipleObjects(0, std::ptr::null(), 0, wait, QS_ALLINPUT);
        }

        PLAY_ON.store(false, Ordering::Relaxed);
        HOLDING.store(false, Ordering::Relaxed);
        FX_THREAD.store(0, Ordering::SeqCst);
        unhook_windows(&mut hooks);
        if period {
            timeEndPeriod(1);
        }
        sf.free();
        DestroyWindow(hwnd);
        UnregisterClassW(cls.as_ptr(), inst);
    }
}

pub fn post_quit(thread_id: u32) {
    if thread_id != 0 {
        unsafe { PostThreadMessageW(thread_id, WM_QUIT, 0, 0) };
    }
}
