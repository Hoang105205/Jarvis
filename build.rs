use std::{env, path::PathBuf, process::Command};
fn main() {
    println!("cargo:rerun-if-changed=assets/desktop.manifest");
    if env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        println!("cargo:rustc-link-arg=/MANIFEST:NO");
    }
    let root = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap());
    println!("cargo:rerun-if-changed=assets/Jarvis.ico");
    println!("cargo:rerun-if-changed=assets/windows.rc");
    let gnu = env::var("CARGO_CFG_TARGET_ENV").unwrap() == "gnu";
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join(if gnu {
        "brand.o"
    } else {
        "brand.res"
    });
    let mut rc = Command::new(if gnu { "windres" } else { "rc.exe" });
    if gnu {
        rc.args(["windows.rc", "-O", "coff", "-o"]).arg(&out);
    } else {
        rc.args(["/nologo", "/fo"]).arg(&out).arg("windows.rc");
    }
    assert!(
        rc.current_dir(root.join("assets"))
            .status()
            .expect("Windows resources")
            .success()
    );
    println!("cargo:rustc-link-arg={}", out.display());
}
