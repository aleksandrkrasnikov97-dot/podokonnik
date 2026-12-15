//! Подоконник 6.1.4: режим для слабого компьютера (2–4 ГБ памяти, 2–4 потока).
//!
//! Включается сам один раз, если компьютер слабый (потом его можно выключить в настройках), и делает так:
//! - эффекты: не больше 20 кадров и меньше снежинок, поток эффектов — ниже обычного приоритета;
//! - окна программы (WebView2): спрятанные окна «засыпают» (таймеры раз в секунду), меньше памяти под JS;
//! - всплывающие окна закрываются через полминуты, а не через три минуты;
//! - данные о системе (процессор, память, сеть) опрашиваются реже;
//! - раз в пару минут программа отдаёт системе неиспользуемую память.
//!
//! Флаг лежит в `podokonnik/light.txt`: его читают ещё до запуска окон (настройки WebView2 задаются при создании).

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use crate::utils::constants::SEELEN_COMMON;

static ON: AtomicBool = AtomicBool::new(false);
static LOADED: AtomicBool = AtomicBool::new(false);

fn dir() -> PathBuf {
    SEELEN_COMMON.app_data_dir().join("podokonnik")
}

/// режим для слабого компьютера включён
pub fn on() -> bool {
    if !LOADED.swap(true, Ordering::AcqRel) {
        // самый первый запуск на слабом компьютере — сразу с режимом, ещё до первого окна
        if auto_once() {
            let _ = std::fs::write(dir().join("light.txt"), "1");
            log::info!("Подоконник: слабый компьютер — режим для слабого компьютера включён сам");
        }
        ON.store(dir().join("light.txt").exists(), Ordering::Release);
    }
    ON.load(Ordering::Acquire)
}

/// запомнить (вызывается при каждом сохранении настроек эффектов)
pub fn set(light: bool) {
    LOADED.store(true, Ordering::Release);
    ON.store(light, Ordering::Release);
    let p = dir().join("light.txt");
    if light {
        let _ = std::fs::create_dir_all(dir());
        let _ = std::fs::write(p, "1");
    } else {
        let _ = std::fs::remove_file(p);
    }
}

/// память компьютера (МБ) и сколько потоков у процессора
pub fn hardware() -> (u64, usize) {
    let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4);
    #[cfg(windows)]
    let mb = {
        use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
        let mut m = MEMORYSTATUSEX {
            dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
            ..Default::default()
        };
        if unsafe { GlobalMemoryStatusEx(&mut m) }.is_ok() { m.ullTotalPhys / (1024 * 1024) } else { 0 }
    };
    #[cfg(not(windows))]
    let mb = 0u64;
    (mb, threads)
}

/// слабый компьютер: до 4 ГБ памяти, или до 4 потоков при памяти до 8 ГБ
pub fn is_weak() -> bool {
    let (mb, threads) = hardware();
    (mb > 0 && mb <= 4600) || (threads <= 4 && mb > 0 && mb <= 8600)
}

/// один раз: на слабом компьютере режим включается сам. Возвращает true, если включили сейчас.
pub fn auto_once() -> bool {
    let marker = dir().join("light-auto.txt");
    if marker.exists() {
        return false;
    }
    let _ = std::fs::create_dir_all(dir());
    let (mb, threads) = hardware();
    let weak = is_weak();
    let _ = std::fs::write(&marker, format!("{mb} MB, {threads} threads, weak={weak}"));
    weak
}

/// раз в 2 минуты: если режим включён — отдать системе память, которую программа не трогает
pub fn start_trim() {
    std::thread::spawn(|| loop {
        std::thread::sleep(Duration::from_secs(120));
        if on() {
            trim_self();
        }
    });
}

#[cfg(windows)]
fn trim_self() {
    use windows::Win32::System::Threading::{GetCurrentProcess, SetProcessWorkingSetSize};
    unsafe {
        let _ = SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
    }
}

#[cfg(not(windows))]
fn trim_self() {}
