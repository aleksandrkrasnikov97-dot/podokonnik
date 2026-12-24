//! Живые обои Подоконника поверх менеджера обоев Seelen:
//! - установка обоев из каталога сайта и от сообщества (zip или файл → папка обоев пользователя);
//! - веб-обои (папка с index.html, как в Wallpaper Engine и в каталоге 5.x) — вид `Web`;
//! - «поставить на рабочий стол» одним нажатием — своя подборка «Подоконник» становится основной;
//! - перенос обоев из Подоконника 5.x («Мои обои», скачанные паки).

use std::path::{Path, PathBuf};
use std::time::Duration;

use seelen_core::resource::{InternalResourceMetadata, ResourceKind, ResourceMetadata, ResourceText, SluResource};
use seelen_core::state::{PodokonnikWallpaperSource, Wallpaper, WallpaperCollection, WallpaperKind};

use crate::error::{Result, ResultLogExt};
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
    // сцена Wallpaper Engine (scene.pkg / scene.json) — свой проигрыватель сцен из 5.x, страницей рядом с ней
    if let Some(root) = scene_root(&files) {
        let index = root.join("index.html");
        if write_scene_page(&root).is_ok() {
            return rel(&index).map(|r| (WallpaperKind::Web, r));
        }
    }
    if let Some(p) = files.iter().find(|p| p.file_name().is_some_and(|n| n.eq_ignore_ascii_case("index.html"))) {
        we_web_shim(p);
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

// ------------------------------------------------------------------ сцены Wallpaper Engine

/// проигрыватель сцен Подоконника 5.x (WebGL: слои, параллакс от мыши, эффекты, частицы, текст) — запасной
const SCENE_PLAYER: &str = include_str!("scene.html");
/// 6.1.4: основной проигрыватель сцен, как в 5.x, — WebWallGL (MIT): эффекты и шейдеры Wallpaper Engine,
/// частицы, SceneScript, анимации, «куклы», встроенные файлы Wallpaper Engine (util/white, solidlayer…).
/// Не справился со сценой — сам переходит на запасной scene.html.
const WWGL_PAGE: &str = include_str!("wwgl.html");
const WWGL_JS: &str = include_str!("third_party/webwallgl/webwallgl.global.min.js");
const WWGL_LICENSE: &str = include_str!("third_party/webwallgl/LICENSE");
/// большой scene.pkg (от 20 МБ) распаковываем рядом, в эту папку (без точки в начале: такие папки
/// защищённый протокол файлов мог бы и не отдать): WebWallGL берёт файлы по одному и не держит
/// в памяти весь пакет (у сцен с видео это сотни МБ) — как в 5.x
const SCENE_UNPACKED: &str = "pk-unpacked";
const SCENE_UNPACK_MIN: u64 = 20 * 1024 * 1024;
/// метка: в этой папке — сцена, страницу для неё делаем мы
const SCENE_MARK: &str = ".pk-scene";

/// папка сцены: project.json с "type": "scene" или scene.pkg / scene.json
fn scene_root(files: &[PathBuf]) -> Option<PathBuf> {
    for p in files {
        let name = p.file_name()?.to_string_lossy().to_ascii_lowercase();
        if name == "project.json"
            && let Ok(t) = std::fs::read_to_string(p)
            && let Ok(v) = serde_json::from_str::<serde_json::Value>(t.trim_start_matches('\u{feff}'))
            && v["type"].as_str().is_some_and(|k| k.eq_ignore_ascii_case("scene"))
        {
            return p.parent().map(Path::to_path_buf);
        }
    }
    files
        .iter()
        .find(|p| p.file_name().is_some_and(|n| n.eq_ignore_ascii_case("scene.pkg") || n.eq_ignore_ascii_case("scene.json")))
        .and_then(|p| p.parent().map(Path::to_path_buf))
}

/// масштаб сцен (как «Масштаб сцен» в 5.x): 0 — авто, 1 — заполнить, 2 — целиком, 3 — растянуть
fn scene_fit() -> &'static str {
    match super::wall_seasons::get().scene_fit {
        1 => "cover",
        2 => "fit",
        3 => "stretch",
        _ => "auto",
    }
}

