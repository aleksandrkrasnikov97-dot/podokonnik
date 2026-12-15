use std::{
    sync::{Arc, atomic::AtomicU8},
    time::Duration,
};

use seelen_core::{
    state::{Widget, WidgetInstanceMode, WidgetStatus},
    system_state::WindowHandle,
};
use tauri::{Emitter, Listener, Manager};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};
use uuid::Uuid;

use crate::{
    app::get_app_handle,
    get_tokio_handle,
    resources::RESOURCES,
    state::FULL_STATE,
    system_modules::monitors::MonitorManager,
    utils::lock_free::SyncHashMap,
    widgets::{
        WidgetWebviewLabel,
        manager::{GAME_MODE_ACTIVE, WIDGET_MANAGER},
        notify_widget_statuses_change,
        webview::{self, WidgetWebview},
    },
};

pub enum PodSource {
    Static,
    Runtime,
}

const LIVENESS_PROVE_INTERVAL: Duration = Duration::from_secs(5);
// Подоконник 6.0.9: было 3 с — на слабом ПК занятые окна (обои с тяжёлым видео) не успевали ответить,
// их перезагружали раз в несколько секунд, и экран мигал чёрным
const LIVENESS_PROVE_WAIT_TIMEOUT: Duration = Duration::from_secs(10);
const LIVENESS_PROVE_MAX_RETRIES: u8 = 5;
/// После скольких подряд неудачных перезагрузок пересоздать окно целиком
const LIVENESS_HARD_RESTART_AFTER: u8 = 3;
/// Сколько раз подряд можно пересоздать окно одного виджета, пока он так и не ответил
const LIVENESS_MAX_HARD_RESTARTS: u8 = 3;

/// Сколько раз пересоздавали окно виджета без ответа от него (по метке)
static HARD_RESTARTS: std::sync::LazyLock<crate::utils::lock_free::TracedMutex<std::collections::HashMap<String, u8>>> =
    std::sync::LazyLock::new(|| crate::utils::lock_free::TracedMutex::new(std::collections::HashMap::new()));
// Grace period after session resume or soft_restart to let the webview finish reloading.
const LIVENESS_RELOAD_GRACE_PERIOD: Duration = Duration::from_secs(10);
// Widgets sit occluded/background almost all the time, so the OS never signals real
// memory pressure to their renderer and the JS heap balloons unchecked. Simulating it
// periodically forces WebView2 to actually release freed pages back to the OS.
const MEMORY_PRESSURE_INTERVAL: Duration = Duration::from_secs(30);

pub struct WidgetDeployment {
    pub definition: Arc<Widget>,
    pub pods: SyncHashMap<WidgetWebviewLabel, WidgetPod>,
}

impl WidgetDeployment {
    pub fn new(definition: Arc<Widget>) -> Self {
        log::trace!("Registering widget: {}", definition.id);
        Self {
            definition,
            pods: SyncHashMap::new(),
        }
    }

