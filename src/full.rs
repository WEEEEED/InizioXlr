// المكسر الكبير (GoXLR الكامل): كل شي ما هو موجود في الميني
// أزرار المؤثرات والسامبلر، الدواليب الأربعة، والشاشات الصغيرة فوق الفيدرات
use crate::state::{hex6, num, offs, xml_elems, Btn};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

// ترتيب الأزرار عندنا: المؤثرات 1..6، ميقافون، روبوت، هاردتيون، المؤثرات كلها، بنك A B C،
// أزرار السامبلر (فوق يسار، فوق يمين، تحت يسار، تحت يمين)، مسح
pub const EX_N: usize = 18;
pub const X_MEGA: usize = 6;
pub const X_ROBOT: usize = 7;
pub const X_HARD: usize = 8;
pub const X_FX: usize = 9;
pub const X_BANK: usize = 10;
pub const X_PAD: usize = 13;
pub const X_CLEAR: usize = 17;
/// رقم كل زر عند الجهاز
pub const EX_BTN: [u32; EX_N] = [0, 5, 10, 15, 1, 6, 20, 11, 16, 21, 2, 7, 12, 3, 8, 17, 13, 18];
/// مكان لون كل زر في خريطة الألوان القديمة (الجديدة بعدها بـ 48)
pub const EX_POS: [usize; EX_N] = [29, 31, 33, 35, 37, 39, 70, 72, 74, 76, 54, 56, 58, 62, 64, 68, 66, 60];
/// الدواليب: الطبقة، الجندر، الريفيرب، الإيكو (كل دولاب ثلاث ألوان)
pub const DIAL_POS: [usize; 4] = [41, 44, 47, 50];
pub const NEW_SHIFT: usize = 48;

