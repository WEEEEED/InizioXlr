// الساوند بورد: يشغّل ملفات الصوت على قناة "Sample" في الجهاز (نفس أزرار السامبلر في الـ GoXLR الكبير)
// ويسجّل مقاطع جديدة من مخرج السامبلر أو الستريم أو الشات.
use crate::engine::Msg;
use crate::voice::{self, At, Fx, Res, Stereo};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::core::HSTRING;
use windows::Win32::Media::Audio::*;
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::*;

pub const RATE: u32 = 48000;
const MAX_SECS: usize = 300;
pub const REC_MAX: u64 = 120;
/// «آخر كم ثانية»: أقل وأكثر مدة
pub const BACK: (u16, u16) = (5, 300);
pub const EXTS: [&str; 8] = ["mp3", "wav", "m4a", "aac", "wma", "flac", "ogg", "opus"];
/// كم عمود في رسمة الموجة اللي تطلع في نافذة القص
const WAVE_N: usize = 600;
/// نعومة بداية ونهاية القص عشان ما تطلع طقة (3 ملي ثانية)
const FADE: usize = 144;
/// الصدى يكمل بعد نهاية الصوت لين يهدأ، وأكثر شي 4 ثواني (والفضي 12 لأنه طويل)
const TAIL: usize = RATE as usize * 4;
const LONG: usize = RATE as usize * 12;
/// آخر نص ثانية منه تنزل بهدوء
const LAST: f32 = RATE as f32 / 2.0;
/// هدوء بهذا الطول بعد النهاية = خلص الصدى (أطول من أبعد صدى)
const CALM: usize = RATE as usize * 9 / 10;

// وظيفة زر السامبلر، بنفس ترتيب GoXLR App
/// كل ضغطة تبدأ من جديد، ولو على الزر أكثر من صوت تشغّل اللي بعده
#[allow(dead_code)]
pub const PLAY_NEXT: u8 = 0;
/// الضغطة الثانية توقفه
pub const PLAY_STOP: u8 = 1;
/// الضغطة الثانية تخفته لين يختفي
pub const PLAY_FADE: u8 = 2;
/// يشتغل طول ما هو ماسك الزر، ويوقف (أو يخفت) لما يتركه
pub const STOP_UP: u8 = 3;
pub const FADE_UP: u8 = 4;
/// يعيد نفسه لين الضغطة الثانية
pub const LOOP: u8 = 5;
/// كم ياخذ لين يختفي (نص ثانية)
const OUT: f32 = RATE as f32 * 0.5;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Act {
    Next,
    Stop,
    Fade,
}
/// وش تسوي الضغطة. on: شغال الحين (واللي يخفت ينحسب واقف)، hold: بيوصلنا خبر ترك الزر، وبدونه الضغطة الثانية هي اللي توقف
fn act(mode: u8, on: bool, hold: bool) -> Act {
    match mode {
        PLAY_STOP | LOOP if on => Act::Stop,
        PLAY_FADE if on => Act::Fade,
        STOP_UP if on && !hold => Act::Stop,
        FADE_UP if on && !hold => Act::Fade,
        _ => Act::Next,
    }
}

// ---------- مجلد الأصوات ----------
static DIR: std::sync::RwLock<Option<PathBuf>> = std::sync::RwLock::new(None);
pub fn default_dir() -> PathBuf {
    crate::sys::data().join("sounds")
}
/// المجلد اللي فيه ملفات الخانات والتسجيلات: اللي اختاره الشخص، أو مجلد البرنامج
pub fn dir() -> PathBuf {
    DIR.read().ok().and_then(|d| d.clone()).unwrap_or_else(default_dir)
}
pub fn set_dir(p: &str) {
    if let Ok(mut d) = DIR.write() {
        *d = (!p.is_empty()).then(|| PathBuf::from(p));
    }
}
/// اسم ملف مو مستخدم في المجلد
pub fn free_name(dir: &Path, stem: &str, ext: &str) -> String {
    let mut name = format!("{stem}.{ext}");
    let mut n = 2;
    while dir.join(&name).exists() {
        name = format!("{stem} ({n}).{ext}");
        n += 1;
    }
    name
}

/// صوت جاهز للتشغيل: ستيريو 48k
pub struct Clip {
    pcm: Vec<i16>,
}
impl Clip {
    fn frames(&self) -> usize {
        self.pcm.len() / 2
    }
    pub fn secs(&self) -> f32 {
        self.frames() as f32 / RATE as f32
    }
    /// أعلى صوت في كل عمود (0..255) لرسمة الموجة
    fn wave(&self) -> Vec<u8> {
        let n = self.frames();
        (0..WAVE_N)
            .map(|k| {
                let (a, b) = (k * n / WAVE_N, ((k + 1) * n / WAVE_N).max(k * n / WAVE_N + 1).min(n));
                let pk = self.pcm[a.min(n) * 2..b * 2].iter().map(|v| (*v as i32).abs()).max().unwrap_or(0);
                ((pk as f32 / 32768.0).sqrt() * 255.0) as u8
            })
            .collect()
    }
    /// حدود القص بالعينات. قص مو معقول = الصوت كله
    fn range(&self, a: u32, b: u32) -> (usize, usize) {
        let n = self.frames();
        let f = |ms: u32| (ms as usize).saturating_mul(RATE as usize / 1000);
        let (x, y) = (f(a).min(n), if b == 0 { n } else { f(b).min(n) });
        if x + FADE * 2 < y {
            (x, y)
        } else {
            (0, n)
        }
    }
}

pub enum SbEv {
    Playing(Vec<Now>),
    /// الخانة، أي صوت فيها، وطوله
    Loaded(usize, usize, Result<f32, String>),
    /// وش صار من الضغطة: الخانة، والصوت اللي اشتغل (فاضي = وقفت)
    Did(usize, Option<usize>),
    Rec(Result<(String, f32), String>),
    /// آخر ثواني انحفظت
    Back(Result<(String, f32), String>),
    Wave(usize, usize, Vec<u8>),
    Err(String),
}
/// صوت شغال الحين
#[derive(Clone, Debug, PartialEq, PartialOrd)]
pub struct Now {
    pub slot: usize,
    pub track: usize,
    pub fading: bool,
    /// رقم التشغيلة، عشان نعرف لو نفس الصوت بدأ من جديد
    pub id: u32,
}

// ---------- فك ملفات الصوت (Media Foundation حق ويندوز) ----------
pub fn decode(path: &Path) -> Result<Clip, String> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        MFStartup(MF_VERSION, MFSTARTUP_LITE).at("mf")?;
        let r = decode_in(path);
        let _ = MFShutdown();
        r
    }
}
unsafe fn decode_in(path: &Path) -> Result<Clip, String> {
    let p = HSTRING::from(path.as_os_str());
    let rd = MFCreateSourceReaderFromURL(&p, None::<&IMFAttributes>).map_err(|_| "open".to_string())?;
    let si = MF_SOURCE_READER_FIRST_AUDIO_STREAM.0 as u32;
    let _ = rd.SetStreamSelection(MF_SOURCE_READER_ALL_STREAMS.0 as u32, false);
    rd.SetStreamSelection(si, true).map_err(|_| "noaudio".to_string())?;
    let mt = MFCreateMediaType().at("mt")?;
    mt.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio).at("mt1")?;
    mt.SetGUID(&MF_MT_SUBTYPE, &MFAudioFormat_Float).at("mt2")?;
    rd.SetCurrentMediaType(si, None, &mt).map_err(|_| "format".to_string())?;
    let cur = rd.GetCurrentMediaType(si).at("cur")?;
    let ch = cur.GetUINT32(&MF_MT_AUDIO_NUM_CHANNELS).at("ch")? as usize;
    let sr = cur.GetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND).at("sr")?;
    if ch == 0 || sr < 4000 {
        return Err("format".into());
    }
    let cap = MAX_SECS * sr as usize * 2;
    let mut st: Vec<f32> = Vec::new();
    loop {
        let mut flags = 0u32;
        let mut smp: Option<IMFSample> = None;
        rd.ReadSample(si, 0, None, Some(&mut flags), None, Some(&mut smp)).map_err(|_| "read".to_string())?;
        if let Some(s) = smp {
            let b = s.ConvertToContiguousBuffer().at("buf")?;
            let mut p: *mut u8 = std::ptr::null_mut();
            let mut len = 0u32;
            b.Lock(&mut p, None, Some(&mut len)).at("lock")?;
            if !p.is_null() {
                let f = std::slice::from_raw_parts(p as *const f32, len as usize / 4);
                for fr in f.chunks_exact(ch) {
                    let (l, r) = if ch == 1 { (fr[0], fr[0]) } else { (fr[0], fr[1]) };
                    st.push(l);
                    st.push(r);
                }
            }
            let _ = b.Unlock();
        }
        if flags & (MF_SOURCE_READERF_ERROR.0 as u32) != 0 {
            return Err("read".into());
        }
        if flags & (MF_SOURCE_READERF_ENDOFSTREAM.0 as u32) != 0 || st.len() >= cap {
            break;
        }
    }
    if st.len() < 2 {
        return Err("empty".into());
    }
    let x = resample(&st, sr);
    Ok(Clip { pcm: x.iter().map(|v| (v.clamp(-1.0, 1.0) * 32767.0) as i16).collect() })
}

