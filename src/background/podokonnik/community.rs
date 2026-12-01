//! Обои сообщества (как в 5.x): «Выложить свои обои» и панель модератора.
//! Сервер — тот же Cloudflare Worker, что у 5.x. Список, поиск, жалобы окно настроек делает само (fetch),
//! а здесь — то, где нужны файлы и ключ модератора.
//!
//! Ключ модератора лежит только на компьютере создателя Подоконника: `%LOCALAPPDATA%\Sugrob\moderator.key`
//! (там же, где у 5.x). Окно настроек его не получает — только «модератор или нет»; запросы модератора
//! идут отсюда.

use std::path::{Path, PathBuf};
use std::time::Duration;

use base64::Engine as _;
use seelen_core::resource::WallpaperId;
use seelen_core::state::WallpaperKind;

use crate::error::Result;
use crate::resources::RESOURCES;

const API: &str = "https://podokonnik.aleksandrkrasnikov97.workers.dev";
const MAX: u64 = 90 * 1024 * 1024;

fn en() -> bool {
    let lang = crate::state::FULL_STATE.load().settings.language.clone();
    !(lang.is_empty() || lang.starts_with("ru"))
}

fn tr(ru: &str, e: &str) -> String {
    if en() { e.to_string() } else { ru.to_string() }
}

fn data_dir() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("Sugrob")
}

/// ключ модератора, если он есть на этом компьютере
fn mod_key() -> Option<String> {
    let k = std::fs::read_to_string(data_dir().join("moderator.key")).ok()?;
    let k = k.trim().to_string();
    (16..=200).contains(&k.len()).then_some(k)
}

pub fn is_moderator() -> bool {
    mod_key().is_some()
}

fn client(timeout: u64) -> Result<reqwest::Client> {
    Ok(reqwest::Client::builder()
        .user_agent("Podokonnik/6 (https://aleksandrkrasnikov97-dot.github.io/podokonnik/)")
        .timeout(Duration::from_secs(timeout))
        .build()?)
}

/// какие запросы модератора можно делать: список и действия над обоями
fn mod_path_ok(path: &str) -> Option<&'static str> {
    if let Some(f) = path.strip_prefix("list?filter=") {
        return ["reported", "hidden", "all"].contains(&f).then_some("GET");
    }
    let (act, id) = path.split_once('/')?;
    let id_ok = !id.is_empty() && id.len() <= 32 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    (["delete", "ban", "keep", "unban", "official"].contains(&act) && id_ok).then_some("POST")
}

/// запрос модератора: `list?filter=…` или `<действие>/<id>`
pub async fn mod_api(path: String) -> Result<serde_json::Value> {
    let method = mod_path_ok(&path).ok_or("bad moderator request")?;
    let key = mod_key().ok_or("not_moderator")?;
    let url = format!("{API}/api/mod/{path}");
    let c = client(30)?;
    let req = if method == "GET" { c.get(url) } else { c.post(url) };
    let r = req.header("X-Mod-Key", key).send().await?;
    let ok = r.status().is_success();
    let v: serde_json::Value = r.json().await.unwrap_or_default();
    if !ok {
        return Err(v["error"].as_str().unwrap_or("server_error").to_string().into());
    }
    Ok(v)
}

// ------------------------------------------------------------------ баннеры на главной

const SITE: &str = "https://aleksandrkrasnikov97-dot.github.io/podokonnik";

/// пока модератор ничего не поставил (или сервер недоступен) — свои баннеры
fn default_banners() -> serde_json::Value {
    serde_json::json!([
        { "slot": 0, "title": tr("Канал Подоконника в Telegram — новости, обновления и обои", "Podokonnik on Telegram — news, updates and wallpapers"),
          "link": "https://t.me/KrasnenkiySasha", "image": "", "icon": "FaTelegramPlane" },
        { "slot": 1, "title": tr("VPN, которым я пользуюсь", "The VPN I use"),
          "link": "https://t.me/dino_vpnbot?start=partner_5234160353", "image": "", "icon": "TbShieldLock" },
        { "slot": 2, "title": tr("Поддержать Подоконник", "Support Podokonnik"),
          "link": "https://www.donationalerts.com/r/aleshikat", "image": "", "icon": "TbHeart" },
        { "slot": 3, "title": tr("Сайт Подоконника", "Podokonnik website"),
          "link": format!("{SITE}/"), "image": "", "icon": "TbWorld" },
    ])
}

