// الأغنية توطى لحالها لما يتكلم الشخص أو أحد معه، وترجع إذا سكتوا. خيار تحت جدول التوجيه، مطفي لين يشغّله الشخص.
//
// ننزّل مستوى القناة نفسها في ويندوز مو فيدر الجهاز: كذا الفيدر ما يتحرك في الكبير، وتوطى عند كل اللي يسمعونها.
// صوت الشخص من مقياس المايك في الجهاز، وصوت اللي معه من قناة Chat (أي برنامج عليها) ومن برامج المكالمات لو كانت على غيرها.
use crate::engine::Msg;
use crate::sys;
use crate::voice::active;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, VecDeque};
use std::ffi::c_void;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::core::{Interface, PWSTR};
use windows::Win32::Foundation::{CloseHandle, S_OK};
use windows::Win32::Media::Audio::Endpoints::{IAudioEndpointVolume, IAudioMeterInformation};
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Set {
    pub on: bool,
    pub me: bool,     // إذا تكلم هو
    pub them: bool,   // إذا تكلم اللي معه
    pub music: bool,  // القنوات اللي توطى
    pub system: bool,
}
impl Default for Set {
    fn default() -> Self {
        Set { on: false, me: true, them: true, music: true, system: false }
    }
}
/// كم تنزل (ديسيبل): خفيفة مرة وما تختفي. صاحب البرنامج جرّب 28- وطلب أوطى، ويبيها ثابتة بدون عداد
const DEPTH: f32 = -34.0;

const LINES: [&str; 2] = ["Music", "System"];
/// تبقى واطية شوي بعد آخر كلمة، عشان ما تطلع وتنزل بين كل كلمتين
const HOLD: Duration = Duration::from_millis(900);
/// كم تاخذ لين توطى، وكم لين ترجع
const DOWN: f32 = 0.18;
const UP: f32 = 0.7;
const NONE: f32 = -100.0;

/// يسمع قناة Chat: لازم يعلى عن الضجة الثابتة اللي حوله، ومو بس طقة وحدة.
/// مقياس ويندوز يبقى على آخر صوت عُشر ثانية، فالطقة القصيرة تبان أطول من حقيقتها
struct Ear {
    floor: f32,
    hot: f32,
}
impl Ear {
    const MIN: f32 = -50.0;
    const OVER: f32 = 8.0;
    const NEED: f32 = 0.17;
    fn new() -> Ear {
        Ear { floor: -60.0, hot: 0.0 }
    }
    /// `low`: الأغنية واطية من قبل، فيكفي صوت قصير عشان تبقى
    fn hear(&mut self, db: f32, dt: f32, low: bool) -> bool {
        let db = db.max(-60.0);
        if db < self.floor {
            self.floor += (db - self.floor) * (10.0 * dt).min(1.0);
        } else {
            self.floor = (self.floor + 1.5 * dt).min(db);
        }
        let up = db > Self::MIN.max(self.floor + Self::OVER);
        self.hot = if up { (self.hot + dt).min(Self::NEED + 0.06) } else { (self.hot - dt).max(0.0) };
        self.hot >= if low { 0.05 } else { Self::NEED }
    }
}

