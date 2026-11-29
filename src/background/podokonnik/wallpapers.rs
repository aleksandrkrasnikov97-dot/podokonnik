//! Живые обои Подоконника поверх менеджера обоев Seelen:
//! - установка обоев из каталога сайта и от сообщества (zip или файл → папка обоев пользователя);
//! - веб-обои (папка с index.html, как в Wallpaper Engine и в каталоге 5.x) — вид `Web`;
//! - «поставить на рабочий стол» одним нажатием — своя подборка «Подоконник» становится основной;
//! - перенос обоев из Подоконника 5.x («Мои обои», скачанные паки).

use std::path::{Path, PathBuf};
use std::time::Duration;

use seelen_core::resource::{InternalResourceMetadata, ResourceKind, ResourceMetadata, ResourceText, SluResource};
use seelen_core::state::{PodokonnikWallpaperSource, Wallpaper, WallpaperCollection, WallpaperKind};

use crate::error::Result;
use crate::resources::RESOURCES;
use crate::state::FULL_STATE;
use crate::utils::constants::SEELEN_COMMON;

/// откуда можно качать обои (сайт, сервер сообщества, GitHub)
const ALLOWED_HOSTS: [&str; 6] = [
    "upload.wikimedia.org",
    "aleksandrkrasnikov97-dot.github.io",
    "podokonnik.aleksandrkrasnikov97.workers.dev",
    "github.com",
    "raw.githubusercontent.com",
    "objects.githubusercontent.com",
];
const MAX_BYTES: usize = 300 * 1024 * 1024;
/// постоянный id подборки «Подоконник»: в неё кладём обои, выбранные на странице «Живые обои»
const COLLECTION_ID: &str = "0f0d0c0b-5dc1-4a6e-9d2a-706f646f6b6e";

/// id ресурса обоев из каталога/сообщества: `@user/pk-<источник>-<id>`
fn resource_name(source: &str, id: &str) -> Result<String> {
    let clean: String = id.chars().filter(|c| c.is_ascii_alphanumeric()).take(40).collect::<String>().to_ascii_lowercase();
    let src = match source {
        "community" => "comm",
        "builtin" => "bi",
        _ => "cat",
    };
    if clean.is_empty() {
        return Err("bad wallpaper id".into());
    }
    Ok(format!("pk-{src}-{clean}"))
}

fn check_url(url: &str) -> Result<url::Url> {
    let u = url::Url::parse(url).map_err(|_| "bad url")?;
    if u.scheme() != "https" || !u.host_str().is_some_and(|h| ALLOWED_HOSTS.iter().any(|a| h.eq_ignore_ascii_case(a))) {
        return Err("wallpaper url is not allowed".into());
    }
    Ok(u)
}

async fn download(url: &url::Url) -> Result<Vec<u8>> {
    let client = reqwest::Client::builder()
        .user_agent("Podokonnik/6 (https://aleksandrkrasnikov97-dot.github.io/podokonnik/)")
        .timeout(Duration::from_secs(900))
        .build()?;
    let resp = client.get(url.clone()).send().await?.error_for_status()?;
    if resp.content_length().is_some_and(|l| l as usize > MAX_BYTES) {
        return Err("wallpaper is too big".into());
    }
    let bytes = resp.bytes().await?;
    if bytes.len() > MAX_BYTES {
        return Err("wallpaper is too big".into());
    }
    Ok(bytes.to_vec())
}

/// распаковка zip встроенным в Windows tar.exe
fn unzip(zip: &Path, to: &Path) -> Result<()> {
    std::fs::create_dir_all(to)?;
    let mut cmd = std::process::Command::new("tar.exe");
    cmd.arg("-xf").arg(zip).arg("-C").arg(to);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let st = cmd.status()?;
    if !st.success() {
        return Err("couldn't unpack the wallpaper archive".into());
    }
    Ok(())
}

fn ext_of(p: &Path) -> String {
    p.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default()
}

