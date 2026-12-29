use std::path::PathBuf;

fn main() {
    let mut attrs = tauri_build::Attributes::new();
    // MinGW windres fails when the icon path contains non-ASCII characters (e.g. 中文路径).
    // Copy icon.ico into OUT_DIR (ASCII path) so Windows resource compilation always succeeds.
    if let Ok(out_dir) = std::env::var("OUT_DIR") {
        let src_ico = PathBuf::from("icons/icon.ico");
        let dst_ico = PathBuf::from(out_dir).join("fatfish_icon.ico");
        if src_ico.exists() && std::fs::copy(&src_ico, &dst_ico).is_ok() {
            let win_attrs = tauri_build::WindowsAttributes::new().window_icon_path(dst_ico);
            attrs = attrs.windows_attributes(win_attrs);
        }
    }
    tauri_build::try_build(attrs).expect("failed to run tauri-build");
}