/// проигрыватели (wwgl.html — основной, scene.html — запасной) и index.html, который открывает основной с нужными
/// настройками. 6.1.4: 60 кадров/с, как в 5.x (было 30 — сцены дёргались).
fn write_scene_page(root: &Path) -> Result<()> {
    if scene_big_pkg(root).is_some() && !scene_unpacked(root) {
        if let Err(e) = unpack_scene(root) {
            // не вышло (место на диске, битый пакет) — сцена играет из пакета, как раньше
            log::warn!("Подоконник: не получилось распаковать сцену {}: {e}", root.display());
            let _ = std::fs::remove_dir_all(root.join(SCENE_UNPACKED));
        }
    }
    std::fs::write(root.join("scene.html"), SCENE_PLAYER)?;
    std::fs::write(root.join("wwgl.html"), WWGL_PAGE)?;
    std::fs::write(root.join("webwallgl.global.min.js"), WWGL_JS)?;
    std::fs::write(root.join("webwallgl-LICENSE.txt"), WWGL_LICENSE)?;
    std::fs::write(root.join("index.html"), scene_index(root))?;
    std::fs::write(root.join(SCENE_MARK), "")?;
    Ok(())
}

fn scene_index(root: &Path) -> String {
    let udir = if scene_unpacked(root) { format!("&udir={SCENE_UNPACKED}") } else { String::new() };
    format!(
        "<!doctype html><meta charset=\"utf-8\"><title>Подоконник — сцена</title>\
         <script>location.replace(\"wwgl.html?dir=.&muted=1&fps=60&text=1&fit={}{udir}\");</script>",
        scene_fit()
    )
}

/// страница сцены устарела: другой проигрыватель или его нет (сцены, добавленные до 6.1.4), большой пакет ещё
/// не распакован
fn scene_page_stale(root: &Path) -> bool {
    let same = |name: &str, want: &str| std::fs::read_to_string(root.join(name)).ok().as_deref() == Some(want);
    !(same("scene.html", SCENE_PLAYER) && same("wwgl.html", WWGL_PAGE) && same("index.html", &scene_index(root)))
        || std::fs::metadata(root.join("webwallgl.global.min.js")).map(|m| m.len()).ok() != Some(WWGL_JS.len() as u64)
        || (scene_big_pkg(root).is_some() && !scene_unpacked(root))
}

/// пакет сцены (имя — из project.json, как у Wallpaper Engine), если он большой
fn scene_big_pkg(root: &Path) -> Option<PathBuf> {
    let base = std::fs::read_to_string(root.join("project.json"))
        .ok()
        .and_then(|t| serde_json::from_str::<serde_json::Value>(t.trim_start_matches('\u{feff}')).ok())
        .and_then(|v| v["file"].as_str().map(|f| f.to_string()))
        .and_then(|f| f.strip_suffix(".json").map(str::to_string))
        .filter(|b| !b.is_empty() && !b.contains(['/', '\\', ':']))
        .unwrap_or_else(|| "scene".into());
    let mut pkg = root.join(format!("{base}.pkg"));
    if !pkg.is_file() {
        pkg = root.join("scene.pkg");
    }
    let size = std::fs::metadata(&pkg).ok()?.len();
    (size >= SCENE_UNPACK_MIN).then_some(pkg)
}

fn scene_unpacked(root: &Path) -> bool {
    root.join(SCENE_UNPACKED).join(".done").is_file()
}

/// распаковать пакет сцены в `pk-unpacked` (формат Wallpaper Engine: версия, оглавление, данные)
fn unpack_scene(root: &Path) -> Result<()> {
    use std::io::{Read, Seek, SeekFrom};
    let pkg = scene_big_pkg(root).ok_or("нет пакета")?;
    let (base, entries) = scene_pkg_entries(&mut std::io::BufReader::new(std::fs::File::open(&pkg)?))?;
    let dir = root.join(SCENE_UNPACKED);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir)?;
    let mut f = std::fs::File::open(&pkg)?;
    for (name, off, size) in &entries {
        let out = dir.join(name);
        if let Some(parent) = out.parent() {
            std::fs::create_dir_all(parent)?;
        }
        f.seek(SeekFrom::Start(base + *off as u64))?;
        let mut o = std::fs::File::create(&out)?;
        let copied = std::io::copy(&mut (&mut f).take(*size as u64), &mut o)?;
        if copied != *size as u64 {
            return Err("пакет обрезан".into());
        }
    }
    std::fs::write(dir.join(".done"), "")?;
    log::info!("Подоконник: сцена распакована ({} файлов), так меньше памяти: {}", entries.len(), root.display());
    Ok(())
}

