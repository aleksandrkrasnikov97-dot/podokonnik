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
    /// 6.1.4: высота сугробов зимой: 0 — обычные, 1 — высокие (втрое), 2 — без ограничения (держит только склон)
    pub caps_height: i32,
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
    /// 6.1.4: снегоуборщик чистит и верх окон (где снега больше всего), а не только панель задач
    pub dozer_windows: bool,
    /// 6.1.4: какая машина: 0 — бульдозер с отвалом, 1 — роторный снегоочиститель (выбрасывает снег струёй)
    pub dozer_kind: i32,
    /// праздники: 0 — выкл, 1 — по датам, 2…10 — праздник (номер + 1)
    pub holiday_mode: i32,
    /// отсчёт до Нового года и поздравления над часами
    pub countdown: bool,
    /// свой праздник: день, месяц (0 — не задан)
    pub cust_day: i32,
    pub cust_mon: i32,
    /// эффект своего праздника: 0 шарики, 1 конфетти, 2 цветы, 3 салют
    pub cust_fx: i32,
    /// надпись своего праздника
    pub cust_text: String,
    /// гирлянда: 0 — нет, 1 — в новогодние дни, 2 — всегда
    pub garland: i32,
    /// 0 — на окнах и панели задач, 1 — только на панели
    pub garland_where: i32,
    /// 0 переливы, 1 бегущие огни, 2 мерцание, 3 ровный свет, 4 вспышки, 5 смена цветов
    pub garland_mode: i32,
    /// 0 разноцветная, 1 тёплая, 2 холодная, 3 синяя, 4 красно-зелёная, 5 золотая, 6 розовая
    pub garland_color: i32,
    /// 0 лампочки, 1 шарики, 2 звёздочки, 3 бахрома
    pub garland_bulb: i32,
    /// большой отсчёт последних 10 секунд и поздравление на весь экран
    pub ny_big: bool,
    /// новогодний наряд: подарки в сугробах, колпак питомцу
    pub ny_dress: bool,
    /// питомец живёт на подоконнике
    pub pet: bool,
    /// какой питомец
    pub pet_cfg: PodokonnikPetCfg,
    /// домик: 0 — нет, 1..6 — какой
    pub pet_house: i32,
    /// 0 — справа, 1 — слева
    pub pet_house_side: i32,
    /// горячие клавиши Ctrl+Alt+→/←/P/H/M
    pub hotkeys: bool,
    /// погода как на улице (open-meteo.com): дождь, снег, ветер и гроза по городу
    pub weather_on: bool,
    pub weather_city: String,
    pub weather_lat: f64,
    pub weather_lon: f64,
    /// дальше — то, что программа узнала сама (код погоды WMO, -1 — не знаем)
    pub weather_code: i32,
    /// км/ч
    pub weather_wind: f32,
    /// откуда дует, градусы
    pub weather_dir: f32,
    pub weather_temp: f32,
    /// строка для настроек: «Город: +5°, дождь, ветер 12 км/ч»
    pub weather_text: String,
    /// лёгкий режим: не больше 30 кадров — для слабых компьютеров
    pub light: bool,
    /// от батареи: 0 — как обычно, 1 — экономно (не больше 30 кадров), 2 — ещё и обои на паузе
    pub battery: i32,
    /// ноутбук сейчас от батареи (это программа узнаёт сама)
    pub on_battery: bool,
}

impl Default for PodokonnikFxSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            intensity: 100,
            wind: 50,
            season_mode: 4,
            rain_mode: 0,
            critters: false,
            fireflies: 0,
            caps_windows: false,
            caps_taskbar: false,
            caps_height: 0,
            hide_fullscreen: true,
            hide_maximized: false,
            bg_only: false,
            fps: 30,
            cursor_trail: 0,
            cursor_px: 32,
            interact: true,
            snowmen: true,
            dozer: true,
            dozer_every: 0,
            dozer_windows: false,
            dozer_kind: 0,
            holiday_mode: 0,
            countdown: true,
            cust_day: 0,
            cust_mon: 0,
            cust_fx: 0,
            cust_text: String::new(),
            garland: 0,
            garland_where: 0,
            garland_mode: 0,
            garland_color: 0,
            garland_bulb: 2,
            ny_big: false,
            ny_dress: true,
            pet: true,
            pet_cfg: PodokonnikPetCfg::default(),
            pet_house: 1,
            pet_house_side: 0,
            hotkeys: true,
            weather_on: false,
            weather_city: String::new(),
            weather_lat: 0.0,
            weather_lon: 0.0,
            weather_code: -1,
            weather_wind: 0.0,
            weather_dir: 0.0,
            weather_temp: 0.0,
            weather_text: String::new(),
            light: false,
            battery: 1,
            on_battery: false,
        }
    }
}

