//! Окно Подоконника — то же, что в 5.x (ui/index.html), теперь в окне Tauri.
//!
//! Страница общается так же, как раньше с C++: `chrome.webview.postMessage({cmd, …})` — прослойка в
//! странице (vanilla/podokonnik) переводит это в команду `podokonnik_ui`, а ответы (`{type:"state"}`,
//! `{type:"toast"}`…) мы отдаём через `window.__pkHost(...)`.
//!
//! Что уже работает на новом движке — делаем; настройки ещё не перенесённых разделов запоминаем
//! (`podokonnik/ui.json`), чтобы окно их показывало и они не терялись.

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::LazyLock;

use serde_json::{Map, Value, json};
use tauri::Manager;

use crate::app::get_app_handle;
use crate::error::{Result, ResultLogExt};
use crate::utils::constants::SEELEN_COMMON;
use crate::utils::lock_free::TracedMutex;

const LABEL: &str = "podokonnik-main";

/// значения разделов, которые ещё не перенесены на новый движок (окно их показывает как были)
static EXTRA: LazyLock<TracedMutex<Map<String, Value>>> = LazyLock::new(|| TracedMutex::new(load_extra()));
static WARNED: LazyLock<TracedMutex<HashSet<String>>> = LazyLock::new(|| TracedMutex::new(HashSet::new()));

/// открыть окно (или показать уже открытое); `page` — раздел: settings, wallpapers, music…
pub fn open(page: Option<&str>) -> Result<()> {
    let app = get_app_handle();
    if let Some(w) = app.get_webview_window(LABEL) {
        w.unminimize().log_error();
        w.show().log_error();
        w.set_focus().log_error();
        if let Some(p) = page {
            post(&json!({"type": "page", "page": p}));
        }
        return Ok(());
    }
    let page = page.map(str::to_string);
    // окно создаём не в потоке событий: в Windows создание WebView2 из обработчика команды или меню
    // может зависнуть
    std::thread::spawn(move || build_window(page).log_error());
    Ok(())
}

fn build_window(page: Option<String>) -> Result<()> {
    let app = get_app_handle();
    let mut path = String::from("vanilla/podokonnik/index.html");
    if let Some(p) = page {
        path.push_str(&format!("#{p}"));
    }
    let url = tauri::WebviewUrl::App(path.into());
    tauri::WebviewWindowBuilder::new(app, LABEL, url)
        .title("Подоконник")
        .inner_size(1180.0, 800.0)
        .min_inner_size(760.0, 520.0)
        .center()
        .on_new_window(|url, _| {
            if matches!(url.scheme(), "http" | "https" | "mailto") {
                crate::platform::shell::open(url.as_str()).log_error();
            }
            tauri::webview::NewWindowResponse::Deny
        })
        .build()?;
    Ok(())
}

/// сообщение страницы окну (то, что раньше уходило в C++)
pub fn handle(msg: Value) -> Result<()> {
    let cmd = msg.get("cmd").and_then(Value::as_str).unwrap_or("").to_string();
    match cmd.as_str() {
        "ready" => push_state(),
        "set" => {
            let key = msg.get("key").and_then(Value::as_str).unwrap_or("");
            let value = msg.get("value").cloned().unwrap_or(Value::Null);
            set(key, value)?;
            push_state();
        }
        "open" => {
            if let Some(url) = msg.get("url").and_then(Value::as_str) {
                crate::platform::shell::open(url)?;
            }
        }
        "openData" => {
            let dir = SEELEN_COMMON.app_data_dir().join("podokonnik");
            std::fs::create_dir_all(&dir)?;
            crate::platform::shell::open(&dir.to_string_lossy())?;
        }
        "showLog" | "copyLog" => {
            let dir = SEELEN_COMMON.app_data_dir().join("logs");
            crate::platform::shell::open(&dir.to_string_lossy())?;
        }
        "quit" => get_app_handle().exit(0),
        "fullscreen" => {
            if let Some(w) = get_app_handle().get_webview_window(LABEL) {
                let on = msg.get("value").and_then(Value::as_bool).unwrap_or(!w.is_fullscreen().unwrap_or(false));
                w.set_fullscreen(on)?;
                push_state();
            }
        }
        "resetSettings" => {
            super::reset_fx_settings()?;
            EXTRA.lock().clear();
            save_extra();
            toast("Настройки сброшены");
            push_state();
        }
        "panels" => crate::widgets::show_panels_settings()?,
        "updCheck" | "updInstall" => {
            tokio::spawn(async { super::update::check(true).await.log_error() });
        }
        "jsError" => log::warn!("окно Подоконника: ошибка JS: {msg}"),
        "newsSeen" | "crashSeen" => {
            EXTRA.lock().insert(format!("{cmd}"), Value::Bool(true));
            save_extra();
        }
        _ => {
            log::info!("окно Подоконника: команда «{cmd}» ещё не перенесена");
            if WARNED.lock().insert(cmd.clone()) {
                toast("Эта часть ещё переносится в новую версию — скоро заработает");
            }
        }
    }
    Ok(())
}

