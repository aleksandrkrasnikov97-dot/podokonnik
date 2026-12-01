mod application;
mod domain;

use std::{collections::HashMap, sync::Once};

use seelen_core::{
    handlers::SeelenEvent,
    system_state::{
        FocusedApp, UserAppWindow, UserAppWindowColors, UserAppWindowPreview, WindowIdentity,
    },
};

use crate::{
    app::emit_to_webviews,
    error::Result,
    platform::window::Window,
    system_modules::app_previews::{AppPreviewsManager, PreviewsEvent},
    widgets::{
        permissions::{WidgetPerm, request_widget_permission},
        webview::native_window,
    },
};

pub use self::{application::UserAppsManager, domain::UserAppWinEvent};

/// Подоконник: пока окно тащат мышью, изменения сыплются десятками в секунду, и на каждое весь список окон
/// уходил во все окна программы. Шлём не чаще раза в 150 мс; последнее состояние доходит всегда.
fn emit_windows_coalesced() {
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
    use std::time::{Duration, Instant};
    const GAP: Duration = Duration::from_millis(150);
    static START: std::sync::LazyLock<Instant> = std::sync::LazyLock::new(Instant::now);
    static LAST: AtomicU64 = AtomicU64::new(0);
    static SCHEDULED: AtomicBool = AtomicBool::new(false);

    fn now_ms() -> u64 {
        START.elapsed().as_millis() as u64 + 1
    }
    fn emit() {
        LAST.store(now_ms(), Ordering::SeqCst);
        emit_to_webviews(
            SeelenEvent::UserAppWindowsChanged,
            UserAppsManager::instance().interactable_windows.to_vec(),
        );
    }

    let since = now_ms().saturating_sub(LAST.load(Ordering::SeqCst));
    if since >= GAP.as_millis() as u64 && !SCHEDULED.load(Ordering::SeqCst) {
        emit();
        return;
    }
    // уже ждём отправки — она возьмёт свежий список
    if SCHEDULED.swap(true, Ordering::SeqCst) {
        return;
    }
    let wait = GAP.saturating_sub(Duration::from_millis(since));
    std::thread::spawn(move || {
        std::thread::sleep(wait);
        SCHEDULED.store(false, Ordering::SeqCst);
        emit();
    });
}

/// Manager instance, bridging its events (and the previews ones) to the webviews on first
/// access.
fn get_manager() -> &'static UserAppsManager {
    static REGISTER: Once = Once::new();
    REGISTER.call_once(|| {
        UserAppsManager::subscribe(|_event| emit_windows_coalesced());

        AppPreviewsManager::subscribe(|event| match event {
            PreviewsEvent::Captured { .. } | PreviewsEvent::Cleaned { .. } => {
                emit_to_webviews(
                    SeelenEvent::UserAppWindowsPreviewsChanged,
                    AppPreviewsManager::instance().previews(),
                );
            }
            PreviewsEvent::ColorsUpdated { .. } => {
                emit_to_webviews(
                    SeelenEvent::UserAppWindowsColorsChanged,
                    AppPreviewsManager::instance().colors(),
                );
            }
        });
    });
    UserAppsManager::instance()
}

impl crate::tauri_handlers::Handlers {
    pub fn update_window_previews(
        webview: tauri::WebviewWindow,
        session: String,
        targets: Vec<seelen_core::system_state::WindowPreviewTarget>,
        opacity: u8,
    ) -> Result<seelen_core::system_state::LiveWindowPreviewState> {
        request_widget_permission(&webview, WidgetPerm::ManageAppWindows)?;
        if targets
            .iter()
            .any(|target| !get_manager().contains_win(&Window::from(target.id.handle)))
        {
            return Err("A preview source is no longer tracked".into());
        }
        let sources: Vec<_> = targets.iter().map(|target| target.id).collect();
        AppPreviewsManager::instance().mark_demand();
        let status = AppPreviewsManager::instance().update_live(
            native_window(&webview)?.handle(),
            session,
            targets,
            opacity,
        )?;
        if status.visible {
            for hwnd in sources {
                if !status.live.contains(&hwnd) {
                    AppPreviewsManager::instance().refresh_fallback(hwnd.handle);
                }
            }
        }
        Ok(status)
    }
    pub fn clear_window_previews(webview: tauri::WebviewWindow, session: String) -> Result<()> {
        request_widget_permission(&webview, WidgetPerm::ManageAppWindows)?;
        AppPreviewsManager::instance().clear_live(native_window(&webview)?.handle(), &session);
        Ok(())
    }

    pub fn get_focused_app() -> FocusedApp {
        UserAppsManager::instance().focused_app()
    }

    pub fn get_mouse_position() -> [i32; 2] {
        UserAppsManager::instance().mouse_position()
    }

    pub fn get_key_state(key: String) -> Result<bool> {
        UserAppsManager::instance().is_key_down(&key)
    }

    pub fn get_user_app_windows() -> Vec<UserAppWindow> {
        get_manager().interactable_windows.to_vec()
    }

    pub fn get_user_app_windows_previews() -> HashMap<WindowIdentity, UserAppWindowPreview> {
        get_manager();
        AppPreviewsManager::instance().mark_demand();
        AppPreviewsManager::instance().previews()
    }

    pub fn get_user_app_windows_colors() -> HashMap<WindowIdentity, UserAppWindowColors> {
        get_manager();
        AppPreviewsManager::instance().colors()
    }

    /// This function is called show_desktop but acts more like minimize_all
    pub fn show_desktop(webview: tauri::WebviewWindow) -> Result<()> {
        request_widget_permission(&webview, WidgetPerm::ManageAppWindows)?;
        UserAppsManager::instance().toggle_desktop()
    }
}
