//! Подоконник 6.1.4: крупная картинка живых и видео-обоев для «родных» обоев Windows. Программа зеркалит
//! текущие обои на рабочий стол Windows (их видно при запросе UAC, входе в систему и после выхода из программы),
//! и у видео и живых обоев туда шла обложка 640 px — на весь экран это мыло. Теперь — кадр из видео в полном
//! размере или самая крупная картинка-превью (до 4K), один раз на обои, в папке программы (не в папке обоев:
//! иначе каждый раз перезагружались бы все обои).

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use crate::error::Result;
use crate::utils::constants::SEELEN_COMMON;
use crate::utils::lock_free::TracedMutex;

/// сколько картинок держим (старые удаляем)
const KEEP: usize = 8;

/// обои, для которых картинка уже готовится
static MAKING: LazyLock<TracedMutex<HashSet<String>>> = LazyLock::new(|| TracedMutex::new(HashSet::new()));

/// готовая картинка для обоев `id` из файла `src` (видео или страница), если она уже есть
pub fn ready(id: &str, src: &Path) -> Option<PathBuf> {
    let p = path_for(id, src)?;
    p.is_file().then_some(p)
}

/// приготовить картинку в фоне; `done` — когда готова
pub fn make_in_background(id: &str, src: &Path, done: impl FnOnce() + Send + 'static) {
    let Some(out) = path_for(id, src) else { return };
    if out.is_file() || !MAKING.lock().insert(id.to_string()) {
        return;
    }
    let (id, src) = (id.to_string(), src.to_path_buf());
    std::thread::spawn(move || {
        let res = make(&src, &out);
        MAKING.lock().remove(&id);
        match res {
            Ok(()) => {
                log::info!("Подоконник: крупная картинка обоев для Windows готова: {id}");
                done();
            }
            Err(e) => log::warn!("Подоконник: крупная картинка обоев {id} не получилась: {e}"),
        }
    });
}

fn make(src: &Path, out: &Path) -> Result<()> {
    let img = super::lockscreen::source_image(src)?;
    let img = if img.width() > 3840 || img.height() > 2160 {
        img.resize(3840, 2160, image::imageops::FilterType::Lanczos3)
    } else {
        img
    };
    let dir = out.parent().ok_or("нет папки")?;
    std::fs::create_dir_all(dir)?;
    let tmp = out.with_extension("tmp");
    img.to_rgb8()
        .save_with_format(&tmp, image::ImageFormat::Jpeg)
        .map_err(|e| format!("картинка не сохранилась: {e}"))?;
    std::fs::rename(&tmp, out)?;
    prune(dir);
    Ok(())
}

/// имя картинки: обои и размер/время файла — поменяли файл, картинка новая
fn path_for(id: &str, src: &Path) -> Option<PathBuf> {
    let meta = std::fs::metadata(src).ok()?;
    let stamp = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let safe: String = id.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '_' }).collect();
    // v2: до этого у видео вместо кадра сохранялась маленькая обложка — готовим картинки заново
    Some(dir().join(format!("{safe}-{}-{stamp}-v2.jpg", meta.len())))
}

fn dir() -> PathBuf {
    SEELEN_COMMON.app_data_dir().join("podokonnik").join("posters")
}

/// оставить только последние KEEP картинок
fn prune(dir: &Path) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let mut files: Vec<(std::time::SystemTime, PathBuf)> = rd
        .flatten()
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .filter(|(_, p)| p.extension().is_some_and(|x| x == "jpg"))
        .collect();
    if files.len() <= KEEP {
        return;
    }
    files.sort_by(|a, b| b.0.cmp(&a.0));
    for (_, p) in files.into_iter().skip(KEEP) {
        let _ = std::fs::remove_file(p);
    }
}
