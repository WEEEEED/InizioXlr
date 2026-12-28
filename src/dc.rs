// «ستريم ديك» مع دسكورد اينزو: بلوقن «ستريم ديك» اللي في اللانشر يتصل فينا على خط داخل الكمبيوتر، نرسل له الأوامر ويقول لنا
// وش حالته (مكتوم، يعرض شاشته..). من غير البلوقن ما يتصل أحد، وأزرار دسكورد تشتغل باختصارات دسكورد نفسه (deck::press)
use crate::deck;
use crate::obs::Note;
use serde::Serialize;
use serde_json::json;
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::core::HSTRING;
use windows::Win32::Foundation::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Pipes::*;
use windows::Win32::System::Threading::{GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};

/// حالة دسكورد الحين
#[derive(Serialize, Clone, Default, Debug, PartialEq)]
pub struct Live {
    /// فيه دسكورد متصل فينا
    pub up: bool,
    pub room: bool,
    pub mute: bool,
    pub deaf: bool,
    pub cam: bool,
    pub share: bool,
    /// أوامر اختصارها توه انضاف، وتشتغل بعد ما ينفتح دسكورد من جديد
    pub soon: Vec<&'static str>,
    /// وش يعرض الشير اللي فتحناه، فاضي لو هو فتحه بنفسه
    #[serde(skip)]
    pub src: String,
}
impl Live {
    fn read(s: &str) -> Live {
        let mut p = s.split(' ');
        let mut b = || p.next() == Some("1");
        let (room, mute, deaf, cam, share) = (b(), b(), b(), b(), b());
        Live { up: true, room, mute, deaf, cam, share, soon: vec![], src: p.next().unwrap_or("").chars().take(60).collect() }
    }
}

enum Cmd {
    Want(bool),
    Go(String),
    Binds(Vec<String>),
}
pub struct Link {
    tx: Sender<Cmd>,
    live: Arc<Mutex<Live>>,
}
impl Link {
    pub fn new(out: impl Fn(Note) + Send + 'static) -> Link {
        let (tx, rx) = channel();
        let live = Arc::new(Mutex::new(Live::default()));
        let l = live.clone();
        let _ = std::thread::Builder::new().name("discord".into()).spawn(move || Work { rx, live: l, out: Box::new(out), all: vec![], open: None, binds: vec![], mine: None, name: name(), first: true }.run());
        Link { tx, live }
    }
    pub fn want(&self, on: bool) {
        let _ = self.tx.send(Cmd::Want(on));
    }
    pub fn go(&self, line: String) {
        let _ = self.tx.send(Cmd::Go(line));
    }
    /// الأوامر اللي ما تشتغل إلا باختصار: البلوقن يحطها في اختصارات دسكورد لحاله
    pub fn binds(&self, l: Vec<String>) {
        let _ = self.tx.send(Cmd::Binds(l));
    }
    pub fn live(&self) -> Live {
        self.live.lock().map(|l| l.clone()).unwrap_or_default()
    }
}

/// اسم الخط. نسخة التجربة لها خطها، فما يجيها دسكورد الشخص ولا تعطل برنامجه
fn name() -> Option<String> {
    let n = r"\\.\pipe\inizio-xlr-deck";
    if std::env::var_os("WXLR_DATA").is_none() && !cfg!(test) {
        return Some(n.into());
    }
    std::env::var("WXLR_DC").ok().map(|t| format!("{n}{t}"))
}

