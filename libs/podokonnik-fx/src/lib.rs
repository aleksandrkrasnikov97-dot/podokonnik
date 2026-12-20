//! Подоконник: живые эффекты поверх рабочего стола — снегопад, листопад, лепестки, пух, дождь, сугробы и трава
//! на окнах и панели задач, бабочки, светлячки, птицы. Перенос движка Подоконника 5.x (C++) на Rust.
//!
//! Работает в своём потоке со своим прозрачным окном: `start` запускает, `Fx::apply` меняет настройки на ходу,
//! `Fx::stop` (или drop) останавливает.

pub mod caps;
pub mod draw;
pub mod engine;
pub mod atlas;
pub mod holidays;
pub mod pet;
pub mod sky;
pub mod nature;
pub mod dozer;
pub mod play;
pub mod trail;
#[cfg(windows)]
mod os;

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use serde::{Deserialize, Serialize};

/// настройки эффектов (как в Подоконнике 5.x)
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct FxSettings {
    /// идёт ли снег / листопад; выключено — то, что уже лежит, понемногу тает
    pub enabled: bool,
    /// сила снегопада 0..100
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
    /// только по рабочему столу — не поверх окон
    pub bg_only: bool,
    /// кадров в секунду
    pub fps: i32,
    /// след за курсором: 0 нет, 1 как сезон, 2 искры, 3 радуга, 4 звёзды
    pub cursor_trail: i32,
    /// размер курсора Windows в пикселях (след выходит из-под стрелки)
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
    /// праздники: 0 — выкл, 1 — по датам, 2…12 — праздник (номер + 1)
    pub holiday_mode: i32,
    /// отсчёт до Нового года и поздравления над часами
    pub countdown: bool,
    /// свой праздник: день, месяц (0 — не задан), эффект (0 шарики, 1 конфетти, 2 цветы, 3 салют), надпись
    pub cust_day: i32,
    pub cust_mon: i32,
    pub cust_fx: i32,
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
    /// язык надписей: 0 русский, 1 английский
    pub lang: i32,
    /// питомец живёт на подоконнике
    pub pet: bool,
    /// какой питомец
    pub pet_cfg: pet::PetCfg,
    /// домик: 0 — нет, 1..6 — какой
    pub pet_house: i32,
    /// 0 — справа, 1 — слева
    pub pet_house_side: i32,
    /// горячие клавиши (их держит программа; здесь — для полноты настроек)
    pub hotkeys: bool,
    /// погода как на улице (open-meteo.com)
    pub weather_on: bool,
    pub weather_city: String,
    pub weather_lat: f64,
    pub weather_lon: f64,
    /// код погоды WMO (-1 — не знаем), ветер км/ч и откуда дует (градусы)
    pub weather_code: i32,
    pub weather_wind: f32,
    pub weather_dir: f32,
    pub weather_temp: f32,
    pub weather_text: String,
    /// лёгкий режим и экономия от батареи: не больше 30 кадров
    pub light: bool,
    pub battery: i32,
    pub on_battery: bool,
}

impl Default for FxSettings {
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
            caps_height: 0,
            hide_fullscreen: true,
            hide_maximized: false,
            bg_only: false,
            fps: 30,
            cursor_trail: 0,
            cursor_px: 32,
            interact: false,
            snowmen: true,
            dozer: false,
            dozer_every: 0,
            dozer_windows: false,
            dozer_kind: 0,
            holiday_mode: 1,
            countdown: true,
            cust_day: 0,
            cust_mon: 0,
            cust_fx: 0,
            cust_text: String::new(),
            garland: 1,
            garland_where: 0,
            garland_mode: 0,
            garland_color: 0,
            garland_bulb: 0,
            ny_big: true,
            ny_dress: true,
            lang: 0,
            pet: false,
            pet_cfg: pet::PetCfg::default(),
            pet_house: 0,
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
            battery: 0,
            on_battery: false,
        }
    }
}

