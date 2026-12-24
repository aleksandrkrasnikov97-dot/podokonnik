//! Подоконник поверх Seelen UI: наши функции (живые эффекты, перенос настроек из Подоконника 5.x).
//!
//! Эффекты рисует крейт `podokonnik-fx` в своём потоке и своём прозрачном окне; здесь — запуск при старте,
//! хранение настроек (`<папка данных>/podokonnik/fx.json`) и команды для окна настроек.

mod community;
pub mod cursors;
mod desk;
mod cursors_web;
mod ebm;
mod hotkeys;
pub mod icons;
pub mod glass;
mod icons_slu;
mod icons_web;
mod icons_win;
pub mod music;
#[cfg(windows)]
pub mod launch_front;
mod launch_target;
mod lockscreen;
pub mod poster;
mod backup;
mod desk_files;
mod desk_icons;
mod desk_sort;
mod legacy_windows;
mod tray;
mod video_lite;
mod vpn;
pub mod update;
pub mod saver;
pub mod selcolor;
mod shake;
mod shake_model;
mod load_log;
mod wall_cover;
pub mod wall_park;
mod wall_seasons;
pub mod wallpapers;
mod weather;
mod wobbly;
mod wobbly_model;
pub mod xstyle;
mod xstyle_body;

use std::path::PathBuf;
use std::sync::LazyLock;
use std::sync::atomic::{AtomicBool, Ordering};

use podokonnik_fx::{Fx, FxSettings};
use seelen_core::state::PodokonnikFxSettings;

use crate::error::{Result, ResultLogExt};
use crate::utils::constants::SEELEN_COMMON;
use crate::utils::lock_free::TracedMutex;

/// настроек ещё не было — первый запуск (новая установка или переход с 5.x)
static FIRST_RUN: AtomicBool = AtomicBool::new(false);
static FX: LazyLock<TracedMutex<Option<Fx>>> = LazyLock::new(|| TracedMutex::new(None));
static FX_SETTINGS: LazyLock<TracedMutex<PodokonnikFxSettings>> =
    LazyLock::new(|| TracedMutex::new(load_settings()));

/// запуск при старте приложения
/// стекло и анимация окон других программ: слушаем, какие окна показались и закрылись
fn start_windows_fx() {
    use crate::platform::hook::{HookManager, WindowEvent};
    use crate::platform::window::WindowsWindowExt;
    glass::start();
    HookManager::subscribe(|(event, window)| match event {
        // «показалось» glass ловит своим быстрым хуком
        // вернулось после смены рабочего стола — только стекло, без анимации
        WindowEvent::Uncloaked => glass::on_shown(window.hwnd().0 as isize, false),
        WindowEvent::Destroyed => glass::on_destroyed(window.hwnd().0 as isize),
        _ => {}
    });
}

/// где виден док на каждом мониторе: метка окна дока → (l, t, r, b, скругление)
static DOCKS: std::sync::LazyLock<TracedMutex<std::collections::HashMap<String, (i32, i32, i32, i32, f32)>>> =
    std::sync::LazyLock::new(|| TracedMutex::new(std::collections::HashMap::new()));

/// Подоконник 6.0.9: док выключили или его окно закрылось/спряталось, а снег так и лежал в воздухе там,
/// где был док. Оставляем только доки, чьё окно есть и видно.
fn prune_docks() -> bool {
    use tauri::Manager;
    let app = crate::app::get_app_handle();
    let mut d = DOCKS.lock();
    let before = d.len();
    d.retain(|id, _| {
        // 6.1.4: фигуры штатной панели в стиле Подоконника 5 (xstyle.rs) — не окна программы
        id.starts_with("xs:") || app.get_webview_window(id)
            .and_then(|w| w.is_visible().ok())
            .unwrap_or(false)
    });
    before != d.len()
}

/// 6.1.4: штатная панель задач в стиле Подоконника 5 (xstyle.rs): фигуры дока и трея (метки «xs:…»). `shaped` —
/// панель задач сейчас доком: снег лежит только на этих фигурах, а не на невидимом прямоугольнике всей панели
pub(crate) fn set_native_docks(list: Vec<(String, (i32, i32, i32, i32, f32))>, shaped: bool) {
    let changed = {
        let mut d = DOCKS.lock();
        let mut old: Vec<(String, (i32, i32, i32, i32, f32))> =
            d.iter().filter(|(k, _)| k.starts_with("xs:")).map(|(k, v)| (k.clone(), *v)).collect();
        let mut new = list.clone();
        old.sort_by(|a, b| a.0.cmp(&b.0));
        new.sort_by(|a, b| a.0.cmp(&b.0));
        let changed = old != new;
        if changed {
            d.retain(|k, _| !k.starts_with("xs:"));
            d.extend(list);
        }
        changed
    };
    podokonnik_fx::NATIVE_TB_SHAPED.store(shaped, Ordering::Relaxed);
    if changed {
        push_docks();
    }
}