/// يسمع المايك. مقياس الجهاز يعطي لقطات متراقصة: مايك حساس وصاحبه ساكت يقفز بين 50- و 30-، فالقفزة لحالها مو كلام.
/// نمشي على المتوسط، ونقارنه بضجة الغرفة نفسها اللي نتعلمها وهو ساكت. مضبوطة على قياس مايك حقيقي
pub struct Talk {
    avg: f32, // القوة، مو ديسيبل
    quiet: VecDeque<f32>,
    room: f32,
    hot: f32,
    age: f32,
    long: f32, // من متى والأغنية واطية
    put: f32,
    calc: f32,
}
impl Talk {
    const TAU: f32 = 0.25;
    const OVER: f32 = 9.0;
    const CAP: f32 = 5.0; // طقة الكيبورد العالية ما تنحسب أكثر من كذا فوق الحد
    const MIN: f32 = -48.0;
    const NEED: f32 = 0.15;
    /// نتعلم الضجة من آخر 20 ثانية سكوت
    const KEEP: usize = 650;
    pub fn new() -> Talk {
        Talk { avg: 0.0, quiet: VecDeque::new(), room: -45.0, hot: 0.0, age: 0.0, long: 0.0, put: 0.0, calc: 0.0 }
    }
    /// ضجة الغرفة، بعد ما نسمع منها كم قراءة
    pub fn room(&self, few: usize) -> Option<f32> {
        (self.quiet.len() >= few && self.age > 1.5).then_some(self.room)
    }
    pub fn hear(&mut self, db: f32, dt: f32, low: bool) -> bool {
        // مكتوم أو ما فيه قراءة
        if db <= NONE {
            (self.avg, self.hot, self.long) = (0.0, 0.0, 0.0);
            return false;
        }
        let limit = (self.room + Self::OVER).max(Self::MIN);
        let p = 10f32.powf(if self.age > 1.0 { db.min(limit + Self::CAP) } else { db } / 10.0);
        self.avg = if self.avg == 0.0 { p } else { self.avg + (p - self.avg) * (1.0 - (-dt / Self::TAU).exp()) };
        let a = 10.0 * self.avg.log10();
        self.age += dt;
        self.long = if low { self.long + dt } else { 0.0 };
        // صوت ما وقف دقيقة كاملة مو كلام: مكيف أو مروحة اشتغلت، فنتعلمه
        self.put += dt;
        if self.put >= 0.03 && (!low || self.long > 60.0) {
            self.put = 0.0;
            self.quiet.push_back(a);
            if self.quiet.len() > Self::KEEP {
                self.quiet.pop_front();
            }
        }
        self.calc += dt;
        if self.calc >= 0.25 && self.quiet.len() > 10 {
            self.calc = 0.0;
            let mut v: Vec<f32> = self.quiet.iter().copied().collect();
            v.sort_by(f32::total_cmp);
            self.room = v[v.len() / 2].min(-30.0);
        }
        self.hot = if a > limit { (self.hot + dt).min(Self::NEED + 0.03) } else { (self.hot - dt).max(0.0) };
        self.age > 1.5 && self.hot >= if low { 0.05 } else { Self::NEED }
    }
}
/// خطوة وحدة ناحية المستوى المطلوب (بالديسيبل)
fn step(g: f32, want: f32, dt: f32) -> f32 {
    let d = DEPTH.abs() * dt;
    if g > want { (g - d / DOWN).max(want) } else { (g + d / UP).min(want) }
}

