//! Встраиваем установщик 6.x: путь — в переменной PODOKONNIK_SETUP (её ставит сборка на GitHub).
//! Без неё собирается «пустой» переходник: он только скажет, что установщика внутри нет.

fn main() {
    println!("cargo:rerun-if-env-changed=PODOKONNIK_SETUP");
    println!("cargo:rerun-if-env-changed=PODOKONNIK_SETUP_VERSION");
    let ver = std::env::var("PODOKONNIK_SETUP_VERSION").unwrap_or_default();
    println!("cargo:rustc-env=PODOKONNIK_SETUP_VERSION={ver}");
    println!("cargo:rerun-if-changed=app.rc");
    println!("cargo:rerun-if-changed=app.ico");
    let out = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("setup.bin");
    match std::env::var("PODOKONNIK_SETUP") {
        Ok(p) if !p.is_empty() => {
            println!("cargo:rerun-if-changed={p}");
            std::fs::copy(&p, &out).expect("PODOKONNIK_SETUP: файл установщика не найден");
        }
        _ => std::fs::write(&out, b"").unwrap(),
    }
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let _ = embed_resource::compile("app.rc", embed_resource::NONE);
    }
}
