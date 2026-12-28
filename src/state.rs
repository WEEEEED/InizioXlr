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
    pub on: bool,
    pub thr: i8,
    pub ratio: u8,
    pub attack: u8,
    pub release: u8,
    pub makeup: i8,
}
impl Default for Comp {
    fn default() -> Self {
        // طافي إلا لو شغّله الشخص بنفسه: يخفض الصوت لما يعلى، وصاحب البرنامج ما يبيه يشتغل لحاله (1.10.4)
        Comp { on: false, thr: 0, ratio: 9, attack: 1, release: 9, makeup: 0 }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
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
}
impl Default for Mic {
    fn default() -> Self {
        Mic { kind: 0, gain: [40, 30, 30], gate: Gate::default(), comp: Comp::default(), eq: [0; 6], freq: [90.0, 160.0, 480.0, 1500.0, 4500.0, 7800.0], deess: 0, bleep: -20, gate_mode: 2, comp_select: 1 }
    }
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
    pub mic_prof: Option<String>, // بروفايل المايك الشغال. None: من قبل ما تجي البروفايلات، وفاضي: ولا واحد
    pub monitor: u8, // اللي تسمعه بالسماعات: 0 مكسة السماعات، 1 الستريم، 2 شات مايك، 4 لاين أوت
    pub source: String,
    pub fx: crate::voice::Fx,
    pub fx_songs: bool, // الأغاني تتغير مع الصوت
    pub solo: crate::solo::Set, // صوتي بس
    pub duck: crate::duck::Set, // الأغنية توطى مع الكلام
    pub deck: crate::deck::Set, // أزرار المكسر تفتح برامج بدل الكتم
    pub sb: Sb,
    pub bright: bool, // كل لون بأقوى إضاءة في الجهاز
    pub full: crate::full::Full, // المكسر الكبير
    pub mon_ok: bool, // مستوى المراقبة تصلّح
    pub prof_ok: bool, // تأكدنا إن عنده بروفايل
    pub smp_ok: bool, // الصغير: مر على 1.9.3 اللي فعّل مربعات السامبل لحاله
    pub smp_own: bool, // الصغير: المربعات اللي فعّلها البرنامج انطفت، والباقي اختيار الشخص
    pub comp_ok: bool, // مر على 1.10.4 اللي طفى الكومبريسر عند الكل
    pub mic_full: bool, // مستوى المايك في ويندوز يبقى على 100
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
            vol: [200, 128, 128, 200, 200, 200, 255, 200, 200, 255, 230],
            route,
            cough: Cough::default(),
            bleep: Btn::default(),
            global: ["ff0000".into(), "000000".into()],
            accent: ["ff0000".into(), "ffffff".into()],
            anim: Anim::default(),
            mic: Mic::default(),
            mic_prof: None,
            mon_ok: false,
            prof_ok: false,
            smp_ok: false,
            smp_own: false,
            comp_ok: false,
            mic_full: true,
            monitor: 0,
            source: String::new(),
            fx: crate::voice::Fx::default(),
            fx_songs: false,
            solo: Default::default(),
            duck: Default::default(),
            deck: Default::default(),
            sb: Sb::default(),
            bright: true,
            full: crate::full::Full::default(),
        }
    }
}

/// يقرأ ملف إعدادات وياخذ منه نسخة احتياطية (.bak). لو الملف خربان يرجع للنسخة بدل ما تضيع إعدادات الشخص،
/// والخربان يبقى بجنبه (.bad). ملف مو موجود يعني بداية جديدة، فما نرجّع شي
pub fn read_kept<T: serde::de::DeserializeOwned>(p: &Path) -> Option<T> {
    let get = |p: &Path| serde_json::from_slice::<T>(&std::fs::read(p).ok()?).ok();
    let bak = p.with_extension("bak");
    if let Some(v) = get(p) {
        let _ = std::fs::copy(p, &bak);
        return Some(v);
    }
    if !p.exists() {
        return None;
    }
    let _ = std::fs::copy(p, p.with_extension("bad"));
    let v = get(&bak)?;
    let _ = std::fs::copy(&bak, p);
    Some(v)
}
/// يكتب الملف كامل بجنبه ثم يبدله، فما يبقى نصه لو انقطع شي
pub fn write_kept(p: &Path, b: &[u8]) {
    let tmp = p.with_extension("tmp");
    if std::fs::write(&tmp, b).is_ok() {
        let _ = std::fs::rename(&tmp, p);
    }
}