/// оглавление пакета: где начинаются данные и файлы (имя, смещение, размер). Пакет чужой: никаких «..»,
/// дисков и абсолютных путей
fn scene_pkg_entries(r: &mut impl std::io::Read) -> Result<(u64, Vec<(String, u32, u32)>)> {
    fn u32_(r: &mut impl std::io::Read) -> Result<u32> {
        let mut b = [0u8; 4];
        r.read_exact(&mut b)?;
        Ok(u32::from_le_bytes(b))
    }
    let n = u32_(r)?;
    if n >= 64 {
        return Err("не пакет сцены".into());
    }
    let mut ver = vec![0u8; n as usize];
    r.read_exact(&mut ver)?;
    let cnt = u32_(r)?;
    if cnt >= 100_000 {
        return Err("не пакет сцены".into());
    }
    let mut pos = 8 + n as u64;
    let mut out = Vec::with_capacity(cnt as usize);
    for _ in 0..cnt {
        let ln = u32_(r)?;
        if ln == 0 || ln > 1024 {
            return Err("битое оглавление".into());
        }
        let mut nb = vec![0u8; ln as usize];
        r.read_exact(&mut nb)?;
        let name = String::from_utf8_lossy(&nb).replace('\\', "/");
        if name.starts_with('/') || name.contains("..") || name.contains(':') {
            return Err("недопустимое имя в пакете".into());
        }
        let (off, size) = (u32_(r)?, u32_(r)?);
        pos += 12 + ln as u64;
        out.push((name, off, size));
    }
    Ok((pos, out))
}

/// поменяли масштаб сцен или вышел новый проигрыватель — переписать страницы всех сцен
pub fn refresh_scenes() {
    for e in walkdir::WalkDir::new(SEELEN_COMMON.user_wallpapers_path()).max_depth(5).into_iter().flatten() {
        if e.file_name() == SCENE_MARK
            && let Some(root) = e.path().parent()
        {
            let _ = write_scene_page(root);
        }
    }
}

/// при запуске: проигрыватель сцен обновился (6.1.4: звук для сцен-эквалайзеров) — переписать страницы
/// тех сцен, у которых он старый
pub fn refresh_stale_scenes() {
    for e in walkdir::WalkDir::new(SEELEN_COMMON.user_wallpapers_path()).max_depth(5).into_iter().flatten() {
        if e.file_name() == SCENE_MARK
            && let Some(root) = e.path().parent()
            && scene_page_stale(root)
        {
            let _ = write_scene_page(root);
        }
    }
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
        if to.join("podscene.js").exists() {
            studio_bridge(&to);
        }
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
    apply_inner(id, true)
}

/// то же, но мониторы со своими обоями не трогать (смена обоев по временам года)
pub fn apply_keep_monitors(id: &str) -> Result<()> {
    apply_inner(id, false)
}

fn apply_inner(id: &str, clear_monitors: bool) -> Result<()> {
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
        if clear_monitors {
            for m in s.monitors_v3.values_mut() {
                m.wallpaper_collection = None;
            }
        }
        state
    });
    FULL_STATE.load().write_settings()?;
    // видео больше экрана — облегчить в фоне
    super::video_lite::check_current();
    Ok(())
}

/// Подоконник 6.0.9: свои обои на одном мониторе. У монитора — своя подборка «Подоконник · монитор»
/// (номер подборки постоянный, считается от номера монитора), остальные мониторы не меняются.
pub fn apply_on(id: &str, monitor: Option<String>) -> Result<()> {
    let Some(mid) = monitor.filter(|m| !m.is_empty()) else {
        return apply(id);
    };
    let wid: seelen_core::resource::WallpaperId = id.to_string().into();
    if RESOURCES.wallpapers.get_sync(&wid).is_none() {
        return Err("wallpaper not found".into());
    }
    let cid = monitor_collection_id(&mid);
    FULL_STATE.rcu(|state| {
        let mut state = state.cloned();
        let s = &mut state.settings;
        match s.wallpaper_collections.iter_mut().find(|c| c.id == cid) {
            Some(c) => c.wallpapers = vec![wid.clone()],
            None => s.wallpaper_collections.push(WallpaperCollection {
                id: cid,
                name: "Подоконник · монитор".into(),
                wallpapers: vec![wid.clone()],
                hidden: true,
            }),
        }
        s.by_widget.wall.enabled = true;
        s.monitors_v3
            .entry(seelen_core::system_state::MonitorId(mid.clone()))
            .or_default()
            .wallpaper_collection = Some(cid);
        state
    });
    FULL_STATE.load().write_settings()?;
    super::video_lite::check_current();
    Ok(())
}

