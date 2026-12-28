//! Встраивает значок приложения в ресурсы `Tishora.exe`, чтобы он отображался
//! в Проводнике, на панели задач и в Диспетчере задач. На других платформах
//! ресурсы исполняемого файла не нужны, поэтому шаг пропускается.

fn main() {
    let manifest_dir = std::path::PathBuf::from(
        std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR is set by Cargo"),
    );
    let icon = manifest_dir.join("../icon.ico");
    println!("cargo:rerun-if-changed={}", icon.display());
    // Встроенный Client ID Spotify (необязательно): задаётся переменной окружения
    // TISHORA_SPOTIFY_CLIENT_ID при сборке и попадает в бинарник через option_env!.
    println!("cargo:rerun-if-env-changed=TISHORA_SPOTIFY_CLIENT_ID");

    #[cfg(windows)]
    embed_windows_resources(&icon);
}

/// Windows-only: иконка, имя файла и версия в PE-ресурсах `Tishora.exe`.
#[cfg(windows)]
fn embed_windows_resources(icon: &std::path::Path) {
    let icon = icon.to_str().expect("icon path is valid UTF-8");
    let version = std::env::var("CARGO_PKG_VERSION").unwrap_or_default();
    let mut res = winresource::WindowsResource::new();
    res.set_icon(icon);
    res.set("ProductName", "Tishora");
    res.set("FileDescription", "Tishora");
    res.set("OriginalFilename", "Tishora.exe");
    res.set("ProductVersion", &version);
    res.set("FileVersion", &version);
    res.compile()
        .expect("failed to embed icon.ico into Tishora.exe (check Windows SDK rc.exe)");
}