/// خانة في الساوند بورد
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Slot {
    pub name: String,
    pub file: String, // اسم الملف داخل مجلد sounds
    pub gain: u8,     // 0..200
    pub a: u32,       // القص: يبدأ من (ملي ثانية)
    pub b: u32,       // القص: يوقف عند (ملي ثانية)، 0 = لآخر الصوت
    pub mode: u8,     // السامبلر: وش يسوي الزر (sb::PLAY_NEXT وما بعدها)
    pub rnd: bool,    // السامبلر: أصوات الزر تشتغل عشوائي بدل الترتيب
    pub more: Vec<Track>, // السامبلر: باقي أصوات نفس الزر
}
impl Default for Slot {
    fn default() -> Self {
        Slot { name: String::new(), file: String::new(), gain: 100, a: 0, b: 0, mode: crate::sb::PLAY_STOP, rnd: false, more: vec![] }
    }
}
/// صوت واحد من أصوات الزر
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Track {
    pub name: String,
    pub file: String,
    pub a: u32,
    pub b: u32,
}
impl Slot {
    /// كل أصوات الخانة بالترتيب: الأول محفوظ في الخانة نفسها، والباقي بعده
    pub fn tracks(&self) -> Vec<Track> {
        if self.file.is_empty() {
            return vec![];
        }
        let first = Track { name: self.name.clone(), file: self.file.clone(), a: self.a, b: self.b };
        std::iter::once(first).chain(self.more.iter().cloned()).collect()
    }
    pub fn set_tracks(&mut self, v: Vec<Track>) {
        let mut v = v.into_iter().filter(|t| !t.file.is_empty());
        let f = v.next().unwrap_or_default();
        (self.name, self.file, self.a, self.b) = (f.name, f.file, f.a, f.b);
        self.more = v.collect();
    }
}
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Sb {
    pub slots: Vec<Slot>,
    pub vol: u8, // 0..100
    pub src: u8, // مصدر التسجيل: 1 كل اللي في الجهاز، 2 صوتك بس
    pub dir: String, // مجلد الأصوات والتسجيلات اللي اختاره الشخص، فاضي = مجلد البرنامج
    pub back: bool,  // يمسك آخر ثواني عشان تنحفظ بزر
    pub back_s: u16, // كم ثانية
}
impl Default for Sb {
    fn default() -> Self {
        Sb { slots: vec![Slot::default(); 5], vol: 80, src: 2, dir: String::new(), back: false, back_s: 30 }
    }
}
/// أزرار السامبلر في المكسر الكبير (3 مجموعات × 4). الخانات نفسها بدون حد
pub const SB_PADS: usize = 12;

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

