//! Подоконник 6.1.4: резервная копия настроек — один zip-файл, который можно перенести на другой компьютер
//! или вернуть после переустановки Windows.
//!
//! В копию идут настройки и маленькие файлы состояния (док, панель, «Пуск», виджеты, эффекты, музыка, курсоры,
//! свои темы и плагины). Большое и личное не берём: обои, паки значков и звуков (их можно скачать заново),
//! историю буфера обмена.

use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};

/// метка внутри архива: по ней узнаём свою копию
const MANIFEST: &str = "podokonnik-backup.json";
/// папки целиком мимо копии (обои и паки скачиваются заново, ebm ставится сама)
const SKIP_DIRS: &[&str] = &["wallpapers", "iconpacks", "soundpacks", "logs", "cache", "ebm"];
/// …но свои значки (выбранные из файлов) — это настройка, их берём
const KEEP_DIRS: &[&str] = &["iconpacks/__user_custom_icons"];
/// файлы мимо копии: личное и то, что относится только к этому компьютеру
const SKIP_FILES: &[&str] =
    &["clipboard_history.bin", "integrity.stamp", "webview-crash.txt", "video-lite-failed.txt"];
/// один файл больше — это уже не настройка
const MAX_FILE: u64 = 4 * 1024 * 1024;

type Result<T> = std::result::Result<T, String>;

/// путь (относительно папки данных, через «/») не входит в копию
fn skipped(rel: &str) -> bool {
    let low = rel.to_ascii_lowercase();
    if KEEP_DIRS.iter().any(|k| low.starts_with(&format!("{k}/"))) {
        return false;
    }
    let mut parts: Vec<&str> = low.split('/').collect();
    let name = parts.pop().unwrap_or_default();
    if parts.iter().any(|p| SKIP_DIRS.contains(p)) || SKIP_FILES.contains(&name) {
        return true;
    }
    [".tmp", ".pk-tmp", ".lock", ".log", ".part"].iter().any(|x| name.ends_with(x))
}

/// что попадёт в копию: пути относительно папки данных (через «/»)
pub fn select(root: &Path) -> Vec<String> {
    let mut out = Vec::new();
    walk(root, root, &mut out);
    out.sort();
    out
}

fn walk(root: &Path, dir: &Path, out: &mut Vec<String>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        let Ok(meta) = e.metadata() else { continue };
        let Ok(rel) = p.strip_prefix(root) else { continue };
        let rel = rel.to_string_lossy().replace('\\', "/");
        if meta.is_dir() {
            // в папку заходим, если в ней может быть что-то нужное
            if !skipped(&format!("{rel}/x")) || KEEP_DIRS.iter().any(|k| k.starts_with(&rel.to_ascii_lowercase())) {
                walk(root, &p, out);
            }
            continue;
        }
        if meta.len() <= MAX_FILE && !skipped(&rel) {
            out.push(rel);
        }
    }
}

/// сохранить копию в `dest`; вернуть, сколько файлов в ней
pub fn export(root: &Path, dest: &Path, version: &str) -> Result<usize> {
    let files = select(root);
    let tmp = dest.with_extension("zip.part");
    let f = std::fs::File::create(&tmp).map_err(|e| e.to_string())?;
    let mut z = zip::ZipWriter::new(f);
    let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    let manifest = serde_json::json!({ "app": "Podokonnik", "version": version, "files": files.len() });
    z.start_file(MANIFEST, opts).map_err(|e| e.to_string())?;
    z.write_all(manifest.to_string().as_bytes()).map_err(|e| e.to_string())?;
    for rel in &files {
        let Ok(data) = std::fs::read(root.join(rel)) else { continue };
        z.start_file(rel.as_str(), opts).map_err(|e| e.to_string())?;
        z.write_all(&data).map_err(|e| e.to_string())?;
    }
    z.finish().map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, dest).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        e.to_string()
    })?;
    Ok(files.len())
}

/// путь из архива — только внутрь папки данных (никаких «..», дисков и корня)
fn safe_rel(name: &str) -> Option<PathBuf> {
    let p = Path::new(name);
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            Component::Normal(s) => out.push(s),
            Component::CurDir => {}
            _ => return None,
        }
    }
    (!out.as_os_str().is_empty()).then_some(out)
}

