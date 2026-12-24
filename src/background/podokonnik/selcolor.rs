//! Подоконник 6.1.4: свой «цвет выделения» вместо голубого Windows (просили в группе).
//!
//! Это системные цвета Windows: `Hilight` — выделенное (текст в обычных окнах, рамка выделения мышью на рабочем
//! столе и в Проводнике), `HotTrackingColor` — заливка этой рамки. Пишем их в `HKCU\Control Panel\Colors`
//! (сохраняются после перезагрузки) и сразу применяем через `SetSysColors` (без выхода из Windows; окна, которые
//! уже нарисованы, перерисуются при следующем обновлении, Проводник — после его перезапуска или входа).
//!
//! Что было до нас — один раз запоминаем в `HKCU\Software\Podokonnik\SelColor` и возвращаем по «Как в Windows»
//! и при удалении программы (`seelen-ui.exe --pk-restore-colors` из установщика).

use winreg::RegKey;
use winreg::enums::{HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE};

use crate::error::Result;

const COLORS_KEY: &str = r"Control Panel\Colors";
const BACKUP_KEY: &str = r"Software\Podokonnik\SelColor";
/// так у Windows 10 и 11 «из коробки» — если вдруг значения не было
const WIN_HILIGHT: &str = "0 120 215";
const WIN_HOT: &str = "0 102 204";

/// «#rrggbb» → (r, g, b)
pub fn parse_hex(s: &str) -> Option<(u8, u8, u8)> {
    let h = s.trim().strip_prefix('#')?;
    if h.len() != 6 || !h.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let v = u32::from_str_radix(h, 16).ok()?;
    Some(((v >> 16) as u8, (v >> 8) as u8, v as u8))
}

/// как Windows пишет цвет в реестре: «R G B»
pub fn reg_rgb((r, g, b): (u8, u8, u8)) -> String {
    format!("{r} {g} {b}")
}

/// «R G B» из реестра → (r, g, b)
pub fn parse_reg(s: &str) -> Option<(u8, u8, u8)> {
    let v: Vec<u8> = s.split_whitespace().filter_map(|x| x.parse().ok()).collect();
    (v.len() == 3).then(|| (v[0], v[1], v[2]))
}

/// заливка рамки выделения — чуть темнее самого цвета (у Windows так же: 0 120 215 и 0 102 204)
pub fn hot_of((r, g, b): (u8, u8, u8)) -> (u8, u8, u8) {
    let k = |c: u8| (c as f32 * 0.88).round() as u8;
    (k(r), k(g), k(b))
}

/// поставить свой цвет («#rrggbb»); пусто — вернуть как было
pub fn apply(hex: &str) -> Result<()> {
    let Some(c) = parse_hex(hex) else {
        return restore();
    };
    let hk = RegKey::predef(HKEY_CURRENT_USER);
    let colors = hk.open_subkey_with_flags(COLORS_KEY, KEY_READ | KEY_SET_VALUE)?;
    // запомнить, как было у Windows, — только в первый раз (иначе запомним свой же цвет)
    let (backup, _) = hk.create_subkey(BACKUP_KEY)?;
    if backup.get_value::<String, _>("Hilight").is_err() {
        let old_hl: String = colors.get_value("Hilight").unwrap_or_else(|_| WIN_HILIGHT.into());
        let old_hot: String = colors.get_value("HotTrackingColor").unwrap_or_else(|_| WIN_HOT.into());
        backup.set_value("Hilight", &old_hl)?;
        backup.set_value("HotTrackingColor", &old_hot)?;
    }
    let hot = hot_of(c);
    colors.set_value("Hilight", &reg_rgb(c))?;
    colors.set_value("HotTrackingColor", &reg_rgb(hot))?;
    set_sys_colors(c, hot);
    log::info!("Подоконник: цвет выделения {hex}");
    Ok(())
}

/// вернуть цвета Windows, что были до нас (если мы их меняли)
pub fn restore() -> Result<()> {
    let hk = RegKey::predef(HKEY_CURRENT_USER);
    let Ok(backup) = hk.open_subkey(BACKUP_KEY) else {
        return Ok(()); // ничего не меняли
    };
    let hl: String = backup.get_value("Hilight").unwrap_or_else(|_| WIN_HILIGHT.into());
    let hot: String = backup.get_value("HotTrackingColor").unwrap_or_else(|_| WIN_HOT.into());
    let colors = hk.open_subkey_with_flags(COLORS_KEY, KEY_READ | KEY_SET_VALUE)?;
    colors.set_value("Hilight", &hl)?;
    colors.set_value("HotTrackingColor", &hot)?;
    if let (Some(a), Some(b)) = (parse_reg(&hl), parse_reg(&hot)) {
        set_sys_colors(a, b);
    }
    let _ = hk.delete_subkey_all(BACKUP_KEY);
    log::info!("Подоконник: цвет выделения — как в Windows");
    Ok(())
}

/// при удалении программы: `seelen-ui.exe --pk-restore-colors`
pub fn restore_main() -> Option<std::process::ExitCode> {
    if std::env::args().nth(1).as_deref() != Some("--pk-restore-colors") {
        return None;
    }
    let _ = restore();
    // 6.1.4: и панель задач с «Пуском» в стиле Подоконника 5 — снова обычные
    super::xstyle::restore();
    // и стекло Проводника: раньше оно оставалось в Windows и после удаления программы
    super::ebm::unregister();
    // и ярлыки, спрятанные в папки-виджеты, — снова на рабочий стол
    super::desk_files::restore_all();
    Some(std::process::ExitCode::from(0))
}

/// сразу для всех окон (WM_SYSCOLORCHANGE разошлёт сама Windows)
fn set_sys_colors(hl: (u8, u8, u8), hot: (u8, u8, u8)) {
    use windows::Win32::Foundation::COLORREF;
    use windows::Win32::Graphics::Gdi::{COLOR_HIGHLIGHT, COLOR_HOTLIGHT, SetSysColors};
    let cref = |(r, g, b): (u8, u8, u8)| COLORREF(r as u32 | (g as u32) << 8 | (b as u32) << 16);
    let idx = [COLOR_HIGHLIGHT.0, COLOR_HOTLIGHT.0];
    let vals = [cref(hl), cref(hot)];
    if let Err(e) = unsafe { SetSysColors(2, idx.as_ptr(), vals.as_ptr()) } {
        log::warn!("Подоконник: SetSysColors: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors() {
        assert_eq!(parse_hex("#ff8800"), Some((255, 136, 0)));
        assert_eq!(parse_hex("ff8800"), None);
        assert_eq!(parse_hex("#ff88"), None);
        assert_eq!(parse_hex(""), None);
        assert_eq!(reg_rgb((0, 120, 215)), "0 120 215");
        assert_eq!(parse_reg("0 120 215"), Some((0, 120, 215)));
        assert_eq!(parse_reg("0 120"), None);
        assert_eq!(hot_of((0, 120, 215)), (0, 106, 189));
    }
}
