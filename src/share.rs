// وش ينعرض في الشير: شاشة، أو برنامج شغال، أو اللعبة (نلقاها لحالنا)
use serde_json::{json, Value};
use std::collections::HashSet;
use std::path::Path;
use windows::core::{BOOL, PWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub struct Screen {
    pub n: u32,
    pub h: isize,
    pub w: i32,
    pub t: i32,
    pub main: bool,
    /// ترتيبها لما ويندوز يعدّ الشاشات، ودسكورد يعرضها بنفس الترتيب
    pub at: usize,
}
/// الشاشات بترقيم ويندوز
pub fn screens() -> Vec<Screen> {
    unsafe extern "system" fn one(m: HMONITOR, _: HDC, _: *mut RECT, l: LPARAM) -> BOOL {
        let v = &mut *(l.0 as *mut Vec<Screen>);
        let mut i = MONITORINFOEXW::default();
        i.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
        if GetMonitorInfoW(m, &mut i.monitorInfo).as_bool() {
            let name = String::from_utf16_lossy(&i.szDevice);
            let r = i.monitorInfo.rcMonitor;
            let n = name.trim_end_matches('\0').rsplit("DISPLAY").next().and_then(|x| x.parse().ok()).unwrap_or(v.len() as u32 + 1);
            v.push(Screen { n, h: m.0 as isize, w: r.right - r.left, t: r.bottom - r.top, main: i.monitorInfo.dwFlags & 1 != 0, at: v.len() });
        }
        true.into()
    }
    let mut v: Vec<Screen> = vec![];
    unsafe {
        let _ = EnumDisplayMonitors(None, None, Some(one), LPARAM(&mut v as *mut _ as isize));
    }
    v.sort_by_key(|s| s.n);
    v
}

pub struct Win {
    pub h: isize,
    pub path: String,
    pub title: String,
    /// مغطي الشاشة كلها
    pub full: bool,
    pub front: bool,
    pub down: bool,
}
impl Win {
    pub fn exe(&self) -> String {
        exe(&self.path)
    }
}
fn exe(p: &str) -> String {
    Path::new(p).file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default()
}
pub unsafe fn path_of(h: HWND) -> (u32, String) {
    let mut pid = 0;
    GetWindowThreadProcessId(h, Some(&mut pid));
    let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return (pid, String::new()) };
    let mut b = [0u16; 1024];
    let mut n = b.len() as u32;
    let ok = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n).is_ok();
    let _ = CloseHandle(p);
    (pid, if ok { String::from_utf16_lossy(&b[..n as usize]) } else { String::new() })
}
/// نوافذ البرامج اللي قدام الشخص، من اللي فوق للي تحت
pub fn windows() -> Vec<Win> {
    unsafe extern "system" fn one(h: HWND, l: LPARAM) -> BOOL {
        let v = &mut *(l.0 as *mut Vec<Win>);
        let next: BOOL = true.into();
        let mut hid = 0u32;
        let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut hid as *mut _ as *mut _, 4);
        if hid != 0 || !IsWindowVisible(h).as_bool() || GetWindow(h, GW_OWNER).is_ok_and(|o| !o.is_invalid()) || GetWindowLongPtrW(h, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW.0 != 0 {
            return next;
        }
        let mut t = [0u16; 200];
        let n = GetWindowTextW(h, &mut t) as usize;
        let mut r = RECT::default();
        let down = IsIconic(h).as_bool();
        // دسكورد ما يعرض نافذة أصغر من 130
        if n == 0 || GetWindowRect(h, &mut r).is_err() || (!down && (r.right - r.left < 130 || r.bottom - r.top < 130)) {
            return next;
        }
        let (pid, mut path) = path_of(h);
        if pid == GetCurrentProcessId() {
            return next;
        }
        // برامج المتجر داخل إطار ويندوز: البرنامج نفسه جوه الإطار
        if exe(&path) == "applicationframehost.exe" {
            unsafe extern "system" fn inside(c: HWND, l: LPARAM) -> BOOL {
                let p = &mut *(l.0 as *mut String);
                let q = path_of(c).1;
                if !q.is_empty() && exe(&q) != "applicationframehost.exe" {
                    *p = q;
                    return false.into();
                }
                true.into()
            }
            let _ = EnumChildWindows(Some(h), Some(inside), LPARAM(&mut path as *mut _ as isize));
        }
        if path.is_empty() {
            return next;
        }
        let mut i = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut i);
        let m = i.rcMonitor;
        let full = !down && r.left <= m.left && r.top <= m.top && r.right >= m.right && r.bottom >= m.bottom;
        v.push(Win { h: h.0 as isize, path, title: String::from_utf16_lossy(&t[..n]), full, front: h == GetForegroundWindow(), down });
        next
    }
    let mut v: Vec<Win> = vec![];
    unsafe {
        let _ = EnumWindows(Some(one), LPARAM(&mut v as *mut _ as isize));
    }
    v
}

