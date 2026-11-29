//! Игра мышкой не зимой (как в 5.x): весной и летом цветок — в лепестки, трава шуршит;
//! осенью листву ворошишь «граблями» (зажал и ведёшь) или стряхиваешь быстрым взмахом.

use crate::caps::{CW, Cap, SEA_AUTUMN, SEA_WINTER};
use crate::engine::{Engine, MAX_PARTICLES, P, T_BIT, T_LEAF, T_PETAL, World};

#[derive(Default)]
pub struct Nature {
    pub raking: bool,
    rake_prev: (i32, i32),
    brush_prev: Option<(i32, i32)>,
}

/// окно с листвой/травой под точкой (сверху вниз по Z)
fn cap_at(eng: &Engine, x: f32) -> Option<(isize, i32)> {
    for w in &eng.wins {
        let Some(c) = eng.caps.get(&w.h) else { continue };
        if c.no_snow || x < c.r.l as f32 || x >= c.r.r as f32 {
            continue;
        }
        let j = ((x - c.r.l as f32) / CW as f32) as i32;
        if j < 0 || j >= c.n() || c.vis[j as usize] == 0 {
            continue;
        }
        return Some((w.h, j));
    }
    None
}

fn leaves_near(c: &Cap, j: i32, s: f32) -> bool {
    if c.d[j as usize] > 0.5 * s {
        return true;
    }
    let x = (j as f32 + 0.5) * CW as f32;
    c.decor.iter().any(|d| (d.rx - x).abs() < 10.0 * s)
}

impl Engine {
    fn kick_leaves(&mut self, h: isize, j: i32, power: f32) {
        let s = self.s;
        let Some(mut c) = self.caps.remove(&h) else { return };
        let n = c.n();
        let rr = (9.0 * s) as i32;
        let mut sum = 0.0;
        for k in (j - rr).max(0)..=(j + rr).min(n - 1) {
            if c.vis[k as usize] == 0 {
                continue;
            }
            let take = c.d[k as usize] * (1.0 - (k - j).abs() as f32 / (rr + 1) as f32);
            c.d[k as usize] -= take;
            sum += take;
        }
        let cx = c.r.l as f32 + (j as f32 + 0.5) * CW as f32;
        let before = c.decor.len();
        let left = c.r.l as f32;
        c.decor.retain(|d| (left + d.rx - cx).abs() >= (rr * CW) as f32);
        let removed = (before - c.decor.len()) as i32;
        let cnt = ((sum / (0.8 * s)) as i32 + removed).min(30);
        let y0 = c.edge_y(j);
        for _ in 0..cnt {
            if self.parts.len() >= MAX_PARTICLES {
                break;
            }
            let r = &mut self.rng;
            self.parts.push(P {
                kind: T_LEAF,
                a: 1.0,
                r: r.range(3.0, 5.6) * s,
                col: (r.next() % 5) as u8,
                x: cx + r.range(-(rr as f32), rr as f32) * CW as f32 * 0.6,
                y: y0 - r.range(2.0, 8.0) * s,
                vx: r.range(-160.0, 160.0) * s * power,
                vrot: -r.range(220.0, 420.0) * s * power, // начальная скорость вверх
                life: -1.0,                                // «подброшен»
                vy: r.range(30.0, 55.0) * s,
                amp: r.range(25.0, 50.0) * s,
                freq: r.range(0.35, 0.7),
                ph: r.range(0.0, 6.28),
                rot: r.range(0.0, 6.28),
                z: r.f(),
                ..Default::default()
            });
        }
        self.caps.insert(h, c);
    }

