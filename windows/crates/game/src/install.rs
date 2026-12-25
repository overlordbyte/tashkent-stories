//! Puts the game on the computer as other games are: a folder of its own, shortcuts on the desktop and in the Start menu, and an entry
//! among the installed apps with which it can be taken away again. The downloaded file does this by itself; no administrator is needed,
//! because everything lies in the player's own part of the system, where the game may also replace itself with a newer version.
//! What the player has reached lies elsewhere (`ui::folder`) and stays.

use std::fs;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, IPersistFile};
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, REG_DWORD, REG_SZ, RRF_RT_REG_SZ, RegDeleteTreeW, RegGetValueW, RegSetKeyValueW};
use windows::Win32::UI::Controls::{TASKDIALOG_BUTTON, TASKDIALOGCONFIG, TDCBF_CANCEL_BUTTON, TDF_ALLOW_DIALOG_CANCELLATION, TDF_USE_COMMAND_LINKS, TDF_VERIFICATION_FLAG_CHECKED};
use windows::Win32::UI::Shell::{FOLDERID_Desktop, FOLDERID_LocalAppData, FOLDERID_Programs, FOLDERID_UserProgramFiles, IShellLinkW, KF_FLAG_CREATE, SHGetKnownFolderPath, ShellLink};
use windows::Win32::UI::WindowsAndMessaging::{IDYES, MB_ICONERROR, MB_ICONINFORMATION, MB_ICONQUESTION, MB_YESNO, MESSAGEBOX_STYLE, MessageBoxW};
use windows::core::{BOOL, GUID, HRESULT, HSTRING, Interface, PCWSTR, s, w};

const NAME: &str = "Tashkent Stories";
const FILE: &str = "Tashkent-Stories.exe";
const KEY: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Uninstall\TashkentStories");
/// No black window for the helpers
const QUIET: u32 = 0x0800_0000;

fn known(id: &GUID) -> Option<PathBuf> {
    // SAFETY: the text is copied before the system gets its memory back
    unsafe {
        let p = SHGetKnownFolderPath(id, KF_FLAG_CREATE, None).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as _));
        s.map(PathBuf::from)
    }
}
/// C:\Users\...\AppData\Local\Programs\Tashkent Stories
fn home() -> Option<PathBuf> { known(&FOLDERID_UserProgramFiles).or_else(|| known(&FOLDERID_LocalAppData).map(|d| d.join("Programs"))).map(|d| d.join(NAME)) }
fn links() -> Vec<PathBuf> { [&FOLDERID_Desktop, &FOLDERID_Programs].into_iter().filter_map(known).map(|d| d.join(format!("{NAME}.lnk"))).collect() }
fn same(a: &Path, b: &Path) -> bool { match (a.canonicalize(), b.canonicalize()) { (Ok(a), Ok(b)) => a == b, _ => false } }

/// What is installed: its version, if its file is there
fn installed(exe: &Path) -> Option<crate::update::Version> {
    if !exe.is_file() { return None; }
    let (mut text, mut size) = ([0u16; 64], 128u32);
    // SAFETY: the system writes at most `size` bytes into `text`
    let r = unsafe { RegGetValueW(HKEY_CURRENT_USER, KEY, w!("DisplayVersion"), RRF_RT_REG_SZ, None, Some(text.as_mut_ptr() as _), Some(&mut size)) };
    if r != ERROR_SUCCESS { return Some([0; 3]); }
    crate::update::version(String::from_utf16_lossy(&text).trim_end_matches('\0')).or(Some([0; 3]))
}

