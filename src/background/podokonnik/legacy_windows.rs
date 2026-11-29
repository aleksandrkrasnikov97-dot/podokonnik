//! Настройки Подоконника 5.x лежат в реестре: `HKCU\Software\Sugrob` (числа DWORD).

use seelen_core::state::PodokonnikFxSettings;
use winreg::{RegKey, enums::HKEY_CURRENT_USER};

const LEGACY_KEY: &str = r"Software\Sugrob";

pub fn import_fx_settings() -> Option<PodokonnikFxSettings> {
    let key = RegKey::predef(HKEY_CURRENT_USER).open_subkey(LEGACY_KEY).ok()?;
    let get = |name: &str, def: u32| -> u32 { key.get_value::<u32, _>(name).unwrap_or(def) };
    let old = get("Intensity", 1);
    let intensity = get("IntensityPct", match old {
        0 => 25,
        2 => 90,
        _ => 50,
    });
    // «Город|широта|долгота»
    let city = key.get_value::<String, _>("WeatherCity").ok().and_then(|s| {
        let mut it = s.split('|');
        let name = it.next()?.trim().to_string();
        let lat: f64 = it.next()?.trim().parse().ok()?;
        let lon: f64 = it.next()?.trim().parse().ok()?;
        (!name.is_empty()).then_some((name, lat, lon))
    });
    let fps = match get("Fps", 0) {
        0 => 60,
        f => f.clamp(15, 144),
    };
    Some(PodokonnikFxSettings {
        enabled: get("Snow", 1) != 0,
        intensity: intensity.min(100) as i32,
        wind: get("WindPct", 50).min(100) as i32,
        season_mode: get("SeasonMode", 4).min(4) as i32,
        rain_mode: get("RainMode", 1).min(2) as i32,
        critters: get("Critters", 0) != 0,
        fireflies: get("Fireflies", 0).min(2) as i32,
        caps_windows: get("Caps", 0) != 0,
        caps_taskbar: get("CapsTaskbar", 0) != 0,
        hide_fullscreen: get("HideFullscreen", 1) != 0,
        hide_maximized: get("HideMaximized", 0) != 0,
        bg_only: get("BgOnly", 0) != 0,
        fps: fps as i32,
        cursor_trail: get("CursorTrail", 0).min(4) as i32,
        cursor_px: 32,
        interact: get("Interact", 0) != 0,
        snowmen: get("Snowmen", 1) != 0,
        dozer: get("Dozer", 0) != 0,
        dozer_every: get("DozerEvery", 0).min(3600) as i32,
        holiday_mode: get("Holiday", 0).min(10) as i32,
        countdown: get("Countdown", 0) != 0,
        cust_day: get("CustDay", 0).min(31) as i32,
        cust_mon: get("CustMon", 0).min(12) as i32,
        cust_fx: get("CustFx", 0).min(3) as i32,
        cust_text: key.get_value::<String, _>("CustText").unwrap_or_default(),
        garland: get("Garland", 1).min(2) as i32,
        garland_where: (get("GarlandWhere", 0) != 0) as i32,
        garland_mode: get("GarlandMode", 0).min(5) as i32,
        garland_color: get("GarlandColor", 0).min(6) as i32,
        garland_bulb: get("GarlandBulb", 0).min(3) as i32,
        ny_big: get("NyBig", 1) != 0,
        ny_dress: get("NyDress", 1) != 0,
        pet: get("Pet", 0) != 0,
        pet_cfg: pet_cfg(
            key.get_value::<String, _>("PetCfg").ok().as_deref(),
            get("Pet", 0),
            get("PetCoat", 0),
            key.get_value::<String, _>("PetName").unwrap_or_default(),
        ),
        pet_house: get("PetHouse", 0).min(6) as i32,
        pet_house_side: (get("PetHouseSide", 0) != 0) as i32,
        hotkeys: get("Hotkeys", 1) != 0,
        weather_on: get("WeatherOn", 0) != 0 && city.is_some(),
        weather_city: city.as_ref().map(|c| c.0.clone()).unwrap_or_default(),
        weather_lat: city.as_ref().map(|c| c.1).unwrap_or_default(),
        weather_lon: city.as_ref().map(|c| c.2).unwrap_or_default(),
        light: get("Light", 0) != 0,
        battery: get("Battery", 0).min(2) as i32,
        ..Default::default()
    })
}

/// питомец 5.x: строка «1|вид|тело|…|цвета» или старые настройки (кот с окрасом или снегирь)
fn pet_cfg(cfg: Option<&str>, mode: u32, coat: u32, name: String) -> seelen_core::state::PodokonnikPetCfg {
    use seelen_core::state::PodokonnikPetCfg;
    let mut g = PodokonnikPetCfg { name: name.chars().take(60).collect(), ..Default::default() };
    if let Some(s) = cfg {
        let f: Vec<&str> = s.split('|').collect();
        if f.len() == 15 && f[0] == "1" {
            let n = |i: usize, a: i32, b: i32| f[i].parse::<i32>().unwrap_or(a).clamp(a, b);
            let c = |i: usize| u32::from_str_radix(f[i], 16).unwrap_or(0) & 0xFF_FFFF;
            g.kind = n(1, 0, 1);
            g.body = n(2, 0, 3);
            g.face = n(3, 0, 3);
            g.ears = n(4, 0, 4);
            g.tail = n(5, 0, 4);
            g.eyes = n(6, 0, 3);
            g.pattern = n(7, 0, 4);
            g.acc = n(8, 0, 5);
            g.mood = n(9, 0, 2);
            g.size = n(10, 60, 160);
            g.c1 = c(11);
            g.c2 = c(12);
            g.c3 = c(13);
            g.c4 = c(14);
            return g;
        }
    }
    if mode == 2 {
        g.kind = 1;
        g.c1 = 0x696E80;
        g.c2 = 0xE4523A;
        g.c3 = 0x1E1E24;
        return g;
    }
    const COATS: [u32; 4] = [0xE88E3E, 0x9698A2, 0x302E34, 0xF4F2EE];
    const DARK: [u32; 4] = [0xC46224, 0x70727E, 0x1E1C22, 0xD6D2CC];
    let coat = (coat & 3) as usize;
    g.c1 = COATS[coat];
    g.c2 = DARK[coat];
    g.pattern = if coat == 0 { 1 } else { 0 };
    if coat == 2 {
        g.c3 = 0x8CDC5A;
    }
    g
}
