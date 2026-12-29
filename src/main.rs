#![windows_subsystem = "windows"]
mod apps;
mod dc;
mod deck;
mod duck;
mod engine;
mod ending;
mod full;
mod goxlr;
mod hand;
mod level;
mod micprof;
mod mouse;
mod names;
mod net;
mod obs;
mod prev;
mod sb;
mod setup;
mod share;
mod silver;
mod solo;
mod song;
mod state;
mod sys;
mod tusb;
mod update;
mod voice;

use engine::Msg;
use global_hotkey::{hotkey::HotKey, GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::borrow::Cow;
use std::collections::{BTreeMap, HashMap};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tao::dpi::{LogicalSize, PhysicalPosition};
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoop, EventLoopBuilder, EventLoopProxy, EventLoopWindowTarget};
use tao::platform::windows::{IconExtWindows, WindowBuilderExtWindows, WindowExtWindows};
use tao::window::{Icon, ResizeDirection, Window, WindowBuilder};
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use wry::{MemoryUsageLevel, WebContext, WebView, WebViewBuilder, WebViewExtWindows};

pub enum Ev {
    Ipc(String),
    Js(String),
    Osd(Value),
    Show,
    Quit,
    /// زر كيبورد انضغط (صح) أو انترك
    Hot(u32, bool),
    Menu(String),
    /// الخانات اللي فيها صوت، وهل سؤال "وين تحط التسجيل" مفتوح، وهل آخر الثواني شغالة
    SbKeys(Vec<bool>, bool, bool),
    /// الخانة، والملفات اللي اختارها، وهل تنضاف على أصواتها (السامبلر) أو مكان الأول
    Picked(usize, Vec<std::path::PathBuf>, bool),
    /// «ستريم ديك»: زر واللي اختاره له الشخص
    Deck(usize, std::path::PathBuf),
    /// مجلد الأصوات اللي اختاره
    Dir(Option<std::path::PathBuf>),
    /// زر ماوس مربوط بأمر
    Act(String),
    Drop(Vec<std::path::PathBuf>, i32, i32),
    /// نسخة جديدة نزلت في القيت هوب
    New(Value),
    /// النسخة الجديدة صارت مكان هذي (الملف القديم)، أو ليش ما ضبطت
    Swapped(Result<std::path::PathBuf, &'static str>),
    /// جواب زر "شيك على تحديث"
    Looked(Option<Value>),
}
pub type Proxy = EventLoopProxy<Ev>;

#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct Cfg {
    pub theme: String,
    pub anim: bool,
    pub lang: String,
    pub autostart: bool,
    pub takeover: bool,
    pub tray: bool,
    pub osd: bool,
    pub step: u8,
    pub accent: String,
    /// ثيم الشكل ولونه (فاضي = الأصلي)
    pub skin: String,
    pub skin_acc: String,
    /// الفيقرات فوق السنون: شغالة، وشخصية كل قناة (فاضي = الترتيب الأول)
    pub fig_on: bool,
    pub figs: Vec<String>,
    pub hotkeys: BTreeMap<String, String>,
    pub seen_intro: bool,
    pub ui2: bool,
    pub ui3: bool,
    pub ui4: bool,
    pub ui5: bool,
    /// آخر رسالة من المطور شافها (رقمها)
    pub note: String,
}
/// أزرار الساوند بورد الافتراضية
fn sb_keys() -> [(&'static str, &'static str); 7] {
    [("sb:0", "F1"), ("sb:1", "F2"), ("sb:2", "F3"), ("sb:3", "F4"), ("sb:4", "F5"), ("sbrec", "F6"), ("sbback", "F7")]
}
impl Default for Cfg {
    fn default() -> Self {
        let mut hk = BTreeMap::new();
        hk.insert("up:headphones".to_string(), "ctrl+alt+ArrowUp".to_string());
        hk.insert("down:headphones".to_string(), "ctrl+alt+ArrowDown".to_string());
        hk.insert("cough".to_string(), "ctrl+alt+KeyM".to_string());
        for (a, k) in sb_keys() {
            hk.insert(a.to_string(), k.to_string());
        }
        Cfg { theme: "dark".into(), anim: true, lang: "ar".into(), autostart: true, takeover: true, tray: true, osd: true, step: 5, accent: "#59b1b6".into(), skin: String::new(), skin_acc: String::new(), fig_on: false, figs: Vec::new(), hotkeys: hk, seen_intro: false, ui2: false, ui3: false, ui4: false, ui5: false, note: String::new() }
    }
}
/// لون النافذة قبل ما ترسم الصفحة
fn back(c: &Cfg) -> (u8, u8, u8, u8) {
    match (c.theme.as_str(), c.skin.is_empty()) {
        ("light", _) => (223, 227, 229, 255),
        (_, true) => (19, 21, 22, 255),
        _ => (6, 6, 11, 255),
    }
}
fn cfg_path() -> std::path::PathBuf {
    sys::data().join("ui.json")
}
fn load_cfg() -> (Cfg, bool) {
    match state::read_kept::<Cfg>(&cfg_path()) {
        Some(mut c) => {
            // الشكل الجديد: اللون الافتراضي صار فيروزي مثل GoXLR
            if !c.ui2 {
                if c.accent.eq_ignore_ascii_case("#ff2e4d") {
                    c.accent = "#34d3c4".into();
                }
                c.ui2 = true;
                save_cfg(&c);
            }
            // 1.3: لون GoXLR App الأصلي
            if !c.ui3 {
                if c.accent.eq_ignore_ascii_case("#34d3c4") {
                    c.accent = "#59b1b6".into();
                }
                c.ui3 = true;
                save_cfg(&c);
            }
            // 1.4: الساوند بورد على F1 إلى F5 وزر التسجيل F6
            if !c.ui4 {
                for (a, k) in sb_keys() {
                    if !c.hotkeys.contains_key(a) && !c.hotkeys.values().any(|v| v == k) {
                        c.hotkeys.insert(a.into(), k.into());
                    }
                }
                c.ui4 = true;
                save_cfg(&c);
            }
            // 1.8.8: آخر الثواني على F7
            if !c.ui5 {
                if !c.hotkeys.contains_key("sbback") && !c.hotkeys.values().any(|v| v == "F7") {
                    c.hotkeys.insert("sbback".into(), "F7".into());
                }
                c.ui5 = true;
                save_cfg(&c);
            }
            (c, false)
        }
        None => (Cfg::default(), true),
    }
}
fn save_cfg(c: &Cfg) {
    state::write_kept(&cfg_path(), &serde_json::to_vec_pretty(c).unwrap_or_default());
}