fn start_dock_prune() {
    std::thread::spawn(|| loop {
        std::thread::sleep(std::time::Duration::from_secs(3));
        if prune_docks() {
            push_docks();
        }
    });
}

fn push_docks() {
    let docks: Vec<podokonnik_fx::DockRect> = DOCKS
        .lock()
        .iter()
        .map(|(id, &(l, t, r, b, radius))| {
            // постоянный номер по метке окна (не пересекается с настоящими окнами — отрицательный)
            let mut h: u32 = 2166136261;
            for c in id.bytes() {
                h ^= c as u32;
                h = h.wrapping_mul(16777619);
            }
            podokonnik_fx::DockRect { id: -((h as isize) | 1), l, t, r, b, radius }
        })
        .collect();
    if let Some(fx) = FX.lock().as_ref() {
        fx.set_docks(docks);
    }
}

/// Один раз включить «Экономить память» (все окна программы в одном процессе WebView2) — до запуска окон.
/// Подоконник 6.0.3: свой Alt+Tab Seelen (окно в памяти + постоянные снимки окон) и всплывающие окна
/// громкости/яркости по умолчанию выключены — работают штатные из Windows, как в 5.x. Один раз; кто
/// включал их сам (настройка уже записана), тех не трогаем.
pub fn memory_migrate_v2() {
    let marker = SEELEN_COMMON.app_data_dir().join("podokonnik").join("memory-v2.txt");
    if marker.exists() {
        return;
    }
    let _ = std::fs::create_dir_all(SEELEN_COMMON.app_data_dir().join("podokonnik"));
    let _ = std::fs::write(&marker, "1");
    let ids: [seelen_core::resource::WidgetId; 2] = ["@seelen/task-switcher".into(), "@seelen/flyouts".into()];
    let state = crate::state::FULL_STATE.load();
    if ids.iter().all(|id| state.settings.by_widget.others.contains_key(id)) {
        return;
    }
    crate::state::FULL_STATE.rcu(|state| {
        let mut state = state.cloned();
        for id in &ids {
            if !state.settings.by_widget.others.contains_key(id) {
                state.settings.set_widget_enabled(id, false);
            }
        }
        state
    });
    crate::state::FULL_STATE.load().write_settings().log_error();
}

pub fn memory_migrate() {
    let marker = SEELEN_COMMON.app_data_dir().join("podokonnik").join("memory-v1.txt");
    if marker.exists() {
        return;
    }
    let _ = std::fs::create_dir_all(SEELEN_COMMON.app_data_dir().join("podokonnik"));
    let _ = std::fs::write(&marker, "1");
    if crate::state::FULL_STATE.load().settings.unstable_optimizations {
        return;
    }
    crate::state::FULL_STATE.rcu(|state| {
        let mut state = state.cloned();
        state.settings.unstable_optimizations = true;
        state
    });
    crate::state::FULL_STATE.load().write_settings().log_error();
}

/// Подоконник 6.0.8: эффекты по умолчанию рисовались 60 раз в секунду на процессоре — это и грузило ЦП.
/// Один раз: у кого стояло 60 к/с, теперь 30 к/с (снег и листья на глаз не отличить). Кому надо — «Максимум».
fn fx_migrate_fps() {
    let marker = SEELEN_COMMON.app_data_dir().join("podokonnik").join("fx-fps-v2.txt");
    if marker.exists() {
        return;
    }
    let _ = std::fs::create_dir_all(SEELEN_COMMON.app_data_dir().join("podokonnik"));
    let _ = std::fs::write(&marker, "1");
    let mut s = FX_SETTINGS.lock().clone();
    if s.fps == 60 {
        s.fps = 30;
        save_settings(&s).log_error();
        *FX_SETTINGS.lock() = s;
    }
}