/// تغيير سرعة العينات لـ 48k (تكعيبي)
fn resample(x: &[f32], sr: u32) -> Vec<f32> {
    if sr == RATE {
        return x.to_vec();
    }
    let n = x.len() / 2;
    let step = sr as f64 / RATE as f64;
    let out = ((n as f64) / step) as usize;
    let at = |i: isize, c: usize| -> f32 { x[i.clamp(0, n as isize - 1) as usize * 2 + c] };
    let mut o = Vec::with_capacity(out * 2);
    for k in 0..out {
        let t = k as f64 * step;
        let i = t.floor() as isize;
        let f = (t - i as f64) as f32;
        for c in 0..2 {
            let (y0, y1, y2, y3) = (at(i - 1, c), at(i, c), at(i + 1, c), at(i + 2, c));
            let a = -0.5 * y0 + 1.5 * y1 - 1.5 * y2 + 0.5 * y3;
            let b = y0 - 2.5 * y1 + 2.0 * y2 - 0.5 * y3;
            let cc = -0.5 * y0 + 0.5 * y2;
            o.push(((a * f + b) * f + cc) * f + y1);
        }
    }
    o
}

// ---------- التشغيل ----------
pub enum Cmd {
    /// الخانة، أي صوت فيها، والملف
    Load(usize, usize, PathBuf),
    Clear(usize),
    /// يشيل صوت واحد من الخانة، واللي بعده ياخذ مكانه
    Del(usize, usize),
    /// ضغطة على الزر. hold: بيجي بعدها Up، tell: نبي خبر Did
    Press { i: usize, hold: bool, tell: bool },
    /// ترك الزر
    Up(usize),
    /// يشغّل صوت واحد بعينه مرة، أو يوقفه لو هو الشغال
    Try(usize, usize),
    StopAll,
    Gain(usize, f32),
    /// وظيفة الزر، وهل أصواته عشوائية
    Mode(usize, u8, bool),
    /// القص: من، إلى (ملي ثانية، 0 = للآخر)
    Trim(usize, usize, u32, u32),
    Wave(usize, usize),
    /// خانتين يتبادلون (وحدة منهم فاضية = نقل)، واللي شغال يكمل
    Swap(usize, usize),
    /// مغيّر الصوت شغال: الأصوات تطلع على الصوت المختار فيه (بدونه = مثل ما هي)
    Fx(Option<Fx>),
    Vol(f32),
    /// نسخة لسماعاتك من أول قناة شغالة في القائمة (فاضية = بدون)
    Mon(Vec<&'static str>),
    Loaded(u64, Result<Arc<Clip>, String>),
    Quit,
}

pub struct Board {
    tx: Sender<Cmd>,
    th: Option<std::thread::JoinHandle<()>>,
}
impl Board {
    pub fn start(up: Sender<Msg>) -> Board {
        let (tx, rx) = channel();
        let me = tx.clone();
        let th = std::thread::Builder::new()
            .name("sb".into())
            .spawn(move || {
                let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| unsafe { board(rx, me, &up) }));
            })
            .ok();
        Board { tx, th }
    }
    pub fn send(&self, c: Cmd) {
        let _ = self.tx.send(c);
    }
}
impl Drop for Board {
    fn drop(&mut self) {
        let _ = self.tx.send(Cmd::Quit);
        if let Some(t) = self.th.take() {
            let _ = t.join();
        }
    }
}

/// صوت من أصوات الخانة
#[derive(Default)]
struct Tr {
    clip: Option<Arc<Clip>>,
    gen: u64,
    loading: bool,
    wave: bool,
    cut: (u32, u32),
}
struct Slot {
    gain: f32,
    mode: u8,
    rnd: bool,
    tr: Vec<Tr>,
    last: Option<usize>,         // آخر صوت اشتغل منها، عشان الترتيب
    want: Option<(usize, bool)>, // انضغطت وصوتها لسا يجهز: يشتغل أول ما يخلص (ويعيد نفسه أو لا)
}
impl Default for Slot {
    fn default() -> Self {
        Slot { gain: 1.0, mode: PLAY_STOP, rnd: false, tr: vec![], last: None, want: None }
    }
}

