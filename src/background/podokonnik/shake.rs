//! Подоконник 6.1.4: «потряси мышь — курсор вырастет», как на Mac: быстро поводили мышью из стороны в сторону —
//! курсор плавно увеличивается втрое, перестали — возвращается к своему размеру. Размер меняем так же, как
//! ползунок «Размер указателя» в Windows, но без записи в настройки: если программа упадёт, после входа в
//! Windows размер всё равно будет прежним (а при следующем запуске программа сама вернёт его сразу).
//! Курсор опрашиваем 60 раз в секунду только когда настройка включена — это почти ничего не стоит.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::POINT;
use windows::Win32::UI::HiDpi::GetDpiForSystem;
use windows::Win32::UI::WindowsAndMessaging::{
    GetCursorPos, SYSTEM_PARAMETERS_INFO_ACTION, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW,
};

use super::shake_model::{Shake, grown_px};

/// столько мышь должна простоять, чтобы опрашивать её реже, секунд
const IDLE_AFTER_S: f64 = 2.0;
/// SPI_SETCURSORSIZE
const SPI_SETCURSORSIZE: SYSTEM_PARAMETERS_INFO_ACTION = SYSTEM_PARAMETERS_INFO_ACTION(0x2029);
/// за сколько вырастает и сколько держится после последнего качания, секунд
const GROW_S: f32 = 0.18;
const HOLD_S: f32 = 0.35;
const SHRINK_S: f32 = 0.35;

static ON: AtomicBool = AtomicBool::new(false);
static STARTED: AtomicBool = AtomicBool::new(false);

/// настройка поменялась (и при запуске программы)
pub fn set(on: bool) {
    ON.store(on, Ordering::SeqCst);
    if !on || STARTED.swap(true, Ordering::SeqCst) {
        return;
    }
    crate::utils::spawn_named_thread("pk-shake", run);
}

fn run() {
    // после сбоя курсор мог остаться большим — вернуть сразу
    apply(base_px());
    let clock = Instant::now();
    let scale = match unsafe { GetDpiForSystem() } {
        0 => 1.0,
        d => d as f32 / 96.0,
    };
    let mut det = Shake::new(scale);
    // 0 — обычный, 1 — самый большой
    let mut k = 0.0f32;
    let mut base = base_px();
    let mut applied = base;
    let mut last_shake = -10.0f64;
    let mut last = clock.elapsed().as_secs_f64();
    // мышь стоит — опрашиваем реже (15 раз в секунду вместо 60), тронули — снова часто
    let mut last_pos = (i32::MIN, i32::MIN);
    let mut last_move = last;
    loop {
        if !ON.load(Ordering::SeqCst) && k == 0.0 {
            std::thread::sleep(Duration::from_millis(500));
            last = clock.elapsed().as_secs_f64();
            continue;
        }
        let still = k == 0.0 && last - last_move > IDLE_AFTER_S;
        std::thread::sleep(Duration::from_millis(if still { 64 } else { 16 }));
        let t = clock.elapsed().as_secs_f64();
        let dt = (t - last) as f32;
        last = t;
        let mut p = POINT::default();
        let ok = unsafe { GetCursorPos(&mut p) }.is_ok();
        if ok && (p.x, p.y) != last_pos {
            last_pos = (p.x, p.y);
            last_move = t;
        }
        if ok && det.push(t, p.x as f32, p.y as f32) && ON.load(Ordering::SeqCst) {
            if k == 0.0 {
                // размер, выбранный в Windows или в Подоконнике, — от него и растём
                base = base_px();
            }
            last_shake = t;
        }
        let want_big = t - last_shake < HOLD_S as f64;
        k = if want_big { (k + dt / GROW_S).min(1.0) } else { (k - dt / SHRINK_S).max(0.0) };
        let px = grown_px(base, k);
        if px != applied && (k == 0.0 || k == 1.0 || px.abs_diff(applied) >= 6) {
            apply(px);
            applied = px;
        }
    }
}

/// размер указателя из настроек Windows, px
fn base_px() -> u32 {
    super::cursors::size_px().clamp(32, 256) as u32
}

fn apply(px: u32) {
    unsafe {
        let _ = SystemParametersInfoW(
            SPI_SETCURSORSIZE,
            0,
            Some(px as usize as *mut core::ffi::c_void),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        );
    }
}
