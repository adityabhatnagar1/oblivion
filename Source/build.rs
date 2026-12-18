use std::{env, process::Command};
fn main() {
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