// ---------- مستوى القنوات قبل ما نوطيها ----------
/// لو طفى الكمبيوتر أو طاح البرنامج والأغنية واطية، يبقى المستوى الأصلي هنا ونرجّعه أول ما نشتغل
type Kept = BTreeMap<String, f32>;
fn file() -> PathBuf {
    sys::data().join("levels.json")
}
fn kept() -> Kept {
    std::fs::read(file()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}
fn keep(k: &Kept) {
    if k.is_empty() {
        let _ = std::fs::remove_file(file());
    } else {
        crate::state::write_kept(&file(), &serde_json::to_vec(k).unwrap_or_default());
    }
}

unsafe fn line_dev(en: &IMMDeviceEnumerator, want: &str) -> Option<IMMDevice> {
    // تجربة على قناة ما أحد يسمعها (نسخة المطور بس): WXLR_DUCK = Chat>Game,Music>Sample
    #[cfg(debug_assertions)]
    if let Ok(m) = std::env::var("WXLR_DUCK") {
        let to = m.split(',').filter_map(|x| x.split_once('>')).find(|x| x.0 == want)?.1;
        return active(en, eRender, to);
    }
    active(en, eRender, want)
}
unsafe fn id_of(d: &IMMDevice) -> Option<String> {
    let p = d.GetId().ok()?;
    let s = p.to_string().ok();
    CoTaskMemFree(Some(p.0 as *const c_void));
    s
}
struct Line {
    id: String,
    vol: IAudioEndpointVolume,
    base: f32,
    last: f32, // آخر مستوى حطيناه
    g: f32,    // كم موطينها الحين
    low: f32,
}
impl Line {
    unsafe fn open(en: &IMMDeviceEnumerator, want: &str, back: &mut Kept) -> Option<Line> {
        let d = line_dev(en, want)?;
        let id = id_of(&d)?;
        let vol: IAudioEndpointVolume = d.Activate(CLSCTX_ALL, None).ok()?;
        let (mut low, mut top, mut inc) = (-96.0, 0.0, 0.0);
        let _ = vol.GetVolumeRange(&mut low, &mut top, &mut inc);
        if let Some(b) = back.remove(&id) {
            // بقت واطية من المرة اللي فاتت
            if vol.GetMasterVolumeLevel().is_ok_and(|c| c < b - 0.5) {
                let _ = vol.SetMasterVolumeLevel(b.clamp(low, top), std::ptr::null());
            }
        }
        let base = vol.GetMasterVolumeLevel().ok()?;
        Some(Line { id, vol, base, last: base, g: 0.0, low })
    }
    /// غيّره الشخص بنفسه من ويندوز: ناخذ اختياره ونكمل عليه. يرجع صح لو تغيّر الأساس
    unsafe fn look(&mut self) -> windows::core::Result<bool> {
        let c = self.vol.GetMasterVolumeLevel()?;
        if (c - self.last).abs() < 0.3 {
            return Ok(false);
        }
        self.base = (c - self.g).min(0.0);
        self.last = c;
        Ok(true)
    }
    unsafe fn put(&mut self, g: f32) -> windows::core::Result<()> {
        // بعد ما ينجح بس: لو راحت القناة بآخر خطوة وهي راجعة، تبقى محسوبة موطية
        self.vol.SetMasterVolumeLevel((self.base + g).max(self.low), std::ptr::null())?;
        self.g = g;
        self.last = self.vol.GetMasterVolumeLevel()?;
        Ok(())
    }
}

/// القناة راحت: لو كانت موطية يبقى مستواها الأصلي محفوظ لين ترجع
fn leave(l: &mut Option<Line>, back: &mut Kept) {
    if let Some(x) = l.take().filter(|x| x.g != 0.0) {
        back.insert(x.id, x.base);
    }
}

/// برامج المكالمات اللي نعرف إن صوتها كلام ناس، لو كانت على غير قناة Chat
const TALK: [&str; 12] = ["discord", "teamspeak", "ts3client", "mumble", "zoom", "teams", "skype", "telegram", "whatsapp", "guilded", "signal", "webex"];
unsafe fn exe(pid: u32) -> String {
    let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return String::new() };
    let (mut b, mut n) = ([0u16; 1024], 1024u32);
    let r = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n);
    let _ = CloseHandle(h);
    if r.is_err() {
        return String::new();
    }
    let p = String::from_utf16_lossy(&b[..n as usize]).to_lowercase();
    p.rsplit('\\').next().unwrap_or("").to_string()
}
/// برنامج مكالمات على غير قناة Chat
struct Far {
    own: IAudioMeterInformation,
    line: IAudioMeterInformation,
    rest: Vec<IAudioMeterInformation>, // البرامج الثانية على نفس القناة
}
/// كم من اللي نسمعه صوت البرنامج نفسه. البرنامج اللي يلتقط صوت القناة (مشاركة صوت، بلوقن «صوت صافي») يطلع في ويندوز كأنه
/// يشغّل عليها، ومقياسه نسخة من القناة كلها: الأغنية نفسها كانت تنحسب كلام
fn voice(own: f32, line: f32, rest: f32) -> f32 {
    if rest > 0.001 && (line - own).abs() <= line * 0.02 { 0.0 } else { own }
}
#[derive(Default)]
struct Ears {
    chat: Option<IAudioMeterInformation>,
    far: Vec<Far>,
}
impl Ears {
    unsafe fn peak(&self) -> f32 {
        let p = |m: &IAudioMeterInformation| m.GetPeakValue().unwrap_or(0.0);
        let far = self.far.iter().map(|f| voice(p(&f.own), p(&f.line), f.rest.iter().map(p).fold(0.0, f32::max)));
        far.fold(self.chat.as_ref().map_or(0.0, p), f32::max)
    }
}
/// البرامج اللي على القناة: اسمها، وهل صوتها شغّال الحين، ومقياسها
unsafe fn on_line(d: &IMMDevice) -> Vec<(String, bool, IAudioMeterInformation)> {
    let mut v = vec![];
    let Some(l) = d.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None).ok().and_then(|m| m.GetSessionEnumerator().ok()) else { return v };
    for k in 0..l.GetCount().unwrap_or(0) {
        let Ok(s) = l.GetSession(k).and_then(|s| s.cast::<IAudioSessionControl2>()) else { continue };
        let st = s.GetState().unwrap_or(AudioSessionStateExpired);
        let pid = s.GetProcessId().unwrap_or(0);
        if st == AudioSessionStateExpired {
            continue;
        }
        let Ok(m) = s.cast::<IAudioMeterInformation>() else { continue };
        let name = if pid == 0 || s.IsSystemSoundsSession() == S_OK { String::new() } else { exe(pid) };
        v.push((name, st == AudioSessionStateActive, m));
    }
    v
}
fn calls(e: &str) -> bool {
    TALK.iter().any(|t| e.starts_with(t) || e.contains(&format!("{t}.")))
}
unsafe fn ears(en: &IMMDeviceEnumerator) -> Ears {
    let mut v = Ears::default();
    let mut here = vec![];
    if let Some(d) = line_dev(en, "Chat") {
        v.chat = d.Activate(CLSCTX_ALL, None).ok();
        // اللي معه يطلعون من Chat: أي شي ثاني لنفس البرنامج مو كلامهم
        here = on_line(&d).into_iter().filter(|x| x.1 && calls(&x.0)).map(|x| x.0).collect();
    }
    for n in ["System", "Game", "Music"] {
        let Some(d) = line_dev(en, n) else { continue };
        let all = on_line(&d);
        for (k, (e, _, own)) in all.iter().enumerate() {
            if !calls(e) || here.contains(e) {
                continue;
            }
            let Ok(line) = d.Activate(CLSCTX_ALL, None) else { continue };
            let rest = all.iter().enumerate().filter(|(i, x)| *i != k && x.0 != *e).map(|(_, x)| x.2.clone()).collect();
            v.far.push(Far { own: own.clone(), line, rest });
        }
    }
    v
}

