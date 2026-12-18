// حالة الجهاز اللي نحفظها + استيراد بروفايلات GoXLR App الرسمية
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

// ترتيب القنوات عند الجهاز
pub const MIC: usize = 0;
pub const LINEIN: usize = 1;
pub const CONSOLE: usize = 2;
pub const SYSTEM: usize = 3;
pub const GAME: usize = 4;
pub const CHAT: usize = 5;
pub const SAMPLE: usize = 6;
pub const MUSIC: usize = 7;
pub const HEADPHONES: usize = 8;
pub const MICMON: usize = 9;
pub const LINEOUT: usize = 10;
pub const CH_KEYS: [&str; 11] = ["mic", "linein", "console", "system", "game", "chat", "sample", "music", "headphones", "micmon", "lineout"];

// المداخل: مايك، شات، موسيقى، لعبة، كونسول، لاين إن، النظام، سامبل
pub const IN_CH: [usize; 8] = [MIC, CHAT, MUSIC, GAME, CONSOLE, LINEIN, SYSTEM, SAMPLE];
pub const IN_ID: [(u8, u8); 8] = [(2, 3), (0x0c, 0x0d), (0x0e, 0x0f), (0x0a, 0x0b), (6, 7), (4, 5), (8, 9), (0x10, 0x11)];
// المخارج: سماعات، ستريم، شات مايك، سامبلر، لاين أوت، ستريم 2
pub const OUT_POS: [(usize, usize); 6] = [(1, 3), (5, 7), (9, 11), (13, 15), (17, 19), (21, 23)];