    /// Will revaluate all widget instances and remove or add them based on current user settings
    pub fn reconcile(&self) {
        match self.definition.instances {
            WidgetInstanceMode::Single => {
                if self.pods.is_empty() {
                    let label = WidgetWebviewLabel::new(&self.definition.id, None, None);
                    let instance = WidgetPod::create(label, None, PodSource::Static);
                    self.pods.upsert(instance.label.clone(), instance);
                }
            }
            WidgetInstanceMode::Multiple => {
                let nil_id = Uuid::nil();
                if !self.definition.lazy && self.pods.is_empty() {
                    let label = WidgetWebviewLabel::new(&self.definition.id, None, Some(&nil_id));
                    let instance = WidgetPod::create(label, None, PodSource::Static);
                    self.pods.upsert(instance.label.clone(), instance);
                }

                let replicas_ids = FULL_STATE
                    .load()
                    .get_widget_instances_ids(&self.definition.id);

                // Remove deleted static instances; runtime pods are never evicted by reconcile.
                self.pods.retain(|(label, pod)| {
                    if matches!(pod.source, PodSource::Runtime) {
                        return true;
                    }
                    let instance_id = label.instance_id.expect("Missing instance id");
                    instance_id == nil_id || replicas_ids.contains(&instance_id)
                });

                // Add new instances
                for replica_id in replicas_ids {
                    if !self
                        .pods
                        .any(|(label, _)| label.instance_id == Some(replica_id))
                    {
                        let label =
                            WidgetWebviewLabel::new(&self.definition.id, None, Some(&replica_id));
                        let instance = WidgetPod::create(label, None, PodSource::Static);
                        self.pods.upsert(instance.label.clone(), instance);
                    }
                }
            }
            WidgetInstanceMode::ReplicaByMonitor => {
                let configs = FULL_STATE.load();
                let connected_ids = MonitorManager::instance().get_cached_ids();

                // Remove disabled or disconnected instances
                self.pods.retain(|(label, _)| {
                    let monitor_id = label.monitor_id.as_ref().expect("Missing monitor id");
                    connected_ids.contains(monitor_id)
                        && configs.is_widget_enable_on_monitor(&self.definition.id, monitor_id)
                });

                // Add new/enabled instances
                for monitor_id in connected_ids {
                    if self
                        .pods
                        .any(|(label, _)| label.monitor_id.as_ref() == Some(&monitor_id))
                    {
                        continue;
                    }

                    if !configs.is_widget_enable_on_monitor(&self.definition.id, &monitor_id) {
                        continue;
                    }

                    let label =
                        WidgetWebviewLabel::new(&self.definition.id, Some(&monitor_id), None);
                    let instance = WidgetPod::create(label, None, PodSource::Static);
                    self.pods.upsert(instance.label.clone(), instance);
                }
            }
        }
    }

    pub fn start_all_webviews(&self) {
        self.pods.for_each(|(_k, pod)| {
            pod.run(&self.definition);
        });
    }

    pub fn start_webview(&self, label: &WidgetWebviewLabel) {
        self.pods.get(label, |pod| {
            pod.run(&self.definition);
        });
    }

    pub fn create_runtime_instance(&self, instance_id: &Uuid, owner_hwnd: Option<WindowHandle>) {
        let label = WidgetWebviewLabel::new(&self.definition.id, None, Some(instance_id));
        let instance = WidgetPod::create(label, owner_hwnd, PodSource::Runtime);
        self.pods.upsert(instance.label.clone(), instance);
    }

    pub fn kill_pod(&self, label: &WidgetWebviewLabel) {
        self.pods.remove(label);
    }
}

pub struct WidgetPod {
    pub label: WidgetWebviewLabel,
    pub source: PodSource,

    window: Option<WidgetWebview>,
    _status: WidgetStatus,
    owner_hwnd: Option<WindowHandle>,

    live: Arc<tokio::sync::Notify>,
    liveness_prove_handle: Option<tokio::task::JoinHandle<()>>,
    memory_pressure_handle: Option<tokio::task::JoinHandle<()>>,
    retries: Arc<AtomicU8>,
}

impl WidgetPod {
    fn create(
        label: WidgetWebviewLabel,
        owner_hwnd: Option<WindowHandle>,
        source: PodSource,
    ) -> Self {
        Self {
            label,
            source,
            window: None,
            _status: WidgetStatus::Pending,
            owner_hwnd,
            live: Arc::new(tokio::sync::Notify::new()),
            liveness_prove_handle: None,
            memory_pressure_handle: None,
            retries: Arc::new(AtomicU8::new(0)),
        }
    }

    pub fn status(&self) -> &WidgetStatus {
        &self._status
    }

    pub fn hwnd(&self) -> Option<WindowHandle> {
        webview::native_window(&self.window.as_ref()?.0)
            .ok()
            .map(|window| window.handle())
    }

    pub fn set_status(&mut self, status: WidgetStatus) {
        log::trace!(target: &self.label.decoded, "status changed to: {status:?}");
        self._status = status;
        notify_widget_statuses_change();
    }

