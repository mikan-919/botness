//! Windows 向け: Common Controls v6（gpui が使う TaskDialogIndirect はここにしか無い）と DPI 対応を宣言する
//! マニフェストを実行ファイルに埋め込む。gpui 自身の build.rs は Windows 上でビルドしたときしか埋め込まない。

fn main() {
    println!("cargo:rerun-if-changed=windows.manifest");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let manifest = std::path::Path::new(&std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("windows.manifest");
        println!("cargo:rustc-link-arg-bins=/MANIFEST:EMBED");
        println!("cargo:rustc-link-arg-bins=/MANIFESTINPUT:{}", manifest.display());
        println!("cargo:rustc-link-arg-bins=/MANIFESTUAC:NO");
    }
}