/// что внутри папки: index.html (веб-обои), видео или картинка; путь — относительно папки
fn detect(dir: &Path) -> Option<(WallpaperKind, String)> {
    let mut files: Vec<PathBuf> = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                if files.len() < 5000 {
                    stack.push(p);
                }
            } else {
                files.push(p);
            }
        }
    }
    // ближе к корню — главнее
    files.sort_by_key(|p| p.components().count());
    let rel = |p: &Path| p.strip_prefix(dir).ok().map(|r| r.to_string_lossy().replace('\\', "/"));
    if let Some(p) = files.iter().find(|p| p.file_name().is_some_and(|n| n.eq_ignore_ascii_case("index.html"))) {
        return rel(p).map(|r| (WallpaperKind::Web, r));
    }
    if let Some(p) = files.iter().find(|p| Wallpaper::SUPPORTED_VIDEOS.contains(&ext_of(p).as_str())) {
        return rel(p).map(|r| (WallpaperKind::Video, r));
    }
    if let Some(p) = files
        .iter()
        .filter(|p| !p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("preview")))
        .find(|p| Wallpaper::SUPPORTED_IMAGES.contains(&ext_of(p).as_str()))
    {
        return rel(p).map(|r| (WallpaperKind::Image, r));
    }
    None
}

/// установить обои из каталога или сообщества; возвращает id ресурса обоев
pub async fn install(item: PodokonnikWallpaperSource) -> Result<String> {
    let name = resource_name(&item.source, &item.id)?;
    let id = format!("@user/{name}");
    let folder = SEELEN_COMMON.user_wallpapers_path().join(&name);
    if folder.join("metadata.yml").exists() {
        RESOURCES.load(&ResourceKind::Wallpaper, &folder).await?;
        RESOURCES.emit_wallpapers();
        return Ok(id);
    }
    let url = check_url(&item.url)?;
    let bytes = download(&url).await?;
    let tmp = SEELEN_COMMON.user_wallpapers_path().join(format!(".{name}.tmp"));
    let _ = tokio::fs::remove_dir_all(&tmp).await;
    tokio::fs::create_dir_all(&tmp).await?;

    let is_zip = bytes.starts_with(b"PK\x03\x04");
    let found = if is_zip {
        let zip = tmp.join("download.zip");
        tokio::fs::write(&zip, &bytes).await?;
        let to = tmp.join("files");
        let zip2 = zip.clone();
        let to2 = to.clone();
        tokio::task::spawn_blocking(move || unzip(&zip2, &to2)).await.map_err(|e| e.to_string())??;
        let _ = tokio::fs::remove_file(&zip).await;
        detect(&to).map(|(k, r)| (k, format!("files/{r}")))
    } else {
        let fname = url.path_segments().and_then(|mut s| s.next_back()).unwrap_or("wallpaper.mp4").to_string();
        let ext = ext_of(Path::new(&fname));
        let kind = if Wallpaper::SUPPORTED_VIDEOS.contains(&ext.as_str()) {
            WallpaperKind::Video
        } else if Wallpaper::SUPPORTED_IMAGES.contains(&ext.as_str()) {
            WallpaperKind::Image
        } else {
            let _ = tokio::fs::remove_dir_all(&tmp).await;
            return Err("unsupported wallpaper file".into());
        };
        tokio::fs::write(tmp.join(&fname), &bytes).await?;
        Some((kind, fname))
    };

    let Some((kind, filename)) = found else {
        let _ = tokio::fs::remove_dir_all(&tmp).await;
        return Err("unsupported wallpaper: no video, picture or web page inside".into());
    };

    // превью
    let mut thumbnail = if kind == WallpaperKind::Image { Some(filename.clone()) } else { None };
    if let Some(t) = item.thumb.as_deref().and_then(|t| check_url(t).ok())
        && let Ok(b) = download(&t).await
        && b.len() < 8 * 1024 * 1024
    {
        let ext = if b.starts_with(&[0x89, b'P', b'N', b'G']) { "png" } else { "jpg" };
        let n = format!("thumbnail.{ext}");
        if tokio::fs::write(tmp.join(&n), &b).await.is_ok() {
            thumbnail = Some(n);
        }
    }

    let _ = tokio::fs::remove_dir_all(&folder).await;
    tokio::fs::rename(&tmp, &folder).await?;

    let title = item.title.chars().take(80).collect::<String>();
    let wallpaper = Wallpaper {
        id: id.clone().into(),
        metadata: ResourceMetadata {
            display_name: ResourceText::En(if title.is_empty() { name.clone() } else { title }),
            description: ResourceText::En(item.author.chars().take(60).collect()),
            internal: InternalResourceMetadata {
                path: folder.join("metadata.yml"),
                ..Default::default()
            },
            ..Default::default()
        },
        r#type: kind,
        filename: Some(filename),
        thumbnail_filename: thumbnail,
        ..Default::default()
    };
    wallpaper.save().await?;
    RESOURCES.load(&ResourceKind::Wallpaper, &folder).await?;
    RESOURCES.emit_wallpapers();
    log::info!("Подоконник: установлены обои {id}");
    Ok(id)
}