    pub fn is_ready(&self) -> bool {
        self.window.is_some() && self.status() == &WidgetStatus::Ready
    }

    pub fn soft_restart(&mut self) {
        if self.window.is_none() {
            // Pod was never started; leave it in Pending so run() can initialize it.
            return;
        }
        self.set_status(WidgetStatus::Restarting);
        if let Some(window) = &self.window {
            window.reload();
        }
    }

    /// Пересоздать окно виджета. Перезагрузка страницы не помогает, когда умерло само окно WebView2 —
    /// например, у обоев после перезапуска Проводника (их окно живёт внутри окна рабочего стола).
    pub fn hard_restart(&mut self) {
        self.set_status(WidgetStatus::Restarting);
        let held = get_app_handle().get_webview_window(&self.label.raw).is_some();
        if held && let Some(window) = &self.window {
            // обработчик WindowEvent::Destroyed сам пересоздаст окно
            if window.0.destroy().is_ok() {
                return;
            }
        }
        let label = self.label.clone();
        std::thread::spawn(move || recreate_pod(&label));
    }

    fn run(&mut self, definition: &Widget) {
        if self.status() != &WidgetStatus::Pending {
            return;
        }

        self.set_status(WidgetStatus::Creating);
        let window = match WidgetWebview::create(definition, &self.label, self.owner_hwnd) {
            Ok(window) => window,
            Err(err) => {
                log::error!("Failed to create webview: {}", err);
                self.set_status(WidgetStatus::CrashedOnCreation);
                return;
            }
        };
        self.set_status(WidgetStatus::Mounting);

        let label = self.label.clone();
        window.0.on_window_event(move |event| {
            if let tauri::WindowEvent::Destroyed = event {
                // Defer window creation off the UI message-loop thread.
                // Calling start_all_webviews() (→ WidgetWebview::create → builder.build)
                // synchronously here triggers a re-entrant ZwUserDestroyWindow while the
                // message pump is still inside the destruction handler, which causes the
                // APPLICATION_HANG_ENDTASK_HungThreadIsIdle crash.
                let label = label.clone();
                std::thread::spawn(move || recreate_pod(&label));
            }
        });

        if definition.debug {
            window.0.open_devtools();
        }

        // Подоконник: маленьким окнам (док, панель, меню, подсказки) хватает «низкого» уровня памяти —
        // WebView2 сам отдаёт системе кэши. Настройкам и обоям оставляем обычный.
        if !matches!(definition.id.as_str(), "@seelen/settings" | "@seelen/wallpaper-manager") {
            crate::widgets::webview::set_low_memory_target(&window.0);
        }

        // Подоконник 6.1.4: виджеты на рабочем столе — над значками, но под программами (это делает podokonnik::desk);
        // «всегда снизу» уводило бы их под сам рабочий стол. Фокус нужен, чтобы печатать заметку и считать с клавиатуры.
        if definition.id.as_str() == "@seelen/podokonnik-desk" {
            use crate::error::ResultLogExt;
            window.0.set_always_on_bottom(false).log_error();
            window.0.set_focusable(true).log_error();
        }

        // Подоконник 6.0.9: под «Пуском» — настоящее размытие рабочего стола (Windows 10 и 11)
        #[cfg(windows)]
        if definition.id.as_str() == "@seelen/apps-menu"
            && let Ok(h) = window.0.hwnd()
        {
            crate::podokonnik::glass::start_menu_blur(h.0 as isize);
        }

        // Подоконник: упал процесс WebView2 — раньше окно так и оставалось чёрным или застывшим до перезапуска
        // программы (у живых обоев — чёрный экран или застывшая картинка, у панели — стоят часы).
        let is_wall = definition.id.as_str() == "@seelen/wallpaper-manager";
        let failed_label = self.label.clone();
        crate::widgets::webview::on_process_failed(&window.0, move |kind| {
            let label = failed_label.clone();
            log::warn!("WebView2 {label}: сбой процесса (вид {kind})");
            if kind == 0 {
                // умер весь WebView2 — окна уже не оживить: перезапускаем программу (не чаще раза в 2 минуты)
                restart_after_webview_crash();
                return;
            }
            // 1–3 — упала или зависла страница; 4 — служебный процесс (в нём декодируется видео),
            // 6 — видеокарта: видео обоев после этого остаётся чёрным
            if matches!(kind, 1..=3) || (is_wall && matches!(kind, 4 | 6)) {
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_millis(800));
                    WIDGET_MANAGER.deployments.get(&label.widget_id, |deployment| {
                        deployment.pods.get(&label, |pod| pod.soft_restart());
                    });
                });
            }
        });

        self.window = Some(window);
        notify_widget_statuses_change();
        self.start_liveness_prove();
        // Подоконник: «имитация нехватки памяти» раз в 30 с заставляет WebView2 выбрасывать кадры и буферы —
        // живые обои от этого мигали и подвисали. Обоям она не нужна (там почти один <video>).
        if !is_wall {
            self.start_memory_pressure_simulation();
        }
    }

    fn start_memory_pressure_simulation(&mut self) {
        let Some(window) = &self.window else {
            return;
        };
        let webview = window.handle();

        let handle = get_tokio_handle().spawn(async move {
            loop {
                tokio::time::sleep(MEMORY_PRESSURE_INTERVAL).await;
                webview::simulate_memory_pressure(&webview);
            }
        });

        self.memory_pressure_handle = Some(handle);
    }

    fn start_liveness_prove(&mut self) {
        if let Some(window) = &self.window {
            let live = self.live.clone();
            window.0.listen("internal::liveness-pong", move |_event| {
                live.notify_waiters();
            });
        }

        let live = self.live.clone();
        let label = self.label.clone();
        let retries = self.retries.clone();

        let handle = get_tokio_handle().spawn(async move {
            let app = get_app_handle();
            let mut was_suspended = false;

            loop {
                tokio::time::sleep(LIVENESS_PROVE_INTERVAL).await;
                if !crate::platform::session::is_interactive() {
                    was_suspended = true;
                    continue;
                }

                // After session resume, reset state and wait for webview to finish reloading.
                if was_suspended {
                    was_suspended = false;
                    retries.store(0, std::sync::atomic::Ordering::SeqCst);
                    tokio::time::sleep(LIVENESS_RELOAD_GRACE_PERIOD).await;
                    continue;
                }

                let _ = app.emit_to(&label.raw, "internal::liveness-ping", ());

                tokio::select! {
                    _ = live.notified() => {
                        // Widget is healthy: reset consecutive failure counter.
                        retries.store(0, std::sync::atomic::Ordering::SeqCst);
                        HARD_RESTARTS.lock().remove(&label.raw);
                    }
                    _ = tokio::time::sleep(LIVENESS_PROVE_WAIT_TIMEOUT) => {
                        let attempt = retries.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                        // Подоконник: один пропуск прощаем — окно могло быть просто занято
                        if attempt == 0 {
                            log::info!("Liveness prove missed once for {label}, waiting for the next one.");
                            continue;
                        }
                        log::warn!("Liveness prove failed for {label} (attempt {}/{LIVENESS_PROVE_MAX_RETRIES}), reloading webview.", attempt + 1);

                        let hard = attempt + 1 >= LIVENESS_HARD_RESTART_AFTER && {
                            let mut map = HARD_RESTARTS.lock();
                            let n = map.entry(label.raw.clone()).or_insert(0);
                            *n += 1;
                            *n <= LIVENESS_MAX_HARD_RESTARTS
                        };
                        if hard {
                            log::warn!("Recreating webview of {label}: reloading did not help.");
                            WIDGET_MANAGER.deployments.get(&label.widget_id, |deployment| {
                                deployment.pods.get(&label, |pod| {
                                    pod.hard_restart();
                                });
                            });
                            // у нового окна будет своя проверка
                            break;
                        } else if attempt < LIVENESS_PROVE_MAX_RETRIES {
                            WIDGET_MANAGER.deployments.get(&label.widget_id, |deployment| {
                                deployment.pods.get(&label, |pod| {
                                    pod.soft_restart();
                                });
                            });
                            // дать странице загрузиться, прежде чем снова проверять
                            tokio::time::sleep(LIVENESS_RELOAD_GRACE_PERIOD).await;
                        } else {
                            log::error!("Liveness prove failed for {label} too many times, giving up.");
                            let lang = rust_i18n::locale();
                            let widget_name = RESOURCES
                                .widgets
                                .read_async(&label.widget_id, |_, w| {
                                    w.metadata.display_name.get(&lang).to_string()
                                })
                                .await
                                .unwrap_or_else(|| label.widget_id.to_string());
                            app.dialog()
                                .message(t!("widget_liveness.failed_description", widget_name = widget_name))
                                .title(t!("widget_liveness.failed_title"))
                                .kind(MessageDialogKind::Error)
                                .buttons(MessageDialogButtons::Ok)
                                .show(|_| {});
                            break;
                        }
                    }
                }
            }
        });

        self.liveness_prove_handle = Some(handle);
    }
}

