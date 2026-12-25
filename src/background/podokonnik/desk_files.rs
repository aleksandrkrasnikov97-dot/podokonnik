//! Подоконник 6.1.4: ярлык, который положили в папку-виджет, с рабочего стола исчезает — как на телефоне.
//! Файлы не удаляем и не переносим: ярлык остаётся на своём месте, ему только ставится пометка «скрытый». Поэтому
//! вернуть всё можно в любой момент, а при удалении программы это делает установщик (selcolor::restore_main).
//! Что спрятали мы, записано в `podokonnik/desk-hidden.json` — чужие скрытые файлы не трогаем.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use windows::Win32::Storage::FileSystem::{
    FILE_ATTRIBUTE_HIDDEN, FILE_FLAGS_AND_ATTRIBUTES, GetFileAttributesW, INVALID_FILE_ATTRIBUTES, SetFileAttributesW,
};
use windows::Win32::UI::Shell::{FOLDERID_Desktop, FOLDERID_PublicDesktop};
use windows::core::HSTRING;

use super::desk_sort::Shortcut;
use super::icons_win as win;
use crate::utils::constants::SEELEN_COMMON;
use crate::utils::lock_free::TracedMutex;
use crate::windows_api::WindowsApi;

static HIDDEN: LazyLock<TracedMutex<BTreeSet<String>>> = LazyLock::new(|| {
    let saved = std::fs::read_to_string(record()).ok().and_then(|t| serde_json::from_str(&t).ok());
    TracedMutex::new(saved.unwrap_or_default())
});

/// Прячем и возвращаем по очереди: из двух списков, изменённых одновременно, один потерялся бы, и ярлык остался бы
/// скрытым навсегда
static ONE: LazyLock<TracedMutex<()>> = LazyLock::new(|| TracedMutex::new(()));

fn record() -> PathBuf {
    SEELEN_COMMON.app_data_dir().join("podokonnik").join("desk-hidden.json")
}

fn save(list: &BTreeSet<String>) {
    use crate::error::ResultLogExt;
    if let Ok(text) = serde_json::to_string_pretty(list) {
        crate::utils::atomic_write_file(&record(), text.as_bytes()).log_error();
    }
}

fn attributes(path: &str) -> Option<u32> {
    let a = unsafe { GetFileAttributesW(&HSTRING::from(path)) };
    (a != INVALID_FILE_ATTRIBUTES).then_some(a)
}

fn set_hidden(path: &str, on: bool) -> bool {
    let Some(a) = attributes(path) else { return false };
    let want = if on { a | FILE_ATTRIBUTE_HIDDEN.0 } else { a & !FILE_ATTRIBUTE_HIDDEN.0 };
    if want == a {
        return true;
    }
    let ok = unsafe { SetFileAttributesW(&HSTRING::from(path), FILE_FLAGS_AND_ATTRIBUTES(want)) }.is_ok();
    if ok {
        win::notify_item(path);
    }
    ok
}

/// папки рабочего стола: своя и общая для всех пользователей
fn desktops() -> Vec<PathBuf> {
    [win::known_folder(&FOLDERID_Desktop), win::known_folder(&FOLDERID_PublicDesktop)]
        .into_iter()
        .filter(|d| !d.is_empty())
        .map(PathBuf::from)
        .collect()
}

fn refresh() {
    for d in desktops() {
        win::notify_dir(&d.to_string_lossy());
    }
}

fn is_shortcut(path: &Path) -> bool {
    path.extension().is_some_and(|e| matches!(e.to_string_lossy().to_lowercase().as_str(), "lnk" | "url" | "appref-ms"))
}

/// лежит прямо на рабочем столе
fn on_desktop(path: &Path) -> bool {
    let Some(dir) = path.parent().map(|d| d.to_string_lossy().to_lowercase()) else { return false };
    desktops().iter().any(|d| d.to_string_lossy().to_lowercase() == dir)
}

