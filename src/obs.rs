// «ستريم ديك» مع OBS: كلام مباشر مع obs-websocket (النسخة 5) على نفس الكمبيوتر. ما نتصل إلا لو فيه زر عليه شي من OBS،
// أو الصفحة مفتوحة. كلمة السر نقراها من ملف OBS وقت الدخول، وما تنحفظ ولا تطلع لأي مكان
use crate::{apps::b64, net};
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::{HashMap, VecDeque};
use std::io::{Read, Write};
use std::net::{Shutdown, SocketAddr, TcpStream};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// مصدر داخل مشهد. g = المجموعة اللي هو فيها، فاضي لو مو في مجموعة
#[derive(Serialize, Clone, Default, Debug, PartialEq)]
pub struct Item {
    pub id: i64,
    pub n: String,
    pub on: bool,
    pub g: String,
}
#[derive(Serialize, Clone, Default, Debug, PartialEq)]
pub struct Scene {
    pub n: String,
    pub items: Vec<Item>,
}
/// وش يصير في OBS الحين
#[derive(Serialize, Clone, Default, Debug, PartialEq)]
pub struct Live {
    /// ok متصل، shut مقفل، off الربط طافي فيه، none مو منزل، pass ما دخلنا. فاضي = ما جربنا
    pub st: &'static str,
    pub stream: bool,
    pub rec: bool,
    pub pause: bool,
    pub rbuf: bool,
    pub vcam: bool,
    pub cur: String,
    pub scenes: Vec<Scene>,
    /// مصادر الصوت: الاسم، ومكتوم أو لا
    pub inputs: Vec<(String, bool)>,
}
impl Live {
    fn item(&self, scene: &str, name: &str) -> Option<&Item> {
        self.scenes.iter().find(|s| s.n == scene)?.items.iter().find(|i| i.n == name)
    }
    /// لمبة الزر: 1 مضيء، 3 يرمش، 0 طافي. None = أمر ما له حالة
    pub fn lit(&self, v: &str) -> Option<u8> {
        let p: Vec<&str> = v.split('\n').collect();
        let on = match p[..] {
            ["stream"] => self.stream,
            ["rec"] | ["pause"] if self.pause => return Some(3),
            ["rec"] => self.rec,
            ["pause"] => false,
            ["replay"] | ["rbuf"] => self.rbuf,
            ["vcam"] => self.vcam,
            ["scene", n] => self.st == "ok" && self.cur == n,
            ["show", s, n] => self.item(s, n).is_some_and(|i| i.on),
            ["mute", n] => self.inputs.iter().any(|x| x.0 == n && x.1),
            _ => return None,
        };
        Some(on as u8)
    }
}
/// أمر نعرفه، مكتوب صح
pub fn known(v: &str) -> bool {
    let p: Vec<&str> = v.split('\n').collect();
    match p[..] {
        ["stream" | "rec" | "pause" | "replay" | "rbuf" | "vcam" | "shot"] => true,
        ["scene" | "mute", n] => !n.is_empty(),
        ["show", s, n] => !s.is_empty() && !n.is_empty(),
        _ => false,
    }
}

enum Cmd {
    Want(bool),
    Go(String),
    Text(u32, Value),
    Ping(u32, Vec<u8>),
    Gone(u32, u16),
}
/// خبر للبرنامج: تغير شي، أو رسالة تطلع على الشاشة
pub enum Note {
    Live,
    Osd(Value),
}
pub struct Link {
    tx: Sender<Cmd>,
    live: Arc<Mutex<Live>>,
}
impl Link {
    pub fn new(out: impl Fn(Note) + Send + 'static) -> Link {
        let (tx, rx) = channel();
        let live = Arc::new(Mutex::new(Live::default()));
        let (me, l) = (tx.clone(), live.clone());
        let _ = std::thread::Builder::new().name("obs".into()).spawn(move || {
            Work { rx, me, live: l, l: Live::default(), out: Box::new(out), c: None, ids: 0, later: VecDeque::new(), mine: HashMap::new(), again: None, stuck: None, todo: None }.run();
        });
        Link { tx, live }
    }
    /// نبي نبقى متصلين أو لا
    pub fn want(&self, on: bool) {
        let _ = self.tx.send(Cmd::Want(on));
    }
    pub fn go(&self, v: String) {
        let _ = self.tx.send(Cmd::Go(v));
    }
    pub fn live(&self) -> Live {
        self.live.lock().map(|l| l.clone()).unwrap_or_default()
    }
}