fn banners_cache() -> PathBuf {
    data_dir().join("banners.json")
}

/// заполнить пустые места своими баннерами
fn with_defaults(list: &serde_json::Value) -> serde_json::Value {
    let mut out = default_banners();
    if let (Some(arr), Some(def)) = (list.as_array(), out.as_array_mut()) {
        for b in arr {
            let Some(slot) = b["slot"].as_u64() else { continue };
            if let Some(d) = def.get_mut(slot as usize) {
                // подпись и ссылку берём с сервера; картинку — если модератор её поставил
                d["title"] = b["title"].clone();
                d["link"] = b["link"].clone();
                if b["image"].as_str().is_some_and(|i| !i.is_empty()) {
                    d["image"] = b["image"].clone();
                }
                d["custom"] = true.into();
            }
        }
    }
    out
}

async fn fetch_banners() -> Option<serde_json::Value> {
    let r = client(12).ok()?.get(format!("{API}/api/banners")).send().await.ok()?;
    if !r.status().is_success() {
        return None;
    }
    let v: serde_json::Value = r.json().await.ok()?;
    if v["ok"].as_bool() != Some(true) {
        return None;
    }
    Some(v["banners"].clone())
}

/// баннеры для главной: с сервера, если он недоступен — последние сохранённые, иначе — свои
pub async fn banners() -> serde_json::Value {
    let fetched = fetch_banners().await;
    let list = match fetched {
        Some(list) => {
            let _ = std::fs::create_dir_all(data_dir());
            let _ = std::fs::write(banners_cache(), list.to_string());
            list
        }
        None => std::fs::read_to_string(banners_cache())
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_else(|| serde_json::json!([])),
    };
    serde_json::json!({ "banners": with_defaults(&list), "mod": is_moderator() })
}

/// модератор меняет баннер: подпись, ссылка и (если выбрана) картинка — она ужимается в JPEG
pub async fn banner_set(slot: u32, title: String, link: String, image: Option<String>, clear: bool) -> Result<serde_json::Value> {
    let key = mod_key().ok_or("not_moderator")?;
    if slot > 3 {
        return Err("bad_slot".into());
    }
    let c = client(60)?;
    let r = if clear {
        c.post(format!("{API}/api/mod/banner-clear/{slot}")).header("X-Mod-Key", key).send().await?
    } else {
        let link = link.trim().to_string();
        if !link.is_empty() && !(link.starts_with("https://") || link.starts_with("http://") || link.starts_with("tg://")) {
            return Err(tr("Ссылка должна начинаться с https://", "The link must start with https://").into());
        }
        let mut body = serde_json::json!({ "title": title.trim(), "link": link });
        if let Some(path) = image.filter(|p| !p.is_empty()) {
            let max_w = if slot == 0 { 2000 } else { 1000 };
            let jpg = tokio::task::spawn_blocking(move || -> Result<Vec<u8>> {
                let img = image::open(&path).map_err(|e| format!("{e}"))?;
                let img = if img.width() > max_w { img.resize(max_w, max_w * 4, image::imageops::FilterType::Lanczos3) } else { img };
                let rgb = img.to_rgb8();
                for q in [88u8, 80, 70, 60, 50] {
                    let mut out = Vec::new();
                    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, q).encode_image(&rgb).map_err(|e| format!("{e}"))?;
                    if out.len() <= 1_700_000 {
                        return Ok(out);
                    }
                }
                Err(tr("Картинка слишком большая", "The picture is too big").into())
            })
            .await
            .map_err(|e| e.to_string())??;
            body["image"] = base64::engine::general_purpose::STANDARD.encode(&jpg).into();
        }
        c.post(format!("{API}/api/mod/banner/{slot}")).header("X-Mod-Key", key).json(&body).send().await?
    };
    let ok = r.status().is_success();
    let code = r.status().as_u16();
    let v: serde_json::Value = r.json().await.unwrap_or_default();
    if !ok {
        if code == 404 {
            return Err(tr("Сервер ещё не обновлён — баннеры пока нельзя менять", "The server is not updated yet").into());
        }
        return Err(v["error"].as_str().unwrap_or("server_error").to_string().into());
    }
    let list = v["banners"].clone();
    let _ = std::fs::write(banners_cache(), list.to_string());
    Ok(serde_json::json!({ "banners": with_defaults(&list), "mod": true }))
}

