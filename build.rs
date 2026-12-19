use std::{env, process::Command};
fn main() {
    println!("cargo:rerun-if-changed=native");
    let mut native = cc::Build::new();
    native.file("native/preview.c").std("c11").opt_level(2);
    if env::var("CARGO_CFG_TARGET_OS").unwrap() == "windows" {
        native.file("native/desktop.c");
        println!("cargo:rustc-link-lib=user32");
        println!("cargo:rustc-link-lib=gdi32");
    }
    native.compile("ob_stab");
    if env::var("TARGET").unwrap() == "x86_64-pc-windows-gnu" {
        for f in [
            "assets/app.rc",
            "assets/Oblivion.ico",
            "assets/app.manifest",
        ] {
            println!("cargo:rerun-if-changed={f}");
        }
        let obj = format!("{}/res.o", env::var("OUT_DIR").unwrap());
        assert!(Command::new("x86_64-w64-mingw32-windres")
            .args(["assets/app.rc", "-O", "coff", "-o", &obj])
            .status()
            .unwrap()
            .success());
        println!("cargo:rustc-link-arg={obj}");
    }
}
