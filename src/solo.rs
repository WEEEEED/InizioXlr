// «صوتي بس»: المايك يطلّع كلام الشخص بس. التصفيق والكيبورد والطرق وصوت الغرفة ما تطلع، لا وهو يتكلم ولا وهو ساكت
//
// مايك واحد ما يعرف من أي جهة جا الصوت، فنعرفه من شيئين: هل هو كلام إنسان (RNNoise)، وهل هو قريب بعلو كلام الشخص
// نفسه. المايك مقفول دايم، وينفتح قبل الكلمة بشوي: الصوت متأخر أجزاء من الثانية، فنعرف إنه كلام قبل ما يطلع أوله.
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::ffi::c_void;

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

pub struct Solo {
    net: Option<Net>,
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
        Solo { net: Net::new(), ear: Ear::new(), late: (0..LOOK).map(|_| [0.0; N]).collect(), gain: 0.0, say: 0, inb: Vec::with_capacity(N * 4), out: VecDeque::with_capacity(N * 8), slack: false }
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
    fn frame(&mut self, x: &[f32; N]) -> [f32; N] {
        let mut y = [0f32; N];
        let Some(net) = &mut self.net else { return *x };
        let v = net.run(x, &mut y);
        let e = db(&y);
        let open = self.ear.hear(v, e);
        self.say = if open { 16 } else { self.say.saturating_sub(1) };
        self.late.push_back(y);
        let mut o = self.late.pop_front().unwrap_or(y);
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
            let mut c = Solo::new();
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
    /// بصوت حقيقي: WXLR_SAY كلام و WXLR_NOISE تصفيق وكيبورد، ملفات f32 على 48 ألف
    #[test]
    #[ignore]
    fn real_sounds() {
        let rd = |k: &str| -> Vec<f32> { std::fs::read(std::env::var(k).unwrap()).unwrap().chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect() };
        let run = |x: &[f32]| { let mut s = Solo::new(); let mut x = x.to_vec(); x.chunks_mut(480).for_each(|c| s.run(c)); x };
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
