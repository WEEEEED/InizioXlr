// «صوتي بس»: المايك يطلّع كلام الشخص بس. التصفيق والكيبورد والطرق وصوت الغرفة ما تطلع، لا وهو يتكلم ولا وهو ساكت
//
// مايك واحد ما يعرف من أي جهة جا الصوت، فنعرفه من شيئين: هل هو كلام إنسان (RNNoise)، وهل هو قريب بعلو كلام الشخص
// نفسه. المايك مقفول دايم، وينفتح قبل الكلمة بشوي: الصوت متأخر أجزاء من الثانية، فنعرف إنه كلام قبل ما يطلع أوله.
//
// واللي يجي مع الكلام في نفس اللحظة يفصله نموذج أقوى (DeepFilterNet3). وصوت الشخص نفسه ما ينلمس: إذا ما فيه إزعاج
// يطلع صوته الأصلي مثل ما دخل، ونموذج العزل ما ياخذ مكانه إلا لحظة الإزعاج.
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::ffi::c_void;
use std::sync::mpsc::{channel, Receiver};

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
#[serde(default)]
pub struct Set {
    pub on: bool,
    pub v: u8, // الشدة 0..100
}
impl Default for Set {
    fn default() -> Self {
        Set { on: false, v: 70 }
    }
}
impl Set {
    pub fn clamped(self) -> Set {
        Set { v: self.v.min(100), ..self }
    }
}

extern "C" {
    fn rnnoise_model_from_buffer(p: *const c_void, n: i32) -> *mut c_void;
    fn rnnoise_model_free(m: *mut c_void);
    fn rnnoise_create(m: *mut c_void) -> *mut c_void;
    fn rnnoise_destroy(s: *mut c_void);
    fn rnnoise_process_frame(s: *mut c_void, o: *mut f32, i: *const f32) -> f32;
}
/// أوله على حد 64: كود النموذج يقرا منه مباشرة
#[repr(C, align(64))]
struct Aligned<T: ?Sized>(T);
static MODEL: &Aligned<[u8]> = &Aligned(*include_bytes!("../native/rnnoise/model.bin"));

/// النموذج يشتغل بهالطول بس: 10 ملي ثانية على 48 ألف
const N: usize = 480;
/// كم قطعة نأخر الصوت عشان نلحق نفتح قبل أول الكلمة
const LOOK: usize = 2;
/// والصوت اللي يطلع كله متأخر كذا قطعة عن اللي دخل: قطعتين من RNNoise نفسه، والباقي LOOK
const RAW: usize = 2 + LOOK;
/// كم قطعة يسمعها النموذج الثاني قبل ما نعتمد عليه
const WARM: u32 = 30;
/// وكم قطعة فيها صوت يسمعها قبل ما ياخذ مكان الصوت الأصلي: أول ثانيتين ما يعرف صوت الشخص، ويغيره شوي
const KNOW: u32 = 200;

struct Net {
    m: *mut c_void,
    s: *mut c_void,
}
unsafe impl Send for Net {}
impl Net {
    fn new() -> Option<Net> {
        unsafe {
            let m = rnnoise_model_from_buffer(MODEL.0.as_ptr() as *const c_void, MODEL.0.len() as i32);
            if m.is_null() {
                return None;
            }
            let s = rnnoise_create(m);
            if s.is_null() {
                rnnoise_model_free(m);
                return None;
            }
            Some(Net { m, s })
        }
    }
    /// ينظف القطعة ويرجع كم هو متأكد إنها كلام (0 إلى 1)
    fn run(&mut self, x: &[f32; N], y: &mut [f32; N]) -> f32 {
        let a = x.map(|v| v * 32768.0);
        let v = unsafe { rnnoise_process_frame(self.s, y.as_mut_ptr(), a.as_ptr()) };
        for s in y.iter_mut() {
            *s = if s.is_finite() { *s / 32768.0 } else { 0.0 };
        }
        v
    }
}
impl Drop for Net {
    fn drop(&mut self) {
        unsafe {
            rnnoise_destroy(self.s);
            rnnoise_model_free(self.m);
        }
    }
}