/// برامج تجي بكامل الشاشة أو تسكن في مجلدات الألعاب وهي مو لعبة
const NOT: &[&str] = &[
    "explorer", "discord", "discordptb", "discordcanary", "discorddevelopment", "discorddevelopment2", "sunbird", "inizioxlr", "goxlr app", "goxlr beta app", "obs64", "obs32", "streamlabs obs", "streamlabs desktop", "chrome", "msedge", "firefox", "opera", "brave", "vivaldi",
    "browser", "arc", "zen", "spotify", "steam", "steamwebhelper", "epicgameslauncher", "epicwebhelper", "riotclientservices", "riotclientux", "riot client", "leagueclientux", "battle.net", "eadesktop", "ealauncher", "ubisoftconnect", "upc", "galaxyclient", "rockstar games launcher", "launcher", "socialclubhelper",
    "minecraftlauncher", "tlauncher", "wallpaper32", "wallpaper64", "ui32", "taskmgr", "systemsettings", "code", "cursor", "devenv", "notepad", "windowsterminal", "cmd", "powershell", "pwsh", "vlc", "mpc-hc64", "potplayermini64", "photos", "video.ui", "applicationframehost", "shellexperiencehost", "startmenuexperiencehost", "searchhost",
    "lockapp", "textinputhost", "nvidia app", "nvidia overlay", "medal", "robloxstudiobeta", "unrealeditor", "unity", "blender", "photoshop", "telegram", "whatsapp", "claude", "gamebar", "xboxpcapp", "vencorddesktop", "cheatengine-x86_64", "crashreportclient",
];
const HOMES: &[&str] = &["\\steamapps\\common\\", "\\epic games\\", "\\riot games\\", "\\xboxgames\\", "\\ea games\\", "\\origin games\\", "\\ubisoft game launcher\\games\\", "\\rockstar games\\", "\\gog games\\", "\\gog galaxy\\games\\", "\\roblox\\versions\\", "\\fivem", "\\call of duty", "\\overwatch\\", "\\world of warcraft\\", "\\diablo ", "\\genshin impact", "\\games\\"];

/// قد ايش هذي لعبة. known = ويندوز نفسه عرفها لعبة
fn rank(w: &Win, known: bool) -> i32 {
    let (p, e) = (w.path.to_lowercase(), w.exe());
    let stem = e.strip_suffix(".exe").unwrap_or(&e);
    if NOT.contains(&stem) {
        return 0;
    }
    let java = matches!(stem, "javaw" | "java") && w.title.starts_with("Minecraft");
    let home = java || stem == "robloxplayerbeta" || HOMES.iter().any(|h| p.contains(h));
    let mut n = if known { 100 } else { 0 } + if home { 80 } else { 0 };
    // لعبة ما نعرف مكانها: قدامه وبكامل الشاشة
    if n > 0 || (w.full && w.front) {
        n += if w.full { 40 } else { 0 } + if w.front { 40 } else { 0 } - if w.down { 30 } else { 0 };
    }
    if n >= 80 { n } else { 0 }
}
/// الألعاب اللي سجلها ويندوز (شريط الألعاب) في الجهاز
fn listed() -> HashSet<String> {
    let mut l = HashSet::new();
    let Ok(k) = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER).open_subkey(r"System\GameConfigStore\Children") else { return l };
    for c in k.enum_keys().flatten() {
        if let Ok(p) = k.open_subkey(&c).and_then(|c| c.get_value::<String, _>("MatchedExeFullPath")) {
            l.insert(p.to_lowercase());
        }
    }
    l
}
/// نافذة اللعبة الشغالة
pub fn game() -> Option<Win> {
    let k = listed();
    let mut best: Option<(i32, Win)> = None;
    for w in windows() {
        let n = rank(&w, k.contains(&w.path.to_lowercase()));
        if n > best.as_ref().map_or(0, |b| b.0) {
            best = Some((n, w));
        }
    }
    best.map(|b| b.1)
}

