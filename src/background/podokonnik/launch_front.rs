//! Подоконник 6.1.4: программы, запущенные из дока или «Пуска», часто открывались ПОЗАДИ других окон.
//! Окна дока не забирают фокус, поэтому у Подоконника нет права отдать его новой программе, и Windows
//! оставляет её на заднем плане. После запуска ждём (до 10 с) первое окно процесса, который запустился
//! уже после нашего запуска, и выводим его вперёд через службу.
//!
//! Раньше ждали «пока пользователь никуда не переключился» — но «Пуск» при запуске сам закрывается, фокус
//! уходит на прошлое окно, и для программ из «Пуска» это не срабатывало. Теперь отличаем окно новой
//! программы по времени запуска её процесса.

use std::sync::Once;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use windows::Win32::{
    Foundation::{CloseHandle, FILETIME},
    System::Threading::{GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION},
};

use crate::platform::{
    hook::{HookManager, WindowEvent},
    window::Window,
};
use crate::utils::lock_free::TracedMutex;

/// когда запустили (время Windows: 100-нс интервалы с 1601 года)
static PENDING: TracedMutex<Option<u64>> = TracedMutex::new(None);
const WAIT: Duration = Duration::from_secs(10);
/// процесс мог стартовать чуть раньше, чем мы отметили запуск (ShellExecute через Проводник)
const EARLY: u64 = 2 * 10_000_000;

fn now_filetime() -> u64 {
    let since_unix = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    // 1601-01-01 → 1970-01-01 = 11644473600 с
    (since_unix.as_secs() + 11_644_473_600) * 10_000_000
        + u64::from(since_unix.subsec_nanos()) / 100
}

fn process_started(pid: u32) -> Option<u64> {
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let (mut c, mut e, mut k, mut u) = (
            FILETIME::default(),
            FILETIME::default(),
            FILETIME::default(),
            FILETIME::default(),
        );
        let ok = GetProcessTimes(h, &mut c, &mut e, &mut k, &mut u).is_ok();
        let _ = CloseHandle(h);
        ok.then(|| (u64::from(c.dwHighDateTime) << 32) | u64::from(c.dwLowDateTime))
    }
}

pub fn arm() {
    static SUBSCRIBE: Once = Once::new();
    SUBSCRIBE.call_once(|| {
        HookManager::subscribe(|(event, window)| on_event(event, window));
    });
    *PENDING.lock() = Some(now_filetime());
}

fn on_event(event: WindowEvent, window: Window) {
    if !matches!(event, WindowEvent::Shown | WindowEvent::Uncloaked) {
        return;
    }
    let Some(launched) = *PENDING.lock() else {
        return;
    };
    if now_filetime().saturating_sub(launched) > WAIT.as_nanos() as u64 / 100 {
        *PENDING.lock() = None;
        return;
    }
    let pid = window.process_id();
    if pid == std::process::id() || !window.is_interactable_and_not_hidden() {
        return;
    }
    // окно не новой программы (уже работала до запуска) — не наше дело
    let Some(started) = process_started(pid) else {
        return;
    };
    if started + EARLY < launched {
        return;
    }
    *PENDING.lock() = None;
    if window.is_focused() {
        return;
    }
    // фокус переводим не в потоке хука
    std::thread::spawn(move || {
        if let Err(e) = window.focus() {
            log::debug!("launched app to front failed: {e}");
        }
    });
}