/// Убрать ярлыки с рабочего стола. Отдаёт, сколько осталось на виду: общие для всех пользователей ярлыки без прав
/// администратора не спрятать
pub fn hide(paths: &[String]) -> usize {
    let _one = ONE.lock();
    let mut list = HIDDEN.lock().clone();
    let mut stayed = 0;
    for p in paths {
        let path = Path::new(p);
        // сами файлы и документы не прячем никогда — только ярлыки
        if !is_shortcut(path) || !on_desktop(path) || attributes(p).is_none_or(|a| a & FILE_ATTRIBUTE_HIDDEN.0 != 0) {
            continue;
        }
        // сначала запись, потом пометка: если программу закроют посередине, ярлык не потеряется
        list.insert(p.clone());
        save(&list);
        if !set_hidden(p, true) {
            list.remove(p);
            stayed += 1;
        }
    }
    save(&list);
    *HIDDEN.lock() = list;
    refresh();
    stayed
}

/// вернуть ярлыки на рабочий стол
pub fn show(paths: &[String]) {
    let _one = ONE.lock();
    let mut list = HIDDEN.lock().clone();
    let mut changed = false;
    for p in paths {
        // файла уже нет (программу удалили) — запись больше не нужна
        if list.contains(p) && (set_hidden(p, false) || attributes(p).is_none()) {
            list.remove(p);
            changed = true;
        }
    }
    if changed {
        save(&list);
        *HIDDEN.lock() = list;
        refresh();
    }
}

/// При удалении программы: всё спрятанное — снова на стол. Запись оставляем: если это обновление, программа при
/// запуске спрячет их обратно (`reapply`)
pub fn restore_all() {
    for p in HIDDEN.lock().iter() {
        set_hidden(p, false);
    }
    refresh();
}

/// спрятанные ярлыки снова видны (программа обновилась и создала ярлык заново) — убрать
pub fn reapply() {
    let _one = ONE.lock();
    let list = HIDDEN.lock().clone();
    let mut any = false;
    for p in &list {
        if attributes(p).is_some_and(|a| a & FILE_ATTRIBUTE_HIDDEN.0 == 0) {
            any |= set_hidden(p, true);
        }
    }
    if any {
        refresh();
    }
}

/// Ярлыки программ, которые сейчас видны на рабочем столе. Папки, документы и ярлыки на них не берём
pub fn visible_shortcuts() -> Vec<Shortcut> {
    let mut out = Vec::new();
    for dir in desktops() {
        let Ok(files) = std::fs::read_dir(&dir) else { continue };
        for path in files.flatten().map(|f| f.path()) {
            let text = path.to_string_lossy().into_owned();
            if !is_shortcut(&path) || attributes(&text).is_none_or(|a| a & FILE_ATTRIBUTE_HIDDEN.0 != 0) {
                continue;
            }
            if let Some(s) = describe(&path) {
                out.push(s);
            }
        }
    }
    out
}

/// имя и цель ярлыка; None — он ведёт не на программу
fn describe(path: &Path) -> Option<Shortcut> {
    let ext = path.extension()?.to_string_lossy().to_lowercase();
    let target = match ext.as_str() {
        "url" => {
            let bytes = std::fs::read(path).ok()?;
            let text = String::from_utf8_lossy(&bytes);
            text.lines().find_map(|l| l.trim().strip_prefix("URL=").map(str::to_string)).unwrap_or_default()
        }
        "lnk" => {
            let (program, _, _) = WindowsApi::resolve_lnk_target(path).ok()?;
            let kind = program.extension().map(|e| e.to_string_lossy().to_lowercase());
            match kind.as_deref() {
                Some("exe" | "bat" | "cmd" | "msc" | "appref-ms" | "com") => {}
                // приложения Microsoft Store: у ярлыка нет файла
                None if program.as_os_str().is_empty() => {}
                _ => return None,
            }
            program.to_string_lossy().into_owned()
        }
        _ => String::new(),
    };
    Some(Shortcut { path: path.to_string_lossy().into_owned(), name: name_of(path), target })
}

pub fn name_of(path: &Path) -> String {
    let name = path.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    // «Steam — ярлык», «Steam - Shortcut»: Windows дописывает это сама
    for tail in [" — ярлык", " - Ярлык", " - ярлык", " - Shortcut", " – ярлык"] {
        if let Some(short) = name.strip_suffix(tail) {
            return short.to_string();
        }
    }
    name
}