    fn pop_flower(&mut self, h: isize, fi: usize) {
        let s = self.s;
        let Some(c) = self.caps.get_mut(&h) else { return };
        let f = c.flowers.remove(fi);
        let j = ((f.rx / CW as f32) as i32).clamp(0, c.n() - 1);
        let (x, y) = (c.r.l as f32 + f.rx, c.edge_y(j) - c.d[j as usize] - 3.5 * s);
        for _ in 0..10 {
            if self.parts.len() >= MAX_PARTICLES {
                break;
            }
            let r = &mut self.rng;
            self.parts.push(P {
                kind: T_PETAL,
                a: 1.0,
                r: r.range(1.5, 2.4) * s,
                col: f.col,
                x,
                y,
                vx: r.range(-120.0, 120.0) * s,
                vrot: -r.range(120.0, 260.0) * s,
                life: -1.0,
                vy: r.range(18.0, 35.0) * s,
                amp: r.range(10.0, 25.0) * s,
                freq: r.range(0.5, 1.0),
                ph: r.range(0.0, 6.28),
                rot: r.range(0.0, 6.28),
                z: r.f(),
                ..Default::default()
            });
        }
    }

    fn rustle_grass(&mut self, h: isize, j: i32) {
        let s = self.s;
        let Some(mut c) = self.caps.remove(&h) else { return };
        let x = c.r.l as f32 + (j as f32 + 0.5) * CW as f32;
        let y = c.edge_y(j) - c.d[j as usize];
        for _ in 0..6 {
            if self.parts.len() >= MAX_PARTICLES {
                break;
            }
            let r = &mut self.rng;
            self.parts.push(P {
                kind: T_BIT,
                col: (17 + r.next() % 2) as u8,
                x: x + r.range(-6.0, 6.0) * s,
                y,
                vx: r.range(-90.0, 90.0) * s,
                vy: r.range(-260.0, -120.0) * s,
                vrot: r.range(-12.0, 12.0),
                life: 1.5,
                r: 1.6 * s,
                a: 1.0,
                ..Default::default()
            });
        }
        // сидящие рядом лепестки взлетают
        let left = c.r.l as f32;
        let mut i = 0;
        while i < c.decor.len() {
            let d = c.decor[i];
            if d.kind == 1 && (left + d.rx - x).abs() < 14.0 * s && self.parts.len() < MAX_PARTICLES {
                let r = &mut self.rng;
                self.parts.push(P {
                    kind: T_PETAL,
                    a: 1.0,
                    r: d.size,
                    col: d.col,
                    x: left + d.rx,
                    y,
                    vx: r.range(-80.0, 80.0) * s,
                    vrot: -r.range(100.0, 200.0) * s,
                    life: -1.0,
                    vy: r.range(18.0, 35.0) * s,
                    amp: r.range(10.0, 25.0) * s,
                    freq: r.range(0.5, 1.0),
                    ph: r.range(0.0, 6.28),
                    rot: d.ang,
                    z: r.f(),
                    ..Default::default()
                });
                c.decor.remove(i);
            } else {
                i += 1;
            }
        }
        self.caps.insert(h, c);
    }

    /// нажатие не зимой; true — нажали «по природе», дальше не пропускаем
    pub fn season_mouse_down(&mut self, x: i32, y: i32) -> bool {
        let s = self.s;
        let (fx, fy) = (x as f32, y as f32);
        let Some((h, j)) = cap_at(self, fx) else { return false };
        let Some(c) = self.caps.get(&h) else { return false };
        let edge = c.edge_y(j);
        let surf = edge - c.d[j as usize];
        if self.season == SEA_AUTUMN {
            if !leaves_near(c, j, s) || fy < surf - 10.0 * s || fy > edge + 2.0 * s {
                return false;
            }
            self.kick_leaves(h, j, 1.0);
            self.nature.raking = true;
            self.nature.rake_prev = (x, y);
            return true;
        }
        // весна/лето: цветок или трава
        let hit = c.flowers.iter().position(|f| {
            let fj = (f.rx / CW as f32) as i32;
            if fj < 0 || fj >= c.n() {
                return false;
            }
            let fy0 = c.edge_y(fj) - c.d[fj as usize] - 3.5 * s * f.grow;
            (c.r.l as f32 + f.rx - fx).abs() < 6.0 * s && (fy0 - fy).abs() < 7.0 * s
        });
        if let Some(i) = hit {
            self.pop_flower(h, i);
            return true;
        }
        if c.d[j as usize] < 2.0 * s || fy < surf - 4.0 * s || fy > edge + 2.0 * s {
            return false;
        }
        self.rustle_grass(h, j);
        true
    }

