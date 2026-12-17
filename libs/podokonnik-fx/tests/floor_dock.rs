//! 6.1.4: при доке вместо панели задач снег копится у нижнего края экрана — но не под самим доком.

use podokonnik_fx::caps::{Rect, Wi};
use podokonnik_fx::engine::{Engine, World};
use podokonnik_fx::holidays::LocalTime;
use podokonnik_fx::FxSettings;

fn world() -> World {
    let m = Rect { l: 0, t: 0, r: 1920, b: 1080 };
    World {
        vx: 0,
        vy: 0,
        w: 1920,
        h: 1080,
        mons: vec![m],
        cursor: (0, 0),
        hour: 12,
        now: LocalTime { year: 2026, month: 12, day: 17, hour: 12, minute: 0, sec: 0.0 },
        work: m,
        works: vec![m],
    }
}

#[test]
fn floor_is_clear_only_under_the_dock() {
    let w = world();
    let mut eng = Engine::new(1.0, 8.0, FxSettings::default(), 1);
    // спрятанная панель задач → низ экрана (полоска в 1 px под экраном), и док над ним с отступом 8 px
    let floor = Wi { h: 1, r: Rect { l: 0, t: 1080, r: 1920, b: 1081 }, tb: true, auto_hid: true, radius: -1.0, ..Default::default() };
    let dock = Wi { h: 2, r: Rect { l: 700, t: 1010, r: 1220, b: 1072 }, tb: true, topmost: true, radius: 16.0, ..Default::default() };
    eng.set_windows(vec![dock, floor], &w);
    let c = eng.caps.get(&1).expect("сугроб у низа экрана");
    let n = c.vis.len();
    let cw = 1920.0 / n as f32;
    let at = |x: f32| c.vis[((x / cw) as usize).min(n - 1)];
    assert_eq!(at(100.0), 1, "слева от дока снег лежит");
    assert_eq!(at(1800.0), 1, "справа от дока снег лежит");
    assert_eq!(at(960.0), 0, "под доком снега нет");
    // сам док — тоже крыша для снега
    let d = eng.caps.get(&2).expect("снег на доке");
    assert!(d.vis.iter().any(|&v| v == 1));
}

