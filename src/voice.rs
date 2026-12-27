// مغيّر الصوت: يلقط صوت المايك من مخرج "Sample" في الجهاز، يغيّره، ويرجّعه لقناة "Sample"
// والجهاز يوصّله للستريم والشات بدال صوت المايك الأصلي. كل شي داخل الـ GoXLR بدون كيبل وهمي.
use crate::engine::Msg;
use crate::silver::Silver;
use crate::solo::Solo;
use serde::{Deserialize, Serialize};
use std::f32::consts::PI;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Fx {
    pub preset: String,
    pub pitch: f32,   // طبقة الصوت بالنصف تون، -12 إلى 12
    pub formant: f32, // الحنجرة: سالب = أضخم، موجب = أصغر
    pub robot: f32,   // 0..100
    pub mega: f32,    // ميقافون وراديو 0..100
    pub grit: f32,    // خشونة 0..100
    pub echo: f32,    // 0..100
    pub echo_ms: f32, // 60..800
    pub reverb: f32,  // 0..100
    pub silver: f32,  // الصدى الفضي 0..100
    pub gain: f32,    // dB -12..12
    pub hq: bool,     // جودة أعلى (تأخير أكثر شوي)
}
impl Default for Fx {
    fn default() -> Self {
        Fx { preset: "deep".into(), pitch: -4.0, formant: -3.0, robot: 0.0, mega: 0.0, grit: 0.0, echo: 0.0, echo_ms: 280.0, reverb: 0.0, silver: 0.0, gain: 1.0, hq: true }
    }
}
impl Fx {
    /// صوت الشخص مثل ما هو
    pub fn plain() -> Fx {
        Fx { preset: String::new(), pitch: 0.0, formant: 0.0, gain: 0.0, ..Fx::default() }
    }
    pub fn clamped(mut self) -> Fx {
        let c = |v: f32, a: f32, b: f32| if v.is_finite() { v.clamp(a, b) } else { 0.0 };
        self.pitch = c(self.pitch, -12.0, 12.0);
        self.formant = c(self.formant, -12.0, 12.0);
        self.robot = c(self.robot, 0.0, 100.0);
        self.mega = c(self.mega, 0.0, 100.0);
        self.grit = c(self.grit, 0.0, 100.0);
        self.echo = c(self.echo, 0.0, 100.0);
        self.echo_ms = c(self.echo_ms, 60.0, 800.0);
        self.reverb = c(self.reverb, 0.0, 100.0);
        self.silver = c(self.silver, 0.0, 100.0);
        self.gain = c(self.gain, -12.0, 12.0);
        self.preset.truncate(24);
        self
    }
}

// ---------- مكتبة تغيير الطبقة (Signalsmith Stretch، رخصة MIT) ----------
extern "C" {
    fn wx_ps_new(block: i32, interval: i32) -> *mut c_void;
    fn wx_ps_free(p: *mut c_void);
    fn wx_ps_reset(p: *mut c_void);
    fn wx_ps_set(p: *mut c_void, semis: f32, formant: f32, base: f32, sr: f32);
    fn wx_ps_process(p: *mut c_void, i: *const f32, o: *mut f32, n: i32);
    fn wx_ps_latency(p: *mut c_void) -> i32;
    fn wx_ps_new2(block: i32, interval: i32) -> *mut c_void;
    fn wx_ps_set2(p: *mut c_void, semis: f32, formant: f32, sr: f32);
    fn wx_ps_process2(p: *mut c_void, l: *const f32, r: *const f32, ol: *mut f32, or: *mut f32, n: i32);
}
struct Shifter(*mut c_void);
unsafe impl Send for Shifter {}
impl Drop for Shifter {
    fn drop(&mut self) {
        unsafe { wx_ps_free(self.0) }
    }
}

// ---------- قطع المعالجة ----------
#[derive(Default, Clone, Copy)]
struct Bq {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}
impl Bq {
    /// hp = true فلتر يقص الواطي، غير كذا يقص العالي
    fn set(&mut self, hp: bool, f: f32, q: f32, sr: f32) {
        let w = 2.0 * PI * (f / sr).min(0.45);
        let (s, c) = w.sin_cos();
        let al = s / (2.0 * q);
        let a0 = 1.0 + al;
        let (b0, b1, b2) = if hp { ((1.0 + c) / 2.0, -(1.0 + c), (1.0 + c) / 2.0) } else { ((1.0 - c) / 2.0, 1.0 - c, (1.0 - c) / 2.0) };
        self.b0 = b0 / a0;
        self.b1 = b1 / a0;
        self.b2 = b2 / a0;
        self.a1 = -2.0 * c / a0;
        self.a2 = (1.0 - al) / a0;
    }
    #[inline]
    fn run(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }
}

struct Comb {
    buf: Vec<f32>,
    i: usize,
    store: f32,
}
impl Comb {
    #[inline]
    fn run(&mut self, x: f32, fb: f32, damp: f32) -> f32 {
        let o = self.buf[self.i];
        self.store = o * (1.0 - damp) + self.store * damp;
        self.buf[self.i] = x + self.store * fb;
        self.i += 1;
        if self.i == self.buf.len() {
            self.i = 0;
        }
        o
    }
}
struct Ap {
    buf: Vec<f32>,
    i: usize,
}
impl Ap {
    #[inline]
    fn run(&mut self, x: f32) -> f32 {
        let b = self.buf[self.i];
        self.buf[self.i] = x + b * 0.5;
        self.i += 1;
        if self.i == self.buf.len() {
            self.i = 0;
        }
        b - x
    }
}
/// ريفيرب على طريقة Freeverb (صوت كهف وقاعة)
struct Reverb {
    combs: Vec<Comb>,
    aps: Vec<Ap>,
}
impl Reverb {
    fn new(sr: f32) -> Reverb {
        let k = sr / 44100.0;
        let combs = [1116, 1188, 1277, 1356, 1422, 1491, 1557, 1617].iter().map(|&n| Comb { buf: vec![0.0; ((n as f32 * k) as usize).max(1)], i: 0, store: 0.0 }).collect();
        let aps = [556, 441, 341, 225].iter().map(|&n| Ap { buf: vec![0.0; ((n as f32 * k) as usize).max(1)], i: 0 }).collect();
        Reverb { combs, aps }
    }
    fn clear(&mut self) {
        for c in &mut self.combs {
            c.buf.fill(0.0);
            c.store = 0.0;
        }
        for a in &mut self.aps {
            a.buf.fill(0.0);
        }
    }
    #[inline]
    fn run(&mut self, x: f32, size: f32, damp: f32) -> f32 {
        let inp = x * 0.015;
        let mut s = 0.0;
        for c in &mut self.combs {
            s += c.run(inp, size, damp);
        }
        for a in &mut self.aps {
            s = a.run(s);
        }
        s * 3.0
    }
}

// حجم القطعة اللي تتحلل كل مرة: الأكبر أنقى للصوت الضخم بس يتأخر أكثر
const BLOCK_HQ: i32 = 2880; // 60ms على 48k
const BLOCK_FAST: i32 = 1920; // 40ms

