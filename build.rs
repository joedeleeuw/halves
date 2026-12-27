use std::{env, path::PathBuf, process::Command};

fn main() {
    println!("cargo:rerun-if-changed=geometry");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let status = Command::new("blood")
        .current_dir("geometry")
        .args([
            "build",
            "geometry",
            "--release",
            "--emit",
            "staticlib",
            "-o",
        ])
        .arg(out.join("libgeometry.a"))
        .status()
        .expect("Install Blood to build Halves");
    assert!(
        status.success(),
        "Blood failed to compile the window geometry library"
    );
    println!("cargo:rustc-link-search=native={}", out.display());
    println!("cargo:rustc-link-lib=static=geometry");
    println!("cargo:rerun-if-changed=src/macos.m");
    cc::Build::new()
        .file("src/macos.m")
        .flag("-fobjc-arc")
        .compile("windows");
    println!("cargo:rustc-link-lib=framework=AppKit");
    println!("cargo:rustc-link-lib=framework=ApplicationServices");
}
