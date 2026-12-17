//! Обновление Подоконника 6.x с нашего сайта (обновлялка Seelen UI выключена).
//!
//! На сайте лежит `app/version.json` (`test/app.json` — для тестового канала):
//! `{"version": "6.0.1", "setup": "https://…/Podokonnik-6-setup.exe", "size": 123, "notes": "…"}`.
//! Нашли версию новее — спрашиваем, качаем установщик и ставим его тихо (`/S /R` — с перезапуском).
//! Тестовый канал включается файлом `<папка данных>/podokonnik/test-channel`.

use std::time::Duration;

use serde::Deserialize;
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};

use crate::app::get_app_handle;
use crate::error::{Result, ResultLogExt};
use crate::utils::constants::SEELEN_COMMON;

const SITE: &str = "https://aleksandrkrasnikov97-dot.github.io/podokonnik";

#[derive(Debug, Deserialize)]
struct Remote {
    version: String,
    setup: String,
    #[serde(default)]
    size: u64,
    #[serde(default)]
    notes: String,
}

/// версия из Microsoft Store обновляется самим магазином
fn from_store() -> bool {
    crate::platform::info::is_running_as_appx()
}

pub fn start() {
    if from_store() {
        return;
    }
    tokio::spawn(async {
        tokio::time::sleep(Duration::from_secs(40)).await;
        loop {
            check(false).await.log_error();
            tokio::time::sleep(Duration::from_secs(6 * 3600)).await;
        }
    });
}

fn is_test_channel() -> bool {
    let legacy = std::env::var_os("LOCALAPPDATA").map(|d| std::path::PathBuf::from(d).join("Sugrob").join("test-channel"));
    SEELEN_COMMON.app_data_dir().join("podokonnik").join("test-channel").exists() || legacy.is_some_and(|p| p.exists())
}

fn feed_url() -> String {
    if is_test_channel() { format!("{SITE}/test/app.json") } else { format!("{SITE}/app/version.json") }
}

fn client() -> Result<reqwest::Client> {
    Ok(reqwest::Client::builder().user_agent("Podokonnik/6").timeout(Duration::from_secs(600)).build()?)
}

/// `manual` — по кнопке: тогда говорим и «у тебя последняя версия», и об ошибках
pub async fn check(manual: bool) -> Result<()> {
    if from_store() {
        if manual {
            say("Подоконник из Microsoft Store обновляется сам — через магазин.".to_string(), MessageDialogKind::Info).await;
        }
        return Ok(());
    }
    let res = check_inner(manual).await;
    if manual && let Err(e) = &res {
        let text = format!("Не получилось проверить обновления. Проверь интернет.\n\n{e}");
        say(text, MessageDialogKind::Error).await;
    }
    res
}

/// 6.1.4: вернулись на прошлую версию — сами новую не предлагаем, пока не нажмут «Проверить обновления»
fn hold_path() -> std::path::PathBuf {
    SEELEN_COMMON.app_data_dir().join("podokonnik").join("update-hold.txt")
}

async fn check_inner(manual: bool) -> Result<()> {
    if manual {
        let _ = std::fs::remove_file(hold_path());
    } else if let Ok(held) = std::fs::read_to_string(hold_path()) {
        // держим только ту версию, на которую вернулись; поставили другую — отметка больше не нужна
        let current = get_app_handle().package_info().version.to_string();
        if same_version(held.trim(), &current) {
            log::info!("Подоконник: обновления — вернулись на {current}, сами новую не предлагаем");
            return Ok(());
        }
        let _ = std::fs::remove_file(hold_path());
    }
    let url = format!("{}?t={}", feed_url(), std::process::id());
    let remote: Remote = client()?.get(&url).send().await?.error_for_status()?.json().await?;
    let current = get_app_handle().package_info().version.to_string();
    log::info!("Подоконник: обновления — на сайте {}, у нас {current}", remote.version);
    if !is_newer(&remote.version, &current) {
        if manual {
            say(format!("У тебя последняя версия ({current})."), MessageDialogKind::Info).await;
        }
        return Ok(());
    }
    let mut text = format!("Вышла новая версия Подоконника {}.", remote.version);
    if !remote.notes.is_empty() {
        text.push_str(&format!("\n\nЧто нового: {}", remote.notes));
    }
    text.push_str("\n\nОбновить сейчас? Настройки сохранятся.");
    let yes = tokio::task::spawn_blocking(move || {
        get_app_handle()
            .dialog()
            .message(text)
            .title("Обновление Подоконника")
            .kind(MessageDialogKind::Info)
            .buttons(MessageDialogButtons::OkCancelCustom("Обновить".into(), "Позже".into()))
            .blocking_show()
    })
    .await
    .unwrap_or(false);
    if !yes {
        return Ok(());
    }
    install(&remote).await
}