pub struct Chain {
    sr: f32,
    ps: Shifter,
    blk: i32,
    bypass: bool,
    flat: bool, // بدون طبقة أبد (الأغاني تتغير طبقتها برا)
    tmp: Vec<f32>,
    fx: Fx,
    // روبوت
    ph: f32,
    comb: Vec<f32>,
    ci: usize,
    // ميقافون
    hp: [Bq; 2],
    lp: [Bq; 2],
    // صدى
    dl: Vec<f32>,
    di: usize,
    dlp: f32,
    rv: Reverb,
    sv: Option<Box<Silver>>,
    g: f32,
    lim: f32,
    pub peak: f32,
}
impl Chain {
    pub fn new(sr: f32) -> Chain {
        Chain::with_block(sr, BLOCK_HQ)
    }
    fn shifter(sr: f32, block: i32) -> Shifter {
        let b = ((block as f32) * sr / 48000.0) as i32;
        Shifter(unsafe { wx_ps_new(b, b / 4) })
    }
    pub fn with_block(sr: f32, block: i32) -> Chain {
        let mut c = Chain {
            sr,
            ps: Chain::shifter(sr, block),
            blk: block,
            bypass: false,
            flat: false,
            tmp: Vec::new(),
            fx: Fx::default(),
            ph: 0.0,
            comb: vec![0.0; (sr / 20.0) as usize],
            ci: 0,
            hp: [Bq::default(); 2],
            lp: [Bq::default(); 2],
            dl: vec![0.0; (sr * 0.85) as usize],
            di: 0,
            dlp: 0.0,
            rv: Reverb::new(sr),
            sv: None,
            g: 1.0,
            lim: 1.0,
            peak: 0.0,
        };
        c.set(&Fx::default());
        c
    }
    #[allow(dead_code)]
    pub fn latency(&self) -> usize {
        if self.bypass {
            0
        } else {
            unsafe { wx_ps_latency(self.ps.0) as usize }
        }
    }
    pub fn set(&mut self, f: &Fx) {
        let f = f.clone().clamped();
        let want = if f.hq { BLOCK_HQ } else { BLOCK_FAST };
        if want != self.blk {
            self.ps = Chain::shifter(self.sr, want);
            self.blk = want;
        }
        // بدون تغيير طبقة: نتجاوزها عشان ما يتأخر الصوت على الفاضي
        let bypass = self.flat || (f.pitch.abs() < 0.05 && f.formant.abs() < 0.05);
        if self.bypass && !bypass {
            unsafe { wx_ps_reset(self.ps.0) };
        }
        self.bypass = bypass;
        unsafe { wx_ps_set(self.ps.0, f.pitch, f.formant, 0.0, self.sr) };
        let m = f.mega / 100.0;
        for b in &mut self.hp {
            b.set(true, 180.0 + 520.0 * m, 0.75, self.sr);
        }
        for b in &mut self.lp {
            b.set(false, 7000.0 - 3800.0 * m, 0.75, self.sr);
        }
        if self.fx.echo <= 0.0 && f.echo > 0.0 {
            self.dl.fill(0.0);
            self.dlp = 0.0;
        }
        if self.fx.reverb <= 0.0 && f.reverb > 0.0 {
            self.rv.clear();
        }
        if f.silver <= 0.0 {
            self.sv = None;
        } else if self.sv.is_none() {
            self.sv = Some(Box::new(Silver::new(self.sr)));
        }
        if self.fx.robot <= 0.0 && f.robot > 0.0 {
            self.comb.fill(0.0);
        }
        self.fx = f;
    }
    pub fn process(&mut self, buf: &mut [f32]) {
        let n = buf.len();
        if !self.bypass {
            self.tmp.resize(n, 0.0);
            unsafe { wx_ps_process(self.ps.0, buf.as_ptr(), self.tmp.as_mut_ptr(), n as i32) };
            buf.copy_from_slice(&self.tmp);
        }
        let f = &self.fx;
        let sr = self.sr;
        let grit = f.grit / 100.0;
        let gd = 1.0 + grit * 7.0;
        let gn = 1.0 / gd.sqrt();
        let robot = f.robot / 100.0;
        let rstep = 2.0 * PI * 52.0 / sr;
        let cd = ((sr / 118.0) as usize).min(self.comb.len() - 1);
        let mega = f.mega / 100.0;
        let md = 1.0 + mega * 5.0;
        let mn = 1.6 / md.sqrt();
        let echo = f.echo / 100.0;
        let et = ((f.echo_ms / 1000.0 * sr) as usize).clamp(1, self.dl.len() - 1);
        let efb = 0.22 + 0.5 * echo;
        let ewet = 0.65 * echo;
        let rvb = f.reverb / 100.0;
        let rsize = 0.72 + 0.26 * rvb;
        let silver = f.silver / 100.0;
        let gt = 10f32.powf(f.gain / 20.0);
        let rel = (-1.0 / (0.25 * sr)).exp();
        let gs = 1.0 - (-1.0 / (0.02 * sr)).exp();
        let mut pk: f32 = 0.0;
        for x in buf.iter_mut() {
            let mut v = *x;
            if grit > 0.0 {
                let s = (v * gd).tanh() * gn;
                v += (s - v) * grit;
            }
            if robot > 0.0 {
                self.ph += rstep;
                if self.ph > 2.0 * PI {
                    self.ph -= 2.0 * PI;
                }
                let ring = v * self.ph.sin() * 1.5;
                let len = self.comb.len();
                let back = self.comb[(self.ci + len - cd) % len];
                let y = ring + back * (0.35 + 0.3 * robot);
                self.comb[self.ci] = y;
                self.ci = (self.ci + 1) % len;
                v += (y - v) * robot;
            }
            if mega > 0.0 {
                let mut y = self.hp[0].run(v);
                y = self.hp[1].run(y);
                y = self.lp[0].run(y);
                y = self.lp[1].run(y);
                y = (y * md * 1.6).tanh() * mn;
                v += (y - v) * mega;
            }
            if echo > 0.0 {
                let len = self.dl.len();
                let d = self.dl[(self.di + len - et) % len];
                self.dlp += (d - self.dlp) * 0.45;
                self.dl[self.di] = v + self.dlp * efb;
                self.di = (self.di + 1) % len;
                v += d * ewet;
            }
            if rvb > 0.0 {
                let w = self.rv.run(v, rsize, 0.28);
                v = v * (1.0 - 0.3 * rvb) + w * 0.9 * rvb;
            }
            if let Some(s) = &mut self.sv {
                v = s.run(v, silver);
            }
            self.g += (gt - self.g) * gs;
            v *= self.g;
            // حد للصوت عشان ما يطقطق لو صار عالي
            let a = v.abs();
            let want = if a * self.lim > 0.92 { 0.92 / a } else { 1.0 };
            self.lim = if want < self.lim { want } else { want + (self.lim - want) * rel };
            v *= self.lim;
            if !v.is_finite() {
                v = 0.0;
            }
            pk = pk.max(v.abs());
            *x = v;
        }
        self.peak = pk;
    }
}

