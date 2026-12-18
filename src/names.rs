//! The app's name, and the move from the name it had before (until 1.5.0). The first start under the new name takes
//! the person's settings along and clears what the old one left: its folder, its shortcuts, its line in "Installed
//! apps" and its start with Windows. The installer uses this file too.
//! The old name is put together here, so the word isn't written in the source.
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use std::{env, fs, thread};
use windows::core::HSTRING;
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::System::Threading::{OpenEventW, OpenMutexW, SetEvent, EVENT_MODIFY_STATE, SYNCHRONIZATION_SYNCHRONIZE};
use winreg::enums::{HKEY_CURRENT_USER, KEY_READ, KEY_WRITE};
use winreg::RegKey;

pub const NAME: &str = "InizioXlr";
pub const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
pub const UNINST: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall";

pub fn old() -> String {
    format!("W{}DXlr", "E".repeat(4))
}

fn var(k: &str) -> PathBuf {
    PathBuf::from(env::var_os(k).unwrap_or_default())
}

/// Where things of the app live: its folder is `<local>\<name>`, its settings `<roaming>\<name>`.
#[derive(Clone)]
pub struct Places {
    pub local: PathBuf,
    pub roaming: PathBuf,
    pub desk: PathBuf,
    pub start: PathBuf,
}

impl Places {
    pub fn real() -> Self {
        Places {
            local: var("LOCALAPPDATA"),
            roaming: var("APPDATA"),
            desk: desktop().unwrap_or_else(|| var("USERPROFILE").join("Desktop")),
            start: var("APPDATA").join(r"Microsoft\Windows\Start Menu\Programs"),
        }
    }
}

pub fn desktop() -> Option<PathBuf> {
    let k = RegKey::predef(HKEY_CURRENT_USER).open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Explorer\User Shell Folders").ok()?;
    let v: String = k.get_value("Desktop").ok()?;
    let mut out = String::new();
    let mut rest = v.as_str();
    // the value is written with %USERPROFILE% in it
    while let Some(a) = rest.find('%') {
        let b = rest[a + 1..].find('%')? + a + 1;
        out += &rest[..a];
        out += &env::var(&rest[a + 1..b]).ok()?;
        rest = &rest[b + 1..];
    }
    out += rest;
    Some(PathBuf::from(out)).filter(|p| p.is_dir())
}

/// The app holds a named mutex while it runs.
pub fn up(name: &str) -> bool {
    unsafe {
        match OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, false, &HSTRING::from(format!("{name}One"))) {
            Ok(h) => {
                let _ = CloseHandle(h);
                true
            }
            Err(_) => false,
        }
    }
}

/// Asks a running app to close itself and waits until it has.
pub fn quit(name: &str) -> bool {
    unsafe {
        if let Ok(h) = OpenEventW(EVENT_MODIFY_STATE, false, &HSTRING::from(format!("{name}Quit"))) {
            let _ = SetEvent(h);
            let _ = CloseHandle(h);
        }
    }
    let t = Instant::now();
    while up(name) {
        if t.elapsed() > Duration::from_secs(10) {
            return false;
        }
        thread::sleep(Duration::from_millis(150));
    }
    true
}

/// The person's settings. Once there are settings under the new name, the old ones are left alone.
pub fn bring_settings(p: &Places) {
    let (from, to) = (p.roaming.join(old()), p.roaming.join(NAME));
    if !from.is_dir() || to.join("state.json").exists() {
        return;
    }
    let _ = fs::create_dir_all(&to);
    let Ok(list) = fs::read_dir(&from) else { return };
    // the settings file goes last: while it is missing, a move that was cut short starts again
    let mut list: Vec<PathBuf> = list.flatten().map(|e| e.path()).collect();
    list.sort_by_key(|f| f.ends_with("state.json"));
    let mut all = true;
    for f in list {
        let Some(n) = f.file_name().map(|n| to.join(n)) else { continue };
        if n.is_dir() {
            let _ = fs::remove_dir_all(&n);
        } else {
            let _ = fs::remove_file(&n);
        }
        // the old window's browser may hold its files for a moment after it closed
        let moved = (0..12).any(|k| {
            if k > 0 {
                thread::sleep(Duration::from_millis(250));
            }
            fs::rename(&f, &n).is_ok()
        });
        all &= moved || copy(&f, &n);
    }
    if all {
        let _ = fs::remove_dir_all(&from);
    }
}