/// Call first. True: this start is over, the installed game was opened instead or the player closed the window
pub fn begin() -> bool {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let Some(home) = home() else { return false };
    if args.first().is_some_and(|a| a == "--uninstall") { remove(&home); return true; }
    let (Ok(me), exe) = (std::env::current_exe(), home.join(FILE)) else { return false };
    if same(&me, &exe) {
        // the game may have replaced itself with a newer version
        if installed(&exe) != Some(crate::update::mine()) { let _ = enter(&home, &exe); }
        return false;
    }
    if !args.is_empty() { return false; } // somebody tries something out
    let mine = crate::update::mine();
    let was = installed(&exe);
    if was.is_some_and(|v| v >= mine) { return open(&exe); }
    let (title, text, go) = if was.is_some() {
        (format!("{NAME} {} ga yangilash", env!("CARGO_PKG_VERSION")), "Kompyuteringizda o‘yinning eskiroq versiyasi bor. Saqlangan o‘yiningiz joyida qoladi.".to_string(), "Yangilash")
    } else {
        (format!("{NAME} ni o‘rnatish"), format!("O‘yin shu papkaga o‘rnatiladi:\n{}\n\nKerakli joy: {} MB. Keyin uni Windows sozlamalaridagi ilovalar ro‘yxatidan o‘chirsa bo‘ladi.", home.display(), fs::metadata(&me).map_or(0, |m| m.len() >> 20)), "O‘rnatish")
    };
    let (answer, desk) = ask(&title, &text, &[go, "O‘rnatmasdan o‘ynash"], Some("Ish stoliga yorliq qo‘yish"));
    match answer {
        Some(0) => match put(&me, &home, &exe, desk) {
            Ok(()) => open(&exe),
            Err(e) => { say(&format!("O‘yinni o‘rnatib bo‘lmadi.\n\n{e}\n\nHozir u o‘rnatilmasdan ochiladi."), MB_ICONERROR); false }
        },
        Some(_) => false,
        None => true,
    }
}
fn open(exe: &Path) -> bool { Command::new(exe).current_dir(exe.parent().unwrap_or(exe)).spawn().is_ok() }

fn put(me: &Path, home: &Path, exe: &Path, desk: bool) -> Result<(), String> {
    fs::create_dir_all(home).map_err(|e| format!("Papka ochilmadi: {e}"))?;
    let new = home.join(format!("{FILE}.new"));
    let copy = || -> std::io::Result<()> {
        let (mut from, mut to) = (fs::File::open(me)?, fs::File::create(&new)?);
        std::io::copy(&mut from, &mut to)?;
        to.sync_all()
    };
    if let Err(e) = copy() { let _ = fs::remove_file(&new); return Err(format!("Nusxalab bo‘lmadi: {e}")); }
    // a running game can be renamed but not overwritten; its next start takes the old file away
    let old = home.join(format!("{FILE}.old"));
    let _ = fs::remove_file(&old);
    if exe.exists() { fs::rename(exe, &old).map_err(|e| format!("Eski faylni almashtirib bo‘lmadi: {e}"))?; }
    if let Err(e) = fs::rename(&new, exe) { let _ = fs::rename(&old, exe); return Err(format!("Yangi faylni o‘rniga qo‘yib bo‘lmadi: {e}")); }
    enter(home, exe)?;
    for l in links() { if desk || known(&FOLDERID_Programs).is_some_and(|p| l.starts_with(p)) { link(&l, exe).map_err(|e| format!("Yorliq qo‘yilmadi: {e}"))?; } }
    Ok(())
}

/// The entry among the installed apps
fn enter(home: &Path, exe: &Path) -> Result<(), String> {
    let text = |name: PCWSTR, t: String| {
        let t: Vec<u16> = t.encode_utf16().chain([0]).collect();
        // SAFETY: the length is that of the text, in bytes
        unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, KEY, name, REG_SZ.0, Some(t.as_ptr() as _), t.len() as u32 * 2) }.ok().map_err(|e| format!("Ro‘yxatga yozib bo‘lmadi: {e}"))
    };
    let number = |name: PCWSTR, n: u32| unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, KEY, name, REG_DWORD.0, Some(&n as *const u32 as _), 4) }.ok().map_err(|e| e.to_string());
    text(w!("DisplayName"), NAME.into())?;
    text(w!("DisplayVersion"), env!("CARGO_PKG_VERSION").into())?;
    text(w!("Publisher"), NAME.into())?;
    text(w!("DisplayIcon"), exe.display().to_string())?;
    text(w!("InstallLocation"), home.display().to_string())?;
    text(w!("UninstallString"), format!("\"{}\" --uninstall", exe.display()))?;
    number(w!("NoModify"), 1)?;
    number(w!("NoRepair"), 1)?;
    number(w!("EstimatedSize"), fs::metadata(exe).map_or(0, |m| (m.len() >> 10) as u32))
}

fn link(at: &Path, exe: &Path) -> windows::core::Result<()> {
    // SAFETY: usual calls to the system; the texts live until they return
    unsafe {
        let ours = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
        let r = (|| {
            let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
            l.SetPath(&HSTRING::from(exe))?;
            l.SetWorkingDirectory(&HSTRING::from(exe.parent().unwrap_or(exe)))?;
            l.SetDescription(&HSTRING::from(NAME))?;
            l.cast::<IPersistFile>()?.Save(&HSTRING::from(at), true)
        })();
        if ours { CoUninitialize(); }
        r
    }
}