pub fn input_of(ch: usize) -> Option<usize> {
    IN_CH.iter().position(|&c| c == ch)
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Fader {
    pub ch: usize,
    pub mfn: u8, // 0 الكل، 1 ستريم، 2 شات، 3 سماعات، 4 لاين أوت، 5 ستريم 2، 6 الستريمين
    pub muted: bool,
    pub all: bool,
    pub top: String,
    pub bottom: String,
    pub style: u8, // 0 لونين، 1 تدرج، 2 ميتر، 3 تدرج + ميتر
    pub on: String,
    pub off: String,
    pub offs: u8, // 0 خافت، 1 اللون الثاني، 2 الثاني خافت
}
impl Default for Fader {
    fn default() -> Self {
        Fader { ch: MIC, mfn: 0, muted: false, all: false, top: "00ffff".into(), bottom: "ff0000".into(), style: 2, on: "ff0000".into(), off: "ff00c8".into(), offs: 0 }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Cough {
    pub toggle: bool,
    pub mfn: u8,
    pub on: bool,
    pub all: bool,
    pub con: String,
    pub coff: String,
    pub offs: u8,
}
impl Default for Cough {
    fn default() -> Self {
        Cough { toggle: false, mfn: 0, on: false, all: false, con: "ff0000".into(), coff: "ffffff".into(), offs: 0 }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Btn {
    pub on: String,
    pub off: String,
    pub offs: u8,
}
impl Default for Btn {
    fn default() -> Self {
        Btn { on: "ff0000".into(), off: "ffffff".into(), offs: 0 }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Anim {
    pub mode: u8, // 0 قوس قزح قديم، 1 قوس قزح غامق، 2 قوس قزح فاتح، 3 بسيط، 4 تموج، 5 بدون
    pub m1: u8,
    pub m2: u8,
    pub wf: u8, // 0 لتحت، 1 لفوق، 2 بدون
    pub speed: u8, // سرعة الحركات اللي يسويها البرنامج (10 وفوق)
}
impl Default for Anim {
    fn default() -> Self {
        Anim { mode: 5, m1: 50, m2: 50, wf: 0, speed: 50 }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Gate {
    pub on: bool,
    pub thr: i8,
    pub atten: u8,
    pub attack: u8,
    pub release: u8,
    pub amount: u8,
}
impl Default for Gate {
    fn default() -> Self {
        Gate { on: true, thr: -30, atten: 100, attack: 0, release: 19, amount: 0 }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Comp {
    pub thr: i8,
    pub ratio: u8,
    pub attack: u8,
    pub release: u8,
    pub makeup: i8,
}
impl Default for Comp {
    fn default() -> Self {
        Comp { thr: 0, ratio: 9, attack: 1, release: 9, makeup: 0 }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Mic {
    pub kind: u8, // 0 دايناميك، 1 كوندنسر (48V)، 2 جاك
    pub gain: [u16; 3],
    pub gate: Gate,
    pub comp: Comp,
    pub eq: [i8; 6],
    pub freq: [f32; 6],
    pub deess: u8,
    pub bleep: i8,
    pub gate_mode: u8,
    pub comp_select: u8,
    /// ضبط كل نوع مايك لحاله، عشان يرجع له نفسه لو بدّل ورجع
    pub keep: [Option<Tone>; 3],
}
impl Default for Mic {
    fn default() -> Self {
        Mic { kind: 0, gain: [40, 30, 30], gate: Gate::default(), comp: Comp::default(), eq: [0; 6], freq: [90.0, 160.0, 480.0, 1500.0, 4500.0, 7800.0], deess: 0, bleep: -20, gate_mode: 2, comp_select: 1, keep: [None, None, None] }
    }
}

/// ضبط المايك كله ما عدا نوعه وكسبه
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Tone {
    pub gate: Gate,
    pub comp: Comp,
    pub eq: [i8; 6],
    pub freq: [f32; 6],
    pub deess: u8,
}
impl Default for Tone {
    fn default() -> Self {
        Mic::default().tone()
    }
}
/// الضبط الجاهز لكل نوع مايك: نفس الملفات اللي تجي مع GoXLR App (Dynamic، Condenser، Headset)، والكبير غير الميني
pub fn ready(mini: bool, kind: u8) -> (u16, Tone) {
    let (gain, thr, makeup, deess, eq, freq) = match (mini, kind) {
        (true, 0) => (50, -23, 9, 40, [0, 0, 1, 1, -1, 2], [30.0, 152.0, 496.0, 1500.0, 2600.0, 8200.0]),
        (true, 1) => (35, -23, 9, 25, [0; 6], [30.0, 148.0, 563.0, 1300.0, 3800.0, 12000.0]),
        (true, _) => (25, -18, 8, 40, [-9, 8, -2, -1, -1, 2], [30.0, 124.0, 538.0, 1500.0, 3300.0, 12200.0]),
        (false, 0) => (45, -15, 11, 25, [0, 0, 1, 1, 2, 3], [30.0, 120.0, 500.0, 1000.0, 4400.0, 12000.0]),
        (false, 1) => (30, -15, 11, 40, [0; 6], [30.0, 120.0, 500.0, 1000.0, 4400.0, 12000.0]),
        (false, _) => (20, -15, 11, 40, [-9, 2, -3, -2, 2, 3], [30.0, 120.0, 500.0, 1000.0, 4400.0, 12000.0]),
    };
    let gate = Gate { on: true, thr: -50, atten: 80, attack: 0, release: 9, amount: 15 };
    (gain, Tone { gate, comp: Comp { thr, ratio: 11, attack: 0, release: 9, makeup }, eq, freq, deess })
}
impl Mic {
    pub fn tone(&self) -> Tone {
        Tone { gate: self.gate.clone(), comp: self.comp.clone(), eq: self.eq, freq: self.freq, deess: self.deess }
    }
    fn set_tone(&mut self, t: Tone) {
        self.gate = t.gate;
        self.comp = t.comp;
        self.eq = t.eq;
        self.freq = t.freq;
        self.deess = t.deess;
        self.gate_mode = 2;
        self.comp_select = 1;
    }
    /// ما انضبط منه شي: الكومبريسر والإيكولايزر والصفير كلها على الصفر
    pub fn flat(&self) -> bool {
        self.comp.thr == 0 && self.comp.makeup == 0 && self.deess == 0 && self.eq == [0; 6]
    }
    /// الضبط الجاهز لنوع المايك الحالي. الكسب اللي ضبطه الشخص بنفسه ما نلمسه
    pub fn set_ready(&mut self, mini: bool) {
        let k = self.kind.min(2) as usize;
        let (g, t) = ready(mini, self.kind);
        if self.gain[k] == Mic::default().gain[k] || self.gain[k] == 30 {
            self.gain[k] = g;
        }
        self.set_tone(t);
    }
    /// اختار نوع المايك: ينحفظ ضبط القديم ويرجع ضبط الجديد، وأول مرة ياخذ الجاهز. يرجع true لو تغير الضبط
    pub fn pick(&mut self, kind: u8, mini: bool) -> bool {
        let (old, new) = (self.kind.min(2) as usize, kind.min(2) as usize);
        if old == new && !self.flat() {
            return false;
        }
        if old != new && !self.flat() {
            self.keep[old] = Some(self.tone());
        }
        self.kind = new as u8;
        match self.keep[new].take() {
            Some(t) if old != new => self.set_tone(t),
            _ => self.set_ready(mini),
        }
        true
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Scene {
    pub id: String,
    pub name: String,
    pub vol: Vec<u8>,
    pub route: Vec<[bool; 6]>,
    pub mutes: Vec<(bool, bool)>,
    pub cough: (bool, bool),
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct State {
    pub faders: [Fader; 4],
    pub vol: [u8; 11],
    pub route: [[bool; 6]; 8],
    pub cough: Cough,
    pub bleep: Btn,
    pub global: [String; 2],
    pub accent: [String; 2],
    pub anim: Anim,
    pub mic: Mic,
    pub monitor: u8, // اللي تسمعه بالسماعات: 0 مكسة السماعات، 1 الستريم، 2 شات مايك، 4 لاين أوت
    pub scenes: Vec<Scene>,
    pub source: String,
    pub fx: crate::voice::Fx,
    pub sb: Sb,
    pub bright: bool, // كل لون بأقوى إضاءة في الجهاز
    pub full: crate::full::Full, // المكسر الكبير
}
impl Default for State {
    fn default() -> Self {
        let mk = |ch| Fader { ch, ..Fader::default() };
        let mut route = [[false; 6]; 8];
        // افتراضي معقول: كل شي للسماعات، المايك للستريم والشات
        for (i, r) in route.iter_mut().enumerate() {
            r[0] = i != 0;
            r[1] = i != 1;
            r[4] = i != 0;
            r[5] = r[1];
        }
        route[0][2] = true;
        State {
            faders: [mk(MIC), mk(MUSIC), mk(CHAT), mk(SYSTEM)],
            vol: [200, 128, 128, 200, 200, 200, 255, 200, 200, 0, 230],
            route,
            cough: Cough::default(),
            bleep: Btn::default(),
            global: ["ff0000".into(), "000000".into()],
            accent: ["ff0000".into(), "ffffff".into()],
            anim: Anim::default(),
            mic: Mic::default(),
            monitor: 0,
            scenes: vec![],
            source: String::new(),
            fx: crate::voice::Fx::default(),
            sb: Sb::default(),
            bright: true,
            full: crate::full::Full::default(),
        }
    }
}

/// خانة في الساوند بورد
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Slot {
    pub name: String,
    pub file: String, // اسم الملف داخل مجلد sounds
    pub gain: u8,     // 0..200
}
impl Default for Slot {
    fn default() -> Self {
        Slot { name: String::new(), file: String::new(), gain: 100 }
    }
}
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Sb {
    pub slots: Vec<Slot>,
    pub vol: u8, // 0..100
    pub src: u8, // مصدر التسجيل: 0 السامبلر، 1 الستريم، 2 الشات
    pub routed: bool,
}
impl Default for Sb {
    fn default() -> Self {
        Sb { slots: vec![Slot::default(); 5], vol: 80, src: 0, routed: false }
    }
}
pub const SB_MAX: usize = 12;

// ---------- قراءة ملفات البرنامج الرسمي ----------

/// قراءة بسيطة للـ XML: (اسم العنصر، الخصائص)
pub fn xml_elems(x: &str) -> Vec<(String, HashMap<String, String>)> {
    let mut out = vec![];
    let b = x.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i] != b'<' {
            i += 1;
            continue;
        }
        i += 1;
        if i < b.len() && (b[i] == b'/' || b[i] == b'?' || b[i] == b'!') {
            while i < b.len() && b[i] != b'>' {
                i += 1;
            }
            continue;
        }
        let s = i;
        while i < b.len() && !b[i].is_ascii_whitespace() && b[i] != b'>' && b[i] != b'/' {
            i += 1;
        }
        let name = x[s..i].to_string();
        let mut attrs = HashMap::new();
        loop {
            while i < b.len() && b[i].is_ascii_whitespace() {
                i += 1;
            }
            if i >= b.len() || b[i] == b'>' || b[i] == b'/' {
                break;
            }
            let ks = i;
            while i < b.len() && b[i] != b'=' && !b[i].is_ascii_whitespace() {
                i += 1;
            }
            let k = x[ks..i].to_string();
            while i < b.len() && b[i] != b'"' && b[i] != b'\'' {
                i += 1;
            }
            if i >= b.len() {
                break;
            }
            let q = b[i];
            i += 1;
            let vs = i;
            while i < b.len() && b[i] != q {
                i += 1;
            }
            let v = x[vs..i.min(b.len())].replace("&quot;", "\"").replace("&apos;", "'").replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&");
            i += 1;
            attrs.insert(k, v);
        }
        out.push((name, attrs));
    }
    out
}

/// يطلع ملف من داخل zip (ملف .goxlr)
pub fn zip_file(data: &[u8], want: &str) -> Option<Vec<u8>> {
    let rd16 = |p: usize| data.get(p..p + 2).map(|s| u16::from_le_bytes([s[0], s[1]]) as usize);
    let rd32 = |p: usize| data.get(p..p + 4).map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]) as usize);
    let mut e = data.len().checked_sub(22)?;
    loop {
        if rd32(e)? == 0x06054b50 {
            break;
        }
        e = e.checked_sub(1)?;
    }
    let n = rd16(e + 10)?;
    let mut p = rd32(e + 16)?;
    for _ in 0..n {
        if rd32(p)? != 0x02014b50 {
            return None;
        }
        let (method, csize, nl, el, cl, lho) = (rd16(p + 10)?, rd32(p + 20)?, rd16(p + 28)?, rd16(p + 30)?, rd16(p + 32)?, rd32(p + 42)?);
        let name = String::from_utf8_lossy(data.get(p + 46..p + 46 + nl)?).to_string();
        if name.eq_ignore_ascii_case(want) {
            let d = lho + 30 + rd16(lho + 26)? + rd16(lho + 28)?;
            let raw = data.get(d..d + csize)?;
            return match method {
                0 => Some(raw.to_vec()),
                8 => miniz_oxide::inflate::decompress_to_vec(raw).ok(),
                _ => None,
            };
        }
        p += 46 + nl + el + cl;
    }
    None
}

pub fn hex6(argb: &str) -> Option<String> {
    let s = argb.trim();
    if s.len() == 8 && s.chars().all(|c| c.is_ascii_hexdigit()) {
        if s[..2] == *"00" && s[2..] == *"000000" {
            return Some("000000".into());
        }
        return Some(s[2..].to_ascii_lowercase());
    }
    if s == "0" {
        return Some("000000".into());
    }
    None
}
pub fn offs(v: Option<&String>) -> u8 {
    match v.map(|s| s.to_ascii_uppercase()) {
        Some(s) if s == "COLOUR2" => 1,
        Some(s) if s == "DIMMEDCOLOUR2" || s == "DIMMED_COLOUR2" => 2,
        _ => 0,
    }
}
fn mute_fn(s: &str) -> u8 {
    let s = s.to_ascii_lowercase().replace(' ', "");
    if s.contains("streams") || s.contains("1+2") {
        6
    } else if s.contains("stream2") {
        5
    } else if s.contains("stream") {
        1
    } else if s.contains("chat") {
        2
    } else if s.contains("phone") {
        3
    } else if s.contains("lineout") {
        4
    } else {
        0
    }
}
pub fn num(m: &HashMap<String, String>, k: &str) -> Option<f64> {
    m.get(k).and_then(|v| v.trim().parse::<f64>().ok())
}

/// مكان ملفات GoXLR App
pub fn official_dirs() -> (PathBuf, PathBuf, String, String) {
    let home = std::env::var("USERPROFILE").unwrap_or_default();
    let docs = PathBuf::from(&home).join("Documents").join("GoXLR");
    let mut prof = docs.join("Profiles");
    let mut mic = docs.join("MicProfiles");
    let (mut last, mut last_mic) = (String::new(), String::new());
    let set = PathBuf::from(std::env::var("APPDATA").unwrap_or_default()).join("TC-Helicon").join("GoXLR").join("GoXLR.settings");
    if let Ok(s) = std::fs::read_to_string(set) {
        for (_, a) in xml_elems(&s) {
            let (Some(n), Some(v)) = (a.get("name"), a.get("val")) else { continue };
            match n.as_str() {
                "profilePath" if Path::new(v).exists() => prof = PathBuf::from(v),
                "micProfilesPath" if Path::new(v).exists() => mic = PathBuf::from(v),
                "lastLoadedProfile" => last = v.clone(),
                "LastLoadedMicProfile" => last_mic = v.clone(),
                _ => {}
            }
        }
    }
    (prof, mic, last, last_mic)
}

pub fn list_official() -> (Vec<String>, Vec<String>, String, String) {
    let (p, m, last, last_mic) = official_dirs();
    let ls = |d: &Path, ext: &str| -> Vec<String> {
        let mut v: Vec<String> = std::fs::read_dir(d).map(|r| r.filter_map(|e| e.ok()).map(|e| e.file_name().to_string_lossy().to_string()).filter(|n| n.to_ascii_lowercase().ends_with(ext)).collect()).unwrap_or_default();
        v.sort();
        v
    };
    (ls(&p, ".goxlr"), ls(&m, ".goxlrmicprofile"), last, last_mic)
}

/// محتوى ملف بروفايل GoXLR App
pub fn profile_xml(path: &Path) -> Result<String, String> {
    let data = std::fs::read(path).map_err(|e| e.to_string())?;
    let xml = zip_file(&data, "profile.xml").ok_or("zip")?;
    Ok(String::from_utf8_lossy(&xml).to_string())
}

impl State {
    /// يطبق بروفايل GoXLR App (.goxlr) على الحالة
    pub fn import_profile(&mut self, path: &Path) -> Result<(), String> {
        let xml = profile_xml(path)?;
        let mut faders_seen = 0;
        for (name, a) in xml_elems(&xml) {
            match name.as_str() {
                "mixerTree" => {
                    let lv = |k: &str| num(&a, k).map(|v| v.clamp(0.0, 255.0) as u8);
                    let keys = [("micLevel", MIC), ("lineInLevel", LINEIN), ("consoleLevel", CONSOLE), ("systemLevel", SYSTEM), ("gameLevel", GAME), ("chatLevel", CHAT), ("sampleLevel", SAMPLE), ("musicLevel", MUSIC), ("headphoneLevel", HEADPHONES), ("mic2headphoneSubLevel", MICMON), ("lineOutLevel", LINEOUT)];
                    for (k, ch) in keys {
                        if let Some(v) = lv(k) {
                            self.vol[ch] = v;
                        }
                    }
                    let ins = ["mic", "chat", "music", "game", "console", "lineIn", "system", "sample"];
                    let outs = ["HP", "Stream", "Chat", "Sampler", "LineOut"];
                    for (i, n) in ins.iter().enumerate() {
                        for (o, on) in outs.iter().enumerate() {
                            if let Some(v) = num(&a, &format!("{n}To{on}")) {
                                self.route[i][o] = v > 0.0;
                            }
                        }
                        self.route[i][5] = self.route[i][1];
                    }
                }
                "muteChat" => {
                    let c = &mut self.cough;
                    c.toggle = a.get("coughButtonToggleSetting").is_some_and(|v| v != "0");
                    c.mfn = num(&a, "coughButtonMuteSourceSelection").unwrap_or(0.0).clamp(0.0, 6.0) as u8;
                    c.on = false;
                    c.all = false;
                    if let Some(v) = a.get("muteChatcolour0").and_then(|v| hex6(v)) {
                        c.con = v;
                    }
                    if let Some(v) = a.get("muteChatcolour1").and_then(|v| hex6(v)) {
                        c.coff = v;
                    }
                    c.offs = offs(a.get("muteChatoffStyle"));
                }
                "swear" => {
                    if let Some(v) = a.get("swearcolour0").and_then(|v| hex6(v)) {
                        self.bleep.on = v;
                    }
                    if let Some(v) = a.get("swearcolour1").and_then(|v| hex6(v)) {
                        self.bleep.off = v;
                    }
                    self.bleep.offs = offs(a.get("swearoffStyle"));
                }
                "globalColour" => {
                    if let Some(v) = a.get("globalColourcolour0").and_then(|v| hex6(v)) {
                        self.global[0] = v;
                    }
                    if let Some(v) = a.get("globalColourcolour1").and_then(|v| hex6(v)) {
                        self.global[1] = v;
                    }
                }
                "logoX" => {
                    if let Some(v) = a.get("logoXcolour0").and_then(|v| hex6(v)) {
                        self.accent[0] = v;
                    }
                    if let Some(v) = a.get("logoXcolour1").and_then(|v| hex6(v)) {
                        self.accent[1] = v;
                    }
                }
                "animationTree" => {
                    if let Some(v) = num(&a, "animationMode") {
                        self.anim.mode = (v as u8).min(5);
                    }
                    if let Some(v) = num(&a, "mod1") {
                        self.anim.m1 = v.clamp(0.0, 100.0) as u8;
                    }
                    if let Some(v) = num(&a, "mod2") {
                        self.anim.m2 = v.clamp(0.0, 100.0) as u8;
                    }
                    if let Some(v) = num(&a, "mod3") {
                        self.anim.wf = (v as u8).min(2);
                    }
                }
                n if n.starts_with("FaderMeter") => {
                    let Some(i) = n[10..].parse::<usize>().ok().filter(|i| *i < 4) else { continue };
                    let f = &mut self.faders[i];
                    let map = [MIC, CHAT, MUSIC, GAME, CONSOLE, LINEIN, SYSTEM, SAMPLE, HEADPHONES, LINEOUT];
                    if let Some(li) = num(&a, &format!("{n}listIndex")) {
                        if li >= 0.0 && (li as usize) < map.len() {
                            f.ch = map[li as usize];
                            faders_seen += 1;
                        }
                    }
                    if let Some(v) = a.get(&format!("{n}colour0")).and_then(|v| hex6(v)) {
                        f.top = v;
                    }
                    if let Some(v) = a.get(&format!("{n}colour1")).and_then(|v| hex6(v)) {
                        f.bottom = v;
                    }
                    f.style = match a.get(&format!("{n}Display")).map(|s| s.to_ascii_uppercase()) {
                        Some(s) if s == "GRADIENT" => 1,
                        Some(s) if s == "METER" => 2,
                        Some(s) if s == "GRADIENT_METER" => 3,
                        Some(_) => 0,
                        None => f.style,
                    };
                }
                n if n.starts_with("mute") && n.len() == 5 => {
                    let Some(i) = n[4..].parse::<usize>().ok().filter(|i| (1..=4).contains(i)).map(|i| i - 1) else { continue };
                    let f = &mut self.faders[i];
                    if let Some(v) = a.get(&format!("{n}Function")) {
                        f.mfn = mute_fn(v);
                    }
                    // حالة الكتم المحفوظة قديمة غالباً، فنبدأ مفتوح
                    f.muted = false;
                    f.all = false;
                    if let Some(v) = a.get(&format!("{n}colour0")).and_then(|v| hex6(v)) {
                        f.on = v;
                    }
                    if let Some(v) = a.get(&format!("{n}colour1")).and_then(|v| hex6(v)) {
                        f.off = v;
                    }
                    f.offs = offs(a.get(&format!("{n}offStyle")));
                }
                _ => {}
            }
        }
        if faders_seen == 0 {
            return Err("profile".into());
        }
        self.full.import(&xml, true);
        self.source = path.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        Ok(())
    }

    /// يطبق بروفايل المايك (.goxlrMicProfile)
    pub fn import_mic(&mut self, path: &Path) -> Result<(), String> {
        let xml = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
        let m = &mut self.mic;
        for (name, a) in xml_elems(&xml) {
            match name.as_str() {
                "setupTreeMicProfile" => {
                    if let Some(v) = num(&a, "MIC_TYPE") {
                        m.kind = (v as u8).min(2);
                    }
                    let g = |k: &str| num(&a, k).map(|v| ((v as u64 / 65536) as u16).min(72));
                    if let Some(v) = g("DYNAMIC_MIC_GAIN") {
                        m.gain[0] = v;
                    }
                    if let Some(v) = g("CONDENSER_MIC_GAIN") {
                        m.gain[1] = v;
                    }
                    if let Some(v) = g("TRS_MIC_GAIN") {
                        m.gain[2] = v;
                    }
                }
                "dspTreeMicProfile" => {
                    if let Some(v) = num(&a, "MIC_GATE_THRESOLD") {
                        m.gate.thr = v.clamp(-59.0, 0.0) as i8;
                    }
                    if let Some(v) = num(&a, "MIC_GATE_ATTACK").filter(|v| *v <= 45.0) {
                        m.gate.attack = v as u8;
                    }
                    if let Some(v) = num(&a, "MIC_GATE_RELEASE").filter(|v| *v <= 45.0) {
                        m.gate.release = v as u8;
                    }
                    if let Some(v) = num(&a, "MIC_GATE_ATTEN") {
                        m.gate.atten = v.clamp(0.0, 100.0) as u8;
                    }
                    if let Some(v) = num(&a, "MIC_GATE_MACRO_AMOUNT") {
                        m.gate.amount = v.clamp(0.0, 100.0) as u8;
                    }
                    if let Some(v) = a.get("MIC_GATE_ENABLE") {
                        m.gate.on = v != "0";
                    }
                    if let Some(v) = num(&a, "MIC_COMP_THRESHOLD") {
                        m.comp.thr = v.clamp(-40.0, 0.0) as i8;
                    }
                    if let Some(v) = num(&a, "MIC_COMP_RATIO") {
                        m.comp.ratio = (v as u8).min(14);
                    }
                    if let Some(v) = num(&a, "MIC_COMP_ATTACK") {
                        m.comp.attack = (v as u8).min(19);
                    }
                    if let Some(v) = num(&a, "MIC_COMP_RELEASE") {
                        m.comp.release = (v as u8).min(19);
                    }
                    if let Some(v) = num(&a, "MIC_COMP_MAKEUPGAIN") {
                        m.comp.makeup = v.clamp(-6.0, 24.0) as i8;
                    }
                    if let Some(v) = num(&a, "MIC_DEESS_AMOUNT") {
                        m.deess = v.clamp(0.0, 100.0) as u8;
                    }
                    if let Some(v) = num(&a, "BLEEP_LEVEL") {
                        m.bleep = v.clamp(-36.0, 0.0) as i8;
                    }
                    if let Some(v) = num(&a, "MIC_GATE_MODE") {
                        m.gate_mode = v as u8;
                    }
                    if let Some(v) = num(&a, "MIC_COMP_SELECT") {
                        m.comp_select = v as u8;
                    }
                    // ملفات الكبير القديمة فيها الإيكولايزر الكامل بس
                    if !a.contains_key("MIC_MINI_EQ_90HZ_GAIN") {
                        for (i, b) in ["63HZ", "250HZ", "500HZ", "1KHZ", "4KHZ", "8KHZ"].iter().enumerate() {
                            if let (Some(g), Some(f)) = (num(&a, &format!("MIC_EQ_{b}_GAIN")), num(&a, &format!("MIC_EQ_{b}_F"))) {
                                m.eq[i] = g.clamp(-9.0, 9.0) as i8;
                                m.freq[i] = f.clamp(20.0, 20000.0) as f32;
                            }
                        }
                    }
                    let bands = ["90HZ", "250HZ", "500HZ", "1KHZ", "3KHZ", "8KHZ"];
                    for (i, b) in bands.iter().enumerate() {
                        if let Some(v) = num(&a, &format!("MIC_MINI_EQ_{b}_GAIN")) {
                            m.eq[i] = v.clamp(-9.0, 9.0) as i8;
                        }
                        if let Some(v) = num(&a, &format!("MIC_MINI_EQ_{b}_F")) {
                            m.freq[i] = v.clamp(20.0, 20000.0) as f32;
                        }
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }

    /// أول تشغيل: ناخذ نفس إعدادات GoXLR App الحالية
    pub fn from_official() -> Option<State> {
        let (p, m, last, last_mic) = official_dirs();
        let mut s = State::default();
        let mut ok = false;
        if !last.is_empty() && s.import_profile(&p.join(&last)).is_ok() {
            ok = true;
        }
        if !last_mic.is_empty() {
            let _ = s.import_mic(&m.join(&last_mic));
        }
        ok.then_some(s)
    }
}