/// يفصل كلام الشخص عن اللي معه في نفس اللحظة. صوته يطلع متأخر 3 قطع عن اللي دخل
struct Deep(deepfilter::tract::DfTract);
// يتبنى في خيط لحاله وينتقل كامل لخيط الصوت، وما أحد غيره يمسكه
unsafe impl Send for Deep {}
const DEEP_LATE: usize = 3;
impl Deep {
    fn new() -> Option<Deep> {
        use deepfilter::tract::{DfParams, DfTract, RuntimeParams};
        let p = DfParams::from_bytes(include_bytes!("../native/deepfilter/model.tar.gz")).ok()?;
        // يشتغل كامل طول الوقت: لو يفتح ويقفل لحاله يتغير الصوت بنص الكلمة
        let d = DfTract::new(p, &RuntimeParams::default().with_thresholds(-10.0, 100.0, 100.0)).ok()?;
        (d.hop_size == N && d.sr == 48000 && d.lookahead + 1 == DEEP_LATE).then_some(Deep(d))
    }
    fn run(&mut self, x: &[f32; N]) -> Option<[f32; N]> {
        let mut y = [0f32; N];
        let i = ndarray::ArrayView2::from_shape((1, N), &x[..]).ok()?;
        let o = ndarray::ArrayViewMut2::from_shape((1, N), &mut y[..]).ok()?;
        self.0.process(i, o).ok()?;
        y.iter().all(|v| v.is_finite()).then_some(y)
    }
}

/// كم نسمع من كل واحد: الصوت الأصلي (0) أو المعزول (1)
struct Hand {
    say: f32, // علو كلامه القريب
    pure: Option<f32>, // آخر قطعتين كلام صافي ما معه شي، وهذا علوها (ديسيبل)
    two: bool,
    keep: u32,
    want: f32,
    at: f32,
}
impl Hand {
    fn new() -> Hand {
        Hand { say: 0.0, pure: None, two: false, keep: 0, want: 0.0, at: 0.0 }
    }
    /// يشوف القطعة الجاية: اللي شاله العزل منها كم هو جنب الكلام. الكلام الصافي يطلع تحت -23 ديسيبل، والتصفيق
    /// والكيبورد فوق -13
    fn see(&mut self, raw: &[f32; N], clean: &[f32; N]) {
        let p = |x: &mut dyn Iterator<Item = f32>| x.map(|v| v * v).sum::<f32>() / N as f32;
        let gone = p(&mut raw.iter().zip(clean).map(|(a, b)| a - b));
        let now = p(&mut clean.iter().copied());
        self.say = now.max(self.say * 0.93);
        let one = now > 3e-5 && gone < now * 0.02;
        self.pure = (one && self.two).then(|| 10.0 * now.log10());
        self.two = one;
        let r = 10.0 * ((gone + 1e-12) / (self.say + 1e-9)).log10();
        let k = if gone < 1e-6 { 0.0 } else { ((r + 22.0) / 9.0).clamp(0.0, 1.0) };
        if k >= self.want {
            (self.want, self.keep) = (k, 12);
        } else if self.keep > 0 {
            self.keep -= 1;
        } else {
            self.want = (self.want - 0.1).max(k);
        }
    }
    fn mix(&mut self, raw: &[f32; N], clean: &[f32; N]) -> [f32; N] {
        let step = (self.want - self.at) / N as f32;
        let mut o = [0f32; N];
        for i in 0..N {
            self.at += step;
            o[i] = raw[i] + (clean[i] - raw[i]) * self.at;
        }
        self.at = self.want;
        if self.at == 0.0 {
            return *raw;
        }
        o
    }
}

fn db(x: &[f32]) -> f32 {
    10.0 * (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32 + 1e-12).log10()
}

