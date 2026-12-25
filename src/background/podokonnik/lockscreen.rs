//! Подоконник 6.1.4: картинка обоев — на экран блокировки Windows (Параметры → Персонализация → Экран
//! блокировки → «Фото»). Экран блокировки понимает не все форматы и не любые размеры, поэтому картинку
//! перекладываем в JPEG до 4K в папку программы — каждый раз под новым именем: Windows помнит картинку по пути.
//! У видео-обоев берём кадр из самого видео в полном размере, у живых — самую крупную картинку-превью
//! (маленькая обложка 640 px на весь экран блокировки — мыло).

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use windows::Foundation::TimeSpan;
use windows::Media::Editing::{MediaClip, MediaComposition, VideoFramePrecision};
use windows::Storage::StorageFile;
use windows::Storage::Streams::IRandomAccessStreamWithContentType;
use windows::System::UserProfile::LockScreen;
use windows::core::{HSTRING, Interface};

use crate::error::Result;
use crate::utils::constants::SEELEN_COMMON;
use crate::windows_api::WindowsApi;

const VIDEO_EXT: [&str; 7] = ["mp4", "webm", "mkv", "mov", "avi", "wmv", "m4v"];

/// src — картинка (jpg, png, webp, bmp, gif — первый кадр), видео или страница живых обоев
pub fn set(src: &str) -> Result<()> {
    let img = source_image(Path::new(src))?;
    let img = if img.width() > 3840 || img.height() > 2160 {
        img.resize(3840, 2160, image::imageops::FilterType::Lanczos3)
    } else {
        img
    };
    let dir = SEELEN_COMMON.app_data_dir().join("podokonnik").join("lockscreen");
    std::fs::create_dir_all(&dir)?;
    // прошлые картинки больше не нужны
    if let Ok(rd) = std::fs::read_dir(&dir) {
        for e in rd.flatten() {
            let _ = std::fs::remove_file(e.path());
        }
    }
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
    let out = dir.join(format!("lockscreen-{stamp}.jpg"));
    img.to_rgb8()
        .save_with_format(&out, image::ImageFormat::Jpeg)
        .map_err(|e| format!("картинка не сохранилась: {e}"))?;
    let file = StorageFile::GetFileFromPathAsync(&HSTRING::from(out.to_string_lossy().as_ref()))?.join()?;
    LockScreen::SetImageFileAsync(&file)?.join()?;
    Ok(())
}

pub(crate) fn source_image(p: &Path) -> Result<image::DynamicImage> {
    let ext = p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    if VIDEO_EXT.contains(&ext.as_str()) {
        return video_frame(p).or_else(|e| {
            log::warn!("кадр из видео не получился ({e}), беру превью");
            best_preview(p)
        });
    }
    if ext == "html" || ext == "htm" {
        return best_preview(p);
    }
    Ok(image::open(p).map_err(|e| format!("картинка не открылась: {e}"))?)
}

/// кадр видео в полном размере (до 4K): на трети ролика, но не дальше 3 секунд от начала
fn video_frame(p: &Path) -> Result<image::DynamicImage> {
    // WinRT не понимает прямые слэши, а у обоев путь вида «files/x.mp4»: кадр не получался никогда, и вместо него
    // бралась маленькая обложка
    let path = p.to_string_lossy().replace('/', "\\");
    let file = StorageFile::GetFileFromPathAsync(&HSTRING::from(path))?.join()?;
    let props = file.Properties()?.GetVideoPropertiesAsync()?.join()?;
    let (w, h) = (props.Width()? as f64, props.Height()? as f64);
    if w < 1.0 || h < 1.0 {
        return Err("у видео нет размера".into());
    }
    let k = (3840.0 / w).min(2160.0 / h).min(1.0);
    let (tw, th) = ((w * k).round() as i32, (h * k).round() as i32);
    let clip = MediaClip::CreateFromFileAsync(&file)?.join()?;
    let dur = clip.OriginalDuration()?.Duration;
    let at = TimeSpan { Duration: (dur / 3).clamp(0, 30_000_000) };
    let comp = MediaComposition::new()?;
    comp.Clips()?.Append(&clip)?;
    let stream = comp.GetThumbnailAsync(at, tw, th, VideoFramePrecision::NearestFrame)?.join()?;
    WindowsApi::stream_to_dynamic_image(stream.cast::<IRandomAccessStreamWithContentType>()?)
}

/// самая крупная картинка-превью: preview.* рядом с файлом обоев и обложка обоев (thumbnail.*) в их папке
fn best_preview(p: &Path) -> Result<image::DynamicImage> {
    let mut cands: Vec<PathBuf> = Vec::new();
    let is_pic = |q: &Path| {
        q.extension()
            .map(|e| matches!(e.to_string_lossy().to_lowercase().as_str(), "jpg" | "jpeg" | "png" | "webp" | "bmp" | "gif"))
            .unwrap_or(false)
    };
    let starts = |q: &Path, s: &str| q.file_stem().map(|n| n.to_string_lossy().to_lowercase() == s).unwrap_or(false);
    let mut dir = p.parent();
    // от папки файла вверх до папки обоев (там metadata.yml)
    for _ in 0..6 {
        let Some(d) = dir else { break };
        if let Ok(rd) = std::fs::read_dir(d) {
            for e in rd.flatten() {
                let q = e.path();
                if q.is_file() && is_pic(&q) && (starts(&q, "preview") || starts(&q, "thumbnail")) {
                    cands.push(q);
                }
            }
        }
        if d.join("metadata.yml").is_file() {
            break;
        }
        dir = d.parent();
    }
    let best = cands
        .into_iter()
        .filter_map(|q| image::image_dimensions(&q).ok().map(|(w, h)| (w as u64 * h as u64, q)))
        .max_by_key(|(area, _)| *area)
        .map(|(_, q)| q)
        .ok_or("у обоев нет картинки")?;
    Ok(image::open(&best).map_err(|e| format!("картинка не открылась: {e}"))?)
}