pub const PITCH: usize = 0;
pub const GENDER: usize = 1;
pub const REVERB: usize = 2;
pub const ECHO: usize = 3;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Preset {
    pub name: String,
    pub knob: [i8; 4],
    pub pwide: bool, // الطبقة: واسعة (أوكتافين) أو ضيقة (أوكتاف)
    pub gstyle: u8,  // الجندر: 0 ضيق، 1 وسط، 2 واسع
    pub slap: bool,  // إيكو بالوقت بدل السرعة
    pub mega: bool,
    pub robot: bool,
    pub hard: bool,
    pub src: u8, // مصدر الهاردتيون: 0 الكل، 1 موسيقى، 2 لعبة، 3 لاين إن، 4 النظام
    pub raw: BTreeMap<u32, i32>,
}
impl Default for Preset {
    fn default() -> Self {
        Preset { name: String::new(), knob: [0; 4], pwide: false, gstyle: 0, slap: false, mega: false, robot: false, hard: false, src: 0, raw: BTreeMap::new() }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Full {
    pub ready: bool,
    pub ex: Vec<Btn>,           // لون فاضي = يتبع ألوان الفيدرات
    pub dial: [[String; 3]; 4], // نفس الشي
    pub scr: [String; 4],
    pub fx: Vec<Preset>,
    pub cur: u8,
    pub fx_on: bool,
    pub bank: u8,
    pub pic: [String; 4],  // رسمة كل شاشة (1024 بايت)
    pub pick: [String; 4], // مفتاح الرسمة عشان ما نعيدها
}
impl Default for Full {
    fn default() -> Self {
        Full {
            ready: false,
            ex: vec![Btn { on: String::new(), off: String::new(), offs: 0 }; EX_N],
            dial: Default::default(),
            scr: Default::default(),
            fx: presets(),
            cur: 0,
            fx_on: false,
            bank: 0,
            pic: Default::default(),
            pick: Default::default(),
        }
    }
}

// ---------- المؤثرات ----------
const REVERB_T: &[(&str, u32)] = &[
    ("REVERB_TYPE", 0x2e), ("REVERB_DECAY", 0x2f), ("REVERB_PREDELAY", 0x30), ("REVERB_DIFFUSE", 0x31), ("REVERB_LOCOLOR", 0x32), ("REVERB_HICOLOR", 0x33),
    ("REVERB_HIFACTOR", 0x34), ("REVERB_MODSPEED", 0x35), ("REVERB_MODDEPTH", 0x36), ("REVERB_EARLYLEVEL", 0x37),
];
const MEGA_T: &[(&str, u32)] = &[
    ("MEGAPHONE_STYLE", 0x3a), ("TRANS_DIST_AMT", 0x3c), ("TRANS_HP", 0x3d), ("TRANS_LP", 0x3e), ("TRANS_PREGAIN", 0x3f), ("TRANS_POSTGAIN", 0x40), ("TRANS_DIST_TYPE", 0x41),
    ("TRANS_PRESENCE_GAIN", 0x42), ("TRANS_PRESENCE_FC", 0x43), ("TRANS_PRESENCE_BW", 0x44), ("TRANS_BEATBOX_ENABLE", 0x45), ("TRANS_FILTER_CONTROL", 0x46), ("TRANS_FILTER", 0x47),
    ("TRANS_DRIVE_POT_GAIN_COMP_MID", 0x48), ("TRANS_DRIVE_POT_GAIN_COMP_MAX", 0x49),
];
const ROBOT_T: &[(&str, u32)] = &[
    ("ROBOT_SYNTHOSC_PULSEWIDTH", 0x146), ("ROBOT_SYNTHOSC_WAVEFORM", 0x147), ("ROBOT_VOCODER_GATE_THRESHOLD", 0x157), ("ROBOT_DRY_MIX", 0x14d),
    ("ROBOT_VOCODER_LOW_FREQ", 0x133), ("ROBOT_VOCODER_LOW_GAIN", 0x134), ("ROBOT_VOCODER_LOW_BW", 0x135), ("ROBOT_VOCODER_MID_FREQ", 0x139), ("ROBOT_VOCODER_MID_GAIN", 0x13a),
    ("ROBOT_VOCODER_MID_BW", 0x13b), ("ROBOT_VOCODER_HIGH_FREQ", 0x136), ("ROBOT_VOCODER_HIGH_GAIN", 0x137), ("ROBOT_VOCODER_HIGH_BW", 0x138), ("ROBOT_STYLE", 0x00),
];
const HARD_T: &[(&str, u32)] = &[("HARDTUNE_AMOUNT", 0x5a), ("HARDTUNE_WINDOW", 0x5b), ("HARDTUNE_RATE", 0x5c), ("HARDTUNE_SCALE", 0x5e), ("HARDTUNE_PITCH_AMT", 0x5f)];
const ECHO_T: &[(&str, u32)] = &[
    ("DELAY_SOURCE", 0x1e), ("DELAY_DIV_L", 0x20), ("DELAY_DIV_R", 0x21), ("DELAY_FB_L", 0x24), ("DELAY_FB_R", 0x25), ("DELAY_XFB_L_R", 0x26), ("DELAY_XFB_R_L", 0x27),
    ("DELAY_FB_CONTROL", 0x28), ("DELAY_FILTER_STYLE", 0x2a), ("DELAY_TEMPO", 0x1f), ("DELAY_TIME_L", 0x22), ("DELAY_TIME_R", 0x23),
];
const E_TEMPO: u32 = 0x1f;
const E_TIME: [u32; 2] = [0x22, 0x23];
const K_CHAR: u32 = 0x167;

/// المؤثرات الستة الجاهزة (نفس اللي يجون مع الجهاز)
fn presets() -> Vec<Preset> {
    // (الاسم، الدواليب، واسعة، الجندر، سلاب، ميقا، روبوت، هارد، المصدر، ريفيرب، ميقافون، روبوت، هاردتيون، إيكو، نعومة الطبقة)
    type Row = (&'static str, [i8; 4], bool, u8, bool, bool, bool, bool, u8, [i32; 10], [i32; 15], [i32; 14], [i32; 5], [i32; 12], i32);
    let rows: [Row; 6] = [
        ("Big Verb", [0, 0, 15, 0], false, 0, false, false, false, false, 0, [1, 150, 100, 0, 10, -39, 21, -3, 21, 0], [0, 0, 120, 200, 0, 2, 6, 8, 135, 7, 0, 2, 59, 0, 0],
         [50, 0, -36, -6, 88, -10, 0, 173, 5, 25, 182, 0, 0, 0], [70, 20, 20, 5, 0], [1, 9, 9, 50, 50, 0, 0, 30, 0, 149, 500, 500], 100),
        ("Comms Radio", [0, 0, 0, 0], false, 1, true, true, false, false, 1, [0, 118, 15, 0, -23, -35, 13, 0, 0, -25], [1, 30, 110, 190, 0, 5, 4, 7, 160, 5, 0, 1, 59, 0, 5],
         [50, 1, -36, -6, 88, -10, 0, 173, 5, 25, 182, 0, 0, 1], [53, 20, 99, 5, 0], [0, 18, 18, 50, 50, 0, 0, 50, 0, 120, 110, 110], 75),
        ("HardTune Music", [0, 0, 7, 0], true, 0, false, false, false, true, 1, [9, 115, 15, 0, 21, -17, -22, -3, 8, 0], [3, 50, 50, 238, 0, 2, 1, 0, 168, 8, 0, 1, 100, 1, 25],
         [50, 0, -36, -6, 87, 3, 32, 155, -2, 23, 240, 12, 0, 0], [100, 60, 100, 5, 0], [1, 10, 13, 50, 0, 100, 0, 30, 0, 120, 333, 166], 75),
        ("Kid Robot", [12, 17, 13, 12], true, 2, false, false, true, false, 1, [9, 77, 0, 0, 0, -32, -6, 0, 0, -1], [5, 20, 78, 192, 10, 2, 13, 0, 168, 8, 0, 3, 59, 3, 4],
         [50, 2, -36, -6, 88, -10, 0, 173, 5, 32, 182, 0, 0, 2], [100, 60, 100, 5, 0], [1, 9, 9, 50, 50, 0, 0, 30, 0, 117, 500, 500], 75),
        ("PitchDn Echo", [-12, -10, 0, 21], false, 2, false, false, false, false, 1, [12, 106, 15, 0, 0, 0, 0, 0, 0, 0], [2, 40, 123, 189, 0, 8, 12, 10, 165, 5, 0, 3, 0, 0, 0],
         [50, 2, -36, -6, 88, -10, 0, 173, 5, 25, 182, 0, 0, 2], [100, 60, 100, 5, 0], [1, 13, 13, 50, 50, 0, 0, 30, 0, 120, 166, 166], 75),
        ("Tank", [0, 0, 18, 6], true, 1, true, true, false, false, 0, [9, 3, 100, 43, -27, 26, 16, 21, 8, 0], [5, 0, 78, 192, 10, -4, 13, 0, 168, 8, 0, 3, 59, 3, 4],
         [50, 1, -36, -6, 87, 3, 32, 155, -2, 23, 240, 12, 0, 1], [53, 20, 99, 5, 0], [0, 18, 18, 50, 50, 0, 0, 11, 0, 120, 110, 110], 75),
    ];
    rows.iter()
        .map(|r| {
            let mut raw = BTreeMap::new();
            let mut put = |t: &[(&str, u32)], v: &[i32]| {
                for (i, (_, k)) in t.iter().enumerate() {
                    raw.insert(*k, v[i]);
                }
            };
            put(REVERB_T, &r.9);
            put(MEGA_T, &r.10);
            put(ROBOT_T, &r.11);
            put(HARD_T, &r.12);
            put(ECHO_T, &r.13);
            raw.insert(K_CHAR, r.14);
            Preset { name: r.0.into(), knob: r.1, pwide: r.2, gstyle: r.3, slap: r.4, mega: r.5, robot: r.6, hard: r.7, src: r.8, raw }
        })
        .collect()
}

impl Preset {
    fn amount(k: i8) -> i32 {
        36 * (k.clamp(0, 24) as i32) / 24 - 36
    }
    fn gender(&self) -> i32 {
        let w = [12.0, 25.0, 50.0][self.gstyle.min(2) as usize];
        (w * self.knob[GENDER] as f32 / 24.0).round() as i32
    }
    /// موقع الدولاب على الجهاز (دولاب الطبقة يتغير معناه مع الهاردتيون)
    pub fn dial(&self, i: usize) -> i8 {
        let v = self.knob[i];
        if i != PITCH {
            return v;
        }
        if self.hard {
            (v as f32 / 12.0).round() as i8
        } else if self.pwide {
            v.clamp(-24, 24)
        } else {
            v.clamp(-12, 12) * 2
        }
    }
    /// الدولاب تحرك: نرجع القيمة الجديدة لو تغيرت
    pub fn turned(&self, i: usize, pos: i8) -> Option<i8> {
        let v = match i {
            PITCH if self.hard => pos.clamp(if self.pwide { -2 } else { -1 }, if self.pwide { 2 } else { 1 }) * 12,
            PITCH if self.pwide => pos.clamp(-24, 24),
            PITCH => pos.clamp(-24, 24) / 2,
            GENDER => pos.clamp(-24, 24),
            _ => pos.clamp(0, 24),
        };
        // مع الهاردتيون القيمة المحفوظة ممكن تكون بين درجتين، فنقارن بموقع الدولاب
        (if i == PITCH && self.hard { self.dial(i) != v / 12 } else { v != self.knob[i] }).then_some(v)
    }
    pub fn pitch_mode(&self) -> (u8, u8) {
        match (self.hard, self.pwide) {
            (false, _) => (1, 4),
            (true, false) => (3, 1),
            (true, true) => (3, 2),
        }
    }
    /// أمر الدولاب الواحد
    pub fn knob_key(&self, i: usize) -> (u32, i32) {
        match i {
            PITCH => (0x5d, self.knob[PITCH] as i32),
            GENDER => (0x60, self.gender()),
            REVERB => (0x76, Self::amount(self.knob[REVERB])),
            _ => (0x75, Self::amount(self.knob[ECHO])),
        }
    }
    pub fn enabled(&self, fx_on: bool) -> Vec<(u32, i32)> {
        let on = fx_on as i32;
        vec![(0xd5, on), (0xd6, on), (0x150, on), (0x151, on), (0xd7, (fx_on && self.mega) as i32), (0xd8, (fx_on && self.hard) as i32), (0x14e, (fx_on && self.robot) as i32)]
    }
    /// كل أوامر المؤثر بالترتيب اللي يبيه الجهاز
    pub fn keys(&self, fx_on: bool) -> Vec<(u32, i32)> {
        let mut v = vec![];
        let get = |k: u32| self.raw.get(&k).copied().unwrap_or(0);
        v.push(self.knob_key(REVERB));
        v.extend(REVERB_T.iter().map(|(_, k)| (*k, get(*k))));
        v.push((0x39, 0));
        v.extend(MEGA_T.iter().map(|(_, k)| (*k, get(*k))));
        v.extend(ROBOT_T.iter().map(|(_, k)| (*k, get(*k))));
        v.push((0x59, 0));
        v.extend(HARD_T.iter().map(|(_, k)| (*k, get(*k))));
        v.push(self.knob_key(ECHO));
        for (_, k) in ECHO_T {
            let time = E_TIME.contains(k);
            if (time && !self.slap) || (*k == E_TEMPO && self.slap) {
                continue;
            }
            v.push((*k, get(*k)));
        }
        v.push(self.knob_key(PITCH));
        v.push((K_CHAR, self.raw.get(&K_CHAR).copied().unwrap_or(75)));
        v.push((0x159, if self.pwide { -26 } else { -36 }));
        v.push(self.knob_key(GENDER));
        v.extend(self.enabled(fx_on));
        v
    }
    /// (موقع الهاردتيون، لمدخل معين) -> القيمة اللي تنحط في التوجيه
    pub fn tune_route(&self, input: usize) -> u8 {
        // مداخلنا: 1 شات، 2 موسيقى، 3 لعبة، 4 كونسول، 5 لاين إن، 6 النظام
        let me = match input {
            2 => 1,
            3 => 2,
            5 => 3,
            6 => 4,
            _ => return 0,
        };
        if self.src == 0 {
            0x04
        } else if self.src == me {
            0x10
        } else {
            0
        }
    }
}

// ---------- ألوان المكسر الكبير ----------
/// أول لون مو أسود (عشان ما يطلع زر مطفي لما يكون نص الفيدر أسود)
pub fn lit<'a>(c: &[&'a str]) -> &'a str {
    c.iter().copied().find(|x| !x.is_empty() && *x != "000000").unwrap_or("ffffff")
}
/// أي فيدر يتبعه هذا الزر
pub fn ex_fader(i: usize) -> usize {
    match i {
        0..=5 => i % 4,
        6..=9 => i - 6,
        10..=12 => i - 10,
        13..=16 => i - 13,
        _ => 3,
    }
}

