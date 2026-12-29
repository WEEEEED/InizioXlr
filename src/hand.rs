// «ستريم ديك» مع دسكورد العادي: بدون لانشر، وبدون ما يربط الشخص أي شي. دسكورد يعطي ويندوز كل أزراره عشان برامج تسهيل
// الاستخدام، فنضغط الزر نفسه من هنا: دسكورد مفتوح أو مصغر أو جنب الساعة، وبدون ما نطلعه قدام اللعبة.
// ودسكورد القديم أزراره الأربعة في شريط المهام (كاميرا، ميوت، دفن، طلوع) تنضغط برسالة وحدة
use crate::obs::Note;
use crate::{deck, share};
use serde_json::json;
use std::collections::HashMap;
use std::path::Path;
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::core::BOOL;
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::Input::KeyboardAndMouse::VK_ESCAPE;
use windows::Win32::UI::WindowsAndMessaging::*;

type R<T = ()> = std::result::Result<T, &'static str>;

enum Cmd {
    Want(bool),
    Go(String, bool),
}
pub struct Link {
    tx: Sender<Cmd>,
    via: Arc<Mutex<&'static str>>,
}
impl Link {
    pub fn new(out: impl Fn(Note) + Send + 'static) -> Link {
        let (tx, rx) = channel();
        let via = Arc::new(Mutex::new(""));
        let v = via.clone();
        let _ = std::thread::Builder::new().name("discord-hand".into()).spawn(move || unsafe {
            let com = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
            Work { rx, via: v, out: Box::new(out), ui: None, state: HashMap::new(), mine: None, held: None }.run();
            if com {
                CoUninitialize();
            }
        });
        Link { tx, via }
    }
    pub fn want(&self, on: bool) {
        let _ = self.tx.send(Cmd::Want(on));
    }
    /// ضغطة الزر أو تركه. أغلب الأوامر على الضغطة، و«اضغط عشان تتكلم» يحتاج الثنتين
    pub fn go(&self, v: String, down: bool) {
        let _ = self.tx.send(Cmd::Go(v, down));
    }
    /// أي دسكورد مفتوح: new (فينكس)، old القديم، link نسخ ثانية ما تشتغل إلا باختصار. فاضي = مقفل
    pub fn via(&self) -> &'static str {
        self.via.lock().map(|v| *v).unwrap_or_default()
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    New,
    Old,
    Link,
}
#[derive(Clone, Copy, Debug)]
struct Win {
    h: HWND,
    kind: Kind,
}
fn kind(class: &str, exe: &str, title: &str) -> Option<Kind> {
    let stem = exe.strip_suffix(".exe").unwrap_or(exe);
    // نافذة الأوفرلاي اللي فوق الألعاب مو دسكورد نفسه
    if !title.to_lowercase().contains("discord") || title.to_lowercase().contains("overlay") {
        return None;
    }
    match (class, stem) {
        ("Zed::Window", "discord" | "discordptb" | "discordcanary" | "discorddevelopment") => Some(Kind::New),
        ("Chrome_WidgetWin_1", "discord" | "discordptb" | "discordcanary" | "discorddevelopment") => Some(Kind::Old),
        ("Chrome_WidgetWin_1", "vesktop" | "vencorddesktop" | "legcord" | "armcord" | "equibop") => Some(Kind::Link),
        _ => None,
    }
}
/// نسخة التجربة ما تلمس دسكورد الشخص إلا لو قلنا لها
fn mine_only() -> bool {
    cfg!(test) || (std::env::var_os("WXLR_DATA").is_some() && std::env::var_os("WXLR_HAND").is_none())
}
/// كل دسكورد مفتوح، حتى المصغر واللي جنب الساعة
fn find() -> Vec<Win> {
    unsafe extern "system" fn one(h: HWND, l: LPARAM) -> BOOL {
        let mut c = [0u16; 40];
        let n = GetClassNameW(h, &mut c) as usize;
        let class = String::from_utf16_lossy(&c[..n]);
        if !matches!(class.as_str(), "Zed::Window" | "Chrome_WidgetWin_1") || GetWindow(h, GW_OWNER).is_ok_and(|o| !o.is_invalid()) || GetWindowLongPtrW(h, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW.0 != 0 {
            return true.into();
        }
        let mut t = [0u16; 300];
        let n = GetWindowTextW(h, &mut t) as usize;
        let path = share::path_of(h).1;
        let exe = Path::new(&path).file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
        if let Some(kind) = kind(&class, &exe, &String::from_utf16_lossy(&t[..n])) {
            (*(l.0 as *mut Vec<Win>)).push(Win { h, kind });
        }
        true.into()
    }
    let mut v: Vec<Win> = vec![];
    if !mine_only() {
        unsafe {
            let _ = EnumWindows(Some(one), LPARAM(&mut v as *mut _ as isize));
        }
    }
    #[cfg(debug_assertions)]
    if std::env::var("WXLR_HAND").is_ok_and(|x| x == "old") {
        v.retain(|w| w.kind == Kind::Old);
    }
    v
}
fn wait(ms: u64) {
    std::thread::sleep(Duration::from_millis(ms));
}
/// يعيد لين يطلع شي أو يخلص الوقت
fn until<T>(ms: u64, mut f: impl FnMut() -> Option<T>) -> Option<T> {
    let t = Instant::now();
    loop {
        if let Some(x) = f() {
            return Some(x);
        }
        if t.elapsed() > Duration::from_millis(ms) {
            return None;
        }
        wait(20);
    }
}

/// دسكورد المصغر أو المقفل ما يرسم نفسه، فأزراره عندنا قديمة. نطلعه تحت كل النوافذ لحظة بدون ما ياخذ الواجهة، ثم يرجع زي ما كان
struct Paint {
    h: HWND,
    back: Option<SHOW_WINDOW_CMD>,
}
fn dark(h: HWND) -> bool {
    unsafe { IsIconic(h).as_bool() || !IsWindowVisible(h).as_bool() }
}
impl Paint {
    fn new(h: HWND) -> Paint {
        unsafe {
            let back = if !IsWindowVisible(h).as_bool() { Some(SW_HIDE) } else { IsIconic(h).as_bool().then_some(SW_SHOWMINNOACTIVE) };
            if back.is_some() {
                let low = || SetWindowPos(h, Some(HWND_BOTTOM), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
                let _ = low();
                let _ = ShowWindow(h, SW_SHOWNOACTIVATE);
                let _ = low();
                wait(140);
            }
            Paint { h, back }
        }
    }
}
impl Drop for Paint {
    fn drop(&mut self) {
        if let Some(b) = self.back {
            // رسمة أخيرة عشان أزراره عندنا تبقى على آخر حال
            wait(60);
            unsafe {
                let _ = ShowWindow(self.h, b);
            }
        }
    }
}

/// شي من واجهة دسكورد
struct Item {
    e: IUIAutomationElement,
    t: UIA_CONTROLTYPE_ID,
    n: String,
    id: String,
    press: bool,
    /// زر له حالتين، وهل هو شغال
    on: Option<bool>,
}
impl Item {
    fn is(&self, id: &str) -> bool {
        self.id == id
    }
    fn button(&self) -> bool {
        self.t == UIA_ButtonControlTypeId
    }
    fn go(&self) -> R {
        unsafe {
            if self.on.is_some() {
                self.e.GetCurrentPatternAs::<IUIAutomationTogglePattern>(UIA_TogglePatternId).and_then(|p| p.Toggle())
            } else if self.t == UIA_TabItemControlTypeId {
                self.e.GetCurrentPatternAs::<IUIAutomationSelectionItemPattern>(UIA_SelectionItemPatternId).and_then(|p| p.Select())
            } else {
                self.e.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId).and_then(|p| p.Invoke())
            }
        }
        .map_err(|_| "derr")
    }
}
/// أزرار الروم في القائمة: مكانها بالترتيب، لأن دسكورد ما يسمي كلها
#[derive(Debug, PartialEq, Clone, Copy)]
struct Room {
    leave: usize,
    cam: usize,
    stream: usize,
}
/// (المعرّف، زر، ينضغط، له حالتين)
fn room_at(l: &[(&str, bool, bool, bool)]) -> Option<Room> {
    let stream = l.iter().position(|x| x.0 == "rtc-stream")?;
    let cam = l.iter().position(|x| x.0 == "rtc-camera").or_else(|| l[..stream].iter().rposition(|x| x.1 && x.3))?;
    let leave = l.iter().position(|x| x.0 == "rtc-disconnect" && x.2).or_else(|| l[..cam].iter().rposition(|x| x.1 && x.2))?;
    Some(Room { leave, cam, stream })
}
fn room(l: &[Item]) -> Option<Room> {
    room_at(&l.iter().map(|x| (x.id.as_str(), x.button(), x.press, x.on.is_some())).collect::<Vec<_>>())
}

struct Work {
    rx: Receiver<Cmd>,
    via: Arc<Mutex<&'static str>>,
    out: Box<dyn Fn(Note) + Send>,
    ui: Option<(IUIAutomation2, IUIAutomationCacheRequest)>,
    /// وش صار الميوت والدفن بعد ضغطاتنا وهو مصغر. أول ما ينفتح نقراها منه
    state: HashMap<(isize, &'static str), bool>,
    /// الشير اللي فتحناه من زر
    mine: Option<String>,
    /// «ميوت وانت ضاغط»: كتمناه حنا فنرجعه
    held: Option<isize>,
}
impl Work {
    fn run(mut self) {
        let mut want = false;
        loop {
            let m = if want { self.rx.recv_timeout(Duration::from_millis(1500)) } else { self.rx.recv().map_err(|_| RecvTimeoutError::Disconnected) };
            match m {
                Ok(Cmd::Want(on)) => want = on,
                Ok(Cmd::Go(v, down)) => {
                    if let Err(a) = self.go(&v, down) {
                        self.say(json!({"a": a, "bad": true}));
                    }
                    continue;
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(_) => return,
            }
            if want {
                self.look();
            }
        }
    }
    fn say(&self, v: serde_json::Value) {
        (self.out)(Note::Osd(v));
    }
    /// أي دسكورد مفتوح الحين. نشوف نوافذه بس: دسكورد نفسه ما نسأله عن شي إلا مع الضغطة، عشان ما يثقل
    fn look(&mut self) {
        let l = find();
        let v = if l.iter().any(|w| w.kind == Kind::New) {
            "new"
        } else if l.iter().any(|w| w.kind == Kind::Old) {
            "old"
        } else if l.is_empty() {
            ""
        } else {
            "link"
        };
        for w in l.iter().filter(|w| w.kind == Kind::New) {
            if !dark(w.h) {
                self.state.retain(|k, _| k.0 != w.h.0 as isize);
            }
        }
        self.state.retain(|k, _| l.iter().any(|w| w.h.0 as isize == k.0));
        let was = self.via.lock().map(|mut x| std::mem::replace(&mut *x, v)).unwrap_or(v);
        if was != v {
            (self.out)(Note::Live);
        }
    }

    fn go(&mut self, v: &str, down: bool) -> R {
        let c = v.split('\n').next().unwrap_or("");
        let l = find();
        let new: Vec<HWND> = l.iter().filter(|w| w.kind == Kind::New && unsafe { !IsHungAppWindow(w.h).as_bool() }).map(|w| w.h).collect();
        let old: Vec<HWND> = l.iter().filter(|w| w.kind == Kind::Old).map(|w| w.h).collect();
        let hold = matches!(c, "ptt" | "ptm");
        let ours = hold || matches!(c, "mute" | "deaf" | "cam" | "leave" | "share");
        if !ours || (new.is_empty() && old.is_empty()) || (new.is_empty() && v == "share") {
            // ما يشتغل إلا باختصاره اللي ربطه الشخص في دسكورد
            if down && l.is_empty() {
                return Err("dneed");
            }
            if down && v.contains('\n') {
                return Err("dnew");
            }
            deck::press(v, down);
            return Ok(());
        }
        if !down && !hold {
            return Ok(());
        }
        if new.is_empty() {
            if v.contains('\n') {
                return Err("dnew");
            }
            // القديم يعطي أزراره لويندوز بس وهو داخل روم. 0x1800 = ضغطة زر في شريط المهام
            let i = ["cam", "mute", "deaf", "leave"].iter().position(|x| *x == if hold { "mute" } else { c }).unwrap_or(1);
            for h in old {
                unsafe { PostMessageW(Some(h), WM_COMMAND, WPARAM(0x1800 << 16 | (40001 + i)), LPARAM(0)) }.map_err(|_| "derr")?;
            }
            return Ok(());
        }
        // أكثر من دسكورد: اللي داخل روم
        let mut h = new[0];
        if new.len() > 1 {
            h = new.iter().copied().find(|h| self.by_id(*h, "rtc-stream").is_ok_and(|x| x.is_some())).unwrap_or(h);
        }
        match c {
            "mute" => self.flip(h, "user-panel-mute").map(|_| ()),
            "deaf" => self.flip(h, "user-panel-deafen").map(|_| ()),
            "ptt" => self.set(h, !down).map(|_| ()),
            "ptm" if down => {
                self.held = self.set(h, true)?.then_some(h.0 as isize);
                Ok(())
            }
            "ptm" => match self.held.take() {
                Some(x) if x == h.0 as isize => self.set(h, false).map(|_| ()),
                _ => Ok(()),
            },
            "leave" => {
                self.leave(h)?;
                self.say(json!({"a": "dleave", "off": false}));
                Ok(())
            }
            "cam" => {
                let off = !self.cam(h)?;
                self.say(json!({"a": "dcam", "off": off}));
                Ok(())
            }
            _ => {
                let off = !self.share(h, v)?;
                self.say(json!({"a": "dshare", "off": off}));
                Ok(())
            }
        }
    }

    // ---------- الواجهة ----------
    fn ui(&mut self) -> R<(IUIAutomation2, IUIAutomationCacheRequest)> {
        if self.ui.is_none() {
            let new = || -> windows::core::Result<_> {
                unsafe {
                    let a: IUIAutomation2 = CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER)?;
                    // ما نبي ويندوز يعطي دسكورد الواجهة مع الضغطة
                    a.SetAutoSetFocus(false)?;
                    a.SetConnectionTimeout(1500)?;
                    a.SetTransactionTimeout(1500)?;
                    let c = a.CreateCacheRequest()?;
                    for p in [UIA_ControlTypePropertyId, UIA_NamePropertyId, UIA_AutomationIdPropertyId, UIA_IsInvokePatternAvailablePropertyId, UIA_IsTogglePatternAvailablePropertyId, UIA_ToggleToggleStatePropertyId] {
                        c.AddProperty(p)?;
                    }
                    Ok((a, c))
                }
            };
            self.ui = new().ok();
        }
        self.ui.clone().ok_or("derr")
    }
    unsafe fn item(e: IUIAutomationElement) -> Item {
        let b = |p| e.GetCachedPropertyValue(p).ok().and_then(|v| bool::try_from(&v).ok()).unwrap_or(false);
        Item {
            t: e.CachedControlType().unwrap_or_default(),
            n: e.CachedName().map(|s| s.to_string()).unwrap_or_default(),
            id: e.CachedAutomationId().map(|s| s.to_string()).unwrap_or_default(),
            press: b(UIA_IsInvokePatternAvailablePropertyId),
            on: b(UIA_IsTogglePatternAvailablePropertyId).then(|| e.GetCachedPropertyValue(UIA_ToggleToggleStatePropertyId).ok().and_then(|v| i32::try_from(&v).ok()) == Some(1)),
            e,
        }
    }
    /// كل اللي في نافذته
    fn all(&mut self, h: HWND) -> R<Vec<Item>> {
        let (a, c) = self.ui()?;
        // الواجهة تتغير وحنا نقرا: نعيد
        until(600, || unsafe {
            let l = a.ElementFromHandle(h).ok()?.FindAllBuildCache(TreeScope_Descendants, &a.ControlViewCondition().ok()?, &c).ok()?;
            (0..l.Length().ok()?).map(|i| l.GetElement(i).ok().map(|e| Self::item(e))).collect::<Option<Vec<_>>>()
        })
        .ok_or("derr")
    }
    /// زر بمعرّفه. None = مو موجود الحين
    fn by_id(&mut self, h: HWND, id: &str) -> R<Option<Item>> {
        let (a, c) = self.ui()?;
        unsafe {
            let q = a.CreatePropertyCondition(UIA_AutomationIdPropertyId, &windows::core::BSTR::from(id).into()).map_err(|_| "derr")?;
            let r = a.ElementFromHandle(h).map_err(|_| "derr")?;
            Ok(r.FindFirstBuildCache(TreeScope_Descendants, &q, &c).ok().map(|e| Self::item(e)))
        }
    }
    fn esc(&mut self, h: HWND) {
        unsafe {
            let _ = PostMessageW(Some(h), WM_KEYDOWN, WPARAM(VK_ESCAPE.0 as usize), LPARAM(0x0001_0001));
            let _ = PostMessageW(Some(h), WM_KEYUP, WPARAM(VK_ESCAPE.0 as usize), LPARAM(0xc001_0001));
        }
    }
    /// ضغطة برا النافذة اللي طالعة، في زاوية ما فيها شي. مثل «كيف كان البث؟» اللي ما يقفلها زر الخروج
    fn outside(&mut self, h: HWND) {
        unsafe {
            let mut r = RECT::default();
            let _ = GetClientRect(h, &mut r);
            let at = LPARAM((((r.bottom - 5).max(0) as isize) << 16) | 4);
            let _ = PostMessageW(Some(h), WM_MOUSEMOVE, WPARAM(0), at);
            wait(30);
            let _ = PostMessageW(Some(h), WM_LBUTTONDOWN, WPARAM(1), at);
            wait(30);
            let _ = PostMessageW(Some(h), WM_LBUTTONUP, WPARAM(0), at);
        }
    }
    /// الإعدادات أو أي نافذة فوق دسكورد تغطي أزراره، فنقفلها أول
    fn clear(&mut self, h: HWND, id: &str) -> R<Option<Item>> {
        for _ in 0..4 {
            if let Some(x) = self.by_id(h, id)? {
                return Ok(Some(x));
            }
            if id != "user-panel-mute" && self.by_id(h, "user-panel-mute")?.is_some() {
                return Ok(None);
            }
            match self.by_id(h, "user-settings-close")? {
                Some(x) if x.press => x.go()?,
                _ => {
                    self.esc(h);
                    if until(350, || self.by_id(h, "user-panel-mute").ok().flatten()).is_none() {
                        self.outside(h);
                    }
                }
            }
            until(700, || self.by_id(h, "user-panel-mute").ok().flatten());
        }
        Err("derr")
    }
    fn flip(&mut self, h: HWND, id: &'static str) -> R<bool> {
        let mut x = self.by_id(h, id)?;
        let mut p = None;
        if x.is_none() {
            p = Some(self.paint(h));
            x = self.clear(h, id)?;
        }
        let x = x.ok_or("derr")?;
        let k = (h.0 as isize, id);
        // وهو مصغر الحالة اللي نقراها قديمة، فنمشي على آخر ضغطة لنا
        let was = match self.state.get(&k) {
            Some(s) if dark(h) => *s,
            _ => x.on.unwrap_or(false),
        };
        x.go()?;
        self.state.insert(k, !was);
        drop(p);
        Ok(!was)
    }
    /// يكتم أو يفتح، ويقول هل غيّر شي
    fn set(&mut self, h: HWND, mute: bool) -> R<bool> {
        let id = "user-panel-mute";
        let now = match self.state.get(&(h.0 as isize, id)) {
            Some(s) if dark(h) => Some(*s),
            _ => self.by_id(h, id)?.and_then(|x| x.on),
        };
        if now == Some(mute) {
            return Ok(false);
        }
        self.flip(h, id).map(|_| true)
    }
    /// قائمة الروم. لازم يكون داخل روم
    fn room(&mut self, h: HWND) -> R<(Vec<Item>, Room)> {
        self.clear(h, "rtc-stream")?.ok_or("droom")?;
        let l = self.all(h)?;
        let r = room(&l).ok_or("droom")?;
        Ok((l, r))
    }
    fn leave(&mut self, h: HWND) -> R {
        if self.by_id(h, "rtc-stream")?.is_some() {
            let (l, r) = self.room(h)?;
            return l[r.leave].go();
        }
        let _p = self.paint(h);
        let (l, r) = self.room(h)?;
        l[r.leave].go()
    }
    /// يطلعه ويخليه يرسم. أول رسمة تاخذ لين نص ثانية وقبلها كل اللي نقراه قديم: ممكن يكون طلع من الروم من زمان
    fn paint(&mut self, h: HWND) -> Paint {
        let p = Paint::new(h);
        if p.back.is_some() {
            until(560, || matches!(self.by_id(h, "rtc-stream"), Ok(None)).then_some(()));
        }
        p
    }
    /// يرجع true لو انفتحت
    fn cam(&mut self, h: HWND) -> R<bool> {
        let _p = self.paint(h);
        let (l, r) = self.room(h)?;
        let was = l[r.cam].on == Some(true);
        l[r.cam].go()?;
        // دسكورد يقدر يعرض له الكاميرا أول وينتظر موافقته
        let now = until(1500, || {
            if let Some(x) = self.by_id(h, "camera-preview-on").ok().flatten().filter(|x| x.press) {
                let _ = x.go();
                wait(200);
                return None;
            }
            let l = self.all(h).ok()?;
            let on = l[room(&l)?.cam].on == Some(true);
            (on != was).then_some(on)
        });
        now.ok_or(if was { "derr" } else { "dnocam" })
    }
    /// يرجع true لو بدا الشير، و false لو وقف
    fn share(&mut self, h: HWND, v: &str) -> R<bool> {
        let _p = self.paint(h);
        let (l, r) = self.room(h)?;
        if l[r.stream].on == Some(true) {
            let same = self.mine.as_deref().is_none_or(|m| m == v);
            // قبل ما نقفل القديم نتأكد إن الجديد موجود
            let next = if same { None } else { Some(share::goal(v)?) };
            self.stop(h, &l, &l[r.stream])?;
            self.mine = None;
            let Some(g) = next else { return Ok(false) };
            wait(250);
            let (l, r) = self.room(h)?;
            self.start(h, &l[r.stream], &g)?;
        } else {
            let g = share::goal(v)?;
            self.start(h, &l[r.stream], &g)?;
        }
        self.mine = Some(v.to_string());
        Ok(true)
    }
    fn live(&mut self, h: HWND, on: bool, ms: u64) -> bool {
        until(ms, || self.by_id(h, "rtc-stream").ok().flatten().filter(|x| x.on == Some(on))).is_some()
    }
    /// الزر وهو يعرض يفتح قائمة، و«وقف العرض» فيها له نفس اسم الزر اللي في الروم
    fn stop(&mut self, h: HWND, l: &[Item], x: &Item) -> R {
        x.go()?;
        let m = until(1500, || {
            let m: Vec<Item> = self.all(h).ok()?.into_iter().filter(|x| x.t == UIA_MenuItemControlTypeId && x.press).collect();
            (!m.is_empty()).then_some(m)
        })
        .ok_or("derr")?;
        let i = m.iter().position(|m| l.iter().any(|x| x.button() && x.press && !x.n.is_empty() && x.n == m.n)).unwrap_or(0);
        m[i].go()?;
        if self.live(h, false, 2500) { Ok(()) } else { Err("derr") }
    }
    fn start(&mut self, h: HWND, x: &Item, g: &share::Goal) -> R {
        x.go()?;
        let tabs = |l: &[Item]| l.iter().enumerate().filter(|x| x.1.t == UIA_TabItemControlTypeId).map(|x| x.0).collect::<Vec<_>>();
        // نافذة الاختيار تغطي كل شي، فزر الشير يختفي وتطلع التبويبات
        let l = until(2500, || self.all(h).ok().filter(|l| !l.iter().any(|x| x.is("rtc-stream")) && tabs(l).len() >= 2));
        let Some(l) = l else {
            self.esc(h);
            return Err("derr");
        };
        let screen = matches!(g, share::Goal::Screen(..));
        l[tabs(&l)[screen as usize]].go().inspect_err(|_| self.esc(h))?;
        let tile = until(2500, || {
            let l = self.all(h).ok()?;
            let from = *tabs(&l).last()? + 1;
            // مربعات الشاشات والبرامج بعد التبويبات على طول، وبعدها أزرار الجودة
            let mut t: Vec<Item> = l.into_iter().skip(from).filter(|x| x.button()).take_while(|x| x.on.is_none()).filter(|x| x.press).collect();
            let i = match g {
                share::Goal::Screen(i, n) => (t.len() == *n).then_some(*i)?,
                share::Goal::Window(n) => t.iter().position(|x| x.n.trim() == n.trim())?,
            };
            Some(t.swap_remove(i))
        });
        let Some(tile) = tile else {
            self.esc(h);
            return Err(if screen { "dscreen" } else { "dapp" });
        };
        tile.go()?;
        if !self.live(h, true, 5000) {
            if self.by_id(h, "rtc-stream")?.is_none() {
                self.esc(h);
            }
            return Err("derr");
        }
        Ok(())
    }
}

/// تجربة: `--hand <الأمر>...` يسوي كل أمر ويطبع كم أخذ، و `--hand` لحالها تقول وش لقت
#[cfg(debug_assertions)]
pub fn selftest(a: &[String]) {
    let (tx, rx) = channel();
    let l = Link::new(move |n| {
        if let Note::Osd(v) = n {
            let _ = tx.send(v.to_string());
        }
    });
    l.want(true);
    wait(300);
    println!("{:?} via {:?}", find(), l.via());
    for c in a {
        let (c, down) = c.strip_prefix('-').map_or((c.as_str(), true), |c| (c, false));
        if let Some(ms) = c.strip_prefix("wait") {
            wait(ms.parse().unwrap_or(500));
            continue;
        }
        let t = Instant::now();
        l.go(c.replace(',', "\n"), down);
        let r = rx.recv_timeout(Duration::from_millis(if matches!(c, "mute" | "deaf" | "ptt" | "ptm") { 500 } else { 9000 }));
        println!("{c} {down} {:?} {:?}", r, t.elapsed());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn which_discord() {
        assert_eq!(kind("Zed::Window", "discord.exe", "Friends - Discord"), Some(Kind::New));
        assert_eq!(kind("Chrome_WidgetWin_1", "discordcanary.exe", "#general | X - Discord"), Some(Kind::Old));
        assert_eq!(kind("Chrome_WidgetWin_1", "vesktop.exe", "Friends - Discord"), Some(Kind::Link));
        for (c, e, t) in [("Chrome_WidgetWin_1", "chrome.exe", "Discord"), ("Zed::Window", "zed.exe", "discord.rs"), ("Chrome_WidgetWin_1", "discord.exe", "Discord Overlay"), ("Zed::Window", "discord.exe", ""), ("Chrome_WidgetWin_0", "discord.exe", "Discord")] {
            assert_eq!(kind(c, e, t), None, "{c} {e} {t}");
        }
        assert!(find().is_empty(), "a test never touches the person's Discord");
    }
    #[test]
    fn the_buttons_of_a_room() {
        // (id, button, press, toggle), the order Discord shows them in
        let old = [("", true, true, false), ("", false, true, false), ("", true, true, false), ("", true, true, false), ("", true, false, true), ("", false, false, false), ("rtc-stream", true, false, true), ("", true, true, false), ("user-panel-mute", true, false, true)];
        assert_eq!(room_at(&old), Some(Room { leave: 3, cam: 4, stream: 6 }));
        let new = [("", true, true, false), ("rtc-disconnect", true, true, false), ("", true, false, true), ("rtc-camera", true, false, true), ("rtc-stream", true, false, true)];
        assert_eq!(room_at(&new), Some(Room { leave: 1, cam: 3, stream: 4 }));
        assert_eq!(room_at(&[("user-panel-mute", true, false, true)]), None);
        assert_eq!(room_at(&[("rtc-stream", true, false, true)]), None);
    }
}