impl Drop for WidgetPod {
    fn drop(&mut self) {
        log::trace!(target: &self.label.decoded, "dropped");
        if let Some(handle) = self.liveness_prove_handle.take() {
            handle.abort();
        }
        if let Some(handle) = self.memory_pressure_handle.take() {
            handle.abort();
        }
    }
}

/// Подоконник: умер весь WebView2 (все окна программы чёрные или застывшие) — перезапустить программу.
/// Не чаще раза в 2 минуты, чтобы при постоянном сбое не уйти в бесконечный перезапуск.
pub static APP_EXITING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn restart_after_webview_crash() {
    // при выходе из программы WebView2 закрывается сам — это не сбой
    if APP_EXITING.load(std::sync::atomic::Ordering::SeqCst) {
        return;
    }
    static ONCE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if ONCE.swap(true, std::sync::atomic::Ordering::SeqCst) {
        return;
    }
    let mark = crate::utils::constants::SEELEN_COMMON
        .app_data_dir()
        .join("podokonnik")
        .join("webview-crash.txt");
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let last: u64 = std::fs::read_to_string(&mark)
        .ok()
        .and_then(|s| s.trim().parse().ok())
        .unwrap_or(0);
    if now.saturating_sub(last) < 120 {
        log::error!("WebView2 снова упал меньше чем через 2 минуты — не перезапускаемся");
        return;
    }
    let _ = std::fs::create_dir_all(mark.parent().unwrap_or(&mark));
    let _ = std::fs::write(&mark, now.to_string());
    log::error!("WebView2 упал целиком — перезапускаю Подоконник");
    std::thread::spawn(|| {
        std::thread::sleep(Duration::from_millis(500));
        get_app_handle().restart();
    });
}

