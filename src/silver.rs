// الصدى الفضي: صدى الكرت الفضي المشهور «كهف مسكون» (Haunted Cavern).
// صوتك يوصل أول جدار بعد عُشر ثانية، وبعدها موجة ثقيلة تكبر ثانيتين وتهدأ على مهلها.
use std::f32::consts::PI;

const LINES: usize = 8;
/// أطوال خطوط الذيل (ملي ثانية): متباعدة عشان ما تتراكب
const LINE_MS: [f32; LINES] = [31.7, 37.3, 41.9, 47.3, 53.3, 59.9, 67.1, 73.7];
/// الجدران القريبة: متى ترد وكم
const WALLS: [(f32, f32); 6] = [(7.0, 0.8), (11.0, -0.7), (17.0, 0.6), (23.0, -0.5), (29.0, 0.45), (37.0, -0.35)];
/// (الطول، القوة) لكل قطعة تنثر الصوت قبل الذيل
const SMEAR: [(f32, f32); 8] = [(4.77, 0.6), (3.59, 0.6), (12.73, 0.55), (9.31, 0.55), (43.1, 0.7), (71.3, 0.7), (97.7, 0.7), (131.9, 0.7)];
const SIZE: f32 = 2.0;
const WAIT_MS: f32 = 105.0;
/// كم ثانية لين يهدأ الذيل
const DECAY: f32 = 20.5;
/// اهتزاز بسيط في الذيل: السرعة والمدى
const SWAY: (f32, f32) = (11.9, 0.15);
/// يبعد الأرقام المتناهية الصغر لأنها تثقل المعالج، وما تنسمع أبد
const TINY: f32 = 1e-18;

fn undb(d: f32) -> f32 {
    10f32.powf(d / 20.0)
}

#[derive(Clone, Copy)]
struct Bq([f32; 5], f32, f32);
impl Bq {
    /// kind: 0 يقص العالي، 1 يقص الواطي، 2 جرس، 3 رف عالي
    fn new(kind: u8, f: f32, q: f32, gain: f32, sr: f32) -> Bq {
        let (s, c) = (2.0 * PI * f.min(sr * 0.45) / sr).sin_cos();
        let al = s / (2.0 * q);
        let a = 10f32.powf(gain / 40.0);
        let r = 2.0 * a.sqrt() * al;
        let (b0, b1, b2, a0, a1, a2) = match kind {
            0 => ((1.0 - c) / 2.0, 1.0 - c, (1.0 - c) / 2.0, 1.0 + al, -2.0 * c, 1.0 - al),
            1 => ((1.0 + c) / 2.0, -(1.0 + c), (1.0 + c) / 2.0, 1.0 + al, -2.0 * c, 1.0 - al),
            2 => (1.0 + al * a, -2.0 * c, 1.0 - al * a, 1.0 + al / a, -2.0 * c, 1.0 - al / a),
            _ => (
                a * ((a + 1.0) + (a - 1.0) * c + r),
                -2.0 * a * ((a - 1.0) + (a + 1.0) * c),
                a * ((a + 1.0) + (a - 1.0) * c - r),
                (a + 1.0) - (a - 1.0) * c + r,
                2.0 * ((a - 1.0) - (a + 1.0) * c),
                (a + 1.0) - (a - 1.0) * c - r,
            ),
        };
        Bq([b0 / a0, b1 / a0, b2 / a0, a1 / a0, a2 / a0], 0.0, 0.0)
    }
    #[inline]
    fn run(&mut self, x: f32) -> f32 {
        let y = self.0[0] * x + self.1;
        self.1 = self.0[1] * x - self.0[3] * y + self.2;
        self.2 = self.0[2] * x - self.0[4] * y;
        y
    }
}

/// خط تأخير ينقرا من أي مكان فيه
struct Line {
    buf: Vec<f32>,
    w: usize,
}
impl Line {
    fn new(n: usize) -> Line {
        Line { buf: vec![0.0; (n + 4).next_power_of_two()], w: 0 }
    }
    #[inline]
    fn tap(&self, d: f32) -> f32 {
        let m = self.buf.len() - 1;
        let d = d.clamp(1.0, (self.buf.len() - 3) as f32);
        let (i, f) = (d as usize, d.fract());
        let (a, b) = (self.buf[self.w.wrapping_sub(i) & m], self.buf[self.w.wrapping_sub(i + 1) & m]);
        a + (b - a) * f
    }
    #[inline]
    fn push(&mut self, x: f32) {
        self.w = self.w.wrapping_add(1);
        let m = self.buf.len() - 1;
        self.buf[self.w & m] = x;
    }
}

/// صوت واحد يدخل، ويطلع كثير ورا بعض
struct Smear {
    buf: Vec<f32>,
    i: usize,
    g: f32,
}
impl Smear {
    #[inline]
    fn run(&mut self, x: f32) -> f32 {
        let b = self.buf[self.i];
        let v = x + b * self.g;
        self.buf[self.i] = v;
        self.i = (self.i + 1) % self.buf.len();
        b - v * self.g
    }
}

/// يخلط الخطوط ببعض بدون ما يزيد أو ينقص الصوت
#[inline]
fn spread(v: &mut [f32; LINES]) {
    for h in [1, 2, 4] {
        for i in (0..LINES).step_by(h * 2) {
            for j in i..i + h {
                let (a, b) = (v[j], v[j + h]);
                v[j] = a + b;
                v[j + h] = a - b;
            }
        }
    }
    for x in v.iter_mut() {
        *x *= 0.353_553_4;
    }
}

