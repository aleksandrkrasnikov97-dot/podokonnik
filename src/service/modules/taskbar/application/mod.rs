#[cfg(windows)]
mod windows;

use std::{
    path::PathBuf,
    sync::{
        LazyLock,
        atomic::{AtomicBool, Ordering},
    },
};

use crate::error::Result;

use super::domain::TaskbarSystem;

#[cfg(windows)]
type Platform = windows::WindowsTaskbar;

/// Delay before each check of a hide pass. The first checks are close together because the OS
/// shell usually re-shows the taskbar right after it is hidden; the last ones are spaced out to
/// catch it re-showing later (after its own startup, display changes, etc.). Checks are cheap:
/// they only act on taskbars that are shown.
const HIDE_PASS_DELAYS_MS: [u64; 14] =
    [0, 50, 50, 50, 50, 50, 50, 50, 50, 50, 250, 500, 1000, 2000];

pub struct TaskbarManager {
    platform: Platform,
    /// Tracks whether we actually hid the native taskbar, so we only restore it
    /// when it was hidden by us (avoids unnecessary restores on settings changes/shutdown).
    hidden: AtomicBool,
    /// Set by every hide request and consumed by the worker before each pass, so a request
    /// that arrives while a pass is running is never lost: it schedules one more pass.
    hide_requested: AtomicBool,
    /// Only one worker thread runs hide passes at a time.
    hide_worker_running: AtomicBool,
    /// Подоконник 6.1.4: файл-метка «штатную панель прятали мы» уже записан этим процессом
    marked: AtomicBool,
}

/// Подоконник 6.1.4: метка на диске «штатную панель задач спрятал Подоконник». Флаг `hidden` живёт только в памяти
/// службы: после её перезапуска, сбоя или `taskkill` при удалении программы новая служба не знала, что панель
/// спрятана (автоскрытие Windows запоминает навсегда), и «вернуть» её было некому — «удалил, а панели задач нет».
fn marker_path() -> Option<PathBuf> {
    crate::platform::local_data_dir()
        .ok()
        .map(|dir| dir.join("native-taskbar-hidden"))
}

impl TaskbarManager {
    pub fn instance() -> &'static Self {
        static MANAGER: LazyLock<TaskbarManager> = LazyLock::new(TaskbarManager::create);
        &MANAGER
    }

    fn create() -> Self {
        Self {
            platform: Platform::create(),
            hidden: AtomicBool::new(false),
            hide_requested: AtomicBool::new(false),
            hide_worker_running: AtomicBool::new(false),
            marked: AtomicBool::new(false),
        }
    }

    fn mark(&self) {
        if self.marked.swap(true, Ordering::SeqCst) {
            return;
        }
        if let Some(path) = marker_path() {
            if let Some(dir) = path.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            if let Err(err) = std::fs::write(&path, b"1") {
                log::warn!("Failed to write the native taskbar marker: {err}");
            }
        }
    }

    /// Снимает метку; возвращает, была ли она (в этом процессе или на диске от прошлого запуска)
    fn unmark(&self) -> bool {
        let in_memory = self.marked.swap(false, Ordering::SeqCst);
        let on_disk = marker_path().is_some_and(|path| std::fs::remove_file(path).is_ok());
        in_memory || on_disk
    }

    pub fn hide(&'static self) {
        // Подоконник 6.1.4: служба останавливается и уже возвращает панель. Док ещё жив и, увидев показанную
        // панель, тут же просит спрятать её снова — эта запоздалая просьба оставляла Windows без панели задач
        // (при удалении программы и при выходе из неё)
        if crate::EXITING.load(Ordering::SeqCst) {
            log::debug!("Ignoring a hide request: the service is exiting");
            return;
        }
        self.hidden.store(true, Ordering::SeqCst);
        self.mark();
        self.hide_requested.store(true, Ordering::SeqCst);
        if self.hide_worker_running.swap(true, Ordering::SeqCst) {
            // the running worker will see `hide_requested` and run another pass
            return;
        }
        std::thread::spawn(move || {
            loop {
                while self.hide_requested.swap(false, Ordering::SeqCst) {
                    self.run_hide_pass();
                }
                self.hide_worker_running.store(false, Ordering::SeqCst);
                // A request may have arrived after the last swap but before releasing the worker
                // flag; its caller saw the worker as running and returned, so pick it up here
                // unless another worker already did.
                if !self.hide_requested.load(Ordering::SeqCst)
                    || self.hide_worker_running.swap(true, Ordering::SeqCst)
                {
                    break;
                }
            }
        });
    }

    pub fn restore(&self) -> Result<()> {
        let was_hidden = self.hidden.swap(false, Ordering::AcqRel);
        // 6.1.4: метка — панель спрятал прошлый запуск службы (сбой, перезапуск): вернуть её полностью,
        // а не только сделать видимой — иначе после выключения дока панель так и оставалась скрытой
        let was_marked = self.unmark();
        if !was_hidden && !was_marked {
            // 6.1.4: панель могла остаться прозрачной после прошлого запуска службы — вернём видимость
            self.platform.reveal();
            return Ok(());
        }
        log::info!("Restoring the native taskbar");
        self.platform.restore()
    }

    /// Подоконник 6.1.4: `slu-service.exe restore-taskbar` — из удаления программы, когда служба и программа уже
    /// закрыты и снова спрятать панель некому. Возвращает панель, если её прятал Подоконник: есть метка или панель
    /// всё ещё скрыта или прозрачна.
    pub fn restore_after_exit(&self) -> Result<()> {
        let was_marked = self.unmark();
        if !was_marked && !self.platform.looks_hidden() {
            return Ok(());
        }
        log::info!("Restoring the native taskbar left hidden (marker: {was_marked})");
        self.hidden.store(false, Ordering::SeqCst);
        self.platform.restore()
    }

    fn is_hidden(&self) -> bool {
        self.hidden.load(Ordering::SeqCst) && !crate::EXITING.load(Ordering::SeqCst)
    }

    fn run_hide_pass(&self) {
        let mut focus_moved = false;
        for delay in HIDE_PASS_DELAYS_MS {
            if delay > 0 {
                std::thread::sleep(std::time::Duration::from_millis(delay));
            }
            if !self.is_hidden() {
                // restored meanwhile; a later hide request schedules a new pass
                return;
            }
            match self.platform.hide(!focus_moved, || self.is_hidden()) {
                Ok(moved) => focus_moved |= moved,
                Err(err) => log::error!("Failed to hide the native taskbar: {err:?}"),
            }
        }
    }
}