pub fn start() {
    // 6.1.4: один раз после обновления пересобрать пак значков для дока и «Пуска» (Store-приложения по umid,
    // Discord и Steam по настоящему .exe), чтобы значки везде совпадали с вкладкой «Значки»
    tauri::async_runtime::spawn(async {
        let mark = crate::utils::constants::SEELEN_COMMON
            .app_data_dir()
            .join("podokonnik")
            .join("icons-dock-v2.txt");
        if mark.exists() {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_secs(40)).await;
        match icons::refresh_dock_pack().await {
            Ok(()) => {
                let _ = std::fs::write(&mark, "1");
            }
            Err(e) => log::warn!("значки: пак для дока не пересобрался: {e}"),
        }
    });

    fx_migrate_fps();
    start_dock_prune();
    FX_SETTINGS.lock().cursor_px = cursors::size_px();
    let settings = FX_SETTINGS.lock().clone();
    let fx = podokonnik_fx::start(to_fx(&settings));
    *FX.lock() = Some(fx);
    push_docks();
    log::info!("Подоконник: эффекты запущены");
    tray::create(settings.enabled).log_error();
    // пауза обоев от батареи — только если так выбрано в «От батареи» («Обои на паузе»). Режим Seelen по
    // умолчанию ставил обои на паузу на любом ноутбуке без зарядки, и у людей «зависали» обои.
    set_wall_battery_pause(settings.battery >= 2);
    update::start();
    std::thread::spawn(|| {
        wallpapers::fix_we_web_wallpapers();
        wallpapers::refresh_stale_scenes();
    });
    tokio::spawn(async {
        wallpapers::import_from_5x().await;
        wallpapers::import_scenes_from_5x().await;
    });
    wall_seasons::start();
    wall_park::start();
    load_log::start();
    cursors::start();
    music::start();
    desk::start();
    hotkeys::sync(settings.hotkeys);
    weather::start();
    start_power_watch();
    saver::start();
    vpn::start();
    crate::widgets::loader::start_idle_reaper();
    // видео-обои больше экрана — облегчить (через полминуты, когда всё уже запустилось)
    std::thread::spawn(|| {
        std::thread::sleep(std::time::Duration::from_secs(30));
        video_lite::check_current();
    });
    start_windows_fx();
    xstyle::start();
    // Подоконник 6.0.9: «Пуск» грузился только при первом нажатии Win и открывался долго —
    // готовим его заранее, когда всё остальное уже запустилось
    std::thread::spawn(|| {
        // 6.1.4: было 20 с — нажатие Win в первые 20 с после запуска открывало «Пуск» с ожиданием. Док, панель
        // и обои готовы через 2–3 с, поэтому готовим «Пуск» сразу за ними
        std::thread::sleep(std::time::Duration::from_secs(6));
        let id: seelen_core::resource::WidgetId = "@seelen/apps-menu".into();
        if crate::state::FULL_STATE.load().is_widget_enabled(&id) {
            crate::widgets::loader::ensure_widget_running(&id);
        }
        // 6.1.4: и меню по правой кнопке — первый правый клик по доку больше не ждёт создания окна
        std::thread::sleep(std::time::Duration::from_secs(5));
        let menu: seelen_core::resource::WidgetId = "@seelen/context-menu".into();
        if crate::state::FULL_STATE.load().is_widget_enabled(&menu) {
            crate::widgets::loader::ensure_widget_running(&menu);
        }
    });
    // молния в грозу — вспышка на обоях
    crate::get_tokio_handle().spawn(async {
        let mut seen = 0u32;
        loop {
            tokio::time::sleep(std::time::Duration::from_millis(400)).await;
            let n = FX.lock().as_ref().map(|f| f.bolts()).unwrap_or(seen);
            if n != seen {
                seen = n;
                wall_seasons::flash();
            }
        }
    });
    // как в 5.x: при первом запуске Подоконник включается вместе с Windows (выключить — в «Общих»)
    if FIRST_RUN.swap(false, Ordering::SeqCst) {
        crate::app::SeelenUI::set_auto_start(true).log_error();
        crate::widgets::show_settings().log_error();
    }
}

pub fn stop() {
    glass::stop();
    xstyle::stop();
    let fx = FX.lock().take();
    if let Some(fx) = fx {
        fx.stop();
    }
}

pub fn fx_settings() -> PodokonnikFxSettings {
    FX_SETTINGS.lock().clone()
}

pub fn reset_fx_settings() -> Result<()> {
    crate::tauri_handlers::Handlers::podokonnik_set_fx(PodokonnikFxSettings::default())
}

/// время года по календарю (как «по календарю» в эффектах)
pub fn calendar_season() -> i32 {
    let now = time::OffsetDateTime::now_local().unwrap_or_else(|_| time::OffsetDateTime::now_utc());
    podokonnik_fx::engine::auto_season(now.month() as i32)
}

impl crate::tauri_handlers::Handlers {
    pub async fn podokonnik_install_wallpaper(item: seelen_core::state::PodokonnikWallpaperSource) -> Result<String> {
        wallpapers::install(item).await
    }

    pub fn podokonnik_apply_wallpaper(id: String) -> Result<()> {
        wallpapers::apply(&id)
    }

    pub fn podokonnik_apply_wallpaper_on(id: String, monitor: Option<String>) -> Result<()> {
        wallpapers::apply_on(&id, monitor)
    }

    pub fn podokonnik_wallpaper_add(folder: bool) {
        wallpapers::pick_and_add(folder)
    }

    pub async fn podokonnik_we_list() -> serde_json::Value {
        tokio::task::spawn_blocking(wallpapers::we_list).await.unwrap_or(serde_json::Value::Null)
    }

