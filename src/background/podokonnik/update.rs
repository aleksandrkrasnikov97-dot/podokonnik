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

pub fn start() {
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
    let res = check_inner(manual).await;
    if manual && let Err(e) = &res {
        let text = format!("Не получилось проверить обновления. Проверь интернет.\n\n{e}");
        say(text, MessageDialogKind::Error).await;
    }
    res
}

async fn check_inner(manual: bool) -> Result<()> {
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
    let path = std::env::temp_dir().join(format!("podokonnik-{}-setup.exe", remote.version));
    std::fs::write(&path, &bytes)?;
    log::info!("Подоконник: запускаю установщик {}", path.display());
    // установщик сам закроет программу, поставит новую версию и запустит её (/R)
    crate::platform::shell::execute(&path.to_string_lossy(), Some("/S /R"), None, true)?;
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
    use super::is_newer;

    #[test]
    fn versions() {
        assert!(is_newer("6.0.1", "6.0.0"));
        assert!(is_newer("6.0.10", "6.0.9"));
        assert!(!is_newer("6.0.0", "6.0.0"));
        assert!(!is_newer("5.9.9", "6.0.0"));
        assert!(is_newer("6.1", "6.0.5"));
    }
}