/// поставить обои на рабочий стол: подборка «Подоконник» = [id], она основная, менеджер обоев включён
pub fn apply(id: &str) -> Result<()> {
    let wid: seelen_core::resource::WallpaperId = id.to_string().into();
    if RESOURCES.wallpapers.get_sync(&wid).is_none() {
        return Err("wallpaper not found".into());
    }
    let cid: uuid::Uuid = COLLECTION_ID.parse().map_err(|_| "bad collection id")?;
    FULL_STATE.rcu(|state| {
        let mut state = state.cloned();
        let s = &mut state.settings;
        match s.wallpaper_collections.iter_mut().find(|c| c.id == cid) {
            Some(c) => c.wallpapers = vec![wid.clone()],
            None => s.wallpaper_collections.push(WallpaperCollection {
                id: cid,
                name: "Подоконник".into(),
                wallpapers: vec![wid.clone()],
                hidden: false,
            }),
        }
        s.by_widget.wall.default_collection = Some(cid);
        s.by_widget.wall.enabled = true;
        // на всех мониторах — те же обои
        for m in s.monitors_v3.values_mut() {
            m.wallpaper_collection = None;
        }
        state
    });
    FULL_STATE.load().write_settings()?;
    Ok(())
}

/// папка с обоями пользователя (открыть в Проводнике)
/// Ctrl+Alt+P: живые обои — выключить / включить
pub fn toggle_pause() -> Result<()> {
    FULL_STATE.rcu(move |state| {
        let mut state = state.cloned();
        let wall = &mut state.settings.by_widget.wall;
        wall.enabled = !wall.enabled;
        state
    });
    FULL_STATE.load().write_settings()?;
    Ok(())
}

pub fn folder() -> PathBuf {
    SEELEN_COMMON.user_wallpapers_path().to_path_buf()
}

/// один раз: обои из Подоконника 5.x («Мои обои», распакованные паки) — в обои новой версии
pub async fn import_from_5x() {
    let Some(base) = std::env::var_os("LOCALAPPDATA").map(|d| PathBuf::from(d).join("Sugrob")) else { return };
    let marker = SEELEN_COMMON.user_wallpapers_path().join(".podokonnik-imported");
    if marker.exists() || !base.exists() {
        return;
    }
    let mut n = 0;
    // свои файлы — как есть
    if let Ok(rd) = std::fs::read_dir(base.join("Мои обои")) {
        for e in rd.flatten() {
            let p = e.path();
            let ext = ext_of(&p);
            if p.is_file() && (Wallpaper::SUPPORTED_VIDEOS.contains(&ext.as_str()) || Wallpaper::SUPPORTED_IMAGES.contains(&ext.as_str())) {
                let to = SEELEN_COMMON.user_wallpapers_path().join(crate::utils::date_based_hex_id());
                if Wallpaper::create_from_file(&p, &to, true).await.is_ok() {
                    let _ = RESOURCES.load(&ResourceKind::Wallpaper, &to).await;
                    n += 1;
                }
            }
        }
    }
    // распакованные паки (веб-обои, видео) — в свою папку каждый
    if let Ok(rd) = std::fs::read_dir(base.join("unpacked")) {
        for e in rd.flatten() {
            let src = e.path();
            if !src.is_dir() {
                continue;
            }
            let Some((kind, rel)) = detect(&src) else { continue };
            let raw = src.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
            let Ok(name) = resource_name("catalog", &format!("old{raw}")) else { continue };
            let to = SEELEN_COMMON.user_wallpapers_path().join(&name);
            if to.exists() || copy_dir(&src, &to.join("files")).is_err() {
                continue;
            }
            let w = Wallpaper {
                id: format!("@user/{name}").into(),
                metadata: ResourceMetadata {
                    display_name: ResourceText::En(raw.clone()),
                    internal: InternalResourceMetadata { path: to.join("metadata.yml"), ..Default::default() },
                    ..Default::default()
                },
                r#type: kind,
                filename: Some(format!("files/{rel}")),
                ..Default::default()
            };
            if w.save().await.is_ok() {
                let _ = RESOURCES.load(&ResourceKind::Wallpaper, &to).await;
                n += 1;
            }
        }
    }
    let _ = std::fs::write(&marker, format!("{n}"));
    if n > 0 {
        RESOURCES.emit_wallpapers();
        log::info!("Подоконник: перенесено обоев из 5.x: {n}");
    }
}