/// مجلد أصوات السامبلر في GoXLR App
pub fn official_samples() -> PathBuf {
    let set = PathBuf::from(std::env::var("APPDATA").unwrap_or_default()).join("TC-Helicon").join("GoXLR").join("GoXLR.settings");
    let own = std::fs::read_to_string(set).ok().and_then(|s| xml_elems(&s).into_iter().find_map(|(_, a)| a.get("val").filter(|_| a.get("name").is_some_and(|n| n == "samplesPath")).map(PathBuf::from)));
    own.filter(|p| p.is_dir()).unwrap_or_else(|| official_dirs().0.with_file_name("Samples"))
}
/// مكان ملفات GoXLR App
pub fn official_dirs() -> (PathBuf, PathBuf, String, String) {
    let home = std::env::var("USERPROFILE").unwrap_or_default();
    let mut docs = PathBuf::from(&home).join("Documents").join("GoXLR");
    if !docs.is_dir() {
        // المستندات منقولة، مثل اللي على OneDrive
        if let Some(d) = crate::sys::documents() {
            docs = d.join("GoXLR");
        }
    }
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
        self.mic = crate::micprof::read(path, &self.mic)?;
        self.mic_prof = path.file_name().map(|n| crate::micprof::stem(&n.to_string_lossy()).to_string());
        Ok(())
    }

    /// لين 1.8.0 كانت المراقبة تبدأ على صفر، فما يسمع نفسه حتى لو حط المايك على السماعات. ترجع 100% مرة وحدة مثل GoXLR App
    pub fn mend_monitor(&mut self) -> bool {
        let old = !std::mem::replace(&mut self.mon_ok, true);
        if old && self.vol[MICMON] == 0 {
            self.vol[MICMON] = 255;
        }
        old
    }

    /// أول تشغيل: ناخذ نفس إعدادات المكسر اللي كان شغال قبلنا
    pub fn from_prev() -> State {
        let p = crate::prev::find();
        let mut s = State::default();
        if let Some(f) = &p.prof {
            s.take_profile(f);
        }
        if let Some(f) = &p.mic {
            s.take_mic(f);
        }
        s
    }
    /// ما غيّر شي في البرنامج من أول ما ثبته. الأصوات ما تنحسب لأن فيدرات الجهاز تغيرها، ولا سماعه لنفسه
    pub fn untouched(&self) -> bool {
        let same = |s: &State| {
            let f: Vec<_> = s.faders.iter().map(|f| crate::state::Fader { muted: false, all: false, ..f.clone() }).collect();
            let mut r = s.route;
            r[0][0] = false;
            serde_json::json!([f, r, Cough { on: false, all: false, ..s.cough.clone() }, s.bleep, s.global, s.accent, s.anim, s.monitor, s.bright]).to_string()
        };
        same(self) == same(&State::default())
    }
    /// بروفايل المكسر اللي قبلنا فوق إعدادات البرنامج. الكتم المحفوظ فيه قديم، فنبدأ والكل شغال
    pub fn take_profile(&mut self, f: &Path) -> bool {
        let Some(f) = crate::prev::adopt(f, &official_dirs().0) else { return false };
        let (mut s, hear) = (self.clone(), self.route[0][0]);
        if s.import_profile(&f).is_err() {
            return false;
        }
        s.route[0][0] |= hear;
        for x in s.faders.iter_mut() {
            x.muted = false;
            x.all = false;
        }
        s.cough.on = false;
        s.cough.all = false;
        *self = s;
        true
    }
    pub fn take_mic(&mut self, f: &Path) -> bool {
        crate::prev::adopt(f, &crate::micprof::dir()).is_some_and(|f| self.import_mic(&f).is_ok())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slot_tracks() {
        // خانة محفوظة من نسخة قديمة: صوت واحد، والضغطة الثانية توقفه مثل ما كانت
        let mut s: Slot = serde_json::from_str(r#"{"name":"x","file":"x.mp3","gain":80,"a":5,"b":9}"#).unwrap();
        assert_eq!((s.mode, s.rnd, s.tracks().len()), (crate::sb::PLAY_STOP, false, 1));
        let t = |f: &str| Track { file: f.into(), ..Default::default() };
        let mut v = s.tracks();
        v.push(t("y.mp3"));
        s.set_tracks(v);
        assert_eq!((s.file.as_str(), s.a, s.b, s.more.len()), ("x.mp3", 5, 9, 1));
        // انحذف الأول: الثاني ياخذ مكانه وبدون قص اللي قبله
        let mut v = s.tracks();
        v.remove(0);
        s.set_tracks(v);
        assert_eq!((s.file.as_str(), s.name.as_str(), s.a, s.b, s.more.len(), s.gain), ("y.mp3", "", 0, 0, 0, 80));
        s.set_tracks(vec![]);
        assert!(s.file.is_empty() && s.tracks().is_empty());
        // تنحفظ وترجع مثل ما هي
        s.set_tracks(vec![t("1"), t("2"), t("3")]);
        let b: Slot = serde_json::from_slice(&serde_json::to_vec(&s).unwrap()).unwrap();
        assert_eq!(b.tracks(), s.tracks());
    }
    #[test]
    fn damaged_settings_come_back() {
        let d = std::env::temp_dir().join(format!("xlr-kept-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let p = d.join("state.json");
        assert!(read_kept::<State>(&p).is_none());
        let mut s = State::default();
        s.vol[GAME] = 77;
        write_kept(&p, &serde_json::to_vec(&s).unwrap());
        assert_eq!(read_kept::<State>(&p).unwrap().vol[GAME], 77);
        // انقطاع الكهرب يخلي الملف أصفار
        std::fs::write(&p, [0u8; 64]).unwrap();
        assert_eq!(read_kept::<State>(&p).unwrap().vol[GAME], 77);
        assert_eq!(std::fs::read(d.join("state.bad")).unwrap(), [0u8; 64]);
        assert_eq!(read_kept::<State>(&p).unwrap().vol[GAME], 77);
        // مسح الملف بيده يعني يبي يبدأ من جديد
        std::fs::remove_file(&p).unwrap();
        assert!(read_kept::<State>(&p).is_none());
        std::fs::remove_dir_all(&d).unwrap();
    }
}