struct Pipe(HANDLE);
unsafe impl Send for Pipe {}
impl Drop for Pipe {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}
impl Pipe {
    fn new(name: &str, first: bool) -> Option<Pipe> {
        // ما ينفتح من كمبيوتر ثاني، وأول واحد يفتحه لازم نكون حنا
        let open = PIPE_ACCESS_DUPLEX | if first { FILE_FLAG_FIRST_PIPE_INSTANCE } else { Default::default() };
        let h = unsafe { CreateNamedPipeW(&HSTRING::from(name), open, PIPE_TYPE_BYTE | PIPE_NOWAIT | PIPE_REJECT_REMOTE_CLIENTS, 8, 1 << 15, 1 << 15, 0, None) };
        (!h.is_invalid()).then_some(Pipe(h))
    }
    /// دخل أحد؟
    fn met(&self) -> bool {
        unsafe { ConnectNamedPipe(self.0, None).is_ok() || GetLastError() == ERROR_PIPE_CONNECTED }
    }
    /// اللي وصل. None = راح
    fn read(&self) -> Option<Vec<u8>> {
        let (mut n, mut got) = (0u32, 0u32);
        unsafe { PeekNamedPipe(self.0, None, 0, None, Some(&mut n), None).ok()? };
        if n == 0 {
            return Some(vec![]);
        }
        let mut b = vec![0u8; n.min(1 << 15) as usize];
        unsafe { ReadFile(self.0, Some(&mut b), Some(&mut got), None).ok()? };
        b.truncate(got as usize);
        Some(b)
    }
    fn born(&self) -> u64 {
        let (mut pid, mut t) = (0u32, [FILETIME::default(); 4]);
        let [a, b, c, d] = &mut t;
        unsafe {
            let _ = GetNamedPipeClientProcessId(self.0, &mut pid);
            let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return 0 };
            let _ = GetProcessTimes(h, a, b, c, d);
            let _ = CloseHandle(h);
        }
        ((t[0].dwHighDateTime as u64) << 32 | t[0].dwLowDateTime as u64).saturating_sub(116_444_736_000_000_000) / 10_000
    }
    fn say(&self, line: &str) -> bool {
        let b = format!("{line}\n");
        let mut n = 0u32;
        unsafe { WriteFile(self.0, Some(b.as_bytes()), Some(&mut n), None).is_ok() && n as usize == b.len() }
    }
}
/// دسكورد متصل
struct Side {
    p: Pipe,
    held: Vec<u8>,
    /// متى انفتح دسكورد (ms من 1970)
    born: u64,
    l: Live,
}
struct Work {
    rx: Receiver<Cmd>,
    live: Arc<Mutex<Live>>,
    out: Box<dyn Fn(Note) + Send>,
    all: Vec<Side>,
    /// اللي ينتظر أحد يتصل
    open: Option<Pipe>,
    binds: Vec<String>,
    /// آخر أمر أرسلناه: رسالته تطلع لما يصير فعلاً
    mine: Option<(String, Instant)>,
    name: Option<String>,
    first: bool,
}
impl Work {
    fn run(mut self) {
        let mut want = false;
        loop {
            let wait = match (want && self.name.is_some(), self.all.is_empty()) {
                (false, _) => None,
                (_, true) => Some(200),
                _ => Some(12),
            };
            let m = match wait {
                None => self.rx.recv().map_err(|_| RecvTimeoutError::Disconnected),
                Some(ms) => self.rx.recv_timeout(Duration::from_millis(ms)),
            };
            match m {
                Ok(Cmd::Want(on)) => {
                    want = on;
                    if !on {
                        self.all.clear();
                        self.open = None;
                        self.first = true;
                        self.tell();
                    }
                }
                Ok(Cmd::Go(v)) => self.go(v),
                Ok(Cmd::Binds(b)) => {
                    if b != self.binds {
                        self.binds = b;
                        for l in &self.binds {
                            self.all.iter().for_each(|s| _ = s.p.say(l));
                        }
                    }
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(_) => return,
            }
            if want {
                self.look();
            }
        }
    }
    fn look(&mut self) {
        let Some(name) = self.name.clone() else { return };
        if self.open.is_none() && self.all.len() < 4 {
            self.open = Pipe::new(&name, self.first);
            self.first &= self.open.is_none();
        }
        if self.open.as_ref().is_some_and(|p| p.met()) {
            if let Some(p) = self.open.take() {
                self.binds.iter().for_each(|l| _ = p.say(l));
                self.all.push(Side { born: p.born(), p, held: vec![], l: Live { up: true, ..Default::default() } });
            }
        }
        let mut news = vec![];
        self.all.retain_mut(|s| {
            let Some(b) = s.p.read() else { return false };
            s.held.extend(b);
            while let Some(i) = s.held.iter().position(|c| *c == b'\n') {
                let l = String::from_utf8_lossy(&s.held.drain(..=i).collect::<Vec<_>>()[..i]).into_owned();
                if let Some(v) = l.strip_prefix("state\t") {
                    s.l = Live { soon: std::mem::take(&mut s.l.soon), ..Live::read(v) };
                } else if let Some((k, at)) = l.strip_prefix("bound\t").and_then(|v| v.split_once('\t')) {
                    // الاختصار انضاف وهو مفتوح: دسكورد يقراها بس لما ينفتح
                    if let Some(k) = deck::bound(k) {
                        s.l.soon.retain(|x| *x != k);
                        if at.parse::<u64>().is_ok_and(|t| t > s.born) {
                            s.l.soon.push(k);
                        }
                    }
                } else if let Some(v) = l.strip_prefix("did\t") {
                    news.push(v.split('\t').next().unwrap_or("").to_string());
                }
            }
            s.held.len() < 1 << 16
        });
        // ما ضبط: يقول ليش
        if let Some(why) = news.first() {
            let a = match why.as_str() {
                "room" => "droom",
                "old" => "dold",
                "cam" => "dnocam",
                _ => "derr",
            };
            self.mine = None;
            self.say(json!({"a": a, "bad": true}));
        }
        self.tell();
    }
    /// اللي داخل روم أول، وإلا أول واحد متصل
    fn best(&self) -> Option<&Side> {
        self.all.iter().find(|s| s.l.room).or(self.all.first())
    }
    fn tell(&mut self) {
        let now = self.best().map(|s| s.l.clone()).unwrap_or_default();
        let was = self.live.lock().map(|l| l.clone()).unwrap_or_default();
        if now == was {
            return;
        }
        if let Ok(mut l) = self.live.lock() {
            *l = now.clone();
        }
        (self.out)(Note::Live);
        // الرسالة تطلع بس لأمر جاي من زرنا، ولما يصير فعلاً
        let Some((v, t)) = &self.mine else { return };
        let done = match v.split('\t').next().unwrap_or("") {
            _ if t.elapsed() > Duration::from_secs(4) => Some(None),
            "mute" if now.mute != was.mute => Some(Some(("dmute", !now.mute))),
            "deaf" if now.deaf != was.deaf => Some(Some(("ddeaf", !now.deaf))),
            "share" if now.share && now.src != was.src => Some(Some(("dshare", false))),
            "share" | "stop" if was.share && !now.share => Some(Some(("dshare", true))),
            "cam" if now.cam != was.cam => Some(Some(("dcam", !now.cam))),
            "leave" if was.room && !now.room => Some(Some(("dleave", false))),
            _ => None,
        };
        if let Some(d) = done {
            // تبديل الشير: يقفل القديم أول ثم يفتح الجديد، فما نقول «تقفل» وهو بيرجع
            if matches!(d, Some(("dshare", true))) && v.starts_with("share") {
                return;
            }
            self.mine = None;
            if let Some((a, off)) = d {
                self.say(json!({"a": a, "off": off}));
            }
        }
    }
    fn say(&self, v: serde_json::Value) {
        (self.out)(Note::Osd(v));
    }
    fn go(&mut self, v: String) {
        let ok = self.best().is_some_and(|s| s.p.say(&v));
        if ok {
            self.mine = Some((v, Instant::now()));
        } else {
            self.say(json!({"a": "dneed", "bad": true}));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};

    #[test]
    fn state_line() {
        assert_eq!(Live::read("1 1 0 0 1 window:12"), Live { up: true, room: true, mute: true, share: true, src: "window:12".into(), ..Default::default() });
        assert_eq!(Live::read(""), Live { up: true, ..Default::default() });
    }

    #[test]
    fn a_discord_connects_and_gets_orders() {
        let name = format!(r"\\.\pipe\inizio-xlr-deck-test-{}", std::process::id());
        let (tx, rx) = channel();
        let (ntx, nrx) = channel();
        let live = Arc::new(Mutex::new(Live::default()));
        let l = Link { tx, live: live.clone() };
        let n = name.clone();
        std::thread::spawn(move || {
            Work { rx, live, out: Box::new(move |x| drop(ntx.send(if let Note::Osd(v) = x { v.to_string() } else { "live".into() }))), all: vec![], open: None, binds: vec![], mine: None, name: Some(n), first: true }.run()
        });
        l.go("mute".into());
        let next = || nrx.recv_timeout(Duration::from_secs(3)).unwrap();
        assert!(next().contains("dneed"), "nobody there");
        l.binds(vec!["bind\tf18\tSAVE_CLIP".into()]);
        l.want(true);
        let t = Instant::now();
        let mut c = loop {
            match std::fs::OpenOptions::new().read(true).write(true).open(&name) {
                Ok(c) => break c,
                Err(_) if t.elapsed() < Duration::from_secs(3) => std::thread::sleep(Duration::from_millis(20)),
                Err(e) => panic!("{e}"),
            }
        };
        let mut get = |c: &mut std::fs::File| {
            let mut b = [0u8; 1];
            let mut s = Vec::new();
            while b[0] != b'\n' {
                c.read_exact(&mut b).unwrap();
                s.push(b[0]);
            }
            String::from_utf8(s).unwrap().trim().to_string()
        };
        assert_eq!(get(&mut c), "bind\tf18\tSAVE_CLIP");
        assert_eq!(next(), "live");
        c.write_all(b"bound\tf18\t99999999999999\n").unwrap();
        assert_eq!(next(), "live");
        assert_eq!(l.live().soon, ["clip"], "added while it was open");
        c.write_all(b"bound\tf18\t1000\n").unwrap();
        assert_eq!(next(), "live");
        assert!(l.live().soon.is_empty(), "there before it opened");
        c.write_all(b"hi\t1\t5\nstate\t1 0 0 0 0 \n").unwrap();
        assert_eq!(next(), "live");
        assert!(l.live().up && l.live().room && !l.live().mute);
        l.go("mute".into());
        assert_eq!(get(&mut c), "mute");
        c.write_all(b"state\t1 1 0 0 0 \n").unwrap();
        assert_eq!(next(), "live");
        assert_eq!(next(), r#"{"a":"dmute","off":false}"#);
        c.write_all(b"state\t1 0 0 0 0 \n").unwrap();
        assert_eq!(next(), "live");
        assert!(nrx.recv_timeout(Duration::from_millis(80)).is_err(), "not from our button: no message");
        l.go("share\twindow:5".into());
        assert_eq!(get(&mut c), "share\twindow:5");
        c.write_all(b"did\troom\n").unwrap();
        assert!(next().contains("droom"));
        drop(c);
        assert_eq!(next(), "live");
        assert_eq!(l.live(), Live::default());
        l.want(false);
    }
}