/// متى نفتح ومتى نقفل
struct Ear {
    sure: f32, // كم لازم يكون متأكد إنه كلام
    need: u32, // وكم قطعة ورا بعض
    near: f32, // كم ممكن يكون أوطى من كلام الشخص المعتاد (ديسيبل)
    hold: u32, // كم يبقى مفتوح بعد آخر كلام
    // ---
    me: Option<f32>, // علو كلام الشخص المعتاد
    run: u32,
    left: u32,
    far: u32,
}
impl Ear {
    fn new() -> Ear {
        let mut e = Ear { sure: 0.0, need: 0, near: 0.0, hold: 0, me: None, run: 0, left: 0, far: 0 };
        e.set(0.7);
        e
    }
    fn set(&mut self, k: f32) {
        self.sure = 0.55 + 0.35 * k;
        self.need = if k > 0.75 { 3 } else { 2 };
        self.near = 36.0 - 20.0 * k;
        self.hold = (34.0 - 18.0 * k) as u32;
    }
    /// v كم هو كلام، e علوه. يرجع: مفتوح؟
    fn hear(&mut self, v: f32, e: f32) -> bool {
        let close = e > -62.0 && self.me.is_none_or(|m| e > m - self.near);
        if v >= self.sure && close {
            self.run += 1;
            self.far = 0;
            if self.left > 0 {
                // مفتوح: حرف واحد يكفي يبقيه
                self.left = self.left.max(self.hold / 2);
            }
            if self.run >= self.need {
                self.left = self.hold;
                let m = self.me.get_or_insert(e);
                *m += (e - *m) * if e > *m { 0.12 } else { 0.002 };
            }
        } else {
            self.run = 0;
            if self.left > 0 {
                // آخر الكلمة: لسا كلام بس أخف
                if v >= 0.5 && close {
                    self.left = self.left.max(self.hold / 2);
                }
                self.left -= 1;
            }
            // كلام واضح بس أوطى من المعتاد، ومطوّل: يمكن الشخص نزّل صوت المايك أو بعد عنه. نتعود عليه
            if v >= self.sure && e > -62.0 {
                self.far += 1;
                if self.far > 300 {
                    if let Some(m) = &mut self.me {
                        *m -= 0.04;
                    }
                }
            }
        }
        self.left > 0
    }
}

impl Ear {
    /// حرف زي القاف والكاف يجي قبل الصوت نفسه، والأول ما يعرفه كلام: نفتح له لو طلع صافي وبعلو الشخص. التصفيق
    /// والكيبورد ما يطلعون صافيين
    fn pure(&mut self, e: Option<f32>) -> bool {
        if let (Some(e), Some(m)) = (e, self.me) {
            if e > m - self.near * 0.6 {
                self.left = self.left.max(6);
            }
        }
        self.left > 0
    }
}