impl Tr {
    fn play(&self, slot: usize, track: usize, loops: bool, fx: &Option<Fx>) -> Option<Play> {
        let clip = self.clip.clone()?;
        let (a, end) = clip.range(self.cut.0, self.cut.1);
        let mut p = Play { slot, track, clip, pos: a, a, end, loops, lvl: 1.0, out: 0.0, id: 0, fx: None };
        p.voice(fx);
        Some(p)
    }
}
impl Slot {
    /// الصوت الجاي: بالترتيب أو عشوائي. اللي ما انقرأ ملفه نتعداه
    fn next(&self, dice: u32) -> Option<usize> {
        let ok: Vec<usize> = (0..self.tr.len()).filter(|&k| self.tr[k].clip.is_some() || self.tr[k].loading).collect();
        if self.rnd && !ok.is_empty() {
            return Some(ok[dice as usize % ok.len()]);
        }
        let from = self.last.map_or(0, |l| l + 1);
        ok.iter().copied().find(|&k| k >= from).or(ok.first().copied())
    }
    fn track(&mut self, k: usize) -> &mut Tr {
        if self.tr.len() <= k {
            self.tr.resize_with(k + 1, Tr::default);
        }
        &mut self.tr[k]
    }
    fn del(&mut self, k: usize) {
        if k >= self.tr.len() {
            return;
        }
        self.tr.remove(k);
        self.last = self.last.and_then(|l| if l >= k { l.checked_sub(1) } else { Some(l) });
        self.want = self.want.filter(|w| w.0 != k).map(|w| (w.0 - (w.0 > k) as usize, w.1));
    }
}
fn slot_at(v: &mut Vec<Slot>, i: usize) -> &mut Slot {
    if v.len() <= i {
        v.resize_with(i + 1, Slot::default);
    }
    &mut v[i]
}
/// الصوت بعد التغيير: in_ وين وصلنا في الملف، وأول ما يطلع يكون مضبوط على مكانه بدون تأخير
struct Voiced {
    st: Stereo,
    in_: usize,
    wet: usize, // كم يكمل الصدى بعد نهاية الصوت
    calm: usize,
    l: Vec<f32>,
    r: Vec<f32>,
}
struct Play {
    slot: usize,
    track: usize,
    clip: Arc<Clip>,
    pos: usize,
    a: usize,
    end: usize,
    loops: bool,
    lvl: f32, // علوّه، ينزل وهو يخفت
    out: f32, // كم ينزل كل عينة، 0 = ما يخفت
    id: u32,
    fx: Option<Voiced>,
}
impl Play {
    /// ينعّم أطراف القص بس، الصوت الكامل يطلع مثل ما هو
    fn fade(&self, p: usize) -> f32 {
        let i = if self.a > 0 { (p - self.a) as f32 / FADE as f32 } else { 1.0 };
        let o = if self.end < self.clip.frames() { (self.end - p) as f32 / FADE as f32 } else { 1.0 };
        i.min(o).min(1.0)
    }
    fn fade_out(&mut self) {
        if self.out == 0.0 {
            self.out = 1.0 / OUT;
        }
    }
    /// ما عاد يعيد نفسه: يكمل لآخره ويوقف
    fn once(&mut self) {
        self.loops = false;
        // اللي قريناه قدام رجع لأول الصوت، وهذا ما نبي نسمعه بعد النهاية
        if let Some(v) = self.fx.as_mut().filter(|v| v.in_ < self.pos) {
            v.in_ = self.end;
        }
    }
    /// يغيّر صوتها، وحتى لو كانت شغالة تكمل من نفس المكان
    fn voice(&mut self, f: &Option<Fx>) {
        let Some(f) = f else {
            self.fx = None;
            return;
        };
        let wet = if f.silver > 0.0 { LONG } else if f.echo > 0.0 || f.reverb > 0.0 { TAIL } else { 0 };
        if let Some(v) = &mut self.fx {
            let was = v.st.latency();
            v.st.set(f);
            v.wet = wet;
            if v.st.latency() == was {
                return;
            }
        }
        let st = Stereo::speech(RATE as f32, f);
        let lat = st.latency();
        // نمرر له اللي قبل بشوي عشان يبدأ جاهز
        let from = self.pos.min(self.end).saturating_sub(lat).max(self.a);
        let mut v = Voiced { st, in_: from, wet, calm: 0, l: vec![], r: vec![] };
        let skip = self.pos.min(self.end) - from + lat;
        self.feed(&mut v, skip);
        self.fx = Some(v);
    }
    /// يمرر الجاي من الملف على مغيّر الصوت، وبعد نهايته سكوت
    fn feed(&self, v: &mut Voiced, n: usize) {
        v.l.clear();
        v.r.clear();
        for _ in 0..n {
            if self.loops && v.in_ >= self.end {
                v.in_ = self.a;
            }
            let p = v.in_;
            v.in_ += 1;
            let (l, r) = if p < self.end {
                let f = self.fade(p) / 32768.0;
                (self.clip.pcm[p * 2] as f32 * f, self.clip.pcm[p * 2 + 1] as f32 * f)
            } else {
                (0.0, 0.0)
            };
            v.l.push(l);
            v.r.push(r);
        }
        v.st.process(&mut v.l, &mut v.r);
    }
    /// يزيد صوتها على اللي بيطلع
    fn mix(&mut self, o: &mut [f32], g: f32) {
        let n = o.len() / 2;
        if let Some(mut v) = self.fx.take() {
            let end = self.end + v.wet;
            let k = if self.loops { n } else { end.saturating_sub(self.pos).min(n) };
            self.feed(&mut v, k);
            for (i, (d, (l, r))) in o.chunks_exact_mut(2).zip(v.l.iter().zip(&v.r)).enumerate() {
                let last = if v.wet > 0 && !self.loops { ((end - self.pos - i) as f32 / LAST).min(1.0) } else { 1.0 };
                let g = g * self.step() * last;
                d[0] += l * g;
                d[1] += r * g;
            }
            self.pos += k;
            if self.loops && self.pos >= self.end {
                self.pos = self.a + (self.pos - self.a) % (self.end - self.a);
            }
            if self.pos > self.end {
                let loud = v.l.iter().chain(&v.r).any(|x| x.abs() > 0.0012);
                v.calm = if loud { 0 } else { v.calm + k };
            }
            self.fx = Some(v);
        } else {
            for d in o.chunks_exact_mut(2) {
                if self.loops && self.pos >= self.end {
                    self.pos = self.a;
                }
                if self.pos >= self.end {
                    break;
                }
                let (p, f) = (self.pos, g / 32768.0 * self.fade(self.pos) * self.step());
                d[0] += self.clip.pcm[p * 2] as f32 * f;
                d[1] += self.clip.pcm[p * 2 + 1] as f32 * f;
                self.pos += 1;
            }
        }
    }
    /// علوّ العينة الجاية، وينزل شوي شوي لو يخفت
    fn step(&mut self) -> f32 {
        if self.out > 0.0 {
            self.lvl = (self.lvl - self.out).max(0.0);
        }
        self.lvl
    }
    fn done(&self) -> bool {
        if self.lvl <= 0.0 {
            return true;
        }
        if self.loops {
            return false;
        }
        match &self.fx {
            Some(v) if v.wet > 0 => self.pos >= self.end + v.wet || v.calm > CALM,
            _ => self.pos >= self.end,
        }
    }
}


struct Out {
    cl: IAudioClient,
    rc: IAudioRenderClient,
    buf: u32,
    plays: Vec<Play>,
    mon: bool,
}
impl Out {
    unsafe fn open(dev: &IMMDevice, mon: bool) -> Res<Out> {
        let cl: IAudioClient = dev.Activate(CLSCTX_ALL, None).at("sbact")?;
        let wf = WAVEFORMATEX { wFormatTag: 3, nChannels: 2, nSamplesPerSec: RATE, nAvgBytesPerSec: RATE * 8, nBlockAlign: 8, wBitsPerSample: 32, cbSize: 0 };
        cl.Initialize(AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY, 1_000_000, 0, &wf, None).at("sbinit")?;
        let buf = cl.GetBufferSize().at("sbbuf")?;
        let rc: IAudioRenderClient = cl.GetService().at("sbsvc")?;
        cl.Start().at("sbstart")?;
        Ok(Out { cl, rc, buf, plays: vec![], mon })
    }
    unsafe fn fill(&mut self, gain: &dyn Fn(usize) -> f32) -> Res {
        let pad = self.cl.GetCurrentPadding().at("sbpad")?;
        let target = (RATE * 40 / 1000).min(self.buf);
        if pad >= target {
            return Ok(());
        }
        let n = (target - pad) as usize;
        let p = self.rc.GetBuffer(n as u32).at("sbget")?;
        let o = std::slice::from_raw_parts_mut(p as *mut f32, n * 2);
        o.fill(0.0);
        for pl in &mut self.plays {
            pl.mix(o, gain(pl.slot));
        }
        for v in o.iter_mut() {
            *v = v.clamp(-1.0, 1.0);
        }
        self.rc.ReleaseBuffer(n as u32, 0).at("sbrel")?;
        self.plays.retain(|p| !p.done());
        Ok(())
    }
}
impl Drop for Out {
    fn drop(&mut self) {
        unsafe {
            let _ = self.cl.Stop();
        }
    }
}