/// نفس المؤثرات على أغنية (يمين ويسار)
pub struct Stereo {
    sr: f32,
    ps: Shifter,
    blk: i32,
    bypass: bool,
    speech: bool, // تسجيل كلام: نفس حسبة المايك بالضبط
    l: Chain,
    r: Chain,
    tl: Vec<f32>,
    tr: Vec<f32>,
}
impl Stereo {
    const HQ: i32 = 5760;
    const FAST: i32 = 3840;
    fn shifter(sr: f32, block: i32) -> Shifter {
        let b = (block as f32 * sr / 48000.0) as i32;
        Shifter(unsafe { wx_ps_new2(b, b / 4) })
    }
    pub fn new(sr: f32) -> Stereo {
        let mk = || {
            let mut c = Chain::new(sr);
            c.flat = true;
            c
        };
        Stereo { sr, ps: Stereo::shifter(sr, Stereo::FAST), blk: Stereo::FAST, bypass: true, speech: false, l: mk(), r: mk(), tl: vec![], tr: vec![] }
    }
    /// لأصوات الساوند بورد: الصوت يطلع مثل لو تكلمت فيه من المايك
    pub fn speech(sr: f32, f: &Fx) -> Stereo {
        let mut s = Stereo { speech: true, ..Stereo::new(sr) };
        s.set(f);
        s
    }
    /// كم يتأخر الصوت وهو يمر من هنا (بالعينات)
    pub fn latency(&self) -> usize {
        if self.bypass {
            0
        } else {
            unsafe { wx_ps_latency(self.ps.0) as usize }
        }
    }
    pub fn set(&mut self, f: &Fx) {
        let mut f = f.clone().clamped();
        let want = if self.speech { BLOCK_HQ } else if f.hq { Stereo::HQ } else { Stereo::FAST };
        if want != self.blk {
            self.ps = Stereo::shifter(self.sr, want);
            self.blk = want;
        }
        let bypass = f.pitch.abs() < 0.05 && f.formant.abs() < 0.05;
        if self.bypass && !bypass {
            unsafe { wx_ps_reset(self.ps.0) };
        }
        self.bypass = bypass;
        if self.speech {
            unsafe { wx_ps_set(self.ps.0, f.pitch, f.formant, 0.0, self.sr) };
        } else {
            unsafe { wx_ps_set2(self.ps.0, f.pitch, f.formant, self.sr) };
            // الأغنية أصلا عالية، فما نرفعها فوق حدها
            f.gain = f.gain.min(0.0);
        }
        self.l.set(&f);
        self.r.set(&f);
    }
    pub fn process(&mut self, l: &mut [f32], r: &mut [f32]) {
        let n = l.len();
        if !self.bypass {
            self.tl.resize(n, 0.0);
            self.tr.resize(n, 0.0);
            unsafe { wx_ps_process2(self.ps.0, l.as_ptr(), r.as_ptr(), self.tl.as_mut_ptr(), self.tr.as_mut_ptr(), n as i32) };
            l.copy_from_slice(&self.tl[..n]);
            r.copy_from_slice(&self.tr[..n]);
        }
        self.l.process(l);
        self.r.process(r);
    }
}

// ---------- الصوت في ويندوز ----------
use windows::core::{Interface, GUID, PCWSTR};
use windows::Win32::Devices::FunctionDiscovery::{PKEY_DeviceInterface_FriendlyName, PKEY_Device_DeviceDesc, PKEY_Device_FriendlyName};
use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Threading::{AvSetMmThreadCharacteristicsW, CreateEventW, WaitForSingleObject};

pub type Res<T = ()> = Result<T, String>;
pub trait At<T> {
    fn at(self, w: &str) -> Res<T>;
}
impl<T> At<T> for windows::core::Result<T> {
    fn at(self, w: &str) -> Res<T> {
        self.map_err(|e| format!("{w}:{:08x}", e.code().0 as u32))
    }
}

struct Ep {
    dev: IMMDevice,
    state: DEVICE_STATE,
    named: bool, // اسمها نفس الاسم اللي ندوره
}

/// قناة التسجيل ما اسمها Sample (في الميني مع التعريف الجديد صار اسمها VOD)
pub static VOD: AtomicBool = AtomicBool::new(false);

/// مكان القناة في التعريف: ثابت حتى لو الشخص غيّر اسمها في ويندوز أو الشركة غيّرته
fn pin_of(capture: bool, want: &str) -> &'static str {
    match (capture, want) {
        (false, "System") => "pcm_out_01_c_00_",
        (false, "Game") => "pcm_out_01_c_02_",
        (false, "Chat") => "pcm_out_01_c_04_",
        (false, "Music") => "pcm_out_01_c_06_",
        (false, "Sample") => "pcm_out_01_c_08_",
        (true, "Broadcast Stream Mix") => "pcm_in_01_c_00_",
        (true, "Chat Mic") => "pcm_in_01_c_02_",
        (true, "Sample") => "pcm_in_01_c_04_",
        _ => "?",
    }
}
/// 0 = مو هي، 1 = نفس المكان، 2 = نفس الاسم
fn rank(capture: bool, want: &str, name: &str, desc: &str, ifn: &str, pin: &str) -> u8 {
    let pin = pin.to_ascii_lowercase();
    if !(name.contains("GoXLR") || ifn.contains("GoXLR") || pin.contains("vid_1220")) {
        return 0;
    }
    if desc.trim().eq_ignore_ascii_case(want) || name.starts_with(&format!("{want} (")) {
        2
    } else if pin.contains(pin_of(capture, want)) {
        1
    } else {
        0
    }
}

const PIN: windows::Win32::Foundation::PROPERTYKEY = windows::Win32::Foundation::PROPERTYKEY { fmtid: GUID::from_u128(0x233164c8_1b2c_4c7d_bc68_b671687a2567), pid: 1 };
unsafe fn prop(st: &windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore, k: &windows::Win32::Foundation::PROPERTYKEY) -> String {
    st.GetValue(k).map(|v| v.to_string()).unwrap_or_default()
}

