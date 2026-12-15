fn main() {
    // les ordres que la pàgina pot cridar (pont.rs); capabilities/default.json diu quines té permeses cada app
    tauri_build::try_build(
        tauri_build::Attributes::new()
            .app_manifest(tauri_build::AppManifest::new().commands(&["busca", "idioma", "obte", "obre"])),
    )
    .expect("tauri-build");
}