    pub async fn podokonnik_we_import(ids: Vec<String>) -> Result<u32> {
        wallpapers::we_import(ids).await
    }

    pub fn podokonnik_wallpapers_by_monitor() -> std::collections::HashMap<String, String> {
        wallpapers::per_monitor()
    }

    pub fn podokonnik_video_lite_get() -> bool {
        video_lite::enabled()
    }

    pub fn podokonnik_video_lite_set(on: bool) -> Result<()> {
        video_lite::set_enabled(on)
    }

    pub fn podokonnik_get_cursors() -> seelen_core::state::PodokonnikCursorState {
        cursors::state()
    }

    pub async fn podokonnik_set_cursors(settings: seelen_core::state::PodokonnikCursorSettings) -> Result<()> {
        cursors::set(settings).await
    }

    pub fn podokonnik_set_cursor_size(size: i32) -> Result<()> {
        cursors::size_set(size)?;
        let mut s = FX_SETTINGS.lock().clone();
        s.cursor_px = cursors::size_px();
        Self::podokonnik_set_fx(s)
    }

    pub fn podokonnik_get_icons() -> seelen_core::state::PodokonnikIconState {
        icons::state()
    }

    pub async fn podokonnik_set_icons(settings: seelen_core::state::PodokonnikIconSettings) -> Result<()> {
        icons::set(settings).await
    }

    pub async fn podokonnik_icons_restore() -> Result<()> {
        icons::restore().await
    }

    pub fn podokonnik_restart_explorer() -> Result<()> {
        icons::restart_explorer()?;
        // окно обоев живёт внутри окна рабочего стола и умирает вместе с Проводником — пересоздаём,
        // когда рабочий стол поднимется
        std::thread::spawn(|| {
            std::thread::sleep(std::time::Duration::from_secs(4));
            crate::widgets::loader::hard_restart_widget(&seelen_core::resource::WidgetId::known_wall());
        });
        Ok(())
    }

    /// док сообщает, где он виден на экране (или что спрятан) — снег копится на нём, как на панели задач
    pub fn podokonnik_dock_rect(id: String, rect: Option<Vec<i32>>, radius: f32) {
        {
            let mut d = DOCKS.lock();
            match rect {
                Some(r) if r.len() == 4 => {
                    d.insert(id, (r[0], r[1], r[2], r[3], radius));
                }
                _ => {
                    d.remove(&id);
                }
            }
        }
        push_docks();
    }

    pub fn podokonnik_windows_get() -> seelen_core::state::PodokonnikWindows {
        glass::get()
    }

    pub fn podokonnik_windows_set(settings: seelen_core::state::PodokonnikWindows) -> Result<()> {
        glass::set(settings)
    }

    pub fn podokonnik_vpn_get() -> seelen_core::state::PodokonnikVpn {
        vpn::get()
    }

    pub async fn podokonnik_vpn_set(on: bool) -> Result<()> {
        vpn::set(on).await
    }

    pub async fn podokonnik_vpn_toggle() -> Result<()> {
        vpn::toggle().await
    }

    pub fn podokonnik_vpn_open() -> Result<()> {
        vpn::open()
    }

    pub fn podokonnik_vpn_button(on: bool) -> Result<()> {
        vpn::set_button(on)
    }

    pub fn podokonnik_desk_list() -> serde_json::Value {
        desk::list()
    }

    pub fn podokonnik_desk_add(kind: String) -> Result<serde_json::Value> {
        desk::add(&kind)
    }

    pub fn podokonnik_desk_update(id: String, patch: serde_json::Value) -> Result<()> {
        desk::update(&id, patch)
    }

    /// 6.1.4: общий стиль виджетов
    pub fn podokonnik_desk_style() -> serde_json::Value {
        desk::common_style()
    }

    pub fn podokonnik_desk_style_all(patch: serde_json::Value) -> Result<()> {
        desk::style_all(patch)
    }

    /// 6.1.4: на папку перетащили ярлыки
    pub fn podokonnik_desk_folder_add(id: String, paths: Vec<String>) -> Result<()> {
        desk::folder_add(&id, paths)
    }

    /// 6.1.4: разложить ярлыки рабочего стола по папкам, вернуть как было, раскладывать новые самому
    pub async fn podokonnik_desk_sort() -> Result<serde_json::Value> {
        tokio::task::spawn_blocking(|| desk::sort(true)).await.map_err(|e| e.to_string())?
    }

    pub async fn podokonnik_desk_unsort() -> Result<()> {
        tokio::task::spawn_blocking(desk::unsort).await.map_err(|e| e.to_string())?
    }

    pub fn podokonnik_desk_sort_state() -> serde_json::Value {
        desk::sort_state()
    }