/// ключи настроек живых эффектов (как называет их окно) → поля настроек движка
fn set(key: &str, value: Value) -> Result<()> {
    let num = || value.as_f64().map(|v| v as i32).or_else(|| value.as_bool().map(i32::from)).unwrap_or(0);
    let on = || num() != 0;
    let mut fx = super::fx_settings();
    let mut fx_changed = true;
    match key {
        "effects" => fx.enabled = on(),
        "seasonMode" => fx.season_mode = num().clamp(0, 4),
        "intensity" => fx.intensity = num().clamp(0, 100),
        "wind" => fx.wind = num().clamp(0, 100),
        "caps" => fx.caps_windows = on(),
        "capsTaskbar" => fx.caps_taskbar = on(),
        "hideFullscreen" => fx.hide_fullscreen = on(),
        "hideMaximized" => fx.hide_maximized = on(),
        "bgOnly" => fx.bg_only = on(),
        "rain" => fx.rain_mode = num().clamp(0, 2),
        "critters" => fx.critters = on(),
        "fireflies" => fx.fireflies = num().clamp(0, 2),
        // 0 — «как у монитора»: программная отрисовка выше 60 не нужна
        "fps" => fx.fps = if num() <= 0 { 60 } else { num().clamp(15, 144) },
        "autostart" => {
            crate::app::SeelenUI::set_auto_start(on())?;
            fx_changed = false;
        }
        _ => fx_changed = false,
    }
    if fx_changed {
        crate::tauri_handlers::Handlers::podokonnik_set_fx(fx)?;
    } else if key != "autostart" {
        EXTRA.lock().insert(key.to_string(), value);
        save_extra();
    }
    Ok(())
}

/// состояние для окна — те же поля, что отдавал 5.x
fn state() -> Value {
    let fx = super::fx_settings();
    let mut v = Map::new();
    // сначала — запомненные значения не перенесённых разделов, поверх — настоящие
    for (k, x) in EXTRA.lock().iter() {
        v.insert(k.clone(), x.clone());
    }
    let app = get_app_handle();
    let full = app.get_webview_window(LABEL).and_then(|w| w.is_fullscreen().ok()).unwrap_or(false);
    let autostart = crate::app::SeelenUI::is_auto_start_enabled().unwrap_or(false);
    let season = if (0..4).contains(&fx.season_mode) { fx.season_mode } else { super::calendar_season() };
    let fields = json!({
        "type": "state",
        "effects": fx.enabled,
        "seasonMode": fx.season_mode,
        "season": season,
        "intensity": fx.intensity,
        "wind": fx.wind,
        "caps": fx.caps_windows,
        "capsTaskbar": fx.caps_taskbar,
        "hideFullscreen": fx.hide_fullscreen,
        "hideMaximized": fx.hide_maximized,
        "bgOnly": fx.bg_only,
        "rain": fx.rain_mode,
        "critters": fx.critters,
        "fireflies": fx.fireflies,
        "fps": fx.fps,
        "monitorHz": 60,
        "autostart": autostart,
        "appVersion": app.package_info().version.to_string(),
        "store": false,
        "fullscreen": full,
        "updState": 0,
    });
    if let Value::Object(m) = fields {
        for (k, x) in m {
            v.insert(k, x);
        }
    }
    for (k, d) in [("musicOn", json!(false)), ("playlists", json!([[], [], [], [], []])), ("wpMon", json!([])), ("monitors", json!(1))] {
        v.entry(k).or_insert(d);
    }
    Value::Object(v)
}

pub fn push_state() {
    post(&state());
}

pub fn toast(text: &str) {
    post(&json!({"type": "toast", "text": text}));
}

fn post(v: &Value) {
    if let Some(w) = get_app_handle().get_webview_window(LABEL) {
        w.eval(format!("window.__pkHost && window.__pkHost({v})")).log_error();
    }
}

fn extra_path() -> PathBuf {
    SEELEN_COMMON.app_data_dir().join("podokonnik").join("ui.json")
}

fn load_extra() -> Map<String, Value> {
    std::fs::read_to_string(extra_path())
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

fn save_extra() {
    let map = EXTRA.lock().clone();
    let path = extra_path();
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d).log_error();
    }
    std::fs::write(&path, serde_json::to_string_pretty(&map).unwrap_or_default()).log_error();
}
