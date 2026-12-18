// أدوات ويندوز: مجلد البيانات، التشغيل مع الويندوز، البرنامج الرسمي
use std::path::PathBuf;
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS};

pub fn data() -> PathBuf {
    let p = match std::env::var_os("WXLR_DATA") {
        Some(d) => PathBuf::from(d),
        None => PathBuf::from(std::env::var("APPDATA").unwrap_or_else(|_| ".".into())).join(crate::names::NAME),
    };
    let _ = std::fs::create_dir_all(&p);
    p
}

pub fn set_run(name: &str, cmd: Option<String>) {
    let k = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER);
    if let Ok((r, _)) = k.create_subkey("Software\\Microsoft\\Windows\\CurrentVersion\\Run") {
        match cmd {
            Some(c) => {
                let _ = r.set_value(name, &c);
            }
            None => {
                let _ = r.delete_value(name);
            }
        }
    }
}

fn procs(name: &str) -> Vec<u32> {
    let mut v = vec![];
    unsafe {
        let Ok(s) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return v };
        let mut e = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        if Process32FirstW(s, &mut e).is_ok() {
            loop {
                let n = String::from_utf16_lossy(&e.szExeFile[..e.szExeFile.iter().position(|&c| c == 0).unwrap_or(0)]);
                if n.eq_ignore_ascii_case(name) {
                    v.push(e.th32ProcessID);
                }
                if Process32NextW(s, &mut e).is_err() {
                    break;
                }
            }
        }
        let _ = CloseHandle(s);
    }
    v
}

pub fn official_running() -> bool {
    !procs("GoXLR App.exe").is_empty()
}

/// يقفل GoXLR App بهدوء، ولو ما قفل خلال ثواني يقفله غصب
pub fn close_official() {
    use std::os::windows::process::CommandExt;
    let run = |force: bool| {
        let mut c = std::process::Command::new("taskkill");
        if force {
            c.arg("/F");
        }
        let _ = c.args(["/IM", "GoXLR App.exe"]).creation_flags(0x0800_0000).output();
    };
    run(false);
    for _ in 0..40 {
        std::thread::sleep(std::time::Duration::from_millis(100));
        if !official_running() {
            return;
        }
    }
    run(true);
}

/// يقفل برنامج بالغصب (نسختنا القديمة لو ما ردّت)
pub fn kill(exe: &str) {
    use std::os::windows::process::CommandExt;
    let _ = std::process::Command::new("taskkill").args(["/F", "/IM", exe]).creation_flags(0x0800_0000).output();
    std::thread::sleep(std::time::Duration::from_millis(500));
}

pub fn open(url: &str) {
    use std::os::windows::process::CommandExt;
    let _ = std::process::Command::new("cmd").args(["/C", "start", "", url]).creation_flags(0x0800_0000).spawn();
}