unsafe fn board(rx: Receiver<Cmd>, me: Sender<Cmd>, up: &Sender<Msg>) {
    let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    let Ok(en) = CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL) else { return };
    let mut slots: Vec<Slot> = Vec::new();
    let mut outs: Vec<Out> = Vec::new();
    let mut vol = 0.8f32;
    let mut mon: Vec<&'static str> = vec![];
    let mut fx: Option<Fx> = None;
    let mut gen = 0u64;
    let mut idle: Option<Instant> = None;
    let mut last: Vec<Now> = vec![];
    let mut id = 0u32;
    // للعشوائي: ما يحتاج أكثر من رقم يتغير كل مرة
    let mut dice = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(1) | 1;
    let never = AtomicBool::new(false);
    let send = |e: SbEv| {
        let _ = up.send(Msg::Sb(e));
    };
    loop {
        let c = if outs.is_empty() {
            match rx.recv() {
                Ok(c) => Some(c),
                Err(_) => return,
            }
        } else {
            match rx.recv_timeout(Duration::from_millis(5)) {
                Ok(c) => Some(c),
                Err(RecvTimeoutError::Timeout) => None,
                Err(RecvTimeoutError::Disconnected) => return,
            }
        };
        let mut play: Option<(usize, usize, bool)> = None;
        match c {
            Some(Cmd::Quit) => return,
            Some(Cmd::Load(i, k, p)) => {
                gen += 1;
                // الصوت القديم في نفس المكان يوقف لو كان شغال
                for o in &mut outs {
                    o.plays.retain(|p| (p.slot, p.track) != (i, k));
                }
                let s = slot_at(&mut slots, i).track(k);
                s.gen = gen;
                s.loading = true;
                s.clip = None;
                let (me, g) = (me.clone(), gen);
                std::thread::spawn(move || {
                    let r = decode(&p).map(Arc::new);
                    let _ = me.send(Cmd::Loaded(g, r));
                });
            }
            Some(Cmd::Loaded(g, r)) => {
                // بالرقم مو بالخانة: ممكن انتقل وهو يتحمّل
                let at = slots.iter().enumerate().find_map(|(i, s)| s.tr.iter().position(|t| t.gen == g).map(|k| (i, k)));
                if let Some((i, k)) = at {
                    let s = &mut slots[i];
                    let want = s.want.filter(|w| w.0 == k);
                    if want.is_some() {
                        s.want = None;
                    }
                    let t = &mut s.tr[k];
                    t.loading = false;
                    let wave = std::mem::take(&mut t.wave);
                    match r {
                        Ok(c) => {
                            send(SbEv::Loaded(i, k, Ok(c.secs())));
                            if wave {
                                send(SbEv::Wave(i, k, c.wave()));
                            }
                            t.clip = Some(c);
                            play = want.map(|w| (i, k, w.1));
                        }
                        Err(e) => send(SbEv::Loaded(i, k, Err(e))),
                    }
                }
            }
            Some(Cmd::Clear(i)) => {
                if let Some(s) = slots.get_mut(i) {
                    s.tr.clear();
                    (s.last, s.want) = (None, None);
                }
                for o in &mut outs {
                    o.plays.retain(|p| p.slot != i);
                }
            }
            Some(Cmd::Del(i, k)) => {
                if let Some(s) = slots.get_mut(i) {
                    s.del(k);
                }
                for o in &mut outs {
                    o.plays.retain(|p| (p.slot, p.track) != (i, k));
                    for p in o.plays.iter_mut().filter(|p| p.slot == i && p.track > k) {
                        p.track -= 1;
                    }
                }
            }
            Some(Cmd::Gain(i, g)) => slot_at(&mut slots, i).gain = g,
            Some(Cmd::Mode(i, m, r)) => {
                let s = slot_at(&mut slots, i);
                (s.mode, s.rnd) = (m, r);
                if m != LOOP {
                    s.want = s.want.map(|w| (w.0, false));
                    for p in outs.iter_mut().flat_map(|o| &mut o.plays).filter(|p| p.slot == i && p.loops) {
                        p.once();
                    }
                }
            }
            Some(Cmd::Trim(i, k, a, b)) => slot_at(&mut slots, i).track(k).cut = (a, b),
            Some(Cmd::Fx(f)) => {
                // اللي شغال الحين يتغير وهو ماشي
                if f != fx {
                    for p in outs.iter_mut().flat_map(|o| &mut o.plays) {
                        p.voice(&f);
                    }
                    fx = f;
                }
            }
            Some(Cmd::Wave(i, k)) => {
                if let Some(t) = slots.get_mut(i).and_then(|s| s.tr.get_mut(k)) {
                    match &t.clip {
                        Some(c) => send(SbEv::Wave(i, k, c.wave())),
                        None => t.wave = t.loading,
                    }
                }
            }
            Some(Cmd::Swap(i, j)) => {
                slot_at(&mut slots, i.max(j));
                slots.swap(i, j);
                for p in outs.iter_mut().flat_map(|o| &mut o.plays) {
                    p.slot = if p.slot == i { j } else if p.slot == j { i } else { p.slot };
                }
                // طول كل واحد في مكانه الجديد، لو كان واحد منهم توه متحمّل
                for s in [i, j] {
                    for (k, t) in slots[s].tr.iter().enumerate() {
                        if let Some(c) = &t.clip {
                            send(SbEv::Loaded(s, k, Ok(c.secs())));
                        }
                    }
                }
            }
            Some(Cmd::Vol(v)) => vol = v,
            Some(Cmd::Mon(m)) => {
                if m != mon {
                    outs.retain(|o| !o.mon);
                    mon = m;
                }
            }
            Some(Cmd::StopAll) => {
                for o in &mut outs {
                    o.plays.clear();
                }
                for s in &mut slots {
                    s.want = None;
                }
            }
            Some(Cmd::Press { i, hold, tell }) => {
                let live = outs.first().is_some_and(|o| o.plays.iter().any(|p| p.slot == i && p.out == 0.0));
                let s = slot_at(&mut slots, i);
                let how = act(s.mode, live || s.want.is_some(), hold);
                if how == Act::Next {
                    dice ^= dice << 13;
                    dice ^= dice >> 7;
                    dice ^= dice << 17;
                    match s.next((dice >> 32) as u32) {
                        Some(k) => {
                            s.last = Some(k);
                            s.want = None;
                            let loops = s.mode == LOOP;
                            if s.tr[k].clip.is_some() {
                                play = Some((i, k, loops));
                            } else {
                                s.want = Some((k, loops));
                            }
                            if tell {
                                send(SbEv::Did(i, Some(k)));
                            }
                        }
                        None => send(SbEv::Err("empty".into())),
                    }
                } else {
                    s.want = None;
                    halt(&mut outs, i, how == Act::Fade);
                    if tell {
                        send(SbEv::Did(i, None));
                    }
                }
            }
            Some(Cmd::Up(i)) => {
                if let Some(s) = slots.get_mut(i).filter(|s| s.mode == STOP_UP || s.mode == FADE_UP) {
                    s.want = None;
                    halt(&mut outs, i, s.mode == FADE_UP);
                }
            }
            Some(Cmd::Try(i, k)) => {
                let live = outs.first().is_some_and(|o| o.plays.iter().any(|p| (p.slot, p.track) == (i, k) && p.out == 0.0));
                if live {
                    halt(&mut outs, i, false);
                } else if let Some(s) = slots.get_mut(i).filter(|s| k < s.tr.len()) {
                    s.want = (s.tr[k].loading && s.want.is_none()).then_some((k, false));
                    if s.tr[k].clip.is_some() {
                        play = Some((i, k, false));
                    }
                }
            }
            None => {}
        }
        if let Some((i, k, loops)) = play {
            if slots.get(i).and_then(|s| s.tr.get(k)).is_some_and(|t| t.clip.is_some()) {
                if outs.is_empty() {
                    match voice::ensure_out(&en, &never) {
                        Ok(r) => match Out::open(&r, false) {
                            Ok(o) => outs.push(o),
                            Err(e) => send(SbEv::Err(e)),
                        },
                        Err(e) => send(SbEv::Err(if e.is_empty() { "nosample".into() } else { e })),
                    }
                }
                if !mon.is_empty() && !outs.iter().any(|o| o.mon) && !outs.is_empty() {
                    // وقت مغيّر الصوت: قناة السامبل ما توصل سماعاتك، فنسخة لك على قناة النظام
                    if let Some(d) = mon.iter().find_map(|n| voice::active(&en, eRender, n)) {
                        if let Ok(o) = Out::open(&d, true) {
                            outs.push(o);
                        }
                    }
                }
                id = id.wrapping_add(1);
                for o in &mut outs {
                    o.plays.retain(|p| p.slot != i);
                    o.plays.extend(slots[i].tr[k].play(i, k, loops, &fx).map(|p| Play { id, ..p }));
                }
            }
        }
        if !outs.is_empty() {
            let gs: Vec<f32> = slots.iter().map(|s| s.gain * vol).collect();
            let g = |i: usize| gs.get(i).copied().unwrap_or(vol);
            let mut bad = None;
            for o in &mut outs {
                if let Err(e) = o.fill(&g) {
                    bad = Some(e);
                }
            }
            if let Some(e) = bad {
                outs.clear();
                send(SbEv::Err(e));
            }
            let busy = outs.iter().any(|o| !o.plays.is_empty());
            if busy {
                idle = None;
            } else if idle.is_none() {
                idle = Some(Instant::now());
            } else if idle.is_some_and(|t| t.elapsed() > Duration::from_millis(1500)) {
                outs.clear();
                idle = None;
            }
        }
        let mut now: Vec<Now> = outs.first().map(|o| o.plays.iter().map(|p| Now { slot: p.slot, track: p.track, fading: p.out > 0.0, id: p.id }).collect()).unwrap_or_default();
        now.sort_by_key(|n| n.slot);
        if now != last {
            last = now.clone();
            send(SbEv::Playing(now));
        }
    }
}

