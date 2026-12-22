//! Курсоры мыши, как в Подоконнике 5.x: 60 открытых наборов из проекта Cursors (github.com/rohzzn/cursors),
//! курсор по сезону и размер указателя. Выбранный набор скачиваем в `%LOCALAPPDATA%\Sugrob\cursors\<id>` и
//! прописываем в `HKCU\Control Panel\Cursors`, как «Параметры мыши» Windows.
//!
//! Прежние курсоры пользователя запоминаем в `HKCU\Software\Sugrob` (`CursorBackup`, `CursorApplied`) — там же и
//! в том же виде, что 5.x: при удалении программы их возвращает помощник `podokonnik-restore.exe --restore-cursors`.

use std::path::PathBuf;
use std::sync::LazyLock;
use std::time::Duration;

use seelen_core::state::{PodokonnikCursorSettings, PodokonnikCursorState};
use winreg::RegKey;
use winreg::enums::{HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE};

use crate::error::{Result, ResultLogExt};
use crate::utils::constants::SEELEN_COMMON;
use crate::utils::lock_free::TracedMutex;

const CATALOG: &str = include_str!("cursors.txt");
const ROLES: [&str; 17] = [
    "Arrow", "Help", "AppStarting", "Wait", "Crosshair", "IBeam", "NWPen", "No", "SizeNS", "SizeWE", "SizeNWSE",
    "SizeNESW", "SizeAll", "UpArrow", "Hand", "Pin", "Person",
];
/// зима, весна, лето, осень
const SEASON_PACKS: [&str; 4] = ["bibata-modern-ice", "bibata-pink", "bibata-rainbow-modern", "bibata-modern-amber"];
const CURSORS_KEY: &str = r"Control Panel\Cursors";
const LEGACY_KEY: &str = r"Software\Sugrob";
const SITE: &str = "https://aleksandrkrasnikov97-dot.github.io/podokonnik/cur";

static SETTINGS: LazyLock<TracedMutex<PodokonnikCursorSettings>> = LazyLock::new(|| TracedMutex::new(load()));
static LOADING: LazyLock<TracedMutex<String>> = LazyLock::new(|| TracedMutex::new(String::new()));
static BUSY: LazyLock<tokio::sync::Mutex<()>> = LazyLock::new(|| tokio::sync::Mutex::new(()));

struct Pack {
    id: String,
    name: String,
    author: String,
    license: String,
    url: String,
    files: Vec<(String, String, u64)>,
}

static PACKS: LazyLock<(String, Vec<Pack>)> = LazyLock::new(parse_catalog);

pub fn state() -> PodokonnikCursorState {
    PodokonnikCursorState {
        settings: SETTINGS.lock().clone(),
        applied: legacy_get("CursorApplied").unwrap_or_default(),
        loading: LOADING.lock().clone(),
        size: size_get(),
    }
}

pub async fn set(s: PodokonnikCursorSettings) -> Result<()> {
    super::shake::set(s.shake);
    save(&s)?;
    *SETTINGS.lock() = s;
    sync().await
}

/// при запуске и потом раз в 10 минут — курсор по сезону меняется сам
pub fn start() {
    super::shake::set(SETTINGS.lock().shake);
    tauri::async_runtime::spawn(async {
        tokio::time::sleep(Duration::from_secs(5)).await;
        loop {
            sync().await.log_error();
            tokio::time::sleep(Duration::from_secs(600)).await;
        }
    });
}

/// какой набор должен стоять: по сезону или выбранный
fn wanted() -> String {
    let s = SETTINGS.lock().clone();
    if s.season {
        let mode = super::fx_settings().season_mode;
        let sea = if (0..4).contains(&mode) { mode } else { super::calendar_season() };
        return SEASON_PACKS[(sea & 3) as usize].to_string();
    }
    s.pack
}

