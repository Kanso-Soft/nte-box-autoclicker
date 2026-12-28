use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=assets/app.rc");
    println!("cargo:rerun-if-changed=assets/app_test.rc");
    println!("cargo:rerun-if-changed=assets/app.ico");
    println!("cargo:rerun-if-changed=assets/app.manifest");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let target_env = env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    let is_release = env::var("PROFILE").as_deref() == Ok("release");

    // The program runs elevated from a user-writable folder, so its imported DLLs are
    // resolved from System32 only, never from the folder next to the exe. /DEPENDENTLOADFLAG
    // is an MSVC link.exe feature with no GNU-ld equivalent, so a release build for any other
    // Windows target_env (e.g. x86_64-pc-windows-gnu) has no DLL search-order hardening and
    // must not be distributed. Refuse it unless explicitly overridden for local testing.
    if target_env == "msvc" {
        println!("cargo:rustc-link-arg-bin=nte-history-clicker=/DEPENDENTLOADFLAG:0x800");
    } else if is_release && env::var_os("NTE_ALLOW_UNHARDENED_RELEASE").is_none() {
        panic!(
            "Release build for target_env={target_env:?} has no DLL search-order hardening \
             (/DEPENDENTLOADFLAG is MSVC-only) and must not be distributed. Set \
             NTE_ALLOW_UNHARDENED_RELEASE=1 to build it anyway for local testing only."
        );
    }

    let out_dir = match env::var_os("OUT_DIR") {
        Some(dir) => PathBuf::from(dir),
        None => return,
    };
    let manifest_dir = match env::var_os("CARGO_MANIFEST_DIR") {
        Some(dir) => PathBuf::from(dir),
        None => return,
    };
    let rc_name = if is_release { "app.rc" } else { "app_test.rc" };
    let rc_file = manifest_dir.join("assets").join(rc_name);
    let res_file = out_dir.join("app.res");

    if let Some((compiler, kind)) = find_resource_compiler() {
        let mut cmd = Command::new(&compiler);
        match kind {
            CompilerKind::MsvcRc => {
                cmd.arg("/nologo").arg("/fo").arg(&res_file).arg(&rc_file);
            }
            CompilerKind::LlvmRc => {
                cmd.arg("/fo").arg(&res_file).arg(&rc_file);
            }
            CompilerKind::Windres => {
                cmd.arg("-i")
                    .arg(&rc_file)
                    .arg("-O")
                    .arg("coff")
                    .arg("-o")
                    .arg(&res_file);
            }
        }
        match cmd.status() {
            Ok(status) if status.success() && res_file.exists() => {
                if target_env == "msvc" && is_release {
                    println!("cargo:rustc-link-arg-bin=nte-history-clicker=/MANIFEST:NO");
                }
                println!(
                    "cargo:rustc-link-arg-bin=nte-history-clicker={}",
                    res_file.display()
                );
            }
            Ok(status) => {
                if target_env == "msvc" && is_release {
                    println!("cargo:rustc-link-arg-bin=nte-history-clicker=/MANIFEST:EMBED");
                    println!(
                        "cargo:rustc-link-arg-bin=nte-history-clicker=/MANIFESTUAC:level='requireAdministrator' uiAccess='false'"
                    );
                }
                println!(
                    "cargo:warning=Resource compiler {} exited with {status}; falling back to linker UAC manifest.",
                    compiler.display()
                );
            }
            Err(err) => {
                if target_env == "msvc" && is_release {
                    println!("cargo:rustc-link-arg-bin=nte-history-clicker=/MANIFEST:EMBED");
                    println!(
                        "cargo:rustc-link-arg-bin=nte-history-clicker=/MANIFESTUAC:level='requireAdministrator' uiAccess='false'"
                    );
                }
                println!(
                    "cargo:warning=Failed to run resource compiler {}: {err}; falling back to linker UAC manifest.",
                    compiler.display()
                );
            }
        }
    } else {
        if is_release && env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
            println!("cargo:rustc-link-arg-bin=nte-history-clicker=/MANIFEST:EMBED");
            println!(
                "cargo:rustc-link-arg-bin=nte-history-clicker=/MANIFESTUAC:level='requireAdministrator' uiAccess='false'"
            );
        }
        println!(
            "cargo:warning=No Windows resource compiler found; falling back to linker UAC manifest."
        );
    }
}

#[derive(Clone, Copy)]
enum CompilerKind {
    MsvcRc,
    LlvmRc,
    Windres,
}

fn find_resource_compiler() -> Option<(PathBuf, CompilerKind)> {
    let target_env = env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    if target_env == "gnu" {
        if let Some(p) = find_on_path(&["x86_64-w64-mingw32-windres.exe", "windres.exe", "windres"])
        {
            return Some((p, CompilerKind::Windres));
        }
    }

    if let Some(p) = find_on_path(&["rc.exe"]) {
        return Some((p, CompilerKind::MsvcRc));
    }

    if let Some(p) = find_windows_kit_rc() {
        return Some((p, CompilerKind::MsvcRc));
    }

    if let Some(p) = find_on_path(&["llvm-rc.exe", "llvm-rc"]) {
        return Some((p, CompilerKind::LlvmRc));
    }

    let default_llvm_rc = PathBuf::from(r"C:\Program Files\LLVM\bin\llvm-rc.exe");
    if default_llvm_rc.is_file() {
        return Some((default_llvm_rc, CompilerKind::LlvmRc));
    }

    None
}

fn find_on_path(names: &[&str]) -> Option<PathBuf> {
    let path_var = env::var_os("PATH")?;
    for dir in env::split_paths(&path_var) {
        for name in names {
            let candidate = dir.join(name);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

fn find_windows_kit_rc() -> Option<PathBuf> {
    let arch = match env::var("CARGO_CFG_TARGET_ARCH").as_deref() {
        Ok("x86") => "x86",
        Ok("aarch64") => "arm64",
        _ => "x64",
    };

    let base = Path::new(r"C:\Program Files (x86)\Windows Kits\10\bin");
    let entries = std::fs::read_dir(base).ok()?;
    let mut versions: Vec<PathBuf> = entries
        .filter_map(|e| e.ok().map(|entry| entry.path()))
        .filter(|p| p.is_dir())
        .collect();
    versions.sort();
    versions.reverse();

    for ver in versions {
        let rc = ver.join(arch).join("rc.exe");
        if rc.is_file() {
            return Some(rc);
        }
    }
    None
}