struct Shared {
    stop: AtomicBool,
    set: Mutex<Set>,
    mic: AtomicU32,
    beat: AtomicU32, // يزيد مع كل قراءة للمايك، عشان ما نصدق قراءة قديمة لو انفصل الجهاز
}
pub struct Duck {
    s: Arc<Shared>,
    th: Option<std::thread::JoinHandle<()>>,
}
impl Duck {
    pub fn start(set: Set, tx: Sender<Msg>) -> Duck {
        let s = Arc::new(Shared { stop: AtomicBool::new(false), set: Mutex::new(set), mic: AtomicU32::new(NONE.to_bits()), beat: AtomicU32::new(0) });
        let s2 = s.clone();
        let th = std::thread::Builder::new()
            .name("duck".into())
            .spawn(move || unsafe {
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
                if let Ok(en) = CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL) {
                    run(&en, &s2, &tx);
                }
            })
            .ok();
        Duck { s, th }
    }
    pub fn set(&self, v: Set) {
        *self.s.set.lock().unwrap_or_else(|e| e.into_inner()) = v;
    }
    /// مستوى المايك الحين. المايك المكتوم ما ينحسب كلام
    pub fn mic(&self, db: Option<f32>) {
        self.s.mic.store(db.unwrap_or(NONE).to_bits(), Ordering::Relaxed);
        self.s.beat.fetch_add(1, Ordering::Relaxed);
    }
}
impl Drop for Duck {
    fn drop(&mut self) {
        self.s.stop.store(true, Ordering::SeqCst);
        if let Some(t) = self.th.take() {
            let _ = t.join();
        }
    }
}

