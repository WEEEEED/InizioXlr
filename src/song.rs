// الأغاني مع مغيّر الصوت: يلقط اللي يشتغل في قنوات Music و System، يغيّره مثل صوتك، ويطلّعه من قناة Game،
// والقناة الأصلية تسكت عشان محد يسمع الثنتين مع بعض. كل واحد يسمع على حسب علامات التوجيه حقت القناة.
// ولو فيه لعبة أو برنامج على Game يبقى على حاله، والأغاني تطلع معه أو من قناة ثانية فاضية (شوف ways).
use crate::engine::Msg;
use crate::state::{GAME, MUSIC, SYSTEM};
use crate::voice::{active, ensure_named, At, Ev, Fx, Res, Stereo};
use std::collections::VecDeque;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::core::Interface;
use windows::Win32::Foundation::{S_OK, WAIT_OBJECT_0};
use windows::Win32::Media::Audio::Endpoints::{IAudioEndpointVolume, IAudioMeterInformation};
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Threading::{AvSetMmThreadCharacteristicsW, CreateEventW, WaitForSingleObject};

/// (مكانها في التوجيه، القناة، اسمها في ويندوز)
pub const LINES: [(usize, usize, &str); 2] = [(2, MUSIC, "Music"), (6, SYSTEM, "System")];
/// القنوات اللي ممكن تطلع منها الأغنية المتغيرة
pub const OUTS: [(usize, usize, &str); 3] = [(3, GAME, "Game"), LINES[1], LINES[0]];

/// من وين تطلع الأغنية المتغيرة
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Way {
    pub out: usize,
    /// مع البرامج اللي عليها: صوت القناة وتوجيهها ما نلمسهم، وإلا فهي لنا لحالنا
    pub shared: bool,
    /// كم نعلّي الأغنية عشان تطلع بمستواها الأصلي من قناة أوطى منها
    pub boost: f32,
}
impl Way {
    /// القنوات اللي تتغير: كلها إلا اللي نطلع منها
    pub fn lines(&self) -> [bool; LINES.len()] {
        LINES.map(|l| l.1 != OUTS[self.out].1)
    }
}
/// أكثر شي نعلّيها
const BOOST: f32 = 8.0;

/// إعدادات الشخص الحين: علامات القنوات (المكتومة بدون علامات) ومستوياتها، بترتيب LINES و OUTS
pub struct Now {
    pub rows: [[bool; 6]; LINES.len()],
    pub vols: [u8; LINES.len()],
    pub outs: [[bool; 6]; OUTS.len()],
    pub ovols: [u8; OUTS.len()],
    pub hear: bool,
}
impl Now {
    /// وين تطلع، وأي قناة تدخل فيها
    pub fn plan(&self, w: &Way) -> ([bool; 6], [bool; LINES.len()]) {
        let on = w.lines();
        let (out, inc) = plan(std::array::from_fn(|k| if on[k] { self.rows[k] } else { [false; 6] }), self.hear);
        (out, std::array::from_fn(|k| on[k] && inc[k]))
    }
    /// تقدر تطلع مع برامج القناة؟ لازم يسمعونها نفس الناس، وإلا توصل اللعبة لأحد ما تبيه يسمعها. ترجع كم نعلّيها
    pub fn share(&self, out: usize) -> Option<f32> {
        let (to, inc) = self.plan(&Way { out, ..Default::default() });
        if !to.contains(&true) {
            return Some(1.0);
        }
        let top = (0..LINES.len()).filter(|&k| inc[k] && self.rows[k].contains(&true)).map(|k| loud(self.vols[k])).fold(0f32, f32::max);
        let own = loud(self.ovols[out]);
        (to == self.outs[out]).then(|| if top <= own { 1.0 } else { top / own.max(1e-6) })
    }
    /// لسا تنفع بعد ما غيّر الشخص شي؟
    pub fn holds(&self, w: &Way) -> bool {
        !w.shared || self.share(w.out).is_some_and(|b| b <= (w.boost * 1.5).max(4.0))
    }
    /// كل الطرق بالترتيب. اللي مو مشتركة تنفع بس لو ما عليها برنامج ثاني.
    /// `game`: قبل شوي كان فيه لعبة على Game، فنخليها آخر شي عشان ما ننقل الأغنية كل ما سكتت اللعبة ورجعت
    pub fn ways(&self, game: bool) -> Vec<Way> {
        let free = |out| Some(Way { out, shared: false, boost: 1.0 });
        let with = |out, max: f32| self.share(out).filter(|b| *b <= max).map(|boost| Way { out, shared: true, boost });
        let mut w: Vec<Way> = [free(0), with(0, 2.0), free(1), free(2), with(0, BOOST), with(1, BOOST)].into_iter().flatten().collect();
        if game {
            w.rotate_left(1);
        }
        w
    }
}

/// (المستوى، كم ينزل الصوت بالديسيبل): مقيوسة من الجهاز نفسه، عشان الأغنية المتغيرة تطلع بنفس علوّها الأصلي
const LOUD: [(u8, f32); 18] = [(16, -77.9), (24, -71.9), (32, -65.8), (48, -57.1), (64, -49.9), (80, -43.2), (96, -37.1), (112, -31.8), (128, -26.9), (144, -22.8), (160, -19.4), (176, -16.0), (192, -12.8), (208, -9.6), (224, -6.2), (240, -3.0), (250, -0.94), (255, 0.0)];
pub fn loud(v: u8) -> f32 {
    let Some(i) = LOUD.iter().position(|x| v <= x.0) else { return 1.0 };
    if i == 0 {
        return if v == 16 { 10f32.powf(LOUD[0].1 / 20.0) } else { 0.0 };
    }
    let (a, b) = (LOUD[i - 1], LOUD[i]);
    let k = (v - a.0) as f32 / (b.0 - a.0) as f32;
    10f32.powf((a.1 + (b.1 - a.1) * k) / 20.0)
}

