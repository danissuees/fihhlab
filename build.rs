use std::env;
use std::path::PathBuf;
use std::process::Command;

fn find_msvc_rc() -> Option<PathBuf> {
    if Command::new("rc.exe").arg("/?").output().is_ok() {
        return Some(PathBuf::from("rc.exe"));
    }
    let kits_bin = PathBuf::from(r"C:\Program Files (x86)\Windows Kits\10\bin");
    if let Ok(entries) = std::fs::read_dir(&kits_bin) {
        let mut versions: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_dir())
            .collect();
        versions.sort();
        for dir in versions.into_iter().rev() {
            let candidate = dir.join("x64").join("rc.exe");
            if candidate.exists() {
                return Some(candidate);
            }
        }
    }
    let direct = kits_bin.join("x64").join("rc.exe");
    if direct.exists() {
        return Some(direct);
    }
    None
}

fn main() {
    println!("cargo:rerun-if-changed=fihhlab.rc");
    println!("cargo:rerun-if-changed=fihhlab.manifest");
    println!("cargo:rerun-if-changed=assets/fihhlab.ico");

    let target_os = env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    if target_os != "windows" {
        return;
    }

    let target_env = env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());

    if target_env == "msvc" {
        let res_file = out_dir.join("fihhlab.res");
        if let Some(rc_bin) = find_msvc_rc() {
            let status = Command::new(&rc_bin)
                .args(["/nologo", "/fo"])
                .arg(&res_file)
                .arg("fihhlab.rc")
                .status();
            if let Ok(st) = status {
                if st.success() {
                    println!("cargo:rustc-link-arg={}", res_file.display());
                    return;
                }
            }
        }
        println!("cargo:warning=rc.exe failed or not found; Windows icon/manifest omitted");
        return;
    }

    let res_obj = out_dir.join("fihhlab_res.o");
    let mut compiled = false;
    for tool in ["x86_64-w64-mingw32-windres", "windres"] {
        if let Ok(st) = Command::new(tool)
            .args(["fihhlab.rc", "-O", "coff", "-o"])
            .arg(&res_obj)
            .status()
        {
            if st.success() {
                println!("cargo:rustc-link-arg={}", res_obj.display());
                compiled = true;
                break;
            }
        }
    }
    if !compiled {
        println!("cargo:warning=windres not found; Windows manifest/version info omitted");
    }
}
