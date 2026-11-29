//! Подоконник: настройки живых эффектов на рабочем столе (снег, листопад, сугробы на окнах).
//! Те же поля, что у `podokonnik_fx::FxSettings` — между ними гоняем через serde.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[cfg_attr(all(feature = "gen-binds", not(feature = "salvo")), derive(ts_rs::TS))]
#[serde(default, rename_all = "camelCase")]
pub struct PodokonnikFxSettings {
    /// идёт ли снег / листопад
    pub enabled: bool,
    /// сила 0..100
    pub intensity: i32,
    /// ветер 0..100 (50 — без постоянного ветра)
    pub wind: i32,
    /// 0 зима, 1 весна, 2 лето, 3 осень, 4 — по календарю
    pub season_mode: i32,
    /// дождь: 0 нет, 1 иногда, 2 всё время
    pub rain_mode: i32,
    /// бабочки и птицы
    pub critters: bool,
    /// светлячки: 0 нет, 1 вечером, 2 всегда
    pub fireflies: i32,
    /// сугробы на окнах
    pub caps_windows: bool,
    /// сугробы на панели задач
    pub caps_taskbar: bool,
    /// прятать в играх и видео на весь экран
    pub hide_fullscreen: bool,
    /// прятать над развёрнутым активным окном
    pub hide_maximized: bool,
    /// только по рабочему столу
    pub bg_only: bool,
    /// кадров в секунду
    pub fps: i32,
    /// след за курсором: 0 нет, 1 как сезон, 2 искры, 3 радуга, 4 звёзды
    pub cursor_trail: i32,
    /// размер курсора Windows в пикселях
    pub cursor_px: i32,
}

impl Default for PodokonnikFxSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            intensity: 50,
            wind: 50,
            season_mode: 4,
            rain_mode: 1,
            critters: true,
            fireflies: 1,
            caps_windows: true,
            caps_taskbar: true,
            hide_fullscreen: true,
            hide_maximized: false,
            bg_only: false,
            fps: 60,
            cursor_trail: 0,
            cursor_px: 32,
        }
    }
}

/// Обои из каталога сайта или от сообщества — что скачать и как назвать.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[cfg_attr(all(feature = "gen-binds", not(feature = "salvo")), derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct PodokonnikWallpaperSource {
    /// короткий id в каталоге/сообществе (буквы и цифры)
    pub id: String,
    /// откуда «catalog» или «community»
    pub source: String,
    /// ссылка на zip или файл
    pub url: String,
    pub title: String,
    pub author: String,
    /// картинка-превью
    pub thumb: Option<String>,
}

/// Подоконник: обои по временам года (как «Менять вместе с сезоном» в 5.x).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[cfg_attr(all(feature = "gen-binds", not(feature = "salvo")), derive(ts_rs::TS))]
#[serde(default, rename_all = "camelCase")]
pub struct PodokonnikWallSettings {
    /// менять обои, когда наступает новое время года
    pub follow_season: bool,
    /// свои обои на зиму, весну, лето, осень (id обоев); пусто — встроенные этого сезона
    pub by_season: Vec<Option<String>>,
    /// для какого сезона обои уже поставлены (-1 — ещё ни для какого)
    pub applied_season: i32,
}

impl Default for PodokonnikWallSettings {
    fn default() -> Self {
        Self {
            follow_season: false,
            by_season: vec![None, None, None, None],
            applied_season: -1,
        }
    }
}

/// Подоконник: курсоры мыши (наборы из каталога, курсор по сезону).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[cfg_attr(all(feature = "gen-binds", not(feature = "salvo")), derive(ts_rs::TS))]
#[serde(default, rename_all = "camelCase")]
pub struct PodokonnikCursorSettings {
    /// курсор сам меняется по сезону
    pub season: bool,
    /// выбранный набор ("" — стандартный курсор Windows)
    pub pack: String,
}

/// что сейчас с курсорами — для страницы «Курсоры»
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[cfg_attr(all(feature = "gen-binds", not(feature = "salvo")), derive(ts_rs::TS))]
#[serde(default, rename_all = "camelCase")]
pub struct PodokonnikCursorState {
    pub settings: PodokonnikCursorSettings,
    /// какой набор прописан в Windows сейчас
    pub applied: String,
    /// какой набор скачивается
    pub loading: String,
    /// размер указателя 1..15, как в параметрах Windows
    pub size: i32,
}
