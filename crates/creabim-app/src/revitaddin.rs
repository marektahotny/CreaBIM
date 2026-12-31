//! CreaBIM's add-in for Revit (tools/revit-addin), carried in the program
//! and installed from Manage › Element library: for every Revit on this
//! computer it was built for, its manifest into the current user's
//! `%APPDATA%\Autodesk\Revit\Addins\<year>` and the add-in beside it in
//! `CreaBIM\`. Nothing needs administrator rights; Revit reads it at its
//! next start. Revit asks once whether to load an add-in it does not
//! know: "Always Load".

use std::path::{Path, PathBuf};

include!(concat!(env!("OUT_DIR"), "/revit_addin.rs"));

/// The add-in's id for Revit (its manifest's AddInId), fixed for good.
const ADDIN_ID: &str = "29866ac3-1acd-427f-bec5-a0cced2da972";
const MANIFEST: &str = "CreaBIM.RevitExport.addin";
const DLL: &str = "CreaBim.RevitExport.dll";

/// The Revit versions this program carries the add-in for.
pub fn built() -> Vec<u32> {
    BUILT.iter().map(|(y, _)| *y).collect()
}

/// The versions of Revit installed on this computer (Revit.exe found under
/// Program Files).
pub fn installed_revits() -> Vec<u32> {
    let roots: Vec<PathBuf> = ["ProgramW6432", "ProgramFiles"]
        .iter()
        .filter_map(std::env::var_os)
        .map(PathBuf::from)
        .collect();
    let mut years: Vec<u32> = (2020..=2040)
        .filter(|y| {
            roots.iter().any(|r| {
                r.join("Autodesk")
                    .join(format!("Revit {y}"))
                    .join("Revit.exe")
                    .is_file()
            })
        })
        .collect();
    years.dedup();
    years
}

/// The folder Revit `year` reads the current user's add-ins from.
fn addins_dir(year: u32) -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|a| {
        PathBuf::from(a)
            .join("Autodesk")
            .join("Revit")
            .join("Addins")
            .join(year.to_string())
    })
}

fn manifest() -> String {
    format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
<RevitAddIns>
  <AddIn Type="Application">
    <Name>CreaBIM export rodín</Name>
    <Assembly>CreaBIM\{DLL}</Assembly>
    <AddInId>{ADDIN_ID}</AddInId>
    <FullClassName>CreaBim.RevitExport.App</FullClassName>
    <VendorId>CreaBIM</VendorId>
    <VendorDescription>CreaBIM – knižnica prvkov</VendorDescription>
  </AddIn>
</RevitAddIns>
"#
    )
}

/// Install the add-in into `dir` (a Revit version's add-in folder).
fn install_into(dir: &Path, dll: &[u8]) -> Result<(), String> {
    let own = dir.join("CreaBIM");
    std::fs::create_dir_all(&own).map_err(|e| e.to_string())?;
    let target = own.join(DLL);
    if std::fs::read(&target).ok().as_deref() != Some(dll) {
        // Revit holds the add-in it loaded: the file cannot change then
        std::fs::write(&target, dll).map_err(|e| match e.kind() {
            std::io::ErrorKind::PermissionDenied => {
                "the add-in is in use: close Revit and install again".to_string()
            }
            _ => e.to_string(),
        })?;
    }
    std::fs::write(dir.join(MANIFEST), manifest()).map_err(|e| e.to_string())
}

/// What installing did, per Revit version.
#[derive(Debug, Default)]
pub struct Installed {
    pub done: Vec<u32>,
    /// Installed Revits the program has no add-in for.
    pub not_built: Vec<u32>,
    pub failed: Vec<(u32, String)>,
}

/// Install the add-in into every Revit of this computer it was built for.
pub fn install() -> Installed {
    let mut out = Installed::default();
    for year in installed_revits() {
        let Some((_, dll)) = BUILT.iter().find(|(y, _)| *y == year) else {
            out.not_built.push(year);
            continue;
        };
        match addins_dir(year) {
            Some(dir) => match install_into(&dir, dll) {
                Ok(()) => out.done.push(year),
                Err(e) => out.failed.push((year, e)),
            },
            None => out.failed.push((year, "no APPDATA folder".into())),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_manifest_names_the_add_in_beside_it() {
        let m = manifest();
        assert!(m.contains(r"<Assembly>CreaBIM\CreaBim.RevitExport.dll</Assembly>"));
        assert!(m.contains(ADDIN_ID));
        assert!(m.contains("<FullClassName>CreaBim.RevitExport.App</FullClassName>"));
    }

    #[test]
    fn installing_writes_the_manifest_and_the_add_in() {
        let dir = std::env::temp_dir().join(format!("creabim-revit-addin-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        install_into(&dir, b"dll").unwrap();
        assert_eq!(
            std::fs::read(dir.join("CreaBIM").join(DLL)).unwrap(),
            b"dll"
        );
        assert!(std::fs::read_to_string(dir.join(MANIFEST))
            .unwrap()
            .contains(ADDIN_ID));
        // again: the same add-in is left as it is
        install_into(&dir, b"dll").unwrap();
        let _ = std::fs::remove_dir_all(&dir);
    }
}
