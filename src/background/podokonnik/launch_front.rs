//! Подоконник 6.1.4: программы, запущенные из дока или «Пуска», часто открывались ПОЗАДИ других окон.
//! Окна дока не забирают фокус, поэтому у Подоконника нет права отдать его новой программе, и Windows
//! оставляет её на заднем плане. После запуска ждём первое окно новой программы (до 10 с) и выводим его
//! вперёд через службу — но только если пользователь за это время сам никуда не переключился.

use std::sync::Once;
use std::time::{Duration, Instant};

use crate::platform::{
    hook::{HookManager, WindowEvent},
    window::{Window, WindowsWindowExt},
};
use crate::utils::lock_free::TracedMutex;

/// когда запустили и какое окно было активным в этот момент
static PENDING: TracedMutex<Option<(Instant, isize)>> = TracedMutex::new(None);
const WAIT: Duration = Duration::from_secs(10);

pub fn arm() {
    static SUBSCRIBE: Once = Once::new();
    SUBSCRIBE.call_once(|| {
        HookManager::subscribe(|(event, window)| on_event(event, window));
    });
    let fg = Window::get_foregrounded().hwnd().0 as isize;
    *PENDING.lock() = Some((Instant::now(), fg));
}

fn on_event(event: WindowEvent, window: Window) {
    if !matches!(
        event,
        WindowEvent::Shown | WindowEvent::Uncloaked | WindowEvent::Foregrounded
    ) {
        return;
    }
    let mut pending = PENDING.lock();
    let Some((since, fg_at_launch)) = *pending else {
        return;
    };
    if since.elapsed() > WAIT {
        *pending = None;
        return;
    }
    let hwnd = window.hwnd().0 as isize;
    let foreground = Window::get_foregrounded().hwnd().0 as isize;
    if event == WindowEvent::Foregrounded {
        // новая программа сама вышла вперёд или пользователь переключился — больше не вмешиваемся
        if hwnd != fg_at_launch && window.process_id() != std::process::id() {
            *pending = None;
        }
        return;
    }
    if window.process_id() == std::process::id() || !window.is_interactable_and_not_hidden() {
        return;
    }
    if foreground != fg_at_launch || hwnd == foreground {
        *pending = None;
        return;
    }
    *pending = None;
    drop(pending);
    // фокус переводим не в потоке хука
    std::thread::spawn(move || {
        if let Err(e) = window.focus() {
            log::debug!("launched app to front failed: {e}");
        }
    });
}