fn copy_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)?.flatten() {
        let p = e.path();
        let t = to.join(e.file_name());
        if p.is_dir() {
            copy_dir(&p, &t)?;
        } else {
            std::fs::copy(&p, &t)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_valid_resource_ids() {
        assert_eq!(resource_name("catalog", "aurora").unwrap(), "pk-cat-aurora");
        assert_eq!(resource_name("community", "Ab3-x!").unwrap(), "pk-comm-ab3x");
        assert!(resource_name("catalog", "!!").is_err());
    }

    #[test]
    fn only_our_hosts() {
        assert!(check_url("https://aleksandrkrasnikov97-dot.github.io/podokonnik/catalog/aurora.zip").is_ok());
        assert!(check_url("https://evil.example.com/x.zip").is_err());
        assert!(check_url("http://aleksandrkrasnikov97-dot.github.io/x.zip").is_err());
    }
}

/// Студия (как в 5.x): сохранить сделанные обои — index.html и файлы слоёв — и сразу поставить.
/// Одно и то же название — обновляем те же обои целиком.
pub async fn studio_save(data: serde_json::Value) -> Result<String> {
    use base64::Engine as _;
    let b64 = base64::engine::general_purpose::STANDARD;
    let raw_name = data["name"].as_str().unwrap_or_default();
    let mut name: String =
        raw_name.chars().map(|c| if "<>:\"/\\|?*".contains(c) || (c as u32) < 32 { '_' } else { c }).collect();
    name = name.trim().trim_end_matches('.').chars().take(60).collect();
    if name.is_empty() {
        name = "Мои обои".into();
    }
    // папка — по названию, латиницей и цифрами (кириллица → её коды, чтобы разные названия не совпали)
    let slug: String = name
        .chars()
        .flat_map(|c| {
            if c.is_ascii_alphanumeric() {
                vec![c.to_ascii_lowercase()]
            } else {
                format!("{:x}", c as u32).chars().collect()
            }
        })
        .take(40)
        .collect();
    let res = format!("pk-studio-{slug}");
    let id = format!("@user/{res}");
    let folder = SEELEN_COMMON.user_wallpapers_path().join(&res);
    let _ = tokio::fs::remove_dir_all(&folder).await;
    tokio::fs::create_dir_all(folder.join("assets")).await?;

    // старый формат: страница отдельно; новый — index.html среди файлов
    if let Some(html) = data["html"].as_str().filter(|h| !h.is_empty()) {
        tokio::fs::write(folder.join("index.html"), html).await?;
    }
    if let Some(files) = data["files"].as_array() {
        for f in files {
            let fname = f["name"].as_str().unwrap_or_default().replace('\\', "/");
            if fname.is_empty() || fname.contains("..") || fname.contains(':') || fname.starts_with('/') {
                continue;
            }
            let p = folder.join(&fname);
            if let Some(dir) = p.parent() {
                tokio::fs::create_dir_all(dir).await?;
            }
            let bytes = b64.decode(f["base64"].as_str().unwrap_or_default()).map_err(|e| e.to_string())?;
            tokio::fs::write(&p, bytes).await?;
        }
    }
    if !folder.join("index.html").exists() {
        let _ = tokio::fs::remove_dir_all(&folder).await;
        return Err("no index.html".into());
    }
    let mut thumbnail = None;
    if let Some(prev) = data["preview"].as_str()
        && let Some((_, b)) = prev.split_once(',')
        && let Ok(bytes) = b64.decode(b)
    {
        tokio::fs::write(folder.join("preview.jpg"), bytes).await?;
        thumbnail = Some("preview.jpg".to_string());
    }
    if !data["project"].is_null() {
        tokio::fs::write(folder.join("studio-project.json"), serde_json::to_string(&data["project"])?).await?;
    }
    let wallpaper = Wallpaper {
        id: id.clone().into(),
        metadata: ResourceMetadata {
            display_name: ResourceText::En(name.clone()),
            description: ResourceText::En("Сделано в Студии Подоконника".into()),
            internal: InternalResourceMetadata {
                path: folder.join("metadata.yml"),
                ..Default::default()
            },
            ..Default::default()
        },
        r#type: WallpaperKind::Web,
        filename: Some("index.html".into()),
        thumbnail_filename: thumbnail,
        ..Default::default()
    };
    wallpaper.save().await?;
    RESOURCES.load(&ResourceKind::Wallpaper, &folder).await?;
    RESOURCES.emit_wallpapers();
    apply(&id)?;
    log::info!("Подоконник: обои из Студии — {id}");
    Ok(id)
}
