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
    /// играть со снегом мышкой
    pub interact: bool,
    /// снеговики сами появляются на толстых сугробах
    pub snowmen: bool,
    /// снегоуборщик на панели задач
    pub dozer: bool,
    /// как часто приезжает, секунд; 0 — когда снега накопится
    pub dozer_every: i32,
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
            interact: false,
            snowmen: true,
            dozer: false,
            dozer_every: 0,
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

/// Подоконник: музыка и радио (как в 5.x).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[cfg_attr(all(feature = "gen-binds", not(feature = "salvo")), derive(ts_rs::TS))]
#[serde(default, rename_all = "camelCase")]
pub struct PodokonnikMusicSettings {
    /// музыка играет
    pub on: bool,
    /// громкость 0..100
    pub volume: i32,
    /// подборка меняется вместе с сезоном
    pub follow_season: bool,
    /// 0..3 — подборка сезона, 4 — своя музыка
    pub playlist: i32,
    /// номер мелодии в подборке
    pub track: i32,
    /// после последней мелодии — сначала
    pub repeat: bool,
    /// пауза, пока окно на весь экран
    pub pause_fullscreen: bool,
    /// радио играет
    pub radio_on: bool,
    /// станция (-1 — своя ссылка)
    pub radio_station: i32,
    /// своя ссылка на поток
    pub radio_url: String,
    /// таймер сна, минуты (0 — нет)
    pub sleep_min: i32,
    /// своя музыка — пути к файлам
    pub my_music: Vec<String>,
}

impl Default for PodokonnikMusicSettings {
    fn default() -> Self {
        Self {
            on: false,
            volume: 50,
            follow_season: true,
            playlist: 0,
            track: 0,
            repeat: true,
            pause_fullscreen: true,
            radio_on: false,
            radio_station: 0,
            radio_url: String::new(),
            sleep_min: 0,
            my_music: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[cfg_attr(all(feature = "gen-binds", not(feature = "salvo")), derive(ts_rs::TS))]
#[serde(default, rename_all = "camelCase")]
pub struct PodokonnikTrack {
    pub name: String,
    /// файл уже есть (встроенные скачиваются по очереди)
    pub ready: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[cfg_attr(all(feature = "gen-binds", not(feature = "salvo")), derive(ts_rs::TS))]
#[serde(default, rename_all = "camelCase")]
pub struct PodokonnikStation {
    pub name: String,
    pub desc: String,
}

/// что играет — для страницы «Музыка»
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[cfg_attr(all(feature = "gen-binds", not(feature = "salvo")), derive(ts_rs::TS))]
#[serde(default, rename_all = "camelCase")]
pub struct PodokonnikMusicState {
    pub settings: PodokonnikMusicSettings,
    /// название того, что играет ("" — ничего)
    pub title: String,
    /// «играет», «на паузе», «скачивается…», «радио: ошибка» …
    pub status: String,
    /// мелодии выбранной подборки
    pub tracks: Vec<PodokonnikTrack>,
    pub stations: Vec<PodokonnikStation>,
    /// сколько минут до таймера сна (0 — нет)
    pub sleep_left: i32,
    /// время года сейчас
    pub season: i32,
}

/// команда скрытому проигрывателю
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[cfg_attr(all(feature = "gen-binds", not(feature = "salvo")), derive(ts_rs::TS))]
#[serde(default, rename_all = "camelCase")]
pub struct PodokonnikPlayerCommand {
    /// play | stop | pause | resume | volume
    pub action: String,
    /// что играть: пути к файлам или ссылки (по очереди, если не отвечает)
    pub urls: Vec<String>,
    /// поток радио (не кончается)
    pub stream: bool,
    /// 0..1
    pub volume: f32,
}