/// يوقف اللي شغال من الخانة، أو يخليه يخفت
fn halt(outs: &mut [Out], i: usize, fade: bool) {
    for o in outs {
        if fade {
            o.plays.iter_mut().filter(|p| p.slot == i).for_each(Play::fade_out);
        } else {
            o.plays.retain(|p| p.slot != i);
        }
    }
}

// ---------- التسجيل ----------
pub struct Rec {
    stop: Arc<AtomicBool>,
}
impl Rec {
    /// src: 1 كل اللي في الجهاز (Broadcast)، 2 صوتك بس (Chat)
    pub fn start(src: u8, dir: PathBuf, up: Sender<Msg>) -> Rec {
        let stop = Arc::new(AtomicBool::new(false));
        let s2 = stop.clone();
        let _ = std::thread::Builder::new().name("rec".into()).spawn(move || {
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| unsafe { record(src, &dir, &s2) })).unwrap_or_else(|_| Err("crash".into()));
            let _ = up.send(Msg::Sb(SbEv::Rec(r)));
        });
        Rec { stop }
    }
}
impl Drop for Rec {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
    }
}

/// يسمع مصدر التسجيل ويعطي اللي وصل (ستيريو) كل شوي لين go ترجع false
unsafe fn listen(src: u8, buf: i64, nap: u64, go: &mut dyn FnMut(u32, &[f32]) -> bool) -> Res {
    let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).at("mmdev")?;
    let dev = voice::active(&en, eCapture, if src == 1 { "Broadcast Stream Mix" } else { "Chat Mic" }).ok_or("nodev")?;
    let cl: IAudioClient = dev.Activate(CLSCTX_ALL, None).at("ract")?;
    let wf = cl.GetMixFormat().at("rfmt")?;
    let (sr, ch, bits) = ((*wf).nSamplesPerSec, (*wf).nChannels as usize, (*wf).wBitsPerSample);
    let r = cl.Initialize(AUDCLNT_SHAREMODE_SHARED, 0, buf, 0, wf, None).at("rinit");
    CoTaskMemFree(Some(wf as *const std::ffi::c_void));
    r?;
    if bits != 32 || ch == 0 {
        return Err("rbits".into());
    }
    let cap: IAudioCaptureClient = cl.GetService().at("rsvc")?;
    cl.Start().at("rstart")?;
    let mut st: Vec<f32> = Vec::new();
    let res = loop {
        if !go(sr, &st) {
            break Ok(());
        }
        st.clear();
        std::thread::sleep(Duration::from_millis(nap));
        let mut bad = None;
        loop {
            let n = match cap.GetNextPacketSize() {
                Ok(n) => n,
                Err(e) => {
                    bad = Some(format!("rnext:{:08x}", e.code().0 as u32));
                    break;
                }
            };
            if n == 0 {
                break;
            }
            let mut data: *mut u8 = std::ptr::null_mut();
            let (mut fr, mut fl) = (0u32, 0u32);
            if let Err(e) = cap.GetBuffer(&mut data, &mut fr, &mut fl, None, None) {
                bad = Some(format!("rget:{:08x}", e.code().0 as u32));
                break;
            }
            let fr = fr as usize;
            if fl & (AUDCLNT_BUFFERFLAGS_SILENT.0 as u32) != 0 || data.is_null() {
                st.extend(std::iter::repeat(0.0).take(fr * 2));
            } else {
                let s = std::slice::from_raw_parts(data as *const f32, fr * ch);
                for f in s.chunks_exact(ch) {
                    let (l, r) = if ch == 1 { (f[0], f[0]) } else { (f[0], f[1]) };
                    st.push(l);
                    st.push(r);
                }
            }
            let _ = cap.ReleaseBuffer(fr as u32);
        }
        if let Some(b) = bad {
            break Err(b);
        }
    };
    let _ = cl.Stop();
    res
}
fn pcm(x: &[f32]) -> impl Iterator<Item = i16> + '_ {
    x.iter().map(|v| (v.clamp(-1.0, 1.0) * 32767.0) as i16)
}

unsafe fn record(src: u8, dir: &Path, stop: &AtomicBool) -> Result<(String, f32), String> {
    let (mut st, mut sr) = (Vec::<i16>::new(), RATE);
    let r = listen(src, 2_000_000, 10, &mut |r, x| {
        sr = r;
        st.extend(pcm(x));
        !stop.load(Ordering::SeqCst) && st.len() < REC_MAX as usize * r as usize * 2
    });
    saved(r, keep(&st, sr, dir))
}
/// انفصل الجهاز بنص التسجيل: اللي انلقط قبلها ما يضيع. وإذا ما انلقط شي نقول السبب الأصلي
fn saved<T>(r: Result<(), String>, k: Result<T, String>) -> Result<T, String> {
    match (r, k) {
        (Err(e), Err(_)) => Err(e),
        (_, k) => k,
    }
}

/// مكان الصوت بدون السكوت اللي في البداية والنهاية (بالعينات)
fn ends(st: &[i16], sr: u32) -> Option<(usize, usize)> {
    let thr = 115; // 0.0035
    let frames = st.len() / 2;
    let loud = |i: usize| (st[i * 2] as i32).abs().max((st[i * 2 + 1] as i32).abs()) > thr;
    let a = (0..frames).find(|&i| loud(i))?;
    let b = (0..frames).rev().find(|&i| loud(i)).unwrap_or(a);
    let m = (sr as usize) * 8 / 100;
    let (a, b) = (a.saturating_sub(m), (b + m).min(frames - 1));
    (b - a >= sr as usize / 8).then_some((a, b))
}
/// يحفظ التسجيل ملف في مجلد الأصوات
fn keep(st: &[i16], sr: u32, dir: &Path) -> Result<(String, f32), String> {
    let (a, b) = ends(st, sr).ok_or("silent")?;
    let _ = std::fs::create_dir_all(dir);
    let name = format!("rec-{}.wav", stamp());
    write_wav(&dir.join(&name), &st[a * 2..(b + 1) * 2], sr).map_err(|_| "write".to_string())?;
    Ok((name, (b - a) as f32 / sr as f32))
}

// ---------- آخر ثواني ----------
/// يمسك آخر كم ثانية في الذاكرة بس، وما ينكتب شي في الجهاز إلا لما الشخص يضغط الزر
pub struct Back {
    stop: Arc<AtomicBool>,
    ring: Arc<Mutex<Ring>>,
    src: u8,
}
struct Ring {
    buf: VecDeque<i16>,
    sr: u32,
    secs: u16,
    err: String,
}
impl Ring {
    fn cap(&self) -> usize {
        self.secs as usize * self.sr as usize * 2
    }
    fn add(&mut self, sr: u32, x: &[f32]) {
        if sr != self.sr {
            self.buf.clear();
            self.sr = sr;
        }
        self.err.clear();
        let cap = self.cap();
        if self.buf.capacity() < cap {
            // المساحة كاملة من البداية، ومعها ثانيتين عشان ما تتوسع وهي تشتغل
            self.buf.reserve_exact(cap + sr as usize * 4 - self.buf.len());
        }
        self.buf.extend(pcm(x));
        let over = self.buf.len().saturating_sub(cap);
        self.buf.drain(..over);
    }
    /// يعطي اللي فيه ويبدأ من جديد، عشان الحفظة الجاية ما يطلع فيها صوت انحفظ قبل
    fn take(&mut self) -> Vec<i16> {
        let (a, b) = self.buf.as_slices();
        let v = [a, b].concat();
        self.buf.clear();
        v
    }
}
impl Back {
    pub fn start(src: u8, secs: u16) -> Back {
        let stop = Arc::new(AtomicBool::new(false));
        let ring = Arc::new(Mutex::new(Ring { buf: VecDeque::new(), sr: RATE, secs, err: String::new() }));
        let (s2, r2) = (stop.clone(), ring.clone());
        let _ = std::thread::Builder::new().name("back".into()).spawn(move || {
            while !s2.load(Ordering::SeqCst) {
                let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| unsafe {
                    listen(src, 10_000_000, 25, &mut |sr, x| {
                        if let Ok(mut g) = r2.lock() {
                            g.add(sr, x);
                        }
                        !s2.load(Ordering::SeqCst)
                    })
                }))
                .unwrap_or_else(|_| Err("crash".into()));
                if let Err(e) = r {
                    // الجهاز مفصول أو ويندوز غيّر شي: نجرب بعد شوي، واللي قبل ما ينحسب من آخر الثواني
                    if let Ok(mut g) = r2.lock() {
                        g.buf.clear();
                        g.err = e;
                    }
                    for _ in 0..20 {
                        if s2.load(Ordering::SeqCst) {
                            return;
                        }
                        std::thread::sleep(Duration::from_millis(100));
                    }
                }
            }
        });
        Back { stop, ring, src }
    }
    pub fn src(&self) -> u8 {
        self.src
    }
    pub fn secs(&self, n: u16) {
        if let Ok(mut g) = self.ring.lock() {
            let g = &mut *g;
            if n != g.secs {
                g.secs = n;
                let cap = g.cap();
                let over = g.buf.len().saturating_sub(cap);
                g.buf.drain(..over);
                g.buf.shrink_to(cap + g.sr as usize * 4);
            }
        }
    }
    /// يحفظ اللي صار من بعد آخر حفظ (وأكثر شي المدة المختارة) ملف، والنتيجة توصل SbEv::Back
    pub fn save(&self, dir: PathBuf, up: Sender<Msg>) {
        let (x, sr, err) = match self.ring.lock() {
            Ok(mut g) => (g.take(), g.sr, g.err.clone()),
            Err(_) => (vec![], RATE, "crash".into()),
        };
        std::thread::spawn(move || {
            let r = if x.is_empty() && !err.is_empty() { Err(err) } else { keep(&x, sr, &dir) };
            let _ = up.send(Msg::Sb(SbEv::Back(r)));
        });
    }
}
impl Drop for Back {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
    }
}