/// أي قناة من قنوات الـ GoXLR بالاسم، بس لو كانت شغالة
pub unsafe fn active(en: &IMMDeviceEnumerator, flow: EDataFlow, want: &str) -> Option<IMMDevice> {
    find_by(en, flow, want).ok().flatten().filter(|e| e.state == DEVICE_STATE_ACTIVE).map(|e| e.dev)
}
#[cfg(debug_assertions)]
pub unsafe fn by_name(en: &IMMDeviceEnumerator, want: &str) -> Option<IMMDevice> {
    let col = en.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE).ok()?;
    (0..col.GetCount().ok()?).filter_map(|i| col.Item(i).ok()).find(|d| d.OpenPropertyStore(STGM_READ).is_ok_and(|s| prop(&s, &PKEY_Device_FriendlyName).contains(want)))
}
/// يدور على قناة من قنوات الـ GoXLR (حتى لو كانت مطفية في ويندوز)
unsafe fn find_by(en: &IMMDeviceEnumerator, flow: EDataFlow, want: &str) -> Res<Option<Ep>> {
    let col = en.EnumAudioEndpoints(flow, DEVICE_STATE(DEVICE_STATE_ACTIVE.0 | DEVICE_STATE_DISABLED.0)).at("enum")?;
    let n = col.GetCount().at("count")?;
    let mut best: Option<Ep> = None;
    for i in 0..n {
        let Ok(d) = col.Item(i) else { continue };
        let Ok(st) = d.OpenPropertyStore(STGM_READ) else { continue };
        let name = prop(&st, &PKEY_Device_FriendlyName);
        let desc = prop(&st, &PKEY_Device_DeviceDesc);
        let ifn = prop(&st, &PKEY_DeviceInterface_FriendlyName);
        let pin = prop(&st, &PIN);
        #[cfg(debug_assertions)]
        let (name, desc) = if std::env::var_os("WXLR_NONAME").is_some() { (String::new(), String::new()) } else { (name, desc) };
        let r = rank(flow == eCapture, want, &name, &desc, &ifn, &pin);
        if r == 0 {
            continue;
        }
        let state = d.GetState().unwrap_or(DEVICE_STATE(0));
        // الاسم الصحيح أول، وبعده الشغالة
        let score = |named: bool, s: DEVICE_STATE| (named as u8) * 2 + (s == DEVICE_STATE_ACTIVE) as u8;
        if best.as_ref().is_none_or(|b| score(r == 2, state) > score(b.named, b.state)) {
            best = Some(Ep { dev: d, state, named: r == 2 });
        }
    }
    Ok(best)
}

/// إعدادات الصوت حقت ويندوز: f ياخذ جدول الدوال
unsafe fn policy(f: impl FnOnce(*mut c_void, *const usize) -> windows::core::HRESULT) -> Res {
    let clsid = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);
    let iid = GUID::from_u128(0xf8679f50_850a_41cf_9c72_430f290290c8);
    let unk: windows::core::IUnknown = CoCreateInstance(&clsid, None, CLSCTX_ALL).at("policy")?;
    let mut p: *mut c_void = std::ptr::null_mut();
    unk.query(&iid, &mut p).ok().at("policyq")?;
    if p.is_null() {
        return Err("policy0".into());
    }
    let vt = *(p as *const *const usize);
    let rel: extern "system" fn(*mut c_void) -> u32 = std::mem::transmute(*vt.add(2));
    let hr = f(p, vt);
    rel(p);
    hr.ok().at("visible")
}
type PolicyFn = extern "system" fn(*mut c_void, PCWSTR, i32) -> windows::core::HRESULT;
/// تشغيل جهاز صوت مطفي في ويندوز (نفس اللي يسويه زر Enable في إعدادات الصوت)
unsafe fn enable(id: PCWSTR) -> Res {
    policy(|p, vt| std::mem::transmute::<usize, PolicyFn>(*vt.add(14))(p, id, 1))
}
/// الأجهزة الافتراضية في ويندوز
unsafe fn defaults(en: &IMMDeviceEnumerator) -> Vec<(EDataFlow, ERole, String)> {
    let mut v = vec![];
    for f in [eRender, eCapture] {
        for r in [eConsole, eMultimedia, eCommunications] {
            if let Ok(id) = en.GetDefaultAudioEndpoint(f, r).and_then(|d| d.GetId()) {
                v.push((f, r, id.to_string().unwrap_or_default()));
                CoTaskMemFree(Some(id.0 as *const c_void));
            }
        }
    }
    v
}

/// يتأكد إن قنوات "Sample" المطلوبة شغالة (تسجيل، تشغيل)، ويشغلها لو كانت مطفية
pub unsafe fn ensure(en: &IMMDeviceEnumerator, stop: &AtomicBool) -> Res<(IMMDevice, IMMDevice)> {
    let mut v = ensure_of(en, stop, &[(eCapture, "Sample"), (eRender, "Sample")])?;
    let r = v.pop().ok_or("nosample")?;
    let c = v.pop().ok_or("nosample")?;
    Ok((c, r))
}
/// قناة التشغيل بس (الساوند بورد ما يحتاج التسجيل)
pub unsafe fn ensure_out(en: &IMMDeviceEnumerator, stop: &AtomicBool) -> Res<IMMDevice> {
    ensure_of(en, stop, &[(eRender, "Sample")])?.pop().ok_or("nosample".into())
}
/// أي قناة تشغيل بالاسم
pub unsafe fn ensure_named(en: &IMMDeviceEnumerator, stop: &AtomicBool, want: &str) -> Res<IMMDevice> {
    ensure_of(en, stop, &[(eRender, want)])?.pop().ok_or("nosample".into())
}
unsafe fn ensure_of(en: &IMMDeviceEnumerator, stop: &AtomicBool, flows: &[(EDataFlow, &str)]) -> Res<Vec<IMMDevice>> {
    let mut turned = false;
    let was = defaults(en);
    for &(flow, want) in flows {
        match find_by(en, flow, want)? {
            None => return Err("nosample".into()),
            Some(ep) if ep.state != DEVICE_STATE_ACTIVE => {
                let id = ep.dev.GetId().at("id")?;
                let r = enable(PCWSTR(id.0));
                CoTaskMemFree(Some(id.0 as *const c_void));
                r?;
                turned = true;
            }
            _ => {}
        }
    }
    let until = Instant::now() + Duration::from_secs(if turned { 6 } else { 0 });
    loop {
        let mut got = vec![];
        for &(flow, want) in flows {
            if let Some(e) = find_by(en, flow, want)?.filter(|e| e.state == DEVICE_STATE_ACTIVE) {
                if flow == eCapture {
                    VOD.store(!e.named, Ordering::SeqCst);
                }
                got.push(e.dev);
            }
        }
        if got.len() == flows.len() {
            if turned {
                // ويندوز يخلي القناة الجديدة هي الافتراضية، فنرجّع اللي كان الشخص مختاره
                for _ in 0..4 {
                    std::thread::sleep(Duration::from_millis(200));
                    let now = defaults(en);
                    for (f, r, id) in &was {
                        if now.iter().any(|x| x.0 == *f && x.1 == *r && x.2 != *id) {
                            let id = windows::core::HSTRING::from(id.as_str());
                            let _ = policy(|p, vt| std::mem::transmute::<usize, PolicyFn>(*vt.add(13))(p, PCWSTR(id.as_ptr()), r.0));
                        }
                    }
                }
                // أول مرة: الصوت كامل على الجهازين عشان مستوى صوتك ما يتغير
                for d in &got {
                    if let Ok(v) = d.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) {
                        let _ = v.SetMasterVolumeLevelScalar(1.0, std::ptr::null());
                        let _ = v.SetMute(false, std::ptr::null());
                    }
                }
            }
            return Ok(got);
        }
        if Instant::now() >= until {
            return Err("enable".into());
        }
        if stop.load(Ordering::SeqCst) {
            return Err(String::new());
        }
        std::thread::sleep(Duration::from_millis(150));
    }
}