/// 6.1.4: штатная панель задач Windows сейчас доком (Подоконник: «Панель задач как в Подоконнике 5») — снег лежит
/// только на фигурах дока (их присылают через `set_docks`), а не на прямоугольнике всей панели: он почти весь прозрачный
pub static NATIVE_TB_SHAPED: AtomicBool = AtomicBool::new(false);

/// общее между вызывающим и потоком эффектов
pub struct Shared {
    pub settings: Mutex<FxSettings>,
    pub dirty: AtomicBool,
    pub quit: AtomicBool,
    pub thread_id: AtomicU32,
    /// разовые просьбы: стряхнуть снег со всех окон, вызвать снегоуборщик
    pub shake: AtomicBool,
    pub dozer_now: AtomicBool,
    /// салют сейчас; «проверить полночь»
    pub fireworks: AtomicBool,
    pub ny_demo: AtomicBool,
    /// сколько молний ударило (обои вспыхивают)
    pub bolts: AtomicU32,
    /// док Подоконника (Seelen): видимые прямоугольники на экране — снег на них копится, как на панели задач
    pub docks: Mutex<Vec<DockRect>>,
}

/// видимый док на экране (в физических пикселях)
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct DockRect {
    /// постоянный номер дока (по монитору)
    pub id: isize,
    pub l: i32,
    pub t: i32,
    pub r: i32,
    pub b: i32,
    /// скругление углов, пикселей
    pub radius: f32,
}

impl FxSettings {
    /// кадров в секунду с учётом лёгкого режима и батареи
    pub fn effective_fps(&self) -> u32 {
        let f = self.fps.clamp(15, 144) as u32;
        if self.light || (self.on_battery && self.battery >= 1) { f.min(30) } else { f }
    }
}

/// запущенные эффекты
pub struct Fx {
    shared: Arc<Shared>,
    thread: Option<JoinHandle<()>>,
}

impl Fx {
    pub fn settings(&self) -> FxSettings {
        self.shared
            .settings
            .lock()
            .map(|g| g.clone())
            .unwrap_or_default()
    }

    /// поменять настройки на ходу
    pub fn apply(&self, s: FxSettings) {
        if let Ok(mut g) = self.shared.settings.lock() {
            *g = s;
        }
        self.shared.dirty.store(true, Ordering::SeqCst);
    }

    /// «Стряхнуть с окон»
    pub fn shake(&self) {
        self.shared.shake.store(true, Ordering::SeqCst);
    }

    /// снегоуборщик — приехать сейчас
    pub fn dozer_now(&self) {
        self.shared.dozer_now.store(true, Ordering::SeqCst);
    }

    /// салют прямо сейчас
    pub fn fireworks(&self) {
        self.shared.fireworks.store(true, Ordering::SeqCst);
    }

    /// показать, как будет в полночь Нового года
    pub fn ny_demo(&self) {
        self.shared.ny_demo.store(true, Ordering::SeqCst);
    }

    /// счётчик ударов молнии — растёт с каждой молнией
    /// где сейчас док (пустой список — дока нет или он спрятан)
    pub fn set_docks(&self, docks: Vec<DockRect>) {
        if let Ok(mut d) = self.shared.docks.lock() {
            *d = docks;
        }
    }

    pub fn bolts(&self) -> u32 {
        self.shared.bolts.load(Ordering::Relaxed)
    }

    pub fn stop(mut self) {
        self.shutdown();
    }

