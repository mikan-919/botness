//! - Windows 向け: Common Controls v6（gpui が使う TaskDialogIndirect はここにしか無い）と DPI 対応を宣言する
//!   マニフェストを実行ファイルに埋め込む。gpui 自身の build.rs は Windows 上でビルドしたときしか埋め込まない。
//! - BOTNESS_EMBED_DIR を指定すると、そこにある Linux 版の botnessd と botness-runner を実行ファイルに埋め込む。
//!   Windows 版は初回の起動時にこれを WSL に置いて起動する（src/local.rs）。リリースのビルドで使う。

fn main() {
    println!("cargo:rerun-if-changed=windows.manifest");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let manifest = std::path::Path::new(&std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("windows.manifest");
        println!("cargo:rustc-link-arg-bins=/MANIFEST:EMBED");
        println!("cargo:rustc-link-arg-bins=/MANIFESTINPUT:{}", manifest.display());
        println!("cargo:rustc-link-arg-bins=/MANIFESTUAC:NO");
    }

    println!("cargo:rerun-if-env-changed=BOTNESS_EMBED_DIR");
    let code = match std::env::var("BOTNESS_EMBED_DIR") {
        Ok(d) => {
            let d = std::fs::canonicalize(&d).unwrap_or_else(|e| panic!("BOTNESS_EMBED_DIR {d}: {e}"));
            let (daemon, runner) = (d.join("botnessd"), d.join("botness-runner"));
            for p in [&daemon, &runner] {
                assert!(p.is_file(), "{} is missing", p.display());
                println!("cargo:rerun-if-changed={}", p.display());
            }
            format!("pub const BUNDLE: Option<(&[u8], &[u8])> = Some((include_bytes!({daemon:?}), include_bytes!({runner:?})));\n")
        }
        Err(_) => "pub const BUNDLE: Option<(&[u8], &[u8])> = None;\n".to_string(),
    };
    std::fs::write(std::path::Path::new(&std::env::var("OUT_DIR").unwrap()).join("bundle.rs"), code).unwrap();
}