/// من علامات كل قناة: وين تطلع الأغنية المتغيرة، وأي قناة تدخل فيها
pub fn plan(rows: [[bool; 6]; LINES.len()], hear: bool) -> ([bool; 6], [bool; LINES.len()]) {
    let any = |r: &[bool; 6]| r.iter().any(|x| *x);
    // اللي توصل للشات أول، لأنها اللي يسمعونها معك
    let lead = rows.iter().find(|r| r[2]).or_else(|| rows.iter().find(|r| any(r))).copied();
    let mut out = lead.unwrap_or([false; 6]);
    let inc = rows.map(|r| !any(&r) || r == out);
    if hear && lead.is_some() {
        out[0] = true;
    }
    (out, inc)
}

/// كم ننتظر قبل ما نحاول مرة ثانية. القنوات كلها مشغولة: نشيك كل شوي لين تفضى وحدة
pub fn again(tries: u32, why: &str) -> Duration {
    Duration::from_millis(if why == BUSY { 1500 } else { [300, 700, 1500, 3000, 5000][tries.clamp(1, 5) as usize - 1] })
}
/// نقول له لو ما ضبط بعد كم مرة، مو من أول مرة
pub fn tell(tries: u32, why: &str) -> bool {
    why == BUSY || tries >= 4
}
/// فيه برنامج ثاني صوته على القناة
pub const BUSY: &str = "busy";
/// كم نرتاح قبل ما ندوّر قناة ثانية بعد ما انأخذت منا: أول مرتين على طول، ولو صارت ورا بعض نترك الأغنية على حالها شوي،
/// لأن كل نقلة تقطيعة يسمعها الشخص. `flips`: كم مرة انأخذت بعد لحظات من ما بدينا
pub fn rest(flips: u32) -> Duration {
    Duration::from_secs([0, 0, 5, 20, 60][flips.min(4) as usize])
}
/// برنامج طلع منه صوت على القناة
struct Heard {
    out: usize,
    pid: u32,
    sure: u32,  // كم مرة لقينا صوته هو
    maybe: u32, // كم مرة لقينا صوت ما ندري هو له أو لبرنامج يسمعه: ينمسح أول ما يسكت
}
static HEARD: Mutex<Vec<Heard>> = Mutex::new(vec![]);
/// كم مرة نلقى صوته لين نعتبره ماخذ القناة: في Game بعد أقل من نص ثانية، وغيرها بعد ثانيتين، عشان تنبيه قصير ما يقطع الأغنية.
/// مرة وحدة ما تكفي: اللي يسمع القناة يتأخر مقياسه عنا أول ما نبدأ
const POLL: Duration = Duration::from_millis(100);
const NEED: [u32; OUTS.len()] = [3, 14, 14];
/// كل شيكة كم نظرة، وبينهم مدة تكفي المقياس يتجدد
const LOOKS: usize = 5;
const LOOK: Duration = Duration::from_millis(12);

#[derive(Clone, Copy, PartialEq, Debug)]
enum Is {
    Quiet,
    Ear, // يسمع القناة بس
    Maybe, // هو أو اللي معه: واحد يشغّل والثاني يسمعه
    Player,
}
/// البرنامج اللي يلتقط صوت القناة (دسكورد مع «صوت صافي»، برامج البث) يبان في ويندوز كأنه يشغّل عليها، ومقياسه نسخة من القناة
/// كلها: كان ينحسب لعبة، فنترك له القناة ونرجع لها مرات بالثانية والأغنية تتقطع. لو كل صوت القناة منا واللي عنده نفسه، فهو يسمعنا
fn is(own: f32, line: f32, ours: f32, more: bool) -> Is {
    let whole = |v: f32| (v - line).abs() <= line * 0.02;
    if own <= 0.00001 {
        Is::Quiet
    } else if !whole(own) {
        Is::Player
    } else if ours > 0.00001 && whole(ours) {
        Is::Ear
    } else if more {
        Is::Maybe
    } else {
        Is::Player
    }
}
/// حكم النظرات كلها. المقاييس ما تتجدد بنفس اللحظة، فنظرة وحدة ما تكفي
fn verdict(v: &[Is]) -> Is {
    if v.contains(&Is::Ear) {
        Is::Ear
    } else if v.len() < 3 || v[v.len() - 3..].contains(&Is::Quiet) {
        Is::Quiet
    } else if v[v.len() - 3..].contains(&Is::Maybe) {
        Is::Maybe
    } else {
        Is::Player
    }
}
/// `first`: قبل ما نبدأ، وقتها أي صوت يكفي. لو توها وقفت أغنيتنا يبقى صداها عند اللي يسمع القناة شوي، فنعطيه وقت يسكت
unsafe fn others(d: &IMMDevice, out: usize, first: bool) -> bool {
    let Ok(l) = d.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None).and_then(|m| m.GetSessionEnumerator()) else { return false };
    let Ok(line) = d.Activate::<IAudioMeterInformation>(CLSCTX_ALL, None) else { return false };
    let me = std::process::id();
    let (mut all, mut ours) = (vec![], vec![]);
    for k in 0..l.GetCount().unwrap_or(0) {
        let Ok(s) = l.GetSession(k).and_then(|s| s.cast::<IAudioSessionControl2>()) else { continue };
        let pid = s.GetProcessId().unwrap_or(0);
        if pid == 0 || s.IsSystemSoundsSession() == S_OK || !s.GetState().is_ok_and(|x| x == AudioSessionStateActive) {
            continue;
        }
        let Ok(m) = s.cast::<IAudioMeterInformation>() else { continue };
        if pid == me {
            ours.push(m);
        } else {
            all.push((pid, m, vec![]));
        }
    }
    let peak = |m: &IAudioMeterInformation| m.GetPeakValue().unwrap_or(0.0);
    for i in 0..if all.is_empty() { 0 } else if first { LOOKS * 5 } else { LOOKS } {
        if first && i > 2 && all.iter().all(|a| a.2[i - 3..].iter().all(|x| *x == Is::Quiet)) {
            break;
        }
        if i > 0 {
            std::thread::sleep(LOOK);
        }
        let (whole, mine) = (peak(&line), if first { 0.0 } else { ours.iter().map(peak).fold(0f32, f32::max) });
        let own: Vec<f32> = all.iter().map(|a| peak(&a.1)).collect();
        for (k, a) in all.iter_mut().enumerate() {
            a.2.push(is(own[k], whole, mine, own.iter().enumerate().any(|(n, p)| n != k && *p > 0.00001)));
        }
    }
    let mut heard = HEARD.lock().unwrap_or_else(|e| e.into_inner());
    let mut busy = false;
    for (pid, _, v) in &all {
        let i = heard.iter().position(|h| h.out == out && h.pid == *pid).unwrap_or_else(|| {
            heard.push(Heard { out, pid: *pid, sure: 0, maybe: 0 });
            heard.len() - 1
        });
        let (h, now) = (&mut heard[i], verdict(v));
        match now {
            Is::Player => h.sure = h.sure.saturating_add(1),
            Is::Maybe => h.maybe = h.maybe.saturating_add(1),
            Is::Ear => (h.sure, h.maybe) = (0, 0),
            Is::Quiet => h.maybe = 0,
        }
        busy |= h.sure.saturating_add(h.maybe) >= NEED[out] || (first && matches!(now, Is::Player | Is::Maybe));
    }
    // سكت وقفل صوته: التنبيه الجاي ينحسب من جديد
    heard.retain(|h| h.out != out || out == 0 || all.iter().any(|a| a.0 == h.pid));
    busy
}