/// какие обои стоят на каждом мониторе отдельно: номер монитора → номер обоев
pub fn per_monitor() -> std::collections::HashMap<String, String> {
    let state = FULL_STATE.load();
    let s = &state.settings;
    let mut out = std::collections::HashMap::new();
    for (mid, cfg) in &s.monitors_v3 {
        let Some(cid) = cfg.wallpaper_collection else { continue };
        if let Some(w) = s.wallpaper_collections.iter().find(|c| c.id == cid).and_then(|c| c.wallpapers.first()) {
            out.insert(mid.0.clone(), w.to_string());
        }
    }
    out
}

fn monitor_collection_id(mid: &str) -> uuid::Uuid {
    // FNV-1a 128 бит от номера монитора — одна и та же подборка для одного монитора
    let mut h: u128 = 0x6c62272e07bb014262b821756295c58d;
    for b in "podokonnik-monitor:".bytes().chain(mid.bytes()) {
        h ^= b as u128;
        h = h.wrapping_mul(0x0000000001000000000000000000013B);
    }
    uuid::Builder::from_u128(h).with_variant(uuid::Variant::RFC4122).with_version(uuid::Version::Random).into_uuid()
}

/// обои, которые сейчас стоят: ("video" | "image" | "web", файл) — для заставки
pub fn current_file() -> Option<(String, PathBuf)> {
    let state = FULL_STATE.load();
    let s = &state.settings;
    if !s.by_widget.wall.enabled {
        return None;
    }
    let cid = s.by_widget.wall.default_collection?;
    let col = s.wallpaper_collections.iter().find(|c| c.id == cid)?;
    let wid = col.wallpapers.first()?;
    let wp = RESOURCES.wallpapers.get_sync(wid)?;
    let dir = wp.metadata.directory().ok()?;
    let kind = match wp.r#type {
        WallpaperKind::Video => Some("video"),
        WallpaperKind::Image => Some("image"),
        WallpaperKind::Web => Some("web"),
        _ => None,
    };
    if let (Some(kind), Some(name)) = (kind, wp.filename.as_ref()) {
        let file = dir.join(name);
        if file.exists() {
            return Some((kind.to_string(), file));
        }
    }
    // Подоконник 6.1.4: у слоёных обоев и обоев-плеера нет одного файла — заставка была тёмной.
    // Показываем хотя бы их картинку-превью.
    let thumb = dir.join(wp.thumbnail_filename.as_ref()?);
    thumb.exists().then(|| ("image".to_string(), thumb))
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

/// Подоконник 6.1.4: мост между программой и обоями из Студии (курсор, пауза, звук, частота кадров) — см. файл.
const STUDIO_BRIDGE: &str = include_str!("studio_bridge.js");
const STUDIO_BRIDGE_MARK: &str = "pk-studio-bridge3";

/// страница обоев из Студии с нынешним мостом: мосты прошлых версий убираем, новый ставим перед движком.
/// None — менять нечего или это не обои из Студии
fn with_studio_bridge(html: &str) -> Option<String> {
    let engine = html.find("<script src=\"podscene.js\"")?;
    let bridge = format!("<script>{STUDIO_BRIDGE}</script>\n");
    if html[..engine].ends_with(&bridge) {
        return None;
    }
    let mut out = html.to_string();
    for mark in ["pk-mouse-bridge", STUDIO_BRIDGE_MARK] {
        while let Some(at) = out.find(&format!("<script>/*{mark}")) {
            let end = at + out[at..].find("</script>")? + "</script>".len();
            let end = end + usize::from(out[end..].starts_with('\n'));
            out.replace_range(at..end, "");
        }
    }
    let engine = out.find("<script src=\"podscene.js\"")?;
    out.insert_str(engine, &bridge);
    Some(out)
}

fn studio_bridge(folder: &Path) {
    let p = folder.join("index.html");
    let Ok(html) = std::fs::read_to_string(&p) else { return };
    if let Some(out) = with_studio_bridge(&html) {
        crate::utils::atomic_write_file(&p, out.as_bytes()).log_error();
    }
}

/// при запуске: обновить мост в обоях из Студии — и своих, и скачанных из каталога
pub fn fix_studio_wallpapers() {
    let Ok(dir) = std::fs::read_dir(folder()) else { return };
    for e in dir.flatten() {
        for folder in [e.path(), e.path().join("files")] {
            if folder.join("podscene.js").exists() {
                studio_bridge(&folder);
            }
        }
    }
}

// ------------------------------------------------------------------ веб-обои Wallpaper Engine

/// Подоконник 6.1.4: JS-API Wallpaper Engine для обоев типа «web» (настройки, звук, музыка, мышь)
const WE_WEB_SHIM: &str = include_str!("we_web.js");
const WE_WEB_MARK: &str = "pk-we-shim";

