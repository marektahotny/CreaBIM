//! In-app update (George 2026-12-06): CreaBIM › Check for updates asks
//! OUR fork's releases (marektahotny/CreaBIM, never upstream) for a newer
//! build of this platform, downloads its zip, checks it against the
//! SHA-256 GitHub gives for it, unpacks the programs into a folder beside
//! the running one and, once the project is saved, swaps them in and
//! starts the new version. The programs replaced stay in
//! `aktualizacia\zaloha` beside the exe (one version back); a new version
//! that closes before its first frame is swapped back by itself and the
//! old one started again. Only the two programs are touched: the settings
//! and the element library (%APPDATA%\CreaBIM), the norm tables and the
//! projects stay as they are.
//!
//! Nothing is asked of the internet unless the person asks (the menu).

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;

/// The releases asked: our fork's, newest first.
const API: &str = "https://api.github.com/repos/marektahotny/CreaBIM/releases?per_page=50";
/// Where a build's files must come from (anything else is refused).
const DOWNLOADS: &str = "https://github.com/marektahotny/CreaBIM/releases/download/";
/// The releases page, for what the program does not install by itself.
pub const RELEASES: &str = "https://github.com/marektahotny/CreaBIM/releases";
/// The largest zip and program taken, bytes (a build is ~45 MB and ~90 MB).
const MAX_ZIP: u64 = 512 << 20;
const MAX_EXE: u64 = 1 << 30;
/// The programs of a Windows build's zip: the app first, then the command
/// line tool and the reader of Revit families (builds from 0.9.7). Only
/// these names are taken out of the zip; all but the app may be missing.
pub const PROGRAMS: [&str; 3] = ["creabim-app.exe", "creabim.exe", "creabim-rfa.exe"];
/// The folder beside the exe the update works in.
pub const FOLDER: &str = "aktualizacia";
/// Its sub-folders: the zip downloaded, the programs unpacked, the
/// programs replaced.
pub const DOWNLOADED: &str = "stiahnute";
pub const UNPACKED: &str = "nova";
pub const BACKUP: &str = "zaloha";

/// A version as the workspace numbers it: 0.9.6 (shown 0.9-6).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Version(pub u32, pub u32, pub u32);

impl Version {
    /// `0.9.6` (Cargo) or `0.9-6` / `0.10` (as George numbers them).
    pub fn parse(s: &str) -> Option<Version> {
        let s = s.trim();
        let (head, patch) = match s.split_once('-') {
            Some((h, p)) => (h, p.parse().ok()?),
            None => (s, u32::MAX),
        };
        let mut parts = head.split('.');
        let major = parts.next()?.parse().ok()?;
        let minor = parts.next()?.parse().ok()?;
        let patch = match (patch, parts.next()) {
            (u32::MAX, Some(p)) => p.parse().ok()?,
            (u32::MAX, None) => 0,
            (p, None) => p,
            (_, Some(_)) => return None,
        };
        if parts.next().is_some() {
            return None;
        }
        Some(Version(major, minor, patch))
    }

    /// This program's version (a dev shot may pretend an older one with
    /// `CREABIM_SHOT_UPDATE_FROM`, to show what an update offers).
    pub fn current() -> Version {
        std::env::var("CREABIM_SHOT_UPDATE_FROM")
            .ok()
            .and_then(|v| Version::parse(&v))
            .or_else(|| Version::parse(env!("CARGO_PKG_VERSION")))
            .unwrap_or(Version(0, 0, 0))
    }

    /// As shown: 0.9-6, and 0.10 for 0.10.0.
    pub fn shown(self) -> String {
        if self.2 == 0 {
            format!("{}.{}", self.0, self.1)
        } else {
            format!("{}.{}-{}", self.0, self.1, self.2)
        }
    }
}

/// One build of our fork, as its release names it.
#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    pub tag: String,
    pub version: Version,
    /// When CI built it: `2026-12-06 20:45` UTC.
    pub built: String,
    pub asset: String,
    pub url: String,
    pub size: u64,
    /// Lower-case hex.
    pub sha256: String,
    /// The release's page.
    pub page: String,
}

/// The builds this platform installs (`windows`, `macos`).
pub fn platform() -> &'static str {
    if cfg!(target_os = "macos") {
        "macos"
    } else {
        "windows"
    }
}

/// Can this platform swap its programs by itself? (Windows: the zip holds
/// the programs; a Mac build is an app bundle in a disk image.)
pub fn installs_here() -> bool {
    cfg!(windows) || std::env::var_os("CREABIM_SHOT_UPDATE_FROM").is_some()
}

/// `build-20261206-2045-0.9-6-windows` → its version and build time.
fn parse_tag(tag: &str, platform: &str) -> Option<(Version, String)> {
    let rest = tag.strip_prefix("build-")?;
    let rest = rest.strip_suffix(platform)?.strip_suffix('-')?;
    let (date, rest) = rest.split_at_checked(8)?;
    let rest = rest.strip_prefix('-')?;
    let (time, rest) = rest.split_at_checked(4)?;
    let ver = rest.strip_prefix('-')?;
    if !date.bytes().chain(time.bytes()).all(|b| b.is_ascii_digit()) {
        return None;
    }
    let built = format!(
        "{}-{}-{} {}:{}",
        &date[..4],
        &date[4..6],
        &date[6..],
        &time[..2],
        &time[2..]
    );
    Some((Version::parse(ver)?, built))
}

