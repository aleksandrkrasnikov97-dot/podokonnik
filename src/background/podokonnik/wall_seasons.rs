//! Обои по временам года (как «Менять вместе с сезоном» и «Свои обои на каждый сезон» в 5.x).
//! Раз в 10 минут смотрим, какое сейчас время года (как в эффектах: выбранное или по календарю), и если оно
//! сменилось — ставим обои этого сезона: свои, если выбраны, иначе встроенные видео сезона.
//! Ещё здесь время суток (как в 5.x): свои обои на утро, день, вечер и ночь и слой поверх обоев —
//! синеватая ночь, тёплый закат, звёзды, вспышки молний в грозу.
//! Настройки — `<папка данных>/podokonnik/wall.json`.

use std::path::PathBuf;
use std::sync::LazyLock;
use std::time::Duration;

use seelen_core::handlers::SeelenEvent;
use seelen_core::state::{PodokonnikTod, PodokonnikWallSettings, PodokonnikWallpaperSource};

use crate::error::{Result, ResultLogExt};
use crate::utils::constants::SEELEN_COMMON;
use crate::utils::lock_free::TracedMutex;

use super::wallpapers;

const CHECK_EVERY: Duration = Duration::from_secs(60);
const WM: &str = "https://upload.wikimedia.org/wikipedia/commons/";

/// встроенные обои сезона по умолчанию — те же id, что на странице «Живые обои» (b0, b3, b6, b10)
const DEFAULTS: [(&str, &str, &str, &str); 4] = [
    ("b0", "Снегопад в сосновом лесу", "Peter Cooper Jr.", "5/56/Snow_falling_in_Charlton_MA_2025-12-14.webm"),
    ("b3", "Сакура в парке", "Stefan Lins", "1/12/JP_Park_Sakura_C_20180330.webm"),
    ("b6", "Ромашки на ветру", "Pixelmaniac pictures", "1/15/Calmly_waving_grass_and_flowers.ogv"),
    ("b10", "Листопад", "The Nature Box", "f/f9/Falling_autumn_leaves.webm"),
];

static SETTINGS: LazyLock<TracedMutex<PodokonnikWallSettings>> = LazyLock::new(|| TracedMutex::new(load()));
/// чтобы две проверки не качали одно и то же одновременно
static BUSY: LazyLock<tokio::sync::Mutex<()>> = LazyLock::new(|| tokio::sync::Mutex::new(()));

pub fn get() -> PodokonnikWallSettings {
    SETTINGS.lock().clone()
}

pub fn set(mut s: PodokonnikWallSettings) -> Result<()> {
    s.by_season.resize(4, None);
    s.by_tod.resize(4, None);
    let cur = get();
    // включили или поменяли свои обои — ставим сразу
    if s.follow_season && (!cur.follow_season || cur.by_season != s.by_season) {
        s.applied_season = -1;
    }
    if s.follow_tod && (!cur.follow_tod || cur.by_tod != s.by_tod) {
        s.applied_tod = -1;
    }
    // восход и закат знает программа (по погоде) — окно настроек их не трогает
    s.sun_rise = cur.sun_rise;
    s.sun_set = cur.sun_set;
    let fit_changed = s.scene_fit != cur.scene_fit;
    save(&s)?;
    *SETTINGS.lock() = s;
    if fit_changed {
        tauri::async_runtime::spawn_blocking(wallpapers::refresh_scenes);
    }
    push_tod(false);
    tauri::async_runtime::spawn(async { check().await.log_error() });
    Ok(())
}

/// погода сообщила восход и закат (минуты от полуночи)
pub fn set_sun(rise: i32, set: i32) {
    if !(120..=720).contains(&rise) || !(900..=1380).contains(&set) {
        return;
    }
    let mut s = get();
    if s.sun_rise == rise && s.sun_set == set {
        return;
    }
    s.sun_rise = rise;
    s.sun_set = set;
    save(&s).log_error();
    *SETTINGS.lock() = s;
    push_tod(false);
}