// ---------- الاتصال ----------
struct Conn {
    id: u32,
    s: TcpStream,
    ready: bool,
    born: Instant,
}
impl Drop for Conn {
    fn drop(&mut self) {
        let _ = self.s.shutdown(Shutdown::Both);
    }
}
fn config() -> Option<PathBuf> {
    // نسخة التجربة ما تلمس OBS حق الشخص
    if let Some(p) = std::env::var_os("WXLR_OBS") {
        return Some(p.into());
    }
    if std::env::var_os("WXLR_DATA").is_some() {
        return None;
    }
    Some(PathBuf::from(std::env::var_os("APPDATA")?).join(r"obs-studio\plugin_config\obs-websocket\config.json"))
}
/// المنفذ وكلمة السر، أو ليش ما نقدر
fn door() -> Result<(u16, String), &'static str> {
    let p = config().ok_or("none")?;
    let Ok(t) = std::fs::read_to_string(&p) else {
        // OBS موجود بس ما انفتح فيه الربط ولا مرة
        return Err(if p.ancestors().nth(3).is_some_and(|d| d.is_dir()) { "off" } else { "none" });
    };
    let v: Value = serde_json::from_str(t.trim_start_matches('\u{feff}')).map_err(|_| "off")?;
    if v["server_enabled"] != true {
        return Err("off");
    }
    Ok((v["server_port"].as_u64().and_then(|p| u16::try_from(p).ok()).filter(|p| *p > 0).unwrap_or(4455), v["server_password"].as_str().unwrap_or("").to_string()))
}
fn rnd() -> u64 {
    use std::hash::{BuildHasher, Hasher};
    std::collections::hash_map::RandomState::new().build_hasher().finish()
}
fn dial(port: u16) -> Option<TcpStream> {
    let mut s = TcpStream::connect_timeout(&SocketAddr::from(([127, 0, 0, 1], port)), Duration::from_millis(600)).ok()?;
    let _ = s.set_nodelay(true);
    s.set_read_timeout(Some(Duration::from_secs(2))).ok()?;
    s.set_write_timeout(Some(Duration::from_secs(2))).ok()?;
    let mut k = [0u8; 16];
    k[..8].copy_from_slice(&rnd().to_le_bytes());
    k[8..].copy_from_slice(&rnd().to_le_bytes());
    write!(s, "GET / HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: {}\r\nSec-WebSocket-Version: 13\r\nSec-WebSocket-Protocol: obswebsocket.json\r\n\r\n", b64(&k)).ok()?;
    let mut h = Vec::new();
    let mut b = [0u8; 1];
    while !h.ends_with(b"\r\n\r\n") {
        s.read_exact(&mut b).ok()?;
        h.push(b[0]);
        if h.len() > 4096 {
            return None;
        }
    }
    let h = String::from_utf8_lossy(&h).to_ascii_lowercase();
    (h.starts_with("http/1.1 101") && h.contains("upgrade: websocket")).then_some(())?;
    s.set_read_timeout(None).ok()?;
    Some(s)
}
fn frame(op: u8, d: &[u8]) -> Vec<u8> {
    let mut o = vec![0x80 | op];
    match d.len() {
        n if n < 126 => o.push(0x80 | n as u8),
        n if n < 65536 => {
            o.push(0x80 | 126);
            o.extend((n as u16).to_be_bytes());
        }
        n => {
            o.push(0x80 | 127);
            o.extend((n as u64).to_be_bytes());
        }
    }
    let m = (rnd() as u32).to_le_bytes();
    o.extend(m);
    o.extend(d.iter().enumerate().map(|(i, b)| b ^ m[i & 3]));
    o
}
#[derive(Debug, PartialEq)]
enum In {
    Text(Vec<u8>),
    Ping(Vec<u8>),
    Close(u16),
}
/// رسالة كاملة، حتى لو جت مقسمة. held = القطع اللي وصلت لين الحين
fn message(r: &mut impl Read, held: &mut Vec<u8>) -> Option<In> {
    const CAP: usize = 32 << 20;
    loop {
        let mut h = [0u8; 2];
        r.read_exact(&mut h).ok()?;
        let n = match h[1] & 127 {
            126 => {
                let mut b = [0u8; 2];
                r.read_exact(&mut b).ok()?;
                u16::from_be_bytes(b) as usize
            }
            127 => {
                let mut b = [0u8; 8];
                r.read_exact(&mut b).ok()?;
                usize::try_from(u64::from_be_bytes(b)).ok()?
            }
            n => n as usize,
        };
        if n > CAP || held.len() + n > CAP {
            return None;
        }
        let mut m = [0u8; 4];
        if h[1] & 128 != 0 {
            r.read_exact(&mut m).ok()?;
        }
        let mut d = vec![0u8; n];
        r.read_exact(&mut d).ok()?;
        d.iter_mut().enumerate().for_each(|(i, b)| *b ^= m[i & 3]);
        match h[0] & 15 {
            0..=2 => {
                held.extend(d);
                if h[0] & 128 != 0 {
                    return Some(In::Text(std::mem::take(held)));
                }
            }
            8 => return Some(In::Close(if d.len() > 1 { u16::from_be_bytes([d[0], d[1]]) } else { 0 })),
            9 => return Some(In::Ping(d)),
            _ => {}
        }
    }
}
/// الجواب على سؤال الدخول: كلمة السر ما تنرسل، ينرسل بصمتها
fn answer(pass: &str, salt: &str, challenge: &str) -> Option<String> {
    let a = b64(&net::sha(format!("{pass}{salt}").as_bytes())?);
    Some(b64(&net::sha(format!("{a}{challenge}").as_bytes())?))
}

