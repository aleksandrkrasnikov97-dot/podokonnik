//! Подоконник 6.1.4: «желейные» окна. Окно тащат за заголовок — оно мягко колышется, как желе, и успокаивается,
//! когда его отпускают (как Wobbly Windows в Linux). Как сделано: хук «начали/закончили двигать окно»; когда окно
//! поехало, снимаем его картинку (PrintWindow), настоящее окно делаем прозрачным, а картинку с тенью рисуем на
//! видеокарте (Direct3D 11 + DirectComposition) натянутой на сетку пружин (wobbly_model.rs) в прозрачном слое
//! поверх. Процессор почти не занят: картинка грузится в видеокарту один раз, дальше каждый кадр — только 289
//! точек сетки. Окно успокоилось — сначала показываем настоящее окно, потом убираем слой (без мигания). Видеокарта
//! и слой освобождаются, если окна не двигали 20 с. Окна, которые сами попиксельно прозрачные, развёрнутые,
//! UWP-рамки и исключения стекла не трогаем; если окно меняет размер (тянут за край, прилипание к краю) — сразу
//! показываем настоящее окно.

use std::sync::LazyLock;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Direct3D::Fxc::D3DCompile;
use windows::Win32::Graphics::Direct3D::{
    D3D_DRIVER_TYPE, D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP, D3D_FEATURE_LEVEL, D3D_FEATURE_LEVEL_10_0,
    D3D_FEATURE_LEVEL_10_1, D3D_FEATURE_LEVEL_11_0, D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST, ID3DBlob,
};
use windows::Win32::Graphics::Direct3D11::{
    D3D11_BIND_INDEX_BUFFER, D3D11_BIND_SHADER_RESOURCE, D3D11_BIND_VERTEX_BUFFER, D3D11_BLEND_DESC,
    D3D11_BLEND_INV_SRC_ALPHA, D3D11_BLEND_ONE, D3D11_BLEND_OP_ADD, D3D11_BUFFER_DESC, D3D11_COLOR_WRITE_ENABLE_ALL,
    D3D11_COMPARISON_NEVER, D3D11_CPU_ACCESS_WRITE, D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_FILTER_MIN_MAG_MIP_LINEAR,
    D3D11_FLOAT32_MAX, D3D11_INPUT_ELEMENT_DESC, D3D11_INPUT_PER_VERTEX_DATA, D3D11_MAP_WRITE_DISCARD,
    D3D11_MAPPED_SUBRESOURCE, D3D11_RENDER_TARGET_BLEND_DESC, D3D11_SAMPLER_DESC, D3D11_SDK_VERSION,
    D3D11_SUBRESOURCE_DATA, D3D11_TEXTURE_ADDRESS_CLAMP, D3D11_TEXTURE2D_DESC, D3D11_USAGE_DYNAMIC,
    D3D11_USAGE_IMMUTABLE, D3D11_VIEWPORT, D3D11CreateDevice, ID3D11BlendState, ID3D11Buffer, ID3D11Device,
    ID3D11DeviceContext, ID3D11InputLayout, ID3D11PixelShader, ID3D11RenderTargetView, ID3D11SamplerState,
    ID3D11ShaderResourceView, ID3D11Texture2D, ID3D11VertexShader,
};
use windows::Win32::Graphics::DirectComposition::{
    DCompositionCreateDevice, IDCompositionDevice, IDCompositionTarget, IDCompositionVisual,
};
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DwmFlush, DwmGetWindowAttribute};
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_ALPHA_MODE_PREMULTIPLIED, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_FORMAT_R16_UINT, DXGI_FORMAT_R32G32_FLOAT,
    DXGI_SAMPLE_DESC,
};
use windows::Win32::Graphics::Dxgi::{
    CreateDXGIFactory2, DXGI_CREATE_FACTORY_FLAGS, DXGI_PRESENT, DXGI_SCALING_STRETCH, DXGI_SWAP_CHAIN_DESC1,
    DXGI_SWAP_CHAIN_FLAG, DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL, DXGI_USAGE_RENDER_TARGET_OUTPUT, IDXGIDevice,
    IDXGIFactory2, IDXGISwapChain1,
};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DeleteDC,
    DeleteObject, GetDC, HBITMAP, HDC, HGDIOBJ, ReleaseDC, SelectObject,
};
use windows::Win32::Storage::Xps::{PRINT_WINDOW_FLAGS, PrintWindow};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, EVENT_SYSTEM_MOVESIZEEND,
    EVENT_SYSTEM_MOVESIZESTART, GA_ROOT, GWL_EXSTYLE, GWL_STYLE, GetAncestor, GetClassNameW, GetCursorPos,
    GetLayeredWindowAttributes, GetMessageW, GetWindowLongPtrW, GetWindowRect, GetWindowThreadProcessId,
    HTTRANSPARENT, HWND_TOPMOST, IsHungAppWindow, IsWindow, IsWindowVisible, IsZoomed, LAYERED_WINDOW_ATTRIBUTES_FLAGS,
    LWA_ALPHA, MSG, OBJID_WINDOW, PM_REMOVE, PW_RENDERFULLCONTENT, PeekMessageW, RegisterClassW, SW_HIDE,
    SWP_NOACTIVATE, SWP_SHOWWINDOW, SetLayeredWindowAttributes, SetWindowLongPtrW, SetWindowPos, ShowWindow,
    TranslateMessage, WINEVENT_OUTOFCONTEXT, WINEVENT_SKIPOWNPROCESS, WM_NCHITTEST, WNDCLASSW, WS_CAPTION,
    WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_NOREDIRECTIONBITMAP, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT,
    WS_POPUP,
};
use windows::core::{Interface, PCSTR, PCWSTR, s, w};

