//! New versions: asks GitHub whether there is one, and when the player agrees fetches it, checks it and puts it in place of this file.
//! Without the internet nothing is said and the game goes on as usual.

use bevy::prelude::*;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

/// Set while building to try an update out against a server of one's own; never in a program that is given to players
const TRIAL: Option<&str> = option_env!("TSH_TRIAL_UPDATES");
const LIST: &str = if let Some(t) = TRIAL { t } else { "https://api.github.com/repos/overlordbyte/tashkent-stories/releases?per_page=20" };
/// Files are taken from nowhere else. The repository's name is left open: GitHub sends old names on to the new one but lists files
/// under the new one, and 0.1.0, which knew only its own name, stopped finding updates when the repository was renamed.
const FROM: &str = if TRIAL.is_some() { "http://" } else { "https://github.com/overlordbyte/" };
fn ours(url: &str) -> bool {
    url.strip_prefix(FROM).is_some_and(|rest| TRIAL.is_some() || rest.split_once('/').is_some_and(|(repo, file)| !repo.is_empty() && file.starts_with("releases/download/")))
}
const MOST: u64 = 1 << 30;
/// What of a release is for this system
const KIND: &str = if cfg!(target_os = "macos") { ".dmg" } else { ".exe" };
const AGAIN: Duration = Duration::from_secs(20 * 60);

/// Read by tools/release.sh, so that a file never goes out under another number
#[used]
static MARK: &str = concat!("toshkent-release-", env!("CARGO_PKG_VERSION"));

pub type Version = [u32; 3];
pub fn mine() -> Version { version(env!("CARGO_PKG_VERSION")).unwrap_or_default() }
pub fn version(tag: &str) -> Option<Version> {
    let mut n = tag.strip_prefix('v').unwrap_or(tag).split('.').map(|p| p.parse().ok());
    let v = [n.next()??, n.next()??, n.next()??];
    n.next().is_none().then_some(v)
}
pub fn written(v: Version) -> String { format!("{}.{}.{}", v[0], v[1], v[2]) }

#[derive(Deserialize)]
struct Release { tag_name: String, #[serde(default)] draft: bool, #[serde(default)] prerelease: bool, body: Option<String>, #[serde(default)] assets: Vec<Asset> }
#[derive(Deserialize)]
struct Asset { name: String, size: u64, browser_download_url: String, digest: Option<String> }

#[derive(Clone, PartialEq, Debug)]
pub struct New { pub version: Version, pub notes: String, pub size: u64, url: String, sha256: String }

/// The newest release that is newer than `than` and holds a program we can check
fn newest(list: &[u8], than: Version) -> Option<New> {
    let list: Vec<Release> = serde_json::from_slice(list).ok()?;
    list.into_iter().filter(|r| !r.draft && !r.prerelease).filter_map(|r| {
        let version = version(&r.tag_name).filter(|v| *v > than)?;
        let a = r.assets.into_iter().find(|a| a.name.ends_with(KIND) && a.size < MOST && ours(&a.browser_download_url))?;
        let sha256 = a.digest?.strip_prefix("sha256:").filter(|h| h.len() == 64)?.to_ascii_lowercase();
        let notes = r.body.unwrap_or_default().lines().map(|l| l.trim_start_matches(['#', ' '])).filter(|l| !l.is_empty()).take(8).map(|l| l.chars().take(160).collect::<String>()).collect::<Vec<_>>().join("\n");
        Some(New { version, notes, size: a.size, url: a.browser_download_url, sha256 })
    }).max_by_key(|n| n.version)
}

#[derive(Clone, PartialEq, Debug, Default)]
pub enum State { #[default] Nothing, Found, Fetching(u64), /// the new file is in place: start it and quit
    Ready, Failed(String) }

#[derive(Resource, Clone, Default)]
pub struct Update { inner: Arc<Mutex<(State, Option<New>)>>, stop: Arc<AtomicBool>, /// the last answer: 0 none yet, 1 this is the newest, 2 GitHub could not be asked
    asked: Arc<AtomicU8> }

impl Update {
    /// Looks in the background
    pub fn start() -> Self {
        let u = Update::default();
        let to = u.clone();
        std::thread::spawn(move || {
            sweep();
            // a version may come out while the game is on; one address may ask GitHub 60 times an hour, and an office shares its address
            loop {
                let answer = look();
                to.asked.store(match &answer { Ok(None) => 1, Ok(_) => 0, Err(_) => 2 }, Ordering::Relaxed);
                match answer {
                    Ok(Some(n)) => { info!("version {} is out", written(n.version)); *to.lock() = (State::Found, Some(n)); return; }
                    Ok(None) => info!("this is the newest version"),
                    Err(e) => info!("could not ask for new versions: {e}"),
                }
                std::thread::sleep(AGAIN);
            }
        });
        u
    }
    fn lock(&self) -> std::sync::MutexGuard<'_, (State, Option<New>)> { self.inner.lock().unwrap_or_else(PoisonError::into_inner) }
    /// What the menu says beside the version
    pub fn word(&self) -> &'static str { if self.new().is_some() { return "yangisi chiqdi"; } ["yangilanish tekshirilmoqda", "eng yangisi", "yangilanishni tekshirib bo‘lmadi"][self.asked.load(Ordering::Relaxed) as usize % 3] }
    pub fn state(&self) -> State { self.lock().0.clone() }
    pub fn new(&self) -> Option<New> { self.lock().1.clone() }
    pub fn cancel(&self) { self.stop.store(true, Ordering::Relaxed); }