/// Подоконник: свой питомец (собирается из частей на странице «Питомец»)
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[cfg_attr(all(feature = "gen-binds", not(feature = "salvo")), derive(ts_rs::TS))]
#[serde(default, rename_all = "camelCase")]
pub struct PodokonnikPetCfg {
    /// 0 — зверёк, 1 — птичка
    pub kind: i32,
    /// 0 обычное, 1 пушистое, 2 стройное, 3 пухлое
    pub body: i32,
    /// 0 кошачья, 1 собачья, 2 лисья, 3 мишкина
    pub face: i32,
    /// 0 острые, 1 висячие, 2 большие, 3 длинные, 4 круглые
    pub ears: i32,
    /// 0 тонкий, 1 пушистый, 2 помпон, 3 колечком, 4 нет
    pub tail: i32,
    /// 0 обычные, 1 большие, 2 сонные, 3 пуговки
    pub eyes: i32,
    /// 0 однотонный, 1 полоски, 2 пятна, 3 носочки, 4 светлая грудка
    pub pattern: i32,
    /// 0 нет, 1 бантик, 2 ошейник, 3 шапка, 4 шарф, 5 корона
    pub acc: i32,
    /// 0 спокойный, 1 игривый, 2 соня
    pub mood: i32,
    /// размер, процентов (60–160)
    pub size: i32,
    /// цвета 0xRRGGBB: основной, второй, глаза, аксессуар
    pub c1: u32,
    pub c2: u32,
    pub c3: u32,
    pub c4: u32,
    pub name: String,
}