/// настройки обоев из project.json рядом со страницей — только если это обои Wallpaper Engine типа «web»
fn we_web_props(dir: &Path) -> Option<serde_json::Value> {
    let t = std::fs::read_to_string(dir.join("project.json")).ok()?;
    let v: serde_json::Value = serde_json::from_str(t.trim_start_matches('\u{feff}')).ok()?;
    if !v["type"].as_str().is_some_and(|k| k.eq_ignore_ascii_case("web")) {
        return None;
    }
    let props = &v["general"]["properties"];
    Some(if props.is_object() { props.clone() } else { serde_json::json!({}) })
}

/// куда вставить скрипт: после `<meta charset>` (кодировку браузер ищет в первых 1024 байтах — её не
/// отодвигаем), иначе сразу после `<head>` / `<html>`; None — в самое начало
fn we_web_insert_at(html: &str) -> Option<usize> {
    let lower = html.to_ascii_lowercase();
    let tag_end = |from: usize| lower[from..].find('>').map(|j| from + j + 1);
    let mut i = 0;
    while let Some(k) = lower[i..].find("<meta") {
        let at = i + k;
        let end = tag_end(at)?;
        let tag = &lower[at..end];
        if tag.contains("charset") {
            return Some(end);
        }
        i = end;
    }
    for name in ["<head", "<html"] {
        let mut i = 0;
        while let Some(k) = lower[i..].find(name) {
            let at = i + k;
            let next = lower.as_bytes().get(at + name.len()).copied().unwrap_or(b'>');
            // `<head>`, а не `<header>`
            if next == b'>' || next.is_ascii_whitespace() {
                return tag_end(at);
            }
            i = at + name.len();
        }
    }
    None
}

/// вставить API в страницу обоев. Страница — в нашей копии обоев, но файл может быть жёсткой ссылкой на
/// файл в папке Wallpaper Engine: его не переписываем, а подменяем новым (запись во временный и rename)
fn we_web_shim(page: &Path) {
    let Some(dir) = page.parent() else { return };
    let Some(props) = we_web_props(dir) else { return };
    let Ok(mut html) = std::fs::read_to_string(page) else { return };
    let json = serde_json::to_string(&props).unwrap_or_else(|_| "{}".into()).replace("</", "<\\/");
    let tag = format!("<script>{}</script>", WE_WEB_SHIM.replace("__PK_PROPS__", &json));
    if html.contains(&tag) {
        return;
    }
    // 6.1.4: API прошлой версии (без наведения, паузы и звука видео) — заменяем новым
    if let Some(start) = html.find(&format!("<script>/*{WE_WEB_MARK}"))
        && let Some(len) = html[start..].find("</script>")
    {
        html.replace_range(start..start + len + "</script>".len(), "");
    } else if html.contains(WE_WEB_MARK) {
        return;
    }
    let out = match we_web_insert_at(&html) {
        Some(i) => format!("{}{tag}{}", &html[..i], &html[i..]),
        None => format!("{tag}{html}"),
    };
    let tmp = page.with_extension("html.pk-tmp");
    if std::fs::write(&tmp, out).is_err() || std::fs::rename(&tmp, page).is_err() {
        let _ = std::fs::remove_file(&tmp);
        log::warn!("Подоконник: не получилось добавить API Wallpaper Engine в {}", page.display());
    }
}