/// وش يصير للصوت: المؤثرات، و«صوتي بس» وشدته لو كان شغال
#[derive(Clone)]
pub struct Way {
    pub fx: Fx,
    pub solo: Option<u8>,
}
pub struct Voice {
    stop: Arc<AtomicBool>,
    mute: Arc<AtomicBool>,
    way: Arc<Mutex<(Way, u32)>>,
    peak: Arc<AtomicU32>,
    th: Option<std::thread::JoinHandle<()>>,
}
impl Voice {
    pub fn start(id: u32, way: Way, muted: bool, tx: Sender<Msg>) -> Voice {
        let stop = Arc::new(AtomicBool::new(false));
        let mute = Arc::new(AtomicBool::new(muted));
        let shared = Arc::new(Mutex::new((way, 1u32)));
        let peak = Arc::new(AtomicU32::new(0));
        let (s2, m2, f2, p2) = (stop.clone(), mute.clone(), shared.clone(), peak.clone());
        let th = std::thread::Builder::new()
            .name("voice".into())
            .spawn(move || {
                // تجربة بدون أي صوت (نسخة المطور بس): أول كم مرة تفشل، وبعدها كأنه شغال
                #[cfg(debug_assertions)]
                if let Some(n) = std::env::var("WXLR_FAKE_FX").ok().and_then(|v| v.parse::<u32>().ok()) {
                    let bad = id <= n;
                    let _ = tx.send(Msg::Fx(id, bad.then(|| "fake".into())));
                    while !bad && !s2.load(Ordering::SeqCst) {
                        std::thread::sleep(Duration::from_millis(20));
                    }
                    return;
                }
                let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| unsafe { stream(id, &s2, &m2, &f2, &p2, &tx) }));
                let why = match r {
                    Ok(Ok(())) => String::new(),
                    Ok(Err(e)) => e,
                    Err(_) => "crash".into(),
                };
                let _ = tx.send(Msg::Fx(id, Some(why)));
            })
            .ok();
        Voice { stop, mute, way: shared, peak, th }
    }
    pub fn set(&self, way: Way) {
        if let Ok(mut g) = self.way.lock() {
            g.0 = way;
            g.1 = g.1.wrapping_add(1);
        }
    }
    /// المايك مكتوم: ما يطلع من هنا شي، حتى لو توجيه السامبل رجع للساوند بورد
    pub fn mute(&self, m: bool) {
        self.mute.store(m, Ordering::SeqCst);
    }
    pub fn peak_db(&self) -> f32 {
        let p = f32::from_bits(self.peak.load(Ordering::Relaxed));
        if p <= 0.0000001 {
            -72.0
        } else {
            (20.0 * p.log10()).max(-72.0)
        }
    }
}
impl Drop for Voice {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(t) = self.th.take() {
            let _ = t.join();
        }
    }
}

pub struct Ev(pub HANDLE);
impl Drop for Ev {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

/// «صوتي بس» يبدأ ويوقف ويتغير وهو شغال
fn solo_way(s: &mut Option<Box<Solo>>, want: Option<u8>) -> bool {
    let was = s.is_some();
    match (want, s.as_mut()) {
        (Some(v), Some(s)) => s.set(v),
        (Some(v), None) => {
            let mut n = Box::new(Solo::new());
            n.set(v);
            *s = Some(n);
        }
        (None, _) => *s = None,
    }
    was != s.is_some()
}

/// علامة من ويندوز (AUDCLNT_STREAMFLAGS_PREVENT_LOOPBACK_CAPTURE): الصوت يوصل للجهاز كامل، والبرنامج اللي يلقط
/// «صوت الكمبيوتر» ما ياخذه. بدونها شير الشاشة في الدسكورد ياخذ صوت الشخص من هنا، فيسمعونه مرتين
const NOT_IN_SHARES: u32 = 0x0100_0000;
/// يفتح التشغيل بهذي العلامة، وبدونها لو ويندوز قديم ما يعرفها
unsafe fn out_of_shares(dev: &IMMDevice, flags: u32, buf: i64, w: *const WAVEFORMATEX) -> windows::core::Result<IAudioClient> {
    let open = |fl: u32| {
        let c: IAudioClient = dev.Activate(CLSCTX_ALL, None)?;
        c.Initialize(AUDCLNT_SHAREMODE_SHARED, fl, buf, 0, w, None).map(|_| c)
    };
    open(flags | NOT_IN_SHARES).or_else(|_| open(flags))
}

unsafe fn stream(id: u32, stop: &AtomicBool, muted: &AtomicBool, shared: &Mutex<(Way, u32)>, peak: &AtomicU32, tx: &Sender<Msg>) -> Res {
    let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).at("mmdev")?;
    // نسخة المطور بس: WXLR_FXON = قناة ما أحد يسمعها، نلقط اللي يشتغل عليها بدل المكسر
    #[cfg(debug_assertions)]
    let on = std::env::var("WXLR_FXON").ok().map(|n| by_name(&en, &n).ok_or("nosample")).transpose()?;
    #[cfg(not(debug_assertions))]
    let on: Option<IMMDevice> = None;
    let hear = on.is_some();
    let (cdev, rdev) = match on {
        Some(d) => (d.clone(), d),
        None => ensure(&en, stop)?,
    };
    if stop.load(Ordering::SeqCst) {
        return Ok(());
    }
    // اللقط من مخرج السامبلر
    let cc: IAudioClient = cdev.Activate(CLSCTX_ALL, None).at("cact")?;
    let cf = cc.GetMixFormat().at("cfmt")?;
    // المكسر دايم على 48 ألف. لو جا يوم غيرها ويندوز يحوّلها لنا، لأن «صوتي بس» ما يشتغل إلا عليها
    let mut cfl = AUDCLNT_STREAMFLAGS_EVENTCALLBACK | if hear { AUDCLNT_STREAMFLAGS_LOOPBACK } else { 0 };
    if (*cf).nSamplesPerSec != 48000 {
        (*cf).nSamplesPerSec = 48000;
        (*cf).nAvgBytesPerSec = 48000 * (*cf).nBlockAlign as u32;
        cfl |= AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY;
    }
    let (sr, cch, cbits) = ((*cf).nSamplesPerSec, (*cf).nChannels as usize, (*cf).wBitsPerSample);
    let ev = Ev(CreateEventW(None, false, false, None).at("event")?);
    let r = cc.Initialize(AUDCLNT_SHAREMODE_SHARED, cfl, 200_000, 0, cf, None).at("cinit");
    CoTaskMemFree(Some(cf as *const c_void));
    r?;
    if cbits != 32 || cch == 0 {
        return Err("cbits".into());
    }
    cc.SetEventHandle(ev.0).at("cev")?;
    let cap: IAudioCaptureClient = cc.GetService().at("csvc")?;
    let mut per = 0i64;
    let _ = cc.GetDevicePeriod(Some(&mut per), None);
    let per_frames = ((per.max(30_000) as f64 / 10_000_000.0) * sr as f64) as u32;