impl Default for PodokonnikPetCfg {
    fn default() -> Self {
        Self {
            kind: 0,
            body: 1,
            face: 1,
            ears: 0,
            tail: 1,
            eyes: 1,
            pattern: 2,
            acc: 2,
            mood: 2,
            size: 100,
            c1: 0xC46224,
            c2: 0xC46224,
            c3: 0x282828,
            c4: 0xD63440,
            name: String::new(),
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
    /// вечер, ночь и рассвет на обоях: синеватая ночь, тёплый закат, звёзды
    pub tod_tint: bool,
    /// свои обои на утро, день, вечер и ночь
    pub follow_tod: bool,
    pub by_tod: Vec<Option<String>>,
    /// для какой части дня обои уже поставлены (-1 — ни для какой)
    pub applied_tod: i32,
    /// восход и закат, минуты от полуночи (по погоде, если она включена)
    pub sun_rise: i32,
    pub sun_set: i32,
    /// масштаб сцен Wallpaper Engine: 0 — авто, 1 — заполнить, 2 — целиком, 3 — растянуть
    pub scene_fit: i32,
}

/// Подоконник: слой времени суток поверх обоев
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[cfg_attr(all(feature = "gen-binds", not(feature = "salvo")), derive(ts_rs::TS))]
#[serde(default, rename_all = "camelCase")]
pub struct PodokonnikTod {
    pub on: bool,
    /// 0..1 — насколько ночь
    pub night: f32,
    /// 0..1 — закат или рассвет
    pub warm: f32,
    /// вспышка молнии
    pub flash: bool,
}

impl Default for PodokonnikWallSettings {
    fn default() -> Self {
        Self {
            follow_season: false,
            by_season: vec![None, None, None, None],
            applied_season: -1,
            tod_tint: false,
            follow_tod: false,
            by_tod: vec![None, None, None, None],
            applied_tod: -1,
            sun_rise: 390,
            sun_set: 1110,
            scene_fit: 0,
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
    /// выбранный набор ("" — стандартный курсор Windows; "web-<slug>" — набор сообщества с rw-designer.com)
    pub pack: String,
    /// название набора сообщества (для подписи в Windows)
    pub pack_name: String,
    /// 6.1.4: потрясти мышь — курсор на миг вырастает (как на Mac)
    pub shake: bool,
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
    /// 6.1.4: повторять одну и ту же мелодию
    pub repeat_one: bool,
    /// пауза, пока окно на весь экран
    pub pause_fullscreen: bool,
    /// 6.1.4: играть только на рабочем столе — пауза, пока открыта программа (в фокусе её окно)
    pub desktop_only: bool,
    /// играть всегда — и когда открыта игра (не ставить на паузу и не выключать в игровом режиме)
    pub always_play: bool,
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
            volume: 34,
            follow_season: true,
            playlist: 2,
            track: 0,
            repeat: true,
            repeat_one: false,
            pause_fullscreen: true,
            desktop_only: false,
            always_play: false,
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
    /// 6.1.4: для «seek» — куда перемотать, секунды
    pub position: f64,
}

/// Подоконник: паки значков (папки, «Этот компьютер», Корзина, ярлыки программ и игр)
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[cfg_attr(all(feature = "gen-binds", not(feature = "salvo")), derive(ts_rs::TS))]
#[serde(default, rename_all = "camelCase")]
pub struct PodokonnikIconSettings {
    /// выбранный пак ("" — стандартные значки Windows)
    pub pack: String,
    /// ярлыки программ и игр
    pub apps: bool,
    /// «Этот компьютер», Корзина, папка пользователя
    pub system: bool,
    /// Загрузки, Документы, Музыка… и папки на рабочем столе
    pub folders: bool,
    /// все остальные папки (нужны права администратора)
    pub all: bool,
    /// программы без значка в паке — их значок в рамке пака
    pub frame: bool,
}

impl Default for PodokonnikIconSettings {
    fn default() -> Self {
        Self { pack: String::new(), apps: true, system: true, folders: true, all: false, frame: true }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[cfg_attr(all(feature = "gen-binds", not(feature = "salvo")), derive(ts_rs::TS))]
#[serde(default, rename_all = "camelCase")]
pub struct PodokonnikIconState {
    pub settings: PodokonnikIconSettings,
    /// какой пак стоит сейчас
    pub applied: String,
    /// название темы с gnome-look.org, если стоит она
    pub applied_name: String,
    /// ставим или возвращаем прямо сейчас
    pub busy: bool,
    /// 0..100
    pub progress: i32,
    /// итог: done:N, restored, error:…
    pub message: String,
}

/// Подоконник: окна других программ — стекло, прозрачность и анимация появления
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[cfg_attr(all(feature = "gen-binds", not(feature = "salvo")), derive(ts_rs::TS))]
#[serde(default, rename_all = "camelCase")]
pub struct PodokonnikWindows {
    /// стекло и прозрачность включены
    pub glass: bool,
    /// 0 — только прозрачность, 1 — акрил, 2 — Mica, 3 — Mica Alt, 4 — стекло (размытие, как в 5.x)
    pub effect: i32,
    /// непрозрачность окон, % (40..100)
    pub opacity: u32,
    /// тёмные заголовки
    pub dark_titles: bool,
    /// появление окон: 0 — как в Windows, 1 — как на Mac, 2 — растворение, 3 — всплытие, 4 — пружина
    pub anim: i32,
    /// длительность появления, мс
    pub anim_ms: u32,
    /// программы, которые не трогаем (имя .exe)
    pub exclude: Vec<String>,
    /// 6.1.4: свой цвет выделения Windows (рамка выделения на рабочем столе и в Проводнике, выделенный текст),
    /// «#rrggbb»; пусто — как в Windows
    pub sel_color: String,
    /// 6.1.4: док выключен — штатная панель задач Windows 11 доком со стеклом, как в Подоконнике 5 (вид из «Оформления»)
    pub old_taskbar: bool,
    /// 6.1.4: тема этой панели: пусто — док в цветах «Оформления», «Windows7», «WinXP», «WinVista» — темы сообщества
    /// Windows 11 Taskbar Styler
    pub old_taskbar_theme: String,
    /// 6.1.4: «Пуск» Подоконника выключен — штатный «Пуск» Windows 11 в том же стиле, как в Подоконнике 5
    pub old_start: bool,
    /// 6.1.4: «желейные» окна — окно колышется, когда его тащат: 0 — выключено, 1 — слегка, 2 — сильно
    pub wobbly: u32,
}

impl Default for PodokonnikWindows {
    fn default() -> Self {
        Self {
            glass: false,
            effect: 4,
            opacity: 100,
            dark_titles: true,
            anim: 0,
            anim_ms: 260,
            exclude: Vec::new(),
            sel_color: String::new(),
            old_taskbar: false,
            old_taskbar_theme: String::new(),
            old_start: false,
            wobbly: 0,
        }
    }
}

/// Подоконник: VPN через Happ
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[cfg_attr(all(feature = "gen-binds", not(feature = "salvo")), derive(ts_rs::TS))]
#[serde(default, rename_all = "camelCase")]
pub struct PodokonnikVpn {
    /// Happ установлен
    pub found: bool,
    /// окно Happ запущено
    pub running: bool,
    /// VPN подключён (работает ядро Happ)
    pub connected: bool,
    /// включаем или выключаем прямо сейчас
    pub busy: bool,
    /// кнопка VPN на верхней панели
    pub button: bool,
    /// подсказка для кнопки на панели (на языке программы)
    pub label: String,
    /// итог последнего действия: "", "on", "off", "need_connect", "no_happ", "error:…"
    pub message: String,
}

/// Подоконник: заставка Windows
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[cfg_attr(all(feature = "gen-binds", not(feature = "salvo")), derive(ts_rs::TS))]
#[serde(default, rename_all = "camelCase")]
pub struct PodokonnikSaver {
    pub on: bool,
    /// через сколько минут без дела
    pub minutes: u32,
}