/// при запуске: API Wallpaper Engine — и в веб-обои, добавленные прошлыми версиями
pub fn fix_we_web_wallpapers() {
    let Ok(dir) = std::fs::read_dir(folder()) else { return };
    for e in dir.flatten() {
        let mut stack = vec![(e.path().join("files"), 0u8)];
        while let Some((d, depth)) = stack.pop() {
            let Ok(rd) = std::fs::read_dir(&d) else { continue };
            for f in rd.flatten() {
                let p = f.path();
                if p.is_dir() {
                    if depth < 3 {
                        stack.push((p, depth + 1));
                    }
                } else if f.file_name().to_string_lossy().eq_ignore_ascii_case("index.html") {
                    we_web_shim(&p);
                }
            }
        }
    }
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
            if import_dir(&e.path()).await {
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

/// сцены Wallpaper Engine из 5.x (папки в `packs`) — их 6.0.5 ещё не умел, поэтому отдельной меткой
pub async fn import_scenes_from_5x() {
    let Some(base) = std::env::var_os("LOCALAPPDATA").map(|d| PathBuf::from(d).join("Sugrob")) else { return };
    let marker = SEELEN_COMMON.user_wallpapers_path().join(".podokonnik-imported-scenes");
    if marker.exists() || !base.exists() {
        return;
    }
    let mut n = 0;
    for sub in ["packs", "unpacked"] {
        let Ok(rd) = std::fs::read_dir(base.join(sub)) else { continue };
        for e in rd.flatten() {
            let src = e.path();
            let mut files = Vec::new();
            for f in walkdir::WalkDir::new(&src).max_depth(4).into_iter().flatten().take(5000) {
                if f.file_type().is_file() {
                    files.push(f.into_path());
                }
            }
            if scene_root(&files).is_some() && import_dir(&src).await {
                n += 1;
            }
        }
    }
    let _ = std::fs::create_dir_all(SEELEN_COMMON.user_wallpapers_path());
    let _ = std::fs::write(&marker, format!("{n}"));
    if n > 0 {
        RESOURCES.emit_wallpapers();
        log::info!("Подоконник: перенесено сцен из 5.x: {n}");
    }
}

/// папка обоев 5.x → своя папка обоев Seelen (копия в `files`)
async fn import_dir(src: &Path) -> bool {
    if !src.is_dir() {
        return false;
    }
    let raw = src.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let Ok(name) = resource_name("catalog", &format!("old{raw}")) else { return false };
    let to = SEELEN_COMMON.user_wallpapers_path().join(&name);
    if to.exists() || copy_dir(src, &to.join("files")).is_err() {
        return false;
    }
    register_files_dir(&to, &name, &raw).await
}

/// в `to/files` уже лежат обои: найти, что это (сцена, страница, видео, картинка), и записать metadata.yml
async fn register_files_dir(to: &Path, name: &str, raw: &str) -> bool {
    let raw = raw.to_string();
    let Some((kind, rel)) = detect(&to.join("files")) else {
        let _ = std::fs::remove_dir_all(&to);
        return false;
    };
    // превью: preview.jpg / preview.gif рядом с обоями
    let dir = Path::new(&rel).parent().map(|p| p.to_string_lossy().replace('\\', "/")).unwrap_or_default();
    let thumb = ["preview.jpg", "preview.png", "preview.gif"].iter().find_map(|f| {
        let r = if dir.is_empty() { format!("files/{f}") } else { format!("files/{dir}/{f}") };
        to.join(&r).exists().then_some(r)
    });
    let title = std::fs::read_to_string(to.join("files").join(&dir).join("project.json"))
        .ok()
        .and_then(|t| serde_json::from_str::<serde_json::Value>(t.trim_start_matches('\u{feff}')).ok())
        .and_then(|v| v["title"].as_str().map(|s| s.chars().take(80).collect::<String>()))
        .filter(|t| !t.is_empty())
        .unwrap_or(raw);
    let w = Wallpaper {
        id: format!("@user/{name}").into(),
        metadata: ResourceMetadata {
            display_name: ResourceText::En(title),
            internal: InternalResourceMetadata { path: to.join("metadata.yml"), ..Default::default() },
            ..Default::default()
        },
        r#type: kind,
        filename: Some(format!("files/{rel}")),
        thumbnail_filename: thumb,
        ..Default::default()
    };
    if w.save().await.is_ok() {
        let _ = RESOURCES.load(&ResourceKind::Wallpaper, &to).await;
        return true;
    }
    false
}

/// Подоконник 6.0.9: как copy_dir, но файлы — жёсткими ссылками, если на том же диске (обои Wallpaper Engine
/// бывают по полгигабайта — так они не занимают место второй раз); на другом диске — копия
fn link_or_copy_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)?.flatten() {
        let p = e.path();
        let t = to.join(e.file_name());
        if p.is_dir() {
            link_or_copy_dir(&p, &t)?;
        } else if std::fs::hard_link(&p, &t).is_err() {
            std::fs::copy(&p, &t)?;
        }
    }
    Ok(())
}

// ------------------------------------------------------------------ свои обои: файл, zip, папка

