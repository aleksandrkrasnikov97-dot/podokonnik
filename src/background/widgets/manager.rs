use std::sync::{
    Arc, LazyLock,
    atomic::{AtomicBool, Ordering},
};

use seelen_core::{
    resource::WidgetId,
    state::{WidgetLoader, WidgetStatus},
    system_state::PowerMode,
};

use crate::{
    error::{Result, ResultLogExt},
    resources::RESOURCES,
    state::FULL_STATE,
    system_modules::{
        monitors::MonitorManager,
        power::{PowerEvent, PowerManager},
    },
    utils::lock_free::{SyncHashMap, TracedMutex},
    widgets::{WidgetWebviewLabel, loader::WidgetDeployment},
};

pub static WIDGET_MANAGER: LazyLock<WidgetManager> = LazyLock::new(WidgetManager::create);
pub static GAME_MODE_ACTIVE: AtomicBool = AtomicBool::new(false);

pub struct WidgetManager {
    /// group of widgets instances by widget resource id
    pub deployments: Deployments,
}

/// Подоконник 6.1.4: у каждого виджета свой замок. Раньше на всех был один, и пока создавалось окно одного виджета
/// (на занятом ПК — до пяти секунд), ждали все: переключение окон, док, панель и остальные виджеты.
#[derive(Default)]
pub struct Deployments(SyncHashMap<WidgetId, Arc<TracedMutex<Slot>>>);

struct Slot {
    deployment: WidgetDeployment,
    /// виджет выключили, пока кто-то ждал его замка: окна поднимать уже нельзя
    removed: bool,
}

impl Deployments {
    pub fn get<R>(&self, id: &WidgetId, f: impl FnOnce(&mut WidgetDeployment) -> R) -> Option<R> {
        let slot = self.0.get(id, |slot| slot.clone())?;
        let mut slot = slot.lock();
        (!slot.removed).then(|| f(&mut slot.deployment))
    }

    pub fn for_each(&self, mut f: impl FnMut((&WidgetId, &mut WidgetDeployment))) {
        for (id, slot) in self.0.map(|(id, slot)| (id.clone(), slot.clone())) {
            let mut slot = slot.lock();
            if !slot.removed {
                f((&id, &mut slot.deployment));
            }
        }
    }

    pub fn contains_key(&self, id: &WidgetId) -> bool {
        self.0.contains_key(id)
    }

    pub fn insert(&self, id: WidgetId, deployment: WidgetDeployment) {
        let slot = Slot { deployment, removed: false };
        self.0.upsert(id, Arc::new(TracedMutex::new(slot)));
    }

    /// Returns once its windows are gone, so the same widget can be created again right after.
    pub fn remove(&self, id: &WidgetId) {
        if let Some(slot) = self.0.remove(id) {
            let mut slot = slot.lock();
            slot.removed = true;
            slot.deployment.pods.clear();
        }
    }
}

impl WidgetManager {
    fn create() -> Self {
        let sub_id = MonitorManager::subscribe(|_event| {
            WIDGET_MANAGER.reconcile().log_error();
        });
        MonitorManager::set_event_handler_priority(&sub_id, 1);

        PowerManager::subscribe(|event| {
            if let PowerEvent::ModeChanged { mode } = event
                && FULL_STATE.load().settings.suspend_on_game_mode
            {
                match mode {
                    PowerMode::GameMode => WIDGET_MANAGER.suspend_all(),
                    _ => WIDGET_MANAGER.resume_all().log_error(),
                }
            }
        });
        // events are only emitted once the manager exists
        PowerManager::instance();

        Self {
            deployments: Deployments::default(),
        }
    }

    pub fn is_ready(&self, label: &WidgetWebviewLabel) -> bool {
        self.deployments
            .get(&label.widget_id, |deploy| {
                deploy.pods.any(|(key, pod)| key == label && pod.is_ready())
            })
            .unwrap_or(false)
    }

    pub fn set_status(&self, label: &WidgetWebviewLabel, status: WidgetStatus) {
        self.deployments.get(&label.widget_id, |deploy| {
            deploy.pods.get(label, |instance| {
                instance.set_status(status);
            });
        });
    }

    /// Подоконник 6.1.4: можно ли держать окно виджета, пока включён «Игровой режим» Windows. Обои — одно окно на все
    /// мониторы: закрывали его из-за игры на одном экране, и на втором обои пропадали.
    ///
    /// И не поднимать обои, пока их выгрузили как невидимые (podokonnik/wall_park.rs).
    pub fn may_run_now(id: &WidgetId) -> bool {
        if *id == WidgetId::known_wall() && crate::podokonnik::wall_park::parked() {
            return false;
        }
        !GAME_MODE_ACTIVE.load(Ordering::Acquire)
            || (*id == WidgetId::known_wall()
                && crate::platform::monitor::Monitor::enumerate().is_ok_and(|m| m.len() > 1))
    }

    pub fn suspend_all(&self) {
        GAME_MODE_ACTIVE.store(true, Ordering::Release);
        // Подоконник 6.1.3: «Играть всегда» — проигрыватель музыки в игре не закрываем
        let keep_player = crate::podokonnik::music::always_play();
        self.deployments.for_each(|(id, deploy)| {
            if keep_player && id.as_str() == "@seelen/podokonnik-player" {
                return;
            }
            // 6.1.4: меню «Пуск» не закрываем — иначе в игре по Win оно создавалось заново и открывалось с задержкой
            if id.as_str() == "@seelen/apps-menu" {
                return;
            }
            if Self::may_run_now(id) {
                return;
            }
            deploy.pods.clear();
        });
    }

    pub fn resume_all(&self) -> Result<()> {
        GAME_MODE_ACTIVE.store(false, Ordering::Release);
        self.reconcile()
    }

    pub fn reconcile(&self) -> Result<()> {
        // remove deleted resources
        for id in self.deployments.0.map(|(id, _)| id.clone()) {
            if !RESOURCES.widgets.contains_sync(&id) {
                self.deployments.remove(&id);
            }
        }

        let mut filtered = Vec::new();
        RESOURCES.widgets.iter_sync(|k, w| {
            if w.loader != WidgetLoader::Legacy {
                filtered.push((k.clone(), w.clone()));
            }
            true
        });

        let state = FULL_STATE.load();
        for (id, widget) in filtered {
            if !state.is_widget_enabled(&id) {
                self.deployments.remove(&id);
                continue;
            }

            if !self.deployments.contains_key(&id) {
                self.deployments
                    .insert(id.clone(), WidgetDeployment::new(widget));
            }
        }

        // lazy creation of webviews to reduce startup time
        std::thread::spawn(|| {
            fn reconcile(deployment: &WidgetDeployment) {
                deployment.reconcile();
                if !deployment.definition.lazy && WidgetManager::may_run_now(&deployment.definition.id) {
                    deployment.start_all_webviews();
                }
            }

            // More visual widgets load first
            for priority in [
                WidgetId::known_wall(),
                WidgetId::known_toolbar(),
                WidgetId::known_weg(),
            ] {
                WIDGET_MANAGER.deployments.get(&priority, |deployment| {
                    reconcile(deployment);
                });
            }

            // All other widgets
            WIDGET_MANAGER.deployments.for_each(|(_, deployment)| {
                reconcile(deployment);
            });
        });

        Ok(())
    }
}
