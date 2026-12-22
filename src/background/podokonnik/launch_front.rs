//! Подоконник 6.1.4: программы, запущенные из дока или «Пуска», часто открывались ПОЗАДИ других окон.
//! Окна дока не забирают фокус, поэтому у Подоконника нет права отдать его новой программе, и Windows
//! оставляет её на заднем плане. После запуска ждём (до 10 с) первое окно процесса, который запустился
//! уже после нашего запуска, и выводим его вперёд через службу.
//!
//! Раньше ждали «пока пользователь никуда не переключился» — но «Пуск» при запуске сам закрывается, фокус
//! уходит на прошлое окно, и для программ из «Пуска» это не срабатывало. Теперь отличаем окно новой
//! программы по времени запуска её процесса.
//!
//! Но Проводник, программы из трея и приложения из Store открывают окно в процессе, который уже работал, и их
//! окна так и оставались позади — казалось, что программа не открылась. Такие окна узнаём по umid или .exe
//! того, что запускали (`launch_target`).

use std::path::Path;
use std::sync::Once;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use windows::Win32::{
    Foundation::{CloseHandle, FILETIME},
    System::Threading::{GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION},
};

use crate::platform::{
    hook::{HookManager, WindowEvent},
    window::{Window, WindowsWindowExt},
};
use crate::state::WEG_ITEMS_MANAGER;
use crate::system_modules::start::StartMenuManager;
use crate::utils::lock_free::TracedMutex;

use super::launch_target::{Target, app_id};

/// когда запустили (время Windows: 100-нс интервалы с 1601 года) и что
static PENDING: TracedMutex<Option<(u64, Target)>> = TracedMutex::new(None);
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

fn target_of(program: &str) -> Target {
    let menu = StartMenuManager::instance();
    let item = match app_id(program) {
        Some(umid) => menu.get_by_file_umid(umid),
        None if program.to_lowercase().ends_with(".lnk") => {
            menu.get_all().into_iter().find(|i| i.path.as_path() == Path::new(program))
        }
        None => None,
    };
    let item = item.map(|i| (i.umid.clone(), i.target.as_ref().map(|t| t.to_string_lossy().to_string())));
    let is_dir = app_id(program).is_none() && Path::new(program).is_absolute() && Path::new(program).is_dir();
    Target::new(program, is_dir, item)
}

/// Программа на доке запускается по umid через папку приложений Windows. Если ярлыка с таким umid в «Пуске» нет
/// (портативная программа, ярлык только на рабочем столе), Windows её там не найдёт — запускаем сам файл.
pub fn launchable(program: &str) -> String {
    use seelen_core::state::WegItem;
    let Some(umid) = app_id(program) else {
        return program.to_owned();
    };
    // «!» — приложения из Store: они есть в папке приложений всегда
    if umid.contains('!') || StartMenuManager::instance().get_by_file_umid(umid).is_some() {
        return program.to_owned();
    }
    let items = WEG_ITEMS_MANAGER.get();
    let path = [&items.left, &items.center, &items.right]
        .into_iter()
        .flatten()
        .find_map(|item| match item {
            WegItem::AppOrFile(data) if data.umid.as_deref() == Some(umid) && data.path.is_file() => {
                Some(data.path.to_string_lossy().to_string())
            }
            _ => None,
        });
    match path {
        Some(path) => {
            log::info!("{umid} is not in the start menu, launching {path}");
            path
        }
        None => program.to_owned(),
    }
}

pub fn arm(program: &str) {
    static SUBSCRIBE: Once = Once::new();
    SUBSCRIBE.call_once(|| {
        HookManager::subscribe(|(event, window)| on_event(event, window));
    });
    let at = now_filetime();
    let target = target_of(program);
    *PENDING.lock() = Some((at, target));
}

fn on_event(event: WindowEvent, window: Window) {
    if !matches!(event, WindowEvent::Shown | WindowEvent::Uncloaked) {
        return;
    }
    let Some((launched, target)) = PENDING.lock().clone() else {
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
    // окно программы, которая работала и раньше: наше, только если это та самая программа
    let is_new = process_started(pid).is_some_and(|started| started + EARLY >= launched);
    let is_target = || {
        target.is_known()
            && target.matches(
                window.app_user_model_id().as_ref().map(|u| u.as_str()),
                window.exe_path().ok().map(|p| p.to_string_lossy().to_string()).as_deref(),
            )
    };
    if !is_new && !is_target() {
        return;
    }
    *PENDING.lock() = None;
    if window.is_focused() {
        return;
    }
    // фокус переводим не в потоке хука
    std::thread::spawn(move || {
        // окно может ещё дорисовываться, и Windows откажет — пробуем ещё пару раз
        for attempt in 1..=3 {
            match window.focus() {
                Ok(()) => return,
                Err(e) => log::debug!("launched app to front failed ({attempt}): {e}"),
            }
            std::thread::sleep(Duration::from_millis(150));
            if window.is_focused() {
                return;
            }
        }
    });
}
