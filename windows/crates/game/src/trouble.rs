//! When something goes wrong: a journal in the player's folder, another way of drawing if the first does not start, and words the player can read.

use bevy::log::{BoxedLayer, tracing_subscriber::{self, Layer}};
use bevy::prelude::*;
use bevy::render::error_handler::{ErrorType, RenderErrorHandler};
use bevy::render::settings::{Backends, WgpuSettings};
use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

/// Ways of drawing, in the order they are tried. The first lets the system choose.
#[cfg(target_os = "macos")]
const WAYS: [(&str, Backends); 1] = [("metal", Backends::METAL)];
#[cfg(not(target_os = "macos"))]
const WAYS: [(&str, Backends); 3] = [("auto", Backends::from_bits_truncate(Backends::VULKAN.bits() | Backends::DX12.bits())), ("dx12", Backends::DX12), ("vulkan", Backends::VULKAN)];
static WAY: AtomicUsize = AtomicUsize::new(0);
/// The city has been drawn at least once
static SHOWN: AtomicBool = AtomicBool::new(false);
/// This is already the last way: do not start again
static LAST: AtomicBool = AtomicBool::new(false);
static TRIES: AtomicUsize = AtomicUsize::new(0);

pub fn file(name: &str) -> Option<PathBuf> { super::ui::folder().map(|d| d.join(name)) }
fn way_file() -> Option<PathBuf> { file("grafika.txt") }

/// "1 trying" is left behind by a start that ended before the first picture, also when the driver took the whole program down
fn next_way(left: &str, ways: usize) -> usize {
    let mut w = left.split_whitespace();
    let n = w.next().and_then(|n| n.parse().ok()).unwrap_or(0usize);
    if w.next() == Some("trying") { (n + 1) % ways } else { n % ways }
}
fn note(way: usize, trying: bool) { if let Some(f) = way_file() { let _ = fs::write(f, format!("{way}{}", if trying { " trying" } else { "" })); } }

/// Call first. `tries` counts the starts before this one.
pub fn begin(tries: usize) {
    let way = next_way(&way_file().and_then(|f| fs::read_to_string(f).ok()).unwrap_or_default(), WAYS.len());
    WAY.store(way, Ordering::Relaxed);
    TRIES.store(tries, Ordering::Relaxed);
    LAST.store(tries + 1 >= WAYS.len(), Ordering::Relaxed);
    note(way, true);
    let usual = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |p| {
        static ONCE: AtomicBool = AtomicBool::new(false);
        usual(p);
        if ONCE.swap(true, Ordering::SeqCst) { return; }
        let what = p.to_string();
        error!("{what}");
        if let Some(f) = file("xato.txt") { let _ = fs::write(f, format!("Tashkent Stories {}, {}\n{what}\n{}", env!("CARGO_PKG_VERSION"), WAYS[way].0, std::backtrace::Backtrace::capture())); }
        if !SHOWN.load(Ordering::Relaxed) && !LAST.load(Ordering::Relaxed) && again(tries + 1) { std::process::exit(1); }
        let short: String = what.chars().take(500).collect();
        let (first, place) = if cfg!(target_os = "macos") { ("macOS tizimini yangilang", "~/Library/Application Support/Tashkent Stories") } else { ("Videokarta drayverini yangilang", "%APPDATA%\\Tashkent Stories") };
        tell(&format!("O‘yin to‘xtab qoldi.\n\n1. {first} va qayta oching.\n2. Yordam bermasa, shu papkadagi jurnal.txt faylini yuboring:\n{place}\n\n{short}"));
    }));
}
fn again(tries: usize) -> bool { start(tries, &[]) }
fn start(tries: usize, more: &[String]) -> bool {
    let Ok(exe) = std::env::current_exe() else { return false };
    std::process::Command::new(exe).args(choices(std::env::args().skip(1).collect(), more)).arg("--tries").arg(tries.to_string()).spawn().is_ok()
}
/// The choices this start was given, without those that `more` says anew
fn choices(mut a: Vec<String>, more: &[String]) -> Vec<String> {
    for (name, n) in [("--tries", 2), ("--full", 2), ("--at", 2), ("--alone", 1), ("--lighter", 1)] {
        if name != "--tries" && more.is_empty() { continue; }
        while let Some(i) = a.iter().position(|x| x == name) { a.drain(i..(i + n).min(a.len())); }
    }
    a.extend_from_slice(more);
    a
}

pub fn drawing() -> WgpuSettings {
    let mut s = WgpuSettings { memory_hints: crate::memory::hints(), ..default() };
    if std::env::var_os("WGPU_BACKEND").is_none() { s.backends = Some(WAYS[WAY.load(Ordering::Relaxed)].1); }
    s
}

/// The usual answer to a drawing error is to close without a word
pub fn drawing_errors() -> RenderErrorHandler {
    RenderErrorHandler(|e, main, _| {
        if matches!(e.ty, ErrorType::OutOfMemory | ErrorType::DeviceLost) && lighter(main) { std::process::exit(1); }
        panic!("{:?}: {}", e.ty, e.description)
    })
}

