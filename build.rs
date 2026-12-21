//! Optional zero-dependency build script to embed the Windows application icon
//! into `paws-on-screen.exe` using the Windows SDK resource compiler (`rc.exe`).
//!
//! If `rc.exe` is unavailable (for example when cross-compiling from Linux or
//! building without the Windows SDK), a warning is emitted and the build still
//! succeeds without an embedded icon resource.

use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let rc_file = Path::new("packaging/windows/paws-on-screen.rc");
    let ico_file = Path::new("packaging/windows/paws-on-screen.ico");
    println!("cargo:rerun-if-changed={}", rc_file.display());
    println!("cargo:rerun-if-changed={}", ico_file.display());

    if !rc_file.is_file() || !ico_file.is_file() {
        println!("cargo:warning=Windows icon resource files not found; skipping icon embedding");
        return;
    }

    let Some(rc_exe) = find_rc_exe() else {
        println!(
            "cargo:warning=rc.exe not found; building Windows executable without embedded icon"
        );
        return;
    };

    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR must be set"));
    let res_file = out_dir.join("paws-on-screen.res");

    let status = Command::new(&rc_exe)
        .args(["/nologo", "/i", "packaging/windows", "/fo"])
        .arg(&res_file)
        .arg(rc_file)
        .status();

    match status {
        Ok(s) if s.success() && res_file.is_file() => {
            println!("cargo:rustc-link-arg-bins={}", res_file.display());
        }
        Ok(s) => {
            println!(
                "cargo:warning=rc.exe exited with {s}; continuing without embedded Windows icon"
            );
        }
        Err(err) => {
            println!(
                "cargo:warning=failed to run {}: {err}; continuing without embedded Windows icon",
                rc_exe.display()
            );
        }
    }
}

fn find_rc_exe() -> Option<PathBuf> {
    if let Ok(status) = Command::new("rc.exe").arg("/?").output() {
        if !status.stdout.is_empty() || !status.stderr.is_empty() {
            return Some(PathBuf::from("rc.exe"));
        }
    }

    let arch_dir = match env::var("CARGO_CFG_TARGET_ARCH").as_deref() {
        Ok("aarch64") => "arm64",
        Ok("x86") => "x86",
        _ => "x64",
    };

    let pf86 = env::var_os("ProgramFiles(x86)").map(PathBuf::from)?;
    let kits_bin = pf86.join("Windows Kits").join("10").join("bin");
    let entries = std::fs::read_dir(kits_bin).ok()?;
    let mut versions: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    versions.sort();
    versions.reverse();

    for ver in versions {
        let candidate = ver.join(arch_dir).join("rc.exe");
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}
