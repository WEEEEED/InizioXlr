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

pub fn documents() -> Option<std::path::PathBuf> {
    use windows::Win32::UI::Shell::{FOLDERID_Documents, SHGetKnownFolderPath, KF_FLAG_DEFAULT};
    unsafe {
        let p = SHGetKnownFolderPath(&FOLDERID_Documents, KF_FLAG_DEFAULT, None).ok()?;
        let s = p.to_string().ok();
        windows::Win32::System::Com::CoTaskMemFree(Some(p.0 as *const _));
        s.filter(|s| !s.is_empty()).map(Into::into)
    }
}

/// البرامج الثانية اللي تمسك المكسر: البرنامج الرسمي، و GoXLR Utility. نسختنا القديمة تقفلها main::come_over
const RIVALS: [&str; 4] = ["GoXLR App.exe", "GoXLR Beta App.exe", "goxlr-launcher.exe", "goxlr-daemon.exe"];

fn rivals() -> Vec<u32> {
    named(&RIVALS)
}

fn named(names: &[&str]) -> Vec<u32> {
    let mut v = vec![];
    unsafe {
        let Ok(s) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return v };
        let mut e = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        if Process32FirstW(s, &mut e).is_ok() {
            loop {
                let n = String::from_utf16_lossy(&e.szExeFile[..e.szExeFile.iter().position(|&c| c == 0).unwrap_or(0)]);
                if names.iter().any(|r| n.eq_ignore_ascii_case(r)) {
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
    !rivals().is_empty()
}

/// يقفلهم بهدوء، ولو ما قفلوا خلال ثواني يقفلهم غصب
pub fn close_official() {
    ask(&rivals());
    for _ in 0..40 {
        std::thread::sleep(std::time::Duration::from_millis(100));
        if !official_running() {
            return;
        }
    }
    end(&rivals());
}

/// يقفل برنامج بالغصب (نسختنا القديمة لو ما ردّت)
pub fn kill(exe: &str) {
    end(&named(&[exe]));
    std::thread::sleep(std::time::Duration::from_millis(500));
}

// كل هذا من ويندوز نفسه: برنامج يشغّل أوامر مخفية تحسبه برامج الحماية من البرامج الضارة وتحذفه

/// يطلب من نوافذهم تقفل
fn ask(pids: &[u32]) {
    use windows::core::BOOL;
    use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{EnumWindows, GetWindowThreadProcessId, PostMessageW, WM_CLOSE};
    unsafe extern "system" fn each(w: HWND, l: LPARAM) -> BOOL {
        let pids = &*(l.0 as *const &[u32]);
        let mut pid = 0;
        GetWindowThreadProcessId(w, Some(&mut pid));
        if pids.contains(&pid) {
            let _ = PostMessageW(Some(w), WM_CLOSE, WPARAM(0), LPARAM(0));
        }
        true.into()
    }
    if !pids.is_empty() {
        let _ = unsafe { EnumWindows(Some(each), LPARAM(&pids as *const &[u32] as isize)) };
    }
}

fn end(pids: &[u32]) {
    use windows::Win32::System::Threading::{OpenProcess, TerminateProcess, PROCESS_TERMINATE};
    for p in pids {
        unsafe {
            if let Ok(h) = OpenProcess(PROCESS_TERMINATE, false, *p) {
                let _ = TerminateProcess(h, 1);
                let _ = CloseHandle(h);
            }
        }
    }
}

pub fn open(url: &str) {
    use windows::core::{w, HSTRING};
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    unsafe {
        ShellExecuteW(None, w!("open"), &HSTRING::from(url), None, None, SW_SHOWNORMAL);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn closes_only_what_it_was_told() {
        // ping باسم ثاني: برنامج بدون نافذة ما يرد على الطلب، فيقفل بالغصب
        let d = std::env::temp_dir().join(format!("xlr-kill-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let run = |n: &str| {
            let f = d.join(n);
            std::fs::copy(r"C:\Windows\System32\PING.EXE", &f).unwrap();
            std::process::Command::new(f).args(["-n", "30", "127.0.0.1"]).stdout(std::process::Stdio::null()).spawn().unwrap()
        };
        let (mut a, mut b) = (run("xlr-one.exe"), run("xlr-two.exe"));
        ask(&[a.id()]);
        kill("xlr-one.exe");
        assert!(a.try_wait().unwrap().is_some() && b.try_wait().unwrap().is_none());
        end(&[b.id()]);
        b.wait().unwrap();
        let _ = std::fs::remove_dir_all(&d);
    }
}