use super::wobbly_model::{Model, build_texture, mesh_indices};
use crate::utils::lock_free::TracedMutex;

/// сетка картинки: (SUB+1)² точек
const SUB: usize = 16;
const SHADER: &str = r#"
struct VSIn { float2 pos : POSITION; float2 uv : TEXCOORD0; };
struct PSIn { float4 pos : SV_POSITION; float2 uv : TEXCOORD0; };
PSIn vs(VSIn i) { PSIn o; o.pos = float4(i.pos, 0.0, 1.0); o.uv = i.uv; return o; }
Texture2D tex : register(t0);
SamplerState smp : register(s0);
float4 ps(PSIn i) : SV_TARGET { return tex.Sample(smp, i.uv); }
"#;

/// 0 — выключено, 1 — «Слегка», 2 — «Сильно»
static STRENGTH: AtomicU32 = AtomicU32::new(0);
/// окно, которое сейчас тащат (0 — никакое): «отпустили» обнуляет
static DRAGGING: AtomicIsize = AtomicIsize::new(0);
static STARTED: AtomicBool = AtomicBool::new(false);
static TX: LazyLock<TracedMutex<Option<Sender<isize>>>> = LazyLock::new(|| TracedMutex::new(None));

/// настройка поменялась (и при запуске программы)
pub fn set(strength: u32) {
    STRENGTH.store(strength.min(2), Ordering::SeqCst);
    if strength == 0 || STARTED.swap(true, Ordering::SeqCst) {
        return;
    }
    let (tx, rx) = channel::<isize>();
    *TX.lock() = Some(tx);
    std::thread::spawn(move || render_thread(rx));
    std::thread::spawn(hook_thread);
}

// ------------------------------------------------------------------ события