    pub fn fetch(&mut self) {
        let Some(new) = self.new() else { return };
        if matches!(self.state(), State::Fetching(_) | State::Ready) { return; }
        self.stop = Arc::default(); // an earlier, stopped one keeps its own
        self.lock().0 = State::Fetching(0);
        let to = self.clone();
        std::thread::spawn(move || {
            let end = program().and_then(|exe| {
                let file = beside(&exe, "new");
                let r = download(&new, &file, &to).and_then(|()| unpack(&file)).and_then(|()| swap(&exe, &file));
                if r.is_err() { remove(&file); }
                r
            });
            to.lock().0 = match end {
                Ok(()) => State::Ready,
                Err(_) if to.stop.load(Ordering::Relaxed) => State::Found,
                Err(e) => { warn!("update: {e}"); State::Failed(e) }
            };
        });
    }
}

/// What an update replaces: the program's file, on a Mac the whole folder `Tashkent Stories.app`
#[cfg(not(target_os = "macos"))]
fn program() -> Result<PathBuf, String> { std::env::current_exe().map_err(|e| e.to_string()) }
#[cfg(target_os = "macos")]
fn program() -> Result<PathBuf, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    // an app opened straight from the downloads or from the .dmg runs from a place that cannot be written to
    if exe.components().any(|c| c.as_os_str() == "AppTranslocation") || exe.starts_with("/Volumes") { return Err("O‘yinni Applications papkasiga ko‘chirib, o‘sha yerdan oching".into()); }
    exe.ancestors().find(|p| p.extension().is_some_and(|e| e == "app")).map(Into::into).ok_or_else(|| "O‘yin papkasi topilmadi".into())
}
fn remove(p: &Path) { let _ = if p.is_dir() { fs::remove_dir_all(p) } else { fs::remove_file(p) }; }

/// On Windows the downloaded file is the program. On a Mac it is a disk image that holds the app, which takes the image's place
#[cfg(not(target_os = "macos"))]
fn unpack(_: &Path) -> Result<(), String> { Ok(()) }
#[cfg(target_os = "macos")]
fn unpack(file: &Path) -> Result<(), String> {
    use std::process::Command;
    let run = |c: &mut Command| { let o = c.output().map_err(|e| e.to_string())?; if o.status.success() { Ok(()) } else { Err(format!("Yangi versiyani ochib bo‘lmadi ({})", String::from_utf8_lossy(&o.stderr).trim())) } };
    let (disk, app) = (std::env::temp_dir().join(format!("tashkent-stories-{}", std::process::id())), beside(file, "app"));
    fs::create_dir_all(&disk).map_err(|e| e.to_string())?;
    remove(&app);
    let end = run(Command::new("/usr/bin/hdiutil").args(["attach", "-nobrowse", "-readonly", "-noautoopen", "-mountpoint"]).arg(&disk).arg(file)).and_then(|()| {
        let end = run(Command::new("/usr/bin/ditto").arg(disk.join("Tashkent Stories.app")).arg(&app)).and_then(|()| run(Command::new("/usr/bin/codesign").arg("--verify").arg(&app)));
        let _ = Command::new("/usr/bin/hdiutil").args(["detach", "-force"]).arg(&disk).output();
        end
    });
    let _ = fs::remove_dir(&disk);
    end.and_then(|()| { remove(file); fs::rename(&app, file).map_err(|e| e.to_string()) }).inspect_err(|_| remove(&app))
}

/// Starts the file that now stands in the place of this one
#[cfg(target_os = "macos")]
pub fn restart() -> std::io::Result<()> { std::process::Command::new("/usr/bin/open").arg("-n").arg(program().map_err(std::io::Error::other)?).spawn().map(drop) }
#[cfg(not(target_os = "macos"))]
pub fn restart() -> std::io::Result<()> { std::process::Command::new(std::env::current_exe()?.with_file_name(name())).spawn().map(drop) }
/// The name this file had when it was started: Linux follows a renamed file
fn name() -> std::ffi::OsString {
    static NAME: std::sync::OnceLock<std::ffi::OsString> = std::sync::OnceLock::new();
    NAME.get_or_init(|| std::env::current_exe().ok().and_then(|e| e.file_name().map(Into::into)).unwrap_or_default()).clone()
}

