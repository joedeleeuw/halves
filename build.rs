use std::{env, path::PathBuf, process::Command};

fn main() {
    println!("cargo:rerun-if-changed=tiling");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let status = Command::new("blood")
        .current_dir("tiling")
        .args([
            "build",
            "tiling",
            "--release",
            "--emit",
            "staticlib",
            "--emit-header",
        ])
        .arg(out.join("tiling.h"))
        .arg("-o")
        .arg(out.join("libtiling.a"))
        .status()
        .expect("Install Blood to build Halves");
    assert!(
        status.success(),
        "Blood failed to compile the window tiling library"
    );
    println!("cargo:rustc-link-search=native={}", out.display());
    println!("cargo:rustc-link-lib=static=tiling");
    println!("cargo:rerun-if-changed=src/macos.m");
    cc::Build::new()
        .file("src/macos.m")
        .include(out)
        .flag("-fobjc-arc")
        .compile("windows");
    println!("cargo:rustc-link-lib=framework=AppKit");
    println!("cargo:rustc-link-lib=framework=ApplicationServices");
}