    pub async fn podokonnik_desk_sort_auto(on: bool) -> Result<serde_json::Value> {
        tokio::task::spawn_blocking(move || desk::set_auto_sort(on)).await.map_err(|e| e.to_string())?
    }

    pub fn podokonnik_desk_remove(id: String) -> Result<()> {
        desk::remove(&id)
    }

    pub fn podokonnik_desk_glass(id: String, radius: Option<i32>) -> Result<()> {
        desk::set_glass(&id, radius)
    }

    /// 6.1.4: точная форма панели «Пуска» в пикселях окна — по ней обрезается размытие
    pub fn podokonnik_start_menu_shape(x: i32, y: i32, w: i32, h: i32, radius: i32) {
        glass::set_start_menu_shape(x, y, w, h, radius);
    }

    /// 6.1.4: есть ли настоящее размытие под окнами (на новых Windows 11 — нет, стекло рисует страница)
    pub fn podokonnik_blur_ok() -> bool {
        glass::dwm_blur_ok()
    }

    /// 6.1.4: картинка обоев — на экран блокировки Windows
    pub async fn podokonnik_set_lock_screen(path: String) -> Result<()> {
        tokio::task::spawn_blocking(move || lockscreen::set(&path))
            .await
            .map_err(|e| format!("экран блокировки: {e}"))?
    }

    /// 6.1.4: кнопка «Поиск» на верхней панели: «Пуск» Подоконника (в нём сразу можно печатать), а если
    /// он выключен — поиск Windows (Win+S)
    pub fn podokonnik_search_apps() -> Result<()> {
        let id: seelen_core::resource::WidgetId = "@seelen/apps-menu".into();
        if crate::state::FULL_STATE.load().is_widget_enabled(&id) {
            return Self::trigger_widget(seelen_core::state::WidgetTriggerPayload::new(id));
        }
        crate::windows_api::input::Keyboard::new().send_keys("{win}s")
    }

    /// 6.1.4: можно ли выбрать «Как в Подоконнике 5» для панели задач и «Пуска» (только Windows 11)
    pub fn podokonnik_xstyle_supported() -> bool {
        xstyle::supported()
    }

    /// 6.1.4: «Часы и кнопки — на доке или на верхней панели»: настройки присылают новый состав дока и панели,
    /// записываем оба и сообщаем окнам дока и панели, чтобы перечитали
    pub fn podokonnik_apply_panel_items(
        weg: seelen_core::state::WegItems,
        toolbar: seelen_core::state::ToolbarState,
    ) -> Result<()> {
        use crate::state::{TOOLBAR_ITEMS_MANAGER, WEG_ITEMS_MANAGER};
        WEG_ITEMS_MANAGER.write(weg)?;
        TOOLBAR_ITEMS_MANAGER.write(toolbar)?;
        crate::app::emit_to_webviews(seelen_core::handlers::SeelenEvent::WegItemsChanged, WEG_ITEMS_MANAGER.get());
        crate::app::emit_to_webviews(
            seelen_core::handlers::SeelenEvent::PodokonnikToolbarItemsChanged,
            TOOLBAR_ITEMS_MANAGER.get(),
        );
        Ok(())
    }

    /// 6.1.4: значки рабочего стола (x, y, ширина, высота подряд) — виджеты встают мимо них
    pub fn podokonnik_desk_icons() -> Vec<i32> {
        desk_icons::icon_rects().into_iter().flat_map(|(x, y, w, h)| [x, y, w, h]).collect()
    }

    pub fn podokonnik_desk_settings(id: Option<String>) -> Result<()> {
        // с id — страница сразу прокрутится к этому виджету и откроет его тонкую настройку
        match id {
            Some(id) if uuid::Uuid::parse_str(&id).is_ok() => crate::widgets::show_settings_at(&format!("/desk?w={id}")),
            _ => crate::widgets::show_settings_at("/desk"),
        }
    }

    pub fn podokonnik_music_get() -> seelen_core::state::PodokonnikMusicState {
        music::state()
    }

    pub fn podokonnik_music_set(settings: seelen_core::state::PodokonnikMusicSettings) -> Result<()> {
        music::set(settings)
    }

    pub async fn podokonnik_music_action(action: String, index: i32) -> Result<()> {
        music::action(&action, index).await
    }

    pub fn podokonnik_player_report(state: String) {
        music::report(&state)
    }

    /// 6.1.4: прошлые версии с GitHub — для отката из настроек
    pub async fn podokonnik_releases() -> Result<serde_json::Value> {
        update::releases().await
    }

    pub async fn podokonnik_install_version(version: String, url: String, size: u64) -> Result<()> {
        update::install_version(version, url, size).await
    }