// ---------- القراءة من ملف البرنامج الرسمي ----------
/// أصوات السامبلر في البروفايل: (الخانة، وظيفة الزر، عشوائي، الملفات ومعها بداية ونهاية كل واحد بالمية)
pub type Pad = (usize, u8, bool, Vec<(String, f32, f32)>);
pub fn samples(xml: &str) -> Vec<Pad> {
    let (mut out, mut pad): (Vec<Pad>, Option<usize>) = (vec![], None);
    for (name, a) in xml_elems(xml) {
        let Some(bank) = name.strip_prefix("sampleStack").and_then(|b| ["A", "B", "C"].iter().position(|x| *x == b)) else {
            // المجموعات الثلاث تجي بعد زرها على طول
            pad = ["sampleTopLeft", "sampleTopRight", "sampleBottomLeft", "sampleBottomRight"].iter().position(|n| *n == name);
            continue;
        };
        let Some(p) = pad else { continue };
        let n = num(&a, &format!("{name}stackSize")).unwrap_or(0.0).clamp(0.0, 200.0) as usize;
        let at = |k: String, d: f32| num(&a, &k).map_or(d, |v| v.clamp(0.0, 100.0) as f32);
        let files: Vec<_> = (0..n).filter_map(|i| Some((a.get(&format!("track_{i}")).filter(|f| !f.is_empty())?.clone(), at(format!("track_{i}StartPosition"), 0.0), at(format!("track_{i}EndPosition"), 100.0)))).collect();
        if !files.is_empty() {
            out.push((bank * 4 + p, num(&a, "playbackMode").unwrap_or(0.0).clamp(0.0, 5.0) as u8, num(&a, "playOrder").unwrap_or(0.0) > 0.0, files));
        }
    }
    out
}
fn table(p: &mut Preset, a: &HashMap<String, String>, t: &[(&str, u32)]) {
    for (n, k) in t {
        if let Some(v) = num(a, n) {
            p.raw.insert(*k, v as i32);
        }
    }
}
impl Full {
    pub fn fix(&mut self) {
        self.ex.resize(EX_N, Btn { on: String::new(), off: String::new(), offs: 0 });
        if self.fx.len() != 6 {
            let d = presets();
            let n = self.fx.len().min(6);
            self.fx.truncate(6);
            self.fx.extend(d.into_iter().skip(n));
        }
        self.cur = self.cur.min(5);
        self.bank = self.bank.min(2);
    }
    pub fn preset(&self) -> &Preset {
        &self.fx[self.cur as usize]
    }
    pub fn preset_mut(&mut self) -> &mut Preset {
        &mut self.fx[self.cur as usize]
    }
    /// يرجع كل ألوان الأجزاء الزايدة تتبع الفيدرات
    pub fn follow(&mut self) {
        for b in self.ex.iter_mut() {
            b.on.clear();
            b.off.clear();
        }
        self.dial = Default::default();
        self.scr = Default::default();
    }
    pub fn import(&mut self, xml: &str, colours: bool) {
        self.fix();
        for (name, a) in xml_elems(xml) {
            let preset_of = |tag: &str| name.strip_prefix(tag).and_then(|x| x.strip_prefix("preset")).and_then(|x| x.parse::<usize>().ok()).filter(|x| (1..=6).contains(x)).map(|x| x - 1);
            if let Some(i) = preset_of("reverbEncoder") {
                if let Some(v) = num(&a, "REVERB_KNOB_POSITION") {
                    self.fx[i].knob[REVERB] = v.clamp(0.0, 24.0) as i8;
                }
                table(&mut self.fx[i], &a, REVERB_T);
            } else if let Some(i) = preset_of("echoEncoder") {
                if let Some(v) = num(&a, "DELAY_KNOB_POSITION") {
                    self.fx[i].knob[ECHO] = v.clamp(0.0, 24.0) as i8;
                }
                if let Some(v) = num(&a, "DELAY_STYLE") {
                    self.fx[i].slap = v as i32 == 4;
                }
                table(&mut self.fx[i], &a, ECHO_T);
            } else if let Some(i) = preset_of("pitchEncoder") {
                let p = &mut self.fx[i];
                if let Some(v) = num(&a, "PITCH_STYLE") {
                    p.pwide = v as i32 == 1;
                }
                if let Some(v) = num(&a, "PITCH_KNOB_POSITION") {
                    let m = if p.pwide { 24.0 } else { 12.0 };
                    p.knob[PITCH] = v.clamp(-m, m) as i8;
                }
                p.raw.insert(K_CHAR, num(&a, "PITCH_SHIFT_INST_RATIO").map(|v| v.clamp(0.0, 100.0) as i32).unwrap_or(75));
            } else if let Some(i) = preset_of("genderEncoder") {
                let p = &mut self.fx[i];
                if let Some(v) = num(&a, "GENDER_STYLE") {
                    p.gstyle = (v as u8).min(2);
                }
                if let Some(v) = num(&a, "GENDER_KNOB_POSITION") {
                    p.knob[GENDER] = v.clamp(-24.0, 24.0) as i8;
                }
            } else if let Some(i) = preset_of("megaphoneEffect") {
                self.fx[i].mega = a.get("megaphoneEffectstate").is_some_and(|v| v == "1");
                table(&mut self.fx[i], &a, MEGA_T);
            } else if let Some(i) = preset_of("robotEffect") {
                self.fx[i].robot = a.get("robotEffectstate").is_some_and(|v| v == "1");
                table(&mut self.fx[i], &a, ROBOT_T);
            } else if let Some(i) = preset_of("hardtuneEffect") {
                self.fx[i].hard = a.get("hardtuneEffectstate").is_some_and(|v| v == "1");
                self.fx[i].src = match a.get("HARDTUNE_SOURCE").map(|s| s.to_ascii_uppercase()).as_deref() {
                    Some("MUSIC") => 1,
                    Some("GAME") => 2,
                    Some("LINEIN") => 3,
                    Some("SYSTEM") => 4,
                    _ => 0,
                };
                table(&mut self.fx[i], &a, HARD_T);
            } else if name == "selectedContext" {
                if let Some(n) = a.get("selectedEffectBank").and_then(|v| v.strip_prefix("effects")).and_then(|v| v.parse::<u8>().ok()) {
                    self.cur = n.clamp(1, 6) - 1;
                }
            } else if let Some(i) = name.strip_prefix("effects").and_then(|x| x.parse::<usize>().ok()).filter(|x| (1..=6).contains(x)) {
                if let Some(n) = a.get(&format!("effects{i}Name")).map(|s| s.trim()).filter(|s| !s.is_empty()) {
                    self.fx[i - 1].name = n.chars().take(32).collect();
                }
            }
            if !colours {
                continue;
            }
            let col = |k: usize| a.get(&format!("{name}colour{k}")).and_then(|v| hex6(v));
            let ex = match name.as_str() {
                "effects1" | "effects2" | "effects3" | "effects4" | "effects5" | "effects6" => name[7..].parse::<usize>().ok().map(|x| x - 1),
                "megaphoneEffect" => Some(X_MEGA),
                "robotEffect" => Some(X_ROBOT),
                "hardtuneEffect" => Some(X_HARD),
                "fxClear" => Some(X_FX),
                "sampleBankA" => Some(X_BANK),
                "sampleBankB" => Some(X_BANK + 1),
                "sampleBankC" => Some(X_BANK + 2),
                "sampleTopLeft" => Some(X_PAD),
                "sampleTopRight" => Some(X_PAD + 1),
                "sampleBottomLeft" => Some(X_PAD + 2),
                "sampleBottomRight" => Some(X_PAD + 3),
                "sampleClear" => Some(X_CLEAR),
                _ => None,
            };
            if let Some(i) = ex {
                if let Some(c) = col(0) {
                    self.ex[i].on = c;
                }
                if let Some(c) = col(1) {
                    self.ex[i].off = c;
                }
                self.ex[i].offs = offs(a.get(&format!("{name}offStyle")));
                continue;
            }
            let dial = match name.as_str() {
                "pitchEncoder" => Some(PITCH),
                "genderEncoder" => Some(GENDER),
                "reverbEncoder" => Some(REVERB),
                "echoEncoder" => Some(ECHO),
                _ => None,
            };
            if let Some(d) = dial {
                for k in 0..3 {
                    if let Some(c) = col(k) {
                        self.dial[d][k] = c;
                    }
                }
                continue;
            }
            if let Some(i) = name.strip_prefix("scribble").and_then(|x| x.parse::<usize>().ok()).filter(|x| (1..=4).contains(x)) {
                if let Some(c) = col(0) {
                    self.scr[i - 1] = c;
                }
            }
        }
        self.ready = true;
    }
}