/// مستوى كل قناة، وآخر شي كم نعلّي الناتج
type Gains = [AtomicU32; LINES.len() + 1];
pub struct Songs {
    stop: Arc<AtomicBool>,
    fx: Arc<Mutex<(Fx, u32)>>,
    gain: Arc<Gains>,
    th: Option<std::thread::JoinHandle<()>>,
}
impl Songs {
    pub fn start(id: u32, fx: Fx, ways: Vec<Way>, tx: Sender<Msg>) -> Songs {
        let stop = Arc::new(AtomicBool::new(false));
        let shared = Arc::new(Mutex::new((fx, 1u32)));
        let gain: Arc<Gains> = Arc::default();
        let (s2, f2, g2) = (stop.clone(), shared.clone(), gain.clone());
        let th = std::thread::Builder::new()
            .name("songs".into())
            .spawn(move || {
                let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| unsafe { stream(id, &s2, &f2, &g2, &ways, &tx) }));
                let why = match r {
                    Ok(Ok(())) => String::new(),
                    Ok(Err(e)) => e,
                    Err(_) => "crash".into(),
                };
                let _ = tx.send(Msg::Song(id, Err(why)));
            })
            .ok();
        Songs { stop, fx: shared, gain, th }
    }
    pub fn set(&self, fx: &Fx) {
        if let Ok(mut g) = self.fx.lock() {
            g.0 = fx.clone();
            g.1 = g.1.wrapping_add(1);
        }
    }
    pub fn gain(&self, i: usize, v: f32) {
        self.gain[i].store(v.to_bits(), Ordering::Relaxed);
    }
    /// مستوى القناة اللي نطلع منها: نعوضه عشان الأغنية تطلع بمستواها هي
    pub fn out(&self, v: u8) {
        self.gain[LINES.len()].store((1.0 / loud(v).max(1e-6)).to_bits(), Ordering::Relaxed);
    }
}
impl Drop for Songs {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(t) = self.th.take() {
            let _ = t.join();
        }
    }
}

struct Over(Arc<AtomicBool>);
impl Drop for Over {
    fn drop(&mut self) {
        self.0.store(true, Ordering::SeqCst);
    }
}
struct Line {
    i: usize,
    cc: IAudioClient,
    cap: IAudioCaptureClient,
    ch: usize,
    vol: Option<IAudioEndpointVolume>,
    win: f32, // مستوى القناة في ويندوز (اللقط ما يشوفه)
    g: f32,
    q: VecDeque<[f32; 2]>,
    ready: bool,
}

/// نسخة من شكل الصوت حق القناة على نفس السرعة، كلها أرقام عشرية
unsafe fn shape(c: &IAudioClient, sr: Option<u32>) -> Res<(Vec<u8>, usize, u32)> {
    let f = c.GetMixFormat().at("sfmt")?;
    let mut b = std::slice::from_raw_parts(f as *const u8, 18 + (*f).cbSize as usize).to_vec();
    CoTaskMemFree(Some(f as *const c_void));
    let w = b.as_mut_ptr() as *mut WAVEFORMATEX;
    if (*w).wBitsPerSample != 32 || (*w).nChannels == 0 {
        return Err("sbits".into());
    }
    if let Some(sr) = sr {
        (*w).nSamplesPerSec = sr;
        (*w).nAvgBytesPerSec = sr * (*w).nBlockAlign as u32;
    }
    let (ch, sr) = ((*w).nChannels as usize, (*w).nSamplesPerSec);
    Ok((b, ch, sr))
}
/// مستوى القناة في ويندوز
unsafe fn level(v: &Option<IAudioEndpointVolume>) -> f32 {
    let Some(v) = v else { return 1.0 };
    if v.GetMute().is_ok_and(|m| m.as_bool()) {
        return 0.0;
    }
    v.GetMasterVolumeLevel().map(|d| 10f32.powf(d / 20.0)).unwrap_or(1.0)
}
unsafe fn line(en: &IMMDeviceEnumerator, i: usize, sr: u32) -> Res<Option<Line>> {
    let Some(d) = active(en, eRender, LINES[i].2) else { return Ok(None) };
    let cc: IAudioClient = d.Activate(CLSCTX_ALL, None).at("lact")?;
    let (b, ch, own) = shape(&cc, None)?;
    let (b, fl) = if own == sr { (b, 0) } else { (shape(&cc, Some(sr))?.0, AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY) };
    cc.Initialize(AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK | fl, 2_000_000, 0, b.as_ptr() as *const WAVEFORMATEX, None).at("linit")?;
    let cap: IAudioCaptureClient = cc.GetService().at("lsvc")?;
    cc.Start().at("lstart")?;
    Ok(Some(Line { i, cc, cap, ch, vol: d.Activate(CLSCTX_ALL, None).ok(), win: 1.0, g: 0.0, q: VecDeque::with_capacity(16384), ready: false }))
}
impl Line {
    unsafe fn pull(&mut self) -> Res {
        loop {
            if self.cap.GetNextPacketSize().at("lnext")? == 0 {
                return Ok(());
            }
            let mut p: *mut u8 = std::ptr::null_mut();
            let (mut n, mut fl) = (0u32, 0u32);
            self.cap.GetBuffer(&mut p, &mut n, &mut fl, None, None).at("lget")?;
            if fl & (AUDCLNT_BUFFERFLAGS_SILENT.0 as u32) != 0 || p.is_null() {
                self.q.extend(std::iter::repeat([0.0; 2]).take(n as usize));
            } else {
                let s = std::slice::from_raw_parts(p as *const f32, n as usize * self.ch);
                self.q.extend(s.chunks_exact(self.ch).map(|f| [f[0], f[self.ch.min(2) - 1]]));
            }
            let _ = self.cap.ReleaseBuffer(n);
        }
    }
}

