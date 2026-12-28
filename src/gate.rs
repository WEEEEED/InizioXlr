// بوابة المايك: الجهاز يفتحها لما يعلى الصوت فوق «الحد». لو الحد نازل داخل ضجة الغرفة (هوا المايك، مكيف، مروحة)
// فالضجة نفسها تفتحها ويطلع الهوا. نتعلم ضجة الغرفة والشخص ساكت، ونخلي الحد اللي يوصل للجهاز فوقها دايم.
// اختيار الشخص ما يتغير: لو حده أعلى من الغرفة فهو اللي يمشي، وعند -59 ما فيه عزل أبداً
use crate::duck::Talk;

/// أنزل مكان في السلايدر: البوابة مطفية
pub const OFF: i8 = -59;

pub struct Room {
    talk: Talk,
    still: f32, // من متى وهو ساكت
}
impl Room {
    /// قراءات الضجة تتراقص حول متوسطها، وأعلاها يوصل قريب من كذا فوقه
    const OVER: f32 = 11.0;
    /// ما نرفع الحد أعلى من كذا مهما كانت الغرفة، عشان الكلام الواطي ما ينقص
    const TOP: f32 = -28.0;
    /// كم يسكت قبل ما نغير شي في الجهاز أو نحسب الصوت ضجة
    const CALM: f32 = 0.6;
    /// كم قراءة سكوت تكفي أول مرة
    const FEW: usize = 20;

    pub fn new() -> Room {
        Room { talk: Talk::new(), still: 0.0 }
    }
    /// قراءة من مقياس المايك. المكتوم والمفصول ما يعطي ضجة نتعلمها
    pub fn hear(&mut self, db: f32, dt: f32) {
        if db <= -72.0 {
            return;
        }
        let t = self.talk.hear(db, dt, self.still < Self::CALM);
        self.still = if t { 0.0 } else { self.still + dt };
    }
    pub fn calm(&self) -> bool {
        self.still >= Self::CALM
    }
    /// أقل حد ما تفتحه ضجة الغرفة
    pub fn floor(&self) -> Option<i8> {
        let r = self.talk.room(Self::FEW)?;
        Some((r + Self::OVER).min(Self::TOP).round() as i8)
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

    #[test]
    fn the_room_does_not_open_the_gate() {
        for level in [-60.0, -50.0, -41.0, -40.0] {
            let (mut g, mut r) = (Room::new(), room(level));
            assert_eq!(g.floor(), None);
            (0..100).for_each(|_| g.hear(r(), DT));
            let f = g.floor().unwrap();
            assert!(over(&mut r, f) < 0.001, "{level}: {f}");
            assert!((f as f32 - (level + 11.0)).abs() <= 2.0, "{level}: {f}");
            // يبقى ثابت مع الوقت، فما نشغل الجهاز بأوامر كل شوي
            let (mut lo, mut hi) = (f, f);
            for _ in 0..10000 {
                g.hear(r(), DT);
                let f = g.floor().unwrap();
                (lo, hi) = (lo.min(f), hi.max(f));
            }
            assert!(hi - lo <= 2, "{level}: {lo}..{hi}");
        }
    }
    /// كلامه ما ينحسب ضجة: الحد يبقى مكانه وهو يتكلم، وتحت صوته بكثير
    #[test]
    fn talk_does_not_raise_it() {
        let (mut g, mut r) = (Room::new(), room(-41.0));
        (0..200).for_each(|_| g.hear(r(), DT));
        let f = g.floor().unwrap();
        let mut calm = 0;
        for i in 0..5000 {
            let t = i as f32 * DT;
            let on = (t * 0.25).fract() < 0.6 && (t * 3.7).fract() < 0.62;
            g.hear(if on { -16.0 + r() * 0.1 } else { r() }, DT);
            calm += (on && g.calm()) as u32;
            let n = g.floor().unwrap();
            assert!((n - f).abs() <= 2 && n <= -28, "{t}: {f} -> {n}");
        }
        // ربع ثانية أول كل جملة (كل 4 ثواني) لين نعرف إنه يتكلم، وبعدها ما نلمس الجهاز
        assert!(calm < 75 * 5, "{calm}");
    }
    /// مروحة اشتغلت: نتعلمها، وعمره ما يعدي السقف. ولما تطفي يرجع
    #[test]
    fn it_follows_the_room() {
        let mut g = Room::new();
        let (mut a, mut b) = (room(-55.0), room(-33.0));
        (0..300).for_each(|_| g.hear(a(), DT));
        assert!(g.floor().unwrap() < -41);
        (0..3000).for_each(|_| g.hear(b(), DT));
        assert_eq!(g.floor(), Some(-28));
        (0..2000).for_each(|_| g.hear(a(), DT));
        assert!(g.floor().unwrap() < -41);
    }
    #[test]
    fn a_closed_mic_teaches_nothing() {
        let mut g = Room::new();
        (0..500).for_each(|_| g.hear(-72.2, DT));
        assert_eq!(g.floor(), None);
    }
}