fn minutes_now() -> f32 {
    let now = time::OffsetDateTime::now_local().unwrap_or_else(|_| time::OffsetDateTime::now_utc());
    now.hour() as f32 * 60.0 + now.minute() as f32 + now.second() as f32 / 60.0
}

/// насколько сейчас ночь и насколько закат/рассвет (0..1) — как в 5.x
fn tod_factors(m: f32, rise: f32, set: f32) -> (f32, f32) {
    // ночь: темнеет от заката до +50 минут, светлеет от −50 минут до рассвета +20
    let night = if m >= set + 50.0 || m < rise - 50.0 {
        1.0
    } else if m >= set - 20.0 {
        (m - (set - 20.0)) / 70.0
    } else if m < rise + 20.0 {
        1.0 - (m - (rise - 50.0)) / 70.0
    } else {
        0.0
    };
    let ws = 1.0 - (m - (set - 10.0)).abs() / 70.0;
    let wr = 1.0 - (m - (rise + 10.0)).abs() / 60.0;
    (night.clamp(0.0, 1.0), ws.max(wr * 0.8).clamp(0.0, 1.0))
}

/// 0 — утро, 1 — день, 2 — вечер, 3 — ночь
fn tod_phase(m: f32, rise: f32, set: f32) -> i32 {
    let m_start = rise - 30.0;
    let d_start = 11.0 * 60.0;
    let e_start = (set - 60.0).max(15.0 * 60.0).min(21.0 * 60.0);
    let n_start = (e_start + 60.0).max(22.0 * 60.0 + 30.0);
    if m >= m_start && m < d_start {
        0
    } else if m >= d_start && m < e_start {
        1
    } else if m >= e_start && m < n_start {
        2
    } else {
        3
    }
}

pub fn tod() -> PodokonnikTod {
    let s = get();
    let (night, warm) = tod_factors(minutes_now(), s.sun_rise as f32, s.sun_set as f32);
    PodokonnikTod { on: s.tod_tint, night, warm, flash: false }
}

fn push_tod(flash: bool) {
    let mut t = tod();
    if flash && !t.on {
        return;
    }
    t.flash = flash;
    crate::app::emit_to_webviews(SeelenEvent::PodokonnikTod, &t);
}

/// молния ударила — обои вспыхивают (если включено время суток)
pub fn flash() {
    push_tod(true);
}

/// фоновая проверка при запуске и потом раз в 10 минут
pub fn start() {
    tauri::async_runtime::spawn(async {
        tokio::time::sleep(Duration::from_secs(20)).await;
        loop {
            check().await.log_error();
            push_tod(false);
            tokio::time::sleep(CHECK_EVERY).await;
        }
    });
}

/// время года сейчас — как у эффектов: выбранное вручную или по календарю
fn season_now() -> i32 {
    let mode = super::fx_settings().season_mode;
    if (0..4).contains(&mode) { mode } else { super::calendar_season() }
}

async fn check() -> Result<()> {
    let _guard = BUSY.lock().await;
    check_tod()?;
    let s = get();
    let season = season_now();
    if !s.follow_season || s.applied_season == season {
        return Ok(());
    }
    let own = s.by_season.get(season as usize).cloned().flatten();
    let id = match own {
        Some(id) => id,
        None => {
            let (id, title, author, path) = DEFAULTS[season as usize];
            let file = path.rsplit('/').next().unwrap_or_default();
            let url = if path.ends_with(".webm") || path.ends_with(".ogv") {
                format!("{WM}transcoded/{path}/{file}.1080p.vp9.webm")
            } else {
                format!("{WM}{path}")
            };
            wallpapers::install(PodokonnikWallpaperSource {
                id: id.to_string(),
                source: "builtin".to_string(),
                url,
                title: title.to_string(),
                author: author.to_string(),
                thumb: Some(format!("{WM}thumb/{path}/330px--{file}.jpg")),
            })
            .await?
        }
    };
    wallpapers::apply_keep_monitors(&id)?;
    log::info!("Подоконник: обои сезона {season} — {id}");
    let mut next = get();
    next.applied_season = season;
    save(&next)?;
    *SETTINGS.lock() = next;
    Ok(())
}