/// اللي يفهمه زر الشير: «share» اللعبة، أو شاشة برقمها، أو برنامج بمساره
pub fn known(p: &[&str]) -> bool {
    match p {
        ["share"] => true,
        ["share", "screen", n] => n.parse::<u32>().is_ok(),
        ["share", "app", f] => exe(f).ends_with(".exe"),
        _ => false,
    }
}
/// المصدر زي ما يسميه دسكورد، أو ليش ما فيه
pub fn source(v: &str) -> Result<String, &'static str> {
    let p: Vec<&str> = v.split('\n').collect();
    match p[..] {
        ["share"] => game().map(|w| format!("window:{}", w.h)).ok_or("dgame"),
        ["share", "screen", n] => screens().iter().find(|s| s.n.to_string() == n).map(|s| format!("screen-handle:{}", s.h)).ok_or("dscreen"),
        ["share", "app", f] => {
            let (f, l) = (exe(f), windows());
            // نفس البرنامج له أكثر من نافذة: اللي فوق، والمصغرة آخر خيار
            l.iter().filter(|w| w.exe() == f).min_by_key(|w| w.down).map(|w| format!("window:{}", w.h)).ok_or("dapp")
        }
        _ => Err("derr"),
    }
}
/// وش يختار الشخص في نافذة الشير نفسها: شاشة بترتيبها من كم شاشة، أو نافذة بعنوانها
#[derive(Debug, PartialEq)]
pub enum Goal {
    Screen(usize, usize),
    Window(String),
}
pub fn goal(v: &str) -> Result<Goal, &'static str> {
    let s = source(v)?;
    if let Some(h) = s.strip_prefix("screen-handle:") {
        let l = screens();
        return l.iter().find(|x| x.h.to_string() == h).map(|x| Goal::Screen(x.at, l.len())).ok_or("dscreen");
    }
    let h = s.strip_prefix("window:").and_then(|h| h.parse().ok()).unwrap_or(0isize);
    windows().into_iter().find(|w| w.h == h).map(|w| Goal::Window(w.title)).ok_or("dapp")
}
/// للصفحة: الشاشات، والبرامج الشغالة الحين، واسم اللعبة لو لقيناها
pub fn list() -> Value {
    let mut seen = HashSet::new();
    let l: Vec<Value> = windows()
        .iter()
        .filter(|w| !matches!(w.exe().as_str(), "explorer.exe" | "textinputhost.exe" | "systemsettings.exe") && seen.insert(w.exe()))
        .take(40)
        .map(|w| json!({"v": w.path, "n": crate::apps::title(&w.path), "t": w.title}))
        .collect();
    let g = game().map(|w| crate::apps::title(&w.path));
    json!({"screens": screens().iter().map(|s| json!({"n": s.n, "w": s.w, "h": s.t, "main": s.main})).collect::<Vec<_>>(), "apps": l, "game": g})
}

#[cfg(test)]
mod tests {
    use super::*;
    fn w(path: &str, title: &str, full: bool, front: bool) -> Win {
        Win { h: 1, path: path.into(), title: title.into(), full, front, down: false }
    }
    #[test]
    fn a_game_is_told_from_a_program() {
        assert!(rank(&w(r"D:\Steam\steamapps\common\Rust\RustClient.exe", "Rust", true, true), false) > 0);
        assert!(rank(&w(r"D:\Steam\steamapps\common\Rust\RustClient.exe", "Rust", false, false), false) > 0, "behind another window");
        assert!(rank(&w(r"C:\Program Files\Java\bin\javaw.exe", "Minecraft 1.21", false, true), false) > 0);
        assert_eq!(rank(&w(r"C:\Program Files\Java\bin\javaw.exe", "Some tool", false, true), false), 0);
        assert!(rank(&w(r"E:\Stuff\MyGame.exe", "My Game", true, true), false) > 0, "full and in front");
        assert_eq!(rank(&w(r"E:\Stuff\tool.exe", "Tool", false, true), false), 0);
        assert!(rank(&w(r"E:\Stuff\tool.exe", "Tool", false, false), true) > 0, "Windows knows it");
        for p in [r"C:\Program Files\Google\Chrome\Application\chrome.exe", r"D:\Steam\steamapps\common\wallpaper_engine\wallpaper64.exe", r"C:\Windows\explorer.exe", r"C:\Users\x\AppData\Local\DiscordPhoenix\app\DiscordDevelopment.exe"] {
            assert_eq!(rank(&w(p, "x", true, true), true), 0, "{p}");
        }
        let (a, b) = (w(r"D:\Games\A\a.exe", "A", true, true), w(r"D:\Games\B\b.exe", "B", false, false));
        assert!(rank(&a, false) > rank(&b, false));
    }
    #[test]
    fn screens_are_there() {
        let s = screens();
        assert!(!s.is_empty() && s.iter().filter(|x| x.main).count() == 1);
        assert_eq!(source(&format!("share\nscreen\n{}", s[0].n)), Ok(format!("screen-handle:{}", s[0].h)));
        assert_eq!(goal(&format!("share\nscreen\n{}", s[0].n)), Ok(Goal::Screen(s[0].at, s.len())));
        assert_eq!(source("share\nscreen\n99"), Err("dscreen"));
        assert_eq!(source("share\napp\nC:\\no\\such-program.exe"), Err("dapp"));
        assert!(known(&["share"]) && known(&["share", "app", "C:\\x\\a.exe"]) && !known(&["share", "app", "x"]) && !known(&["share", "screen", "x"]));
    }
    /// يطبع اللي على هالجهاز: cargo test share::tests::here -- --ignored --nocapture
    #[test]
    #[ignore]
    fn here() {
        println!("{:#}", list());
        for w in windows() {
            println!("{} {} full {} front {} down {} rank {}", w.h, w.exe(), w.full, w.front, w.down, rank(&w, listed().contains(&w.path.to_lowercase())));
        }
        println!("{:?}", screens().iter().map(|s| (s.n, s.h)).collect::<Vec<_>>());
    }
}
