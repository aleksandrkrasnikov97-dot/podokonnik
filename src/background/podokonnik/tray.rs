//! Значок Подоконника в трее (как в 5.x): клик — настройки, правый клик — меню
//! с быстрым включением эффектов и выходом.

use std::sync::OnceLock;

use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

use crate::app::get_app_handle;
use crate::error::{Result, ResultLogExt};

static TRAY: OnceLock<TrayIcon> = OnceLock::new();
static FX_ITEM: OnceLock<CheckMenuItem<tauri::Wry>> = OnceLock::new();

pub fn create(fx_enabled: bool) -> Result<()> {
    let app = get_app_handle();
    let open = MenuItem::with_id(app, "pk_open", "Открыть Подоконник", true, None::<&str>)?;
    let effects = MenuItem::with_id(app, "pk_effects", "Настройки эффектов", true, None::<&str>)?;
    let fx = CheckMenuItem::with_id(app, "pk_fx", "Снег и листопад", true, fx_enabled, None::<&str>)?;
    let upd = MenuItem::with_id(app, "pk_update", "Проверить обновления", true, None::<&str>)?;
    let sep = PredefinedMenuItem::separator(app)?;
    let quit = MenuItem::with_id(app, "pk_quit", "Выход", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open, &effects, &fx, &upd, &sep, &quit])?;

    let mut builder = TrayIconBuilder::with_id("podokonnik")
        .tooltip("Подоконник")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|_app, event| match event.id().as_ref() {
            "pk_open" => crate::widgets::show_settings().log_error(),
            "pk_effects" => crate::widgets::show_settings_at("/effects").log_error(),
            "pk_fx" => {
                if let Some(item) = FX_ITEM.get() {
                    let on = item.is_checked().unwrap_or(true);
                    super::set_enabled(on).log_error();
                }
            }
            "pk_update" => {
                tokio::spawn(async { super::update::check(true).await.log_error() });
            }
            "pk_quit" => get_app_handle().exit(0),
            _ => {}
        })
        .on_tray_icon_event(|_tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                crate::widgets::show_settings().log_error();
            }
        });
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    let tray = builder.build(app)?;
    let _ = TRAY.set(tray);
    let _ = FX_ITEM.set(fx);
    Ok(())
}

/// галочка «Снег и листопад» вслед за настройками
pub fn sync(fx_enabled: bool) {
    if let Some(item) = FX_ITEM.get() {
        item.set_checked(fx_enabled).log_error();
    }
}