/// обои по времени суток: сменилась часть дня — ставим выбранные (не задано — ближайшие раньше)
fn check_tod() -> Result<()> {
    let s = get();
    if !s.follow_tod || s.by_tod.iter().all(Option::is_none) {
        return Ok(());
    }
    let ph = tod_phase(minutes_now(), s.sun_rise as f32, s.sun_set as f32);
    if ph == s.applied_tod {
        return Ok(());
    }
    let id = (0..4).find_map(|k| s.by_tod.get(((ph - k + 4) % 4) as usize).cloned().flatten());
    if let Some(id) = id {
        wallpapers::apply_keep_monitors(&id)?;
        log::info!("Подоконник: обои на время суток {ph} — {id}");
    }
    let mut next = get();
    next.applied_tod = ph;
    save(&next)?;
    *SETTINGS.lock() = next;
    Ok(())
}

fn path() -> PathBuf {
    SEELEN_COMMON.app_data_dir().join("podokonnik").join("wall.json")
}

fn load() -> PodokonnikWallSettings {
    let mut s: PodokonnikWallSettings = std::fs::read_to_string(path())
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_else(from_5x);
    s.by_season.resize(4, None);
    s.by_tod.resize(4, None);
    s
}

/// первый запуск: «Вечер и ночь на обоях», восход и закат из 5.x
fn from_5x() -> PodokonnikWallSettings {
    #[allow(unused_mut)]
    let mut s = PodokonnikWallSettings::default();
    #[cfg(windows)]
    if let Ok(k) = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER).open_subkey(r"Software\Sugrob") {
        let get = |n: &str| k.get_value::<u32, _>(n).ok();
        s.tod_tint = get("TodOn").is_some_and(|v| v != 0);
        if let Some(r) = get("SunRise").filter(|r| (120..=720).contains(r)) {
            s.sun_rise = r as i32;
        }
        if let Some(v) = get("SunSet").filter(|v| (900..=1380).contains(v)) {
            s.sun_set = v as i32;
        }
        s.scene_fit = get("WpFit").unwrap_or(0).min(3) as i32;
    }
    s
}

fn save(s: &PodokonnikWallSettings) -> Result<()> {
    let p = path();
    if let Some(dir) = p.parent() {
        std::fs::create_dir_all(dir)?;
    }
    crate::utils::atomic_write_file(&p, serde_json::to_string_pretty(s)?.as_bytes())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_cover_every_season() {
        assert_eq!(DEFAULTS.len(), 4);
        assert!(DEFAULTS.iter().all(|d| d.0.starts_with('b')));
    }

    #[test]
    fn time_of_day() {
        let (rise, set) = (390.0, 1110.0);
        assert_eq!(tod_phase(8.0 * 60.0, rise, set), 0);
        assert_eq!(tod_phase(13.0 * 60.0, rise, set), 1);
        assert_eq!(tod_phase(18.5 * 60.0, rise, set), 2);
        assert_eq!(tod_phase(23.5 * 60.0, rise, set), 3);
        assert_eq!(tod_phase(3.0 * 60.0, rise, set), 3);
        assert_eq!(tod_factors(13.0 * 60.0, rise, set), (0.0, 0.0));
        assert_eq!(tod_factors(2.0 * 60.0, rise, set).0, 1.0);
        let (n, w) = tod_factors(set - 10.0, rise, set);
        assert!(n > 0.0 && n < 0.5 && w > 0.9);
    }

    #[test]
    fn old_file_without_picks_gets_four_slots() {
        let mut s: PodokonnikWallSettings = serde_json::from_str(r#"{"followSeason":true}"#).unwrap();
        s.by_season.resize(4, None);
        assert_eq!(s.by_season.len(), 4);
        assert_eq!(s.applied_season, -1);
    }
}