    /// 6.1.4: резервная копия настроек в zip; вернуть, сколько файлов в ней
    pub async fn podokonnik_backup_export(path: String) -> Result<u32> {
        let root = SEELEN_COMMON.app_data_dir().to_path_buf();
        let version = crate::app::get_app_handle().package_info().version.to_string();
        let n = tauri::async_runtime::spawn_blocking(move || backup::export(&root, std::path::Path::new(&path), &version))
            .await
            .map_err(|e| e.to_string())??;
        Ok(n as u32)
    }

    /// 6.1.4: вернуть настройки из копии и перезапуститься (всё в памяти программы перечитается)
    pub async fn podokonnik_backup_import(path: String) -> Result<()> {
        let root = SEELEN_COMMON.app_data_dir().to_path_buf();
        let n = tauri::async_runtime::spawn_blocking(move || backup::import(&root, std::path::Path::new(&path)))
            .await
            .map_err(|e| e.to_string())??;
        log::info!("Подоконник: настройки возвращены из копии ({n} файлов), перезапускаюсь");
        tokio::time::sleep(std::time::Duration::from_millis(600)).await;
        crate::tauri_handlers::Handlers::app_restart();
        Ok(())
    }

    /// 6.1.4: [позиция, длительность] своей мелодии, секунды — для полосы перемотки
    pub fn podokonnik_music_time() -> Vec<f64> {
        music::time()
    }

    pub fn podokonnik_get_wall() -> seelen_core::state::PodokonnikWallSettings {
        wall_seasons::get()
    }

    pub fn podokonnik_set_wall(settings: seelen_core::state::PodokonnikWallSettings) -> Result<()> {
        wall_seasons::set(settings)
    }

    pub fn podokonnik_wallpapers_folder() -> Result<()> {
        crate::platform::shell::open(&wallpapers::folder().to_string_lossy())
    }

    /// кнопки раздела «Подоконник» в настройках
    pub async fn podokonnik_app_action(action: String) -> Result<()> {
        match action.as_str() {
            "check_update" => update::check(true).await?,
            "open_data" => {
                let d = SEELEN_COMMON.app_data_dir();
                crate::platform::shell::open(&d.to_string_lossy())?;
            }
            "open_log" => {
                let d = std::env::var_os("LOCALAPPDATA")
                    .map(PathBuf::from)
                    .unwrap_or_default()
                    .join("ru.podokonnik.app")
                    .join("logs");
                crate::platform::shell::open(&d.to_string_lossy())?;
            }
            "reset" => reset_fx_settings()?,
            "quit" => crate::app::get_app_handle().exit(0),
            _ => return Err(format!("unknown action {action}").into()),
        }
        Ok(())
    }

    /// «Стряхнуть с окон» (shake), «Вызвать снегоуборщик» (dozer)
    pub fn podokonnik_fx_action(action: String) {
        if let Some(fx) = FX.lock().as_ref() {
            match action.as_str() {
                "shake" => fx.shake(),
                "dozer" => fx.dozer_now(),
                "fireworks" => fx.fireworks(),
                "ny_demo" => fx.ny_demo(),
                _ => {}
            }
        }
    }

    pub fn podokonnik_get_fx() -> PodokonnikFxSettings {
        FX_SETTINGS.lock().clone()
    }

    pub fn podokonnik_comm_is_mod() -> bool {
        community::is_moderator()
    }

    pub async fn podokonnik_banners() -> serde_json::Value {
        community::banners().await
    }

    pub async fn podokonnik_banner_set(
        slot: u32,
        title: String,
        link: String,
        image: Option<String>,
        clear: bool,
    ) -> Result<serde_json::Value> {
        community::banner_set(slot, title, link, image, clear).await
    }

    pub async fn podokonnik_comm_mod(path: String) -> Result<serde_json::Value> {
        community::mod_api(path).await
    }

    pub async fn podokonnik_comm_share(id: String, title: String, author: String) -> Result<String> {
        community::share(id, title, author).await
    }

    pub async fn podokonnik_icons_web(page: u32, sort: String, search: String) -> Result<serde_json::Value> {
        icons_web::list(page, sort, search).await
    }

    pub async fn podokonnik_studio_open() -> Result<()> {
        // как в 5.x: Студия — своё большое окно
        use tauri::Manager as _;
        let app = crate::app::get_app_handle();
        if let Some(w) = app.get_webview_window("pk-studio") {
            let _ = w.unminimize();
            let _ = w.show();
            let _ = w.set_focus();
            return Ok(());
        }
        let lang = crate::state::FULL_STATE.load().settings.language.clone();
        let lang = if lang.is_empty() || lang.starts_with("ru") { "ru" } else { "en" };
        let w = tauri::WebviewWindowBuilder::new(
            app,
            "pk-studio",
            tauri::WebviewUrl::App(format!("react/settings/pk/studio.html?lang={lang}").into()),
        )
        .title("Подоконник — Студия")
        .inner_size(1360.0, 860.0)
        .min_inner_size(960.0, 620.0)
        .center()
        .resizable(true)
        .decorations(true)
        .background_color(tauri::window::Color(11, 16, 38, 255))
        .build()?;
        let _ = w.set_focus();
        Ok(())
    }