fn copy(from: &Path, to: &Path) -> bool {
    if !from.is_dir() {
        return fs::copy(from, to).is_ok();
    }
    let _ = fs::create_dir_all(to);
    let Ok(list) = fs::read_dir(from) else { return false };
    list.flatten().fold(true, |ok, e| copy(&e.path(), &to.join(e.file_name())) & ok)
}

/// What the old name left on the PC. `real` is off in tests, which keep away from the registry.
pub fn clear_old(p: &Places, real: bool) {
    let o = old();
    let _ = fs::remove_dir_all(p.local.join(&o));
    for d in [&p.desk, &p.start] {
        let _ = fs::remove_file(d.join(format!("{o}.lnk")));
    }
    if real {
        let u = RegKey::predef(HKEY_CURRENT_USER);
        let _ = u.delete_subkey_all(format!(r"{UNINST}\{o}"));
        if let Ok(k) = u.open_subkey_with_flags(RUN, KEY_READ | KEY_WRITE) {
            let _ = k.delete_value(&o);
        }
    }
}

/// True when this copy sits in the old name's folder: older launchers put it there, look for it there, and take it
/// away from there, so it stays.
#[allow(dead_code)] // the installer has no use for it
pub fn in_old_folder(p: &Places) -> bool {
    let d = format!("{}\\", p.local.join(old()).display()).to_lowercase();
    env::current_exe().is_ok_and(|e| e.display().to_string().to_lowercase().starts_with(&d))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place(n: &str) -> Places {
        let r = env::temp_dir().join(format!("xlr-names-{}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&r);
        let p = Places { local: r.join("local"), roaming: r.join("roaming"), desk: r.join("desk"), start: r.join("start") };
        for d in [&p.local, &p.roaming, &p.desk, &p.start] {
            fs::create_dir_all(d).unwrap();
        }
        p
    }

    #[test]
    fn settings_move_once() {
        let p = place("move");
        let (o, n) = (p.roaming.join(old()), p.roaming.join(NAME));
        fs::create_dir_all(o.join("sounds")).unwrap();
        fs::create_dir_all(o.join("web").join("a")).unwrap();
        fs::write(o.join("state.json"), "mine").unwrap();
        fs::write(o.join("ui.json"), "ar").unwrap();
        fs::write(o.join("sounds").join("x.mp3"), "x").unwrap();
        // the installer may have written the language already
        fs::create_dir_all(&n).unwrap();
        fs::write(n.join("ui.json"), "en").unwrap();
        bring_settings(&p);
        assert_eq!(fs::read_to_string(n.join("state.json")).unwrap(), "mine");
        assert_eq!(fs::read_to_string(n.join("ui.json")).unwrap(), "ar");
        assert!(n.join("sounds").join("x.mp3").exists() && n.join("web").join("a").is_dir());
        assert!(!o.exists());
        // settings under the new name are never replaced
        fs::create_dir_all(&o).unwrap();
        fs::write(o.join("state.json"), "older").unwrap();
        bring_settings(&p);
        assert_eq!(fs::read_to_string(n.join("state.json")).unwrap(), "mine");
    }

    #[test]
    fn nothing_to_move() {
        let p = place("none");
        bring_settings(&p);
        assert!(!p.roaming.join(NAME).exists());
    }

    #[test]
    fn old_things_go() {
        let p = place("clear");
        let o = old();
        fs::create_dir_all(p.local.join(&o)).unwrap();
        fs::write(p.local.join(&o).join(format!("{o}.exe")), "x").unwrap();
        fs::write(p.desk.join(format!("{o}.lnk")), "x").unwrap();
        fs::write(p.start.join(format!("{o}.lnk")), "x").unwrap();
        fs::write(p.desk.join("other.lnk"), "x").unwrap();
        clear_old(&p, false);
        assert!(!p.local.join(&o).exists() && !p.desk.join(format!("{o}.lnk")).exists() && !p.start.join(format!("{o}.lnk")).exists());
        assert!(p.desk.join("other.lnk").exists());
    }
}