unsafe fn run(en: &IMMDeviceEnumerator, s: &Shared, tx: &Sender<Msg>) {
    let mut back = kept();
    let mut lines: [Option<Line>; 2] = [None, None];
    let mut meters = Ears::default();
    let mut fresh: Option<Instant> = None;
    let (mut me, mut them) = (Talk::new(), Ear::new());
    let (mut beat, mut beat_t) = (0u32, Instant::now());
    let mut until: Option<Instant> = None;
    let mut low = false;
    let mut last = Instant::now();
    #[cfg(debug_assertions)]
    let (t0, mut log) = (Instant::now(), std::env::var("WXLR_DUCKLOG").ok().and_then(|p| std::fs::File::create(p).ok()));
    let save = |l: &[Option<Line>; 2], back: &Kept| {
        let mut k = back.clone();
        k.extend(l.iter().flatten().map(|x| (x.id.clone(), x.base)));
        keep(&k);
    };
    while !s.stop.load(Ordering::SeqCst) {
        let now = Instant::now();
        let dt = now.duration_since(last).as_secs_f32().min(0.2);
        last = now;
        let set = s.set.lock().unwrap_or_else(|e| e.into_inner()).clone();
        // القنوات تختفي وترجع مع الجهاز، والبرامج تفتح وتقفل
        if fresh.is_none_or(|t| now.duration_since(t) >= Duration::from_secs(3)) {
            fresh = Some(now);
            meters = ears(en);
            let mut new = false;
            for (l, n) in lines.iter_mut().zip(LINES) {
                match l.as_mut().map(|x| x.look()) {
                    Some(Ok(c)) => new |= c,
                    _ => {
                        // راحت وهي واطية: مستواها الأصلي ينحفظ أول، وإلا ترجع ونحسب الواطي هو الأصلي
                        leave(l, &mut back);
                        *l = Line::open(en, n, &mut back);
                        new |= l.is_some();
                    }
                }
            }
            if new {
                save(&lines, &back);
            }
        }
        // مين يتكلم؟
        let b = s.beat.load(Ordering::Relaxed);
        if b != beat {
            (beat, beat_t) = (b, now);
        }
        let mic = if beat_t.elapsed() < Duration::from_millis(500) { f32::from_bits(s.mic.load(Ordering::Relaxed)) } else { NONE };
        let pk = meters.peak();
        let a = me.hear(mic, dt, low);
        let c = them.hear(if pk > 0.0 { 20.0 * pk.log10() } else { NONE }, dt, low);
        if (a && set.me) || (c && set.them) {
            until = Some(now + HOLD);
        }
        let talk = until.is_some_and(|t| now < t);
        // قياس (نسخة المطور بس): أرقام المستويات، بدون أي صوت
        #[cfg(debug_assertions)]
        if let Some(f) = &mut log {
            use std::io::Write;
            let m = lines[0].as_ref().and_then(|l| en.GetDevice(&windows::core::HSTRING::from(&l.id)).ok()).and_then(|d| d.Activate::<IAudioMeterInformation>(CLSCTX_ALL, None).ok()).and_then(|m| m.GetPeakValue().ok()).unwrap_or(0.0);
            let _ = writeln!(f, "{:.3} {:.1} {:.1} {:.5} {:.5} {} {} {}", t0.elapsed().as_secs_f32(), mic, me.room, pk, m, a as u8, c as u8, talk as u8);
        }
        if talk != low {
            low = talk;
            let _ = tx.send(Msg::Duck(low));
        }
        let mut moving = false;
        for (l, on) in lines.iter_mut().zip([set.music, set.system]) {
            let Some(x) = l else { continue };
            let want = if talk && on { DEPTH } else { 0.0 };
            if x.g == want {
                continue;
            }
            moving = true;
            // القناة راحت (انفصل الجهاز): مستواها محفوظ ويرجع معها
            let r = x.look().and_then(|_| x.put(step(x.g, want, dt)));
            if r.is_err() {
                leave(l, &mut back);
            }
        }
        std::thread::sleep(Duration::from_millis(if moving { 10 } else { 30 }));
    }
    for x in lines.iter_mut().flatten() {
        if x.g != 0.0 && (x.look().is_err() || x.put(0.0).is_err()) {
            back.insert(x.id.clone(), x.base);
        }
    }
    keep(&back);
    if low {
        let _ = tx.send(Msg::Duck(false));
    }
}

/// أول ما يشتغل البرنامج والخيار مطفي: لو بقت قناة واطية من قبل نرجّعها
pub fn mend() {
    if !file().exists() {
        return;
    }
    let _ = std::thread::Builder::new().name("levels".into()).spawn(|| unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let Ok(en) = CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL) else { return };
        for _ in 0..20 {
            let mut k = kept();
            if k.is_empty() {
                return;
            }
            let n = k.len();
            for l in LINES {
                let _ = Line::open(&en, l, &mut k);
            }
            if k.len() != n {
                keep(&k);
            }
            std::thread::sleep(Duration::from_secs(3));
        }
    });
}