async fn install(remote: &Remote) -> Result<()> {
    let bytes = client()?.get(&remote.setup).send().await?.error_for_status()?.bytes().await?;
    if bytes.len() < 1_000_000 || &bytes[..2] != b"MZ" || (remote.size != 0 && bytes.len() as u64 != remote.size) {
        say("Обновление скачалось с ошибкой. Попробуй ещё раз позже.".into(), MessageDialogKind::Error).await;
        return Err("update: bad setup file".into());
    }
    let stem = format!("podokonnik-{}-setup", remote.version);
    let path = std::env::temp_dir().join(format!("{stem}.exe"));
    std::fs::write(&path, &bytes)?;

    // Страховка: если установщик не поставил или не запустил программу (отказались от прав, ошибка),
    // сторож запустит Подоконник сам — без него рабочий стол остался бы без панели до перезагрузки.
    // Запускаем через Проводник, чтобы установщик, закрывая программу, не закрыл и сторожа.
    if let Err(e) = start_watchdog(&stem) {
        log::warn!("Подоконник: сторож обновления не запустился: {e}");
    }

    log::info!("Подоконник: запускаю установщик {}", path.display());
    // установщик поставит новую версию и запустит её (/R)
    crate::platform::shell::execute(&path.to_string_lossy(), Some("/S /R"), None, true)?;

    // Закрываемся сами и по-хорошему: служба возвращает панель задач Windows и обои, док и панель
    // убираются. Раньше установщик убивал программу и службу (taskkill /F) — панель Windows оставалась
    // спрятанной, а рабочий стол «ломался», пока не перезагрузишь компьютер.
    tokio::time::sleep(std::time::Duration::from_millis(1500)).await;
    log::info!("Подоконник: закрываюсь для обновления");
    crate::tauri_handlers::Handlers::app_exit();
    Ok(())
}

/// PowerShell-сторож: ждёт, пока установщик появится и закончит, и запускает программу, если её нет
fn start_watchdog(setup_stem: &str) -> Result<()> {
    let exe = std::env::current_exe()?;
    let name = exe.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "seelen-ui".into());
    let q = |s: &str| s.replace('\'', "''");
    let script = format!(
        "$setup = '{setup}'\r\n\
         $app = '{app}'\r\n\
         $name = '{name}'\r\n\
         $t = 0\r\n\
         while (-not (Get-Process -Name $setup -ErrorAction SilentlyContinue) -and $t -lt 180) {{ Start-Sleep -Seconds 1; $t++ }}\r\n\
         while (Get-Process -Name $setup -ErrorAction SilentlyContinue) {{ Start-Sleep -Seconds 2 }}\r\n\
         Start-Sleep -Seconds 8\r\n\
         if (-not (Get-Process -Name $name -ErrorAction SilentlyContinue)) {{ Start-Process -FilePath $app }}\r\n",
        setup = q(setup_stem),
        app = q(&exe.to_string_lossy()),
        name = q(&name),
    );
    let ps1 = std::env::temp_dir().join("podokonnik-update-watch.ps1");
    // с BOM — иначе PowerShell 5 прочитает русские буквы в пути неправильно
    let mut bytes = vec![0xEF, 0xBB, 0xBF];
    bytes.extend_from_slice(script.as_bytes());
    std::fs::write(&ps1, bytes)?;
    crate::platform::shell::execute(
        "powershell.exe",
        Some(&format!("-NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File \"{}\"", ps1.display())),
        None,
        false,
    )?;
    Ok(())
}

async fn say(text: String, kind: MessageDialogKind) {
    let _ = tokio::task::spawn_blocking(move || {
        get_app_handle()
            .dialog()
            .message(text)
            .title("Подоконник")
            .kind(kind)
            .buttons(MessageDialogButtons::Ok)
            .blocking_show()
    })
    .await;
}

/// 6.0.10 новее 6.0.9; хвосты вроде «-test» не считаем
// ------------------------------------------------------------------ 6.1.4: прошлые версии

const RELEASES_API: &str = "https://api.github.com/repos/aleksandrkrasnikov97-dot/podokonnik/releases?per_page=40";
const RELEASES_DL: &str = "https://github.com/aleksandrkrasnikov97-dot/podokonnik/releases/download/v6";