fn hook_thread() {
    unsafe extern "system" fn cb(_: HWINEVENTHOOK, event: u32, h: HWND, id_object: i32, id_child: i32, _: u32, _: u32) {
        if id_object != OBJID_WINDOW.0 || id_child != 0 || h.is_invalid() {
            return;
        }
        let id = h.0 as isize;
        if event == EVENT_SYSTEM_MOVESIZESTART {
            if STRENGTH.load(Ordering::SeqCst) == 0 {
                return;
            }
            DRAGGING.store(id, Ordering::SeqCst);
            if let Some(tx) = TX.lock().as_ref() {
                let _ = tx.send(id);
            }
        } else if event == EVENT_SYSTEM_MOVESIZEEND {
            let _ = DRAGGING.compare_exchange(id, 0, Ordering::SeqCst, Ordering::SeqCst);
        }
    }
    unsafe {
        let hook = SetWinEventHook(
            EVENT_SYSTEM_MOVESIZESTART,
            EVENT_SYSTEM_MOVESIZEEND,
            None,
            Some(cb),
            0,
            0,
            WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
        );
        if hook.is_invalid() {
            log::warn!("желейные окна: хук не поставился");
            return;
        }
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

/// один поток на всё: слой и видеокарта создаются при первом перетаскивании и освобождаются после 20 с покоя
fn render_thread(rx: Receiver<isize>) {
    let mut gpu: Option<Gpu> = None;
    loop {
        match rx.recv_timeout(Duration::from_secs(20)) {
            Ok(mut h) => {
                while let Ok(n) = rx.try_recv() {
                    h = n;
                }
                if STRENGTH.load(Ordering::SeqCst) == 0 {
                    continue;
                }
                if let Err(e) = session(&mut gpu, h) {
                    log::debug!("желейные окна: {e}");
                    // видеокарта могла «потеряться» (смена драйвера, сон) — в следующий раз создадим заново
                    gpu = None;
                }
            }
            Err(RecvTimeoutError::Timeout) => gpu = None,
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

// ------------------------------------------------------------------ одно перетаскивание

fn session(gpu: &mut Option<Gpu>, h: isize) -> Result<(), String> {
    let w = HWND(h as *mut _);
    if !eligible(w) {
        return Ok(());
    }
    let Some(r0) = frame_rect(w) else { return Ok(()) };
    let (fw, fh) = (r0.right - r0.left, r0.bottom - r0.top);
    // ждём, пока окно поедет: меняется размер — тянут за край, отпустили раньше — это был просто клик
    let moved = loop {
        if DRAGGING.load(Ordering::SeqCst) != h {
            return Ok(());
        }
        let Some(r) = frame_rect(w) else { return Ok(()) };
        if r.right - r.left != fw || r.bottom - r.top != fh {
            return Ok(());
        }
        if r.left != r0.left || r.top != r0.top {
            break r;
        }
        std::thread::sleep(Duration::from_millis(8));
    };
    if !super::glass::responsive(h) {
        return Ok(());
    }
    let Some(snap) = (unsafe { capture(w, &moved) }) else { return Ok(()) };
    let scale = match unsafe { GetDpiForWindow(w) } {
        0 => 1.0,
        d => d as f32 / 96.0,
    };
    let m = (18.0 * scale).round() as i32;
    let radius = if super::glass::build() >= 22000 { 8.0 * scale } else { 0.0 };
    let (tw, th) = (fw + 2 * m, fh + 2 * m);
    if tw > 8192 || th > 8192 {
        return Ok(());
    }
    let limit = (0.25 * fw.max(fh) as f32).clamp(60.0 * scale, 260.0 * scale).round();
    let pad = limit as i32;
    let (ow, oh) = (tw + 2 * pad, th + 2 * pad);
    let px = build_texture(&snap, fw as usize, fh as usize, m as usize, radius);

    if gpu.is_none() {
        *gpu = Some(unsafe { Gpu::new() }?);
    }
    let Some(g) = gpu.as_mut() else { return Ok(()) };
    unsafe { g.begin(&px, tw as u32, th as u32, ow as u32, oh as u32) }?;
    drop(px);

    let mut cur = POINT::default();
    let _ = unsafe { GetCursorPos(&mut cur) };
    let grab = [(cur.x - moved.left + m) as f32, (cur.y - moved.top + m) as f32];
    let origin_of = |r: &RECT| [(r.left - m) as f32, (r.top - m) as f32];
    let strength = STRENGTH.load(Ordering::SeqCst);
    let mut model = Model::new(tw as f32, th as f32, grab, origin_of(&moved), strength, limit);
    let uv = mesh_uv();
    let mut pts = Vec::with_capacity(uv.len());

    // первый кадр — картинка ровно на месте окна; только потом прячем настоящее окно (без мигания)
    model.mesh(SUB, &mut pts);
    let o = origin_of(&moved);
    unsafe { g.show_at(o[0] as i32 - pad, o[1] as i32 - pad, ow, oh) };
    unsafe { g.draw(&pts, &uv, o[0] - limit, o[1] - limit) }?;
    let _ = unsafe { DwmFlush() };
    let Some(hidden) = Hidden::new(w) else {
        unsafe { g.hide() };
        return Ok(());
    };

    let mut last = Instant::now();
    let mut released: Option<Instant> = None;
    let result = loop {
        unsafe { g.pump() };
        let Some(r) = frame_rect(w) else { break Ok(()) };
        // прилипло к краю, развернулось, тянут за край — сразу настоящее окно
        if r.right - r.left != fw || r.bottom - r.top != fh || unsafe { IsZoomed(w).as_bool() } {
            break Ok(());
        }
        let origin = origin_of(&r);
        if released.is_none() && DRAGGING.load(Ordering::SeqCst) != h {
            model.release();
            released = Some(Instant::now());
        }
        let now = Instant::now();
        model.step(origin, (now - last).as_secs_f32());
        last = now;
        if model.settled(origin)
            || released.is_some_and(|t| t.elapsed() > Duration::from_millis(1500))
            || STRENGTH.load(Ordering::SeqCst) == 0
        {
            break Ok(());
        }
        model.mesh(SUB, &mut pts);
        let (ox, oy) = (origin[0] as i32 - pad, origin[1] as i32 - pad);
        unsafe { g.show_at(ox, oy, ow, oh) };
        if let Err(e) = unsafe { g.draw(&pts, &uv, ox as f32, oy as f32) } {
            break Err(e);
        }
    };
    // настоящее окно — сначала показать, потом убрать слой
    drop(hidden);
    let _ = unsafe { DwmFlush() };
    unsafe { g.hide() };
    result
}

/// текстурные координаты сетки (по строкам)
fn mesh_uv() -> Vec<[f32; 2]> {
    let mut v = Vec::with_capacity((SUB + 1) * (SUB + 1));
    for r in 0..=SUB {
        for c in 0..=SUB {
            v.push([c as f32 / SUB as f32, r as f32 / SUB as f32]);
        }
    }
    v
}

/// видимая рамка окна (без невидимых краёв для изменения размера)
fn frame_rect(w: HWND) -> Option<RECT> {
    unsafe {
        if !IsWindow(Some(w)).as_bool() {
            return None;
        }
        let mut r = RECT::default();
        let ok = DwmGetWindowAttribute(w, DWMWA_EXTENDED_FRAME_BOUNDS, &mut r as *mut _ as *mut _, std::mem::size_of::<RECT>() as u32)
            .is_ok()
            && r.right - r.left > 0;
        if !ok && GetWindowRect(w, &mut r).is_err() {
            return None;
        }
        Some(r)
    }
}

/// обычное окно программы с заголовком: не своё, не развёрнутое, не попиксельно прозрачное, не из исключений
fn eligible(w: HWND) -> bool {
    unsafe {
        if !IsWindow(Some(w)).as_bool() || !IsWindowVisible(w).as_bool() || GetAncestor(w, GA_ROOT) != w {
            return false;
        }
        if IsZoomed(w).as_bool() || IsHungAppWindow(w).as_bool() {
            return false;
        }
        let style = GetWindowLongPtrW(w, GWL_STYLE) as u32;
        let ex = GetWindowLongPtrW(w, GWL_EXSTYLE) as u32;
        if style & WS_CAPTION.0 != WS_CAPTION.0 || ex & (WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0) != 0 {
            return false;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(w, Some(&mut pid));
        if pid == 0 || pid == GetCurrentProcessId() {
            return false;
        }
        let mut cloaked = 0u32;
        if DwmGetWindowAttribute(w, DWMWA_CLOAKED, &mut cloaked as *mut _ as *mut _, 4).is_ok() && cloaked != 0 {
            return false;
        }
        let mut buf = [0u16; 128];
        let n = GetClassNameW(w, &mut buf) as usize;
        let class = String::from_utf16_lossy(&buf[..n]);
        if matches!(
            class.as_str(),
            "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" | "Windows.UI.Core.CoreWindow" | "ApplicationFrameWindow"
        ) {
            return false;
        }
        let exe = super::glass::exe_name(pid);
        if super::glass::get().exclude.iter().any(|x| !x.is_empty() && x.trim().eq_ignore_ascii_case(&exe)) {
            return false;
        }
        let Some(r) = frame_rect(w) else { return false };
        r.right - r.left >= 120 && r.bottom - r.top >= 80
    }
}

/// снимок видимой рамки окна (BGRA); None — не вышло или картинка пустая
unsafe fn capture(w: HWND, fr: &RECT) -> Option<Vec<u32>> {
    unsafe {
        let mut wr = RECT::default();
        GetWindowRect(w, &mut wr).ok()?;
        let (ww, wh) = (wr.right - wr.left, wr.bottom - wr.top);
        let (fw, fh) = (fr.right - fr.left, fr.bottom - fr.top);
        if ww <= 0 || wh <= 0 || (ww as i64 * wh as i64) > 40_000_000 {
            return None;
        }
        // рамка внутри окна (DWM мог вернуть её на кадр позже — тогда считаем от текущего окна)
        let mut cur = *fr;
        let _ = DwmGetWindowAttribute(w, DWMWA_EXTENDED_FRAME_BOUNDS, &mut cur as *mut _ as *mut _, std::mem::size_of::<RECT>() as u32);
        let (dx, dy) = ((cur.left - wr.left).clamp(0, ww), (cur.top - wr.top).clamp(0, wh));
        if dx + fw > ww || dy + fh > wh {
            return None;
        }
        let screen = GetDC(None);
        let cap = Dib::new(screen, ww, wh);
        ReleaseDC(None, screen);
        let cap = cap?;
        if !PrintWindow(w, cap.dc, PRINT_WINDOW_FLAGS(PW_RENDERFULLCONTENT)).as_bool() || cap.looks_blank() {
            return None;
        }
        let src = std::slice::from_raw_parts(cap.bits, (ww * wh) as usize);
        let mut out = Vec::with_capacity((fw * fh) as usize);
        for y in 0..fh {
            let row = ((y + dy) * ww + dx) as usize;
            out.extend_from_slice(&src[row..row + fw as usize]);
        }
        Some(out)
    }
}

// ------------------------------------------------------------------ настоящее окно прячем

/// пока колышется картинка, настоящее окно полностью прозрачное; Drop — вернуть как было
struct Hidden {
    h: isize,
    /// прежняя прозрачность (окно уже было полупрозрачным — например, стекло Подоконника)
    alpha: u8,
    /// слой добавили мы — убрать
    added: bool,
}

impl Hidden {
    fn new(w: HWND) -> Option<Hidden> {
        let h = w.0 as isize;
        unsafe {
            let ex = GetWindowLongPtrW(w, GWL_EXSTYLE) as u32;
            let (alpha, added) = if ex & WS_EX_LAYERED.0 != 0 {
                let mut a = 255u8;
                let mut flags = LAYERED_WINDOW_ATTRIBUTES_FLAGS(0);
                // попиксельно прозрачное окно (UpdateLayeredWindow) — не трогаем
                if GetLayeredWindowAttributes(w, None, Some(&mut a), Some(&mut flags)).is_err() || flags.0 & LWA_ALPHA.0 == 0 {
                    return None;
                }
                (a, false)
            } else {
                SetWindowLongPtrW(w, GWL_EXSTYLE, (ex | WS_EX_LAYERED.0) as isize);
                (255, true)
            };
            super::glass::mark_hidden(h, true);
            let _ = SetLayeredWindowAttributes(w, COLORREF(0), 0, LWA_ALPHA);
            Some(Hidden { h, alpha, added })
        }
    }
}

impl Drop for Hidden {
    fn drop(&mut self) {
        let w = HWND(self.h as *mut _);
        unsafe {
            if IsWindow(Some(w)).as_bool() {
                let _ = SetLayeredWindowAttributes(w, COLORREF(0), self.alpha, LWA_ALPHA);
                if self.added {
                    let ex = GetWindowLongPtrW(w, GWL_EXSTYLE) as u32;
                    SetWindowLongPtrW(w, GWL_EXSTYLE, (ex & !WS_EX_LAYERED.0) as isize);
                }
            }
        }
        super::glass::mark_hidden(self.h, false);
    }
}

// ------------------------------------------------------------------ видеокарта и слой

struct Gpu {
    hwnd: HWND,
    dev: ID3D11Device,
    ctx: ID3D11DeviceContext,
    dcomp: IDCompositionDevice,
    _target: IDCompositionTarget,
    _visual: IDCompositionVisual,
    swap: IDXGISwapChain1,
    rtv: Option<ID3D11RenderTargetView>,
    size: (u32, u32),
    vs: ID3D11VertexShader,
    ps: ID3D11PixelShader,
    layout: ID3D11InputLayout,
    vb: ID3D11Buffer,
    ib: ID3D11Buffer,
    icount: u32,
    sampler: ID3D11SamplerState,
    blend: ID3D11BlendState,
    srv: Option<ID3D11ShaderResourceView>,
    visible: bool,
}

impl Gpu {
    unsafe fn new() -> Result<Gpu, String> {
        unsafe {
            let hwnd = create_overlay()?;
            match Self::with_window(hwnd) {
                Ok(g) => Ok(g),
                Err(e) => {
                    let _ = DestroyWindow(hwnd);
                    Err(e)
                }
            }
        }
    }

    unsafe fn with_window(hwnd: HWND) -> Result<Gpu, String> {
        let e = |what: &str, err: windows::core::Error| format!("{what}: {err}");
        unsafe {
            let (dev, ctx) = create_device()?;
            let dxgi: IDXGIDevice = dev.cast().map_err(|x| e("IDXGIDevice", x))?;
            let factory: IDXGIFactory2 = CreateDXGIFactory2(DXGI_CREATE_FACTORY_FLAGS(0)).map_err(|x| e("фабрика DXGI", x))?;
            let desc = DXGI_SWAP_CHAIN_DESC1 {
                Width: 64,
                Height: 64,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                Stereo: false.into(),
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                BufferCount: 2,
                Scaling: DXGI_SCALING_STRETCH,
                SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
                AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED,
                Flags: 0,
            };
            let swap = factory.CreateSwapChainForComposition(&dev, &desc, None).map_err(|x| e("цепочка кадров", x))?;
            let dcomp: IDCompositionDevice = DCompositionCreateDevice(&dxgi).map_err(|x| e("DirectComposition", x))?;
            let target = dcomp.CreateTargetForHwnd(hwnd, true).map_err(|x| e("цель композиции", x))?;
            let visual = dcomp.CreateVisual().map_err(|x| e("визуал", x))?;
            visual.SetContent(&swap).map_err(|x| e("SetContent", x))?;
            target.SetRoot(&visual).map_err(|x| e("SetRoot", x))?;
            dcomp.Commit().map_err(|x| e("Commit", x))?;

            let vsb = compile(s!("vs"), s!("vs_4_0"))?;
            let psb = compile(s!("ps"), s!("ps_4_0"))?;
            let (vsb, psb) = (blob(&vsb), blob(&psb));
            let mut vs = None;
            dev.CreateVertexShader(vsb, None, Some(&mut vs)).map_err(|x| e("вершинный шейдер", x))?;
            let mut ps = None;
            dev.CreatePixelShader(psb, None, Some(&mut ps)).map_err(|x| e("пиксельный шейдер", x))?;
            let elems = [
                D3D11_INPUT_ELEMENT_DESC {
                    SemanticName: s!("POSITION"),
                    SemanticIndex: 0,
                    Format: DXGI_FORMAT_R32G32_FLOAT,
                    InputSlot: 0,
                    AlignedByteOffset: 0,
                    InputSlotClass: D3D11_INPUT_PER_VERTEX_DATA,
                    InstanceDataStepRate: 0,
                },
                D3D11_INPUT_ELEMENT_DESC {
                    SemanticName: s!("TEXCOORD"),
                    SemanticIndex: 0,
                    Format: DXGI_FORMAT_R32G32_FLOAT,
                    InputSlot: 0,
                    AlignedByteOffset: 8,
                    InputSlotClass: D3D11_INPUT_PER_VERTEX_DATA,
                    InstanceDataStepRate: 0,
                },
            ];
            let mut layout = None;
            dev.CreateInputLayout(&elems, vsb, Some(&mut layout)).map_err(|x| e("формат вершин", x))?;

            let nverts = ((SUB + 1) * (SUB + 1)) as u32;
            let vdesc = D3D11_BUFFER_DESC {
                ByteWidth: nverts * 16,
                Usage: D3D11_USAGE_DYNAMIC,
                BindFlags: D3D11_BIND_VERTEX_BUFFER.0 as u32,
                CPUAccessFlags: D3D11_CPU_ACCESS_WRITE.0 as u32,
                MiscFlags: 0,
                StructureByteStride: 0,
            };
            let mut vb = None;
            dev.CreateBuffer(&vdesc, None, Some(&mut vb)).map_err(|x| e("буфер вершин", x))?;
            let idx = mesh_indices(SUB);
            let idesc = D3D11_BUFFER_DESC {
                ByteWidth: (idx.len() * 2) as u32,
                Usage: D3D11_USAGE_IMMUTABLE,
                BindFlags: D3D11_BIND_INDEX_BUFFER.0 as u32,
                CPUAccessFlags: 0,
                MiscFlags: 0,
                StructureByteStride: 0,
            };
            let idata = D3D11_SUBRESOURCE_DATA { pSysMem: idx.as_ptr() as *const _, SysMemPitch: 0, SysMemSlicePitch: 0 };
            let mut ib = None;
            dev.CreateBuffer(&idesc, Some(&idata), Some(&mut ib)).map_err(|x| e("буфер индексов", x))?;

            let sdesc = D3D11_SAMPLER_DESC {
                Filter: D3D11_FILTER_MIN_MAG_MIP_LINEAR,
                AddressU: D3D11_TEXTURE_ADDRESS_CLAMP,
                AddressV: D3D11_TEXTURE_ADDRESS_CLAMP,
                AddressW: D3D11_TEXTURE_ADDRESS_CLAMP,
                MipLODBias: 0.0,
                MaxAnisotropy: 1,
                ComparisonFunc: D3D11_COMPARISON_NEVER,
                BorderColor: [0.0; 4],
                MinLOD: 0.0,
                MaxLOD: D3D11_FLOAT32_MAX,
            };
            let mut sampler = None;
            dev.CreateSamplerState(&sdesc, Some(&mut sampler)).map_err(|x| e("сэмплер", x))?;
            let mut bdesc = D3D11_BLEND_DESC::default();
            bdesc.RenderTarget[0] = D3D11_RENDER_TARGET_BLEND_DESC {
                BlendEnable: true.into(),
                SrcBlend: D3D11_BLEND_ONE,
                DestBlend: D3D11_BLEND_INV_SRC_ALPHA,
                BlendOp: D3D11_BLEND_OP_ADD,
                SrcBlendAlpha: D3D11_BLEND_ONE,
                DestBlendAlpha: D3D11_BLEND_INV_SRC_ALPHA,
                BlendOpAlpha: D3D11_BLEND_OP_ADD,
                RenderTargetWriteMask: D3D11_COLOR_WRITE_ENABLE_ALL.0 as u8,
            };
            let mut blend = None;
            dev.CreateBlendState(&bdesc, Some(&mut blend)).map_err(|x| e("смешивание", x))?;

            let miss = || "не создалось".to_string();
            Ok(Gpu {
                hwnd,
                dev,
                ctx,
                dcomp,
                _target: target,
                _visual: visual,
                swap,
                rtv: None,
                size: (64, 64),
                vs: vs.ok_or_else(miss)?,
                ps: ps.ok_or_else(miss)?,
                layout: layout.ok_or_else(miss)?,
                vb: vb.ok_or_else(miss)?,
                ib: ib.ok_or_else(miss)?,
                icount: idx.len() as u32,
                sampler: sampler.ok_or_else(miss)?,
                blend: blend.ok_or_else(miss)?,
                srv: None,
                visible: false,
            })
        }
    }

    /// картинка окна в видеокарту и размер слоя
    unsafe fn begin(&mut self, px: &[u32], tw: u32, th: u32, ow: u32, oh: u32) -> Result<(), String> {
        let e = |what: &str, err: windows::core::Error| format!("{what}: {err}");
        unsafe {
            let desc = D3D11_TEXTURE2D_DESC {
                Width: tw,
                Height: th,
                MipLevels: 1,
                ArraySize: 1,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                Usage: D3D11_USAGE_IMMUTABLE,
                BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32,
                CPUAccessFlags: 0,
                MiscFlags: 0,
            };
            let data = D3D11_SUBRESOURCE_DATA { pSysMem: px.as_ptr() as *const _, SysMemPitch: tw * 4, SysMemSlicePitch: 0 };
            let mut tex: Option<ID3D11Texture2D> = None;
            self.dev.CreateTexture2D(&desc, Some(&data), Some(&mut tex)).map_err(|x| e("текстура", x))?;
            let tex = tex.ok_or("текстура не создалась")?;
            let mut srv = None;
            self.dev.CreateShaderResourceView(&tex, None, Some(&mut srv)).map_err(|x| e("вид текстуры", x))?;
            self.srv = srv;
            if (ow, oh) != self.size || self.rtv.is_none() {
                self.rtv = None;
                self.ctx.ClearState();
                self.ctx.Flush();
                if (ow, oh) != self.size {
                    self.swap
                        .ResizeBuffers(2, ow, oh, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SWAP_CHAIN_FLAG(0))
                        .map_err(|x| e("размер слоя", x))?;
                    self.size = (ow, oh);
                }
                let buf: ID3D11Texture2D = self.swap.GetBuffer(0).map_err(|x| e("кадр", x))?;
                let mut rtv = None;
                self.dev.CreateRenderTargetView(&buf, None, Some(&mut rtv)).map_err(|x| e("цель рисования", x))?;
                self.rtv = rtv;
            }
            Ok(())
        }
    }

    unsafe fn show_at(&mut self, x: i32, y: i32, w: i32, h: i32) {
        unsafe {
            let _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), x, y, w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW);
        }
        self.visible = true;
    }

    /// кадр: сетка (точки на экране) → координаты слоя, картинка, показать
    unsafe fn draw(&mut self, pts: &[[f32; 2]], uv: &[[f32; 2]], ox: f32, oy: f32) -> Result<(), String> {
        let e = |what: &str, err: windows::core::Error| format!("{what}: {err}");
        unsafe {
            let (w, h) = (self.size.0 as f32, self.size.1 as f32);
            let Some(rtv) = self.rtv.clone() else { return Err("нет цели рисования".into()) };
            let mut map = D3D11_MAPPED_SUBRESOURCE::default();
            self.ctx.Map(&self.vb, 0, D3D11_MAP_WRITE_DISCARD, 0, Some(&mut map)).map_err(|x| e("Map", x))?;
            let n = pts.len().min(uv.len()).min((SUB + 1) * (SUB + 1));
            let dst = std::slice::from_raw_parts_mut(map.pData as *mut [f32; 4], n);
            for i in 0..n {
                dst[i] = [(pts[i][0] - ox) / w * 2.0 - 1.0, 1.0 - (pts[i][1] - oy) / h * 2.0, uv[i][0], uv[i][1]];
            }
            self.ctx.Unmap(&self.vb, 0);

            self.ctx.OMSetRenderTargets(Some(&[Some(rtv.clone())]), None);
            self.ctx.ClearRenderTargetView(&rtv, &[0.0, 0.0, 0.0, 0.0]);
            self.ctx.RSSetViewports(Some(&[D3D11_VIEWPORT { TopLeftX: 0.0, TopLeftY: 0.0, Width: w, Height: h, MinDepth: 0.0, MaxDepth: 1.0 }]));
            self.ctx.IASetInputLayout(&self.layout);
            let vbs = [Some(self.vb.clone())];
            let stride = 16u32;
            let offset = 0u32;
            self.ctx.IASetVertexBuffers(0, 1, Some(vbs.as_ptr()), Some(&stride), Some(&offset));
            self.ctx.IASetIndexBuffer(&self.ib, DXGI_FORMAT_R16_UINT, 0);
            self.ctx.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            self.ctx.VSSetShader(&self.vs, None);
            self.ctx.PSSetShader(&self.ps, None);
            self.ctx.PSSetShaderResources(0, Some(&[self.srv.clone()]));
            self.ctx.PSSetSamplers(0, Some(&[Some(self.sampler.clone())]));
            self.ctx.OMSetBlendState(&self.blend, None, 0xFFFF_FFFF);
            self.ctx.DrawIndexed(self.icount, 0, 0);
            // ждёт кадра экрана — это и есть частота анимации
            self.swap.Present(1, DXGI_PRESENT(0)).ok().map_err(|x| e("Present", x))?;
            Ok(())
        }
    }

    /// убрать слой и картинку (текстура освобождается сразу)
    unsafe fn hide(&mut self) {
        unsafe {
            if self.visible {
                let _ = ShowWindow(self.hwnd, SW_HIDE);
                self.visible = false;
            }
            self.srv = None;
            self.ctx.ClearState();
            let _ = self.dcomp.Commit();
            self.pump();
        }
    }

    unsafe fn pump(&self) {
        unsafe {
            let mut msg = MSG::default();
            while PeekMessageW(&mut msg, Some(self.hwnd), 0, 0, PM_REMOVE).as_bool() {
                DispatchMessageW(&msg);
            }
        }
    }
}

impl Drop for Gpu {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

unsafe extern "system" fn overlay_proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if msg == WM_NCHITTEST {
        return LRESULT(HTTRANSPARENT as isize);
    }
    unsafe { DefWindowProcW(h, msg, wp, lp) }
}

/// прозрачный слой поверх всего: мышь проходит насквозь, фокус не берёт, в панели задач не виден
unsafe fn create_overlay() -> Result<HWND, String> {
    unsafe {
        let inst = GetModuleHandleW(PCWSTR::null()).map_err(|x| format!("модуль: {x}"))?;
        let class = w!("PodokonnikWobbly");
        let wc = WNDCLASSW { lpfnWndProc: Some(overlay_proc), hInstance: inst.into(), lpszClassName: class, ..Default::default() };
        RegisterClassW(&wc);
        let h = CreateWindowExW(
            WS_EX_NOREDIRECTIONBITMAP | WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            class,
            PCWSTR::null(),
            WS_POPUP,
            0,
            0,
            64,
            64,
            None,
            None,
            Some(wc.hInstance),
            None,
        )
        .map_err(|x| format!("слой: {x}"))?;
        let _ = SetLayeredWindowAttributes(h, COLORREF(0), 255, LWA_ALPHA);
        Ok(h)
    }
}

unsafe fn create_device() -> Result<(ID3D11Device, ID3D11DeviceContext), String> {
    let levels: [D3D_FEATURE_LEVEL; 3] = [D3D_FEATURE_LEVEL_11_0, D3D_FEATURE_LEVEL_10_1, D3D_FEATURE_LEVEL_10_0];
    let mut last = String::new();
    // без видеокарты (удалённый стол, старый драйвер) — программная отрисовка WARP
    for kind in [D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP] {
        let kind: D3D_DRIVER_TYPE = kind;
        let mut dev = None;
        let mut ctx = None;
        let r = unsafe {
            D3D11CreateDevice(
                None,
                kind,
                Default::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                Some(&levels),
                D3D11_SDK_VERSION,
                Some(&mut dev),
                None,
                Some(&mut ctx),
            )
        };
        match (r, dev, ctx) {
            (Ok(()), Some(d), Some(c)) => return Ok((d, c)),
            (Err(x), _, _) => last = x.to_string(),
            _ => last = "устройство не создалось".into(),
        }
    }
    Err(format!("Direct3D 11: {last}"))
}

unsafe fn compile(entry: PCSTR, target: PCSTR) -> Result<ID3DBlob, String> {
    unsafe {
        let mut code: Option<ID3DBlob> = None;
        let mut err: Option<ID3DBlob> = None;
        let r = D3DCompile(SHADER.as_ptr() as *const _, SHADER.len(), PCSTR::null(), None, None, entry, target, 0, 0, &mut code, Some(&mut err));
        if let Err(x) = r {
            let msg = err.map(|b| String::from_utf8_lossy(blob(&b)).to_string()).unwrap_or_default();
            return Err(format!("шейдер: {x} {msg}"));
        }
        code.ok_or_else(|| "шейдер: пусто".to_string())
    }
}

fn blob(b: &ID3DBlob) -> &[u8] {
    unsafe { std::slice::from_raw_parts(b.GetBufferPointer() as *const u8, b.GetBufferSize()) }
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
