//! Значки для панели (дока), «Пуска» и меню Seelen. Они рисуют значки программ не из ярлыков, а из
//! паков значков Seelen, поэтому поменянные ярлыки там не видны. Делаем из тех же значков свой пак
//! `@user/podokonnik-icons` (путь ярлыка, путь программы и имя .exe → PNG) и ставим его первым.
//! «Вернуть стандартные» — пак выключаем и удаляем.

use std::collections::HashSet;
use std::path::PathBuf;

use seelen_core::{
    resource::{IconPackId, ResourceKind, SluResource},
    state::{Icon, IconPack, IconPackEntry, UniqueIconPackEntry},
};

use crate::{error::Result, resources::RESOURCES, state::FULL_STATE, utils::constants::SEELEN_COMMON};

const PACK_ID: &str = "@user/podokonnik-icons";
const PACK_FOLDER: &str = "__podokonnik_icons";

fn pack_dir() -> PathBuf {
    SEELEN_COMMON.user_icons_path().join(PACK_FOLDER)
}

/// одна программа: ярлык, куда он ведёт, и наш .ico
pub struct Item {
    pub link: String,
    pub target: String,
    pub ico: String,
    /// 6.1.4: имя .exe, которым программа работает на самом деле (Discord: ярлык ведёт на Update.exe
    /// с `--processStart Discord.exe` — в доке окно от Discord.exe). Пусто — берём имя из `target`
    pub exe: String,
    /// 6.1.4: приложения из Microsoft Store и с AppUserModelID («Калькулятор», «Проводник», Edge…) —
    /// у них нет своего ярлыка, в «Пуске» и доке их ищут по umid
    pub umid: Option<String>,
}

fn hash(s: &str) -> String {
    let mut h: u32 = 2166136261;
    for c in s.to_lowercase().encode_utf16() {
        h ^= c as u32;
        h = h.wrapping_mul(16777619);
    }
    format!("{h:08x}")
}

/// .ico → .png (самый крупный кадр)
fn ico_to_png(ico: &str, out: &std::path::Path) -> bool {
    if out.exists() {
        return true;
    }
    let Ok(bytes) = std::fs::read(ico) else { return false };
    let Ok(img) = image::load_from_memory(&bytes) else { return false };
    // в доке и «Пуске» значок не больше 64 пикселей — 128 хватает и для 200% масштаба,
    // а памяти в каждом окне занимает вчетверо меньше, чем 256
    let img = if img.width() > 128 { img.resize(128, 128, image::imageops::FilterType::Lanczos3) } else { img };
    img.to_rgba8().save_with_format(out, image::ImageFormat::Png).is_ok()
}

fn icon(rel: String) -> Icon {
    Icon { base: Some(rel), light: None, dark: None, mask: None, is_aproximately_square: true }
}

fn unique(path: String, rel: &str) -> IconPackEntry {
    IconPackEntry::Unique(UniqueIconPackEntry {
        umid: None,
        path: Some(PathBuf::from(path)),
        redirect: None,
        icon: Some(icon(rel.to_string())),
        source_mtime: None,
    })
}

/// системные программы-«носители»: через них запускается что угодно — ни по пути, ни по имени не подменяем
fn host_exe(name: &str) -> bool {
    matches!(
        name,
        "explorer.exe" | "cmd.exe" | "powershell.exe" | "pwsh.exe" | "rundll32.exe" | "msiexec.exe" | "wscript.exe"
            | "cscript.exe" | "mshta.exe" | "control.exe" | "javaw.exe" | "java.exe" | "python.exe" | "pythonw.exe"
    )
}

/// общие имена .exe у разных программ (Steam, лаунчеры, Update.exe у Squirrel): по одному имени не подменяем,
/// а по полному пути — можно (6.1.4: раньше и путь пропускали, и у Steam и Discord в доке оставались старые значки)
fn generic_exe(name: &str) -> bool {
    matches!(name, "update.exe" | "steam.exe" | "launcher.exe" | "uninstall.exe" | "unins000.exe")
}