/// вернуть копию из `src` в папку данных; вернуть, сколько файлов записано
pub fn import(root: &Path, src: &Path) -> Result<usize> {
    let f = std::fs::File::open(src).map_err(|e| e.to_string())?;
    let mut z = zip::ZipArchive::new(f).map_err(|_| "not_backup".to_string())?;
    if z.by_name(MANIFEST).is_err() {
        return Err("not_backup".into());
    }
    let mut n = 0;
    for i in 0..z.len() {
        let mut e = z.by_index(i).map_err(|e| e.to_string())?;
        let name = e.name().to_string();
        if e.is_dir() || name == MANIFEST || e.size() > MAX_FILE {
            continue;
        }
        let Some(rel) = safe_rel(&name) else { continue };
        if skipped(&rel.to_string_lossy().replace('\\', "/")) {
            continue;
        }
        let mut data = Vec::new();
        e.read_to_end(&mut data).map_err(|e| e.to_string())?;
        let dest = root.join(&rel);
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        // через временный файл: оборванная запись не испортит настройку
        let tmp = dest.with_extension("pk-tmp");
        std::fs::write(&tmp, &data).map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, &dest).map_err(|e| e.to_string())?;
        n += 1;
    }
    Ok(n)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree(root: &Path) {
        let w = |p: &str, d: &[u8]| {
            let p = root.join(p);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, d).unwrap();
        };
        w("settings.json", b"{\"a\":1}");
        w("podokonnik/fx.json", b"{}");
        w("podokonnik/ebm/ExplorerBlurMica.dll", b"MZ");
        w("data/seelen-weg/state.yml", b"left: []");
        w("wallpapers/x/video.mp4", b"big");
        w("clipboard_history.bin", b"secret");
        w("themes/@user/my/metadata.yml", b"id: x");
        w("iconpacks/__podokonnik_icons/a.png", b"png");
        w("iconpacks/__user_custom_icons/metadata.yml", b"id: u");
        w("data/seelen-apps-menu/index.log", b"log");
        w("podokonnik/video-lite-failed.txt", b"1");
    }

    #[test]
    fn round_trip_keeps_settings_and_skips_heavy_and_private() {
        let base = std::env::temp_dir().join(format!("pk-backup-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let (a, b) = (base.join("a"), base.join("b"));
        tree(&a);
        let sel = select(&a);
        assert_eq!(
            sel,
            vec![
                "data/seelen-weg/state.yml",
                "iconpacks/__user_custom_icons/metadata.yml",
                "podokonnik/fx.json",
                "settings.json",
                "themes/@user/my/metadata.yml"
            ]
        );
        let zip = base.join("copy.zip");
        assert_eq!(export(&a, &zip, "6.1.4").unwrap(), 5);
        std::fs::create_dir_all(&b).unwrap();
        assert_eq!(import(&b, &zip).unwrap(), 5);
        assert!(b.join("iconpacks/__user_custom_icons/metadata.yml").exists());
        assert_eq!(std::fs::read(b.join("settings.json")).unwrap(), b"{\"a\":1}");
        assert!(!b.join("clipboard_history.bin").exists());
        assert!(!b.join("wallpapers").exists());
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn rejects_foreign_zip_and_unsafe_paths() {
        assert!(safe_rel("../evil.txt").is_none());
        assert!(safe_rel("C:/Windows/x").is_none() || cfg!(not(windows)));
        assert!(safe_rel("/etc/passwd").is_none());
        assert_eq!(safe_rel("data/a.yml"), Some(PathBuf::from("data/a.yml")));
        let base = std::env::temp_dir().join(format!("pk-backup-foreign-{}", std::process::id()));
        std::fs::create_dir_all(&base).unwrap();
        let zip = base.join("other.zip");
        {
            let mut z = zip::ZipWriter::new(std::fs::File::create(&zip).unwrap());
            z.start_file("settings.json", zip::write::SimpleFileOptions::default()).unwrap();
            z.write_all(b"{}").unwrap();
            z.finish().unwrap();
        }
        assert_eq!(import(&base, &zip).unwrap_err(), "not_backup");
        let _ = std::fs::remove_dir_all(&base);
    }
}