/// مكان ترددات الإيكولايزر العشرة في الكبير: (مفتاح التردد، مفتاح القوة، التردد)
const EQ10: [(u32, u32, f32); 10] = [
    (0x126, 0x127, 31.5), (0x0f8, 0x0f9, 63.0), (0x113, 0x114, 125.0), (0x129, 0x12a, 250.0), (0x116, 0x117, 500.0),
    (0x11d, 0x11e, 1000.0), (0x12c, 0x12d, 2000.0), (0x120, 0x121, 4000.0), (0x109, 0x10a, 8000.0), (0x12f, 0x130, 16000.0),
];
/// الكبير عنده عشر ترددات بدل ست، فنحسبها من نفس الخط المرسوم في صفحة المايك
pub fn eq_keys(freq: &[f32; 6], gain: &[i8; 6]) -> Vec<(u32, i32)> {
    let mut v = vec![];
    for (kf, kg, f) in EQ10 {
        let db: f32 = (0..6)
            .map(|i| {
                let o = (f / freq[i].max(1.0)).log2();
                gain[i] as f32 * (-(o * o) / (2.0 * 0.55 * 0.55)).exp()
            })
            .sum();
        v.push((kf, (24.0 * (f / 20.0).log2()).round() as i32));
        v.push((kg, db.round().clamp(-9.0, 9.0) as i32));
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::zip_file;

    #[test]
    fn same_as_the_file() {
        // مؤثراتنا الجاهزة لازم تطابق ملف الجهاز الافتراضي لو موجود عندنا
        let Ok(p) = std::env::var("WXLR_REF_PROFILE") else { return };
        let x = zip_file(&std::fs::read(p).unwrap(), "profile.xml").unwrap();
        let mut f = Full::default();
        f.import(&String::from_utf8_lossy(&x), true);
        for (a, b) in f.fx.iter().zip(presets()) {
            assert_eq!(*a, b);
            assert_eq!(a.keys(true), b.keys(true));
        }
        assert_eq!(f.ex[0].on, "00ffff");
        assert_eq!(f.dial[REVERB], ["000000", "00ffff", "00ffff"]);
        assert_eq!(f.scr[3], "00ffff");
    }
    #[test]
    fn official_samples() {
        let x = r#"<root><sampleTopLeft sampleTopLeftstate="Stopped"><sampleStackA track_0="a b.wav" track_1="c.mp3" sampleStackAstackSize="2" track_0NormalizedGain="1" track_0StartPosition="12.5" track_0EndPosition="100" track_1NormalizedGain="1" track_1StartPosition="0" track_1EndPosition="50" playbackMode="5" playOrder="1"/><sampleStackB/><sampleStackC sampleStackCstackSize="0"/></sampleTopLeft>
            <sampleClear/><sampleBottomRight><sampleStackA sampleStackAstackSize="0"/><sampleStackB track_0="d.wav" sampleStackBstackSize="1"/></sampleBottomRight></root>"#;
        assert_eq!(samples(x), vec![(0, 5, true, vec![("a b.wav".into(), 12.5, 100.0), ("c.mp3".into(), 0.0, 50.0)]), (7, 0, false, vec![("d.wav".into(), 0.0, 100.0)])]);
        assert!(samples("<root><sampleStackA track_0=\"x\" sampleStackAstackSize=\"1\"/></root>").is_empty());
    }
    #[test]
    fn dials() {
        let mut p = presets().remove(0);
        assert_eq!(p.turned(PITCH, 10), Some(5));
        p.knob[PITCH] = 5;
        assert_eq!(p.dial(PITCH), 10);
        assert_eq!(p.turned(PITCH, 11), None);
        p.hard = true;
        assert_eq!(p.dial(PITCH), 0);
        assert_eq!(p.turned(PITCH, 0), None);
        assert_eq!(p.turned(PITCH, 1), Some(12));
        assert_eq!(p.knob_key(REVERB), (0x76, -14));
    }
}