/// The builds for `platform` in GitHub's answer (the releases API). A
/// release is taken only with one zip from our fork's downloads and its
/// SHA-256; drafts are not.
pub fn parse_releases(json: &str, platform: &str) -> Result<Vec<Release>, String> {
    let v: serde_json::Value = serde_json::from_str(json).map_err(|e| e.to_string())?;
    let list = v
        .as_array()
        .ok_or_else(|| crate::i18n::tr("GitHub did not answer with a list of releases"))?;
    let mut out = Vec::new();
    for r in list {
        if r["draft"].as_bool() != Some(false) {
            continue;
        }
        let Some(tag) = r["tag_name"].as_str() else {
            continue;
        };
        let Some((version, built)) = parse_tag(tag, platform) else {
            continue;
        };
        let zips: Vec<&serde_json::Value> = r["assets"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter(|a| {
                        a["name"]
                            .as_str()
                            .is_some_and(|n| n.starts_with("creabim-") && n.ends_with(".zip"))
                    })
                    .collect()
            })
            .unwrap_or_default();
        let [a] = zips.as_slice() else {
            continue;
        };
        let (Some(name), Some(url), Some(size), Some(digest)) = (
            a["name"].as_str(),
            a["browser_download_url"].as_str(),
            a["size"].as_u64(),
            a["digest"].as_str(),
        ) else {
            continue;
        };
        let Some(sha) = digest.strip_prefix("sha256:") else {
            continue;
        };
        if a["state"].as_str().is_some_and(|s| s != "uploaded")
            || !url.starts_with(DOWNLOADS)
            || url.contains("..")
            || name.contains(['/', '\\'])
            || sha.len() != 64
            || !sha.bytes().all(|b| b.is_ascii_hexdigit())
            || size == 0
            || size > MAX_ZIP
        {
            continue;
        }
        out.push(Release {
            tag: tag.to_string(),
            version,
            built,
            asset: name.to_string(),
            url: url.to_string(),
            size,
            sha256: sha.to_ascii_lowercase(),
            page: r["html_url"]
                .as_str()
                .filter(|p| p.starts_with(RELEASES))
                .unwrap_or(RELEASES)
                .to_string(),
        });
    }
    Ok(out)
}

/// The newest build after `current`: the highest version, of two builds
/// of one version the later.
pub fn newest(list: &[Release], current: Version) -> Option<&Release> {
    list.iter()
        .filter(|r| r.version > current)
        .max_by(|a, b| (a.version, &a.built).cmp(&(b.version, &b.built)))
}

/// The newest build of all, whatever this program's version.
pub fn latest(list: &[Release]) -> Option<&Release> {
    list.iter()
        .max_by(|a, b| (a.version, &a.built).cmp(&(b.version, &b.built)))
}

fn agent(timeout: u64) -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(std::time::Duration::from_secs(15))
        .timeout_read(std::time::Duration::from_secs(timeout))
        .redirects(5)
        .build()
}

/// Ask GitHub for our fork's builds of this platform.
pub fn fetch() -> Result<Vec<Release>, String> {
    // dev shots: GitHub's answer saved, its zip served by a local server
    if let Some(saved) = std::env::var_os("CREABIM_SHOT_UPDATE_JSON") {
        let text = std::fs::read_to_string(saved).map_err(|e| e.to_string())?;
        let mut list = parse_releases(&text, platform())?;
        if let Ok(url) = std::env::var("CREABIM_SHOT_UPDATE_ZIP_URL") {
            for r in &mut list {
                r.url = url.clone();
            }
        }
        return Ok(list);
    }
    let text = agent(20)
        .get(API)
        .set("Accept", "application/vnd.github+json")
        .set("User-Agent", "CreaBIM-updater")
        .call()
        .map_err(|e| match e {
            ureq::Error::Status(403 | 429, _) => {
                crate::i18n::tr("GitHub limits how often it is asked: try again in an hour")
            }
            e => e.to_string(),
        })?
        .into_string()
        .map_err(|e| e.to_string())?;
    parse_releases(&text, platform())
}

/// A download under way: bytes so far, and a cancel.
#[derive(Debug, Default)]
pub struct Progress {
    pub done: AtomicU64,
    pub cancel: AtomicBool,
}

/// The folder the update works in, beside the program `exe`.
pub fn folder_of(exe: &Path) -> Option<PathBuf> {
    exe.parent().map(|d| d.join(FOLDER))
}

/// Can files be put beside the program? (Not in Program Files without
/// administrator rights.)
pub fn check_writable(folder: &Path) -> Result<(), String> {
    std::fs::create_dir_all(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    let probe = folder.join("zapis.test");
    std::fs::write(&probe, b"ok").map_err(|e| format!("{}: {e}", folder.display()))?;
    let _ = std::fs::remove_file(probe);
    Ok(())
}

/// Download `r` into `dir` (its zip, checked: size and SHA-256).
pub fn download(r: &Release, dir: &Path, p: &Progress) -> Result<PathBuf, String> {
    use sha2::Digest;
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let done = dir.join(&r.asset);
    let part = dir.join(format!("{}.part", r.asset));
    let resp = agent(60)
        .get(&r.url)
        .set("User-Agent", "CreaBIM-updater")
        .call()
        .map_err(|e| e.to_string())?;
    let mut from = resp.into_reader().take(r.size + 1);
    let mut to = std::fs::File::create(&part).map_err(|e| e.to_string())?;
    let mut hash = sha2::Sha256::new();
    let mut buf = vec![0u8; 256 << 10];
    let mut n: u64 = 0;
    let fail = |e: String| {
        let _ = std::fs::remove_file(&part);
        e
    };
    loop {
        if p.cancel.load(Ordering::Relaxed) {
            drop(to);
            return Err(fail(crate::i18n::tr("cancelled")));
        }
        let k = from.read(&mut buf).map_err(|e| fail(e.to_string()))?;
        if k == 0 {
            break;
        }
        n += k as u64;
        if n > r.size {
            drop(to);
            return Err(fail(crate::i18n::tr("the file is larger than GitHub says")));
        }
        hash.update(&buf[..k]);
        to.write_all(&buf[..k]).map_err(|e| fail(e.to_string()))?;
        p.done.store(n, Ordering::Relaxed);
    }
    to.sync_all().map_err(|e| fail(e.to_string()))?;
    drop(to);
    if n != r.size {
        return Err(fail(format!(
            "{} ({n} / {} B)",
            crate::i18n::t("the download broke off"),
            r.size
        )));
    }
    let got: String = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
    if got != r.sha256 {
        return Err(fail(format!(
            "{} ({got} ≠ {})",
            crate::i18n::t("the SHA-256 does not match GitHub's"),
            r.sha256
        )));
    }
    let _ = std::fs::remove_file(&done);
    std::fs::rename(&part, &done).map_err(|e| fail(e.to_string()))?;
    Ok(done)
}

/// Is `bytes` a Windows program (MZ header pointing at a PE header)?
pub fn is_windows_program(bytes: &[u8]) -> bool {
    if bytes.len() < 0x40 || &bytes[..2] != b"MZ" {
        return false;
    }
    let at = u32::from_le_bytes([bytes[0x3c], bytes[0x3d], bytes[0x3e], bytes[0x3f]]) as usize;
    bytes.get(at..at + 4) == Some(b"PE\0\0")
}

/// Unpack the programs of a build's `zip` into `into` (emptied first). The
/// app must be in it; every program must be a Windows program.
pub fn unpack(zip: &Path, into: &Path) -> Result<Vec<PathBuf>, String> {
    if into.exists() {
        std::fs::remove_dir_all(into).map_err(|e| format!("{}: {e}", into.display()))?;
    }
    std::fs::create_dir_all(into).map_err(|e| e.to_string())?;
    let f = std::fs::File::open(zip).map_err(|e| e.to_string())?;
    let mut z = zip::ZipArchive::new(f).map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    for name in PROGRAMS {
        let mut entry = match z.by_name(name) {
            Ok(e) => e,
            Err(_) if name != PROGRAMS[0] => continue,
            Err(e) => {
                return Err(format!(
                    "{name} {} ({e})",
                    crate::i18n::t("is not in the zip")
                ))
            }
        };
        if entry.size() > MAX_EXE {
            return Err(format!("{name} {}", crate::i18n::t("is too large")));
        }
        let mut bytes = Vec::with_capacity(entry.size() as usize);
        (&mut entry)
            .take(MAX_EXE + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| format!("{name}: {e}"))?;
        if !is_windows_program(&bytes) {
            return Err(format!(
                "{name} {}",
                crate::i18n::t("is not a Windows program")
            ));
        }
        let path = into.join(name);
        std::fs::write(&path, &bytes).map_err(|e| format!("{}: {e}", path.display()))?;
        out.push(path);
    }
    Ok(out)
}

/// The programs swapped in: each target with where its old file went (none
/// where there was no file before).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Swap {
    pub moved: Vec<(PathBuf, Option<PathBuf>)>,
}

