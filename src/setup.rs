//! The installer: the app's own file, downloaded under the name InizioXlr-Setup.exe. It puts itself (or the newest one
//! from GitHub, since a downloaded file can be old) in %LOCALAPPDATA%\InizioXlr, the same place the Inizio launcher uses,
//! makes its shortcuts, registers it in "Installed apps" and starts it. Run with --uninstall (that's what Windows does
//! from "Installed apps") it removes everything again and gives the official app its place back.
//! One file for all three: a setup with a whole program packed inside, and a second copy of it for removing, is how bad
//! software comes, and antivirus programs took ours for that.
//! WXLR_SETUP_ROOT keeps everything inside a test folder and never touches the real app.
use crate::names::{self, Places, NAME, RUN};
use crate::net;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;
use std::{env, fs, thread};
use tao::dpi::{LogicalSize, PhysicalPosition};
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy};
use tao::platform::windows::{IconExtWindows, WindowBuilderExtWindows, WindowExtWindows};
use tao::window::{Icon, WindowBuilder};
use windows::core::w;
use windows::Win32::Foundation::*;
use windows::Win32::Globalization::GetUserDefaultUILanguage;
use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyboardLayoutList, HKL};
use windows::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONWARNING};
use winreg::enums::{HKEY_CLASSES_ROOT, HKEY_CURRENT_USER};
use winreg::RegKey;
use wry::{WebContext, WebViewBuilder};

const PAGE: &str = include_str!("setup.html");
const ICON: &[u8] = include_bytes!("../assets/app.png");
const VER: &str = env!("CARGO_PKG_VERSION");
const DRIVER: &str = r"CLSID\{024D0372-641F-4B7B-8140-F4DFE458C982}";
const OFFICIAL: &str = r"C:\Program Files (x86)\TC-Helicon\GOXLR\GoXLR App.exe";

enum Ev {
    Js(String),
    Drag,
    Min,
    Close,
}

#[derive(Clone)]
struct At {
    test: bool,
    p: Places,
    dir: PathBuf,
    data: PathBuf,
}

impl At {
    fn new() -> Self {
        let root = env::var_os("WXLR_SETUP_ROOT").map(PathBuf::from);
        let p = match &root {
            Some(r) => Places { local: r.join("local"), roaming: r.join("roaming"), desk: r.join("desktop"), start: r.join("start") },
            None => Places::real(),
        };
        At { test: root.is_some(), dir: p.local.join(NAME), data: p.roaming.join(NAME), p }
    }
    fn exe(&self) -> PathBuf {
        self.dir.join(format!("{NAME}.exe"))
    }
    /// Until 1.11.0 a second copy of the setup removed the app.
    fn unexe(&self) -> PathBuf {
        self.dir.join("Uninstall.exe")
    }
    fn undo(&self) -> String {
        format!("\"{}\" --uninstall", self.exe().display())
    }
    fn links(&self) -> [PathBuf; 2] {
        [&self.p.desk, &self.p.start].map(|d| d.join(format!("{NAME}.lnk")))
    }
}

/// Closes the running app, under its name now and the one before.
fn quit_app() -> bool {
    names::quit(NAME) && names::quit(&names::old())
}

fn uninst() -> String {
    format!(r"{}\{NAME}", names::UNINST)
}

/// Made by Windows' own shell from in here: a hidden script does it too, but that is what bad software looks like to an
/// antivirus program, and then it takes the app away.
fn shortcut(lnk: &Path, exe: &Path) {
    use windows::core::{Interface, HSTRING};
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoUninitialize, IPersistFile, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED};
    use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};
    if let Some(d) = lnk.parent() {
        let _ = fs::create_dir_all(d);
    }
    let make = || -> windows::core::Result<()> {
        unsafe {
            let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
            l.SetPath(&HSTRING::from(exe))?;
            l.SetWorkingDirectory(&HSTRING::from(exe.parent().unwrap_or(exe)))?;
            l.SetIconLocation(&HSTRING::from(exe), 0)?;
            l.cast::<IPersistFile>()?.Save(&HSTRING::from(lnk), true)
        }
    };
    // the shell wants a thread of its own kind, whatever this one is
    thread::scope(|s| {
        s.spawn(|| unsafe {
            let ready = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
            let _ = make();
            if ready {
                CoUninitialize();
            }
        });
    });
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

/// The newest app and its version: this very file, unless GitHub has a newer one.
fn newest(step: &dyn Fn(u32)) -> Option<(Vec<u8>, String)> {
    let inside = env::current_exe().and_then(fs::read).ok().map(|b| (b, VER.to_string()));
    // a first try that fails is made once more: whoever installs shouldn't have to update straight after
    let Some(n) = net::newest().or_else(|| {
        thread::sleep(Duration::from_secs(2));
        net::newest()
    }) else {
        return inside;
    };
    let v = n["version"].as_str().unwrap_or("").to_string();
    if !net::newer(&v, VER) {
        return inside;
    }
    let mut last = 0;
    let got = net::exe(&n, &mut |a, b| {
        let p = if b > 0 { (a * 8 / b) as u32 } else { 0 };
        if p > last {
            last = p;
            step(8 + p * 2);
        }
    });
    got.map(|b| (b, v)).or(inside)
}

