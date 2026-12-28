// بوابة المايك: الجهاز يفتحها لما يعلى الصوت فوق «الحد» ويقفلها أول ما ينزل، فأطراف الكلام والحروف الواطية تنقطع.
// حنا نسمع معه: أول ما يتكلم نفتحها على الآخر وتبقى مفتوحة لين يسكت فعلاً، وبعدها ترجع للحد.
// ونتعلم ضجة الغرفة (هوا المايك، مكيف) فما تفتحها وهو ساكت. اختيار الشخص ما يتغير، وعند -59 ما فيه عزل أبداً
use std::collections::VecDeque;

/// أنزل مكان في السلايدر: البوابة مطفية
pub const OFF: i8 = -59;

pub struct Room {
    all: VecDeque<f32>, // آخر القراءات، كلام وسكوت
    room: Option<f32>,
    avg: f32, // القوة، مو ديسيبل
    put: f32,
    calc: f32,
    hot: f32,
    top: f32,   // من متى والصوت ما وصل الحد
    still: f32, // من متى وهو ساكت
    long: f32,  // من متى وهي مفتوحة ما قفلت
    open: bool,
}
impl Room {
    /// قراءات الضجة تتراقص حول متوسطها، وأعلاها يوصل قريب من كذا فوقه
    const OVER: f32 = 11.0;
    /// ما نرفع الحد أعلى من كذا مهما كانت الغرفة، عشان بداية الكلام الواطي ما تنقص
    const TOP: f32 = -28.0;
    /// متوسط الصوت فوق الغرفة بكذا = يتكلم
    const TALK: f32 = 7.0;
    /// ولو حد الشخص عالي: يبقى مفتوح لين ينزل صوته تحت حده بكذا، فالكيبورد ما يمسكه مفتوح
    const UNDER: f32 = 14.0;
    const TAU: f32 = 0.2;
    const NEED: f32 = 0.1;
    /// كم يسكت قبل ما تقفل
    const CALM: f32 = 0.5;
    /// ضجة الغرفة من أهدى القراءات: عُشرها الأهدى تحت متوسط الضجة بكذا
    const LOW: f32 = 9.8;
    const KEEP: usize = 500;
    /// كم قراءة تكفي أول مرة
    const FEW: usize = 25;