    pub fn update_nature(&mut self, dt: f32, w: &World) {
        let s = self.s;
        let pt = w.cursor;
        if !self.set.interact || self.season == SEA_WINTER {
            self.nature.raking = false;
            self.nature.brush_prev = None;
            return;
        }
        // «грабли»: кнопка зажата — ведёшь по листве
        if self.nature.raking {
            let pr = self.nature.rake_prev;
            if ((pt.0 - pr.0) as f32).abs() >= 6.0 * s || ((pt.1 - pr.1) as f32).abs() >= 6.0 * s {
                self.nature.rake_prev = pt;
                if let Some((h, j)) = cap_at(self, pt.0 as f32)
                    && let Some(c) = self.caps.get(&h)
                {
                    let edge = c.edge_y(j);
                    let fy = pt.1 as f32;
                    if leaves_near(c, j, s) && fy > edge - c.d[j as usize] - 10.0 * s && fy < edge + 3.0 * s {
                        self.kick_leaves(h, j, 0.6);
                    }
                }
            }
        }
        // осенью быстрый взмах мышью над листвой стряхивает её — без нажатия
        let pr = self.nature.brush_prev.replace(pt);
        let Some(pr) = pr else { return };
        if self.nature.raking || self.season != SEA_AUTUMN || dt <= 0.0 {
            return;
        }
        let (dx, dy) = ((pt.0 - pr.0) as f32, (pt.1 - pr.1) as f32);
        let dist = (dx * dx + dy * dy).sqrt();
        if dist / dt < 650.0 * s {
            return; // медленное движение листья не трогает
        }
        let power = (0.4 + dist / dt / (4000.0 * s)).min(1.0);
        let steps = ((dist / (6.0 * s)) as i32).max(1);
        let mut skip_until = -1.0;
        for i in 0..=steps {
            let k = i as f32 / steps as f32;
            if k < skip_until {
                continue;
            }
            let (x, y) = (pr.0 as f32 + dx * k, pr.1 as f32 + dy * k);
            let Some((h, j)) = cap_at(self, x) else { continue };
            let Some(c) = self.caps.get(&h) else { continue };
            let edge = c.edge_y(j);
            if leaves_near(c, j, s) && y > edge - c.d[j as usize] - 12.0 * s && y < edge + 4.0 * s {
                self.kick_leaves(h, j, power);
                skip_until = k + (14.0 * s) / dist.max(1.0);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::caps::{Flower, Rect, SEA_SPRING, Wi};

    fn eng(season: i32) -> Engine {
        let set = crate::FxSettings { interact: true, ..Default::default() };
        let mut e = Engine::new(1.0, 8.0, set, 7);
        e.season = season;
        let r = Rect { l: 0, t: 100, r: 400, b: 300 };
        let mut c = Cap { r, ..Default::default() };
        let n = (400 / CW) as usize;
        c.d = vec![6.0; n];
        c.vis = vec![1; n];
        c.compute_base();
        c.flowers.push(Flower { rx: 200.0, grow: 1.0, kind: 0, col: 3 });
        e.caps.insert(1, c);
        e.wins.push(Wi { h: 1, r, ..Default::default() });
        e
    }

    #[test]
    fn autumn_click_kicks_leaves_and_rakes() {
        let mut e = eng(SEA_AUTUMN);
        let y = e.caps[&1].edge_y(10) as i32 - 3;
        assert!(e.mouse_down(10 * CW + 2, y));
        assert!(e.nature.raking);
        assert!(e.parts.iter().any(|p| p.kind == T_LEAF));
        assert!(e.caps[&1].d[10] < 1.0);
        assert!(e.mouse_up(10 * CW + 2, y));
        assert!(!e.nature.raking);
        // мимо листвы — клик проходит дальше
        assert!(!e.mouse_down(10, 20));
    }

    #[test]
    fn spring_click_pops_flower() {
        let mut e = eng(SEA_SPRING);
        let y = (e.caps[&1].edge_y(200 / CW) - 6.0 - 3.5) as i32;
        assert!(e.mouse_down(200, y));
        assert!(e.caps[&1].flowers.is_empty());
        assert_eq!(e.parts.iter().filter(|p| p.kind == T_PETAL).count(), 10);
    }
}