fn install(at: &At, desk: bool, lang: &str, step: &dyn Fn(u32)) -> Result<(), &'static str> {
    step(8);
    let (app, ver) = newest(step).ok_or("write")?;
    if !at.test && !quit_app() {
        return Err("busy");
    }
    step(25);
    fs::create_dir_all(&at.dir).map_err(|_| "write")?;
    put(&at.exe(), &app)?;
    step(55);
    let _ = fs::remove_file(at.unexe());
    step(70);
    let [d, s] = at.links();
    shortcut(&s, &at.exe());
    if desk {
        shortcut(&d, &at.exe());
    }
    step(88);
    // someone who had it under its old name keeps their settings, and it keeps starting with Windows
    let ran = !at.test && RegKey::predef(HKEY_CURRENT_USER).open_subkey(RUN).is_ok_and(|k| k.get_value::<String, _>(names::old()).is_ok());
    names::bring_settings(&at.p);
    names::clear_old(&at.p, !at.test);
    if ran {
        if let Ok((k, _)) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(RUN) {
            let _ = k.set_value(NAME, &format!("\"{}\" --hidden", at.exe().display()));
        }
    }
    if lang == "en" && !at.data.join("ui.json").exists() {
        let _ = fs::create_dir_all(&at.data);
        let _ = fs::write(at.data.join("ui.json"), r#"{"lang":"en"}"#);
    }
    if !at.test {
        let size = (app.len() / 1024) as u32;
        if let Ok((k, _)) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(uninst()) {
            let _ = k.set_value("DisplayName", &NAME);
            let _ = k.set_value("DisplayVersion", &ver);
            let _ = k.set_value("Publisher", &"WEEEEED");
            let _ = k.set_value("DisplayIcon", &at.exe().display().to_string());
            let _ = k.set_value("InstallLocation", &at.dir.display().to_string());
            let _ = k.set_value("UninstallString", &at.undo());
            let _ = k.set_value("URLInfoAbout", &format!("https://github.com/WEEEEED/{NAME}"));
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
            let v: String = k.get_value(NAME).unwrap_or_default();
            if v.to_lowercase().contains(&at.dir.display().to_string().to_lowercase()) {
                let _ = k.delete_value(NAME);
            }
        }
        let _ = RegKey::predef(HKEY_CURRENT_USER).delete_subkey_all(uninst());
    }
    step(40);
    for l in at.links() {
        let _ = fs::remove_file(l);
    }
    let _ = fs::remove_dir_all(&at.data);
    step(70);
    let _ = fs::remove_file(at.exe());
    // a program can't delete itself while it runs, but it can move: from the temp folder Windows clears it away
    if let Ok(me) = env::current_exe().and_then(|e| if e.starts_with(&at.dir) { Ok(e) } else { Err(std::io::ErrorKind::NotFound.into()) }) {
        let _ = env::set_current_dir(env::temp_dir());
        let _ = fs::rename(&me, env::temp_dir().join(format!("{NAME}-gone-{}.exe", std::process::id())));
    }
    let _ = fs::remove_dir_all(&at.dir);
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

/// What this start is for, when it isn't the app itself: `true` to remove it, `false` to install it.
pub fn asked() -> Option<bool> {
    if env::args().any(|a| a == "--uninstall") {
        return Some(true);
    }
    // browsers add to the name: "InizioXlr-Setup (1).exe"
    let me = env::current_exe().ok()?;
    me.file_stem()?.to_string_lossy().to_lowercase().contains("setup").then_some(false)
}

/// A copy that came from an older setup is removed by itself from now on, and the second file for that goes.
pub fn settle() {
    let at = At::new();
    if at.test || !at.unexe().exists() || env::current_exe().ok() != Some(at.exe()) {
        return;
    }
    if let Ok(k) = RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(uninst(), winreg::enums::KEY_READ | winreg::enums::KEY_WRITE) {
        if k.set_value("UninstallString", &at.undo()).is_err() {
            return;
        }
    }
    let _ = fs::remove_file(at.unexe());
}

pub fn open(remove: bool) {
    let at = At::new();
    let quiet = env::var_os("WXLR_QUIET").is_some();
    let el = EventLoopBuilder::<Ev>::with_user_event().build();
    let w = WindowBuilder::new()
        .with_title("InizioXlr Setup")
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
    let mode = if remove { "remove" } else { "install" };
    let boot = json!({ "lang": lang, "mode": mode, "installed": at.exe().exists(), "driver": driver, "ver": VER });
    let page = PAGE.replace("/*BOOT*/null", &boot.to_string()).replace("%ICON%", &format!("data:image/png;base64,{}", b64(ICON)));
    let px = el.create_proxy();
    let (px2, at2) = (px.clone(), at.clone());
    let mut ctx = WebContext::new(Some(env::temp_dir().join("InizioXlr-Setup")));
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
            MessageBoxW(None, w!("InizioXlr needs Microsoft's WebView2 Runtime.\nInizioXlr يحتاج WebView2 من مايكروسوفت."), w!("InizioXlr"), MB_ICONWARNING);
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
                *flow = ControlFlow::Exit;
            }
            _ => {}
        }
    });
}