/// ضجة مثل اللي يعطيها الجهاز مع مايك حساس: متوسطها ثابت وقراءاتها متراقصة
#[cfg(test)]
pub fn noise(level: f32) -> impl FnMut() -> f32 {
    let mut x = 0x2545_f491u32;
    move || {
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        let u = (x as f32 / u32::MAX as f32).clamp(0.001, 0.999);
        level + 10.0 * (-u.ln()).log10()
    }
}

#[cfg(test)]
mod tests {
    use super::{noise as room, *};
    use windows::core::{implement, BOOL, GUID};
    use windows::Win32::Media::Audio::Endpoints::*;

    /// قناة وهمية: مستوى، وهل الجهاز موصول
    #[implement(IAudioEndpointVolume)]
    struct Pretend(Arc<(AtomicU32, AtomicBool)>);
    impl Pretend_Impl {
        fn up(&self) -> windows::core::Result<()> {
            if self.0 .1.load(Ordering::SeqCst) { Ok(()) } else { Err(windows::Win32::Foundation::E_FAIL.into()) }
        }
    }
    impl IAudioEndpointVolume_Impl for Pretend_Impl {
        fn RegisterControlChangeNotify(&self, _: windows::core::Ref<IAudioEndpointVolumeCallback>) -> windows::core::Result<()> { Ok(()) }
        fn UnregisterControlChangeNotify(&self, _: windows::core::Ref<IAudioEndpointVolumeCallback>) -> windows::core::Result<()> { Ok(()) }
        fn GetChannelCount(&self) -> windows::core::Result<u32> { Ok(2) }
        fn SetMasterVolumeLevel(&self, v: f32, _: *const GUID) -> windows::core::Result<()> {
            self.up().map(|_| self.0 .0.store(v.to_bits(), Ordering::SeqCst))
        }
        fn SetMasterVolumeLevelScalar(&self, _: f32, _: *const GUID) -> windows::core::Result<()> { Ok(()) }
        fn GetMasterVolumeLevel(&self) -> windows::core::Result<f32> {
            self.up().map(|_| f32::from_bits(self.0 .0.load(Ordering::SeqCst)))
        }
        fn GetMasterVolumeLevelScalar(&self) -> windows::core::Result<f32> { Ok(1.0) }
        fn SetChannelVolumeLevel(&self, _: u32, _: f32, _: *const GUID) -> windows::core::Result<()> { Ok(()) }
        fn SetChannelVolumeLevelScalar(&self, _: u32, _: f32, _: *const GUID) -> windows::core::Result<()> { Ok(()) }
        fn GetChannelVolumeLevel(&self, _: u32) -> windows::core::Result<f32> { Ok(0.0) }
        fn GetChannelVolumeLevelScalar(&self, _: u32) -> windows::core::Result<f32> { Ok(1.0) }
        fn SetMute(&self, _: BOOL, _: *const GUID) -> windows::core::Result<()> { Ok(()) }
        fn GetMute(&self) -> windows::core::Result<BOOL> { Ok(false.into()) }
        fn GetVolumeStepInfo(&self, _: *mut u32, _: *mut u32) -> windows::core::Result<()> { Ok(()) }
        fn VolumeStepUp(&self, _: *const GUID) -> windows::core::Result<()> { Ok(()) }
        fn VolumeStepDown(&self, _: *const GUID) -> windows::core::Result<()> { Ok(()) }
        fn QueryHardwareSupport(&self) -> windows::core::Result<u32> { Ok(0) }
        fn GetVolumeRange(&self, _: *mut f32, _: *mut f32, _: *mut f32) -> windows::core::Result<()> { Ok(()) }
    }
    /// انفصل الجهاز والأغنية واطية: مستواها الأصلي محفوظ، في أي لحظة انفصل. وقناة ما وطيناها ما نحفظ لها شي
    #[test]
    fn unplugged_while_low() {
        let hw = Arc::new((AtomicU32::new((-6f32).to_bits()), AtomicBool::new(true)));
        let line = || Some(Line { id: "m".into(), vol: Pretend(hw.clone()).into(), base: -6.0, last: -6.0, g: 0.0, low: -96.0 });
        let plug = |on| hw.1.store(on, Ordering::SeqCst);
        unsafe {
            // ثابتة وهي واطية
            let (mut l, mut back) = (line(), Kept::new());
            l.as_mut().unwrap().put(DEPTH).unwrap();
            plug(false);
            assert!(l.as_mut().unwrap().look().is_err());
            leave(&mut l, &mut back);
            assert!(l.is_none() && back.get("m") == Some(&-6.0));
            // بآخر خطوة وهي راجعة
            plug(true);
            hw.0.store((-6f32).to_bits(), Ordering::SeqCst);
            let (mut l, mut back) = (line(), Kept::new());
            l.as_mut().unwrap().put(-1.0).unwrap();
            plug(false);
            assert!(l.as_mut().unwrap().put(0.0).is_err());
            leave(&mut l, &mut back);
            assert_eq!(back.get("m"), Some(&-6.0));
            // ما وطيناها
            let (mut l, mut back) = (line(), Kept::new());
            leave(&mut l, &mut back);
            assert!(l.is_none() && back.is_empty());
        }
    }
    const DT: f32 = 0.031;
    /// يمشّي أصوات على الأذن، ويرجع كم من الوقت الأغنية واطية (نفس انتظار البرنامج)، ومتى وطت أول مرة
    fn low(mut hear: impl FnMut(f32, bool) -> bool, secs: f32, f: impl FnMut(f32) -> f32) -> (f32, Option<f32>) {
        let (mut f, n) = (f, (secs / DT) as usize);
        let (mut until, mut is, mut on, mut first) = (-1.0, false, 0, None);
        for i in 0..n {
            let t = i as f32 * DT;
            if hear(f(t), is) {
                until = t + HOLD.as_secs_f32();
            }
            is = t < until;
            on += is as usize;
            if is && first.is_none() {
                first = Some(t);
            }
        }
        (on as f32 / n as f32, first)
    }
    fn mix(a: f32, b: f32) -> f32 {
        10.0 * (10f32.powf(a / 10.0) + 10f32.powf(b / 10.0)).log10()
    }
    /// كلام: مقاطع وبينها فراغات
    fn voice(t: f32, level: f32) -> f32 {
        if (t * 3.7).fract() < 0.62 && (t * 0.6).fract() < 0.85 { level } else { -90.0 }
    }