/// Подоконник 6.0.9: «Добавить файл» — видео, картинка, zip-архив (обои Wallpaper Engine, веб-обои,
/// архив с видео) или папка с обоями. Возвращает id новых обоев.
pub async fn add_local(path: PathBuf) -> Result<String> {
    let ext = ext_of(&path);
    let is_zip = ext == "zip"
        || std::fs::File::open(&path)
            .ok()
            .and_then(|mut f| {
                use std::io::Read;
                let mut b = [0u8; 4];
                f.read_exact(&mut b).ok().map(|_| b == *b"PK\x03\x04")
            })
            .unwrap_or(false);
    let stem = path
        .file_stem()
        .or_else(|| path.file_name())
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "Обои".into());
    let name = format!("pk-loc-{}", crate::utils::date_based_hex_id());
    let to = SEELEN_COMMON.user_wallpapers_path().join(&name);

    if path.is_dir() {
        let (src, to2) = (path.clone(), to.join("files"));
        tokio::task::spawn_blocking(move || link_or_copy_dir(&src, &to2)).await.map_err(|e| e.to_string())??;
    } else if is_zip {
        let (zip, to2) = (path.clone(), to.join("files"));
        tokio::task::spawn_blocking(move || unzip(&zip, &to2)).await.map_err(|e| e.to_string())??;
    } else if Wallpaper::SUPPORTED_VIDEOS.contains(&ext.as_str()) || Wallpaper::SUPPORTED_IMAGES.contains(&ext.as_str()) {
        let w = Wallpaper::create_from_file(&path, &to, true).await?;
        return Ok(w.id.to_string());
    } else {
        return Err("unsupported wallpaper file".into());
    }

    if to.join("files").join("podscene.js").exists() {
        studio_bridge(&to.join("files"));
    }
    if register_files_dir(&to, &name, &stem).await {
        Ok(format!("@user/{name}"))
    } else {
        let _ = tokio::fs::remove_dir_all(&to).await;
        Err("unsupported wallpaper: no video, picture, scene or web page inside".into())
    }
}

/// окно выбора: файлы (видео, картинки, zip) или папка; новые обои добавляются, последние — ставятся
pub fn pick_and_add(folder: bool) {
    use tauri_plugin_dialog::DialogExt;
    let dialog = crate::app::get_app_handle().dialog().file().set_title("Подоконник — добавить обои");
    let done = |paths: Vec<PathBuf>| {
        crate::get_tokio_handle().spawn(async move {
            let mut last = None;
            for p in paths {
                match add_local(p.clone()).await {
                    Ok(id) => last = Some(id),
                    Err(e) => log::warn!("обои {}: {e}", p.display()),
                }
            }
            RESOURCES.emit_wallpapers();
            if let Some(id) = last {
                apply(&id).ok();
            }
        });
    };
    if folder {
        dialog.pick_folder(move |picked| {
            let paths: Vec<PathBuf> = picked.and_then(|p| p.into_path().ok()).into_iter().collect();
            done(paths);
        });
    } else {
        let mut all: Vec<&str> = Vec::new();
        all.extend(Wallpaper::SUPPORTED_VIDEOS);
        all.extend(Wallpaper::SUPPORTED_IMAGES);
        all.push("zip");
        dialog
            .add_filter("Обои", &all)
            .add_filter("Видео", &Wallpaper::SUPPORTED_VIDEOS)
            .add_filter("Картинки", &Wallpaper::SUPPORTED_IMAGES)
            .add_filter("Архив zip", &["zip"])
            .pick_files(move |picked| {
                let paths: Vec<PathBuf> =
                    picked.unwrap_or_default().into_iter().filter_map(|p| p.into_path().ok()).collect();
                done(paths);
            });
    }
}

// ------------------------------------------------------------------ импорт из Wallpaper Engine

/// папки Steam-библиотек (основная и из libraryfolders.vdf)
fn steam_libraries() -> Vec<PathBuf> {
    let mut libs: Vec<PathBuf> = Vec::new();
    #[cfg(windows)]
    {
        use winreg::RegKey;
        use winreg::enums::HKEY_CURRENT_USER;
        if let Ok(k) = RegKey::predef(HKEY_CURRENT_USER).open_subkey("Software\\Valve\\Steam")
            && let Ok(p) = k.get_value::<String, _>("SteamPath")
        {
            libs.push(PathBuf::from(p.replace('/', "\\")));
        }
    }
    for base in [r"C:\Program Files (x86)\Steam", r"C:\Program Files\Steam"] {
        libs.push(PathBuf::from(base));
    }
    let mut more = Vec::new();
    for l in &libs {
        if let Ok(t) = std::fs::read_to_string(l.join("steamapps").join("libraryfolders.vdf")) {
            for line in t.lines() {
                let line = line.trim();
                if let Some(rest) = line.strip_prefix("\"path\"") {
                    let v = rest.trim().trim_matches('"').replace("\\\\", "\\");
                    more.push(PathBuf::from(v));
                }
            }
        }
    }
    libs.extend(more);
    let mut seen = std::collections::HashSet::new();
    libs.into_iter()
        .filter(|p| p.is_dir())
        .filter(|p| seen.insert(p.to_string_lossy().to_lowercase()))
        .collect()
}