/// Убрать под виджета и поднять заново (как после закрытия его окна).
fn recreate_pod(label: &WidgetWebviewLabel) {
    WIDGET_MANAGER.deployments.get(&label.widget_id, |deploy| {
        deploy.kill_pod(label);
        deploy.reconcile();
        // suspend_all() destroys every widget when game mode starts; respawning
        // here would bring them back on top of the game. resume_all() starts
        // them again once game mode ends.
        if !deploy.definition.lazy && !GAME_MODE_ACTIVE.load(std::sync::atomic::Ordering::Acquire) {
            deploy.start_all_webviews();
        }
    });
}

/// Пересоздать окна виджета (все его экземпляры) — например, обоев после перезапуска Проводника.
pub fn hard_restart_widget(id: &seelen_core::resource::WidgetId) {
    WIDGET_MANAGER.deployments.get(id, |deploy| {
        deploy.pods.for_each(|(_, pod)| pod.hard_restart());
    });
}

/// Перезагрузить страницы виджета (все его экземпляры) — например, обоев после сна.
pub fn soft_restart_widget(id: &seelen_core::resource::WidgetId) {
    WIDGET_MANAGER.deployments.get(id, |deploy| {
        deploy.pods.for_each(|(_, pod)| pod.soft_restart());
    });
}

