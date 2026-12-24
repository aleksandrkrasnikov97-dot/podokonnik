//! Подоконник 6.1.4: обои, которых не видно, выгружаются целиком. Раньше под развёрнутым окном видео и сцены только
//! вставали на паузу, а их движок, декодер и кадры оставались в памяти. Под нашими обоями Windows и так держит ту же
//! картинку (virtual_desktops/native_wallpaper.rs + poster.rs), поэтому окно обоев можно закрыть, а когда стол снова
//! виден — поднять: до его появления на столе тот же кадр.
//! Обычная картинка на обоях движка не требует вовсе — её показывает сама Windows.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use seelen_core::resource::{SluResource, WidgetId};
use seelen_core::state::{MultimonitorBehaviour, WallpaperKind};

use super::wall_cover::{self, Area, Parking};
use crate::platform::hook::{HookManager, WindowEvent};
use crate::platform::monitor::Monitor;
use crate::platform::window::Window;
use crate::resources::RESOURCES;
use crate::state::FULL_STATE;
use crate::system_modules::apps::UserAppsManager;
use crate::virtual_desktops::{VdManager, native_wallpaper};
use crate::widgets::loader;
use crate::widgets::manager::{WIDGET_MANAGER, WidgetManager};

/// как часто проверяем, пока обои работают
const CHECK: Duration = Duration::from_secs(5);
/// ... и пока выгружены (обычно будит событие окна, это подстраховка)
const CHECK_PARKED: Duration = Duration::from_secs(2);

static PARKED: AtomicBool = AtomicBool::new(false);

/// обои сейчас выгружены: поднимать их окно нельзя
pub fn parked() -> bool {
    PARKED.load(Ordering::Acquire)
}

pub fn start() {
    let (tx, rx) = std::sync::mpsc::sync_channel::<()>(1);
    HookManager::subscribe(move |(event, _)| {
        if parked()
            && matches!(
                event,
                WindowEvent::Foregrounded
                    | WindowEvent::RectChanged
                    | WindowEvent::ForegroundRectChanged
                    | WindowEvent::Minimized
                    | WindowEvent::Hidden
                    | WindowEvent::Destroyed
            )
        {
            // уже стоит одна просьба — второй не надо
            let _ = tx.try_send(());
        }
    });

    crate::utils::spawn_named_thread("pk-wall-park", move || {
        // при запуске обои показываются как обычно
        std::thread::sleep(Duration::from_secs(20));
        let mut parking = Parking::default();
        let mut last = Instant::now();
        loop {
            let _ = rx.recv_timeout(if parking.parked { CHECK_PARKED } else { CHECK });
            if !crate::platform::session::is_interactive() {
                last = Instant::now();
                std::thread::sleep(Duration::from_secs(1));
                continue;
            }
            let dt = last.elapsed().as_secs_f32().min(CHECK.as_secs_f32() * 2.0);
            last = Instant::now();
            let ready = FULL_STATE.load().is_widget_enabled(&WidgetId::known_wall()) && native_wallpaper::is_mirrored();
            let covered = ready && is_covered();
            let still = ready && !covered && windows_can_show_it();
            match parking.step(dt, covered, still) {
                Some(true) => park(still),
                Some(false) => wake(),
                None => {}
            }
        }
    });
}

fn park(still: bool) {
    log::info!(
        "Подоконник: обои выгружены ({})",
        if still { "картинку показывает Windows" } else { "их не видно" }
    );
    PARKED.store(true, Ordering::Release);
    loader::stop_widget(&WidgetId::known_wall());
}

fn wake() {
    log::info!("Подоконник: обои снова видны — поднимаю");
    PARKED.store(false, Ordering::Release);
    let id = WidgetId::known_wall();
    WIDGET_MANAGER.deployments.get(&id, |deploy| {
        deploy.reconcile();
        if WidgetManager::may_run_now(&id) {
            deploy.start_all_webviews();
        }
    });
}

fn is_covered() -> bool {
    let Ok(monitors) = Monitor::enumerate() else { return false };
    let areas: Vec<Area> = monitors.iter().filter_map(|m| m.work_area().ok()).map(|r| (r.left, r.top, r.right, r.bottom)).collect();
    if areas.len() != monitors.len() {
        return false;
    }
    let windows: Vec<Area> = UserAppsManager::instance()
        .interactable_windows
        .map(|w| w.id.handle)
        .into_iter()
        .map(Window::from)
        .filter(|w| w.is_window() && w.is_visible() && !w.is_minimized() && !w.is_cloaked())
        .filter_map(|w| w.inner_rect().ok())
        .map(|r| (r.left, r.top, r.right, r.bottom))
        .collect();
    let pause_at = FULL_STATE.load().settings.by_widget.wall.coverage_pause_threshold;
    wall_cover::all_covered(&areas, &windows, pause_at)
}

/// на всех мониторах одна и та же обычная картинка без наших эффектов — Windows показывает её точно так же
fn windows_can_show_it() -> bool {
    let state = FULL_STATE.load();
    let wall = &state.settings.by_widget.wall;
    if wall.use_accent_color
        || super::wall_seasons::tod().on
        || (Monitor::enumerate().map_or(0, |m| m.len()) > 1 && matches!(wall.multimonitor_behaviour, MultimonitorBehaviour::Extend))
    {
        return false;
    }
    let mut ids = Vec::new();
    VdManager::instance().monitors.for_each(|(_, m)| ids.push(m.active_workspace().wallpaper.clone()));
    let Some(Some(id)) = ids.first().cloned() else { return false };
    if ids.iter().any(|x| x.as_ref() != Some(&id)) {
        return false;
    }
    // обрезка, отражение, размытие и прочие правки картинки умеет только наше окно
    if let Some(own) = state.settings.by_wallpaper.get(&id)
        && serde_json::to_value(own).ok() != serde_json::to_value(seelen_core::state::by_wallpaper::WallpaperInstanceSettings::default()).ok()
    {
        return false;
    }
    let Some(wp) = RESOURCES.wallpapers.get_sync(&id) else { return false };
    wp.r#type == WallpaperKind::Image
        && wp
            .filename
            .as_ref()
            .and_then(|f| std::path::Path::new(f).extension())
            .is_some_and(|e| matches!(e.to_string_lossy().to_lowercase().as_str(), "jpg" | "jpeg" | "png" | "bmp"))
}

/// Кадр, который сейчас лежит под обоями на рабочем столе Windows: окно обоев показывает его, пока видео или сцена
/// не готовы, — вместо чёрного экрана
pub fn poster(id: &seelen_core::resource::WallpaperId) -> Option<String> {
    let wp = RESOURCES.wallpapers.get_sync(id)?;
    if wp.r#type == WallpaperKind::Image {
        return None;
    }
    let src = wp.metadata().directory().ok()?.join(wp.filename.as_ref()?);
    super::poster::ready(&wp.id.to_string(), &src).map(|p| p.to_string_lossy().into_owned())
}