    // التشغيل على قناة السامبل
    let rc: IAudioClient = rdev.Activate(CLSCTX_ALL, None).at("ract")?;
    let rf = rc.GetMixFormat().at("rfmt")?;
    let size = 18 + (*rf).cbSize as usize;
    let mut fb = std::slice::from_raw_parts(rf as *const u8, size).to_vec();
    CoTaskMemFree(Some(rf as *const c_void));
    let w = fb.as_mut_ptr() as *mut WAVEFORMATEX;
    let (rch, rbits) = ((*w).nChannels as usize, (*w).wBitsPerSample);
    let mut flags = 0;
    if (*w).nSamplesPerSec != sr {
        (*w).nSamplesPerSec = sr;
        (*w).nAvgBytesPerSec = sr * (*w).nBlockAlign as u32;
        flags |= AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY;
    }
    if rbits != 32 || rch == 0 {
        return Err("rbits".into());
    }
    drop(rc);
    let rc = out_of_shares(&rdev, flags, 500_000, w).at("rinit")?;
    let rbuf = rc.GetBufferSize().at("rbuf")?;
    let ren: IAudioRenderClient = rc.GetService().at("rsvc")?;
    let pre = (per_frames * 3 / 2).min(rbuf);
    ren.GetBuffer(pre).at("rpre")?;
    ren.ReleaseBuffer(pre, AUDCLNT_BUFFERFLAGS_SILENT.0 as u32).at("rpre2")?;

    let mut chain = Chain::new(sr as f32);
    let mut gen = 0u32;
    let mut solo: Option<Box<Solo>> = None;
    if let Ok(g) = shared.lock() {
        chain.set(&g.0.fx);
        solo_way(&mut solo, g.0.solo);
        gen = g.1;
    }
    // يفتح ويسكر بدون طقة
    let mut open = 0f32;
    let mut ti = 0u32;
    let _ = AvSetMmThreadCharacteristicsW(windows::core::w!("Pro Audio"), &mut ti);
    cc.Start().at("cstart")?;
    rc.Start().at("rstart")?;
    let _ = tx.send(Msg::Fx(id, None));
    let max_q = sr * 45 / 1000;
    #[cfg(debug_assertions)]
    let mut dbg = (Instant::now(), 0u32, 0usize, u32::MAX, 0u32, 0f32, 0f32, 0u32, std::time::Duration::ZERO);
    #[cfg(debug_assertions)]
    let dlog = std::env::var("WXLR_FXLOG").ok();
    #[cfg(debug_assertions)]
    let mute = std::env::var_os("WXLR_MUTE").is_some() || hear;
    #[cfg(debug_assertions)]
    let mut fout = std::env::var("WXLR_FXOUT").ok().and_then(|p| std::fs::File::create(p).ok());
    let mut mono: Vec<f32> = Vec::with_capacity(8192);
    let mut last = Instant::now();
    let mut talk = false;
    let res = loop {
        if stop.load(Ordering::SeqCst) {
            break Ok(());
        }
        if WaitForSingleObject(ev.0, 200) != WAIT_OBJECT_0 {
            if last.elapsed() > Duration::from_secs(3) {
                break Err("stall".into());
            }
            continue;
        }
        let mut bad = None;
        loop {
            let n = match cap.GetNextPacketSize() {
                Ok(n) => n,
                Err(e) => {
                    bad = Some(format!("cnext:{:08x}", e.code().0 as u32));
                    break;
                }
            };
            if n == 0 {
                break;
            }
            let mut data: *mut u8 = std::ptr::null_mut();
            let (mut frames, mut fl) = (0u32, 0u32);
            if let Err(e) = cap.GetBuffer(&mut data, &mut frames, &mut fl, None, None) {
                bad = Some(format!("cget:{:08x}", e.code().0 as u32));
                break;
            }
            let fr = frames as usize;
            if fl & (AUDCLNT_BUFFERFLAGS_SILENT.0 as u32) != 0 || data.is_null() {
                mono.extend(std::iter::repeat(0.0).take(fr));
            } else {
                let s = std::slice::from_raw_parts(data as *const f32, fr * cch);
                let k = 1.0 / cch as f32;
                for f in 0..fr {
                    let mut a = 0.0;
                    for c in 0..cch {
                        a += s[f * cch + c];
                    }
                    mono.push(a * k);
                }
            }
            let _ = cap.ReleaseBuffer(frames);
        }
        if let Some(b) = bad {
            break Err(b);
        }
        if mono.is_empty() {
            continue;
        }
        last = Instant::now();
        #[cfg(debug_assertions)]
        {
            dbg.1 += 1;
            dbg.2 += mono.len();
            dbg.5 = mono.iter().fold(dbg.5, |a, v| a.max(v.abs()));
        }
        #[cfg(debug_assertions)]
        let t0 = Instant::now();
        if let Ok(g) = shared.try_lock() {
            if g.1 != gen {
                chain.set(&g.0.fx);
                if solo_way(&mut solo, g.0.solo) {
                    open = 0.0;
                }
                gen = g.1;
            }
        }
        if let Some(s) = &mut solo {
            s.run(&mut mono);
        }
        // المحرك يفتح للشخص سماعته ويقفلها على هذا
        let now = solo.as_ref().is_some_and(|s| s.talking());
        if now != talk {
            talk = now;
            let _ = tx.send(Msg::Talk(id, now));
        }
        let to = if muted.load(Ordering::SeqCst) { 0.0 } else { 1.0 };
        if open != to || to == 0.0 {
            for v in mono.iter_mut() {
                open += (to - open).clamp(-1.0 / 240.0, 1.0 / 240.0);
                *v *= open;
            }
        }
        chain.process(&mut mono);
        #[cfg(debug_assertions)]
        {
            if let Some(f) = &mut fout {
                use std::io::Write;
                let _ = f.write_all(&mono.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>());
            }
            dbg.8 += t0.elapsed();
            dbg.6 = dbg.6.max(chain.peak);
        }
        let old = f32::from_bits(peak.load(Ordering::Relaxed));
        peak.store((chain.peak.max(old * 0.82)).to_bits(), Ordering::Relaxed);
        let pad = match rc.GetCurrentPadding() {
            Ok(p) => p,
            Err(e) => break Err(format!("rpad:{:08x}", e.code().0 as u32)),
        };
        #[cfg(debug_assertions)]
        {
            dbg.3 = dbg.3.min(pad);
            dbg.4 = dbg.4.max(pad);
            if pad > max_q {
                dbg.7 += 1;
            }
            if dbg.0.elapsed() >= Duration::from_secs(1) {
                if let Some(p) = &dlog {
                    use std::io::Write;
                    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(p) {
                        let _ = writeln!(f, "pk/s {} frames {} pad {}..{} in {:.1}dB out {:.1}dB skip {} dsp {:?} sr {} cch {} rch {}", dbg.1, dbg.2, dbg.3, dbg.4, 20.0 * dbg.5.max(1e-6).log10(), 20.0 * dbg.6.max(1e-6).log10(), dbg.7, dbg.8, sr, cch, rch);
                    }
                }
                dbg = (Instant::now(), 0, 0, u32::MAX, 0, 0.0, 0.0, 0, std::time::Duration::ZERO);
            }
        }
        if pad <= max_q {
            // لو الجهاز قرب يخلص اللي عنده نزيد له فراغ بسيط مرة وحدة عشان ما يتقطع الصوت
            let lead = if pad < per_frames / 2 { per_frames - pad } else { 0 } as usize;
            let n = ((lead + mono.len()) as u32).min(rbuf - pad);
            if n > 0 {
                match ren.GetBuffer(n) {
                    Ok(p) => {
                        let o = std::slice::from_raw_parts_mut(p as *mut f32, n as usize * rch);
                        for i in 0..n as usize {
                            let v = if i < lead { 0.0 } else { mono[i - lead] };
                            #[cfg(debug_assertions)]
                            let v = if mute { 0.0 } else { v };
                            for c in 0..rch {
                                o[i * rch + c] = v;
                            }
                        }
                        let _ = ren.ReleaseBuffer(n, 0);
                    }
                    Err(e) => break Err(format!("rget:{:08x}", e.code().0 as u32)),
                }
            }
        }
        mono.clear();
    };
    let _ = cc.Stop();
    let _ = rc.Stop();
    res
}

