// The manifest says that no administrator is needed. Without it, Windows asks for one because of the word "Setup".
fn main() {
    println!("cargo:rerun-if-changed=app.manifest");
    let w = tauri_build::WindowsAttributes::new().app_manifest(include_str!("app.manifest"));
    tauri_build::try_build(tauri_build::Attributes::new().windows_attributes(w)).unwrap();
}
