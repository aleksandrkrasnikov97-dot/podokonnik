//! Замер кадра эффектов без Windows: обновление + рисование + площадь, которая ушла бы на экран.
//! Запуск: cargo +stable test --release --test bench_frame -- --ignored --nocapture

use podokonnik_fx::caps::Rect;
use podokonnik_fx::draw::{Canvas, TILE_SHIFT};
use podokonnik_fx::engine::{Engine, World};
use podokonnik_fx::holidays::LocalTime;
use podokonnik_fx::FxSettings;
use std::time::Instant;

fn world(w: i32, h: i32) -> World {
    let r = Rect { l: 0, t: 0, r: w, b: h };
    let work = Rect { l: 0, t: 0, r: w, b: h - 48 };
    World {
        vx: 0,
        vy: 0,
        w,
        h,
        mons: vec![r],
        cursor: (w / 2, h / 2),
        hour: 22,
        now: LocalTime { year: 2026, month: 12, day: 16, hour: 22, minute: 30, sec: 0.0 },
        work,
        works: vec![work],
    }
}

/// площадь, которую отправил бы present_frame (один общий прямоугольник по грязным плиткам)
fn dirty_area_bbox(cv: &Canvas) -> i64 {
    let (mut x0, mut y0, mut x1, mut y1) = (i32::MAX, i32::MAX, -1, -1);
    for ty in 0..cv.th {
        for tx in 0..cv.tw {
            let k = (ty * cv.tw + tx) as usize;
            if cv.tile_now[k] == 0 && cv.tile_prev[k] == 0 {
                continue;
            }
            x0 = x0.min(tx);
            y0 = y0.min(ty);
            x1 = x1.max(tx);
            y1 = y1.max(ty);
        }
    }
    if x1 < 0 {
        return 0;
    }
    let t = 1 << TILE_SHIFT;
    (((x1 - x0 + 1) * t) as i64) * (((y1 - y0 + 1) * t) as i64)
}

fn dirty_area_tiles(cv: &Canvas) -> i64 {
    let t = 1i64 << TILE_SHIFT;
    let n = cv.tile_now.iter().zip(cv.tile_prev.iter()).filter(|(a, b)| **a != 0 || **b != 0).count() as i64;
    n * t * t
}

fn run(name: &str, set: FxSettings, w: i32, h: i32, frames: usize) {
    let wd = world(w, h);
    let mut buf = vec![0u32; (w * h) as usize];
    let mut cv = Canvas::empty();
    cv.pix = buf.as_mut_ptr();
    cv.w = w;
    cv.h = h;
    cv.reset_tiles();
    let mut eng = Engine::new(1.0, 8.0, set, 12345);
    let dt = 1.0 / 30.0;
    // прогрев: питомец выходит, снег набирается
    for _ in 0..600 {
        eng.update(dt, &wd);
        cv.clear_dirty();
        eng.draw(&mut cv, &wd);
        std::mem::swap(&mut cv.tile_prev, &mut cv.tile_now);
    }
    let (mut t_upd, mut t_draw, mut bbox, mut tiles) = (0f64, 0f64, 0i64, 0i64);
    for _ in 0..frames {
        let a = Instant::now();
        eng.update(dt, &wd);
        let b = Instant::now();
        cv.clear_dirty();
        eng.draw(&mut cv, &wd);
        let c = Instant::now();
        bbox += dirty_area_bbox(&cv);
        tiles += dirty_area_tiles(&cv);
        std::mem::swap(&mut cv.tile_prev, &mut cv.tile_now);
        t_upd += (b - a).as_secs_f64();
        t_draw += (c - b).as_secs_f64();
    }
    let n = frames as f64;
    let px = (w * h) as f64;
    println!(
        "{name:<28} {w}x{h}: update {:.3} ms, draw {:.3} ms, на экран (один прямоугольник) {:.1}% кадра, (только плитки) {:.1}%",
        t_upd / n * 1e3,
        t_draw / n * 1e3,
        bbox as f64 / n / px * 100.0,
        tiles as f64 / n / px * 100.0
    );
}

#[test]
#[ignore]
fn bench() {
    let user: FxSettings = serde_json::from_str(include_str!("typical_fx.json")).unwrap();
    for (w, h) in [(1920, 1080), (2560, 1600)] {
        run("питомец, снег выключен", user.clone(), w, h, 300);
        let mut snow = user.clone();
        snow.enabled = true;
        run("+ снег", snow.clone(), w, h, 300);
        let mut heavy = snow.clone();
        heavy.intensity = 100;
        heavy.caps_windows = true;
        heavy.caps_taskbar = true;
        run("+ снег 100 и сугробы", heavy, w, h, 300);
    }
}