fn asset(p: &str) -> Option<(Cow<'static, [u8]>, &'static str)> {
    let ty = match p.rsplit('.').next().unwrap_or("") {
        "js" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "json" => "application/json",
        "woff2" => "font/woff2",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        _ => "text/html; charset=utf-8",
    };
    if let Some(d) = std::env::var_os("WXLR_UI") {
        if !p.contains("..") {
            return std::fs::read(std::path::Path::new(&d).join(p)).ok().map(|b| (b.into(), ty));
        }
    }
    macro_rules! f { ($($n:literal),*) => { match p { $($n => Some(Cow::Borrowed(&include_bytes!(concat!("../ui/", $n))[..])),)* _ => None } } }
    f!(
        "index.html", "app.css", "app.js", "skins.js", "figs.js", "osd.html", "words.js", "font.woff2",
        "fig/naruto.webp", "fig/sasuke.webp", "fig/kakashi.webp", "fig/itachi.webp", "fig/madara.webp", "fig/minato.webp", "fig/luffy.webp",
        "fig/zoro.webp", "fig/sanji.webp", "fig/ace.webp", "fig/goku.webp", "fig/vegeta.webp", "fig/tanjiro.webp", "fig/nezuko.webp",
        "fig/zenitsu.webp", "fig/rengoku.webp", "fig/giyu.webp", "fig/gojo.webp", "fig/sukuna.webp", "fig/itadori.webp", "fig/eren.webp",
        "fig/levi.webp", "fig/mikasa.webp", "fig/killua.webp", "fig/gon.webp", "fig/saitama.webp", "fig/ichigo.webp", "fig/deku.webp",
        "fig/bakugo.webp", "fig/todoroki.webp", "fig/light.webp", "fig/l.webp", "fig/denji.webp", "fig/edward.webp", "fig/natsu.webp",
        "fig/rimuru.webp", "fig/kaneki.webp", "fig/frieren.webp", "fig/ronin.webp", "fig/ninja.webp", "fig/flame.webp", "fig/frost.webp",
        "fig/kitsune.webp", "fig/oni.webp", "fig/neko.webp", "fig/witch.webp", "fig/gamer.webp", "fig/angel.webp", "fig/reaper.webp",
        "fig/mecha.webp"
    )
    .map(|b| (b, ty))
}
fn web(ctx: &mut WebContext, w: &Window, page: &str, clear: bool, px: Proxy) -> wry::Result<WebView> {
    let px2 = px.clone();
    WebViewBuilder::new_with_web_context(ctx)
        .with_drag_drop_handler(move |e| {
            if let wry::DragDropEvent::Drop { paths, position } = e {
                let _ = px2.send_event(Ev::Drop(paths, position.0, position.1));
            }
            true
        })
        .with_custom_protocol("wxlr".into(), |_, r| {
            let p = r.uri().path().trim_start_matches('/');
            let (code, b, ty) = match asset(p) {
                Some((b, t)) => (200, b, t),
                None => (404, Cow::Borrowed(&b""[..]), "text/plain"),
            };
            wry::http::Response::builder()
                .status(code)
                .header("Content-Type", ty)
                .header("Content-Security-Policy", "default-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; script-src 'self' 'unsafe-inline'; connect-src 'none'")
                .body(b)
                .unwrap()
        })
        .with_url(format!("wxlr://app/{page}"))
        .with_transparent(clear)
        .with_focused(false)
        .with_devtools(cfg!(debug_assertions) || std::env::var_os("WXLR_UI").is_some())
        .with_navigation_handler(|u| u.starts_with("wxlr://") || u.contains("wxlr.app"))
        .with_ipc_handler(move |r| {
            let _ = px.send_event(Ev::Ipc(r.body().clone()));
        })
        .build(w)
}
fn app_icon() -> Option<Icon> {
    Icon::from_resource(1, None).ok()
}
fn hwnd(w: &Window) -> HWND {
    HWND(w.hwnd() as _)
}
fn round(w: &Window) {
    unsafe {
        let v = 2i32;
        let _ = windows::Win32::Graphics::Dwm::DwmSetWindowAttribute(hwnd(w), windows::Win32::Graphics::Dwm::DWMWA_WINDOW_CORNER_PREFERENCE, &v as *const _ as _, 4);
    }
}
fn named(n: &str) -> HANDLE {
    unsafe { CreateEventW(None, false, false, &HSTRING::from(n)).unwrap_or_default() }
}
fn signal(n: &str) -> bool {
    unsafe {
        OpenEventW(EVENT_MODIFY_STATE, false, &HSTRING::from(n))
            .map(|h| {
                let _ = SetEvent(h);
                let _ = CloseHandle(h);
            })
            .is_ok()
    }
}
fn tag() -> String {
    if std::env::var_os("WXLR_DATA").is_some() {
        format!("{}Test", names::NAME)
    } else {
        names::NAME.into()
    }
}
fn running() -> bool {
    unsafe {
        let n = HSTRING::from(format!("{}One", tag()));
        let _ = CreateMutexW(None, true, PCWSTR(n.as_ptr()));
        GetLastError() == ERROR_ALREADY_EXISTS
    }
}
/// النسخة اللي بالاسم القديم: نطلب منها تقفل، وننقل إعدادات الشخص، ونشيل اللي باقي منها
fn come_over() {
    if std::env::var_os("WXLR_DATA").is_some() {
        return;
    }
    // نسخة ركّبها مثبّت قديم: الإزالة صارت من البرنامج نفسه
    setup::settle();
    let old = names::old();
    if names::up(&old) && !names::quit(&old) {
        sys::kill(&format!("{old}.exe"));
    }
    let p = names::Places::real();
    names::bring_settings(&p);
    if !names::in_old_folder(&p) {
        names::clear_old(&p, true);
    }
    // اللانشرات القديمة تعرف البرنامج بهذا الاسم: تسأل إذا هو شغّال وتطلب منه يقفل
    unsafe {
        let _ = CreateMutexW(None, true, &HSTRING::from(format!("{old}One")));
    }
}
fn quiet() -> bool {
    std::env::var_os("WXLR_QUIET").is_some()
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if a.first().map(String::as_str) == Some("--probe") {
        return probe();
    }
    if let Some(remove) = setup::asked() {
        return setup::open(remove);
    }
    #[cfg(debug_assertions)]
    if a.first().map(String::as_str) == Some("--fxraw") {
        return voice::offline(&a[1..]);
    }
    #[cfg(debug_assertions)]
    if a.first().map(String::as_str) == Some("--channels") {
        return voice::channels();
    }
    #[cfg(debug_assertions)]
    if a.first().map(String::as_str) == Some("--curve") {
        return song::curve();
    }
    #[cfg(debug_assertions)]
    if a.first().map(String::as_str) == Some("--apps") {
        return apps::selftest(&a[1..]);
    }
    #[cfg(debug_assertions)]
    if a.first().map(String::as_str) == Some("--deck") {
        return deck::selftest(&a[1..]);
    }
    #[cfg(debug_assertions)]
    if a.first().map(String::as_str) == Some("--hand") {
        return hand::selftest(&a[1..]);
    }
    #[cfg(debug_assertions)]
    if a.first().map(String::as_str) == Some("--sbtest") {
        return sb::selftest(&a[1..]);
    }
    let updated = a.iter().any(|x| x == "--updated");
    if updated {
        update::wait_old(&tag());
    }
    if running() {
        signal(&format!("{}Show", tag()));
        return;
    }
    come_over();
    app(a.iter().any(|x| x == "--hidden"), updated);
}

