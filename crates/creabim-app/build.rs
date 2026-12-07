//! Records the commit and the day the app was built, for About CreaBIM,
//! and on Windows gives the .exe its icon: the weaver and its nest.

use std::process::Command;

fn main() {
    let commit = Command::new("git")
        .args(["rev-parse", "--short", "HEAD"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_else(|| "unknown".into());
    // the build day, as days since 1970, turned into a date by the app
    let day = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() / 86_400)
        .unwrap_or(0);
    println!("cargo:rustc-env=CREABIM_COMMIT={commit}");
    println!("cargo:rustc-env=CREABIM_BUILD_DAY={day}");
    println!("cargo:rerun-if-changed=../../.git/HEAD");
    println!("cargo:rerun-if-changed=../../.git/refs/heads");
    println!("cargo:rerun-if-changed=assets/logo/creabim.ico");
    exe_icon();
    revit_addin();
}

/// CreaBIM's add-in for Revit (tools/revit-addin), built by CI for the
/// Revit versions it names and taken into the program, so Manage ›
/// Element library can install it (and an update of the program brings
/// its new version). `CREABIM_REVIT_ADDIN` is the folder with one
/// sub-folder a version (`R2027/CreaBim.RevitExport.dll`); unset (a
/// local build), the program has none.
fn revit_addin() {
    println!("cargo:rerun-if-env-changed=CREABIM_REVIT_ADDIN");
    let out = std::path::PathBuf::from(std::env::var("OUT_DIR").expect("cargo sets OUT_DIR"));
    let mut items = vec![];
    if let Some(dir) = std::env::var_os("CREABIM_REVIT_ADDIN") {
        let dir = std::path::PathBuf::from(dir);
        for year in 2020..=2040u32 {
            let dll = dir.join(format!("R{year}")).join("CreaBim.RevitExport.dll");
            if dll.is_file() {
                println!("cargo:rerun-if-changed={}", dll.display());
                let to = out.join(format!("revit-addin-{year}.dll"));
                std::fs::copy(&dll, &to).expect("copy the Revit add-in");
                items.push(format!(
                    "({year}, include_bytes!(concat!(env!(\"OUT_DIR\"), \"/revit-addin-{year}.dll\")) as &[u8])"
                ));
            }
        }
    }
    let code = format!(
        "/// The add-in for Revit of each Revit version it was built for.\npub const BUILT: &[(u32, &[u8])] = &[{}];\n",
        items.join(", ")
    );
    std::fs::write(out.join("revit_addin.rs"), code).expect("write revit_addin.rs");
}

#[cfg(windows)]
fn exe_icon() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/logo/creabim.ico");
        // who made it, in the .exe's Properties › Details
        res.set("ProductName", "CreaBIM");
        res.set("FileDescription", "CreaBIM, open-source BIM modeller");
        res.set("CompanyName", "Regis Benoit Brice Nde Tene");
        res.set(
            "LegalCopyright",
            "Copyright 2026 Regis Benoit Brice Nde Tene. GPL-3.0-or-later.",
        );
        res.set("OriginalFilename", "CreaBIM.exe");
        if let Err(e) = res.compile() {
            println!("cargo:warning=the .exe icon was not embedded: {e}");
        }
    }
}

#[cfg(not(windows))]
fn exe_icon() {}