fn stamp() -> String {
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
    format!("{t:x}")
}

pub(crate) fn write_wav(p: &Path, x: &[i16], sr: u32) -> std::io::Result<()> {
    let n = (x.len() * 2) as u32;
    let mut b = Vec::with_capacity(44 + n as usize);
    b.extend_from_slice(b"RIFF");
    b.extend_from_slice(&(36 + n).to_le_bytes());
    b.extend_from_slice(b"WAVEfmt ");
    b.extend_from_slice(&16u32.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&2u16.to_le_bytes());
    b.extend_from_slice(&sr.to_le_bytes());
    b.extend_from_slice(&(sr * 4).to_le_bytes());
    b.extend_from_slice(&4u16.to_le_bytes());
    b.extend_from_slice(&16u16.to_le_bytes());
    b.extend_from_slice(b"data");
    b.extend_from_slice(&n.to_le_bytes());
    for v in x {
        b.extend_from_slice(&v.to_le_bytes());
    }
    std::fs::write(p, b)
}

/// تجربة بدون صوت مسموع (نسخة المطور بس): يفك الملف، يشغله بصوت -80 dB على قناة Sample ويقيسه من ويندوز، ويجرب التسجيل
#[cfg(debug_assertions)]
pub fn selftest(a: &[String]) {
    let file = PathBuf::from(&a[0]);
    let t = Instant::now();
    match decode(&file) {
        Ok(c) => {
            let pk = c.pcm.iter().map(|v| (*v as i32).abs()).max().unwrap_or(0);
            println!("decode ok {:.2}s frames {} peak {:.3} in {:?}", c.secs(), c.frames(), pk as f32 / 32768.0, t.elapsed());
        }
        Err(e) => return println!("decode err {e}"),
    }
    let (tx, rx) = channel::<Msg>();
    let b = Board::start(tx.clone());
    b.send(Cmd::Vol(0.0001));
    b.send(Cmd::Load(0, 0, file.clone()));
    let mut secs = 0.0;
    let until = Instant::now() + Duration::from_secs(10);
    while Instant::now() < until {
        if let Ok(Msg::Sb(SbEv::Loaded(i, _, r))) = rx.recv_timeout(Duration::from_millis(100)) {
            println!("loaded slot {i}: {r:?}");
            secs = r.unwrap_or(0.0);
            break;
        }
    }
    // نقيس اللي يوصل قناة Sample من ويندوز نفسه
    let lb = unsafe { loopback_peak(secs + 0.8, || b.send(Cmd::Try(0, 0))) };
    println!("loopback: {lb:?}");
    // على مغيّر الصوت، ومعه نسخة للسماعات، وصدى يكمل بعد النهاية
    b.send(Cmd::Mon(vec!["System"]));
    b.send(Cmd::Fx(Some(Fx { pitch: 5.0, echo: 40.0, ..Default::default() })));
    let t = Instant::now();
    b.send(Cmd::Try(0, 0));
    while t.elapsed() < Duration::from_secs_f32(secs + 5.0) {
        match rx.recv_timeout(Duration::from_millis(50)) {
            Ok(Msg::Sb(SbEv::Playing(v))) => println!("playing {v:?} at {:.2}s", t.elapsed().as_secs_f32()),
            Ok(Msg::Sb(SbEv::Err(e))) => println!("sb err {e}"),
            _ => {}
        }
    }
    while let Ok(m) = rx.try_recv() {
        if let Msg::Sb(e) = m {
            match e {
                SbEv::Playing(v) => println!("playing {v:?}"),
                SbEv::Err(e) => println!("sb err {e}"),
                _ => {}
            }
        }
    }
    drop(b);
    let dir = std::env::temp_dir().join("wxlr-rectest");
    let _ = std::fs::create_dir_all(&dir);
    let sine: Vec<f32> = (0..44100 * 2).map(|i| ((i / 2) as f32 * 440.0 * 6.2832 / 44100.0).sin() * 0.5).collect();
    let wp = dir.join("sine.wav");
    let _ = write_wav(&wp, &pcm(&sine).collect::<Vec<_>>(), 44100);
    match decode(&wp) {
        Ok(c) => println!("wav roundtrip {:.3}s peak {:.3}", c.secs(), c.pcm.iter().map(|v| (*v as i32).abs()).max().unwrap_or(0) as f32 / 32768.0),
        Err(e) => println!("wav roundtrip err {e}"),
    }
    let _ = std::fs::remove_file(&wp);
    let r = Rec::start(a.get(1).and_then(|s| s.parse().ok()).unwrap_or(1), dir.clone(), tx);
    std::thread::sleep(Duration::from_millis(1500));
    drop(r);
    if let Ok(Msg::Sb(SbEv::Rec(r))) = rx.recv_timeout(Duration::from_secs(5)) {
        match r {
            Ok((f, s)) => {
                let n = std::fs::metadata(dir.join(&f)).map(|m| m.len()).unwrap_or(0);
                println!("rec ok {f} {s:.2}s {n} bytes");
                let _ = std::fs::remove_file(dir.join(&f));
            }
            Err(e) => println!("rec result: {e}"),
        }
    }
    // آخر ثانيتين بعد ما سمع أربع
    let (tx, rx) = channel::<Msg>();
    let k = Back::start(a.get(1).and_then(|s| s.parse().ok()).unwrap_or(1), 2);
    std::thread::sleep(Duration::from_secs(4));
    if let Ok(g) = k.ring.lock() {
        println!("back holds {:.2}s of {} at {} err '{}' capacity {}", g.buf.len() as f32 / 2.0 / g.sr as f32, g.secs, g.sr, g.err, g.buf.capacity());
    }
    k.save(dir.clone(), tx);
    if let Ok(Msg::Sb(SbEv::Back(r))) = rx.recv_timeout(Duration::from_secs(5)) {
        println!("back result: {r:?}");
        if let Ok((f, _)) = r {
            let _ = std::fs::remove_file(dir.join(f));
        }
    }
    drop(k);
    let _ = std::fs::remove_dir(&dir);
}