/// فحص سريع للجهاز من سطر الأوامر (للتجربة)
fn probe() {
    let api = match tusb::api() {
        Ok(a) => a,
        Err(e) => return println!("driver: {e}"),
    };
    println!("driver {}", api.driver_version());
    let list = api.devices();
    for d in &list {
        println!("device idx={} pid={:04x} model={} id={}", d.idx, d.pid, d.model, d.id);
    }
    if sys::official_running() {
        return println!("another GoXLR app is running, close it first");
    }
    let Some(f) = list.first() else { return println!("no device") };
    match goxlr::Dev::connect(f, Box::new(|i| println!("  notify input={i}"))) {
        Ok(mut d) => {
            println!("serial={} made={} fw={:?} mini={}", d.serial, d.made, d.fw, d.mini);
            for _ in 0..5 {
                match d.buttons() {
                    Ok((p, v, t)) => println!("buttons={p:032b} faders={v:?} dials={t:?}"),
                    Err(e) => println!("buttons err {e}"),
                }
                match d.mic_level() {
                    Ok(l) => println!("mic {l:.1} dB"),
                    Err(e) => println!("mic err {e}"),
                }
                std::thread::sleep(Duration::from_millis(200));
            }
        }
        Err(e) => println!("connect error: {e}"),
    }
}

/// نافذة الصوت والكتم الصغيرة تروح من الذاكرة بعد هالوقت من آخر ظهور، لو البرنامج جنب الساعة
const OSD_REST: Duration = Duration::from_secs(60);

struct Ui {
    w: Window,
    /// الواجهة: تنبني إذا انفتحت النافذة، وتروح من الذاكرة إذا نزل البرنامج جنب الساعة
    v: Option<WebView>,
    /// آخر صفحة كان فيها (فاضي = أول فتحة، وتطلع معها شاشة البداية)
    at: String,
    /// أزرار ما قدر ويندوز يحجزها
    bad: Vec<String>,
    /// النسخة اللي قال لها "بعدين"
    upd_no: String,
    /// ينتظر الشخص يضغط زر جديد، والأزرار موقّفة
    keyrec: bool,
    osd_at: Option<std::time::Instant>,
    ctx: WebContext,
    osd: Option<(Window, WebView)>,
    osd_ready: bool,
    osd_wait: Option<String>,
    hk: Option<GlobalHotKeyManager>,
    keys: HashMap<u32, String>,
    hks: Vec<HotKey>,
    loaded: bool,
    hidden: bool,
    cfg: Cfg,
    tx: Sender<Msg>,
    apps: Sender<apps::Cmd>,
    px: Proxy,
    tray: Option<(tray_icon::TrayIcon, tray_icon::menu::CheckMenuItem)>,
    engine: Option<std::thread::JoinHandle<()>>,
    mic_muted: bool,
    sbk: (Vec<bool>, bool, bool),
    dropped: Vec<std::path::PathBuf>,
    /// نسخة جديدة تنتظر
    new: Option<Value>,
    updated: bool,
    /// توه متحدث وما قلنا له للحين
    fresh: bool,
    updating: bool,
    t0: std::time::Instant,
}

