// الأغاني مع مغيّر الصوت: يلقط اللي يشتغل في قنوات Music و System، يغيّره مثل صوتك، ويطلّعه من قناة Game
// (وهي فاضية)، والقناة الأصلية تسكت عشان محد يسمع الثنتين مع بعض. كل واحد يسمع على حسب علامات التوجيه حقت القناة.
use crate::engine::Msg;
use crate::state::{MUSIC, SYSTEM};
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
/// القناة اللي تطلع منها الأغنية المتغيرة
pub const OUT: &str = "Game";
pub const OUT_ROW: usize = 3;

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

/// كم ننتظر قبل ما نحاول مرة ثانية. فيه برنامج على Game: نشيك عليه كل شوي لين يوقف
pub fn again(tries: u32, why: &str) -> Duration {
    Duration::from_millis(if why == BUSY { 1500 } else { [300, 700, 1500, 3000, 5000][tries.clamp(1, 5) as usize - 1] })
}
/// نقول له لو ما ضبط بعد كم مرة، مو من أول مرة
pub fn tell(tries: u32, why: &str) -> bool {
    why == BUSY || tries >= 4
}
/// فيه برنامج ثاني صوته على Game
pub const BUSY: &str = "busy";
/// البرامج اللي طلع منها صوت على Game. اللي يسجّل القناة بس (مثل برامج البث) يبان شغال وهو ساكت دايم، فما نحسبه
static HEARD: Mutex<Vec<u32>> = Mutex::new(vec![]);
unsafe fn others(d: &IMMDevice) -> bool {
    let Ok(l) = d.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None).and_then(|m| m.GetSessionEnumerator()) else { return false };
    let me = std::process::id();
    (0..l.GetCount().unwrap_or(0)).any(|k| {
        let Ok(s) = l.GetSession(k).and_then(|s| s.cast::<IAudioSessionControl2>()) else { return false };
        let pid = s.GetProcessId().unwrap_or(0);
        if pid == 0 || pid == me || s.IsSystemSoundsSession() == S_OK || !s.GetState().is_ok_and(|x| x == AudioSessionStateActive) {
            return false;
        }
        let mut heard = HEARD.lock().unwrap_or_else(|e| e.into_inner());
        if !heard.contains(&pid) && s.cast::<IAudioMeterInformation>().and_then(|m| m.GetPeakValue()).is_ok_and(|p| p > 0.00001) {
            heard.push(pid);
        }
        heard.contains(&pid)
    })
}

type Gains = [AtomicU32; LINES.len()];
pub struct Songs {
    stop: Arc<AtomicBool>,
    fx: Arc<Mutex<(Fx, u32)>>,
    gain: Arc<Gains>,
    th: Option<std::thread::JoinHandle<()>>,
}
impl Songs {
    pub fn start(id: u32, fx: Fx, tx: Sender<Msg>) -> Songs {
        let stop = Arc::new(AtomicBool::new(false));
        let shared = Arc::new(Mutex::new((fx, 1u32)));
        let gain: Arc<Gains> = Arc::default();
        let (s2, f2, g2) = (stop.clone(), shared.clone(), gain.clone());
        let th = std::thread::Builder::new()
            .name("songs".into())
            .spawn(move || {
                let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| unsafe { stream(id, &s2, &f2, &g2, &tx) }));
                let why = match r {
                    Ok(Ok(())) => String::new(),
                    Ok(Err(e)) => e,
                    Err(_) => "crash".into(),
                };
                let _ = tx.send(Msg::Song(id, Some(why)));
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

unsafe fn stream(id: u32, stop: &AtomicBool, shared: &Mutex<(Fx, u32)>, gain: &Gains, tx: &Sender<Msg>) -> Res {
    let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).at("mmdev")?;
    let out = ensure_named(&en, stop, OUT)?;
    if others(&out) {
        return Err(BUSY.into());
    }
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
    for i in 0..LINES.len() {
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
    // لو اشتغل برنامج على Game نرجّع له قناته على طول. خيط لحاله عشان ما يقطّع الأغنية
    let over = Arc::new(AtomicBool::new(false));
    let taken = Arc::new(AtomicBool::new(false));
    let _bye = Over(over.clone());
    let t2 = taken.clone();
    let _ = std::thread::Builder::new().name("songs-game".into()).spawn(move || unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let Ok(en) = CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL) else { return };
        let Some(d) = active(&en, eRender, OUT) else { return };
        while !over.load(Ordering::SeqCst) {
            if others(&d) {
                taken.store(true, Ordering::SeqCst);
                return;
            }
            std::thread::sleep(Duration::from_millis(150));
        }
    });
    let _ = tx.send(Msg::Song(id, None));

    let (mut l, mut r) = (vec![0f32; size as usize], vec![0f32; size as usize]);
    let (mut last, mut seen) = (Instant::now(), None::<Instant>);
    let mut quiet = usize::MAX / 2; // كم مر والكل ساكت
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
        if seen.is_none_or(|t| t.elapsed() > Duration::from_millis(250)) {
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
        let idle = quiet > sr as usize * 6; // بعد ما يخلص الصدى نرتاح
        if !idle {
            fx.process(&mut l[..n], &mut r[..n]);
        }
        #[cfg(debug_assertions)]
        if let Some(p) = &log {
            dbg.1 = dbg.1.max(top);
            dbg.2 = dbg.2.max(l[..n].iter().fold(0f32, |a, v| a.max(v.abs())));
            dbg.4 = lines.iter().map(|x| x.q.len()).max().unwrap_or(0);
            if dbg.0.elapsed() > Duration::from_secs(1) {
                use std::io::Write;
                if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(p) {
                    let _ = writeln!(f, "in {:.1}dB out {:.1}dB gaps {} left {} n {n} per {per} gain {:?} win {:?}", 20.0 * dbg.1.max(1e-6).log10(), 20.0 * dbg.2.max(1e-6).log10(), dbg.3, dbg.4, lines.iter().map(|x| x.g).collect::<Vec<_>>(), lines.iter().map(|x| x.win).collect::<Vec<_>>());
                }
                dbg = (Instant::now(), 0.0, 0.0, 0, 0);
            }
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
        let out = ensure_named(&en, &st, OUT).unwrap();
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
    fn tries_again_by_itself() {
        // أول مرة ما تضبط: يعيد بسرعة وبدون ما يقول شي
        assert!(again(1, "linit") < Duration::from_secs(1) && !tell(1, "linit"));
        assert!(again(99, "linit") == Duration::from_secs(5) && tell(4, "linit"));
        // فيه برنامج على Game: يقول له من البداية، ويشيك كل شوي
        assert!(tell(1, BUSY) && again(50, BUSY) < Duration::from_secs(2));
    }
    #[test]
    fn loudness() {
        assert_eq!(loud(255), 1.0);
        assert_eq!(loud(0), 0.0);
        assert!((1..=255u8).all(|v| loud(v) >= loud(v - 1)));
        assert!((20.0 * loud(128).log10() + 26.9).abs() < 0.01);
    }
}
