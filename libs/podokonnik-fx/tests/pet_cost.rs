//! замер: сколько стоит питомец (cargo test --release --test pet_cost -- --ignored --nocapture)
use podokonnik_fx::{caps::Rect, draw::Canvas, engine::*, pet::PetCfg, FxSettings};
use std::time::Instant;

#[test]
#[ignore]
fn pet_cost() {
    let r = Rect { l: 0, t: 0, r: 1920, b: 1080 };
    let wa = Rect { b: 1040, ..r };
    let w = World {
        vx: 0, vy: 0, w: 1920, h: 1080, mons: vec![r], cursor: (900, 400), hour: 19,
        now: podokonnik_fx::holidays::LocalTime { year: 2026, month: 12, day: 24, hour: 19, ..Default::default() },
        work: wa, works: vec![wa],
    };
    for (name, house) in [("без домика", 0), ("с домиком", 1)] {
        let set = FxSettings { enabled: false, pet: true, pet_house: house, holiday_mode: 0, garland: 0, ny_big: false, caps_windows: false, caps_taskbar: false, pet_cfg: PetCfg { mood: 2, acc: 2, pattern: 2, ..Default::default() }, ..Default::default() };
        let mut eng = Engine::new(1.25, 8.0, set, 7);
        let mut buf = vec![0u32; 1920 * 1080];
        let mut cv = Canvas::empty();
        cv.pix = buf.as_mut_ptr();
        cv.w = 1920;
        cv.h = 1080;
        cv.reset_tiles();
        let (mut ts, mut chg, mut carea) = (0.0f64, 0u32, 0f64);
        let (mut tu, mut td, mut area, mut presented) = (0.0f64, 0.0f64, 0f64, 0u32);
        let mut worst = 0.0f64;
        let frames = 30 * 180;
        let mut same = 0;
        let mut old: Vec<u32> = buf.clone();
        let mut st = std::collections::BTreeMap::<String, u32>::new();
        for i in 0..frames {
            let t = Instant::now();
            eng.update(1.0 / 30.0, &w);
            tu += t.elapsed().as_secs_f64();
            let t = Instant::now();
            cv.clear_dirty();
            eng.draw(&mut cv, &w);
            let d = t.elapsed().as_secs_f64();
            td += d;
            worst = worst.max(d);
            *st.entry(format!("{:?}", eng.pet.st)).or_default() += 1;
            let (mut x0, mut y0, mut x1, mut y1) = (i32::MAX, i32::MAX, -1, -1);
            for ty in 0..cv.th { for tx in 0..cv.tw {
                let k = (ty * cv.tw + tx) as usize;
                if cv.tile_now[k] != 0 || cv.tile_prev[k] != 0 { x0 = x0.min(tx); y0 = y0.min(ty); x1 = x1.max(tx); y1 = y1.max(ty); }
            } }
            if x1 >= 0 { presented += 1; area += ((x1 - x0 + 1) * (y1 - y0 + 1) * 4096) as f64; }
            let t = Instant::now();
            let (_, c) = cv.finish_frame();
            ts += t.elapsed().as_secs_f64();
            if let Some((l, t, r, b)) = c { chg += 1; carea += ((r - l) * (b - t)) as f64; }
            if i % 10 < 2 { if i % 10 == 1 && old == buf { same += 1; } old.copy_from_slice(&buf); }
        }
        let n = frames as f64;
        println!("{name}: расчёт {:.3} мс, рисование {:.3} мс (худший {:.1}), на экран {:.0} тыс. пикс./кадр, кадров {presented}/{frames}, одинаковых подряд {:.0}%  {st:?}\n    сверка {:.3} мс, показано кадров {chg}, {:.0} тыс. пикс./кадр",
            tu / n * 1e3, td / n * 1e3, worst * 1e3, area / n / 1e3, same as f64 / (n / 10.0) * 100.0, ts / n * 1e3, carea / n / 1e3);
    }
}