fn agent() -> ureq::Agent {
    // the system's own certificates: some networks and antivirus programs sign the traffic again with one that only Windows knows
    let tls = ureq::tls::TlsConfig::builder().provider(ureq::tls::TlsProvider::NativeTls).root_certs(ureq::tls::RootCerts::PlatformVerifier).build();
    ureq::Agent::config_builder().tls_config(tls).https_only(TRIAL.is_none()).user_agent("tashkent-stories").timeout_resolve(Some(Duration::from_secs(8))).timeout_connect(Some(Duration::from_secs(8)))
        .timeout_recv_response(Some(Duration::from_secs(20))).timeout_recv_body(Some(Duration::from_secs(3600))).build().new_agent()
}

fn look() -> Result<Option<New>, String> {
    let mut r = agent().get(LIST).header("Accept", "application/vnd.github+json").call().map_err(|e| e.to_string())?;
    let list = r.body_mut().with_config().limit(4 << 20).read_to_vec().map_err(|e| e.to_string())?;
    Ok(newest(&list, mine()))
}

fn download(new: &New, to: &Path, u: &Update) -> Result<(), String> {
    let r = agent().get(&new.url).call().map_err(|e| format!("GitHubga ulanib bo‘lmadi ({e})"))?;
    let mut file = fs::File::create(to).map_err(|e| format!("O‘yin turgan papkaga yozib bo‘lmadi ({e})"))?;
    let mut from = r.into_body().into_with_config().limit(MOST).reader();
    let sum = copy(&mut from, &mut file, new.size, |n| { u.lock().0 = State::Fetching(n); !u.stop.load(Ordering::Relaxed) })?;
    file.sync_all().map_err(|e| e.to_string())?;
    if sum != new.sha256 { return Err("Yuklangan fayl buzilgan, qayta urinib ko‘ring".into()); }
    #[cfg(unix)]
    { use std::os::unix::fs::PermissionsExt; fs::set_permissions(to, fs::Permissions::from_mode(0o755)).map_err(|e| e.to_string())?; }
    Ok(())
}