/// привести курсор Windows к выбранному
pub async fn sync() -> Result<()> {
    let _guard = BUSY.lock().await;
    let want = wanted();
    let applied = legacy_get("CursorApplied").unwrap_or_default();
    // набор сообщества с rw-designer.com
    if let Some(slug) = want.strip_prefix("web-")
        && super::cursors_web::slug_ok(slug)
    {
        if super::cursors_web::manifest(&pack_dir(&want)).is_none() {
            let name = SETTINGS.lock().pack_name.clone();
            *LOADING.lock() = want.clone();
            let r = super::cursors_web::download(slug, if name.is_empty() { slug } else { &name }, &pack_dir(&want)).await;
            LOADING.lock().clear();
            r?;
        }
        if want != applied || !still_ours() {
            apply(&want)?;
        }
        return Ok(());
    }
    if want.is_empty() || pack(&want).is_none() {
        if !applied.is_empty() {
            restore()?;
        }
        return Ok(());
    }
    if !ready(&want) {
        *LOADING.lock() = want.clone();
        let r = download(&want).await;
        LOADING.lock().clear();
        r?;
    }
    if want != applied || !still_ours() {
        apply(&want)?;
    }
    Ok(())
}

fn parse_catalog() -> (String, Vec<Pack>) {
    let mut sha = String::new();
    let mut packs: Vec<Pack> = Vec::new();
    for line in CATALOG.lines() {
        let f: Vec<&str> = line.split('\t').collect();
        match f.first().copied() {
            Some("sha") if f.len() >= 2 => sha = f[1].to_string(),
            Some("pack") if f.len() >= 6 => packs.push(Pack {
                id: f[1].into(),
                name: f[2].into(),
                author: f[3].into(),
                license: f[4].into(),
                url: f[5].into(),
                files: Vec::new(),
            }),
            Some("file") if f.len() >= 4 => {
                if let Some(p) = packs.last_mut() {
                    p.files.push((f[1].into(), f[2].into(), f[3].trim().parse().unwrap_or(0)));
                }
            }
            _ => {}
        }
    }
    (sha, packs)
}

fn pack(id: &str) -> Option<&'static Pack> {
    PACKS.1.iter().find(|p| p.id == id)
}

/// папка данных 5.x: курсоры лежат там же, где их ищет помощник удаления
fn data_dir() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("Sugrob")
}

fn pack_dir(id: &str) -> PathBuf {
    data_dir().join("cursors").join(id)
}

fn ready(id: &str) -> bool {
    let Some(p) = pack(id) else { return false };
    !p.files.is_empty()
        && p.files
            .iter()
            .all(|(_, file, size)| std::fs::metadata(pack_dir(id).join(file)).is_ok_and(|m| m.len() == *size))
}

async fn download(id: &str) -> Result<()> {
    let p = pack(id).ok_or("unknown cursor pack")?;
    let dir = pack_dir(id);
    tokio::fs::create_dir_all(&dir).await?;
    let client = reqwest::Client::builder()
        .user_agent("Podokonnik/6 (https://aleksandrkrasnikov97-dot.github.io/podokonnik/)")
        .timeout(Duration::from_secs(60))
        .build()?;
    let sha = &PACKS.0;
    for (_, file, size) in &p.files {
        let dst = dir.join(file);
        if std::fs::metadata(&dst).is_ok_and(|m| m.len() == *size) {
            continue;
        }
        // несколько зеркал: копия на нашем сайте, GitHub, jsDelivr
        let mirrors = [
            format!("{SITE}/{id}/{file}"),
            format!("https://raw.githubusercontent.com/rohzzn/cursors/{sha}/packs/{id}/{file}"),
            format!("https://cdn.jsdelivr.net/gh/rohzzn/cursors@{sha}/packs/{id}/{file}"),
        ];
        let mut got = None;
        for url in &mirrors {
            match client.get(url).send().await.and_then(|r| r.error_for_status()) {
                Ok(r) => match r.bytes().await {
                    Ok(b) if b.len() as u64 == *size => {
                        got = Some(b);
                        break;
                    }
                    _ => log::warn!("курсоры: {url} — не тот размер"),
                },
                Err(e) => log::warn!("курсоры: {url} — {e}"),
            }
        }
        let bytes = got.ok_or("couldn't download the cursors")?;
        tokio::fs::write(&dst, &bytes).await?;
    }
    let about = format!(
        "Набор курсоров «{}»\r\nАвтор: {}\r\nЛицензия: {}\r\nИсходник: {}\r\n\r\nВзят из проекта Cursors (Rohan, MIT): \
         https://github.com/rohzzn/cursors\r\nТексты лицензий: https://github.com/rohzzn/cursors/tree/main/packs/LICENSES\r\n",
        p.name, p.author, p.license, p.url
    );
    tokio::fs::write(dir.join("Авторы и лицензия.txt"), about).await?;
    Ok(())
}