fn app(hidden: bool, updated: bool) {
    let el: EventLoop<Ev> = EventLoopBuilder::with_user_event().build();
    let px = el.create_proxy();
    let (cfg, first) = load_cfg();
    if first {
        save_cfg(&cfg);
    }
    {
        let px = px.clone();
        let mut on = vec![tag()];
        if std::env::var_os("WXLR_DATA").is_none() {
            on.push(names::old());
        }
        let ev: Vec<usize> = on.iter().flat_map(|n| [format!("{n}Show"), format!("{n}Quit")]).map(|n| named(&n).0 as usize).collect();
        std::thread::spawn(move || {
            let h: Vec<HANDLE> = ev.iter().map(|&h| HANDLE(h as _)).collect();
            loop {
                let r = unsafe { WaitForMultipleObjects(&h, false, INFINITE) };
                let _ = px.send_event(if (r.0 - WAIT_OBJECT_0.0) % 2 == 0 { Ev::Show } else { Ev::Quit });
            }
        });
    }
    let (tx, rx) = std::sync::mpsc::channel::<Msg>();
    let engine = {
        let (tx, px, t, s) = (tx.clone(), px.clone(), cfg.takeover, cfg.step);
        std::thread::spawn(move || engine::run(rx, tx, px, t, s))
    };
    ending::watch(tx.clone());
    let w = WindowBuilder::new()
        .with_title(names::NAME)
        .with_inner_size(LogicalSize::new(1240.0, 800.0))
        .with_min_inner_size(LogicalSize::new(1000.0, 660.0))
        .with_decorations(false)
        .with_undecorated_shadow(true)
        .with_background_color(back(&cfg))
        .with_window_icon(app_icon())
        .with_visible(false)
        .build(&el)
        .unwrap();
    round(&w);
    place(&w);
    let ctx = WebContext::new(Some(sys::data().join("web")));
    let p2 = Mutex::new(px.clone());
    GlobalHotKeyEvent::set_event_handler(Some(move |e: GlobalHotKeyEvent| {
        let _ = p2.lock().unwrap().send_event(Ev::Hot(e.id(), e.state() == HotKeyState::Pressed));
    }));
    let mut u = Ui { w, v: None, at: if hidden { "mixer".into() } else { String::new() }, bad: vec![], upd_no: String::new(), keyrec: false, osd_at: None, ctx, osd: None, osd_ready: false, osd_wait: None, hk: GlobalHotKeyManager::new().ok(), keys: HashMap::new(), hks: vec![], loaded: false, hidden, cfg, tx, apps: apps::start(px.clone()), px, tray: None, engine: Some(engine), mic_muted: false, sbk: (vec![], false, false), dropped: vec![], new: None, updated, fresh: updated, updating: false, t0: std::time::Instant::now() };
    u.autostart();
    u.bind();
    u.tray();
    if hidden {
        u.seen(false);
    } else if !u.open_view() {
        let _ = u.tx.send(Msg::Quit);
        return;
    }
    update::watch(u.px.clone());
    el.run(move |e, t, cf| {
        if u.osd_at.is_some_and(|t| std::time::Instant::now() >= t) {
            u.osd_rest();
        }
        *cf = u.osd_at.map_or(ControlFlow::Wait, ControlFlow::WaitUntil);
        match e {
            Event::WindowEvent { window_id, event, .. } if window_id == u.w.id() => match event {
                WindowEvent::CloseRequested => u.close(),
                WindowEvent::Resized(_) => {
                    let vis = !u.w.is_minimized() && u.w.is_visible();
                    u.seen(vis);
                    u.js(&format!("W({})", u.w.is_maximized()));
                }
                _ => {}
            },
            Event::UserEvent(ev) => match ev {
                Ev::Ipc(s) => u.ipc(&s, t, cf),
                Ev::Js(s) => {
                    if s.starts_with("ST(") {
                        u.track(&s);
                    }
                    u.js(&s)
                }
                Ev::Osd(v) => u.osd(v, t),
                Ev::Show => u.show(),
                Ev::Quit => u.quit(cf),
                Ev::Hot(id, down) => {
                    if let Some(a) = u.keys.get(&id).and_then(|a| if down { Some(key_down(a)) } else { key_up(a) }) {
                        let _ = u.tx.send(Msg::Ui(json!({"t": "act", "a": a})));
                    }
                }
                Ev::SbKeys(f, a, k) => {
                    u.sbk = (f, a, k);
                    u.bind();
                }
                Ev::Act(a) => {
                    let _ = u.tx.send(Msg::Ui(json!({"t": "act", "a": a})));
                }
                Ev::Picked(i, p, more) => u.sb_import(i, p, more),
                Ev::Deck(i, p) => {
                    let n = if p.is_dir() { p.file_name() } else { p.file_stem() }.unwrap_or(p.as_os_str()).to_string_lossy().into_owned();
                    let _ = u.tx.send(Msg::Ui(json!({"t": "deckkey", "i": i, "k": deck::FILE, "v": p.to_string_lossy(), "n": n})));
                }
                Ev::Dir(p) => {
                    if let Some(p) = p {
                        let _ = u.tx.send(Msg::Ui(json!({"t": "sbdir", "p": p.to_string_lossy()})));
                    }
                }
                Ev::Drop(p, x, y) => {
                    u.dropped = p;
                    u.js(&format!("DROP({x},{y})"));
                }
                Ev::New(n) => u.found(n),
                Ev::Looked(n) => match n {
                    Some(n) => {
                        u.new = Some(n);
                        u.push_new(true);
                    }
                    None => u.js("UPD_NONE()"),
                },
                Ev::Swapped(r) => {
                    // تفتح مثل ما كانت هذي: قدام الشخص أو مخفية
                    match r.and_then(|old| update::start(&old, !u.w.is_visible()).then_some(()).ok_or("write")) {
                        Ok(()) => u.quit(cf),
                        Err(e) => {
                            u.updating = false;
                            u.js(&format!("UPD_AT({})", json!({ "err": e })));
                        }
                    }
                }
                Ev::Menu(m) => match m.as_str() {
                    "open" => u.show(),
                    "quit" => u.quit(cf),
                    "cough" => {
                        let _ = u.tx.send(Msg::Ui(json!({"t": "cough"})));
                    }
                    _ => {}
                },
            },
            _ => {}
        }
    });
}

fn place(w: &Window) {
    let sv = std::fs::read(sys::data().join("window.json")).ok().and_then(|b| serde_json::from_slice::<[i32; 4]>(&b).ok());
    if let Some([x, y, ww, hh]) = sv {
        let ok = w.available_monitors().any(|m| {
            let (p, s) = (m.position(), m.size());
            x + 80 < p.x + s.width as i32 && x + ww > p.x + 80 && y >= p.y - 8 && y + 60 < p.y + s.height as i32
        });
        if ok {
            w.set_outer_position(PhysicalPosition::new(x, y));
            w.set_inner_size(tao::dpi::PhysicalSize::new(ww.max(400) as u32, hh.max(300) as u32));
            return;
        }
    }
    if let Some(m) = w.primary_monitor() {
        let (p, s, o) = (m.position(), m.size(), w.outer_size());
        w.set_outer_position(PhysicalPosition::new(p.x + (s.width as i32 - o.width as i32) / 2, p.y + (s.height as i32 - o.height as i32) / 2));
    }
}