/// The file a program's old version is kept as: `creabim-app-0.9-6.exe`.
pub fn backup_name(program: &str, v: Version) -> String {
    let p = Path::new(program);
    let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or(program);
    match p.extension().and_then(|e| e.to_str()) {
        Some(ext) => format!("{stem}-{}.{ext}", v.shown()),
        None => format!("{stem}-{}", v.shown()),
    }
}

/// Put each `(new file, target)` in place, the target's present file kept
/// in `backup` as its version `old`. Renames only (one disk), so a running
/// program can be replaced; on any failure what was done is undone.
pub fn swap_in(pairs: &[(PathBuf, PathBuf)], backup: &Path, old: Version) -> Result<Swap, String> {
    std::fs::create_dir_all(backup).map_err(|e| format!("{}: {e}", backup.display()))?;
    let mut done = Swap::default();
    for (new, target) in pairs {
        let step = (|| {
            let kept = if target.exists() {
                let name = target
                    .file_name()
                    .and_then(|n| n.to_str())
                    .ok_or_else(|| format!("{}: no file name", target.display()))?;
                let kept = backup.join(backup_name(name, old));
                if kept.exists() {
                    std::fs::remove_file(&kept).map_err(|e| format!("{}: {e}", kept.display()))?;
                }
                std::fs::rename(target, &kept)
                    .map_err(|e| format!("{} → {}: {e}", target.display(), kept.display()))?;
                Some(kept)
            } else {
                None
            };
            if let Err(e) = std::fs::rename(new, target) {
                // the old file back at once
                if let Some(k) = &kept {
                    let _ = std::fs::rename(k, target);
                }
                return Err(format!("{} → {}: {e}", new.display(), target.display()));
            }
            Ok(kept)
        })();
        match step {
            Ok(kept) => done.moved.push((target.clone(), kept)),
            Err(e) => {
                undo(&done);
                return Err(e);
            }
        }
    }
    Ok(done)
}

/// Undo a swap: each target's old file back (the new one deleted).
pub fn undo(s: &Swap) -> Vec<String> {
    let mut errors = Vec::new();
    for (target, kept) in s.moved.iter().rev() {
        match kept {
            Some(k) => {
                let aside = target.with_extension("zlyhala");
                let _ = std::fs::remove_file(&aside);
                // a program that has just run may stay locked a moment
                let mut r = Err(std::io::Error::other("not tried"));
                for _ in 0..20 {
                    r = std::fs::rename(target, &aside);
                    if r.is_ok() || !target.exists() {
                        break;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(250));
                }
                if let Err(e) = std::fs::rename(k, target) {
                    errors.push(format!("{} → {}: {e}", k.display(), target.display()));
                    // the new one back rather than none
                    let _ = std::fs::rename(&aside, target);
                    continue;
                }
                if r.is_ok() {
                    let _ = std::fs::remove_file(&aside);
                }
            }
            None => {
                let _ = std::fs::remove_file(target);
            }
        }
    }
    errors
}

/// The version kept in `backup` (the app's old file), if any.
pub fn backup_version(backup: &Path, app: &str) -> Option<(Version, PathBuf)> {
    let p = Path::new(app);
    let stem = p.file_stem()?.to_str()?;
    let ext = p.extension().and_then(|e| e.to_str());
    std::fs::read_dir(backup)
        .ok()?
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().into_string().ok()?;
            let rest = name.strip_prefix(stem)?.strip_prefix('-')?;
            let ver = match ext {
                Some(x) => rest.strip_suffix(x)?.strip_suffix('.')?,
                None => rest,
            };
            Some((Version::parse(ver)?, e.path()))
        })
        .max_by_key(|(v, _)| *v)
}

/// Empty the backup folder before a new version goes in: one version back
/// is kept, not all of them.
pub fn clear_backup(backup: &Path) {
    if let Ok(rd) = std::fs::read_dir(backup) {
        for e in rd.flatten() {
            let _ = std::fs::remove_file(e.path());
        }
    }
}

/// What the program does once its window has closed: start the program
/// swapped in, and watch it come up.
#[derive(Clone, Debug)]
pub struct Handoff {
    /// The program to start (the swapped-in app).
    pub exe: PathBuf,
    /// What it opens (the saved project), if anything.
    pub args: Vec<String>,
    pub swap: Swap,
    /// The version that is closing, and the one starting.
    pub from: Version,
    pub to: Version,
    /// The update's folder (for the started-mark).
    pub folder: PathBuf,
}

