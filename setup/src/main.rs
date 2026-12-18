//! WEEEEDXlr-Setup.exe: puts the app in %LOCALAPPDATA%\WEEEEDXlr (the same place the Inizio launcher uses),
//! makes its shortcuts, registers it in "Installed apps" and starts it. Run with --uninstall (that's what
//! Windows does from "Installed apps") it removes everything again and gives the official app its place back.
//! WXLR_SETUP_ROOT keeps everything inside a test folder and never touches the real app.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use serde_json::{json, Value};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use std::{env, fs, thread};
use tao::dpi::{LogicalSize, PhysicalPosition};
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy};
use tao::platform::windows::{IconExtWindows, WindowBuilderExtWindows, WindowExtWindows};
use tao::window::{Icon, WindowBuilder};
use windows::core::{w, HSTRING};
use windows::Win32::Foundation::*;
use windows::Win32::Globalization::GetUserDefaultUILanguage;
use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE};
use windows::Win32::System::Threading::{OpenEventW, OpenMutexW, SetEvent, EVENT_MODIFY_STATE, SYNCHRONIZATION_SYNCHRONIZE};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyboardLayoutList, HKL};
use windows::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONWARNING};
use winreg::enums::{HKEY_CLASSES_ROOT, HKEY_CURRENT_USER};
use winreg::RegKey;
use wry::{WebContext, WebViewBuilder};

const APP: &[u8] = include_bytes!("../../target/release/weeeedxlr.exe");
const PAGE: &str = include_str!("setup.html");
const ICON: &[u8] = include_bytes!("../../assets/app.png");
const VER: &str = env!("XLR_VER");
const NO_WINDOW: u32 = 0x0800_0000;
const UNINST: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\WEEEEDXlr";
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const DRIVER: &str = r"CLSID\{024D0372-641F-4B7B-8140-F4DFE458C982}";
const OFFICIAL: &str = r"C:\Program Files (x86)\TC-Helicon\GOXLR\GoXLR App.exe";

/// The install folder to delete once this process has ended (it can't delete itself while it runs).
static LATER: Mutex<Option<PathBuf>> = Mutex::new(None);

enum Ev {
    Js(String),
    Drag,
    Min,
    Close,
}

#[derive(Clone)]
struct At {
    test: bool,
    dir: PathBuf,
    data: PathBuf,
    desk: PathBuf,
    start: PathBuf,
}

impl At {
    fn new() -> Self {
        let var = |k: &str| PathBuf::from(env::var(k).unwrap_or_default());
        if let Some(root) = env::var_os("WXLR_SETUP_ROOT").map(PathBuf::from) {
            return At { test: true, dir: root.join("app"), data: root.join("data"), desk: root.join("desktop"), start: root.join("start") };
        }
        At {
            test: false,
            dir: var("LOCALAPPDATA").join("WEEEEDXlr"),
            data: var("APPDATA").join("WEEEEDXlr"),
            desk: desktop().unwrap_or_else(|| var("USERPROFILE").join("Desktop")),
            start: var("APPDATA").join(r"Microsoft\Windows\Start Menu\Programs"),
        }
    }
    fn exe(&self) -> PathBuf {
        self.dir.join("WEEEEDXlr.exe")
    }
    fn unexe(&self) -> PathBuf {
        self.dir.join("Uninstall.exe")
    }
    fn links(&self) -> [PathBuf; 2] {
        [self.desk.join("WEEEEDXlr.lnk"), self.start.join("WEEEEDXlr.lnk")]
    }
}

fn desktop() -> Option<PathBuf> {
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

/// Asks the running app to close itself and waits until it has (it holds a named mutex while it runs).
fn quit_app() -> bool {
    unsafe {
        if let Ok(h) = OpenEventW(EVENT_MODIFY_STATE, false, &HSTRING::from("WEEEEDXlrQuit")) {
            let _ = SetEvent(h);
            let _ = CloseHandle(h);
        }
        let t = Instant::now();
        while t.elapsed() < Duration::from_secs(10) {
            match OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, false, &HSTRING::from("WEEEEDXlrOne")) {
                Ok(h) => {
                    let _ = CloseHandle(h);
                }
                Err(_) => return true,
            }
            thread::sleep(Duration::from_millis(150));
        }
    }
    false
}

fn shortcut(lnk: &Path, exe: &Path) {
    if let Some(d) = lnk.parent() {
        let _ = fs::create_dir_all(d);
    }
    let script = "$s=(New-Object -ComObject WScript.Shell).CreateShortcut($env:WX_LNK);$s.TargetPath=$env:WX_EXE;$s.WorkingDirectory=Split-Path $env:WX_EXE;$s.IconLocation=$env:WX_EXE+',0';$s.Save()";
    let _ = Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", script])
        .env("WX_LNK", lnk)
        .env("WX_EXE", exe)
        .creation_flags(NO_WINDOW)
        .status();
}