/// Запустить виджет, который грузится по требованию (lazy), если он ещё не запущен.
pub fn ensure_widget_running(id: &seelen_core::resource::WidgetId) {
    WIDGET_MANAGER.deployments.get(id, |deploy| {
        deploy.reconcile();
        let player_always = id.as_str() == "@seelen/podokonnik-player" && crate::podokonnik::music::always_play();
        if player_always || !GAME_MODE_ACTIVE.load(std::sync::atomic::Ordering::Acquire) {
            deploy.start_all_webviews();
        }
    });
}

/// Закрыть все окна виджета (lazy-виджет сам больше не поднимется, пока его не позовут).
pub fn stop_widget(id: &seelen_core::resource::WidgetId) {
    WIDGET_MANAGER.deployments.get(id, |deploy| deploy.pods.clear());
}

/// Подоконник: всплывающие окна, которые грузятся по требованию (календарь, сеть, звук, меню и т. п.),
/// после первого открытия так и висели в памяти. Если такое окно спрятано больше ~3 минут — закрываем его
/// (при следующем вызове оно откроется заново). Проигрывателем музыки управляет сама музыка.
pub fn start_idle_reaper() {
    use std::collections::HashMap;
    static HIDDEN: std::sync::LazyLock<crate::utils::lock_free::TracedMutex<HashMap<String, u8>>> =
        std::sync::LazyLock::new(|| crate::utils::lock_free::TracedMutex::new(HashMap::new()));
    std::thread::spawn(|| {
        loop {
            std::thread::sleep(Duration::from_secs(60));
            // окна собираем под замком, а видимость спрашиваем уже без него
            let mut windows: Vec<(seelen_core::resource::WidgetId, WidgetWebviewLabel, tauri::WebviewWindow)> = Vec::new();
            WIDGET_MANAGER.deployments.for_each(|(id, deploy)| {
                // меню «Пуск» после первого открытия держим: его ждут мгновенно по клавише Win.
                // Подоконник 6.1.4: меню по правой кнопке, подсказки и превью окон дока тоже — их закрывали через
                // 3 минуты, и каждый следующий правый клик по доку заново поднимал окно (жалобы «меню медленно»)
                if !deploy.definition.lazy
                    || matches!(
                        id.as_str(),
                        "@seelen/podokonnik-player"
                            | "@seelen/apps-menu"
                            | "@seelen/podokonnik-desk"
                            | "@seelen/context-menu"
                            | "@seelen/tooltip"
                            | "@seelen/weg-preview"
                    )
                {
                    return;
                }
                deploy.pods.for_each(|(label, pod)| {
                    if let Some(w) = &pod.window {
                        windows.push((id.clone(), label.clone(), w.0.clone()));
                    }
                });
            });
            let mut kill = Vec::new();
            {
                let mut hidden = HIDDEN.lock();
                hidden.retain(|k, _| windows.iter().any(|(_, l, _)| &l.raw == k));
                for (id, label, w) in &windows {
                    let visible = w.is_visible().unwrap_or(true);
                    let n = hidden.entry(label.raw.clone()).or_insert(0);
                    if visible {
                        *n = 0;
                    } else {
                        *n += 1;
                        // окно настроек тяжёлое — закрываем через минуту, остальные через три
                        let limit = if id.as_str() == "@seelen/settings" { 1 } else { 3 };
                        if *n >= limit {
                            kill.push((id.clone(), label.clone()));
                        }
                    }
                }
                for (_, label) in &kill {
                    hidden.remove(&label.raw);
                }
            }
            for (id, label) in kill {
                log::trace!("closing idle widget {label}");
                WIDGET_MANAGER.deployments.get(&id, |deploy| deploy.kill_pod(&label));
            }
        }
    });
}