/// все обои Wallpaper Engine на компьютере: подписки из Мастерской и свои проекты
fn we_folders() -> Vec<(String, PathBuf)> {
    let mut out = Vec::new();
    for lib in steam_libraries() {
        let ws = lib.join("steamapps").join("workshop").join("content").join("431960");
        let we = lib.join("steamapps").join("common").join("wallpaper_engine").join("projects");
        for (tag, dir) in [("ws", ws), ("my", we.join("myprojects")), ("def", we.join("defaultprojects"))] {
            let Ok(rd) = std::fs::read_dir(&dir) else { continue };
            for e in rd.flatten() {
                let p = e.path();
                if p.join("project.json").exists() {
                    let id = format!("{tag}{}", e.file_name().to_string_lossy());
                    out.push((id, p));
                }
            }
        }
    }
    out
}

fn we_name(id: &str) -> String {
    let clean: String = id.chars().filter(|c| c.is_ascii_alphanumeric()).take(40).collect::<String>().to_ascii_lowercase();
    format!("pk-we-{clean}")
}

/// список обоев Wallpaper Engine для окна импорта
pub fn we_list() -> serde_json::Value {
    let items: Vec<serde_json::Value> = we_folders()
        .into_iter()
        .filter_map(|(id, dir)| {
            let t = std::fs::read_to_string(dir.join("project.json")).ok()?;
            let v: serde_json::Value = serde_json::from_str(t.trim_start_matches('\u{feff}')).ok()?;
            let kind = v["type"].as_str().unwrap_or("").to_ascii_lowercase();
            // программы (application) Подоконник не запускает
            if !["video", "scene", "web"].contains(&kind.as_str()) {
                return None;
            }
            let preview = v["preview"].as_str().map(|p| dir.join(p)).filter(|p| p.exists());
            Some(serde_json::json!({
                "id": id,
                "title": v["title"].as_str().unwrap_or("Без названия"),
                "kind": kind,
                "preview": preview.map(|p| p.to_string_lossy().to_string()),
                "imported": SEELEN_COMMON.user_wallpapers_path().join(we_name(&id)).join("metadata.yml").exists(),
            }))
        })
        .collect();
    serde_json::Value::Array(items)
}

/// перенести выбранные обои Wallpaper Engine (файлы — жёсткими ссылками, если можно)
pub async fn we_import(ids: Vec<String>) -> Result<u32> {
    let all = we_folders();
    let mut n = 0;
    for id in ids {
        let Some((_, src)) = all.iter().find(|(i, _)| *i == id) else { continue };
        let name = we_name(&id);
        let to = SEELEN_COMMON.user_wallpapers_path().join(&name);
        if to.join("metadata.yml").exists() {
            continue;
        }
        let _ = std::fs::remove_dir_all(&to);
        let (src2, to2) = (src.clone(), to.join("files"));
        let ok = tokio::task::spawn_blocking(move || link_or_copy_dir(&src2, &to2)).await.is_ok_and(|r| r.is_ok());
        if ok && register_files_dir(&to, &name, &id).await {
            n += 1;
        } else {
            let _ = std::fs::remove_dir_all(&to);
        }
    }
    if n > 0 {
        RESOURCES.emit_wallpapers();
    }
    Ok(n)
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
    fn studio_page_gets_one_fresh_bridge() {
        let page = "<body>\n<script src=\"scene.js\"></script>\n<script src=\"podscene.js\"></script>\n";
        let old = format!("{page}<script>/*pk-mouse-bridge*/addEventListener(\"message\",f);</script></body>");
        let new = with_studio_bridge(&old).unwrap();
        assert!(!new.contains("pk-mouse-bridge"));
        assert_eq!(new.matches(STUDIO_BRIDGE_MARK).count(), 1);
        assert!(new.find(STUDIO_BRIDGE_MARK) < new.find("podscene.js\""));
        assert!(new.ends_with("<script src=\"podscene.js\"></script>\n</body>"));
        // второй раз менять нечего
        assert_eq!(with_studio_bridge(&new), None);
        // мост чуть другой сборки — заменяем, а не добавляем второй
        let stale = new.replace("var HEAVY", "var OLD");
        assert_eq!(with_studio_bridge(&stale).unwrap(), new);
        assert_eq!(with_studio_bridge("<html></html>"), None);
    }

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
    studio_bridge(&folder);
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