pub struct Silver {
    ms: f32,
    sr: f32,
    input: Line,
    smear: Vec<Smear>,
    lines: Vec<Line>,
    fb: [f32; LINES],
    norm: f32,
    f: [Bq; 4],
    ph: f32,
    glide: f32,
    amt: f32,
    /// مستوى الصوت والصدى، ومع أي قوة انحسبوا
    lv: (f32, f32, f32),
}
impl Silver {
    pub fn new(sr: f32) -> Silver {
        let ms = 0.001 * sr;
        let mut fb = [0.0; LINES];
        let mut pw = 0.0;
        for (g, t) in fb.iter_mut().zip(LINE_MS) {
            *g = 10f32.powf(-3.0 * t * 0.001 * SIZE / DECAY);
            pw += *g * *g;
        }
        Silver {
            ms,
            sr,
            input: Line::new(((WAIT_MS + WALLS[5].0 * SIZE) * ms) as usize + 8),
            smear: SMEAR.iter().map(|&(t, g)| Smear { buf: vec![0.0; ((t * ms) as usize).max(4)], i: 0, g }).collect(),
            lines: LINE_MS.iter().map(|t| Line::new(((t * SIZE + 2.0 * SWAY.1) * ms) as usize + 8)).collect(),
            fb,
            norm: (1.0 - pw / LINES as f32).max(0.003).sqrt(),
            f: [Bq::new(0, 4500.0, 0.7, 0.0, sr), Bq::new(1, 90.0, 0.7, 0.0, sr), Bq::new(2, 1400.0, 0.8, 0.5, sr), Bq::new(3, 2500.0, 0.7, -5.5, sr)],
            ph: 0.0,
            glide: 1.0 - (-1.0 / (60.0 * ms)).exp(),
            amt: 0.0,
            lv: (0.0, 1.0, 0.0),
        }
    }
    /// amt: القوة من 0 إلى 1
    #[inline]
    pub fn run(&mut self, x: f32, amt: f32) -> f32 {
        self.amt += self.glide * (amt - self.amt);
        if (self.amt - self.lv.0).abs() > 1e-4 {
            let (v, e) = levels(self.amt * 100.0);
            self.lv = (self.amt, v, e);
        }
        self.input.push(x);
        let wait = WAIT_MS * self.ms;
        let mut near = 0.0;
        for (t, g) in WALLS {
            near += self.input.tap(wait + t * SIZE * self.ms) * g;
        }
        let mut v = self.input.tap(wait) + TINY;
        for a in &mut self.smear {
            v = a.run(v);
        }
        self.ph = (self.ph + SWAY.0 / self.sr).fract();
        let k = SWAY.1 * self.ms;
        let (s, c) = (2.0 * PI * self.ph).sin_cos();
        let wob = [s * k, c * k, -s * k, -c * k];
        let mut o = [0f32; LINES];
        let mut tail = 0.0;
        for i in 0..LINES {
            let y = self.lines[i].tap(LINE_MS[i] * SIZE * self.ms + k + 1.0 + wob[i % 4]);
            o[i] = y * self.fb[i];
            tail += if i % 2 == 0 { y } else { -y };
        }
        spread(&mut o);
        for i in 0..LINES {
            self.lines[i].push(o[i] + if i % 2 == 0 { v } else { -v });
        }
        let mut w = near * 1.25 + tail * self.norm * 0.6;
        for f in &mut self.f {
            w = f.run(w);
        }
        x * self.lv.1 + w * self.lv.2
    }
}

/// منحنى الكرت نفسه (0 إلى 100): كم ينزل صوتك وكم يعلى الصدى، ومدفوع فوق الكرت:
/// 9 ديسيبل عند النص و22 عند الآخر
fn levels(a: f32) -> (f32, f32) {
    let a = a.clamp(0.0, 100.0);
    if a <= 0.0 {
        return (1.0, 0.0);
    }
    let feed = |a: f32| {
        let k = a / 100.0;
        0.404 * 0.855 * k.powf(0.58) * (0.69 * k.powf(-0.245)).min(1.45)
    };
    let x = ((a - 10.0) / 90.0).max(0.0);
    let gap = 11.0 * x.powf(0.9) + 11.0 * x.powf(1.25);
    let cut = if a <= 10.0 {
        0.0
    } else {
        let g = feed(a) / feed(10.0);
        10.0 * ((1.0 + 0.063 * g * g * 10f32.powf(gap / 10.0)) / 1.063).log10()
    };
    let push = 18.0 * a / 100.0 + 4.0 * ((a - 50.0) / 50.0).max(0.0).powf(1.3);
    (undb(-cut), feed(a) * undb(gap - cut + push - 2.6))
}

#[cfg(test)]
mod tests {
    use super::Silver;
    #[test]
    fn strong_long_and_clean_at_zero() {
        let mut s = Silver::new(48000.0);
        let x: Vec<f32> = (0..48000 * 5).map(|i| if i < 48000 { (i as f32 * 0.04).sin() * 0.1 } else { 0.0 }).collect();
        let y: Vec<f32> = x.iter().map(|v| s.run(*v, 0.6)).collect();
        let rms = |v: &[f32]| (v.iter().map(|x| x * x).sum::<f32>() / v.len() as f32).sqrt();
        // بعد ما تسكت بثانية الصدى أقوى من نص صوتك، ويهدأ بعدها على مهله
        assert!(rms(&y[96000..110400]) > rms(&x[..48000]) * 0.5);
        assert!(rms(&y[225600..]) < rms(&y[96000..110400]));
        let mut s = Silver::new(48000.0);
        assert!(x.iter().all(|v| s.run(*v, 0.0) == *v));
    }
}