    fn shutdown(&mut self) {
        self.shared.quit.store(true, Ordering::SeqCst);
        #[cfg(windows)]
        os::post_quit(self.shared.thread_id.load(Ordering::SeqCst));
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

impl Drop for Fx {
    fn drop(&mut self) {
        self.shutdown();
    }
}

/// запустить эффекты в отдельном потоке
pub fn start(settings: FxSettings) -> Fx {
    let shared = Arc::new(Shared {
        settings: Mutex::new(settings),
        dirty: AtomicBool::new(false),
        quit: AtomicBool::new(false),
        thread_id: AtomicU32::new(0),
        shake: AtomicBool::new(false),
        dozer_now: AtomicBool::new(false),
        fireworks: AtomicBool::new(false),
        ny_demo: AtomicBool::new(false),
        bolts: AtomicU32::new(0),
        docks: Mutex::new(Vec::new()),
    });
    let sh = shared.clone();
    let thread = std::thread::Builder::new()
        .name("podokonnik-fx".into())
        .spawn(move || {
            #[cfg(windows)]
            os::run(sh);
            #[cfg(not(windows))]
            drop(sh);
        })
        .ok();
    Fx { shared, thread }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::caps::*;
    use crate::draw::Canvas;
    use crate::engine::*;

    fn world() -> World {
        World {
            vx: 0,
            vy: 0,
            w: 800,
            h: 600,
            mons: vec![Rect {
                l: 0,
                t: 0,
                r: 800,
                b: 600,
            }],
            cursor: (-9999, -9999),
            hour: 21,
            now: holidays::LocalTime { year: 2026, month: 12, day: 31, hour: 21, ..Default::default() },
            work: Rect { l: 0, t: 0, r: 800, b: 560 },
            works: vec![Rect { l: 0, t: 0, r: 800, b: 560 }],
        }
    }

    fn canvas(buf: &mut Vec<u32>, w: i32, h: i32) -> Canvas {
        let mut cv = Canvas::empty();
        buf.resize((w * h) as usize, 0);
        cv.pix = buf.as_mut_ptr();
        cv.w = w;
        cv.h = h;
        cv.reset_tiles();
        cv
    }

    #[test]
    fn settings_roundtrip_and_defaults() {
        let s: FxSettings =
            serde_json::from_str(r#"{"intensity":80,"capsTaskbar":false}"#).unwrap();
        assert_eq!(s.intensity, 80);
        assert!(!s.caps_taskbar);
        assert!(s.caps_windows);
        let j = serde_json::to_string(&s).unwrap();
        assert!(j.contains("seasonMode"));
    }

    #[test]
    fn auto_season_by_month() {
        assert_eq!(auto_season(12), SEA_WINTER);
        assert_eq!(auto_season(4), SEA_SPRING);
        assert_eq!(auto_season(7), SEA_SUMMER);
        assert_eq!(auto_season(11), SEA_AUTUMN);
    }

    /// снег идёт, копится на окне, при закрытии окна осыпается комьями
    #[test]
    fn winter_snow_piles_and_shakes() {
        let w = world();
        let mut e = Engine::new(
            1.0,
            8.0,
            FxSettings {
                intensity: 100,
                ..Default::default()
            },
            7,
        );
        e.apply_season(SEA_WINTER);
        let win = Wi {
            h: 1,
            r: Rect {
                l: 100,
                t: 300,
                r: 500,
                b: 550,
            },
            radius: -1.0,
            ..Default::default()
        };
        e.set_windows(vec![win], &w);
        for _ in 0..1800 {
            e.update(1.0 / 60.0, &w);
        }
        let c = &e.caps[&1];
        let total: f32 = c.d.iter().sum();
        assert!(total > 10.0, "снег не накопился: {total}");
        assert!(
            c.d.iter()
                .all(|&d| d <= max_depth(SEA_WINTER, false, 1.0) + 0.01)
        );
        let mut buf = Vec::new();
        let mut cv = canvas(&mut buf, 800, 600);
        e.draw(&mut cv, &w);
        assert!(buf.iter().any(|&p| p != 0));
        // окно закрыли — сугроб осыпался
        let before = e.parts.iter().filter(|p| p.clump).count();
        e.set_windows(vec![], &w);
        assert!(e.caps.is_empty());
        assert!(e.parts.iter().filter(|p| p.clump).count() > before);
    }

    /// док Подоконника (как панель задач): снег копится и на нём
    #[test]
    fn snow_on_dock() {
        let w = world();
        let mut e = Engine::new(1.0, 0.0, FxSettings { intensity: 100, ..Default::default() }, 9);
        e.apply_season(SEA_WINTER);
        let dock = Wi {
            h: -77,
            r: Rect { l: 100, t: 530, r: 700, b: 590 },
            tb: true,
            topmost: true,
            radius: 16.0,
            ..Default::default()
        };
        e.set_windows(vec![dock], &w);
        for _ in 0..1800 {
            e.update(1.0 / 60.0, &w);
        }
        let c = &e.caps[&-77];
        assert!(c.taskbar);
        let total: f32 = c.d.iter().sum();
        assert!(total > 10.0, "на доке не накопилось: {total}");
    }

    /// снегоуборщик на доке: поднимается из-за края, едет, сгребает снег и опускается за другим краем
    #[test]
    fn dozer_on_dock() {
        let w = world();
        let mut e = Engine::new(1.0, 0.0, FxSettings { intensity: 100, ..Default::default() }, 9);
        e.apply_season(SEA_WINTER);
        let dock = Wi { h: -78, r: Rect { l: 100, t: 530, r: 700, b: 590 }, tb: true, topmost: true, radius: 16.0, ..Default::default() };
        e.set_windows(vec![dock], &w);
        for _ in 0..1200 {
            e.update(1.0 / 60.0, &w);
        }
        let before: f32 = e.caps[&-78].d.iter().sum();
        e.dozer.requested = true;
        let mut was_active = false;
        let mut buf = Vec::new();
        for i in 0..60 * 20 {
            e.update(1.0 / 60.0, &w);
            was_active |= e.dozer.active;
            if i % 30 == 0 {
                let mut cv = canvas(&mut buf, 800, 600);
                e.draw(&mut cv, &w);
            }
            if was_active && !e.dozer.active {
                break;
            }
        }
        assert!(was_active, "снегоуборщик не выехал");
        assert!(!e.dozer.active, "снегоуборщик не уехал");
        let after: f32 = e.caps[&-78].d.iter().sum();
        assert!(after < before, "снег не убран: {before} -> {after}");
    }

    /// окно выше по Z закрывает часть сугроба нижнего окна
    #[test]
    fn upper_window_hides_cells() {
        let w = world();
        let mut e = Engine::new(1.0, 0.0, FxSettings::default(), 3);
        e.apply_season(SEA_WINTER);
        let top = Wi {
            h: 2,
            r: Rect {
                l: 0,
                t: 200,
                r: 300,
                b: 500,
            },
            radius: -1.0,
            ..Default::default()
        };
        let low = Wi {
            h: 1,
            r: Rect {
                l: 100,
                t: 300,
                r: 500,
                b: 550,
            },
            radius: -1.0,
            ..Default::default()
        };
        e.set_windows(vec![top, low], &w);
        let c = &e.caps[&1];
        // x=200 под верхним окном, x=400 — открыто
        assert_eq!(c.vis[(100 / CW) as usize], 0);
        assert_eq!(c.vis[(300 / CW) as usize], 1);
    }

    #[test]
    fn other_seasons_run() {
        let w = world();
        for sea in [SEA_SPRING, SEA_SUMMER, SEA_AUTUMN] {
            let mut e = Engine::new(
                1.25,
                10.0,
                FxSettings {
                    rain_mode: 2,
                    fireflies: 2,
                    ..Default::default()
                },
                11,
            );
            e.apply_season(sea);
            let win = Wi {
                h: 5,
                r: Rect {
                    l: 50,
                    t: 250,
                    r: 700,
                    b: 590,
                },
                radius: -1.0,
                ..Default::default()
            };
            e.set_windows(vec![win], &w);
            for _ in 0..1200 {
                e.update(1.0 / 30.0, &w);
            }
            assert!(e.any_snow());
            let mut buf = Vec::new();
            let mut cv = canvas(&mut buf, 800, 600);
            cv.clear_dirty();
            e.draw(&mut cv, &w);
            assert!(buf.iter().any(|&p| p != 0), "сезон {sea}: пустой кадр");
            e.set_windows(vec![], &w);
        }
    }
}