    #[test]
    fn a_noisy_room_is_not_talk() {
        for level in [-70.0, -55.0, -39.0, -34.0] {
            let (mut e, mut r) = (Talk::new(), room(level));
            let (l, _) = low(|d, w| e.hear(d, DT, w), 120.0, |_| r());
            assert!(l < 0.03, "{level}: {l}");
        }
    }
    #[test]
    fn talk_over_the_room_is_caught_and_kept() {
        for level in [-25.0, -18.0, -8.0] {
            let (mut e, mut r) = (Talk::new(), room(-39.0));
            low(|d, w| e.hear(d, DT, w), 20.0, |_| r());
            let (l, first) = low(|d, w| e.hear(d, DT, w), 40.0, |t| mix(r(), voice(t, level)));
            assert!(l > 0.95 && first.unwrap() < 0.6, "{level}: {l} {first:?}");
            // سكت: ترجع
            let (l, _) = low(|d, w| e.hear(d, DT, w), 10.0, |_| r());
            assert!(l < 0.16, "{level}: {l}");
        }
    }
    #[test]
    fn keys_on_the_keyboard_are_not_talk() {
        let (mut e, mut r) = (Talk::new(), room(-41.0));
        let (l, _) = low(|d, w| e.hear(d, DT, w), 60.0, |t| if (t * 4.3).fract() < 0.17 { -18.0 } else { r() });
        assert!(l < 0.05, "{l}");
    }
    #[test]
    fn a_closed_mic_is_not_talk() {
        let mut e = Talk::new();
        assert_eq!(low(|d, w| e.hear(d, DT, w), 10.0, |_| NONE).0, 0.0);
    }
    #[test]
    fn others_are_heard_but_not_a_tick() {
        let mut e = Ear::new();
        assert_eq!(low(|d, w| e.hear(d, DT, w), 5.0, |_| NONE).0, 0.0);
        assert_eq!(low(|d, w| e.hear(d, DT, w), 3.0, |t| if t < 0.12 { -10.0 } else { NONE }).0, 0.0);
        let (l, first) = low(|d, w| e.hear(d, DT, w), 60.0, |t| voice(t, -20.0));
        assert!(l > 0.97 && first.unwrap() < 0.3, "{l} {first:?}");
        // مروحة عند واحد من اللي معه: بعد شوي ما تنحسب
        low(|d, w| e.hear(d, DT, w), 25.0, |_| -38.0);
        assert_eq!(low(|d, w| e.hear(d, DT, w), 5.0, |_| -38.0).0, 0.0);
    }
    #[test]
    fn the_song_itself_is_not_talk() {
        // برنامج المكالمات يلتقط القناة: مقياسه هو مقياسها
        assert_eq!(super::voice(0.5, 0.5, 0.5), 0.0);
        assert_eq!(super::voice(0.62, 0.625, 0.4), 0.0);
        // كلام فعلي على نفس القناة، مع الأغنية ولحاله
        assert_eq!(super::voice(0.3, 0.55, 0.4), 0.3);
        assert_eq!(super::voice(0.3, 0.3, 0.0), 0.3);
        assert!(calls("discorddevelopment.exe") && calls("ms-teams.exe") && !calls("chrome.exe") && !calls(""));
    }
    /// يسمع القنوات الحقيقية 20 ثانية، قراءة بس: كم مرة ينحسب كلام
    #[test]
    #[ignore]
    fn ears_now() {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).unwrap();
            let (v, mut e) = (ears(&en), Ear::new());
            let song: Vec<IAudioMeterInformation> = ["Music", "System"].iter().filter_map(|n| line_dev(&en, n)?.Activate(CLSCTX_ALL, None).ok()).collect();
            let (mut n, mut talk, mut chat, mut other) = (0, 0, 0, [0; 2]);
            let t = Instant::now();
            while t.elapsed() < Duration::from_secs(20) {
                let p = v.peak();
                talk += e.hear(if p > 0.0 { 20.0 * p.log10() } else { NONE }, 0.031, false) as u32;
                chat += v.chat.as_ref().is_some_and(|m| m.GetPeakValue().unwrap_or(0.0) > 0.003) as u32;
                for (o, m) in other.iter_mut().zip(&song) {
                    *o += (m.GetPeakValue().unwrap_or(0.0) > 0.003) as u32;
                }
                n += 1;
                std::thread::sleep(Duration::from_millis(30));
            }
            println!("of {n}: talk {talk}, sound on Chat {chat}, on Music and System {other:?}, call programs elsewhere {}", v.far.len());
        }
    }
    /// قياس حقيقي من WXLR_DUCKLOG: WXLR_DUCKREAD=ملف
    #[test]
    #[ignore]
    fn real_numbers() {
        let Ok(p) = std::env::var("WXLR_DUCKREAD") else { return };
        let v: Vec<f32> = std::fs::read_to_string(p).unwrap().lines().filter_map(|l| l.split(' ').nth(1)?.parse().ok()).collect();
        let (mut e, mut i) = (Talk::new(), 0);
        let r = low(|d, w| e.hear(d, DT, w), (v.len() - 1) as f32 * DT, |_| {
            i += 1;
            v[i - 1]
        });
        println!("low {:.1}% of {:.0} s, first {:?}, room {:.1}", r.0 * 100.0, v.len() as f32 * DT, r.1, e.room);
    }
    #[test]
    fn goes_down_fast_and_comes_back_softly() {
        let (mut g, mut n) = (0.0, 0);
        while g != DEPTH {
            g = step(g, DEPTH, 0.01);
            n += 1;
        }
        assert!((15..25).contains(&n), "{n}");
        n = 0;
        while g != 0.0 {
            g = step(g, 0.0, 0.01);
            n += 1;
        }
        assert!((60..80).contains(&n), "{n}");
    }
    #[test]
    fn off_until_asked_and_old_settings_still_read() {
        assert!(!Set::default().on);
        let s: Set = serde_json::from_str(r#"{"on":true,"me":false,"to":20}"#).unwrap();
        assert!(s.on && !s.me && s.them && s.music && !s.system);
    }
}