/// The card is full, or does not answer any more: nothing that lies on it can be used again. The game starts anew where the player
/// was, and asks for less. False when it already asked for the least and came to this once more within two minutes.
fn lighter(main: &mut World) -> bool {
    let (was, shown) = (crate::memory::thrift(), SHOWN.load(Ordering::Relaxed));
    let now = || std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |t| t.as_secs());
    let last = file("yengil.txt");
    let soon = last.as_ref().and_then(|f| fs::read_to_string(f).ok()).and_then(|t| t.trim().parse::<u64>().ok()).is_some_and(|t| now().saturating_sub(t) < 120);
    if was == crate::memory::MOST && soon || !shown && LAST.load(Ordering::Relaxed) { return false; }
    if let Some(f) = last { let _ = fs::write(f, now().to_string()); }
    let way = WAY.load(Ordering::Relaxed);
    // less did not help: perhaps the other way of drawing does
    note(if was == crate::memory::MOST { (way + 1) % WAYS.len() } else { way }, false);
    crate::memory::keep(was + 1);
    if let Some(mut s) = main.get_resource_mut::<crate::missions::save::Save>() { s.write(); }
    let hero = main.get_resource::<crate::people::hero::Me>().map(|m| m.hero);
    let place = hero.and_then(|h| main.get::<crate::people::Person>(h)).map(|p| p.body.place).filter(|p| p.y > crate::metro::DEEP as f64);
    let mut more = vec!["--lighter".to_string()];
    if hero.is_some() { more.push("--alone".into()); }
    if let Some(p) = place { more.extend(["--at".into(), format!("{:.1},{:.1}", p.x, p.z)]); }
    warn!("starts again in a lighter way: {more:?}");
    start(if shown { 0 } else { TRIES.load(Ordering::Relaxed) + 1 }, &more)
}

/// The city is on the screen: this way of drawing works here
pub fn shown() {
    if !SHOWN.swap(true, Ordering::Relaxed) { note(WAY.load(Ordering::Relaxed), false); info!("the city is shown"); }
}
/// The player closed the game while it was loading: that is no failure
pub fn closed() { if !SHOWN.load(Ordering::Relaxed) { note(WAY.load(Ordering::Relaxed), false); } }

/// What is logged also goes to jurnal.txt, written at once so that it survives a crash
pub fn journal(_: &mut App) -> Option<BoxedLayer> {
    let f = file("jurnal.txt")?;
    // the start before this one stays readable
    let _ = fs::rename(&f, f.with_file_name("jurnal-oldingi.txt"));
    let mut f = fs::File::create(f).ok()?;
    let _ = writeln!(f, "Tashkent Stories {} on {} {}, drawing: {}", env!("CARGO_PKG_VERSION"), std::env::consts::OS, std::env::consts::ARCH, WAYS[WAY.load(Ordering::Relaxed)].0);
    Some(tracing_subscriber::fmt::layer().with_ansi(false).with_writer(Mutex::new(f)).boxed())
}

/// A plain window of the system, for when the game itself can draw nothing
#[cfg(all(windows, not(debug_assertions)))]
pub fn tell(text: &str) {
    #[link(name = "user32")]
    unsafe extern "system" { fn MessageBoxW(owner: *const u8, text: *const u16, title: *const u16, kind: u32) -> i32; }
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let (text, title) = (wide(text), wide("Tashkent Stories"));
    // SAFETY: both strings end with a zero and live until the window is closed. 0x50010: an error, in front of everything
    unsafe { MessageBoxW(std::ptr::null(), text.as_ptr(), title.as_ptr(), 0x50010); }
}
#[cfg(all(target_os = "macos", not(debug_assertions)))]
pub fn tell(text: &str) {
    eprintln!("{text}");
    let _ = std::process::Command::new("/usr/bin/osascript").args(["-e", "on run a", "-e", "display alert \"Tashkent Stories\" message (item 1 of a) as critical", "-e", "end run", text]).status();
}
#[cfg(not(all(any(windows, target_os = "macos"), not(debug_assertions))))]
pub fn tell(text: &str) { eprintln!("{text}"); }

#[cfg(test)]
mod tests {
    #[test]
    fn a_lighter_start_forgets_where_the_last_one_began() {
        let v = |s: &str| s.split_whitespace().map(String::from).collect::<Vec<_>>();
        assert_eq!(super::choices(v("--quality 1 --at 1,2 --tries 1 --alone"), &v("--lighter --alone --at 5,6")), v("--quality 1 --lighter --alone --at 5,6"));
        assert_eq!(super::choices(v("--at 1,2 --tries 2 --alone"), &[]), v("--at 1,2 --alone"));
    }
    #[test]
    fn a_failed_start_tries_another_way() {
        for (left, n) in [("", 0), ("0", 0), ("0 trying", 1), ("1", 1), ("1 trying", 2), ("2 trying", 0), ("rubbish", 0), ("9", 0)] { assert_eq!(super::next_way(left, 3), n, "{left}"); }
    }
}
