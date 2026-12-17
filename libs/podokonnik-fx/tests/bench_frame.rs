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