static HANDOFF: Mutex<Option<Handoff>> = Mutex::new(None);

/// Start `h` once the window has closed (see [`after_close`]).
pub fn hand_off(h: Handoff) {
    if let Ok(mut g) = HANDOFF.lock() {
        *g = Some(h);
    }
}

/// Is a handoff waiting (the window closing to update)?
pub fn handing_off() -> bool {
    HANDOFF.lock().map(|g| g.is_some()).unwrap_or(false)
}

/// The environment the started program reads: the version it replaced,
/// the file to write once its window shows, a version that failed.
const ENV_FROM: &str = "CREABIM_UPDATED_FROM";
const ENV_OK: &str = "CREABIM_UPDATE_OK";
const ENV_FAILED: &str = "CREABIM_UPDATE_FAILED";
/// How long the new version has to show its window.
const STARTS_WITHIN: std::time::Duration = std::time::Duration::from_secs(120);

/// Called by `main` after the window has closed (the settings saved): start
/// the program swapped in; if it closes before its window shows, put the
/// old one back and start that, saying so.
pub fn after_close() {
    let Some(h) = HANDOFF.lock().ok().and_then(|mut g| g.take()) else {
        return;
    };
    let log = crate::actlog::line;
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let mark = h.folder.join(format!("spustene-{stamp}.ok"));
    log(format!(
        "update: starting {} ({} → {})",
        h.exe.display(),
        h.from.shown(),
        h.to.shown()
    ));
    let child = std::process::Command::new(&h.exe)
        .args(&h.args)
        .env(ENV_FROM, h.from.shown())
        .env(ENV_OK, &mark)
        .env_remove(ENV_FAILED)
        .spawn();
    let failed = match child {
        Err(e) => format!("could not start: {e}"),
        Ok(mut c) => {
            let t0 = std::time::Instant::now();
            loop {
                if mark.exists() {
                    let _ = std::fs::remove_file(&mark);
                    log(format!("update: {} started", h.to.shown()));
                    return;
                }
                match c.try_wait() {
                    Ok(Some(status)) => {
                        break format!("closed before its window showed ({status})")
                    }
                    Ok(None) => {}
                    Err(e) => break e.to_string(),
                }
                if t0.elapsed() > STARTS_WITHIN {
                    log("update: still starting after 2 minutes, left running".into());
                    return;
                }
                std::thread::sleep(std::time::Duration::from_millis(200));
            }
        }
    };
    log(format!("update: {} {failed}: swapping back", h.to.shown()));
    let errors = undo(&h.swap);
    for e in &errors {
        log(format!("update: undo: {e}"));
    }
    let _ = std::process::Command::new(&h.exe)
        .args(&h.args)
        .env(ENV_FAILED, format!("{} ({failed})", h.to.shown()))
        .env_remove(ENV_FROM)
        .env_remove(ENV_OK)
        .spawn();
}