/// превью для карточки: миниатюра обоев или картинка → JPEG до 640 px; нет — тёмная заглушка
fn preview(dir: &Path, thumb: Option<&str>, image: Option<&str>) -> Vec<u8> {
    let src = thumb.or(image).map(|f| dir.join(f));
    let img = src.and_then(|p| image::open(p).ok()).map(|i| {
        if i.width().max(i.height()) > 640 {
            i.resize(640, 640, image::imageops::FilterType::Triangle)
        } else {
            i
        }
    });
    let img = img.unwrap_or_else(|| {
        image::DynamicImage::ImageRgb8(image::RgbImage::from_fn(320, 180, |x, y| {
            image::Rgb([(30 + x / 12) as u8, (40 + y / 4) as u8, (70 + y / 3) as u8])
        }))
    });
    let mut out = Vec::new();
    let rgb = img.to_rgb8();
    let _ = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 82).encode_image(&rgb);
    out
}

/// упаковать в zip: веб-обои — всю их папку, видео и картинку — один файл
fn pack(src: &Path, web: bool, zip: &Path) -> Result<()> {
    let (dir, items): (PathBuf, Vec<String>) = if web {
        let d = src.parent().ok_or("bad path")?.to_path_buf();
        let items = std::fs::read_dir(&d)?
            .flatten()
            .map(|e| e.file_name().to_string_lossy().to_string())
            .filter(|n| n != "metadata.yml" && !n.starts_with("thumbnail"))
            .collect();
        (d, items)
    } else {
        let d = src.parent().ok_or("bad path")?.to_path_buf();
        let n = src.file_name().ok_or("bad path")?.to_string_lossy().to_string();
        (d, vec![n])
    };
    if items.is_empty() {
        return Err("empty".into());
    }
    let _ = std::fs::remove_file(zip);
    let mut cmd = std::process::Command::new("tar.exe");
    cmd.arg("-a").arg("-c").arg("-f").arg(zip).arg("-C").arg(&dir).args(&items);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let st = cmd.status()?;
    if !st.success() || std::fs::metadata(zip).map(|m| m.len()).unwrap_or(0) < 22 {
        return Err("tar".into());
    }
    Ok(())
}

