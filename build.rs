use std::env;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=assets/deskdo.ico");
    println!("cargo:rerun-if-changed=assets/deskdo.rc");
    println!("cargo:rerun-if-changed=assets/deskdo.manifest");

    let target_os = env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    if target_os != "windows" {
        return;
    }

    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR not set"));
    let target_env = env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();

    if target_env == "gnu" {
        // Cross-compiling from Linux or native MinGW on Windows
        let windres_candidates = [
            "x86_64-w64-mingw32-windres",
            "windres",
        ];
        let obj_path = out_dir.join("deskdo_icon.o");
        for tool in windres_candidates {
            if let Ok(status) = Command::new(tool)
                .args(["assets/deskdo.rc", "-O", "coff", "-o"])
                .arg(&obj_path)
                .status()
            {
                if status.success() {
                    println!("cargo:rustc-link-arg={}", obj_path.display());
                    return;
                }
            }
        }
        println!("cargo:warning=windres not found; Windows .exe icon resource skipped");
    } else if target_env == "msvc" {
        // Native Windows MSVC build (e.g. GitHub Actions windows-latest)
        let res_path = out_dir.join("deskdo_icon.res");
        if let Ok(status) = Command::new("rc.exe")
            .args(["/fo"])
            .arg(&res_path)
            .arg("assets/deskdo.rc")
            .status()
        {
            if status.success() {
                println!("cargo:rustc-link-arg={}", res_path.display());
                return;
            }
        }
        println!("cargo:warning=rc.exe not found; Windows .exe icon resource skipped");
    }
}