/// What the program says as it starts after an update (once): the version
/// it came from, or the version that failed and was taken back. Writes the
/// started-mark the old program waits for.
pub fn on_start() -> Option<String> {
    static ONCE: AtomicBool = AtomicBool::new(false);
    if ONCE.swap(true, Ordering::Relaxed) {
        return None;
    }
    if let Some(mark) = std::env::var_os(ENV_OK) {
        let _ = std::fs::write(PathBuf::from(mark), b"ok");
    }
    let from = std::env::var(ENV_FROM).ok();
    let failed = std::env::var(ENV_FAILED).ok();
    // not passed on to what this program starts
    for k in [ENV_OK, ENV_FROM, ENV_FAILED] {
        std::env::remove_var(k);
    }
    if let Some(f) = failed {
        let msg = format!(
            "{} {f}. {} {}.",
            crate::i18n::t("The update did not start:"),
            crate::i18n::t("This is the previous version again,"),
            Version::current().shown()
        );
        crate::actlog::line(format!("update: {msg}"));
        return Some(msg);
    }
    let from = from?;
    let msg = format!(
        "{} {from} → {}. {}",
        crate::i18n::t("CreaBIM updated:"),
        Version::current().shown(),
        crate::i18n::t(
            "The previous version is kept in the folder aktualizacia\\zaloha beside the program."
        )
    );
    crate::actlog::line(format!("update: {msg}"));
    Some(msg)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_read_both_ways_and_order() {
        assert_eq!(Version::parse("0.9.6"), Some(Version(0, 9, 6)));
        assert_eq!(Version::parse("0.9-6"), Some(Version(0, 9, 6)));
        assert_eq!(Version::parse("0.10"), Some(Version(0, 10, 0)));
        assert_eq!(Version::parse("1.0.0"), Some(Version(1, 0, 0)));
        assert_eq!(Version::parse("0.9-6-1"), None);
        assert_eq!(Version::parse("0.9.6.1"), None);
        assert_eq!(Version::parse("x"), None);
        assert!(Version(0, 10, 0) > Version(0, 9, 12));
        assert_eq!(Version(0, 9, 6).shown(), "0.9-6");
        assert_eq!(Version(0, 10, 0).shown(), "0.10");
        // 1.0 (George 2026-12-15) follows 0.9-32 and is shown as he names it
        assert_eq!(Version::parse("1.0"), Some(Version(1, 0, 0)));
        assert!(Version(1, 0, 0) > Version(0, 9, 32));
        assert_eq!(Version(1, 0, 0).shown(), "1.0");
        // 1.0.1 pre-release (George 2026-12-15) follows the 1.0 release
        assert_eq!(Version::parse("1.0-1"), Some(Version(1, 0, 1)));
        assert!(Version(1, 0, 1) > Version(1, 0, 0));
        assert_eq!(Version(1, 0, 1).shown(), "1.0-1");
        // 1.0.2 pre-release (George 2026-12-15) follows 1.0.1
        assert_eq!(Version::parse("1.0-2"), Some(Version(1, 0, 2)));
        assert!(Version(1, 0, 2) > Version(1, 0, 1));
        assert_eq!(Version(1, 0, 2).shown(), "1.0-2");
        // 1.0.3 pre-release (George 2026-12-15) follows 1.0.2
        assert_eq!(Version::parse("1.0-3"), Some(Version(1, 0, 3)));
        assert!(Version(1, 0, 3) > Version(1, 0, 2));
        assert_eq!(Version(1, 0, 3).shown(), "1.0-3");
        // 1.0.4 pre-release (George 2026-12-16) follows 1.0.3
        assert_eq!(Version::parse("1.0-4"), Some(Version(1, 0, 4)));
        assert!(Version(1, 0, 4) > Version(1, 0, 3));
        assert_eq!(Version(1, 0, 4).shown(), "1.0-4");
        // 1.0.5 pre-release (George 2026-12-16) follows 1.0.4
        assert_eq!(Version::parse("1.0-5"), Some(Version(1, 0, 5)));
        assert!(Version(1, 0, 5) > Version(1, 0, 4));
        assert_eq!(Version(1, 0, 5).shown(), "1.0-5");
        // 1.0.6 pre-release (George 2026-12-17) follows 1.0.5
        assert_eq!(Version::parse("1.0-6"), Some(Version(1, 0, 6)));
        assert!(Version(1, 0, 6) > Version(1, 0, 5));
        assert_eq!(Version(1, 0, 6).shown(), "1.0-6");
        // 1.0.7 pre-release (George 2026-12-17 afternoon) follows 1.0.6
        assert_eq!(Version::parse("1.0-7"), Some(Version(1, 0, 7)));
        assert!(Version(1, 0, 7) > Version(1, 0, 6));
        assert_eq!(Version(1, 0, 7).shown(), "1.0-7");
        // 1.0.8 pre-release (George 2026-12-18) follows 1.0.7
        assert_eq!(Version::parse("1.0-8"), Some(Version(1, 0, 8)));
        assert!(Version(1, 0, 8) > Version(1, 0, 7));
        assert_eq!(Version(1, 0, 8).shown(), "1.0-8");
        // 1.0.9 pre-release (George 2026-12-18) follows 1.0.8
        assert_eq!(Version::parse("1.0-9"), Some(Version(1, 0, 9)));
        assert!(Version(1, 0, 9) > Version(1, 0, 8));
        assert_eq!(Version(1, 0, 9).shown(), "1.0-9");
        // 1.1 full release (George 2026-12-18) follows 1.0.9
        assert_eq!(Version::parse("1.1"), Some(Version(1, 1, 0)));
        assert!(Version(1, 1, 0) > Version(1, 0, 9));
        assert_eq!(Version(1, 1, 0).shown(), "1.1");
        // 1.1.1 pre-release (George 2026-12-20) follows 1.1
        assert_eq!(Version::parse("1.1-1"), Some(Version(1, 1, 1)));
        assert!(Version(1, 1, 1) > Version(1, 1, 0));
        assert_eq!(Version(1, 1, 1).shown(), "1.1-1");
        assert_eq!(Version::parse("1.1-2"), Some(Version(1, 1, 2)));
        assert!(Version(1, 1, 2) > Version(1, 1, 1));
        assert_eq!(Version(1, 1, 2).shown(), "1.1-2");
        assert_eq!(Version::parse("1.1-3"), Some(Version(1, 1, 3)));
        assert!(Version(1, 1, 3) > Version(1, 1, 2));
        assert_eq!(Version(1, 1, 3).shown(), "1.1-3");
        assert_eq!(Version::parse("1.1-4"), Some(Version(1, 1, 4)));
        assert!(Version(1, 1, 4) > Version(1, 1, 3));
        assert_eq!(Version(1, 1, 4).shown(), "1.1-4");
        assert_eq!(Version::parse("1.1-5"), Some(Version(1, 1, 5)));
        assert!(Version(1, 1, 5) > Version(1, 1, 4));
        assert_eq!(Version(1, 1, 5).shown(), "1.1-5");
        assert_eq!(Version::parse("1.1-6"), Some(Version(1, 1, 6)));
        assert!(Version(1, 1, 6) > Version(1, 1, 5));
        assert_eq!(Version(1, 1, 6).shown(), "1.1-6");
        assert_eq!(Version::parse("1.1-7"), Some(Version(1, 1, 7)));
        assert!(Version(1, 1, 7) > Version(1, 1, 6));
        assert_eq!(Version(1, 1, 7).shown(), "1.1-7");
        assert_eq!(Version::parse("1.1-8"), Some(Version(1, 1, 8)));
        assert!(Version(1, 1, 8) > Version(1, 1, 7));
        assert_eq!(Version(1, 1, 8).shown(), "1.1-8");
        assert_eq!(Version::parse("1.1-9"), Some(Version(1, 1, 9)));
        assert!(Version(1, 1, 9) > Version(1, 1, 8));
        assert_eq!(Version(1, 1, 9).shown(), "1.1-9");
        assert_eq!(Version::parse("1.2"), Some(Version(1, 2, 0)));
        assert!(Version(1, 2, 0) > Version(1, 1, 9));
        assert_eq!(Version(1, 2, 0).shown(), "1.2");
        assert_eq!(Version::parse("1.2-1"), Some(Version(1, 2, 1)));
        assert!(Version(1, 2, 1) > Version(1, 2, 0));
        assert_eq!(Version(1, 2, 1).shown(), "1.2-1");
        assert_eq!(Version::parse("1.2-2"), Some(Version(1, 2, 2)));
        assert!(Version(1, 2, 2) > Version(1, 2, 1));
        assert_eq!(Version(1, 2, 2).shown(), "1.2-2");
        assert_eq!(Version::parse("1.2-3"), Some(Version(1, 2, 3)));
        assert!(Version(1, 2, 3) > Version(1, 2, 2));
        assert_eq!(Version(1, 2, 3).shown(), "1.2-3");
        assert_eq!(Version::parse("1.2-4"), Some(Version(1, 2, 4)));
        assert!(Version(1, 2, 4) > Version(1, 2, 3));
        assert_eq!(Version(1, 2, 4).shown(), "1.2-4");
        assert_eq!(Version::parse("1.3"), Some(Version(1, 3, 0)));
        assert!(Version(1, 3, 0) > Version(1, 2, 4));
        assert_eq!(Version(1, 3, 0).shown(), "1.3");
        assert_eq!(Version::parse("1.3-1"), Some(Version(1, 3, 1)));
        assert!(Version(1, 3, 1) > Version(1, 3, 0));
        assert_eq!(Version(1, 3, 1).shown(), "1.3-1");
    }

    #[test]
    fn tags_name_the_version_and_the_platform() {
        assert_eq!(
            parse_tag("build-20261206-2045-0.9-6-windows", "windows"),
            Some((Version(0, 9, 6), "2026-12-06 20:45".into()))
        );
        assert_eq!(
            parse_tag("build-20261207-0100-0.10-windows", "windows"),
            Some((Version(0, 10, 0), "2026-12-07 01:00".into()))
        );
        assert_eq!(
            parse_tag("build-20261215-0900-1.0-windows", "windows"),
            Some((Version(1, 0, 0), "2026-12-15 09:00".into()))
        );
        assert_eq!(
            parse_tag("build-20261215-1100-1.0-1-windows", "windows"),
            Some((Version(1, 0, 1), "2026-12-15 11:00".into()))
        );
        assert_eq!(
            parse_tag("build-20261215-1600-1.0-2-windows", "windows"),
            Some((Version(1, 0, 2), "2026-12-15 16:00".into()))
        );
        assert_eq!(
            parse_tag("build-20261216-0000-1.0-3-windows", "windows"),
            Some((Version(1, 0, 3), "2026-12-16 00:00".into()))
        );
        assert_eq!(
            parse_tag("build-20261216-2000-1.0-4-windows", "windows"),
            Some((Version(1, 0, 4), "2026-12-16 20:00".into()))
        );
        assert_eq!(
            parse_tag("build-20261216-2300-1.0-5-windows", "windows"),
            Some((Version(1, 0, 5), "2026-12-16 23:00".into()))
        );
        assert_eq!(
            parse_tag("build-20261217-0900-1.0-6-windows", "windows"),
            Some((Version(1, 0, 6), "2026-12-17 09:00".into()))
        );
        assert_eq!(
            parse_tag("build-20261217-1400-1.0-7-windows", "windows"),
            Some((Version(1, 0, 7), "2026-12-17 14:00".into()))
        );
        assert_eq!(
            parse_tag("build-20261218-1300-1.0-8-windows", "windows"),
            Some((Version(1, 0, 8), "2026-12-18 13:00".into()))
        );
        assert_eq!(
            parse_tag("build-20261218-1900-1.0-9-windows", "windows"),
            Some((Version(1, 0, 9), "2026-12-18 19:00".into()))
        );
        assert_eq!(
            parse_tag("build-20261218-2300-1.1-windows", "windows"),
            Some((Version(1, 1, 0), "2026-12-18 23:00".into()))
        );
        assert_eq!(
            parse_tag("build-20261220-0900-1.1-1-windows", "windows"),
            Some((Version(1, 1, 1), "2026-12-20 09:00".into()))
        );
        assert_eq!(
            parse_tag("build-20261220-2100-1.1-2-windows", "windows"),
            Some((Version(1, 1, 2), "2026-12-20 21:00".into()))
        );
        assert_eq!(
            parse_tag("build-20261221-0700-1.1-3-windows", "windows"),
            Some((Version(1, 1, 3), "2026-12-21 07:00".into()))
        );
        assert_eq!(
            parse_tag("build-20261221-1300-1.1-4-windows", "windows"),
            Some((Version(1, 1, 4), "2026-12-21 13:00".into()))
        );
        assert_eq!(
            parse_tag("build-20261205-2058-0.9-4-macos", "windows"),
            None
        );
        assert_eq!(parse_tag("v0.9.6", "windows"), None);
        assert_eq!(
            parse_tag("build-2026120x-2045-0.9-6-windows", "windows"),
            None
        );
    }

    /// GitHub's answer as it was on 2026-12-06 (shortened).
    const ANSWER: &str = r#"[
      {"tag_name":"build-20261206-2045-0.9-6-windows","draft":false,"prerelease":true,
       "html_url":"https://github.com/marektahotny/CreaBIM/releases/tag/build-20261206-2045-0.9-6-windows",
       "assets":[{"name":"creabim-windows-0.9-6.zip","state":"uploaded","size":43602244,
         "digest":"sha256:38004ff2092f1e29437b6c76e0658d54416d4b37b6949e36d8eac2f929b193fa",
         "browser_download_url":"https://github.com/marektahotny/CreaBIM/releases/download/build-20261206-2045-0.9-6-windows/creabim-windows-0.9-6.zip"}]},
      {"tag_name":"build-20261206-1002-0.9-5-windows","draft":false,"prerelease":true,
       "html_url":"https://github.com/marektahotny/CreaBIM/releases/tag/build-20261206-1002-0.9-5-windows",
       "assets":[{"name":"creabim-windows-0.9-5.zip","state":"uploaded","size":41554064,
         "digest":"sha256:40ff814a9230273b0c2729ca971ba3012711a8bdeace64259d53643c8ceee341",
         "browser_download_url":"https://github.com/marektahotny/CreaBIM/releases/download/build-20261206-1002-0.9-5-windows/creabim-windows-0.9-5.zip"}]},
      {"tag_name":"build-20261205-2058-0.9-4-macos","draft":false,"prerelease":true,
       "assets":[{"name":"creabim-macos-apple-silicon-0.9-4.zip","state":"uploaded","size":71924942,
         "digest":"sha256:351f694e72cd5ae39c3f2241d079025663d2d7b18473f91e4a5d1d1c946c9397",
         "browser_download_url":"https://github.com/marektahotny/CreaBIM/releases/download/build-20261205-2058-0.9-4-macos/creabim-macos-apple-silicon-0.9-4.zip"}]},
      {"tag_name":"build-20261207-0100-0.9-7-windows","draft":true,
       "assets":[{"name":"creabim-windows-0.9-7.zip","state":"uploaded","size":1,
         "digest":"sha256:38004ff2092f1e29437b6c76e0658d54416d4b37b6949e36d8eac2f929b193fa",
         "browser_download_url":"https://github.com/marektahotny/CreaBIM/releases/download/x/creabim-windows-0.9-7.zip"}]},
      {"tag_name":"build-20261207-0200-0.9-8-windows","draft":false,
       "assets":[{"name":"creabim-windows-0.9-8.zip","state":"uploaded","size":1,
         "digest":"sha256:38004ff2092f1e29437b6c76e0658d54416d4b37b6949e36d8eac2f929b193fa",
         "browser_download_url":"https://github.com/chopinregis/CreaBIM/releases/download/x/creabim-windows-0.9-8.zip"}]},
      {"tag_name":"build-20261207-0300-0.9-9-windows","draft":false,
       "assets":[{"name":"creabim-windows-0.9-9.zip","state":"uploaded","size":1,
         "browser_download_url":"https://github.com/marektahotny/CreaBIM/releases/download/x/creabim-windows-0.9-9.zip"}]}
    ]"#;

    #[test]
    fn only_our_forks_finished_builds_with_a_checksum_are_offered() {
        let list = parse_releases(ANSWER, "windows").unwrap();
        // the draft, the upstream file and the one without SHA-256 are not
        let tags: Vec<&str> = list.iter().map(|r| r.tag.as_str()).collect();
        assert_eq!(
            tags,
            [
                "build-20261206-2045-0.9-6-windows",
                "build-20261206-1002-0.9-5-windows"
            ]
        );
        let r = &list[0];
        assert_eq!(r.version, Version(0, 9, 6));
        assert_eq!(r.size, 43_602_244);
        assert_eq!(r.built, "2026-12-06 20:45");
        assert!(r.page.ends_with("build-20261206-2045-0.9-6-windows"));
        assert_eq!(
            newest(&list, Version(0, 9, 5)).map(|r| r.version),
            Some(Version(0, 9, 6))
        );
        assert_eq!(
            newest(&list, Version(0, 9, 6)),
            None,
            "nothing newer: up to date"
        );
        assert_eq!(latest(&list).map(|r| r.version), Some(Version(0, 9, 6)));
        let mac = parse_releases(ANSWER, "macos").unwrap();
        assert_eq!(mac.len(), 1);
    }

    fn fake_exe(tag: &[u8]) -> Vec<u8> {
        let mut b = vec![0u8; 0x80];
        b[..2].copy_from_slice(b"MZ");
        b[0x3c] = 0x40;
        b[0x40..0x44].copy_from_slice(b"PE\0\0");
        b.extend_from_slice(tag);
        b
    }

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("creabim-update-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn a_zip_gives_only_its_windows_programs() {
        let d = temp("unpack");
        let zip_path = d.join("b.zip");
        {
            let f = std::fs::File::create(&zip_path).unwrap();
            let mut z = zip::ZipWriter::new(f);
            let o = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated);
            z.start_file("creabim-app.exe", o).unwrap();
            z.write_all(&fake_exe(b"app")).unwrap();
            z.start_file("creabim.exe", o).unwrap();
            z.write_all(&fake_exe(b"cli")).unwrap();
            z.start_file("../evil.exe", o).unwrap();
            z.write_all(&fake_exe(b"evil")).unwrap();
            z.finish().unwrap();
        }
        let got = unpack(&zip_path, &d.join(UNPACKED)).unwrap();
        assert_eq!(got.len(), 2);
        assert!(!d.join("evil.exe").exists());
        assert!(std::fs::read(&got[0]).unwrap().ends_with(b"app"));
        // a zip without a program, or with a non-program, is refused
        let bad = d.join("bad.zip");
        {
            let mut z = zip::ZipWriter::new(std::fs::File::create(&bad).unwrap());
            z.start_file("creabim-app.exe", zip::write::SimpleFileOptions::default())
                .unwrap();
            z.write_all(b"not a program").unwrap();
            z.finish().unwrap();
        }
        assert!(unpack(&bad, &d.join(UNPACKED)).is_err());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_swap_keeps_the_old_programs_and_undoes_cleanly() {
        let d = temp("swap");
        let (new, backup) = (d.join(UNPACKED), d.join(BACKUP));
        std::fs::create_dir_all(&new).unwrap();
        std::fs::write(d.join("creabim-app.exe"), b"old app").unwrap();
        std::fs::write(new.join("creabim-app.exe"), b"new app").unwrap();
        // no command-line tool beside the app before: it is added
        std::fs::write(new.join("creabim.exe"), b"new cli").unwrap();
        std::fs::write(new.join("creabim-rfa.exe"), b"new rfa").unwrap();
        let pairs: Vec<(PathBuf, PathBuf)> =
            PROGRAMS.iter().map(|p| (new.join(p), d.join(p))).collect();
        let s = swap_in(&pairs, &backup, Version(0, 9, 6)).unwrap();
        assert_eq!(
            std::fs::read(d.join("creabim-app.exe")).unwrap(),
            b"new app"
        );
        assert_eq!(std::fs::read(d.join("creabim.exe")).unwrap(), b"new cli");
        assert_eq!(
            std::fs::read(backup.join("creabim-app-0.9-6.exe")).unwrap(),
            b"old app"
        );
        assert_eq!(
            backup_version(&backup, "creabim-app.exe").map(|(v, _)| v),
            Some(Version(0, 9, 6))
        );
        assert!(undo(&s).is_empty());
        assert_eq!(
            std::fs::read(d.join("creabim-app.exe")).unwrap(),
            b"old app"
        );
        assert!(!d.join("creabim.exe").exists());
        assert!(!d.join("creabim-rfa.exe").exists());
        // a failing step (its new file missing) leaves everything as it was
        std::fs::write(new.join("creabim-app.exe"), b"new app").unwrap();
        let _ = std::fs::remove_file(new.join("creabim.exe"));
        std::fs::write(d.join("creabim.exe"), b"old cli").unwrap();
        assert!(swap_in(&pairs, &backup, Version(0, 9, 6)).is_err());
        assert_eq!(
            std::fs::read(d.join("creabim-app.exe")).unwrap(),
            b"old app"
        );
        assert_eq!(std::fs::read(d.join("creabim.exe")).unwrap(), b"old cli");
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Windows lets a running program be renamed (not overwritten): the
    /// swap works while CreaBIM runs. A copy of a system program is kept
    /// running while it is swapped.
    #[cfg(windows)]
    #[test]
    fn a_running_program_is_swapped_on_windows() {
        let d = temp("running");
        let sys = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
        let ping = Path::new(&sys).join("System32").join("PING.EXE");
        let target = d.join("creabim-app.exe");
        std::fs::copy(&ping, &target).unwrap();
        let mut running = std::process::Command::new(&target)
            .args(["-n", "30", "127.0.0.1"])
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        let new = d.join(UNPACKED);
        std::fs::create_dir_all(&new).unwrap();
        std::fs::write(new.join("creabim-app.exe"), fake_exe(b"new")).unwrap();
        let s = swap_in(
            &[(new.join("creabim-app.exe"), target.clone())],
            &d.join(BACKUP),
            Version(0, 9, 6),
        );
        let _ = running.kill();
        let _ = running.wait();
        let s = s.unwrap();
        assert!(std::fs::read(&target).unwrap().ends_with(b"new"));
        assert!(undo(&s).is_empty());
        assert!(is_windows_program(&std::fs::read(&target).unwrap()));
        let _ = std::fs::remove_dir_all(&d);
    }

    /// A real build, when asked: `CREABIM_TEST_UPDATE_FILE` a build's zip
    /// and `CREABIM_TEST_UPDATE_URL` where it is served (GitHub, or a local
    /// server); `CREABIM_TEST_UPDATE_JSON` GitHub's answer saved.
    #[test]
    fn a_download_is_checked_against_its_size_and_sha256() {
        use sha2::Digest;
        if let Some(j) = std::env::var_os("CREABIM_TEST_UPDATE_JSON") {
            let list = parse_releases(&std::fs::read_to_string(j).unwrap(), "windows").unwrap();
            let l = latest(&list).expect("a Windows build");
            assert!(l.url.starts_with(DOWNLOADS) && l.version >= Version(0, 9, 6));
        }
        let (Some(file), Ok(url)) = (
            std::env::var_os("CREABIM_TEST_UPDATE_FILE"),
            std::env::var("CREABIM_TEST_UPDATE_URL"),
        ) else {
            return;
        };
        let bytes = std::fs::read(file).unwrap();
        let r = Release {
            tag: "build-20261206-2045-0.9-6-windows".into(),
            version: Version(0, 9, 6),
            built: String::new(),
            asset: "creabim-windows-0.9-6.zip".into(),
            url,
            size: bytes.len() as u64,
            sha256: sha2::Sha256::digest(&bytes)
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect(),
            page: RELEASES.into(),
        };
        let d = temp("download");
        let p = Progress::default();
        let zip = download(&r, &d.join(DOWNLOADED), &p).unwrap();
        assert_eq!(p.done.load(Ordering::Relaxed), r.size);
        let got = unpack(&zip, &d.join(UNPACKED)).unwrap();
        assert_eq!(got.len(), 2, "the app and the command-line tool");
        let mut bad = r.clone();
        bad.sha256 = "0".repeat(64);
        let e = download(&bad, &d.join("bad"), &Progress::default()).unwrap_err();
        assert!(e.contains("SHA-256"), "{e}");
        assert!(
            !d.join("bad").join(&r.asset).exists(),
            "a bad file is not kept"
        );
        let mut short = r.clone();
        short.size -= 1;
        assert!(download(&short, &d.join("short"), &Progress::default()).is_err());
        let _ = std::fs::remove_dir_all(&d);
    }

    /// After the window closes: a new version that shows its window stays;
    /// one that closes before is swapped back and the old one started,
    /// told which version failed. (Shell scripts stand in for the
    /// programs.)
    #[cfg(unix)]
    #[test]
    fn a_new_version_that_does_not_start_is_swapped_back() {
        use std::os::unix::fs::PermissionsExt;
        let d = temp("handoff");
        let target = d.join("creabim-app");
        let script = |path: &Path, body: &str| {
            std::fs::write(path, format!("#!/bin/sh\n{body}\n")).unwrap();
            std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
        };
        let ran = d.join("ran.txt");
        // written aside and renamed, so the test never reads it half
        // written (the shell creates the file before echo fills it)
        let old_body = format!(
            "echo \"old $CREABIM_UPDATE_FAILED $1\" > '{tmp}' && mv '{tmp}' '{ran}'",
            tmp = d.join("ran.tmp").display(),
            ran = ran.display()
        );
        for (new_body, starts) in [
            // writes the mark, as the app does on its first frame
            ("echo ok > \"$CREABIM_UPDATE_OK\"; sleep 1", true),
            // closes at once
            ("exit 3", false),
        ] {
            let _ = std::fs::remove_file(&ran);
            script(&target, &old_body);
            let new = d.join(UNPACKED);
            std::fs::create_dir_all(&new).unwrap();
            script(&new.join("creabim-app"), new_body);
            let swap = swap_in(
                &[(new.join("creabim-app"), target.clone())],
                &d.join(BACKUP),
                Version(0, 9, 6),
            )
            .unwrap();
            hand_off(Handoff {
                exe: target.clone(),
                args: vec!["dom.creabim".into()],
                swap,
                from: Version(0, 9, 6),
                to: Version(0, 9, 7),
                folder: d.clone(),
            });
            assert!(handing_off());
            after_close();
            assert!(!handing_off());
            let now = std::fs::read_to_string(&target).unwrap();
            if starts {
                assert!(now.contains("CREABIM_UPDATE_OK"), "the new version stays");
                // it runs on a moment: not rewritten under it
                std::thread::sleep(std::time::Duration::from_millis(1500));
                assert!(std::fs::read_dir(&d)
                    .unwrap()
                    .flatten()
                    .all(|e| !e.file_name().to_string_lossy().ends_with(".ok")));
            } else {
                assert!(now.contains("old"), "the old version is back");
                // the old one was started again, told which failed, with the project
                let t0 = std::time::Instant::now();
                while !ran.exists() && t0.elapsed().as_secs() < 10 {
                    std::thread::sleep(std::time::Duration::from_millis(50));
                }
                let said = std::fs::read_to_string(&ran).unwrap();
                assert!(
                    said.starts_with("old 0.9-7 (") && said.trim_end().ends_with("dom.creabim"),
                    "{said}"
                );
            }
        }
        let _ = std::fs::remove_dir_all(&d);
    }
}