impl Ui {
    fn js(&self, s: &str) {
        if let Some(v) = self.v.as_ref().filter(|_| self.loaded) {
            let _ = v.evaluate_script(s);
        }
    }
    fn track(&mut self, s: &str) {
        // نتابع حالة كتم المايك عشان قائمة الساعة
        let body = &s[3..s.len().saturating_sub(1)];
        if let Ok(v) = serde_json::from_str::<Value>(body) {
            let c = &v["cough"];
            let m = c["on"].as_bool().unwrap_or(false) || c["all"].as_bool().unwrap_or(false);
            if m != self.mic_muted {
                self.mic_muted = m;
                if let Some((_, c)) = &self.tray {
                    c.set_checked(m);
                }
            }
        }
    }
    /// نسخة جديدة: لو البرنامج اشتغل مع ويندوز وما انفتحت نافذته للحين يحدّث نفسه بهدوء، وإلا يطلع الشباك
    fn found(&mut self, n: Value) {
        self.new = Some(n.clone());
        // بعد أول دقايق ما يعيد تشغيل نفسه لحاله: يمكن الشخص في بث. ونسخة توها جاية من تحديث ما تحدّث نفسها مرة ثانية
        if self.hidden && !self.updated && !self.updating && self.t0.elapsed() < Duration::from_secs(240) {
            self.updating = true;
            update::go(self.px.clone(), n, true);
        } else {
            self.push_new(false);
        }
    }
    fn push_new(&self, open: bool) {
        if let Some(n) = &self.new {
            self.js(&format!("UPD({n},{open})"));
        }
    }
    fn save_window(&self) {
        let (p, s) = (self.w.outer_position().unwrap_or_default(), self.w.inner_size());
        if !self.w.is_maximized() && !self.w.is_minimized() && self.w.is_visible() {
            let _ = std::fs::write(sys::data().join("window.json"), json!([p.x, p.y, s.width, s.height]).to_string());
        }
    }
    fn close(&mut self) {
        self.save_window();
        if self.cfg.tray {
            self.w.set_visible(false);
            if quiet() {
                unsafe {
                    let _ = ShowWindow(hwnd(&self.w), SW_HIDE);
                }
            }
            self.seen(false);
            self.close_view();
        } else {
            let _ = self.px.send_event(Ev::Quit);
        }
    }
    fn quit(&mut self, cf: &mut ControlFlow) {
        self.save_window();
        let _ = self.tx.send(Msg::Quit);
        if let Some(h) = self.engine.take() {
            let _ = h.join();
        }
        self.tray = None;
        *cf = ControlFlow::Exit;
    }
    /// يبني الواجهة، والنافذة تظهر إذا صارت جاهزة
    fn open_view(&mut self) -> bool {
        let page = if self.at.is_empty() { "index.html".to_string() } else { format!("index.html#fast&at={}", self.at) };
        for i in 0..6 {
            // لو توها انقفلت، المتصفح القديم ياخذ لحظة لين يخلص
            if i > 0 {
                std::thread::sleep(Duration::from_millis(250));
            }
            if let Ok(v) = web(&mut self.ctx, &self.w, &page, false, self.px.clone()) {
                self.v = Some(v);
                return true;
            }
        }
        unsafe {
            MessageBoxW(None, w!("InizioXlr يحتاج WebView2 من مايكروسوفت."), w!("InizioXlr"), MB_ICONWARNING);
        }
        false
    }
    /// بدون أنميشن نخلي الواجهة تاخذ أقل رام
    fn light(&self) {
        if let Some(v) = &self.v {
            let _ = v.set_memory_usage_level(if self.cfg.anim { MemoryUsageLevel::Normal } else { MemoryUsageLevel::Low });
        }
    }
    /// الجهاز والأزرار والساوند بورد في المحرك، ما يحتاجون الواجهة
    fn close_view(&mut self) {
        let _ = self.apps.send(apps::Cmd::On(false));
        self.loaded = false;
        self.v = None;
        if self.at.is_empty() {
            self.at = "mixer".into();
        }
        if std::mem::take(&mut self.keyrec) {
            self.bind();
        }
        self.osd_later();
    }
    fn osd_later(&mut self) {
        if self.v.is_none() && self.osd.is_some() {
            self.osd_at = Some(std::time::Instant::now() + OSD_REST);
        }
    }
    fn osd_rest(&mut self) {
        self.osd_at = None;
        if self.v.is_some() {
            return;
        }
        if self.osd.as_ref().is_some_and(|(w, _)| w.is_visible()) {
            return self.osd_later();
        }
        if let Some((w, v)) = self.osd.take() {
            // الصفحة قبل نافذتها
            drop(v);
            drop(w);
        }
        self.osd_ready = false;
        self.osd_wait = None;
    }
    fn show(&mut self) {
        self.hidden = false;
        if self.v.is_none() {
            self.open_view();
            return;
        }
        if !self.loaded {
            return;
        }
        if quiet() {
            unsafe {
                let _ = ShowWindow(hwnd(&self.w), SW_SHOWNOACTIVATE);
            }
        } else {
            self.w.set_visible(true);
            self.w.set_minimized(false);
            self.w.set_focus();
            if let Some(v) = &self.v {
                let _ = v.focus();
            }
        }
        self.js("VIS(true)");
        self.push_new(false);
        self.seen(true);
    }
    fn seen(&self, v: bool) {
        let _ = self.tx.send(Msg::Visible(v));
        let _ = self.apps.send(apps::Cmd::Seen(v));
    }
    fn autostart(&self) {
        let exe = std::env::current_exe().unwrap_or_default();
        if std::env::var_os("WXLR_DATA").is_some() {
            return;
        }
        // اللي في مجلد الاسم القديم يشيله لانشر قديم، وهو يشيل سطر التشغيل بالاسم القديم بعد
        let (name, other) = if names::in_old_folder(&names::Places::real()) { (names::old(), names::NAME.into()) } else { (names::NAME.into(), names::old()) };
        sys::set_run(&name, self.cfg.autostart.then(|| format!("\"{}\" --hidden", exe.display())));
        sys::set_run(&other, None);
    }
    fn push_cfg(&self) {
        self.js(&format!("CFG({})", json!(self.cfg)));
    }
    fn ipc(&mut self, s: &str, _t: &EventLoopWindowTarget<Ev>, cf: &mut ControlFlow) {
        let Ok(m) = serde_json::from_str::<Value>(s) else { return };
        let st = |k: &str| m[k].as_str().unwrap_or("").to_string();
        match m["t"].as_str().unwrap_or("") {
            "ready" => {
                self.loaded = true;
                self.light();
                let (p, mp, last, last_mic) = state::list_official();
                let i = json!({"cfg": self.cfg, "ver": env!("CARGO_PKG_VERSION"), "profiles": p, "mics": mp, "last": last, "last_mic": last_mic});
                self.js(&format!("INIT({i})"));
                self.js(&format!("HK({})", json!(self.bad)));
                self.js(&format!("W({})", self.w.is_maximized()));
                if std::mem::take(&mut self.fresh) {
                    self.js("UPD_DONE()");
                }
                self.js(&format!("UPD_NO({})", json!(self.upd_no)));
                if self.updating {
                    self.js("UPD_AT({\"p\":0})");
                }
                self.push_new(self.updating);
                let _ = self.tx.send(Msg::Ui(json!({"t": "push"})));
                let _ = self.tx.send(Msg::Ui(json!({"t": "cfgdev", "takeover": self.cfg.takeover, "step": self.cfg.step})));
                if !self.hidden {
                    self.show();
                }
            }
            "cfg" => {
                let k = st("k");
                let v = m["v"].clone();
                let mut c = serde_json::to_value(&self.cfg).unwrap_or(Value::Null);
                if c.get(&k).is_some() && k != "hotkeys" {
                    c[&k] = v;
                    if let Ok(n) = serde_json::from_value::<Cfg>(c) {
                        self.cfg = n;
                        save_cfg(&self.cfg);
                    }
                }
                match k.as_str() {
                    "autostart" => self.autostart(),
                    "takeover" | "step" => {
                        let _ = self.tx.send(Msg::Ui(json!({"t": "cfgdev", "takeover": self.cfg.takeover, "step": self.cfg.step})));
                    }
                    "anim" => self.light(),
                    "lang" => self.tray(),
                    "theme" => {
                        let _ = self.w.set_background_color(Some(back(&self.cfg)));
                    }
                    _ => {}
                }
                self.push_cfg();
            }
            "skin" => {
                self.cfg.skin = st("v");
                self.cfg.skin_acc = st("acc");
                if !self.cfg.skin.is_empty() {
                    self.cfg.theme = "dark".into();
                }
                save_cfg(&self.cfg);
                let _ = self.w.set_background_color(Some(back(&self.cfg)));
                self.push_cfg();
            }
            "hk" => {
                let (a, k) = (st("a"), st("k"));
                self.cfg.hotkeys.retain(|_, v| k.is_empty() || *v != k);
                if k.is_empty() {
                    self.cfg.hotkeys.remove(&a);
                } else {
                    self.cfg.hotkeys.insert(a, k);
                }
                save_cfg(&self.cfg);
                self.bind();
                self.push_cfg();
            }
            "at" => {
                self.at = st("p").chars().filter(char::is_ascii_alphanumeric).collect();
                let _ = self.tx.send(Msg::Page(self.at == "deck"));
            }
            "sharelist" => {
                let px = self.px.clone();
                std::thread::spawn(move || drop(px.send_event(Ev::Js(format!("DKS({})", share::list())))));
            }
            "dcopen" => deck::keybinds(),
            "updno" => self.upd_no = st("v"),
            "hkrec" => {
                self.keyrec = m["on"] == true;
                if self.keyrec {
                    self.unbind()
                } else {
                    self.bind()
                }
            }
            "profiles" => {
                let (p, mp, last, last_mic) = state::list_official();
                self.js(&format!("PROFILES({})", json!({"profiles": p, "mics": mp, "last": last, "last_mic": last_mic})));
            }
            "open" => match st("u").as_str() {
                "data" => sys::open(&sys::data().display().to_string()),
                "sound" => sys::open("ms-settings:sound"),
                "discord" => sys::open("https://discord.gg/inio"),
                _ => {}
            },
            "win" => match st("a").as_str() {
                "min" => self.w.set_minimized(true),
                "max" => self.w.set_maximized(!self.w.is_maximized()),
                "close" => self.close(),
                "drag" => {
                    let _ = self.w.drag_window();
                }
                d => {
                    let d = match d {
                        "n" => ResizeDirection::North,
                        "s" => ResizeDirection::South,
                        "e" => ResizeDirection::East,
                        "w" => ResizeDirection::West,
                        "ne" => ResizeDirection::NorthEast,
                        "nw" => ResizeDirection::NorthWest,
                        "se" => ResizeDirection::SouthEast,
                        "sw" => ResizeDirection::SouthWest,
                        _ => return,
                    };
                    let _ = self.w.drag_resize_window(d);
                }
            },
            "quit" => self.quit(cf),
            "apps" => {
                let _ = self.apps.send(apps::Cmd::On(m["on"] == true));
            }
            "appmove" => {
                let _ = self.apps.send(apps::Cmd::Move(m["i"].as_u64().unwrap_or(u64::MAX) as usize, m["ch"].as_u64().unwrap_or(0) as u8));
            }
            // التحديث: "go" ينزّله، وغيرها يسأل الحين
            "upd" => {
                if m["go"] == true {
                    if let Some(n) = self.new.clone().filter(|_| !self.updating) {
                        self.updating = true;
                        update::go(self.px.clone(), n, false);
                    }
                } else {
                    let px = self.px.clone();
                    std::thread::spawn(move || {
                        let _ = px.send_event(Ev::Looked(update::look()));
                    });
                }
            }
            "osdready" => {
                self.osd_ready = true;
                if let Some(s) = self.osd_wait.take() {
                    if let Some((_, v)) = &self.osd {
                        let _ = v.evaluate_script(&s);
                    }
                }
            }
            "sbpick" => {
                let i = m["i"].as_u64().unwrap_or(0) as usize;
                pick_sound(self.w.hwnd() as isize, self.px.clone(), Some((i, m["more"] == true)), self.cfg.lang != "en");
            }
            "deckapps" => deck::apps(self.px.clone()),
            "deckpics" => {
                let l = m["l"].as_array().into_iter().flatten().take(deck::KEYS).map(|x| (x[0].as_u64().unwrap_or(0) as u8, x[1].as_str().unwrap_or("").to_string())).collect();
                deck::pictures(l, self.px.clone());
            }
            "deckpick" => pick_open(self.w.hwnd() as isize, self.px.clone(), m["i"].as_u64().unwrap_or(0) as usize, m["dir"] == true, self.cfg.lang != "en"),
            "sbdirpick" => pick_sound(self.w.hwnd() as isize, self.px.clone(), None, self.cfg.lang != "en"),
            // يفتح مجلد الأصوات في ويندوز، ولو فيه ملف يأشر عليه
            "sbopen" => {
                let dir = sb::dir();
                let _ = std::fs::create_dir_all(&dir);
                let f = m["f"].as_str().unwrap_or("");
                let p = dir.join(f);
                let mut c = std::process::Command::new("explorer.exe");
                if !f.is_empty() && !f.contains(['/', '\\']) && p.is_file() {
                    c.arg("/select,").arg(&p);
                } else {
                    c.arg(&dir);
                }
                let _ = c.spawn();
            }
            "sbdrop" => {
                let i = m["i"].as_u64().unwrap_or(0) as usize;
                let list = std::mem::take(&mut self.dropped);
                let (any, more) = (!list.is_empty(), m["more"] == true);
                let list: Vec<_> = list.into_iter().filter(|p| sound_ext(p)).take(if more { usize::MAX } else { 1 }).collect();
                if !list.is_empty() {
                    self.sb_import(i, list, more);
                } else if any {
                    self.js("TOAST('sb_bad')");
                }
            }
            "osdhide" => {
                if let Some((w, _)) = &self.osd {
                    unsafe {
                        let _ = ShowWindow(hwnd(w), SW_HIDE);
                    }
                }
                self.osd_later();
            }
            _ => {
                // الباقي أوامر للجهاز
                let _ = self.tx.send(Msg::Ui(m));
            }
        }
    }
    fn unbind(&mut self) {
        if let Some(h) = &self.hk {
            for k in &self.hks {
                let _ = h.unregister(*k);
            }
        }
        self.hks.clear();
        self.keys.clear();
        mouse::pause();
    }
    fn bind(&mut self) {
        self.unbind();
        let mut bad = vec![];
        let mut list: Vec<(String, String)> = self.cfg.hotkeys.iter().map(|(a, k)| (a.clone(), k.clone())).collect();
        // أزرار الخانات تنسجل بس لو فيها صوت، عشان F1 وغيره يبقى شغال في باقي البرامج
        list.retain(|(a, _)| match a.strip_prefix("sb:").and_then(|n| n.parse::<usize>().ok()) {
            Some(i) => self.sbk.1 || self.sbk.0.get(i).copied().unwrap_or(false),
            // وزر آخر الثواني بس لو هي شغالة
            None => a != "sbback" || self.sbk.2,
        });
        if self.sbk.1 {
            list.push(("sbesc".into(), "Escape".into()));
        }
        let mut mice = HashMap::new();
        for (a, k) in list.iter() {
            if mouse::is_mouse(k) {
                mice.insert(k.clone(), a.clone());
                continue;
            }
            match k.parse::<HotKey>() {
                Ok(h) if self.hk.as_ref().is_some_and(|m| m.register(h).is_ok()) => {
                    self.keys.insert(h.id(), a.clone());
                    self.hks.push(h);
                }
                _ => bad.push(a.clone()),
            }
        }
        mouse::set(mice, self.px.clone());
        self.js(&format!("HK({})", json!(bad)));
        self.bad = bad;
    }
    fn osd(&mut self, v: Value, t: &EventLoopWindowTarget<Ev>) {
        let kind = v["k"].as_str().unwrap_or("").to_string();
        if kind == "hide" {
            if let Some((_, wv)) = &self.osd {
                let _ = wv.evaluate_script("H()");
            }
            return;
        }
        if self.w.is_visible() && self.w.is_focused() {
            // هو قدامه الصفحة: رسالة الزر تطلع فيها
            if kind == "deck" {
                self.js(&format!("DKN({v})"));
            }
            return;
        }
        if !self.cfg.osd {
            return;
        }
        self.osd_at = None;
        if self.osd.is_none() {
            let Ok(w) = WindowBuilder::new()
                .with_title("InizioXlr OSD")
                .with_inner_size(LogicalSize::new(340.0, 92.0))
                .with_decorations(false)
                .with_transparent(true)
                .with_undecorated_shadow(false)
                .with_resizable(false)
                .with_always_on_top(true)
                .with_skip_taskbar(true)
                .with_focused(false)
                .with_visible(false)
                .build(t)
            else {
                return;
            };
            let _ = w.set_ignore_cursor_events(true);
            unsafe {
                let h = hwnd(&w);
                SetWindowLongPtrW(h, GWL_EXSTYLE, GetWindowLongPtrW(h, GWL_EXSTYLE) | (WS_EX_NOACTIVATE.0 | WS_EX_TOOLWINDOW.0) as isize);
            }
            let Ok(wv) = web(&mut self.ctx, &w, "osd.html", true, self.px.clone()) else { return };
            self.osd = Some((w, wv));
        }
        let Some((w, wv)) = &self.osd else { return };
        let mut v = v;
        let key = |a: String| self.cfg.hotkeys.get(&a).cloned().unwrap_or_default();
        let (ww, hh) = if kind == "recq" {
            if let Some(a) = v["slots"].as_array_mut() {
                for s in a.iter_mut() {
                    s["key"] = json!(key(format!("sb:{}", s["i"].as_u64().unwrap_or(0))));
                }
                // خانات كثيرة: السؤال يعرض بس اللي لها زر (غيرها ما تنختار من هنا)، وما يكبر عن الشاشة
                if a.len() > 15 {
                    a.retain(|s| s["key"].as_str().is_some_and(|k| !k.is_empty()));
                }
                a.truncate(30);
            }
            let n = v["slots"].as_array().map(|a| a.len()).unwrap_or(0).max(1);
            (560.0, 118.0 + n.div_ceil(5) as f64 * 52.0)
        } else {
            (340.0, 92.0)
        };
        if kind == "rec" {
            v["key"] = json!(key("sbrec".into()));
        }
        if kind == "recput" || kind == "sb" {
            v["key"] = json!(key(format!("sb:{}", v["i"].as_u64().unwrap_or(0))));
        }
        w.set_inner_size(LogicalSize::new(ww, hh));
        if let Some(m) = w.primary_monitor() {
            let (p, sz, o) = (m.position(), m.size(), w.outer_size());
            let g = (22.0 * m.scale_factor()) as i32;
            unsafe {
                let _ = SetWindowPos(hwnd(w), Some(HWND_TOPMOST), p.x + (sz.width as i32 - o.width as i32) / 2, p.y + sz.height as i32 - o.height as i32 - g * 4, 0, 0, SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
            }
        }
        v["theme"] = json!(self.cfg.theme);
        v["lang"] = json!(self.cfg.lang);
        v["anim"] = json!(self.cfg.anim);
        v["accent"] = json!(if self.cfg.theme != "light" && !self.cfg.skin_acc.is_empty() { &self.cfg.skin_acc } else { &self.cfg.accent });
        let s = format!("O({v})");
        if self.osd_ready {
            let _ = wv.evaluate_script(&s);
        } else {
            self.osd_wait = Some(s);
        }
    }
    /// ينسخ ملف الصوت لمجلد البرنامج ويحطه في الخانة. لحاله، عشان ملف كبير ما يوقف النافذة
    fn sb_import(&self, i: usize, src: Vec<std::path::PathBuf>, more: bool) {
        let (tx, px) = (self.tx.clone(), self.px.clone());
        std::thread::spawn(move || {
            let mut bad = false;
            for p in src {
                if let Some((file, name)) = import_sound(&p) {
                    let _ = tx.send(Msg::Ui(json!({"t": if more { "sbmore" } else { "sbfile" }, "i": i, "file": file, "name": name})));
                } else {
                    bad = true;
                }
            }
            if bad {
                let _ = px.send_event(Ev::Js("TOAST('sb_bad')".into()));
            }
        });
    }
    fn tray(&mut self) {
        use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem};
        use tray_icon::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
        let ar = self.cfg.lang != "en";
        let l = |a: &'static str, e: &'static str| if ar { a } else { e };
        let m = Menu::new();
        let c = CheckMenuItem::with_id("cough", l("كتم المايك", "Mute mic"), true, self.mic_muted, None);
        let _ = m.append(&MenuItem::with_id("open", l("افتح InizioXlr", "Open InizioXlr"), true, None));
        let _ = m.append(&PredefinedMenuItem::separator());
        let _ = m.append(&c);
        let _ = m.append(&PredefinedMenuItem::separator());
        let _ = m.append(&MenuItem::with_id("quit", l("إغلاق", "Quit"), true, None));
        // غيّر اللغة: نفس الأيقونة وقائمتها باللغة الجديدة
        if let Some((t, x)) = &mut self.tray {
            t.set_menu(Some(Box::new(m)));
            *x = c;
            return;
        }
        let (a, b) = (Mutex::new(self.px.clone()), Mutex::new(self.px.clone()));
        MenuEvent::set_event_handler(Some(Arc::new(move |e: MenuEvent| {
            let _ = a.lock().unwrap().send_event(Ev::Menu(e.id().0.clone()));
        })));
        TrayIconEvent::set_event_handler(Some(move |e| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
                let _ = b.lock().unwrap().send_event(Ev::Show);
            }
        }));
        if let Ok(t) = TrayIconBuilder::new().with_menu(Box::new(m)).with_menu_on_left_click(false).with_tooltip(names::NAME).with_icon(tray_icon::Icon::from_resource(1, None).unwrap()).build() {
            self.tray = Some((t, c));
        }
    }
}