fn put(to: &Path, data: &[u8]) -> Result<(), &'static str> {
    let tmp = to.with_extension("new");
    fs::write(&tmp, data).map_err(|_| "write")?;
    for _ in 0..24 {
        if fs::rename(&tmp, to).is_ok() {
            return Ok(());
        }
        thread::sleep(Duration::from_millis(250));
    }
    let _ = fs::remove_file(&tmp);
    Err("busy")
}

fn install(at: &At, desk: bool, lang: &str, step: &dyn Fn(u32)) -> Result<(), &'static str> {
    step(8);
    if !at.test && !quit_app() {
        return Err("busy");
    }
    step(25);
    fs::create_dir_all(&at.dir).map_err(|_| "write")?;
    put(&at.exe(), APP)?;
    step(55);
    if let Ok(me) = env::current_exe() {
        if me != at.unexe() {
            let own = fs::read(&me).map_err(|_| "write")?;
            put(&at.unexe(), &own)?;
        }
    }
    step(70);
    let [d, s] = at.links();
    shortcut(&s, &at.exe());
    if desk {
        shortcut(&d, &at.exe());
    }
    step(88);
    if lang == "en" && !at.data.join("ui.json").exists() {
        let _ = fs::create_dir_all(&at.data);
        let _ = fs::write(at.data.join("ui.json"), r#"{"lang":"en"}"#);
    }
    if !at.test {
        let size = (APP.len() / 1024) as u32;
        if let Ok((k, _)) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(UNINST) {
            let _ = k.set_value("DisplayName", &"WEEEEDXlr");
            let _ = k.set_value("DisplayVersion", &VER);
            let _ = k.set_value("Publisher", &"WEEEEED");
            let _ = k.set_value("DisplayIcon", &at.exe().display().to_string());
            let _ = k.set_value("InstallLocation", &at.dir.display().to_string());
            let _ = k.set_value("UninstallString", &format!("\"{}\" --uninstall", at.unexe().display()));
            let _ = k.set_value("URLInfoAbout", &"https://github.com/WEEEEED/WEEEEDXlr");
            let _ = k.set_value("EstimatedSize", &size);
            let _ = k.set_value("NoModify", &1u32);
            let _ = k.set_value("NoRepair", &1u32);
        }
    }
    step(100);
    Ok(())
}

fn remove(at: &At, step: &dyn Fn(u32)) -> Result<(), &'static str> {
    step(10);
    if !at.test {
        if !quit_app() {
            return Err("busy");
        }
        if let Ok(k) = RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(RUN, winreg::enums::KEY_READ | winreg::enums::KEY_WRITE) {
            let v: String = k.get_value("WEEEEDXlr").unwrap_or_default();
            if v.to_lowercase().contains(&at.dir.display().to_string().to_lowercase()) {
                let _ = k.delete_value("WEEEEDXlr");
            }
        }
        let _ = RegKey::predef(HKEY_CURRENT_USER).delete_subkey_all(UNINST);
    }
    step(40);
    for l in at.links() {
        let _ = fs::remove_file(l);
    }
    let _ = fs::remove_dir_all(&at.data);
    step(70);
    let _ = fs::remove_file(at.exe());
    let inside = env::current_exe().map(|e| e.starts_with(&at.dir)).unwrap_or(false);
    if inside {
        *LATER.lock().unwrap() = Some(at.dir.clone());
    } else {
        let _ = fs::remove_dir_all(&at.dir);
    }
    if !at.test && Path::new(OFFICIAL).exists() {
        let _ = Command::new(OFFICIAL).spawn();
    }
    step(100);
    Ok(())
}

fn run(at: At, px: EventLoopProxy<Ev>, m: Value) {
    thread::spawn(move || {
        let js = |s: String| {
            let _ = px.send_event(Ev::Js(s));
        };
        let step = |p: u32| {
            js(format!("step({p})"));
            thread::sleep(Duration::from_millis(220));
        };
        match m["cmd"].as_str().unwrap_or("") {
            "install" => {
                let r = install(&at, m["desk"].as_bool().unwrap_or(true), m["lang"].as_str().unwrap_or("ar"), &step);
                js(format!("finished('install',{})", json!(r.err())));
            }
            "remove" => {
                let r = remove(&at, &step);
                js(format!("finished('remove',{})", json!(r.err())));
            }
            "open" => {
                if !at.test {
                    let _ = Command::new(at.exe()).spawn();
                }
                let _ = px.send_event(Ev::Close);
            }
            _ => {}
        }
    });
}