    pub async fn podokonnik_studio_save(data: serde_json::Value) -> Result<String> {
        wallpapers::studio_save(data).await
    }

    pub fn podokonnik_saver_get() -> seelen_core::state::PodokonnikSaver {
        seelen_core::state::PodokonnikSaver { on: saver::installed(), minutes: saver::minutes() }
    }

    pub fn podokonnik_saver_set(on: bool, minutes: u32) -> Result<()> {
        saver::set(on, minutes)
    }

    pub fn podokonnik_saver_test() {
        saver::show();
    }

    /// кадр обоев, который лежит на рабочем столе Windows, — окно обоев показывает его, пока само не готово
    pub fn podokonnik_wallpaper_poster(id: seelen_core::resource::WallpaperId) -> Option<String> {
        wall_park::poster(&id)
    }

    pub fn podokonnik_get_tod() -> seelen_core::state::PodokonnikTod {
        wall_seasons::tod()
    }

    pub async fn podokonnik_weather_city(city: String) -> Result<PodokonnikFxSettings> {
        weather::set_city(city).await
    }

    /// 6.1.4: погода для виджета на рабочем столе
    pub async fn podokonnik_desk_weather(city: String) -> Result<serde_json::Value> {
        weather::desk(city).await
    }

    pub fn podokonnik_set_fx(mut settings: PodokonnikFxSettings) -> Result<()> {
        // что узнала о погоде сама программа, окно настроек не перетирает
        {
            let cur = FX_SETTINGS.lock();
            if settings.weather_city == cur.weather_city {
                settings.weather_lat = cur.weather_lat;
                settings.weather_lon = cur.weather_lon;
                settings.weather_code = cur.weather_code;
                settings.weather_wind = cur.weather_wind;
                settings.weather_dir = cur.weather_dir;
                settings.weather_temp = cur.weather_temp;
                settings.weather_text = cur.weather_text.clone();
                settings.on_battery = cur.on_battery;
            } else {
                // город вписали руками — найдём заново
                settings.weather_lat = 0.0;
                settings.weather_lon = 0.0;
            }
            if settings.weather_on != cur.weather_on || settings.weather_city != cur.weather_city {
                weather::kick();
            }
            settings.on_battery = cur.on_battery;
            // «от батареи — обои на паузе» — это режим производительности Seelen при работе от батареи
            if settings.battery != cur.battery {
                set_wall_battery_pause(settings.battery >= 2);
            }
        }
        save_settings(&settings)?;
        *FX_SETTINGS.lock() = settings.clone();
        if let Some(fx) = FX.lock().as_ref() {
            fx.apply(to_fx(&settings));
        }
        tray::sync(settings.enabled);
        hotkeys::sync(settings.hotkeys);
        // время года могли сменить вручную — курсор по сезону подстроится
        tauri::async_runtime::spawn(async { cursors::sync().await.log_error() });
        Ok(())
    }
}

/// пауза живых обоев от батареи: режим производительности Seelen «от батареи»
fn set_wall_battery_pause(pause: bool) {
    use seelen_core::state::PerformanceMode;
    let want = if pause { PerformanceMode::Minimal } else { PerformanceMode::Disabled };
    if crate::state::FULL_STATE.load().settings.performance_mode.on_battery == want {
        return;
    }
    crate::state::FULL_STATE.rcu(|state| {
        let mut state = state.cloned();
        state.settings.performance_mode.on_battery = want;
        state
    });
    crate::state::FULL_STATE.load().write_settings().log_error();
}

/// ноутбук от батареи? раз в 20 секунд — для «От батареи — экономно»
fn start_power_watch() {
    crate::get_tokio_handle().spawn(async {
        let mut last_wall = std::time::SystemTime::now();
        loop {
            // Подоконник 6.0.9: проснулись после сна (часы ушли вперёд намного больше, чем мы спали в цикле) —
            // вернуть своё: курсоры, стекло окон, обои (видео после сна часто застывает или чернеет)
            let now = std::time::SystemTime::now();
            if now.duration_since(last_wall).is_ok_and(|d| d > std::time::Duration::from_secs(90)) {
                log::info!("Подоконник: компьютер проснулся — возвращаю оформление");
                crate::get_tokio_handle().spawn(async {
                    tokio::time::sleep(std::time::Duration::from_secs(6)).await;
                    cursors::sync().await.log_error();
                    glass::reapply();
                    crate::widgets::loader::soft_restart_widget(&seelen_core::resource::WidgetId::known_wall());
                });
            }
            last_wall = now;
            let b = on_battery();
            if b != FX_SETTINGS.lock().on_battery {
                log::info!("Подоконник: {}", if b { "от батареи" } else { "от сети" });
                patch_fx(|s| s.on_battery = b);
            }
            tokio::time::sleep(std::time::Duration::from_secs(20)).await;
        }
    });
}

