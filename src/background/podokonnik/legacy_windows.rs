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
    })
}