/// تجربة بدون جهاز: يقرا ملف أرقام f32 ويطلع ملف بعد المؤثرات
#[cfg(debug_assertions)]
pub fn offline(a: &[String]) {
    let inp = std::fs::read(&a[0]).unwrap();
    let mut x: Vec<f32> = inp.chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect();
    let v: Vec<f32> = a[2..].iter().map(|s| s.parse().unwrap_or(0.0)).collect();
    let g = |i: usize, d: f32| v.get(i).copied().unwrap_or(d);
    let fx = Fx { preset: "t".into(), pitch: g(0, 0.0), formant: g(1, 0.0), robot: g(2, 0.0), mega: g(3, 0.0), grit: g(4, 0.0), echo: g(5, 0.0), echo_ms: g(6, 280.0), reverb: g(7, 0.0), gain: g(8, 0.0), silver: g(9, 0.0), hq: true };
    let mut fx = fx;
    fx.hq = std::env::var("WXFX_FAST").is_err();
    let mut c = Chain::new(48000.0);
    c.set(&fx);
    println!("latency {} samples", c.latency());
    let t = Instant::now();
    for ch in x.chunks_mut(480) {
        c.process(ch);
    }
    println!("took {:?} for {:.1}s", t.elapsed(), x.len() as f32 / 48000.0);
    let out: Vec<u8> = x.iter().flat_map(|f| f.to_le_bytes()).collect();
    std::fs::write(&a[1], out).unwrap();
}

