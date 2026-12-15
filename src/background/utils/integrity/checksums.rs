use std::path::Path;

use rayon::iter::{IntoParallelIterator, ParallelIterator};
use slu_utils::checksums::{CheckSums, calculate_sha256};

use crate::error::Result;

use tauri::Manager;
use tauri_plugin_dialog::{DialogExt, MessageDialogKind};

/// Public key for minisign verification (same as updater)
const MINISIGN_PUBLIC_KEY: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IDQ4QjU1RUI0NEM0NzBERUIKUldUckRVZE10RjYxU0lpaERvdklYL05DVlg0Sk9EVngvaEgzZjMvU1NNemJTZXZ1K0dNVXU3ZkQK";

pub async fn ensure_bundle_files_integrity(app: &tauri::AppHandle) -> Result<()> {
    log::trace!("Validating bundle files integrity");

    let install_dir = app.path().resource_dir()?;
    let static_path = install_dir.join("static");

    let checksums_path = install_dir.join("SHA256SUMS");
    let signature_path = install_dir.join("SHA256SUMS.sig");

    if !signature_path.exists() {
        return Err("Signature file not found".into());
    }

    if !checksums_path.exists() {
        return Err("Checksums file not found".into());
    }

    // Skip signature validation in development mode.
    // Подоконник: подписи Seelen у наших сборок нет — проверяем только контрольные суммы файлов
    if false && !tauri::is_dev() {
        verify_external_signature(&checksums_path, &signature_path, MINISIGN_PUBLIC_KEY)?;
    }
    validate_directory_checksums(&static_path, &checksums_path).await?;

    Ok(())
}

async fn validate_directory_checksums(base_path: &Path, checksums_path: &Path) -> Result<()> {
    log::trace!("Validating checksums for {}", base_path.display());

    let checksums_content = tokio::fs::read(checksums_path).await?;
    let root = base_path.parent().unwrap().to_path_buf();
    let walk_path = base_path.to_path_buf();
    let files =
        tokio::task::spawn_blocking(move || crate::utils::collect_files(walk_path.as_path()))
            .await
            .map_err(|e| format!("Bundle files listing task failed: {e}"))?;

    // Подоконник 6.1.4: при каждом запуске программа читала и хешировала все свои файлы, держа их целиком
    // в памяти, — на слабом компьютере с жёстким диском это секунды до появления дока и десятки МБ памяти.
    // Теперь: если с прошлой успешной проверки ни один файл не поменялся (тот же список, размеры и время
    // изменения, тот же SHA256SUMS) — полную проверку не повторяем. Иначе — полная, но файлы читаются и
    // хешируются по одному, без хранения всего в памяти.
    let stamp = bundle_stamp(&files, &root, &checksums_content);
    let stamp_path = crate::utils::constants::SEELEN_COMMON
        .app_data_dir()
        .join("podokonnik")
        .join("integrity.stamp");
    if std::fs::read_to_string(&stamp_path).ok().as_deref() == Some(stamp.as_str()) {
        log::trace!("Bundle unchanged since the last check, skipping hashing");
        return Ok(());
    }

    let expected_checksums = CheckSums::parse(&checksums_content)?;

    // Hashing is CPU bound: each file is read and hashed on its own (at most a few files in memory at once)
    let hash_root = root.clone();
    let hashes = tokio::task::spawn_blocking(move || {
        files
            .into_par_iter()
            .filter_map(|path| {
                let content = std::fs::read(&path).ok()?;
                let hash = calculate_sha256(&content);
                Some((path, hash))
            })
            .collect::<Vec<_>>()
    })
    .await
    .map_err(|e| format!("Bundle files hashing task failed: {e}"))?;

    // Store checksums with the path relative to the bundle root
    let mut actual_checksums = CheckSums::new();
    for (path, hash) in hashes {
        let relative_path = path.strip_prefix(&hash_root).expect("Strip failed");
        actual_checksums.add_hash(hash, relative_path);
    }

    let diffs = expected_checksums.compare(&actual_checksums);
    if !diffs.is_empty() {
        log::error!("Checksums mismatch: {:#?}", diffs);
        let _ = std::fs::remove_file(&stamp_path);
        return Err("Checksums does not match".into());
    }

    if let Some(dir) = stamp_path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = std::fs::write(&stamp_path, stamp);
    log::trace!("All Checksums validated successfully");
    Ok(())
}

/// «отпечаток» набора файлов: пути, размеры и время изменения + сам SHA256SUMS
fn bundle_stamp(files: &[std::path::PathBuf], root: &Path, checksums: &[u8]) -> String {
    let mut list: Vec<String> = files
        .iter()
        .map(|p| {
            let meta = std::fs::metadata(p).ok();
            let len = meta.as_ref().map(|m| m.len()).unwrap_or(0);
            let mtime = meta
                .and_then(|m| m.modified().ok())
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_nanos())
                .unwrap_or(0);
            let rel = p.strip_prefix(root).unwrap_or(p).to_string_lossy().to_string();
            format!("{rel}|{len}|{mtime}")
        })
        .collect();
    list.sort();
    let mut data = list.join("\n").into_bytes();
    data.extend_from_slice(checksums);
    format!("v1:{}", calculate_sha256(&data))
}

fn verify_external_signature(file: &Path, signature_file: &Path, key_base64: &str) -> Result<()> {
    let checksums_content = std::fs::read(file)?;
    let signature_content = std::fs::read_to_string(signature_file)?;

    slu_utils::signature::verify_minisign(&checksums_content, &signature_content, key_base64)?;
    log::trace!("Signature verification successful for {}", file.display());
    Ok(())
}

pub fn show_bundle_integrity_dialog(app: &tauri::AppHandle) {
    app.dialog()
        .message(t!("runtime.files_integrity"))
        .title(t!("runtime.files_integrity_title"))
        .kind(MessageDialogKind::Error)
        .blocking_show();
}