fn copy(from: &mut impl Read, to: &mut impl Write, size: u64, mut told: impl FnMut(u64) -> bool) -> Result<String, String> {
    let (mut sum, mut n, mut part) = (Sha256::new(), 0u64, vec![0u8; 1 << 16]);
    loop {
        let k = from.read(&mut part).map_err(|e| format!("Yuklash uzilib qoldi ({e})"))?;
        if k == 0 { break; }
        n += k as u64;
        if n > size { return Err("Yuklangan fayl kutilganidan katta".into()); }
        sum.update(&part[..k]);
        to.write_all(&part[..k]).map_err(|e| format!("Diskka yozib bo‘lmadi ({e})"))?;
        if !told(n) { return Err("To‘xtatildi".into()); }
    }
    if n != size { return Err("Yuklash oxirigacha bormadi".into()); }
    Ok(sum.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

fn beside(exe: &Path, end: &str) -> PathBuf {
    let mut n = exe.file_name().unwrap_or_default().to_os_string();
    n.push("."); n.push(end);
    exe.with_file_name(n)
}

/// Windows lets a running program be renamed but not overwritten
fn swap(exe: &Path, new: &Path) -> Result<(), String> {
    let old = beside(exe, "old");
    remove(&old);
    name();
    fs::rename(exe, &old).map_err(|e| format!("Eski faylni almashtirib bo‘lmadi ({e})"))?;
    fs::rename(new, exe).map_err(|e| { let _ = fs::rename(&old, exe); format!("Yangi faylni o‘rniga qo‘yib bo‘lmadi ({e})") })
}

/// Takes away the version that was replaced; it may still be closing
fn sweep() {
    let Ok(exe) = program() else { return };
    name();
    // a young one may be what another copy of the game is fetching now
    let new = beside(&exe, "new");
    if fs::metadata(&new).and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|a| a.as_secs() > 3600)) { remove(&new); }
    let old = beside(&exe, "old");
    for _ in 0..20 {
        remove(&old);
        if !old.exists() { return; }
        std::thread::sleep(Duration::from_millis(500));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn release(tag: &str, more: &str, digest: &str, url: &str) -> String {
        format!(r#"{{"tag_name":"{tag}"{more},"body":"Yangi","assets":[{{"name":"Tashkent-Stories.txt","size":1,"browser_download_url":"{url}x.txt","digest":{digest}}},{{"name":"Tashkent-Stories{KIND}","size":10,"browser_download_url":"{url}x{KIND}","digest":{digest}}}]}}"#)
    }
    #[test]
    fn picks_the_newest_that_can_be_checked() {
        let from = &format!("{FROM}tashkent-stories/releases/download/v1/");
        let good = format!("\"sha256:{}\"", "a".repeat(64));
        let list = format!("[{}]", [
            release("v0.2.0", "", &good, from), release("v0.10.0", "", &good, from), release("v0.9.0", "", &good, from),
            release("v3.0.0", r#","draft":true"#, &good, from), release("v4.0.0", r#","prerelease":true"#, &good, from),
            release("v5.0.0", "", "null", from), release("v6.0.0", "", &good, "https://example.com/"), release("sayt-7", "", &good, from),
        ].join(","));
        assert_eq!(newest(list.as_bytes(), [0, 1, 0]).unwrap().version, [0, 10, 0]);
        assert_eq!(newest(list.as_bytes(), [0, 10, 0]), None);
        assert_eq!(newest(b"{\"message\":\"rate limit\"}", [0, 1, 0]), None);
    }
    #[test]
    fn files_come_from_our_repository_whatever_its_name() {
        if TRIAL.is_some() { return; }
        assert!(ours("https://github.com/overlordbyte/tashkent-stories/releases/download/v0.1.1/Tashkent-Stories.exe"));
        assert!(ours("https://github.com/overlordbyte/another-name/releases/download/v0.1.1/Tashkent-Stories.exe"));
        for bad in ["https://github.com/someone/tashkent-stories/releases/download/v9.0.0/a.exe", "http://github.com/overlordbyte/tashkent-stories/releases/download/v9.0.0/a.exe",
            "https://github.com/overlordbyte/tashkent-stories/raw/main/a.exe", "https://github.com/overlordbyte//releases/download/v9.0.0/a.exe"] { assert!(!ours(bad), "{bad}"); }
    }
    #[test]
    fn notices_short_long_and_stopped_files() {
        let run = |size, go| copy(&mut &b"hello"[..], &mut Vec::new(), size, |_| go);
        assert_eq!(run(5, true).unwrap(), "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824");
        assert!(run(6, true).is_err() && run(4, true).is_err() && run(5, false).is_err());
    }
    #[test]
    fn swaps_files_and_puts_the_old_one_back() {
        let dir = std::env::temp_dir().join(format!("tsh-swap-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let (exe, new) = (dir.join("a.exe"), dir.join("a.exe.new"));
        fs::write(&exe, "1").unwrap(); fs::write(&new, "2").unwrap();
        swap(&exe, &new).unwrap();
        assert_eq!((fs::read_to_string(&exe).unwrap(), fs::read_to_string(dir.join("a.exe.old")).unwrap()), ("2".into(), "1".into()));
        assert!(swap(&exe, &new).is_err()); // nothing new there
        assert_eq!(fs::read_to_string(&exe).unwrap(), "2");
        fs::remove_dir_all(&dir).unwrap();
    }
    /// A disk image as mac-app.sh makes it, with a small app, takes the place of the app before it
    #[cfg(target_os = "macos")]
    #[test]
    fn a_mac_app_is_taken_out_of_its_disk_image() {
        use std::process::Command;
        let dir = std::env::temp_dir().join(format!("tsh-dmg-{}", std::process::id()));
        let app = dir.join("disk/Tashkent Stories.app");
        fs::create_dir_all(app.join("Contents/MacOS")).unwrap();
        fs::copy("/bin/echo", app.join("Contents/MacOS/a")).unwrap();
        fs::write(app.join("Contents/Info.plist"), r#"<plist version="1.0"><dict><key>CFBundleExecutable</key><string>a</string><key>CFBundleIdentifier</key><string>a.b</string></dict></plist>"#).unwrap();
        assert!(Command::new("codesign").args(["--force", "--sign", "-"]).arg(&app).status().unwrap().success());
        let (mine, new) = (dir.join("Tashkent Stories.app"), dir.join("Tashkent Stories.app.new"));
        fs::create_dir_all(&mine).unwrap(); fs::write(mine.join("before"), "1").unwrap();
        let made = (0..4).any(|_| Command::new("hdiutil").args(["create", "-ov", "-format", "UDZO", "-srcfolder"]).arg(dir.join("disk")).arg(dir.join("a.dmg")).status().unwrap().success());
        assert!(made);
        fs::rename(dir.join("a.dmg"), &new).unwrap();
        unpack(&new).unwrap();
        swap(&mine, &new).unwrap();
        assert!(mine.join("Contents/MacOS/a").is_file() && dir.join("Tashkent Stories.app.old/before").is_file() && !new.exists());
        fs::write(&new, "rubbish").unwrap();
        assert!(unpack(&new).is_err());
        fs::remove_dir_all(&dir).unwrap();
    }
}