/// выпуски 6.x с установщиком (тестовые и из магазина не показываем), новые сверху, и какая версия стоит
pub async fn releases() -> Result<serde_json::Value> {
    if from_store() {
        return Err("store".into());
    }
    let list: serde_json::Value = client()?
        .get(RELEASES_API)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    let current = get_app_handle().package_info().version.to_string();
    let mut out = Vec::new();
    for r in list.as_array().into_iter().flatten() {
        let tag = r["tag_name"].as_str().unwrap_or_default();
        if !tag.starts_with("v6") || r["draft"].as_bool() == Some(true) || r["prerelease"].as_bool() == Some(true) {
            continue;
        }
        let Some(asset) = r["assets"].as_array().into_iter().flatten().find(|a| {
            a["name"].as_str().is_some_and(|n| n.to_ascii_lowercase().ends_with("-setup.exe"))
        }) else {
            continue;
        };
        let url = asset["browser_download_url"].as_str().unwrap_or_default();
        if !url.starts_with(RELEASES_DL) {
            continue;
        }
        let version = tag.trim_start_matches('v').to_string();
        let notes: String = r["body"].as_str().unwrap_or_default().chars().take(400).collect();
        out.push(serde_json::json!({
            "version": version,
            "date": r["published_at"].as_str().unwrap_or_default().chars().take(10).collect::<String>(),
            "notes": notes,
            "url": url,
            "size": asset["size"].as_u64().unwrap_or(0),
            "current": same_version(&version, &current),
        }));
    }
    Ok(serde_json::json!({ "current": current, "releases": out }))
}

/// поставить выбранную версию (и прошлую тоже): установщик с GitHub, тихо, с перезапуском
pub async fn install_version(version: String, url: String, size: u64) -> Result<()> {
    if from_store() {
        return Err("store".into());
    }
    // только наши установщики с GitHub — никакой другой файл через эту кнопку не запустить
    if !url.starts_with(RELEASES_DL) || !url.to_ascii_lowercase().ends_with("-setup.exe") || version.is_empty() {
        return Err("bad release url".into());
    }
    let current = get_app_handle().package_info().version.to_string();
    if is_newer(&current, &version) {
        if let Some(d) = hold_path().parent() {
            let _ = std::fs::create_dir_all(d);
        }
        let _ = std::fs::write(hold_path(), &version);
    } else {
        let _ = std::fs::remove_file(hold_path());
    }
    install(&Remote { version, setup: url, size, notes: String::new() }).await
}

/// «6.0» и «6.0.0» — одна версия
fn same_version(a: &str, b: &str) -> bool {
    !is_newer(a, b) && !is_newer(b, a)
}

fn is_newer(remote: &str, current: &str) -> bool {
    let parse = |v: &str| -> Vec<u64> {
        v.split(['-', '+']).next().unwrap_or("").split('.').map(|x| x.parse().unwrap_or(0)).collect()
    };
    let (a, b) = (parse(remote), parse(current));
    for i in 0..a.len().max(b.len()) {
        let (x, y) = (a.get(i).copied().unwrap_or(0), b.get(i).copied().unwrap_or(0));
        if x != y {
            return x > y;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::{is_newer, same_version};

    #[test]
    fn versions() {
        assert!(is_newer("6.0.1", "6.0.0"));
        assert!(is_newer("6.0.10", "6.0.9"));
        assert!(!is_newer("6.0.0", "6.0.0"));
        assert!(!is_newer("5.9.9", "6.0.0"));
        assert!(is_newer("6.1", "6.0.5"));
    }

    #[test]
    fn same() {
        assert!(same_version("6.0", "6.0.0"));
        assert!(same_version("6.1.3", "6.1.3"));
        assert!(!same_version("6.1.3", "6.1.4"));
    }
}

/// Файлы программы повреждены — обычно это недоустановленное обновление. Если установщик ещё лежит
/// во временной папке, ставим его заново (с окном хода установки) и возвращаем true. Не чаще раза в 15 минут,
/// чтобы не зациклиться, если установка ломается снова.
pub fn try_repair() -> bool {
    if from_store() {
        return false;
    }
    let mark = std::env::temp_dir().join("podokonnik-repair.txt");
    if let Ok(meta) = std::fs::metadata(&mark)
        && meta.modified().ok().and_then(|t| t.elapsed().ok()).is_some_and(|d| d < Duration::from_secs(15 * 60))
    {
        return false;
    }
    let current = get_app_handle().package_info().version.to_string();
    let Ok(rd) = std::fs::read_dir(std::env::temp_dir()) else { return false };
    let mut best: Option<(String, std::path::PathBuf)> = None;
    for e in rd.flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        let Some(ver) = name.strip_prefix("podokonnik-").and_then(|n| n.strip_suffix("-setup.exe")) else { continue };
        if e.metadata().map(|m| m.len() < 1_000_000).unwrap_or(true) {
            continue;
        }
        // не старше той версии, что сейчас стоит
        if is_newer(&current, ver) {
            continue;
        }
        if best.as_ref().is_none_or(|(b, _)| is_newer(ver, b)) {
            best = Some((ver.to_string(), e.path()));
        }
    }
    let Some((ver, path)) = best else { return false };
    let _ = std::fs::write(&mark, &ver);
    log::warn!("Подоконник: файлы повреждены — ставлю заново {}", path.display());
    // /P — с окном хода установки, без вопросов; /R — запустить программу после
    crate::platform::shell::execute(&path.to_string_lossy(), Some("/P /R"), None, true).is_ok()
}