fn remove(home: &Path) {
    let (answer, all) = ask(&format!("{NAME} ni o‘chirish"), "O‘yin, uning yorliqlari va ilovalar ro‘yxatidagi yozuvi o‘chiriladi.", &["O‘chirish"], Some("Saqlangan o‘yin va sozlamalarni ham o‘chirish"));
    if answer != Some(0) { return; }
    for l in links() { let _ = fs::remove_file(l); }
    // SAFETY: only the game's own entry
    unsafe { let _ = RegDeleteTreeW(HKEY_CURRENT_USER, KEY); }
    if all && let Some(d) = crate::ui::folder() { for f in SAVED { let _ = fs::remove_file(d.join(f)); } let _ = fs::remove_dir(d); }
    for end in [".new", ".old"] { let _ = fs::remove_file(home.join(format!("{FILE}{end}"))); }
    // a program cannot delete itself while it runs: two seconds later its file goes, and the folder if nothing else lies in it
    let exe = home.join(FILE);
    say("O‘yin o‘chirildi.", MB_ICONINFORMATION);
    let _ = Command::new("cmd").raw_arg(format!("/d /c ping -n 3 127.0.0.1 >nul & del /q \"{}\" & rmdir \"{}\"", exe.display(), home.display())).current_dir(std::env::temp_dir()).creation_flags(QUIET).spawn();
}
/// Everything the game writes into the player's folder
const SAVED: [&str; 13] = ["settings.json", "missiyalar.json", "missiyalar.yangi", "missiyalar.zaxira.json", "minds.json", "grafika.txt", "xotira.txt", "yengil.txt", "settings.yangi", "xato.txt", "jurnal.txt", "jurnal-oldingi.txt", "tezlik.txt"];

type Dialog = unsafe extern "system" fn(*const TASKDIALOGCONFIG, *mut i32, *mut i32, *mut BOOL) -> HRESULT;

/// A window of the system with a button for each choice; none: it was closed. Also whether the box below is ticked
fn ask(title: &str, text: &str, choices: &[&str], tick: Option<&str>) -> (Option<usize>, bool) {
    let (head, body, tick) = (HSTRING::from(title), HSTRING::from(text), tick.map(HSTRING::from));
    let words: Vec<_> = choices.iter().map(|c| HSTRING::from(*c)).collect();
    let buttons: Vec<_> = words.iter().enumerate().map(|(i, w)| TASKDIALOG_BUTTON { nButtonID: 100 + i as i32, pszButtonText: PCWSTR(w.as_ptr()) }).collect();
    let start = choices.len() > 1; // installing puts the shortcut there unless told otherwise; nothing that was saved goes unless told so
    let c = TASKDIALOGCONFIG {
        cbSize: size_of::<TASKDIALOGCONFIG>() as u32, dwFlags: TDF_USE_COMMAND_LINKS | TDF_ALLOW_DIALOG_CANCELLATION | if start { TDF_VERIFICATION_FLAG_CHECKED } else { Default::default() }, dwCommonButtons: TDCBF_CANCEL_BUTTON,
        pszWindowTitle: w!("Tashkent Stories"), pszMainInstruction: PCWSTR(head.as_ptr()), pszContent: PCWSTR(body.as_ptr()), cButtons: buttons.len() as u32, pButtons: buttons.as_ptr(), nDefaultButton: 100,
        pszVerificationText: tick.as_ref().map_or(PCWSTR::null(), |t| PCWSTR(t.as_ptr())), ..Default::default()
    };
    // SAFETY: the function has this shape since Windows Vista, and everything it reads lives until it returns
    unsafe {
        // asked for by name: a system without it must still be able to start the game
        if let Some(f) = LoadLibraryW(w!("comctl32.dll")).ok().and_then(|l| GetProcAddress(l, s!("TaskDialogIndirect"))) {
            let f: Dialog = std::mem::transmute(f);
            let (mut button, mut ticked) = (0, BOOL(0));
            if f(&c, &mut button, std::ptr::null_mut(), &mut ticked).is_ok() { return (button.checked_sub(100).filter(|b| (0..choices.len() as i32).contains(b)).map(|b| b as usize), ticked.as_bool()); }
        }
        let yes = MessageBoxW(None, &HSTRING::from(format!("{title}\n\n{text}\n\n{}?", choices[0])), w!("Tashkent Stories"), MB_YESNO | MB_ICONQUESTION) == IDYES;
        (if yes { Some(0) } else if start { Some(1) } else { None }, start)
    }
}
fn say(text: &str, kind: MESSAGEBOX_STYLE) { unsafe { MessageBoxW(None, &HSTRING::from(text), w!("Tashkent Stories"), kind); } }
