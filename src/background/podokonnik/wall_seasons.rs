//! Обои по временам года (как «Менять вместе с сезоном» и «Свои обои на каждый сезон» в 5.x).
//! Раз в 10 минут смотрим, какое сейчас время года (как в эффектах: выбранное или по календарю), и если оно
//! сменилось — ставим обои этого сезона: свои, если выбраны, иначе встроенные видео сезона.
//! Настройки — `<папка данных>/podokonnik/wall.json`.

use std::path::PathBuf;
use std::sync::LazyLock;
use std::time::Duration;

use seelen_core::state::{PodokonnikWallSettings, PodokonnikWallpaperSource};

use crate::error::{Result, ResultLogExt};
use crate::utils::constants::SEELEN_COMMON;
use crate::utils::lock_free::TracedMutex;

use super::wallpapers;

const CHECK_EVERY: Duration = Duration::from_secs(600);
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
    let was_on = SETTINGS.lock().follow_season;
    // включили или поменяли свои обои — ставим обои сезона сразу
    let changed_picks = SETTINGS.lock().by_season != s.by_season;
    if s.follow_season && (!was_on || changed_picks) {
        s.applied_season = -1;
    }
    save(&s)?;
    *SETTINGS.lock() = s;
    tauri::async_runtime::spawn(async { check().await.log_error() });
    Ok(())
}

/// фоновая проверка при запуске и потом раз в 10 минут
pub fn start() {
    tauri::async_runtime::spawn(async {
        tokio::time::sleep(Duration::from_secs(20)).await;
        loop {
            check().await.log_error();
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
    wallpapers::apply(&id)?;
    log::info!("Подоконник: обои сезона {season} — {id}");
    let mut next = get();
    next.applied_season = season;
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
        .unwrap_or_default();
    s.by_season.resize(4, None);
    s
}

fn save(s: &PodokonnikWallSettings) -> Result<()> {
    let p = path();
    if let Some(dir) = p.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(&p, serde_json::to_string_pretty(s)?)?;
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
    fn old_file_without_picks_gets_four_slots() {
        let mut s: PodokonnikWallSettings = serde_json::from_str(r#"{"followSeason":true}"#).unwrap();
        s.by_season.resize(4, None);
        assert_eq!(s.by_season.len(), 4);
        assert_eq!(s.applied_season, -1);
    }
}