pub struct Solo {
    net: Option<Net>,
    deep: Option<Deep>,
    soon: Option<Receiver<Deep>>, // يتجهز في الخلفية (ثلث ثانية)، ولين يجهز نمشي على الأول لحاله
    warm: u32,
    know: u32,
    hand: Hand,
    raw: VecDeque<[f32; N]>, // الصوت مثل ما دخل، آخره أول قطعة
    held: [f32; N],          // المعزول، متأخر قطعة زيادة عشان نشوف الإزعاج قبل ما يطلع
    ear: Ear,
    late: VecDeque<[f32; N]>,
    gain: f32,
    say: u32,
    inb: Vec<f32>,
    out: VecDeque<f32>,
    slack: bool,
}
impl Solo {
    pub fn new() -> Solo {
        let (tx, rx) = channel();
        let _ = std::thread::Builder::new().name("deep".into()).spawn(move || {
            if let Some(d) = Deep::new() {
                let _ = tx.send(d);
            }
        });
        Solo { net: Net::new(), deep: None, soon: Some(rx), warm: 0, know: 0, hand: Hand::new(), raw: (0..=RAW).map(|_| [0.0; N]).collect(), held: [0.0; N], ear: Ear::new(), late: (0..LOOK).map(|_| [0.0; N]).collect(), gain: 0.0, say: 0, inb: Vec::with_capacity(N * 4), out: VecDeque::with_capacity(N * 8), slack: false }
    }
    #[cfg(test)]
    fn ready(mut self) -> Solo {
        self.deep = self.soon.take().and_then(|r| r.recv().ok());
        assert!(self.deep.is_some());
        self
    }
    /// 0 إلى 100: كل ما زاد صار أدق وأقفل
    pub fn set(&mut self, v: u8) {
        self.ear.set(v.min(100) as f32 / 100.0);
    }
    /// الشخص يتكلم الحين. يبقى شوي بعد ما يقفل، عشان سماعته ما تفتح وتقفل بين كلمة وكلمة
    pub fn talking(&self) -> bool {
        self.say > 0 || self.net.is_none()
    }
    pub fn run(&mut self, x: &mut [f32]) {
        self.inb.extend_from_slice(x);
        let mut at = 0;
        while self.inb.len() - at >= N {
            let mut f = [0f32; N];
            f.copy_from_slice(&self.inb[at..at + N]);
            let y = self.frame(&f);
            self.out.extend(y);
            at += N;
        }
        self.inb.drain(..at);
        // ويندوز ما يعطي 10 ملي ثانية بالضبط كل مرة: نخلي بيننا وبينه مثلها، مرة وحدة وتكفي
        if self.out.len() < x.len() && !self.slack {
            self.slack = true;
            for _ in 0..N {
                self.out.push_front(0.0);
            }
        }
        for v in x.iter_mut() {
            *v = self.out.pop_front().unwrap_or(0.0);
        }
    }
    /// يبدل قطعة RNNoise بصوت الشخص الأصلي، والمعزول وقت الإزعاج
    fn split(&mut self, x: &[f32; N], o: &mut [f32; N]) {
        if let Some(d) = self.soon.as_ref().and_then(|r| r.try_recv().ok()) {
            (self.deep, self.soon) = (Some(d), None);
        }
        let Some(d) = &mut self.deep else { return };
        let Some(y) = d.run(x) else {
            // ما يصير، ولو صار نرجع للأول ولا يوقف الصوت
            (self.deep, self.hand) = (None, Hand::new());
            return;
        };
        if self.know < KNOW {
            self.know += (db(x) > -50.0) as u32;
        } else {
            self.hand.see(&self.raw[RAW - DEEP_LATE], &y);
        }
        let was = std::mem::replace(&mut self.held, y);
        let new = self.hand.mix(&self.raw[0], &was);
        self.warm = (self.warm + 1).min(WARM + 1);
        if self.warm == WARM {
            // أول مرة: من هذا لذاك بدون طقة
            for (i, v) in o.iter_mut().enumerate() {
                *v += (new[i] - *v) * (i + 1) as f32 / N as f32;
            }
        } else if self.warm > WARM {
            *o = new;
        }
    }
    fn frame(&mut self, x: &[f32; N]) -> [f32; N] {
        let mut y = [0f32; N];
        let Some(net) = &mut self.net else { return *x };
        let v = net.run(x, &mut y);
        let e = db(&y);
        self.late.push_back(y);
        let mut o = self.late.pop_front().unwrap_or(y);
        self.raw.pop_front();
        self.raw.push_back(*x);
        self.split(x, &mut o);
        let open = self.ear.hear(v, e) | self.ear.pure(self.hand.pure);
        self.say = if open { 16 } else { self.say.saturating_sub(1) };
        // يفتح في 5 ملي ثانية، ويقفل في 40
        let step = if open { 1.0 / 240.0 } else { -1.0 / 1920.0 };
        for s in &mut o {
            self.gain = (self.gain + step).clamp(0.0, 1.0);
            *s *= self.gain * self.gain * (3.0 - 2.0 * self.gain);
        }
        o
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const TALK: f32 = 0.98; // كذا يعطي النموذج للكلام، والتصفيق والكيبورد حول 0.06
    fn ear(k: f32) -> Ear {
        let mut e = Ear::new();
        e.set(k);
        for _ in 0..200 {
            e.hear(TALK, -20.0);
        }
        for _ in 0..100 {
            e.hear(0.02, -90.0);
        }
        e
    }
    #[test]
    fn opens_before_the_word_and_shuts_after_it() {
        for k in [0.0, 0.3, 0.6, 1.0] {
            let mut e = ear(k);
            assert!(!e.hear(0.02, -90.0));
            // أول الكلمة أوطى من وسطها
            let at = (0..10).position(|_| e.hear(TALK, -30.0)).unwrap();
            assert!(at <= LOOK, "{k}: {at}");
            for _ in 0..30 {
                assert!(e.hear(TALK, -20.0));
            }
            // سكتة قصيرة بين حرفين ما تقطع
            assert!((0..8).all(|_| e.hear(0.1, -45.0)), "{k}");
            e.hear(TALK, -20.0);
            let n = (0..100).position(|_| !e.hear(0.02, -90.0)).unwrap();
            assert!((7..=40).contains(&n), "{k}: {n}");
        }
    }
    #[test]
    fn claps_and_keys_stay_out() {
        let mut e = ear(0.6);
        // عالية ومو كلام، وفيها قطعة وحدة تشبه الكلام
        assert!((0..500).all(|i| !e.hear(if i % 7 == 0 { 0.9 } else { 0.2 }, -8.0)));
    }
    #[test]
    fn somebody_far_stays_out_and_a_lower_mic_comes_back() {
        // واحد بعيد بالغرفة، جملة جملة، والشخص يتكلم بينها
        let mut e = ear(0.6);
        for _ in 0..20 {
            assert!((0..200).all(|_| !e.hear(TALK, -48.0)));
            for _ in 0..60 {
                e.hear(TALK, -20.0);
            }
            for _ in 0..60 {
                e.hear(0.0, -90.0);
            }
        }
        // الشخص نزّل صوت المايك 30 ديسيبل: ما ينقفل عليه للأبد
        let mut e = ear(0.6);
        let n = (0..2000).position(|_| e.hear(TALK, -50.0)).unwrap();
        assert!(n < 700, "{n}");
        // ولو رفعه نسمعه على طول
        assert!((0..4).any(|_| e.hear(TALK, -12.0)));
    }
    /// الصوت نفسه مهما كان طول القطع: ما يضيع شي ولا يدخل سكوت بالنص
    #[test]
    fn any_block_size_is_the_same_without_gaps() {
        let mut s = 0x1234_5678u32;
        let x: Vec<f32> = (0..96000).map(|_| { s ^= s << 13; s ^= s >> 17; s ^= s << 5; (s as f32 / u32::MAX as f32 - 0.5) * 0.4 }).collect();
        let run = |sizes: &[usize]| {
            let mut c = Solo::new().ready();
            assert!(c.net.is_some());
            // مفتوح طول الوقت
            (c.ear.sure, c.ear.near) = (0.0, 1000.0);
            let (mut o, mut at, mut k) = (vec![], 0, 0);
            while at < x.len() {
                let n = sizes[k % sizes.len()].min(x.len() - at);
                let mut b = x[at..at + n].to_vec();
                c.run(&mut b);
                o.extend(b);
                (at, k) = (at + n, k + 1);
            }
            o
        };
        let a = run(&[480]);
        assert!(a.iter().any(|v| *v != 0.0));
        for s in [&[441usize, 480, 512][..], &[960], &[240], &[1, 479, 7, 1000]] {
            let b = run(s);
            assert!((0..=N).any(|d| (20000..90000).all(|i| a[i] == b[i + d])), "{s:?}");
        }
    }
    fn noise(n: usize, k: f32) -> Vec<f32> {
        let mut s = 0x1234_5678u32;
        (0..n).map(|_| { s ^= s << 13; s ^= s >> 17; s ^= s << 5; (s as f32 / u32::MAX as f32 - 0.5) * k }).collect()
    }
    /// ما فيه إزعاج: يطلع صوته نفسه بالضبط. وإزعاج: المعزول، ويرجع بعده للأصلي
    #[test]
    fn a_clean_voice_is_the_very_same_sound() {
        let n = noise(N * 400, 0.3);
        let at = |i: usize| -> [f32; N] { n[i * N..(i + 1) * N].try_into().unwrap() };
        let mut h = Hand::new();
        for i in 0..100 {
            // العزل يغير الصوت الصافي شوي (-27 ديسيبل)، وما ياخذ مكانه
            let (raw, clean) = (at(i), at(i).map(|v| v * 0.955));
            h.see(&raw, &clean);
            assert_eq!(h.mix(&raw, &clean), raw);
        }
        for i in 100..110 {
            let (clean, clap) = (at(i), at(i + 200));
            let raw: [f32; N] = std::array::from_fn(|j| clean[j] + clap[j]);
            h.see(&raw, &clean);
            let o = h.mix(&raw, &clean);
            if i > 100 {
                assert!(o.iter().zip(&clean).all(|(a, b)| (a - b).abs() < 1e-6));
            }
        }
        let back = (110..200).position(|i| {
            let clean = at(i);
            h.see(&clean, &clean);
            h.mix(&clean, &clean);
            h.at == 0.0
        });
        assert!((10..40).contains(&back.unwrap()), "{back:?}");
    }
    /// الأصلي والمعزول على نفس اللحظة بالضبط، والتأخير الكامل 40 ملي ثانية مثل أول
    #[test]
    fn both_ways_are_on_time() {
        let mut c = Solo::new().ready();
        (c.ear.sure, c.ear.near) = (0.0, 1000.0);
        let x = noise(48000, 0.4);
        let mut y = x.clone();
        y.chunks_mut(N).for_each(|b| c.run(b));
        // ضجة: المعزول. نشوف القطع نفسها قبل الخلط
        let mut d = Solo::new().ready();
        for f in x.chunks_exact(N) {
            d.frame(f.try_into().unwrap());
        }
        assert!(d.raw[0][..] == x[(100 - RAW - 1) * N..(100 - RAW) * N]);
        // نبضة وحدة تطلع من النموذج بعد DEEP_LATE قطع
        let mut deep = Deep::new().unwrap();
        let (mut best, mut say) = ((0.0f32, 0), vec![0f32; N * 60]);
        for (i, v) in say.iter_mut().enumerate() {
            let t = i as f32 / 48000.0;
            *v = (1..20).map(|h| (t * 140.0 * h as f32 * std::f32::consts::TAU).sin() / h as f32).sum::<f32>() * 0.1 * (0.5 - 0.5 * (t * 4.0 * std::f32::consts::TAU).cos());
        }
        let o: Vec<f32> = say.chunks_exact(N).flat_map(|f| deep.run(f.try_into().unwrap()).unwrap()).collect();
        for lag in 0..N * 6 {
            let m = (N * 20..N * 50).map(|i| o[i + lag] * say[i]).sum::<f32>();
            if m > best.0 {
                best = (m, lag);
            }
        }
        assert_eq!(best.1, DEEP_LATE * N);
    }
    /// يمرر ملفات f32 على 48 ألف: WXLR_FILES = مجلد، كل i_*.f32 فيه يطلع منه n_*.f32
    #[test]
    #[ignore]
    fn files() {
        let d = std::env::var("WXLR_FILES").unwrap();
        let all: Vec<_> = std::fs::read_dir(d).unwrap().flatten().map(|e| e.path()).filter(|p| p.file_name().unwrap().to_string_lossy().starts_with("i_")).collect();
        std::thread::scope(|t| {
            for p in &all {
                t.spawn(move || {
                    let mut x: Vec<f32> = std::fs::read(p).unwrap().chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect();
                    let mut s = Solo::new().ready();
                    s.set(70);
                    let (t0, mut worst, n) = (std::time::Instant::now(), 0f64, x.len() / N);
                    let mut noisy = 0;
                    for (i, c) in x.chunks_mut(N).enumerate() {
                        let a = std::time::Instant::now();
                        s.run(c);
                        noisy += (s.hand.at > 0.0) as usize;
                        if i > 50 { worst = worst.max(a.elapsed().as_secs_f64() * 1e3); }
                    }
                    println!("{} {:.2} ms a frame, longest {:.2}, separated {:.1}%", p.file_name().unwrap().to_string_lossy(), t0.elapsed().as_secs_f64() * 1e3 / n as f64, worst, noisy as f64 * 100.0 / n as f64);
                    let to = p.with_file_name(p.file_name().unwrap().to_string_lossy().replacen("i_", "n_", 1));
                    std::fs::write(to, x.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>()).unwrap();
                });
            }
        });
    }
    /// بصوت حقيقي: WXLR_SAY كلام و WXLR_NOISE تصفيق وكيبورد، ملفات f32 على 48 ألف
    #[test]
    #[ignore]
    fn real_sounds() {
        let rd = |k: &str| -> Vec<f32> { std::fs::read(std::env::var(k).unwrap()).unwrap().chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect() };
        let run = |x: &[f32]| { let mut s = Solo::new().ready(); let mut x = x.to_vec(); x.chunks_mut(480).for_each(|c| s.run(c)); x };
        let (say, noise) = (rd("WXLR_SAY"), rd("WXLR_NOISE"));
        // قبل أول كلمة ما يعرف قوة صوته بعد، وبعدها يعرفها
        for (when, said) in [("before the first word", 0), ("after 20 s of speech", 960_000)] {
            let left = run(&[&say[..said], &noise[..]].concat()).split_off(said + 48000);
            let open = left.chunks(480).filter(|c| c.iter().any(|v| v.abs() > 1e-5)).count() as f32 / left.len() as f32 * 480.0;
            println!("noise {when}: in {:.1} dB, out {:.1} dB, open {:.2}%", db(&noise), db(&left), open * 100.0);
            assert!(open < if said == 0 { 0.03 } else { 0.001 });
        }
        let out = run(&say);
        println!("speech: in {:.1} dB, out {:.1} dB", db(&say), db(&out));
        assert!((db(&out) - db(&say)).abs() < 1.0);
    }
}
