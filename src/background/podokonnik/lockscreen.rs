//! Подоконник 6.1.4: картинка обоев — на экран блокировки Windows (Параметры → Персонализация → Экран
//! блокировки → «Фото»). Экран блокировки понимает не все форматы и не любые размеры, поэтому картинку
//! перекладываем в JPEG до 4K в папку программы — каждый раз под новым именем: Windows помнит картинку по пути.

use std::time::{SystemTime, UNIX_EPOCH};

use windows::Storage::StorageFile;
use windows::System::UserProfile::LockScreen;
use windows::core::HSTRING;

use crate::error::Result;
use crate::utils::constants::SEELEN_COMMON;

/// src — картинка (jpg, png, webp, bmp, gif — первый кадр)
pub fn set(src: &str) -> Result<()> {
    let img = image::open(src).map_err(|e| format!("картинка не открылась: {e}"))?;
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