/// Arabic Windows, or an Arabic keyboard on it (most people here keep Windows itself in English).
fn arabic() -> bool {
    unsafe {
        let mut k = [HKL::default(); 32];
        let n = GetKeyboardLayoutList(Some(&mut k)).max(0) as usize;
        GetUserDefaultUILanguage() & 0x3ff == 1 || k[..n.min(32)].iter().any(|h| h.0 as usize & 0x3ff == 1)
    }
}

fn b64(d: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::with_capacity(d.len() * 4 / 3 + 4);
    for c in d.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            s.push(if i <= c.len() { T[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' });
        }
    }
    s
}

fn main() {
    let at = At::new();
    let quiet = env::var_os("WXLR_QUIET").is_some();
    let el = EventLoopBuilder::<Ev>::with_user_event().build();
    let w = WindowBuilder::new()
        .with_title("WEEEEDXlr Setup")
        .with_inner_size(LogicalSize::new(640.0, 470.0))
        .with_resizable(false)
        .with_decorations(false)
        .with_undecorated_shadow(true)
        .with_background_color((21, 24, 26, 255))
        .with_window_icon(Icon::from_resource(1, None).ok())
        .with_focused(!quiet)
        .with_visible(false)
        .build(&el)
        .unwrap();
    let spot = env::var("WXLR_AT").ok().and_then(|s| s.split_once(',').and_then(|(x, y)| Some((x.trim().parse::<i32>().ok()?, y.trim().parse::<i32>().ok()?))));
    if let Some((x, y)) = spot {
        w.set_outer_position(PhysicalPosition::new(x, y));
    } else if let Some(m) = w.primary_monitor() {
        let (s, o) = (m.size(), w.outer_size());
        w.set_outer_position(PhysicalPosition::new(m.position().x + (s.width as i32 - o.width as i32) / 2, m.position().y + (s.height as i32 - o.height as i32) / 2));
    }
    unsafe {
        let v = 2i32;
        let _ = DwmSetWindowAttribute(HWND(w.hwnd() as _), DWMWA_WINDOW_CORNER_PREFERENCE, &v as *const _ as _, 4);
    }
    let driver = RegKey::predef(HKEY_CLASSES_ROOT).open_subkey(DRIVER).is_ok();
    let lang = if arabic() { "ar" } else { "en" };
    let mode = if env::args().any(|a| a == "--uninstall") { "remove" } else { "install" };
    let boot = json!({ "lang": lang, "mode": mode, "installed": at.exe().exists(), "driver": driver, "ver": VER });
    let page = PAGE.replace("/*BOOT*/null", &boot.to_string()).replace("%ICON%", &format!("data:image/png;base64,{}", b64(ICON)));
    let px = el.create_proxy();
    let (px2, at2) = (px.clone(), at.clone());
    let mut ctx = WebContext::new(Some(env::temp_dir().join("WEEEEDXlr-Setup")));
    let v = WebViewBuilder::new_with_web_context(&mut ctx)
        .with_html(page)
        .with_background_color((21, 24, 26, 255))
        .with_focused(!quiet)
        .with_ipc_handler(move |r| {
            let m: Value = serde_json::from_str(r.body()).unwrap_or_default();
            let _ = match m["cmd"].as_str().unwrap_or("") {
                "drag" => px2.send_event(Ev::Drag),
                "min" => px2.send_event(Ev::Min),
                "close" => px2.send_event(Ev::Close),
                _ => {
                    run(at2.clone(), px2.clone(), m);
                    Ok(())
                }
            };
        })
        .build(&w);
    let v = match v {
        Ok(v) => v,
        Err(_) => unsafe {
            MessageBoxW(None, w!("WEEEEDXlr needs Microsoft's WebView2 Runtime.\nWEEEEDXlr يحتاج WebView2 من مايكروسوفت."), w!("WEEEEDXlr"), MB_ICONWARNING);
            return;
        },
    };
    w.set_visible(true);
    el.run(move |e, _, flow| {
        *flow = ControlFlow::Wait;
        let _keep = &ctx;
        match e {
            Event::UserEvent(Ev::Js(s)) => {
                let _ = v.evaluate_script(&s);
            }
            Event::UserEvent(Ev::Drag) => {
                let _ = w.drag_window();
            }
            Event::UserEvent(Ev::Min) => w.set_minimized(true),
            Event::UserEvent(Ev::Close) | Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => {
                // the folder this runs from goes once the process has ended
                if let Some(d) = LATER.lock().unwrap().take() {
                    let _ = Command::new("cmd.exe").raw_arg(format!("/d /c ping -n 4 127.0.0.1 >nul & rmdir /s /q \"{}\"", d.display())).creation_flags(NO_WINDOW).spawn();
                }
                *flow = ControlFlow::Exit;
            }
            _ => {}
        }
    });
}