unsafe fn place(en: &IMMDeviceEnumerator, out: usize) -> Option<IMMDevice> {
    // تجربة على مخرج ثاني بدل Game (نسخة المطور بس)
    #[cfg(debug_assertions)]
    if let Some(n) = std::env::var("WXLR_SONGGAME").ok().filter(|_| out == 0) {
        return crate::voice::by_name(en, &n);
    }
    active(en, eRender, OUTS[out].2)
}

unsafe fn stream(id: u32, stop: &AtomicBool, shared: &Mutex<(Fx, u32)>, gain: &Gains, ways: &[Way], tx: &Sender<Msg>) -> Res {
    let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).at("mmdev")?;
    let mut pick = None;
    for w in ways {
        // أول وحدة هي الأساس، والباقي ننتقل لها لو كانت موجودة وشغالة
        let d = match w.out {
            0 if place(&en, 0).is_none() => ensure_named(&en, stop, OUTS[0].2)?,
            o => match place(&en, o) {
                Some(d) => d,
                None => continue,
            },
        };
        if w.shared || !others(&d, w.out, true) {
            pick = Some((*w, d));
            break;
        }
    }
    let Some((way, out)) = pick else { return Err(BUSY.into()) };
    let rc: IAudioClient = out.Activate(CLSCTX_ALL, None).at("sact")?;
    let (b, rch, sr) = shape(&rc, None)?;
    let ev = Ev(CreateEventW(None, false, false, None).at("event")?);
    rc.Initialize(AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_EVENTCALLBACK, 400_000, 0, b.as_ptr() as *const WAVEFORMATEX, None).at("sinit")?;
    rc.SetEventHandle(ev.0).at("sev")?;
    let size = rc.GetBufferSize().at("sbuf")?;
    let ren: IAudioRenderClient = rc.GetService().at("ssvc")?;
    let mut per = 0i64;
    let _ = rc.GetDevicePeriod(Some(&mut per), None);
    let per = ((per.max(30_000) as f64 / 10_000_000.0) * sr as f64) as usize;
    let ovol: Option<IAudioEndpointVolume> = out.Activate(CLSCTX_ALL, None).ok();

    let mut lines = vec![];
    for i in (0..LINES.len()).filter(|&i| way.lines()[i]) {
        lines.extend(line(&en, i, sr)?);
    }
    if lines.is_empty() {
        return Err("nosample".into());
    }
    let mut fx = Stereo::new(sr as f32);
    let mut gen = 0u32;
    let mut ti = 0u32;
    let _ = AvSetMmThreadCharacteristicsW(windows::core::w!("Pro Audio"), &mut ti);
    ren.GetBuffer((per * 2) as u32).at("spre")?;
    ren.ReleaseBuffer((per * 2) as u32, AUDCLNT_BUFFERFLAGS_SILENT.0 as u32).at("spre2")?;
    rc.Start().at("sstart")?;
    // لو اشتغل برنامج على القناة وهي لنا لحالنا نرجّعها له على طول وندوّر غيرها. خيط لحاله عشان ما يقطّع الأغنية
    let over = Arc::new(AtomicBool::new(false));
    let taken = Arc::new(AtomicBool::new(false));
    let _bye = Over(over.clone());
    let t2 = taken.clone();
    let watch = move || unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let Ok(en) = CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL) else { return };
        let Some(d) = place(&en, way.out) else { return };
        while !over.load(Ordering::SeqCst) {
            if others(&d, way.out, false) {
                taken.store(true, Ordering::SeqCst);
                return;
            }
            std::thread::sleep(POLL);
        }
    };
    if !way.shared {
        let _ = std::thread::Builder::new().name("songs-out".into()).spawn(watch);
    }
    let _ = tx.send(Msg::Song(id, Ok(way)));

    let (mut l, mut r) = (vec![0f32; size as usize], vec![0f32; size as usize]);
    let (mut last, mut seen) = (Instant::now(), None::<Instant>);
    let mut quiet = usize::MAX / 2; // كم مر والكل ساكت
    let (mut up, mut lim) = (1f32, 1f32); // كم نعلّي الناتج، وكم ننزله لو زاد عن الحد
    let ease = 1.0 - (-1.0 / (0.02 * sr as f32)).exp();
    #[cfg(debug_assertions)]
    let (log, mut dbg) = (std::env::var("WXLR_SONGLOG").ok(), (Instant::now(), 0f32, 0f32, 0u32, 0usize));
    while !stop.load(Ordering::SeqCst) {
        if t2.load(Ordering::SeqCst) {
            return Err(BUSY.into());
        }
        if WaitForSingleObject(ev.0, 200) != WAIT_OBJECT_0 {
            if last.elapsed() > Duration::from_secs(3) {
                return Err("stall".into());
            }
            continue;
        }
        last = Instant::now();
        if seen.is_none_or(|t| t.elapsed() > Duration::from_millis(40)) {
            seen = Some(Instant::now());
            let o = level(&ovol).max(0.0001);
            for x in &mut lines {
                x.win = (level(&x.vol) / o).min(4.0);
            }
        }
        if let Ok(g) = shared.try_lock() {
            if g.1 != gen {
                #[allow(unused_mut)]
                let mut f = g.0.clone();
                // نسخة المطور: طبقة للأغنية بس، والصوت يبقى مثل ما هو
                #[cfg(debug_assertions)]
                if let Some(p) = std::env::var("WXLR_SONGPITCH").ok().and_then(|p| p.parse().ok()) {
                    f.pitch = p;
                }
                fx.set(&f);
                gen = g.1;
            }
        }
        for x in &mut lines {
            x.pull()?;
        }
        let pad = rc.GetCurrentPadding().at("spad")? as usize;
        let n = (per * 2).min(size as usize).saturating_sub(pad);
        if n == 0 {
            continue;
        }
        l[..n].fill(0.0);
        r[..n].fill(0.0);
        for x in &mut lines {
            let want = f32::from_bits(gain[x.i].load(Ordering::Relaxed)) * x.win;
            // شوي زيادة قبل ما نبدأ، عشان ما يتقطع لو تأخرت قطعة
            if !x.ready && x.q.len() >= n + per {
                x.ready = true;
            }
            if x.q.len() > n + per * 8 {
                let cut = x.q.len() - n - per;
                x.q.drain(..cut);
            }
            for k in 0..n {
                x.g += (want - x.g) * ease;
                if x.ready {
                    let Some(s) = x.q.pop_front() else {
                        x.ready = false;
                        #[cfg(debug_assertions)]
                        {
                            dbg.3 += 1;
                        }
                        continue;
                    };
                    l[k] += s[0] * x.g;
                    r[k] += s[1] * x.g;
                }
            }
        }
        let top = l[..n].iter().chain(&r[..n]).fold(0f32, |a, v| a.max(v.abs()));
        quiet = if top > 0.00001 { 0 } else { quiet.saturating_add(n) };
        let idle = quiet > sr as usize * 14; // بعد ما يخلص الصدى نرتاح
        if !idle {
            fx.process(&mut l[..n], &mut r[..n]);
        }
        let want = f32::from_bits(gain[LINES.len()].load(Ordering::Relaxed)).clamp(1.0, if way.shared { way.boost.max(4.0) * 1.5 } else { 1e5 });
        boost(&mut l[..n], &mut r[..n], want, ease, &mut up, &mut lim);
        #[cfg(debug_assertions)]
        if let Some(p) = &log {
            dbg.1 = dbg.1.max(top);
            dbg.2 = dbg.2.max(l[..n].iter().fold(0f32, |a, v| a.max(v.abs())));
            dbg.4 = lines.iter().map(|x| x.q.len()).max().unwrap_or(0);
            if dbg.0.elapsed() > Duration::from_secs(1) {
                use std::io::Write;
                if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(p) {
                    let _ = writeln!(f, "{}{} up {up:.2} lim {lim:.2} in {:.1}dB out {:.1}dB gaps {} left {} n {n} per {per} gain {:?} win {:?}", OUTS[way.out].2, if way.shared { "+" } else { "" }, 20.0 * dbg.1.max(1e-6).log10(), 20.0 * dbg.2.max(1e-6).log10(), dbg.3, dbg.4, lines.iter().map(|x| x.g).collect::<Vec<_>>(), lines.iter().map(|x| x.win).collect::<Vec<_>>());
                }
                dbg = (Instant::now(), 0.0, 0.0, 0, 0);
            }
        }
        // تجربة بدون صوت (نسخة المطور بس)
        #[cfg(debug_assertions)]
        if std::env::var_os("WXLR_MUTE").is_some() {
            l[..n].fill(0.0);
            r[..n].fill(0.0);
        }
        let p = ren.GetBuffer(n as u32).at("sget")?;
        let o = std::slice::from_raw_parts_mut(p as *mut f32, n * rch);
        for (k, f) in o.chunks_exact_mut(rch).enumerate() {
            for (c, v) in f.iter_mut().enumerate() {
                *v = match c {
                    0 => l[k],
                    1 => r[k],
                    _ => 0.0,
                };
            }
        }
        let _ = ren.ReleaseBuffer(n as u32, 0);
    }
    for x in &lines {
        let _ = x.cc.Stop();
    }
    let _ = rc.Stop();
    Ok(())
}