/// «Выложить свои обои»; возвращает id обоев на сервере
pub async fn share(id: String, title: String, author: String) -> Result<String> {
    if id.starts_with("@user/pk-bi-") || id.starts_with("@user/pk-comm-") {
        return Err(tr("Эти обои выложить нельзя", "This wallpaper can't be shared").into());
    }
    let wid: WallpaperId = id.clone().into();
    let wp = RESOURCES.wallpapers.get_sync(&wid).ok_or("wallpaper not found")?;
    let dir = wp.metadata.directory().map_err(|e| e.to_string())?;
    let file = wp.filename.clone().ok_or_else(|| tr("Не нашёл файлы этих обоев", "Couldn't find this wallpaper's files"))?;
    let src = dir.join(&file);
    if !src.exists() {
        return Err(tr("Не нашёл файлы этих обоев", "Couldn't find this wallpaper's files").into());
    }
    let kind = match wp.r#type {
        WallpaperKind::Web => "web",
        WallpaperKind::Image => "image",
        _ => "video",
    };
    let title: String = title.trim().chars().take(80).collect();
    let author: String = author.trim().chars().take(40).collect();
    if title.is_empty() {
        return Err(tr("Напишите название", "Enter a title").into());
    }

    // 1. превью и архив
    let zip = std::env::temp_dir().join(format!("podokonnik-share-{}.zip", std::process::id()));
    let (jpg, packed) = {
        let (dir, zip) = (dir.clone(), zip.clone());
        let thumb = wp.thumbnail_filename.clone();
        let img = (kind == "image").then(|| file.clone());
        let web = kind == "web";
        tokio::task::spawn_blocking(move || {
            let jpg = preview(&dir, thumb.as_deref(), img.as_deref());
            (jpg, pack(&src, web, &zip))
        })
        .await
        .map_err(|e| e.to_string())?
    };
    let result = async {
        packed.map_err(|_| tr("Не получилось упаковать обои в архив", "Couldn't pack the wallpaper into an archive"))?;
        let size = tokio::fs::metadata(&zip).await?.len();
        if size > MAX {
            return Err(if en() {
                format!("The wallpaper is too big: {} MB, the limit is 90 MB", size >> 20)
            } else {
                format!("Обои слишком большие: {} МБ, можно до 90 МБ", size >> 20)
            }
            .into());
        }
        // 2. заявка: название, автор, превью (ключ модератора — отметка «от создателя» и без дневного лимита)
        let body = serde_json::json!({
            "title": title,
            "author": author,
            "kind": kind,
            "size": size,
            "preview": base64::engine::general_purpose::STANDARD.encode(&jpg),
        });
        let mut req = client(60)?.post(format!("{API}/api/upload")).json(&body);
        if let Some(k) = mod_key() {
            req = req.header("X-Mod-Key", k);
        }
        let r = req
            .send()
            .await
            .map_err(|_| tr("Сервер обоев не отвечает. Проверьте интернет.", "The wallpaper server isn't responding. Check your internet."))?;
        let st = r.status();
        let v: serde_json::Value = r.json().await.unwrap_or_default();
        if !st.is_success() {
            let e = v["error"].as_str().unwrap_or_default();
            return Err(match e {
                "banned" => tr("Загрузка с этого компьютера запрещена модератором", "Uploads from this computer were blocked by a moderator"),
                "too_many" => tr("Сегодня уже выложено 10 обоев — это предел на день", "You've already shared 10 wallpapers today, that's the daily limit"),
                "too_big" => tr("Обои слишком большие, можно до 90 МБ", "The wallpaper is too big, the limit is 90 MB"),
                _ => format!("{} ({})", tr("Сервер не принял обои", "The server didn't accept the wallpaper"), if e.is_empty() { st.as_u16().to_string() } else { e.to_string() }),
            }
            .into());
        }
        let new_id = v["id"].as_str().unwrap_or_default().to_string();
        let token = v["token"].as_str().unwrap_or_default().to_string();
        if new_id.is_empty() || token.is_empty() {
            return Err(tr("Сервер ответил непонятно", "Unexpected server response").into());
        }
        // 3. сам архив
        let bytes = tokio::fs::read(&zip).await?;
        let r = client(900)?
            .put(format!("{API}/api/upload/{new_id}?t={token}"))
            .header("Content-Type", "application/zip")
            .body(bytes)
            .send()
            .await
            .map_err(|_| tr("Связь оборвалась во время загрузки", "The connection dropped during the upload"))?;
        if !r.status().is_success() {
            return Err(format!("{} ({})", tr("Сервер не принял архив", "The server didn't accept the archive"), r.status().as_u16()).into());
        }
        log::info!("Подоконник: обои {id} выложены в сообщество как {new_id}");
        Ok(new_id)
    }
    .await;
    let _ = tokio::fs::remove_file(&zip).await;
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_known_moderator_requests() {
        assert_eq!(mod_path_ok("list?filter=reported"), Some("GET"));
        assert_eq!(mod_path_ok("list?filter=x"), None);
        assert_eq!(mod_path_ok("delete/abc123"), Some("POST"));
        assert_eq!(mod_path_ok("official/ab-c_1"), Some("POST"));
        assert_eq!(mod_path_ok("delete/../x"), None);
        assert_eq!(mod_path_ok("drop/abc"), None);
        assert_eq!(mod_path_ok("delete/"), None);
    }

    #[test]
    fn placeholder_preview_is_jpeg() {
        let j = preview(Path::new("/nonexistent"), None, None);
        assert!(j.starts_with(&[0xFF, 0xD8]));
    }
}