/// أمر زر كيبورد أو ماوس لما ينضغط. أزرار الأصوات يهمنا متى تنترك بعد (وظايف السامبلر)
pub fn key_down(a: &str) -> String {
    a.strip_prefix("sb:").map_or(a.to_string(), |n| format!("sbdn:{n}"))
}
pub fn key_up(a: &str) -> Option<String> {
    a.strip_prefix("sb:").map(|n| format!("sbup:{n}"))
}
/// صوت من سامبلر GoXLR App ينسخ لمجلدنا، وبداية ونهاية بالمية من طوله
pub fn official_sound(f: &str, a: f32, b: f32) -> Option<state::Track> {
    let dir = state::official_samples();
    let want = std::path::Path::new(f).file_name()?;
    // ملف في المجلد نفسه، أو في مجلد التسجيلات اللي جواه
    let src = std::iter::once(dir.clone()).chain(std::fs::read_dir(&dir).ok()?.flatten().map(|e| e.path()).filter(|p| p.is_dir())).map(|d| d.join(want)).find(|p| p.is_file())?;
    let (file, name) = import_sound(&src)?;
    let (mut from, mut to) = (0, 0);
    if a > 0.0 || b < 100.0 {
        let ms = sb::decode(&src).map(|c| c.secs()).unwrap_or(0.0) * 10.0;
        (from, to) = ((a * ms) as u32, if b < 100.0 { (b * ms) as u32 } else { 0 });
    }
    Some(state::Track { name, file, a: from, b: to })
}
fn sound_ext(p: &std::path::Path) -> bool {
    p.extension().and_then(|e| e.to_str()).is_some_and(|e| sb::EXTS.contains(&e.to_lowercase().as_str()))
}
fn import_sound(src: &std::path::Path) -> Option<(String, String)> {
    if !sound_ext(src) || std::fs::metadata(src).ok()?.len() > 300 << 20 {
        return None;
    }
    let ext = src.extension()?.to_str()?.to_lowercase();
    let mut stem: String = src.file_stem()?.to_string_lossy().chars().filter(|c| !"\\/:*?\"<>|".contains(*c)).take(60).collect();
    if stem.trim().is_empty() {
        stem = "sound".into();
    }
    let dir = sb::dir();
    let _ = std::fs::create_dir_all(&dir);
    let name = sb::free_name(&dir, &stem, &ext);
    std::fs::copy(src, dir.join(&name)).ok()?;
    Some((name, stem.chars().take(40).collect()))
}
/// نافذة الاختيار في ويندوز (تنادى من خيط لحاله عشان البرنامج ما يوقف)
unsafe fn choose(owner: isize, title: PCWSTR, types: &[windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC], opts: windows::Win32::UI::Shell::FILEOPENDIALOGOPTIONS) -> Vec<std::path::PathBuf> {
    use windows::Win32::System::Com::*;
    use windows::Win32::UI::Shell::*;
    let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
    let mut out = vec![];
    if let Ok(d) = CoCreateInstance::<_, IFileOpenDialog>(&FileOpenDialog, None, CLSCTX_INPROC_SERVER) {
        if !types.is_empty() {
            let _ = d.SetFileTypes(types);
        }
        let _ = d.SetTitle(title);
        if let Ok(o) = d.GetOptions() {
            let _ = d.SetOptions(o | FOS_FORCEFILESYSTEM | opts);
        }
        if d.Show(Some(HWND(owner as _))).is_ok() {
            if let Ok(l) = d.GetResults() {
                for it in (0..l.GetCount().unwrap_or(0)).filter_map(|k| l.GetItemAt(k).ok()) {
                    if let Ok(p) = it.GetDisplayName(SIGDN_FILESYSPATH) {
                        out.extend(p.to_string().ok().map(std::path::PathBuf::from));
                        CoTaskMemFree(Some(p.0 as *const _));
                    }
                }
            }
        }
    }
    CoUninitialize();
    out
}
/// اختيار ملف الصوت، أو مجلد الأصوات لو ما فيه خانة
fn pick_sound(owner: isize, px: Proxy, i: Option<(usize, bool)>, ar: bool) {
    std::thread::spawn(move || unsafe {
        use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
        use windows::Win32::UI::Shell::*;
        let spec = [COMDLG_FILTERSPEC { pszName: if ar { w!("ملفات الصوت") } else { w!("Sound files") }, pszSpec: w!("*.mp3;*.wav;*.m4a;*.aac;*.wma;*.flac;*.ogg;*.opus") }];
        let _ = px.send_event(match i {
            Some((i, more)) => Ev::Picked(i, choose(owner, if ar { w!("اختار ملف صوت") } else { w!("Choose a sound") }, &spec, if more { FOS_FILEMUSTEXIST | FOS_ALLOWMULTISELECT } else { FOS_FILEMUSTEXIST }), more),
            None => Ev::Dir(choose(owner, if ar { w!("اختار مجلد الأصوات والتسجيلات") } else { w!("Choose the folder for sounds and recordings") }, &[], FOS_PICKFOLDERS).pop()),
        });
    });
}
/// «ستريم ديك»: الملف أو المجلد اللي يفتحه الزر. الاختصار يبقى اختصار، عشان إعداداته ما تضيع
fn pick_open(owner: isize, px: Proxy, i: usize, dir: bool, ar: bool) {
    std::thread::spawn(move || unsafe {
        use windows::Win32::UI::Shell::*;
        let title = match (dir, ar) {
            (false, true) => w!("اختار الملف اللي يفتحه الزر"),
            (false, false) => w!("Choose the file this button opens"),
            (true, true) => w!("اختار المجلد اللي يفتحه الزر"),
            (true, false) => w!("Choose the folder this button opens"),
        };
        if let Some(p) = choose(owner, title, &[], if dir { FOS_PICKFOLDERS } else { FOS_FILEMUSTEXIST | FOS_NODEREFERENCELINKS }).pop() {
            let _ = px.send_event(Ev::Deck(i, p));
        }
    });
}

#[cfg(test)]
mod tests {
    /// كل فيقرة في القائمة صورتها داخل البرنامج، وكل صورة لها اسم في القائمة
    #[test]
    fn every_figure_has_its_picture() {
        let list = include_str!("../ui/figs.js");
        let names: Vec<&str> = list.lines().filter_map(|l| l.strip_prefix("  ['")?.split('\'').next()).collect();
        assert_eq!(names.len(), 50);
        for n in &names {
            let (b, ty) = super::asset(&format!("fig/{n}.webp")).unwrap_or_else(|| panic!("no picture for {n}"));
            assert_eq!((&b[..4], &b[8..12], ty), (&b"RIFF"[..], &b"WEBP"[..], "image/webp"), "{n}");
        }
        let first = list.split("FIGS.first = [").nth(1).unwrap().split(']').next().unwrap();
        let first: Vec<&str> = first.split(',').map(|x| x.trim().trim_matches('\'')).collect();
        assert_eq!(first.len(), 11);
        assert!(first.iter().all(|f| names.contains(f)));
    }
}