/// يعلّي الناتج لمستواه الأصلي، وينزله لحظة لو زاد عن الحد عشان ما يخربش
fn boost(l: &mut [f32], r: &mut [f32], want: f32, ease: f32, up: &mut f32, lim: &mut f32) {
    let n = l.len().max(1);
    if (want - 1.0).abs() < 1e-3 && (*up - 1.0).abs() < 1e-3 && *lim > 0.999 {
        return;
    }
    let mut top = 0f32;
    for (a, b) in l.iter_mut().zip(r.iter_mut()) {
        *up += (want - *up) * ease;
        *a *= *up;
        *b *= *up;
        top = top.max(a.abs()).max(b.abs());
    }
    let need = if top > 0.97 { 0.97 / top } else { 1.0 };
    let from = *lim;
    *lim = if need < from { need } else { from + (need - from) * (n as f32 / 9600.0).min(1.0) };
    for (k, (a, b)) in l.iter_mut().zip(r.iter_mut()).enumerate() {
        let g = from + (*lim - from) * ((k + 1) as f32 / n as f32 * 4.0).min(1.0);
        *a = (*a * g).clamp(-0.99, 0.99);
        *b = (*b * g).clamp(-0.99, 0.99);
    }
}

/// يقيس مستوى الصوت اللي يعطيه الجهاز لكل رقم: نغمة في قناة Game توصل للسامبلر بس، ومحد يسمعها
#[cfg(debug_assertions)]
pub fn curve() {
    let list = crate::tusb::api().unwrap().devices();
    let mut d = crate::goxlr::Dev::connect(list.first().unwrap(), Box::new(|_| {})).unwrap();
    let (mut l, mut r) = (vec![0u8; 22], vec![0u8; 22]);
    d.set_routing(0x0a, &l).unwrap();
    d.set_routing(0x0b, &r).unwrap();
    l[crate::state::OUT_POS[3].0] = 0x20;
    r[crate::state::OUT_POS[3].1] = 0x20;
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).unwrap();
        let st = AtomicBool::new(false);
        let out = ensure_named(&en, &st, OUTS[0].2).unwrap();
        let (cdev, _) = crate::voice::ensure(&en, &st).unwrap();
        let rc: IAudioClient = out.Activate(CLSCTX_ALL, None).unwrap();
        let (b, rch, sr) = shape(&rc, None).unwrap();
        rc.Initialize(AUDCLNT_SHAREMODE_SHARED, 0, 10_000_000, 0, b.as_ptr() as *const WAVEFORMATEX, None).unwrap();
        let size = rc.GetBufferSize().unwrap();
        let ren: IAudioRenderClient = rc.GetService().unwrap();
        let cc: IAudioClient = cdev.Activate(CLSCTX_ALL, None).unwrap();
        let (b, cch, csr) = shape(&cc, None).unwrap();
        cc.Initialize(AUDCLNT_SHAREMODE_SHARED, 0, 10_000_000, 0, b.as_ptr() as *const WAVEFORMATEX, None).unwrap();
        let cap: IAudioCaptureClient = cc.GetService().unwrap();
        println!("out {rch}ch {sr} in {cch}ch {csr}");
        let mut ph = 0f32;
        let fill = |ph: &mut f32| {
            let n = size - rc.GetCurrentPadding().unwrap();
            if n > 0 {
                let p = ren.GetBuffer(n).unwrap();
                for f in std::slice::from_raw_parts_mut(p as *mut f32, n as usize * rch).chunks_exact_mut(rch) {
                    *ph += 3000.0 / sr as f32;
                    *ph -= ph.floor();
                    f.fill((*ph * std::f32::consts::TAU).sin() * 0.25);
                }
                ren.ReleaseBuffer(n, 0).unwrap();
            }
        };
        fill(&mut ph);
        rc.Start().unwrap();
        cc.Start().unwrap();
        d.set_muted(crate::state::GAME, false).unwrap();
        d.set_routing(0x0a, &l).unwrap();
        d.set_routing(0x0b, &r).unwrap();
        let take = |ph: &mut f32, ms: u64| -> (Vec<f32>, Vec<f32>) {
            let t = Instant::now();
            let (mut a, mut b) = (vec![], vec![]);
            while t.elapsed() < Duration::from_millis(ms) {
                fill(ph);
                while cap.GetNextPacketSize().unwrap() > 0 {
                    let mut p: *mut u8 = std::ptr::null_mut();
                    let (mut n, mut fl) = (0u32, 0u32);
                    cap.GetBuffer(&mut p, &mut n, &mut fl, None, None).unwrap();
                    for f in std::slice::from_raw_parts(p as *const f32, n as usize * cch).chunks_exact(cch) {
                        a.push(f[0]);
                        b.push(f[cch - 1]);
                    }
                    cap.ReleaseBuffer(n).unwrap();
                }
                std::thread::sleep(Duration::from_millis(5));
            }
            (a, b)
        };
        let amp = |x: &[f32]| {
            let (mut c, mut s) = (0f64, 0f64);
            for (i, v) in x.iter().enumerate() {
                let w = 0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / x.len() as f64).cos();
                let a = std::f64::consts::TAU * 3000.0 * i as f64 / csr as f64;
                c += *v as f64 * a.cos() * w;
                s += *v as f64 * a.sin() * w;
            }
            (c.hypot(s) * 4.0 / x.len() as f64).max(1e-9)
        };
        for v in [255u8, 250, 240, 224, 208, 192, 176, 160, 144, 128, 112, 96, 80, 64, 48, 32, 24, 16, 8, 4, 2, 1, 0, 255] {
            d.set_volume(crate::state::GAME, v).unwrap();
            take(&mut ph, 180);
            let (a, b) = take(&mut ph, 260);
            println!("{v} {:.2} {:.2}", 20.0 * (amp(&a) / 0.25).log10(), 20.0 * (amp(&b) / 0.25).log10());
        }
        l.fill(0);
        r.fill(0);
        d.set_routing(0x0a, &l).unwrap();
        d.set_routing(0x0b, &r).unwrap();
        d.set_volume(crate::state::GAME, 128).unwrap();
        let _ = rc.Stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const OFF: [bool; 6] = [false; 6];
    #[test]
    fn who_hears_the_song() {
        let usual = [true, true, false, false, true, false];
        let chat = [true, true, true, false, true, false];
        // نفس العلامات: الثنتين مع بعض
        assert_eq!(plan([usual, usual], false), (usual, [true, true]));
        // Music للشات: هم يسمعونها متغيرة، و System تبقى على حالها وما توصلهم
        assert_eq!(plan([chat, usual], false), (chat, [true, false]));
        assert_eq!(plan([usual, chat], false), (chat, [false, true]));
        // مكتومة أو بدون علامات
        assert_eq!(plan([OFF, usual], false), (usual, [true, true]));
        assert_eq!(plan([OFF, OFF], true), (OFF, [true, true]));
        // يسمع نفسه: يسمع الأغنية بعد حتى لو ما وصّلها للسماعات
        let quiet = [false, true, true, false, false, false];
        assert_eq!(plan([quiet, OFF], true).0, [true, true, true, false, false, false]);
    }
    #[test]
    fn a_game_stays_as_it_is() {
        let usual = [true, true, false, false, true, false];
        let chat = [true, true, true, false, true, false];
        let now = |music, system, game, v: [u8; 3]| Now { rows: [music, system], vols: [v[0], v[1]], outs: [game, system, music], ovols: [v[2], v[1], v[0]], hear: false };
        let list = |n: &Now| n.ways(false).iter().map(|w| (OUTS[w.out].2, w.shared)).collect::<Vec<_>>();
        // العادي: نفس العلامات، فتطلع مع اللعبة والثنتين يتغيرون
        let n = now(usual, usual, usual, [200, 200, 255]);
        assert_eq!(list(&n)[..2], [("Game", false), ("Game", true)]);
        assert_eq!(n.ways(false)[1].lines(), [true, true]);
        // Music توصل للشات واللعبة لا: ما نطلع مع اللعبة عشان ما يسمعونها، ندوّر قناة فاضية
        let n = now(chat, usual, usual, [200, 200, 255]);
        assert_eq!(list(&n), [("Game", false), ("System", false), ("Music", false)]);
        assert_eq!(n.ways(false)[1].lines(), [true, false]);
        assert_eq!(n.plan(&n.ways(false)[1]), (chat, [true, false]));
        assert_eq!(n.plan(&n.ways(false)[2]), (usual, [false, true]));
        // Game ما لها علامات: البرنامج اللي عليها يبقى ساكت
        assert!(!list(&now(usual, usual, OFF, [200, 200, 255])).contains(&("Game", true)));
        // Game واطية: القناة الفاضية أول، وبعدها نعلّي الأغنية
        let n = now(usual, usual, usual, [200, 200, 144]);
        assert_eq!(list(&n), [("Game", false), ("System", false), ("Music", false), ("Game", true), ("System", true)]);
        assert!(n.holds(&n.ways(false)[3]));
        // اللعبة تسكت وترجع: ما نرجع لقناتها كل شوي
        assert_eq!(n.ways(true).last(), n.ways(false).first());
        // واطية مرة: ما نطلع معها
        assert!(!list(&now(usual, usual, usual, [255, 200, 64])).contains(&("Game", true)));
        // غيّر العلامات وهي شغالة: ندوّر غيرها
        let w = now(usual, usual, usual, [200, 200, 255]).ways(false)[1];
        assert!(now(usual, usual, usual, [120, 255, 240]).holds(&w));
        assert!(!now(chat, usual, usual, [200, 200, 255]).holds(&w));
        assert!(!now(usual, usual, usual, [200, 200, 64]).holds(&w));
        // كتم كل شي: ما فيه شي ينسمع، فنبقى
        assert!(now(OFF, OFF, usual, [200, 200, 255]).holds(&w));
    }
    #[test]
    fn boost_never_clips() {
        let (mut up, mut lim) = (1f32, 1f32);
        let (mut top, mut ph) = (0f32, 0f32);
        for b in 0..200 {
            let mut l: Vec<f32> = (0..480).map(|_| { ph += 0.0576; ph.sin() * if b < 100 { 0.5 } else { 0.05 } }).collect();
            let mut r = l.clone();
            boost(&mut l, &mut r, 4.0, 0.001, &mut up, &mut lim);
            top = l.iter().fold(0f32, |a, v| a.max(v.abs()));
            assert!(top < 1.0);
            if b == 99 {
                assert!(top > 0.9 && lim < 0.6);
            }
        }
        // الواطي يطلع بمستواه: 4 أضعاف
        assert!((top - 0.2).abs() < 0.01 && lim > 0.99, "{top} {lim}");
        let (mut l, mut r) = (vec![0.3f32; 480], vec![0.3f32; 480]);
        boost(&mut l, &mut r, 1.0, 0.001, &mut 1.0, &mut 1.0);
        assert_eq!(l, vec![0.3f32; 480]);
    }
    #[test]
    fn tries_again_by_itself() {
        // أول مرة ما تضبط: يعيد بسرعة وبدون ما يقول شي
        assert!(again(1, "linit") < Duration::from_secs(1) && !tell(1, "linit"));
        assert!(again(99, "linit") == Duration::from_secs(5) && tell(4, "linit"));
        // كل القنوات مشغولة: يقول له من البداية، ويشيك كل شوي
        assert!(tell(1, BUSY) && again(50, BUSY) < Duration::from_secs(2));
    }
    /// برنامج ثاني على القناة: يسمعها بس مثل دسكورد مع «صوت صافي»، أو يشغّل عليها صوت مثل اللعبة
    #[test]
    #[ignore]
    fn helper() {
        let (name, plays) = (std::env::var("WXLR_SONGGAME").unwrap(), std::env::var("WXLR_HELPER").unwrap() == "plays");
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).unwrap();
            let d = crate::voice::by_name(&en, &name).unwrap();
            let c: IAudioClient = d.Activate(CLSCTX_ALL, None).unwrap();
            let (b, ch, sr) = shape(&c, None).unwrap();
            c.Initialize(AUDCLNT_SHAREMODE_SHARED, if plays { 0 } else { AUDCLNT_STREAMFLAGS_LOOPBACK }, 2_000_000, 0, b.as_ptr() as *const WAVEFORMATEX, None).unwrap();
            let size = c.GetBufferSize().unwrap();
            c.Start().unwrap();
            let mut ph = 0f32;
            loop {
                std::thread::sleep(Duration::from_millis(10));
                if plays {
                    let r: IAudioRenderClient = c.GetService().unwrap();
                    let n = size - c.GetCurrentPadding().unwrap();
                    if n == 0 {
                        continue;
                    }
                    let p = r.GetBuffer(n).unwrap();
                    for f in std::slice::from_raw_parts_mut(p as *mut f32, n as usize * ch).chunks_exact_mut(ch) {
                        ph = (ph + 440.0 / sr as f32).fract();
                        f.fill((ph * std::f32::consts::TAU).sin() * 0.002);
                    }
                    r.ReleaseBuffer(n, 0).unwrap();
                } else {
                    let r: IAudioCaptureClient = c.GetService().unwrap();
                    while r.GetNextPacketSize().unwrap() > 0 {
                        let (mut p, mut n, mut fl) = (std::ptr::null_mut(), 0, 0);
                        r.GetBuffer(&mut p, &mut n, &mut fl, None, None).unwrap();
                        r.ReleaseBuffer(n).unwrap();
                    }
                }
            }
        }
    }
    /// على مخرج ما أحد يسمعه، ولازم يكون فيه أي صوت على Music وقتها:
    /// WXLR_SONGGAME="Steam Streaming Speakers" cargo test a_listener_is_not_a_game -- --ignored --nocapture
    #[test]
    #[ignore]
    fn a_listener_is_not_a_game() {
        struct Kid(std::process::Child);
        impl Drop for Kid {
            fn drop(&mut self) {
                let _ = self.0.kill();
                let _ = self.0.wait();
            }
        }
        let kid = |what: &str| Kid(std::process::Command::new(std::env::current_exe().unwrap()).args(["song::tests::helper", "--exact", "--ignored"]).env("WXLR_HELPER", what).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn().unwrap());
        let (tx, rx) = std::sync::mpsc::channel();
        let go = |id: u32| {
            let s = Songs::start(id, Fx::default(), vec![Way { out: 0, shared: false, boost: 1.0 }], tx.clone());
            (0..LINES.len()).for_each(|k| s.gain(k, 1.0));
            s.out(255);
            s
        };
        // كم بقت الأغنية على القناة، وليش وقفت
        let hear = |ms: u64| -> (bool, Option<String>, Duration) {
            let (t, mut live) = (Instant::now(), false);
            while let Some(left) = Duration::from_millis(ms).checked_sub(t.elapsed()) {
                match rx.recv_timeout(left) {
                    Ok(Msg::Song(_, Ok(_))) => live = true,
                    Ok(Msg::Song(_, Err(e))) => return (live, Some(e), t.elapsed()),
                    _ => {}
                }
            }
            (live, None, t.elapsed())
        };
        let ear = kid("listens");
        std::thread::sleep(Duration::from_millis(700));
        // يسمعنا بس: تبقى، ولو وقفناها ورجعنا تبقى بعد
        for i in 0..3 {
            let s = go(i);
            let r = hear(3000);
            println!("listener {i}: {r:?}");
            assert!(r.0 && r.1.is_none(), "{r:?}");
            drop(s);
            while rx.try_recv().is_ok() {}
        }
        // لعبة صدق فتحت وهي شغالة، والمستمع موجود: نترك القناة لها
        let s = go(10);
        assert!(hear(1500).1.is_none());
        let game = kid("plays");
        let r = hear(6000);
        println!("game: {r:?}");
        assert_eq!(r.1.as_deref(), Some(BUSY));
        drop(s);
        let s = go(11);
        let r = hear(2000);
        println!("game before us: {r:?}");
        assert!(!r.0 && r.1.as_deref() == Some(BUSY));
        drop(s);
        // قفلت اللعبة: القناة لنا والمستمع ما يخربها
        drop(game);
        std::thread::sleep(Duration::from_millis(500));
        let s = go(12);
        let r = hear(3000);
        println!("game closed: {r:?}");
        assert!(r.0 && r.1.is_none(), "{r:?}");
        drop(s);
        drop(ear);
    }
    #[test]
    fn a_listener_only_copies_us() {
        // على القناة أغنيتنا بس، ودسكورد يلتقطها
        assert_eq!(is(0.4, 0.4, 0.4, false), Is::Ear);
        assert_eq!(is(0.0, 0.4, 0.4, false), Is::Quiet);
        // لعبة معنا: القناة أعلى منا، واللي يسمعها ما ينحسب عليه
        assert_eq!(is(0.5, 0.6, 0.4, true), Is::Player);
        assert_eq!(is(0.1, 0.4, 0.4, true), Is::Player);
        assert_eq!(is(0.6, 0.6, 0.4, true), Is::Maybe);
        // إحنا ساكتين والصوت من غيرنا
        assert_eq!(is(0.4, 0.4, 0.0, false), Is::Player);
        assert_eq!(is(0.4, 0.4, 0.0, true), Is::Maybe);
        use Is::*;
        assert_eq!(verdict(&[Player, Player, Ear, Ear, Player]), Ear);
        assert_eq!(verdict(&[Quiet, Quiet, Player, Player, Player]), Player);
        assert_eq!(verdict(&[Player, Player, Player, Maybe, Player]), Maybe);
        assert_eq!(verdict(&[Player, Quiet, Quiet, Quiet, Player]), Quiet);
        assert_eq!(verdict(&[]), Quiet);
    }
    #[test]
    fn never_hops_back_and_forth() {
        assert!(rest(0).is_zero() && rest(1).is_zero());
        assert!(rest(2) >= Duration::from_secs(5) && rest(50) == Duration::from_secs(60));
    }
    #[test]
    fn loudness() {
        assert_eq!(loud(255), 1.0);
        assert_eq!(loud(0), 0.0);
        assert!((1..=255u8).all(|v| loud(v) >= loud(v - 1)));
        assert!((20.0 * loud(128).log10() + 26.9).abs() < 0.01);
    }
}
