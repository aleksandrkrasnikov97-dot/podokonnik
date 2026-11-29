//! Переходник с Подоконника 5.x на 6.x.
//!
//! Подоконник 5.x обновляется так: скачивает новый «Подоконник.exe», кладёт его на место старого
//! (старый становится «Подоконник.exe.old») и запускает с `--updated`. Вместо нового exe 5.x мы отдаём
//! этот переходник. Он:
//! 1. закрывает работающий 5.x;
//! 2. ставит 6.x из встроенного установщика (тихо, один запрос прав администратора) и запускает его;
//! 3. убирает 5.x из автозапуска, списка программ и меню «Пуск» (данные и настройки 5.x не трогает —
//!    6.x переносит настройки сам при первом запуске);
//! 4. остаётся в папке 5.x как «Подоконник.exe»: старые ярлыки и закреплённые значки открывают 6.x.
//!
//! Если поставить не вышло (отказ в правах, ошибка) — возвращает 5.x на место и запускает его.

#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(windows)]
mod win;

/// что делать при запуске
#[derive(Debug, PartialEq, Eq)]
pub enum Plan {
    /// 6.x уже стоит — просто открыть его
    Launch,
    /// поставить 6.x
    Install,
    /// установщика внутри нет (сборка без него) и 6.x не стоит
    Broken,
}

pub fn plan(installed: bool, has_setup: bool) -> Plan {
    match (installed, has_setup) {
        (true, _) => Plan::Launch,
        (false, true) => Plan::Install,
        (false, false) => Plan::Broken,
    }
}

/// путь к exe из значения DisplayIcon: `"C:\...\seelen-ui.exe"` или `C:\...\seelen-ui.exe,0`
pub fn exe_from_display_icon(v: &str) -> Option<String> {
    let v = v.trim();
    let v = if let Some(rest) = v.strip_prefix('"') { rest.split('"').next().unwrap_or("") } else { v.split(',').next().unwrap_or("") };
    let v = v.trim();
    if v.to_ascii_lowercase().ends_with(".exe") { Some(v.to_string()) } else { None }
}

pub const SETUP: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/setup.bin"));

fn main() {
    #[cfg(windows)]
    win::run();
    #[cfg(not(windows))]
    eprintln!("Переходник Подоконника работает только в Windows");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plans() {
        assert_eq!(plan(true, false), Plan::Launch);
        assert_eq!(plan(true, true), Plan::Launch);
        assert_eq!(plan(false, true), Plan::Install);
        assert_eq!(plan(false, false), Plan::Broken);
    }

    #[test]
    fn display_icon() {
        assert_eq!(
            exe_from_display_icon(r#""C:\Program Files\Podokonnik\Подоконник\seelen-ui.exe""#).as_deref(),
            Some(r"C:\Program Files\Podokonnik\Подоконник\seelen-ui.exe")
        );
        assert_eq!(exe_from_display_icon(r"C:\a\b.exe,0").as_deref(), Some(r"C:\a\b.exe"));
        assert_eq!(exe_from_display_icon(""), None);
    }
}