pub async fn apply(items: Vec<Item>) -> Result<()> {
    let dir = pack_dir();
    let entries = tokio::task::spawn_blocking({
        let dir = dir.clone();
        move || {
            let icons = dir.join("icons");
            let _ = std::fs::remove_dir_all(&dir);
            let _ = std::fs::create_dir_all(&icons);
            let mut entries: Vec<IconPackEntry> = Vec::new();
            let mut seen: HashSet<String> = HashSet::new();
            // одно имя или один путь .exe с разными значками (Steam у разных игр) — такой ключ не подменяем
            let mut by_key: std::collections::HashMap<String, String> = std::collections::HashMap::new();
            let mut clash: HashSet<String> = HashSet::new();
            let file_name = |t: &str| t.rsplit(['\\', '/']).next().unwrap_or_default().to_lowercase();
            let exe_name = |it: &Item| -> String {
                let e = it.exe.trim().to_lowercase();
                if e.ends_with(".exe") { e } else { file_name(&it.target) }
            };
            for it in items.iter().filter(|it| it.umid.is_none()) {
                let ico = it.ico.to_lowercase();
                let t = it.target.trim().to_lowercase();
                let mut keys = vec![exe_name(it)];
                if t.ends_with(".exe") {
                    keys.push(t);
                }
                for k in keys.into_iter().filter(|k| k.ends_with(".exe")) {
                    match by_key.get(&k) {
                        Some(i) if i != &ico => {
                            clash.insert(k);
                        }
                        _ => {
                            by_key.insert(k, ico.clone());
                        }
                    }
                }
            }
            for it in items {
                let rel = format!("icons/{}-128.png", hash(&it.ico));
                if !ico_to_png(&it.ico, &dir.join(&rel)) {
                    continue;
                }
                if let Some(umid) = it.umid.clone().filter(|u| !u.is_empty()) {
                    if seen.insert(format!("umid:{}", umid.to_lowercase())) {
                        entries.push(IconPackEntry::Unique(UniqueIconPackEntry {
                            umid: Some(umid),
                            path: None,
                            redirect: None,
                            icon: Some(icon(rel.clone())),
                            source_mtime: None,
                        }));
                    }
                    continue;
                }
                let mut add = |p: String| {
                    if !p.is_empty() && seen.insert(p.to_lowercase()) {
                        entries.push(unique(p, &rel));
                    }
                };
                add(it.link.clone());
                let t = it.target.trim().to_string();
                let tl = t.to_lowercase();
                if tl.ends_with(".exe") {
                    let n = file_name(&tl);
                    if !host_exe(&n) && !clash.contains(&tl) {
                        add(t.clone());
                    }
                }
                let n = exe_name(&it);
                if n.ends_with(".exe") && !host_exe(&n) && !generic_exe(&n) && !clash.contains(&n) {
                    add(n);
                }
            }
            entries
        }
    })
    .await
    .map_err(|e| e.to_string())?;

    if entries.is_empty() {
        return remove().await;
    }
    let mut pack = IconPack { id: PACK_ID.into(), entries, ..Default::default() };
    pack.metadata.internal.path = dir.clone();
    pack.save().await?;
    RESOURCES.load(&ResourceKind::IconPack, &dir).await?;

    // последний в списке — главный (Seelen смотрит паки с конца)
    let pack_id: IconPackId = PACK_ID.into();
    FULL_STATE.rcu(|state| {
        let mut state = state.cloned();
        state.settings.active_icon_packs.retain(|id| id != &pack_id);
        state.settings.active_icon_packs.push(pack_id.clone());
        state
    });
    FULL_STATE.load().write_settings()?;
    RESOURCES.emit_icon_packs();
    Ok(())
}

pub async fn remove() -> Result<()> {
    let dir = pack_dir();
    let pack_id: IconPackId = PACK_ID.into();
    let active = FULL_STATE.load().settings.active_icon_packs.contains(&pack_id);
    if active {
        FULL_STATE.rcu(|state| {
            let mut state = state.cloned();
            state.settings.active_icon_packs.retain(|id| id != &pack_id);
            state
        });
        FULL_STATE.load().write_settings()?;
    }
    if dir.exists() {
        RESOURCES.unload(&ResourceKind::IconPack, &dir);
        let _ = tokio::fs::remove_dir_all(&dir).await;
    }
    RESOURCES.emit_icon_packs();
    Ok(())
}