/// 6.1.4: сколько стоит нарисовать сугробы разной высоты (панель задач во всю ширину + три окна)
#[test]
#[ignore]
fn bench_tall_drifts() {
    use podokonnik_fx::caps::{CW, Wi};
    let (w, h) = (1920, 1080);
    let wd = world(w, h);
    let mut buf = vec![0u32; (w * h) as usize];
    let mut cv = Canvas::empty();
    cv.pix = buf.as_mut_ptr();
    cv.w = w;
    cv.h = h;
    cv.reset_tiles();
    let mut set: FxSettings = serde_json::from_str(include_str!("typical_fx.json")).unwrap();
    set.enabled = false;
    set.pet = false;
    set.season_mode = 0;
    set.caps_windows = true;
    set.caps_taskbar = true;
    let wins = vec![
        Wi { h: 1, r: Rect { l: 0, t: 1032, r: 1920, b: 1080 }, tb: true, radius: -1.0, ..Default::default() },
        Wi { h: 2, r: Rect { l: 100, t: 300, r: 900, b: 900 }, radius: -1.0, ..Default::default() },
        Wi { h: 3, r: Rect { l: 1000, t: 200, r: 1800, b: 800 }, radius: -1.0, ..Default::default() },
    ];
    for (label, top) in [("обычные (13–16 px)", 16.0f32), ("высокие (до 48 px)", 48.0), ("без ограничения (холм)", 1e9)] {
        let mut eng = Engine::new(1.0, 8.0, set.clone(), 1);
        eng.apply_season(0);
        eng.set_windows(wins.clone(), &wd);
        for c in eng.caps.values_mut() {
            let n = c.d.len();
            for k in 0..n {
                // холм с углом откоса, срезанный потолком
                let hill = (k.min(n - 1 - k) as f32 + 0.6) * CW as f32 * 0.45;
                c.d[k] = hill.min(top);
            }
        }
        let frames = 200;
        let (mut tc, mut td) = (0f64, 0f64);
        for _ in 0..frames {
            let a = Instant::now();
            cv.clear_dirty();
            let b = Instant::now();
            eng.draw(&mut cv, &wd);
            td += b.elapsed().as_secs_f64();
            tc += (b - a).as_secs_f64();
            std::mem::swap(&mut cv.tile_prev, &mut cv.tile_now);
        }
        let ms = td / frames as f64 * 1e3;
        println!("   стирание {:.3} мс", tc / frames as f64 * 1e3);
        let tallest = eng.caps.values().flat_map(|c| c.d.iter().cloned()).fold(0.0, f32::max);
        println!("сугробы {label:<26} самый высокий {tallest:>5.0} px: рисование {ms:.3} мс на кадр");
    }
}

/// 6.1.4: как быстро растут сугробы при сильном снегопаде (минуты → высота)
#[test]
#[ignore]
fn drift_growth() {
    use podokonnik_fx::caps::Wi;
    let (w, h) = (1920, 1080);
    let wd = world(w, h);
    let mut set: FxSettings = serde_json::from_str(include_str!("typical_fx.json")).unwrap();
    set.enabled = true;
    set.intensity = std::env::var("INT").ok().and_then(|v| v.parse().ok()).unwrap_or(100);
    set.pet = false;
    set.season_mode = 0;
    set.caps_windows = true;
    set.caps_taskbar = true;
    set.dozer = false;
    set.caps_height = 2;
    let wins = vec![
        Wi { h: 1, r: Rect { l: 0, t: 1032, r: 1920, b: 1080 }, tb: true, radius: -1.0, ..Default::default() },
        Wi { h: 2, r: Rect { l: 100, t: 300, r: 900, b: 900 }, radius: -1.0, ..Default::default() },
    ];
    let mut eng = Engine::new(1.0, 8.0, set, 7);
    eng.apply_season(0);
    let dt = 1.0 / 30.0;
    for min in 1..=60 {
        for _ in 0..(30 * 60) {
            eng.set_windows(wins.clone(), &wd);
            eng.update(dt, &wd);
        }
        if min % 5 == 0 {
            let top = |hh: isize| eng.caps.get(&hh).map(|c| c.d.iter().cloned().fold(0.0, f32::max)).unwrap_or(0.0);
            println!("{min:>3} мин: панель задач {:>5.0} px, окно {:>5.0} px", top(1), top(2));
        }
    }
}