#[cfg(debug_assertions)]
unsafe fn loopback_peak(secs: f32, go: impl FnOnce()) -> Result<(f32, usize), String> {
    let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).at("mmdev")?;
    let (_, r) = voice::ensure(&en, &AtomicBool::new(false))?;
    let cl: IAudioClient = r.Activate(CLSCTX_ALL, None).at("lact")?;
    let wf = cl.GetMixFormat().at("lfmt")?;
    let ch = (*wf).nChannels as usize;
    cl.Initialize(AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK, 2_000_000, 0, wf, None).at("linit")?;
    let cap: IAudioCaptureClient = cl.GetService().at("lsvc")?;
    cl.Start().at("lstart")?;
    go();
    let end = Instant::now() + Duration::from_secs_f32(secs);
    let (mut pk, mut nz) = (0f32, 0usize);
    while Instant::now() < end {
        std::thread::sleep(Duration::from_millis(10));
        while cap.GetNextPacketSize().unwrap_or(0) > 0 {
            let mut d: *mut u8 = std::ptr::null_mut();
            let (mut fr, mut fl) = (0u32, 0u32);
            if cap.GetBuffer(&mut d, &mut fr, &mut fl, None, None).is_err() {
                break;
            }
            if fl & (AUDCLNT_BUFFERFLAGS_SILENT.0 as u32) == 0 && !d.is_null() {
                for v in std::slice::from_raw_parts(d as *const f32, fr as usize * ch) {
                    if *v != 0.0 {
                        nz += 1;
                    }
                    pk = pk.max(v.abs());
                }
            }
            let _ = cap.ReleaseBuffer(fr);
        }
    }
    let _ = cl.Stop();
    Ok((pk, nz))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unplugged_recording() {
        let d = std::env::temp_dir().join(format!("xlr-rec-{}", std::process::id()));
        let gone = || Err("rnext".to_string());
        let (f, secs) = saved(gone(), keep(&vec![900i16; RATE as usize * 4], RATE, &d)).unwrap();
        assert!(d.join(&f).exists() && secs > 1.5);
        assert_eq!(saved(gone(), keep(&[], RATE, &d)), gone().map(|_: ()| (String::new(), 0.0)));
        assert_eq!(saved(Ok(()), keep(&[], RATE, &d)), Err("silent".into()));
        let _ = std::fs::remove_dir_all(&d);
    }
    #[test]
    fn trim_range() {
        let c = Clip { pcm: vec![0; RATE as usize * 2 * 2] };
        let n = c.frames();
        assert_eq!(c.range(0, 0), (0, n));
        assert_eq!(c.range(500, 1500), (RATE as usize / 2, RATE as usize * 3 / 2));
        assert_eq!(c.range(500, 0), (RATE as usize / 2, n));
        // نهاية بعد آخر الصوت = لآخره، وقص مقلوب أو فاضي = الصوت كله
        assert_eq!(c.range(500, 9000), (RATE as usize / 2, n));
        assert_eq!(c.range(1500, 500), (0, n));
        assert_eq!(c.range(5000, 0), (0, n));
    }

    /// ينتقل وهو يتحمّل، ويتبادل مع خانة فيها صوت: كل طول في مكانه
    #[test]
    fn swap_slots() {
        let d = std::env::temp_dir().join(format!("xlr-swap-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let file = |n: &str, secs: usize| {
            let p = d.join(n);
            write_wav(&p, &vec![900i16; RATE as usize * 2 * secs], RATE).unwrap();
            p
        };
        let (one, two) = (file("1.wav", 1), file("2.wav", 2));
        let (tx, rx) = channel::<Msg>();
        let b = Board::start(tx);
        let mut len = [0.0f32; 4];
        let mut wait = |want: [f32; 4]| {
            let end = Instant::now() + Duration::from_secs(10);
            while Instant::now() < end {
                if let Ok(Msg::Sb(SbEv::Loaded(i, 0, Ok(s)))) = rx.recv_timeout(Duration::from_millis(50)) {
                    len[i] = s;
                }
                if want.iter().zip(&len).all(|(w, l)| *w == 0.0 || (w - l).abs() < 0.05) {
                    return;
                }
            }
            panic!("{len:?} instead of {want:?}");
        };
        b.send(Cmd::Load(0, 0, one));
        b.send(Cmd::Swap(0, 3));
        wait([0.0, 0.0, 0.0, 1.0]);
        b.send(Cmd::Load(1, 0, two));
        wait([0.0, 2.0, 0.0, 1.0]);
        b.send(Cmd::Swap(3, 1));
        wait([0.0, 1.0, 0.0, 2.0]);
        drop(b);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn wave_peaks() {
        let mut pcm = vec![0i16; RATE as usize * 2];
        for v in &mut pcm[RATE as usize..] {
            *v = i16::MAX;
        }
        let w = Clip { pcm }.wave();
        assert_eq!(w.len(), WAVE_N);
        assert!(w[..WAVE_N / 2 - 1].iter().all(|v| *v == 0) && w[WAVE_N / 2 + 1..].iter().all(|v| *v > 250));
        assert_eq!(Clip { pcm: vec![5, 5] }.wave().len(), WAVE_N);
    }

    #[test]
    fn back_ring() {
        let mut g = Ring { buf: VecDeque::new(), sr: 1000, secs: 5, err: String::new() };
        // 7 ثواني: يبقى آخر 5
        for k in 0..7 {
            g.add(1000, &vec![k as f32 / 10.0; 2000]);
        }
        assert_eq!(g.buf.len(), 5 * 2000);
        assert_eq!((g.buf[0], g.buf[9999]), ((0.2f32 * 32767.0) as i16, (0.6f32 * 32767.0) as i16));
        // بعد الحفظ: الجاي فيه الجديد بس، لو كان قصير بعد
        assert_eq!(g.take().len(), 5 * 2000);
        g.add(1000, &vec![0.9; 600]);
        assert_eq!(g.take(), vec![(0.9f32 * 32767.0) as i16; 600]);
        assert!(g.take().is_empty());
        // سرعة ثانية = من جديد
        g.add(2000, &[0.5; 8]);
        assert_eq!((g.buf.len(), g.sr), (8, 2000));
        let b = Back { stop: Default::default(), ring: Arc::new(Mutex::new(Ring { buf: (0..20000).map(|v| v as i16).collect(), sr: 1000, secs: 10, err: String::new() })), src: 1 };
        b.secs(3);
        let g = b.ring.lock().unwrap();
        assert_eq!((g.buf.len(), g.buf[0]), (6000, 14000));
    }

    #[test]
    fn silent_ends() {
        let mut x = vec![0i16; 8000 * 2 * 3];
        assert_eq!(ends(&x, 8000), None);
        for v in &mut x[16000..32000] {
            *v = 5000;
        }
        // ثانية صوت في النص، ومعها 80 ملي ثانية من كل جهة
        assert_eq!(ends(&x, 8000), Some((8000 - 640, 15999 + 640)));
        assert_eq!(ends(&[], 8000), None);
    }

    #[test]
    fn trim_fade() {
        let clip = Arc::new(Clip { pcm: vec![0; 4000 * 2] });
        let part = |a, end| Play { slot: 0, track: 0, clip: clip.clone(), pos: a, a, end, loops: false, lvl: 1.0, out: 0.0, id: 0, fx: None };
        let p = part(1000, 3000);
        assert_eq!(p.fade(1000), 0.0);
        assert_eq!(p.fade(2000), 1.0);
        assert!(p.fade(2999) < 0.01);
        let whole = part(0, 4000);
        assert_eq!((whole.fade(0), whole.fade(3999)), (1.0, 1.0));
    }

    fn tone(hz: f32, from: usize, n: usize) -> Arc<Clip> {
        let mut pcm = vec![0i16; n * 2];
        for k in from..n {
            let v = ((k as f32 * hz * 6.2832 / RATE as f32).sin() * 9000.0) as i16;
            pcm[k * 2] = v;
            pcm[k * 2 + 1] = v;
        }
        Arc::new(Clip { pcm })
    }
    /// يشغلها لآخرها قطع صغيرة مثل الحقيقي، ويعطي اليسار
    fn run(p: &mut Play) -> Vec<f32> {
        let mut out = vec![];
        while !p.done() {
            let mut o = [0f32; 480];
            p.mix(&mut o, 1.0);
            out.extend(o.chunks_exact(2).map(|c| c[0]));
            assert!(out.len() < RATE as usize * 30);
        }
        out
    }
    fn power(x: &[f32], hz: f32) -> f32 {
        let (mut a, mut b) = (0f32, 0f32);
        for (k, v) in x.iter().enumerate() {
            let (s, c) = (k as f32 * hz * 6.2832 / RATE as f32).sin_cos();
            a += v * s;
            b += v * c;
        }
        (a * a + b * b).sqrt() / x.len() as f32
    }
    fn slot(clip: &Arc<Clip>, cut: (u32, u32), f: Fx) -> Play {
        Tr { clip: Some(clip.clone()), cut, ..Default::default() }.play(0, 0, false, &Some(f)).unwrap()
    }
    fn fx(pitch: f32, formant: f32, echo: f32) -> Fx {
        Fx { pitch, formant, echo, gain: 0.0, ..Default::default() }
    }

    #[test]
    fn voiced_play() {
        let r = RATE as usize;
        // نص ثانية سكوت وبعدها نغمة: لازم تطلع في نفس وقتها، وأعلى بثمان درجات، وبنفس الطول
        let c = tone(440.0, r / 2, r * 2);
        let x = run(&mut slot(&c, (0, 0), fx(12.0, 0.0, 0.0)));
        assert!((x.len() as i64 - 2 * r as i64).abs() <= 240, "{}", x.len());
        let on = x.iter().position(|v| v.abs() > 0.06).unwrap() as f32 / r as f32;
        assert!((on - 0.5).abs() < 0.035, "{on}");
        let mid = &x[r..r * 3 / 2];
        assert!(power(mid, 880.0) > power(mid, 440.0) * 50.0, "{} {}", power(mid, 880.0), power(mid, 440.0));
        // القص يبقى شغال مع الصوت المتغير
        let x = run(&mut slot(&c, (1000, 1500), fx(-5.0, 0.0, 0.0)));
        assert!((x.len() as i64 - r as i64 / 2).abs() <= 240);
        assert!(power(&x[4800..], 440.0 * 2f32.powf(-5.0 / 12.0)) > 0.02);
        // يتغير وهو شغال: يكمل من مكانه بدون سكتة
        let mut p = slot(&c, (600, 0), Fx { pitch: 0.0, formant: 0.0, mega: 60.0, ..fx(0.0, 0.0, 0.0) });
        let mut o = [0f32; 480];
        for _ in 0..40 {
            o.fill(0.0);
            p.mix(&mut o, 1.0);
        }
        let at = p.pos;
        p.voice(&Some(fx(7.0, 0.0, 0.0)));
        assert_eq!(p.pos, at);
        o.fill(0.0);
        p.mix(&mut o, 1.0);
        assert!(o.iter().any(|v| v.abs() > 0.1));
        p.voice(&None);
        o.fill(0.0);
        p.mix(&mut o, 1.0);
        assert_eq!((o[0], p.pos), (c.pcm[(at + 240) * 2] as f32 / 32768.0, at + 480));
    }

    /// كل وظيفة: أول ضغطة، والثانية وهو شغال، من زر نعرف متى ينترك ومن زر ما نعرف
    #[test]
    fn pad_functions() {
        use Act::*;
        for m in [PLAY_NEXT, PLAY_STOP, PLAY_FADE, STOP_UP, FADE_UP, LOOP] {
            assert_eq!((act(m, false, true), act(m, false, false)), (Next, Next), "{m}");
        }
        let on = |h| [PLAY_NEXT, PLAY_STOP, PLAY_FADE, STOP_UP, FADE_UP, LOOP].map(|m| act(m, true, h));
        assert_eq!(on(true), [Next, Stop, Fade, Next, Next, Stop]);
        assert_eq!(on(false), [Next, Stop, Fade, Stop, Fade, Stop]);
    }
    #[test]
    fn stack_order() {
        let tr = |ok: bool| Tr { loading: ok, ..Default::default() };
        let mut s = Slot { tr: vec![tr(true), tr(false), tr(true), tr(true)], ..Default::default() };
        let go = |s: &mut Slot| {
            s.last = s.next(0);
            s.last
        };
        // الثاني ملفه خربان: نتعداه، وبعد الأخير نرجع للأول
        assert_eq!([go(&mut s), go(&mut s), go(&mut s), go(&mut s)], [Some(0), Some(2), Some(3), Some(0)]);
        // انحذف واحد قبله: الترتيب يكمل من نفس المكان
        go(&mut s);
        s.want = Some((3, true));
        s.del(1);
        assert_eq!((s.last, s.want, go(&mut s)), (Some(1), Some((2, true)), Some(2)));
        s.del(2);
        assert_eq!((s.want, go(&mut s)), (None, Some(0)));
        // العشوائي يوصل لكل واحد
        s.rnd = true;
        assert_eq!([s.next(0), s.next(1), s.next(2)], [Some(0), Some(1), Some(0)]);
        s.tr.clear();
        assert_eq!((s.next(7), Slot::default().next(0)), (None, None));
    }
    /// يعيد نفسه بدون سكتة، ويخفت في نص ثانية، مع مغيّر الصوت وبدونه
    #[test]
    fn loop_and_fade() {
        let r = RATE as usize;
        let c = tone(440.0, 0, r / 2);
        for f in [None, Some(fx(4.0, 0.0, 0.0)), Some(fx(0.0, 0.0, 40.0))] {
            let mut p = Tr { clip: Some(c.clone()), cut: (100, 400), ..Default::default() }.play(0, 0, true, &f).unwrap();
            let turn = |p: &mut Play, secs: f32| {
                let mut out = vec![];
                while out.len() < (secs * r as f32) as usize && !p.done() {
                    let mut o = [0f32; 480];
                    p.mix(&mut o, 1.0);
                    out.extend(o.chunks_exact(2).map(|c| c[0].abs()));
                }
                out
            };
            // ثانيتين من صوت طوله 0.3 ثانية: ما وقف ولا سكت
            let x = turn(&mut p, 2.0);
            assert_eq!(x.len(), 2 * r);
            assert!(x[4800..].chunks(1200).all(|w| w.iter().any(|v| *v > 0.05)), "{:?}", f.is_some());
            assert!((4800..19200).contains(&p.pos));
            p.fade_out();
            let x = turn(&mut p, 2.0);
            assert!((x.len() as i64 - r as i64 / 2).abs() <= 480, "{}", x.len());
            let top = |w: &[f32]| w.iter().cloned().fold(0.0, f32::max);
            assert!(top(&x[..4800]) > top(&x[9600..14400]) && top(&x[9600..14400]) > top(&x[19200..]) && top(&x[23500..]) < 0.02);
            // انطفى التكرار وهو ماشي: يكمل لآخره ويوقف
            let mut p = Tr { clip: Some(c.clone()), cut: (100, 400), ..Default::default() }.play(0, 0, true, &f).unwrap();
            turn(&mut p, 1.0);
            let left = p.end - p.pos;
            p.once();
            let wet = f.as_ref().is_some_and(|f| f.echo > 0.0);
            let x = turn(&mut p, 9.0);
            assert!(if wet { x.len() > left && x.len() <= left + TAIL + 480 } else { x.len() - left <= 240 }, "{} {left}", x.len());
        }
    }

    #[test]
    fn echo_tail() {
        let r = RATE as usize;
        let c = tone(300.0, 0, r);
        // الصدى يكمل بعد النهاية ويهدأ من نفسه
        let x = run(&mut slot(&c, (0, 0), fx(0.0, 0.0, 45.0)));
        assert!(x.len() > r + r / 2 && x.len() <= r + TAIL + 240, "{}", x.len());
        assert!(x[r + 9600..r + 14400].iter().any(|v| v.abs() > 0.01));
        assert!(x[x.len() - 480..].iter().all(|v| v.abs() < 0.002));
    }

    #[test]
    fn silver_tail_is_long_and_ends_softly() {
        let r = RATE as usize;
        let c = tone(300.0, 0, r);
        let x = run(&mut slot(&c, (0, 0), Fx { silver: 60.0, ..fx(0.0, 0.0, 0.0) }));
        assert!(x.len() > r * 6 && x.len() <= r + LONG + 240, "{}", x.len());
        assert!(x[r * 5..r * 5 + 4800].iter().any(|v| v.abs() > 0.01));
        assert!(x[x.len() - 240..].iter().all(|v| v.abs() < 0.002));
    }
}