fn cursors_key() -> Result<RegKey> {
    Ok(RegKey::predef(HKEY_CURRENT_USER).create_subkey(CURSORS_KEY)?.0)
}

fn legacy_get(name: &str) -> Option<String> {
    RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(LEGACY_KEY)
        .ok()?
        .get_value::<String, _>(name)
        .ok()
}

fn legacy_set(name: &str, v: &str) -> Result<()> {
    let (k, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(LEGACY_KEY)?;
    k.set_value(name, &v.to_string())?;
    Ok(())
}

/// стрелка ещё из нашей папки — значит пользователь сам курсоры не менял
fn still_ours() -> bool {
    let arrow: String = cursors_key().ok().and_then(|k| k.get_value("Arrow").ok()).unwrap_or_default();
    let ours = data_dir().join("cursors").to_string_lossy().to_lowercase();
    arrow.to_lowercase().starts_with(&ours)
}

/// запоминаем курсоры пользователя один раз — до первой замены (формат 5.x: `v1\n=схема\nРоль=путь…`)
fn backup(k: &RegKey) -> Result<()> {
    if legacy_get("CursorBackup").is_some_and(|b| !b.is_empty()) {
        return Ok(());
    }
    let get = |n: &str| k.get_value::<String, _>(n).unwrap_or_default();
    let mut b = format!("v1\n={}", get(""));
    for r in ROLES {
        b.push_str(&format!("\n{r}={}", get(r)));
    }
    legacy_set("CursorBackup", &b)
}

fn apply(id: &str) -> Result<()> {
    let dir = pack_dir(id);
    // (название, роль → файл): набор из подборки или набор сообщества (roles.txt)
    let (name, files): (String, Vec<(String, String)>) = match pack(id) {
        Some(p) => (p.name.clone(), p.files.iter().map(|(r, f, _)| (r.clone(), f.clone())).collect()),
        None => {
            let (name, roles) = super::cursors_web::manifest(&dir).ok_or("unknown cursor pack")?;
            (name, roles.into_iter().collect())
        }
    };
    let k = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey_with_flags(CURSORS_KEY, KEY_READ | KEY_SET_VALUE)
        .or_else(|_| cursors_key())?;
    backup(&k)?;
    for r in ROLES {
        // нет такого курсора в наборе — пусто, Windows возьмёт стандартный
        let v = files
            .iter()
            .find(|(role, _)| role == r)
            .map(|(_, f)| dir.join(f).to_string_lossy().to_string())
            .unwrap_or_default();
        k.set_value(r, &v)?;
    }
    k.set_value("", &format!("Подоконник — {name}"))?;
    reload();
    legacy_set("CursorApplied", id)?;
    log::info!("курсоры: набор {id}");
    Ok(())
}

/// вернуть курсоры, которые были до Подоконника
pub fn restore() -> Result<()> {
    let backup = legacy_get("CursorBackup").filter(|b| b.starts_with("v1"));
    let applied = legacy_get("CursorApplied").unwrap_or_default();
    if backup.is_none() && applied.is_empty() {
        return Ok(());
    }
    if still_ours() {
        let k = RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(CURSORS_KEY, KEY_READ | KEY_SET_VALUE)?;
        match &backup {
            Some(b) => {
                for line in b.lines().skip(1) {
                    if let Some((name, v)) = line.split_once('=') {
                        k.set_value(name, &v.to_string())?;
                    }
                }
            }
            None => {
                for r in ROLES {
                    k.set_value(r, &String::new())?;
                }
                k.set_value("", &String::new())?;
            }
        }
        reload();
    }
    legacy_set("CursorBackup", "")?;
    legacy_set("CursorApplied", "")?;
    log::info!("курсоры: вернули прежние");
    Ok(())
}

/// размер указателя, как ползунок «Размер указателя» в параметрах Windows (1–15)
pub fn size_get() -> i32 {
    let hk = RegKey::predef(HKEY_CURRENT_USER);
    if let Ok(v) = hk
        .open_subkey(r"Software\Microsoft\Accessibility")
        .and_then(|k| k.get_value::<u32, _>("CursorSize"))
        && (1..=15).contains(&v)
    {
        return v as i32;
    }
    if let Ok(v) = hk.open_subkey(CURSORS_KEY).and_then(|k| k.get_value::<u32, _>("CursorBaseSize"))
        && v >= 32
    {
        return ((v - 32) / 16 + 1).min(15) as i32;
    }
    1
}

pub fn size_px() -> i32 {
    32 + 16 * (size_get() - 1)
}

pub fn size_set(n: i32) -> Result<()> {
    let n = n.clamp(1, 15) as u32;
    let px = 32 + 16 * (n - 1);
    let hk = RegKey::predef(HKEY_CURRENT_USER);
    hk.create_subkey(r"Software\Microsoft\Accessibility")?.0.set_value("CursorSize", &n)?;
    hk.create_subkey(CURSORS_KEY)?.0.set_value("CursorBaseSize", &px)?;
    win::set_cursor_size(px);
    reload();
    Ok(())
}

/// Windows перечитывает курсоры из реестра; рассылку делаем в фоне — она бывает медленной
fn reload() {
    win::reload_cursors();
    std::thread::spawn(win::broadcast_cursors_changed);
}

fn path() -> PathBuf {
    SEELEN_COMMON.app_data_dir().join("podokonnik").join("cursors.json")
}

fn load() -> PodokonnikCursorSettings {
    if let Some(s) = std::fs::read_to_string(path()).ok().and_then(|t| serde_json::from_str(&t).ok()) {
        return s;
    }
    // первый запуск: выбор из Подоконника 5.x
    let key = RegKey::predef(HKEY_CURRENT_USER).open_subkey(LEGACY_KEY).ok();
    let s = PodokonnikCursorSettings {
        season: key.as_ref().and_then(|k| k.get_value::<u32, _>("CursorSeason").ok()).unwrap_or(0) != 0,
        pack: key.as_ref().and_then(|k| k.get_value::<String, _>("CursorPack").ok()).unwrap_or_default(),
        pack_name: String::new(),
        shake: false,
    };
    save(&s).log_error();
    s
}

fn save(s: &PodokonnikCursorSettings) -> Result<()> {
    let p = path();
    if let Some(dir) = p.parent() {
        std::fs::create_dir_all(dir)?;
    }
    crate::utils::atomic_write_file(&p, serde_json::to_string_pretty(s)?.as_bytes())?;
    Ok(())
}

mod win {
    use windows::Win32::Foundation::{LPARAM, WPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{
        HWND_BROADCAST, SMTO_ABORTIFHUNG, SPI_SETCURSORS, SPIF_UPDATEINIFILE, SYSTEM_PARAMETERS_INFO_ACTION,
        SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SendMessageTimeoutW, SystemParametersInfoW, WM_SETTINGCHANGE,
    };
    use windows::core::w;

    pub fn reload_cursors() {
        unsafe {
            let _ = SystemParametersInfoW(SPI_SETCURSORS, 0, None, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0));
        }
    }

    pub fn set_cursor_size(px: u32) {
        unsafe {
            // SPI_SETCURSORSIZE
            let _ = SystemParametersInfoW(
                SYSTEM_PARAMETERS_INFO_ACTION(0x2029),
                0,
                Some(px as usize as *mut core::ffi::c_void),
                SPIF_UPDATEINIFILE,
            );
        }
    }

    pub fn broadcast_cursors_changed() {
        unsafe {
            let mut r = 0usize;
            SendMessageTimeoutW(
                HWND_BROADCAST,
                WM_SETTINGCHANGE,
                WPARAM(SPI_SETCURSORS.0 as usize),
                LPARAM(w!("Control Panel\\Cursors").as_ptr() as isize),
                SMTO_ABORTIFHUNG,
                2000,
                Some(&mut r),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_has_all_packs_and_season_ones() {
        let (sha, packs) = &*PACKS;
        assert_eq!(sha.len(), 40);
        assert_eq!(packs.len(), 60);
        for id in SEASON_PACKS {
            assert!(pack(id).is_some_and(|p| !p.files.is_empty()), "{id}");
        }
    }
}