#[cfg(windows)]
fn on_battery() -> bool {
    // ACLineStatus: 0 — от батареи; BatteryFlag 128 — батареи нет
    crate::windows_api::WindowsApi::get_system_power_status()
        .is_ok_and(|st| st.ACLineStatus == 0 && st.BatteryFlag != 128)
}

#[cfg(not(windows))]
fn on_battery() -> bool {
    false
}

/// поменять настройки эффектов изнутри программы (погода и т. п.) и сообщить окну настроек
fn patch_fx(f: impl FnOnce(&mut PodokonnikFxSettings)) {
    let s = {
        let mut cur = FX_SETTINGS.lock();
        f(&mut cur);
        cur.clone()
    };
    save_settings(&s).log_error();
    if let Some(fx) = FX.lock().as_ref() {
        fx.apply(to_fx(&s));
    }
    crate::app::emit_to_webviews(seelen_core::handlers::SeelenEvent::PodokonnikFxChanged, &s);
}

/// Ctrl+Alt+H: эффекты погоды — выключить / включить
pub fn toggle_effects() -> Result<()> {
    let on = FX_SETTINGS.lock().enabled;
    set_enabled(!on)
}

/// включить или выключить эффекты (галочка в меню значка)
fn set_enabled(enabled: bool) -> Result<()> {
    let mut s = FX_SETTINGS.lock().clone();
    s.enabled = enabled;
    crate::tauri_handlers::Handlers::podokonnik_set_fx(s)
}

fn settings_path() -> PathBuf {
    SEELEN_COMMON.app_data_dir().join("podokonnik").join("fx.json")
}

fn load_settings() -> PodokonnikFxSettings {
    let path = settings_path();
    if let Ok(text) = std::fs::read_to_string(&path) {
        match serde_json::from_str::<serde_json::Value>(&text) {
            Ok(mut v) => {
                // в файле нет новых настроек (появились в более поздней версии) — берём их из 5.x, если он стоял
                #[cfg(windows)]
                if let (Some(obj), Some(old)) = (v.as_object_mut(), legacy_windows::import_fx_settings())
                    && let Ok(serde_json::Value::Object(old)) = serde_json::to_value(old)
                {
                    for (k, val) in old {
                        obj.entry(k).or_insert(val);
                    }
                }
                match serde_json::from_value(v) {
                    Ok(s) => return s,
                    Err(e) => log::warn!("Подоконник: не прочитать {}: {e}", path.display()),
                }
            }
            Err(e) => log::warn!("Подоконник: не прочитать {}: {e}", path.display()),
        }
    }
    FIRST_RUN.store(true, Ordering::SeqCst);
    // первый запуск: берём настройки Подоконника 5.x, если он стоял
    #[cfg(windows)]
    if let Some(s) = legacy_windows::import_fx_settings() {
        log::info!("Подоконник: настройки эффектов перенесены из версии 5.x");
        save_settings(&s).log_error();
        return s;
    }
    PodokonnikFxSettings::default()
}

fn save_settings(s: &PodokonnikFxSettings) -> Result<()> {
    let path = settings_path();
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    crate::utils::atomic_write_file(&path, serde_json::to_string_pretty(s)?.as_bytes())?;
    Ok(())
}

/// поля одинаковые — переводим через JSON, чтобы не держать два списка
fn to_fx(s: &PodokonnikFxSettings) -> FxSettings {
    let mut fx: FxSettings =
        serde_json::to_value(s).ok().and_then(|v| serde_json::from_value(v).ok()).unwrap_or_default();
    // надписи праздников — на языке программы
    let lang = crate::state::FULL_STATE.load().settings.language.clone();
    fx.lang = if lang.starts_with("ru") || lang.is_empty() { 0 } else { 1 };
    fx
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fields_match_engine_settings() {
        let s = PodokonnikFxSettings {
            intensity: 77,
            season_mode: 3,
            caps_taskbar: false,
            fps: 30,
            ..Default::default()
        };
        let f = to_fx(&s);
        assert_eq!(f.intensity, 77);
        assert_eq!(f.season_mode, 3);
        assert!(!f.caps_taskbar);
        assert_eq!(f.fps, 30);
        assert_eq!(
            serde_json::to_value(&s).unwrap(),
            serde_json::to_value(&f).unwrap()
        );
    }
}