    pub fn new() -> Room {
        Room { all: VecDeque::new(), room: None, avg: 0.0, put: 0.0, calc: 0.0, hot: 0.0, top: 9.0, still: 0.0, long: 0.0, open: false }
    }
    /// قراءة من مقياس المايك، وحد الشخص. المكتوم والمفصول ما يعطي ضجة نتعلمها
    pub fn hear(&mut self, db: f32, dt: f32, own: i8) {
        if db <= -72.0 {
            (self.avg, self.hot) = (0.0, 0.0);
            self.quiet(dt);
            return;
        }
        self.learn(db, dt);
        let Some(room) = self.room else { return };
        let thr = self.limit(own) as f32;
        let talk = (room + Self::TALK).max(thr - Self::UNDER);
        // الطقة العالية ما تنحسب أكثر من كذا، فطقة وحدة ما تصير كلام
        let p = 10f32.powf(db.min(talk + 6.0) / 10.0);
        self.avg = if self.avg == 0.0 { p } else { self.avg + (p - self.avg) * (1.0 - (-dt / Self::TAU).exp()) };
        self.top = if db >= thr { 0.0 } else { self.top + dt };
        self.hot = if 10.0 * self.avg.log10() > talk { self.hot + dt } else { 0.0 };
        // تفتح بصوت وصل الحد، أو بكلام واطي واضح فوق الغرفة لو الحد هو حد الغرفة
        if self.hot >= Self::NEED && (self.open || self.top < 0.4 || own as f32 <= thr - 1.0) {
            (self.open, self.still) = (true, 0.0);
            self.long += dt;
        } else {
            self.quiet(dt);
        }
    }
    fn quiet(&mut self, dt: f32) {
        self.still += dt;
        if self.still >= Self::CALM {
            (self.open, self.long) = (false, 0.0);
        }
    }
    fn learn(&mut self, db: f32, dt: f32) {
        self.put += dt;
        if self.put >= 0.055 {
            self.put = 0.0;
            self.all.push_back(db);
            if self.all.len() > Self::KEEP {
                self.all.pop_front();
            }
        }
        self.calc += dt;
        if self.all.len() < Self::FEW || (self.calc < 0.5 && self.room.is_some()) {
            return;
        }
        self.calc = 0.0;
        let mut v: Vec<f32> = self.all.iter().copied().collect();
        v.sort_by(f32::total_cmp);
        let r = v[v.len() / 10] + Self::LOW;
        // وهو يتكلم ما نرفعها، تنزل بس. إلا لو دقيقة كاملة ما وقف: هذي مروحة مو كلام
        if self.room.is_none_or(|was| !self.open || r < was || self.long > 60.0) {
            self.room = Some(r);
        }
    }
    /// يتكلم الحين: البوابة لازم تبقى مفتوحة
    pub fn open(&self) -> bool {
        self.open
    }
    /// الحد وهو ساكت: حد الشخص، وما ينزل داخل ضجة الغرفة
    pub fn limit(&self, own: i8) -> i8 {
        self.room.map_or(own, |r| own.max((r + Self::OVER).min(Self::TOP).round() as i8))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::duck::noise as room;

    const DT: f32 = 0.06;
    /// كم من الوقت تكون القراءة فوق الحد
    fn over(r: &mut impl FnMut() -> f32, limit: i8) -> f32 {
        (0..20000).filter(|_| r() > limit as f32).count() as f32 / 20000.0
    }

    /// ساكت: لا الجهاز يفتحها ولا حنا، والحد ثابت فما نشغل الجهاز بأوامر كل شوي
    #[test]
    fn the_room_does_not_open_the_gate() {
        for level in [-60.0, -50.0, -41.0, -40.0] {
            for dt in [0.033, DT] {
                let (mut g, mut r) = (Room::new(), room(level));
                assert_eq!(g.limit(-58), -58);
                (0..400).for_each(|_| g.hear(r(), dt, -58));
                let f = g.limit(-58);
                assert!(over(&mut r, f) < 0.001, "{level}: {f}");
                assert!((f as f32 - (level + 11.0)).abs() <= 2.0, "{level}: {f}");
                let (mut lo, mut hi, mut open) = (f, f, 0);
                for _ in 0..40000 {
                    g.hear(r(), dt, -58);
                    let f = g.limit(-58);
                    (lo, hi, open) = (lo.min(f), hi.max(f), open + g.open() as u32);
                }
                assert!(hi - lo <= 4 && open == 0, "{level}: {lo}..{hi}, open {open}");
            }
        }
    }
    /// حده أعلى من الغرفة: حده هو
    #[test]
    fn a_higher_choice_stays() {
        let (mut g, mut r) = (Room::new(), room(-41.0));
        (0..400).for_each(|_| g.hear(r(), DT, -20));
        assert_eq!(g.limit(-20), -20);
        // كيبورد تحت حده ما يفتحها
        for i in 0..5000 {
            g.hear(if i % 3 == 0 { -24.0 } else { r() }, DT, -20);
            assert!(!g.open());
        }
    }
    /// أول ما يتكلم تفتح، وتبقى مفتوحة بين الكلمات، وتقفل بعد ما يسكت. حتى لو البرنامج اشتغل وهو يتكلم
    #[test]
    fn open_while_talking() {
        for own in [-58, -41, -30, -22] {
            let (mut g, mut r) = (Room::new(), room(-41.0));
            let mut shut = 0;
            for i in 0..6000 {
                let t = i as f32 * DT;
                let (say, word) = ((t * 0.1).fract() < 0.7, (t * 2.3).fract() < 0.55);
                g.hear(if say && word { -18.0 + (r() + 41.0) * 0.5 } else { r() }, DT, own);
                let at = (t * 0.1).fract() * 10.0;
                if t > 20.0 {
                    shut += (say && at > 0.4 && !g.open()) as u32;
                    assert!(at < 8.6 || !g.open(), "{own}: open at {at}");
                    assert!(g.limit(-58) <= -28, "{}", g.limit(-58));
                }
            }
            assert_eq!(shut, 0, "{own}");
        }
    }
    /// مروحة اشتغلت: نتعلمها، وعمره ما يعدي السقف. ولما تطفي يرجع
    #[test]
    fn it_follows_the_room() {
        let mut g = Room::new();
        let (mut a, mut b) = (room(-55.0), room(-33.0));
        (0..600).for_each(|_| g.hear(a(), DT, -58));
        assert!(g.limit(-58) < -41);
        (0..3000).for_each(|_| g.hear(b(), DT, -58));
        assert_eq!((g.limit(-58), g.open()), (-28, false));
        (0..2000).for_each(|_| g.hear(a(), DT, -58));
        assert!(g.limit(-58) < -41);
    }
    #[test]
    fn a_closed_mic_teaches_nothing() {
        let mut g = Room::new();
        (0..500).for_each(|_| g.hear(-72.2, DT, -50));
        assert_eq!((g.limit(-50), g.open()), (-50, false));
    }

    /// كم ينقطع من كلام حقيقي: WXLR_FILES = مجلد فيه i_*.f32 على 48 ألف. قبل = حد ثابت، بعد = معنا
    #[test]
    #[ignore]
    fn real_talk() {
        let d = std::env::var("WXLR_FILES").unwrap();
        for p in std::fs::read_dir(d).unwrap().flatten().map(|e| e.path()) {
            let n = p.file_name().unwrap().to_string_lossy().to_string();
            if !n.starts_with("i_") || n.contains("mix") {
                continue;
            }
            let x: Vec<f32> = std::fs::read(&p).unwrap().chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect();
            // قوة كل ملي ثانية، والعالي منها عند -14 مثل المايك عنده، والغرفة -41
            let ms: Vec<f32> = x.chunks_exact(48).map(|c| c.iter().map(|v| v * v).sum::<f32>() / 48.0).collect();
            let mut s = ms.clone();
            s.sort_by(f32::total_cmp);
            let k = 10f32.powf(-1.4) / s[s.len() * 95 / 100];
            for own in [-58i8, -41, -30] {
                let mut line = format!("{n:28} thr {own}:");
                for held in [false, true] {
                    let (mut g, mut r) = (Room::new(), room(-41.0));
                    let (mut thr, mut gain, mut since) = (own as f32, 0f32, 999);
                    let (mut cut, mut said, mut open, mut late) = (0, 0, 0, 0f32);
                    // 5 ثواني سكوت أول
                    for i in 0..ms.len() + 5000 {
                        let v = if i < 5000 { 0.0 } else { ms[i - 5000] * k };
                        let db = 10.0 * (v + 10f32.powf(r() / 10.0)).log10();
                        if i % 60 == 0 {
                            g.hear(db, 0.06, own);
                            let l = g.limit(own) as f32;
                            thr = if held && g.open() { OFF as f32 } else { l };
                        }
                        since = if db > thr { 0 } else { since + 1 };
                        gain = if since < 200 { (gain + 0.1).min(1.0) } else { (gain - 0.02).max(0.0) };
                        late += (1.0 - (-0.01f32).exp()) * (v - late);
                        if i > 5000 && late > 10f32.powf(-3.6) {
                            said += 1;
                            cut += (gain < 0.5) as usize;
                        }
                        open += (i > 5000 && gain >= 0.5) as usize;
                    }
                    line += &format!("  {} cut {:5.2}% of the talk, open {:4.1}% of the time |", if held { "now" } else { "was" }, cut as f64 * 100.0 / said.max(1) as f64, open as f64 * 100.0 / ms.len() as f64);
                }
                println!("{line}");
            }
        }
    }
}