/// يطبع القنوات اللي لقيناها (نسخة المطور بس، ما يغير شي)
#[cfg(debug_assertions)]
pub fn channels() {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let Ok(en) = CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL) else { return };
        for (flow, want) in [(eRender, "System"), (eRender, "Sample"), (eCapture, "Broadcast Stream Mix"), (eCapture, "Chat Mic"), (eCapture, "Sample")] {
            match find_by(&en, flow, want) {
                Ok(Some(e)) => println!("{want}: named={} state={} {}", e.named, e.state.0, e.dev.GetId().map(|p| p.to_string().unwrap_or_default()).unwrap_or_default()),
                _ => println!("{want}: none"),
            }
        }
        for (f, n) in [(eRender, "play"), (eCapture, "rec")] {
            for r in [eConsole, eMultimedia, eCommunications] {
                let x = en.GetDefaultAudioEndpoint(f, r).and_then(|d| d.OpenPropertyStore(STGM_READ)).map(|s| prop(&s, &PKEY_Device_FriendlyName));
                println!("default {n} {}: {}", r.0, x.unwrap_or_default());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const P: &str = r"{2}.\\?\tusbaudio_enum#vid_1220&pid_8fe4&rev_0100&ks#8&d95b8a4&0&2#{6994ad04-93ef-11d0-a3cc-00a0c9223196}\";
    /// المسار الحقيقي كامل على قناة ما أحد يسمعها: نشغل عليها ملف (f32، 48 ألف) والمحرك يلقطه ويكتب اللي بيطلع:
    /// WXLR_FXON="Steam Streaming Speakers" WXLR_FXIN=in.f32 WXLR_FXOUT=out.f32 cargo test the_live_path -- --ignored --nocapture
    /// WXLR_FXSTEPS = "ثانية:شي" ومنها solo70 و plain و mute و open
    #[test]
    #[ignore]
    fn the_live_path() {
        let x: Vec<f32> = std::fs::read(std::env::var("WXLR_FXIN").unwrap()).unwrap().chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect();
        let mut steps: Vec<(f32, String)> = std::env::var("WXLR_FXSTEPS").unwrap_or_default().split(',').filter_map(|s| s.split_once(':').map(|(a, b)| (a.parse().unwrap(), b.to_string()))).collect();
        assert!(std::env::var("WXLR_FXON").is_ok());
        let (tx, rx) = std::sync::mpsc::channel();
        let mut said = vec![];
        let v = Voice::start(1, Way { fx: Fx::plain(), solo: Some(70) }, false, tx);
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).unwrap();
            let c: IAudioClient = by_name(&en, &std::env::var("WXLR_FXON").unwrap()).unwrap().Activate(CLSCTX_ALL, None).unwrap();
            let w = WAVEFORMATEX { wFormatTag: 3, nChannels: 1, nSamplesPerSec: 48000, nAvgBytesPerSec: 192000, nBlockAlign: 4, wBitsPerSample: 32, cbSize: 0 };
            c.Initialize(AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY, 2_000_000, 0, &w, None).unwrap();
            let (size, r) = (c.GetBufferSize().unwrap(), c.GetService::<IAudioRenderClient>().unwrap());
            c.Start().unwrap();
            let (mut at, t0) = (0, Instant::now());
            while at < x.len() {
                std::thread::sleep(Duration::from_millis(2));
                for m in rx.try_iter() {
                    if let Msg::Talk(_, on) = m {
                        println!("talk {} {:.3}", on as u8, t0.elapsed().as_secs_f32());
                    } else {
                        said.push(m);
                    }
                }
                let n = (size - c.GetCurrentPadding().unwrap()).min((x.len() - at) as u32);
                if n == 0 {
                    continue;
                }
                std::slice::from_raw_parts_mut(r.GetBuffer(n).unwrap() as *mut f32, n as usize).copy_from_slice(&x[at..at + n as usize]);
                r.ReleaseBuffer(n, 0).unwrap();
                at += n as usize;
                if steps.first().is_some_and(|s| at as f32 / 48000.0 >= s.0) {
                    match steps.remove(0).1.as_str() {
                        "plain" => v.set(Way { fx: Fx::plain(), solo: None }),
                        "mute" => v.mute(true),
                        "open" => v.mute(false),
                        s => v.set(Way { fx: Fx::plain(), solo: s.strip_prefix("solo").map(|n| n.parse().unwrap()) }),
                    }
                }
            }
            std::thread::sleep(Duration::from_millis(500));
            let _ = c.Stop();
        }
        assert!(matches!(said[..], [Msg::Fx(1, None)]));
    }
    /// شير الشاشة ما ياخذ صوت الشخص، والجهاز يوصله. على قناة ما أحد يسمعها:
    /// WXLR_FXON="Steam Streaming Speakers" cargo test a_share_does_not_hear -- --ignored --nocapture
    #[test]
    #[ignore]
    fn a_share_does_not_hear_the_person() {
        use windows::core::{implement, w, Interface, Ref, IUnknown, HRESULT};
        #[implement(IActivateAudioInterfaceCompletionHandler)]
        struct Done(Sender<()>);
        impl IActivateAudioInterfaceCompletionHandler_Impl for Done_Impl {
            fn ActivateCompleted(&self, _: Ref<IActivateAudioInterfaceAsyncOperation>) -> windows::core::Result<()> {
                let _ = self.0.send(());
                Ok(())
            }
        }
        const FMT: WAVEFORMATEX = WAVEFORMATEX { wFormatTag: 3, nChannels: 2, nSamplesPerSec: 48000, nAvgBytesPerSec: 384000, nBlockAlign: 8, wBitsPerSample: 32, cbSize: 0 };
        const CONV: u32 = AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY;
        // قوة نغمة وحدة بالديسيبل
        let tone = |x: &[f32], hz: f64| {
            let (a, b) = x.iter().enumerate().fold((0f64, 0f64), |(a, b), (i, s)| {
                let p = std::f64::consts::TAU * hz * i as f64 / 48000.0;
                (a + *s as f64 * p.cos(), b + *s as f64 * p.sin())
            });
            20.0 * (2.0 * a.hypot(b) / x.len().max(1) as f64).max(1e-9).log10()
        };
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).unwrap();
            let dev = by_name(&en, &std::env::var("WXLR_FXON").unwrap()).unwrap();
            // نغمتين: وحدة من طريق صوت الشخص، والثانية صوت عادي من الكمبيوتر
            let voice = out_of_shares(&dev, CONV, 2_000_000, &FMT).unwrap();
            let other: IAudioClient = dev.Activate(CLSCTX_ALL, None).unwrap();
            other.Initialize(AUDCLNT_SHAREMODE_SHARED, CONV, 2_000_000, 0, &FMT, None).unwrap();
            let mut outs = [(voice, 1234.0f64, 0u64), (other, 2345.0, 0)].map(|(c, hz, t)| (c.GetBufferSize().unwrap(), c.GetService::<IAudioRenderClient>().unwrap(), c, hz, t));
            // اللقط الأول مثل الشير، والثاني اللي يوصل للجهاز
            let mut p = AUDIOCLIENT_ACTIVATION_PARAMS { ActivationType: AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK, ..Default::default() };
            p.Anonymous.ProcessLoopbackParams = AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS { TargetProcessId: std::process::id(), ProcessLoopbackMode: PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE };
            let blob: [usize; 3] = [65, std::mem::size_of_val(&p), &p as *const _ as usize]; // PROPVARIANT من نوع VT_BLOB
            let (tx, rx) = std::sync::mpsc::channel();
            let h: IActivateAudioInterfaceCompletionHandler = Done(tx).into();
            let op = ActivateAudioInterfaceAsync(w!("VAD\\Process_Loopback"), &IAudioClient::IID, Some(blob.as_ptr() as *const _), &h).unwrap();
            rx.recv().unwrap();
            let (mut hr, mut got) = (HRESULT(0), None::<IUnknown>);
            op.GetActivateResult(&mut hr, &mut got).unwrap();
            hr.ok().unwrap();
            let share: IAudioClient = got.unwrap().cast().unwrap();
            let whole: IAudioClient = dev.Activate(CLSCTX_ALL, None).unwrap();
            let mut ins = [(share, 0), (whole, CONV)].map(|(c, fl)| {
                c.Initialize(AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK | fl, 2_000_000, 0, &FMT, None).unwrap();
                let cap = c.GetService::<IAudioCaptureClient>().unwrap();
                c.Start().unwrap();
                (c, cap, Vec::<f32>::new())
            });
            for o in &outs {
                o.2.Start().unwrap();
            }
            let t0 = Instant::now();
            while t0.elapsed() < Duration::from_secs(3) {
                for (size, r, c, hz, t) in &mut outs {
                    let n = *size - c.GetCurrentPadding().unwrap();
                    if n > 0 {
                        for f in std::slice::from_raw_parts_mut(r.GetBuffer(n).unwrap() as *mut [f32; 2], n as usize) {
                            *f = [0.003 * (std::f64::consts::TAU * *hz * *t as f64 / 48000.0).sin() as f32; 2];
                            *t += 1;
                        }
                        r.ReleaseBuffer(n, 0).unwrap();
                    }
                }
                for (_, cap, x) in &mut ins {
                    while cap.GetNextPacketSize().unwrap() > 0 {
                        let (mut d, mut n, mut f) = (std::ptr::null_mut(), 0, 0);
                        cap.GetBuffer(&mut d, &mut n, &mut f, None, None).unwrap();
                        let s = std::slice::from_raw_parts(d as *const [f32; 2], n as usize);
                        x.extend(s.iter().map(|v| if f & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 { 0.0 } else { v[0] }));
                        cap.ReleaseBuffer(n).unwrap();
                    }
                }
                std::thread::sleep(Duration::from_millis(5));
            }
            let level = |k: usize, hz: f64| tone(&ins[k].2[ins[k].2.len() / 2..], hz);
            let (person, pc, reaches) = (level(0, 1234.0), level(0, 2345.0), level(1, 1234.0));
            println!("in a share: the person {person:.1} dB, the PC's sound {pc:.1} dB; at the device: the person {reaches:.1} dB");
            assert!(person < -90.0 && pc > -53.0 && reaches > -53.0);
        }
    }
    #[test]
    fn channels_by_place() {
        let dev = "TC-HELICON GoXLR Mini";
        let pin = |x: &str| format!("{P}{x}");
        // التعريف القديم
        assert_eq!(rank(true, "Sample", "Sample (TC-HELICON GoXLR Mini)", "Sample", dev, &pin("pcm_in_01_c_04_sd3")), 2);
        // الميني مع تعريف 5.57: نفس المكان بس اسمها VOD
        assert_eq!(rank(true, "Sample", "VOD (TC-HELICON GoXLR Mini)", "VOD", dev, &pin("pcm_in_01_c_04_sd3")), 1);
        // الكبير عنده الثنتين: VOD ما تنحسب لأنها بمكان ثاني
        assert_eq!(rank(true, "Sample", "VOD (TC-HELICON GoXLR)", "VOD", "TC-HELICON GoXLR", &pin("pcm_in_01_c_23_sd4")), 0);
        // شخص غيّر اسم القناة
        assert_eq!(rank(false, "Sample", "Soundboard (TC-HELICON GoXLR Mini)", "Soundboard", dev, &pin("pcm_out_01_c_08_sd5")), 1);
        assert_eq!(rank(false, "Sample", "Music (TC-HELICON GoXLR Mini)", "Music", dev, &pin("pcm_out_01_c_06_sd4")), 0);
        // جهاز ثاني بنفس الاسم
        assert_eq!(rank(false, "Sample", "Sample (Other)", "Sample", "Other", r"\\?\hdaudio#x"), 0);
    }
}