// ---------- الشغل ----------
struct Work {
    rx: Receiver<Cmd>,
    me: Sender<Cmd>,
    live: Arc<Mutex<Live>>,
    l: Live,
    out: Box<dyn Fn(Note) + Send>,
    c: Option<Conn>,
    ids: u32,
    later: VecDeque<Cmd>,
    /// أوامر توها انطلبت من زر: رسالتها تطلع لما يصير الشي فعلاً في OBS، مو لما نطلبه
    mine: HashMap<&'static str, Instant>,
    /// متى نقرا القوائم من جديد
    again: Option<Instant>,
    stuck: Option<Instant>,
    /// زر انضغط قبل ما نتصل
    todo: Option<(String, Instant)>,
}
/// General | Config | Scenes | Inputs | Outputs | SceneItems
const EVENTS: u32 = 1 | 2 | 4 | 8 | 64 | 128;
const RETRY: Duration = Duration::from_secs(3);

impl Work {
    fn run(mut self) {
        let mut want = false;
        let mut next = Instant::now();
        loop {
            let now = Instant::now();
            let until = match &self.c {
                Some(c) if !c.ready => Some(c.born + Duration::from_secs(4)),
                Some(_) => self.again.into_iter().chain(self.stuck).min(),
                None if want => Some(next),
                None => None,
            };
            let m = match self.later.pop_front() {
                Some(m) => Ok(m),
                None => match until {
                    Some(t) => self.rx.recv_timeout(t.saturating_duration_since(now)),
                    None => self.rx.recv().map_err(|_| RecvTimeoutError::Disconnected),
                },
            };
            match m {
                Ok(Cmd::Want(on)) => {
                    want = on;
                    next = Instant::now();
                    if !on {
                        self.c = None;
                        self.set("");
                    }
                }
                Ok(Cmd::Go(v)) => {
                    if self.c.as_ref().is_some_and(|c| c.ready) {
                        self.act(&v);
                    } else {
                        self.todo = Some((v, Instant::now()));
                        if self.c.is_none() {
                            self.connect();
                            next = Instant::now() + RETRY;
                            if self.c.is_none() {
                                self.todo = None;
                                self.say(json!({"a": self.l.st, "bad": true}));
                            }
                        }
                    }
                }
                Ok(Cmd::Text(id, v)) if self.is(id) => self.text(v),
                Ok(Cmd::Ping(id, d)) if self.is(id) => self.send(10, &d),
                Ok(Cmd::Gone(id, code)) if self.is(id) => {
                    let ready = self.c.take().is_some_and(|c| c.ready);
                    // 4009 = ما قبل كلمة السر
                    self.set(if code == 4009 { "pass" } else { "shut" });
                    if !ready && self.todo.take().is_some() {
                        self.say(json!({"a": self.l.st, "bad": true}));
                    }
                    next = Instant::now() + RETRY;
                }
                Ok(_) => {}
                Err(RecvTimeoutError::Timeout) => match &self.c {
                    Some(c) if !c.ready => {
                        self.c = None;
                        self.set("shut");
                        next = Instant::now() + RETRY;
                    }
                    Some(_) if self.stuck.is_some_and(|t| t <= Instant::now()) => {
                        self.stuck = None;
                        if self.mine.remove("pause").is_some() {
                            self.say(json!({"a": "nopause", "bad": true}));
                        }
                    }
                    Some(_) => {
                        self.again = None;
                        self.read();
                    }
                    None => {
                        self.connect();
                        next = Instant::now() + RETRY;
                    }
                },
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    }
    fn is(&self, id: u32) -> bool {
        self.c.as_ref().is_some_and(|c| c.id == id)
    }
    fn say(&self, v: Value) {
        (self.out)(Note::Osd(v));
    }
    /// ينشر الحالة لو تغيرت
    fn tell(&mut self) {
        let Ok(mut l) = self.live.lock() else { return };
        if *l != self.l {
            *l = self.l.clone();
            drop(l);
            (self.out)(Note::Live);
        }
    }
    fn set(&mut self, st: &'static str) {
        self.l = Live { st, ..Live::default() };
        (self.again, self.stuck) = (None, None);
        self.mine.clear();
        self.tell();
    }
    fn connect(&mut self) {
        let s = match door() {
            Ok((port, _)) => dial(port).ok_or("shut"),
            Err(e) => Err(e),
        };
        let s = match s.and_then(|s| s.try_clone().map(|r| (s, r)).map_err(|_| "shut")) {
            Ok(s) => s,
            Err(e) => return self.set(e),
        };
        self.ids += 1;
        let (id, me, mut r) = (self.ids, self.me.clone(), std::io::BufReader::new(s.1));
        self.c = Some(Conn { id, s: s.0, ready: false, born: Instant::now() });
        let _ = std::thread::Builder::new().name("obs-in".into()).spawn(move || {
            let mut held = vec![];
            loop {
                let m = match message(&mut r, &mut held) {
                    Some(In::Text(t)) => match serde_json::from_slice(&t) {
                        Ok(v) => Cmd::Text(id, v),
                        Err(_) => continue,
                    },
                    Some(In::Ping(d)) => Cmd::Ping(id, d),
                    Some(In::Close(c)) => {
                        let _ = me.send(Cmd::Gone(id, c));
                        return;
                    }
                    None => {
                        let _ = me.send(Cmd::Gone(id, 0));
                        return;
                    }
                };
                if me.send(m).is_err() {
                    return;
                }
            }
        });
    }
    fn send(&mut self, op: u8, d: &[u8]) {
        let Some(c) = &mut self.c else { return };
        if c.s.write_all(&frame(op, d)).is_err() {
            // خيط القراية يقول إنه انقطع
            let _ = c.s.shutdown(Shutdown::Both);
        }
    }
    fn json(&mut self, v: Value) {
        self.send(1, v.to_string().as_bytes());
    }
    fn text(&mut self, v: Value) {
        match v["op"].as_u64() {
            Some(0) => {
                let mut d = json!({"rpcVersion": 1, "eventSubscriptions": EVENTS});
                let a = &v["d"]["authentication"];
                if let (Some(ch), Some(salt)) = (a["challenge"].as_str(), a["salt"].as_str()) {
                    d["authentication"] = json!(door().ok().and_then(|(_, p)| answer(&p, salt, ch)).unwrap_or_default());
                }
                self.json(json!({"op": 1, "d": d}));
            }
            Some(2) => {
                if let Some(c) = &mut self.c {
                    c.ready = true;
                }
                self.read();
                if let Some((v, _)) = self.todo.take().filter(|t| t.1.elapsed() < Duration::from_secs(5)) {
                    self.act(&v);
                }
            }
            Some(5) => self.event(v["d"]["eventType"].as_str().unwrap_or(""), &v["d"]["eventData"]),
            _ => {}
        }
    }
    /// يسأل OBS ويستنى الجواب: (ضبط، رقم الخطأ، الجواب). اللي يوصل في هالوقت ينتظر دوره
    fn ask(&mut self, q: Vec<(&str, Value)>) -> Option<Vec<(bool, u64, Value)>> {
        if q.is_empty() {
            return Some(vec![]);
        }
        let conn = self.c.as_ref()?.id;
        self.ids += 1;
        let id = self.ids.to_string();
        let n = q.len();
        let r: Vec<_> = q.into_iter().map(|(t, d)| if d.is_null() { json!({"requestType": t}) } else { json!({"requestType": t, "requestData": d}) }).collect();
        self.json(json!({"op": 8, "d": {"requestId": id, "haltOnFailure": false, "executionType": 0, "requests": r}}));
        let end = Instant::now() + Duration::from_secs(5);
        loop {
            match self.rx.recv_timeout(end.saturating_duration_since(Instant::now())).ok()? {
                Cmd::Text(c, v) if c == conn && v["op"] == 9 && v["d"]["requestId"] == id.as_str() => {
                    let a = v["d"]["results"].as_array()?;
                    return (a.len() == n).then(|| a.iter().map(|x| (x["requestStatus"]["result"] == true, x["requestStatus"]["code"].as_u64().unwrap_or(0), x["responseData"].clone())).collect());
                }
                Cmd::Ping(c, d) if c == conn => self.send(10, &d),
                Cmd::Gone(c, k) if c == conn => {
                    self.later.push_back(Cmd::Gone(c, k));
                    return None;
                }
                m => self.later.push_back(m),
            }
        }
    }
    /// كل شي من جديد: الحالة والمشاهد والمصادر والصوت
    fn read(&mut self) {
        let Some(l) = self.all() else {
            // يبدل مجموعة المشاهد الحين
            if self.c.is_some() {
                self.again = Some(Instant::now() + Duration::from_secs(1));
            }
            return;
        };
        self.l = l;
        self.tell();
    }
    fn all(&mut self) -> Option<Live> {
        let s = |v: &Value| v.as_str().unwrap_or("").to_string();
        let no = Value::Null;
        let a = self.ask(["GetStreamStatus", "GetRecordStatus", "GetReplayBufferStatus", "GetVirtualCamStatus", "GetSceneList", "GetInputList"].map(|t| (t, no.clone())).into())?;
        if !a[4].0 || !a[5].0 {
            return None;
        }
        let on = |i: usize, k: &str| a[i].2[k] == true;
        let mut l = Live { st: "ok", stream: on(0, "outputActive"), rec: on(1, "outputActive"), pause: on(1, "outputPaused"), rbuf: on(2, "outputActive"), vcam: on(3, "outputActive"), cur: s(&a[4].2["currentProgramSceneName"]), ..Live::default() };
        // يجي بالمقلوب: آخر مشهد في القائمة أول
        l.scenes = a[4].2["scenes"].as_array()?.iter().rev().map(|x| Scene { n: s(&x["sceneName"]), items: vec![] }).collect();
        let names: Vec<String> = a[5].2["inputs"].as_array()?.iter().map(|x| s(&x["inputName"])).collect();
        let items = self.ask(l.scenes.iter().map(|x| ("GetSceneItemList", json!({"sceneName": x.n}))).collect())?;
        let list = |v: &Value, g: &str| -> Vec<(Item, bool)> {
            v["sceneItems"].as_array().into_iter().flatten().rev().map(|x| (Item { id: x["sceneItemId"].as_i64().unwrap_or(0), n: s(&x["sourceName"]), on: x["sceneItemEnabled"] == true, g: g.into() }, x["isGroup"] == true)).collect()
        };
        let items: Vec<_> = items.iter().map(|x| list(&x.2, "")).collect();
        let mut groups: Vec<String> = items.iter().flatten().filter(|x| x.1).map(|x| x.0.n.clone()).collect();
        groups.sort();
        groups.dedup();
        let inside = self.ask(groups.iter().map(|g| ("GetGroupSceneItemList", json!({"sceneName": g}))).collect())?;
        for (sc, it) in l.scenes.iter_mut().zip(items) {
            for (i, group) in it {
                let g = groups.iter().position(|g| group && *g == i.n);
                sc.items.push(i);
                if let Some(g) = g {
                    sc.items.extend(list(&inside[g].2, &groups[g]).into_iter().map(|x| x.0));
                }
            }
        }
        // اللي ما له صوت يرجع خطأ
        let m = self.ask(names.iter().map(|n| ("GetInputMute", json!({"inputName": n}))).collect())?;
        l.inputs = names.into_iter().zip(m).filter(|x| x.1 .0).map(|(n, x)| (n, x.2["inputMuted"] == true)).collect();
        l.inputs.sort_by_key(|x| x.0.to_lowercase());
        Some(l)
    }
    fn event(&mut self, t: &str, d: &Value) {
        let s = |k: &str| d[k].as_str().unwrap_or("").to_string();
        let st = s("outputState");
        // None = لسا في الطريق (يبدا، يوقف، يعيد الاتصال)
        let run = if st.ends_with("_STARTED") { Some(true) } else if st.ends_with("_STOPPED") { Some(false) } else { None };
        match t {
            "StreamStateChanged" | "ReplayBufferStateChanged" | "VirtualcamStateChanged" => {
                let Some(on) = run else { return };
                let k = match t {
                    "StreamStateChanged" => "stream",
                    "ReplayBufferStateChanged" => "rbuf",
                    _ => "vcam",
                };
                *match k {
                    "stream" => &mut self.l.stream,
                    "rbuf" => &mut self.l.rbuf,
                    _ => &mut self.l.vcam,
                } = on;
                self.did(k, on);
            }
            "RecordStateChanged" => {
                if let Some(on) = run {
                    (self.l.rec, self.l.pause) = (on, false);
                    self.did("rec", on);
                } else if st.ends_with("_PAUSED") || st.ends_with("_RESUMED") {
                    self.l.pause = st.ends_with("_PAUSED");
                    self.did("pause", self.l.pause);
                }
            }
            "CurrentProgramSceneChanged" => self.l.cur = s("sceneName"),
            "InputMuteStateChanged" => {
                let n = s("inputName");
                self.l.inputs.iter_mut().filter(|x| x.0 == n).for_each(|x| x.1 = d["inputMuted"] == true);
            }
            "SceneItemEnableStateChanged" => {
                let (n, id) = (s("sceneName"), d["sceneItemId"].as_i64().unwrap_or(-1));
                for sc in &mut self.l.scenes {
                    for i in sc.items.iter_mut().filter(|i| i.id == id && if i.g.is_empty() { sc.n == n } else { i.g == n }) {
                        i.on = d["sceneItemEnabled"] == true;
                    }
                }
            }
            "SceneListChanged" | "SceneCreated" | "SceneRemoved" | "SceneNameChanged" | "SceneItemCreated" | "SceneItemRemoved" | "SceneItemListReindexed" | "InputCreated" | "InputRemoved" | "InputNameChanged" | "CurrentSceneCollectionChanged" => {
                self.again = Some(Instant::now() + Duration::from_millis(250));
            }
            _ => {}
        }
        self.tell();
    }
    /// صار الشي: لو من زرنا، تطلع رسالته
    fn did(&mut self, k: &'static str, on: bool) {
        if self.mine.remove(k).is_some_and(|t| t.elapsed() < Duration::from_secs(30)) {
            self.say(json!({"a": k, "off": !on}));
        }
    }
    fn act(&mut self, v: &str) {
        let p: Vec<String> = v.split('\n').map(String::from).collect();
        let p: Vec<&str> = p.iter().map(String::as_str).collect();
        // الأوامر اللي يرد عليها OBS بحدث لما تصير
        let (k, q): (&'static str, _) = match p[..] {
            ["stream"] => ("stream", ("ToggleStream", Value::Null)),
            ["rec"] => ("rec", ("ToggleRecord", Value::Null)),
            ["pause"] => ("pause", ("ToggleRecordPause", Value::Null)),
            ["rbuf"] => ("rbuf", ("ToggleReplayBuffer", Value::Null)),
            // اللقطات طافية: ما فيه شي ينحفظ، فنشغلها للمرة الجاية
            ["replay"] if !self.l.rbuf => ("rbuf", ("StartReplayBuffer", Value::Null)),
            ["replay"] => ("", ("SaveReplayBuffer", Value::Null)),
            ["vcam"] => ("vcam", ("ToggleVirtualCam", Value::Null)),
            ["shot"] => ("", ("TriggerHotkeyByName", json!({"hotkeyName": "OBSBasic.Screenshot"}))),
            ["scene", n] => ("", ("SetCurrentProgramScene", json!({"sceneName": n}))),
            ["mute", n] => ("", ("ToggleInputMute", json!({"inputName": n}))),
            ["show", s, n] => match self.l.item(s, n) {
                Some(i) => ("", ("SetSceneItemEnabled", json!({"sceneName": if i.g.is_empty() { s } else { &i.g }, "sceneItemId": i.id, "sceneItemEnabled": !i.on}))),
                None => return self.say(json!({"a": "gone", "name": n, "bad": true})),
            },
            _ => return,
        };
        if p[0] == "pause" && !self.l.rec {
            return self.say(json!({"a": "norec", "bad": true}));
        }
        if !k.is_empty() {
            self.mine.insert(k, Instant::now());
        }
        let was = p[0] == "show" && self.l.lit(v) == Some(1);
        let Some((ok, code, r)) = self.ask(vec![q]).and_then(|mut a| a.pop()) else { return };
        if !ok {
            self.mine.remove(k);
            // 600 = ما فيه شي بهذا الاسم
            let a = match p[0] {
                "scene" | "mute" | "show" if code == 600 => "gone",
                "replay" | "rbuf" => "norb",
                "vcam" => "novc",
                _ => "err",
            };
            return self.say(json!({"a": a, "name": p.last(), "bad": true}));
        }
        match p[0] {
            // OBS يقبل الأمر وما يسوي شي لو جودة التسجيل «مثل البث»
            "pause" => self.stuck = Some(Instant::now() + Duration::from_millis(700)),
            "replay" if k == "rbuf" => {
                self.mine.remove(k);
                self.say(json!({"a": "rfirst"}));
            }
            "replay" | "shot" => self.say(json!({"a": p[0]})),
            "scene" => self.say(json!({"a": "scene", "name": p[1]})),
            "mute" => self.say(json!({"a": "mute", "name": p[1], "off": r["inputMuted"] == true})),
            "show" => self.say(json!({"a": "show", "name": p[2], "off": was})),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames() {
        for n in [0usize, 5, 125, 126, 40_000, 70_000] {
            let d: Vec<u8> = (0..n).map(|i| i as u8).collect();
            let f = frame(1, &d);
            assert_eq!(message(&mut &f[..], &mut vec![]), Some(In::Text(d)));
        }
        // قطعتين وبينهم سؤال «موجود؟»
        let mut b = vec![0x01, 2, b'a', b'b', 0x89, 1, 7, 0x80, 1, b'c', 0x88, 2, 0x0f, 0xa9];
        let (mut r, mut held) = (&b[..], vec![]);
        assert_eq!(message(&mut r, &mut held), Some(In::Ping(vec![7])));
        assert_eq!(message(&mut r, &mut held), Some(In::Text(b"abc".to_vec())));
        assert_eq!(message(&mut r, &mut held), Some(In::Close(4009)));
        assert_eq!(message(&mut r, &mut held), None);
        // طول ما ينصدق: ما نحجز له ذاكرة
        b = vec![0x81, 127, 0, 0, 1, 0, 0, 0, 0, 0];
        assert_eq!(message(&mut &b[..], &mut vec![]), None);
    }
    #[test]
    fn login() {
        assert_eq!(answer("supersecretpassword", "lM1GncleQOaCu9lT1yeUZhFYnqhsLLP1G5lAGo3ixaI=", "+IxH4CnCiqpX1rM9scsNynZzbOe4KhDeYcTNS3PDaeY=").as_deref(), Some("1Ct943GAT+6YQUUX47Ia/ncufilbe6+oD6lY+5kaCu4="));
    }
    #[test]
    fn orders() {
        for v in ["stream", "rec", "pause", "replay", "rbuf", "vcam", "shot", "scene\nGame 1", "mute\nالمايك", "show\nA\nCam"] {
            assert!(known(v), "{v}");
        }
        for v in ["", "x", "stream\nx", "scene", "scene\n", "show\nA", "show\n\nB", "show\nA\nB\nC"] {
            assert!(!known(v), "{v}");
        }
    }
    /// مع OBS حقيقي للتجربة (WXLR_OBS = ملف ربطه، ومشهدين Game و «نهاية البث »): cargo test obs::tests::live -- --ignored --nocapture
    #[test]
    #[ignore]
    fn live() {
        let (tx, rx) = channel();
        let l = Link::new(move |n| drop(tx.send(n)));
        let osd = |ms: u64| {
            let end = Instant::now() + Duration::from_millis(ms);
            while let Ok(n) = rx.recv_timeout(end.saturating_duration_since(Instant::now())) {
                if let Note::Osd(v) = n {
                    return v.to_string();
                }
            }
            String::from("-")
        };
        let until = |what: &str, f: &dyn Fn(&Live) -> bool| {
            let t = Instant::now();
            while !f(&l.live()) {
                assert!(t.elapsed() < Duration::from_secs(8), "{what}: {:?}", l.live());
                std::thread::sleep(Duration::from_millis(10));
            }
            println!("{what}: {} ms", t.elapsed().as_millis());
        };
        l.want(true);
        until("connected", &|l| l.st == "ok");
        println!("{}", json!(l.live()));
        for (v, k) in [("stream", "stream"), ("rec", "rec"), ("rbuf", "rbuf"), ("vcam", "vcam")] {
            if std::env::var("SKIP").is_ok_and(|s| s.contains(k)) {
                continue;
            }
            for on in [1, 0] {
                l.go(v.into());
                until(v, &|l| l.lit(v) == Some(on));
                println!("  {}", osd(3000));
                if v == "rec" && on == 1 && std::env::var("SKIP").is_ok_and(|s| s.contains("pause")) {
                    l.go("pause".into());
                    let o = osd(3000);
                    println!("  {o}");
                    assert!(o.contains("nopause"));
                } else if v == "rec" && on == 1 {
                    l.go("pause".into());
                    until("pause", &|l| l.lit("pause") == Some(3) && l.lit("rec") == Some(3));
                    println!("  {}", osd(3000));
                    l.go("pause".into());
                    until("resume", &|l| l.lit("pause") == Some(0) && l.lit("rec") == Some(1));
                    println!("  {}", osd(3000));
                }
                std::thread::sleep(Duration::from_millis(1200));
            }
        }
        for v in ["replay", "replay", "shot", "pause", "scene\nنهاية البث ", "scene\nGame", "show\nGame\nالكاميرا", "show\nGame\nالكاميرا", "mute\nSong", "mute\nSong", "scene\nNo", "mute\nNo", "show\nGame\nNo"] {
            l.go(v.into());
            let o = osd(3000);
            std::thread::sleep(Duration::from_millis(if v == "replay" { 2500 } else { 200 }));
            println!("{} -> {o} lit {:?}", v.replace('\n', " / "), l.live().lit(v));
        }
        l.go("rbuf".into());
        until("rbuf off", &|l| !l.rbuf);
        l.want(false);
        until("left", &|l| l.st.is_empty());
    }
    #[test]
    fn lights() {
        let i = |n: &str, on| Item { id: 1, n: n.into(), on, g: String::new() };
        let mut l = Live { st: "ok", stream: true, cur: "A".into(), scenes: vec![Scene { n: "A".into(), items: vec![i("Cam", true), i("Logo", false)] }], inputs: vec![("Mic".into(), true)], ..Live::default() };
        let t = |l: &Live, v: &str| l.lit(v);
        assert_eq!([t(&l, "stream"), t(&l, "rec"), t(&l, "pause"), t(&l, "shot"), t(&l, "scene\nA"), t(&l, "scene\nB")], [Some(1), Some(0), Some(0), None, Some(1), Some(0)]);
        assert_eq!([t(&l, "show\nA\nCam"), t(&l, "show\nA\nLogo"), t(&l, "show\nB\nCam"), t(&l, "mute\nMic"), t(&l, "mute\nX")], [Some(1), Some(0), Some(0), Some(1), Some(0)]);
        (l.rec, l.pause) = (true, true);
        assert_eq!([t(&l, "rec"), t(&l, "pause")], [Some(3), Some(3)]);
    }
}
