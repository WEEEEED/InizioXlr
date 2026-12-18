//! بروفايلات المايك: نفس ملفات GoXLR App في مجلده، فاللي ينحفظ هنا يطلع هناك والعكس
use crate::state::{num, xml_elems, Mic};
use std::path::{Path, PathBuf};

pub const EXT: &str = ".goxlrMicProfile";
const NEW: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\r\n\r\n<MicProfileTree>\r\n  <dspTreeMicProfile/>\r\n  <setupTreeMicProfile/>\r\n  <micProfileUIMicProfile eqAdvanced=\"1\" compAdvanced=\"1\" gateAdvanced=\"1\" eqFineTuneEnabled=\"1\"/>\r\n</MicProfileTree>\r\n";
pub const BANDS: [&str; 6] = ["90HZ", "250HZ", "500HZ", "1KHZ", "3KHZ", "8KHZ"];
/// أقرب ست نطاقات من إيكولايزر المكسر الكبير
pub const BIG: [&str; 6] = ["63HZ", "250HZ", "500HZ", "1KHZ", "4KHZ", "8KHZ"];

pub fn dir() -> PathBuf {
    #[cfg(debug_assertions)]
    if let Some(d) = std::env::var_os("WXLR_MICS") {
        return d.into();
    }
    crate::state::official_dirs().1
}
/// اسم الملف بدون الامتداد، مكتوب معه أو بدونه
pub fn stem(n: &str) -> &str {
    match n.len().checked_sub(EXT.len()) {
        Some(i) if n.is_char_boundary(i) && n[i..].eq_ignore_ascii_case(EXT) => &n[..i],
        _ => n,
    }
}
pub fn file(d: &Path, name: &str) -> PathBuf {
    d.join(format!("{name}{EXT}"))
}
pub fn list(d: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(d)
        .map(|r| r.filter_map(|e| e.ok()).map(|e| e.file_name().to_string_lossy().to_string()).filter(|n| stem(n).len() < n.len()).map(|n| stem(&n).to_string()).collect())
        .unwrap_or_default();
    v.sort_by_key(|n| n.to_lowercase());
    v
}
/// اسم ينفع لملف، أو None
pub fn clean(n: &str) -> Option<String> {
    let n = n.trim().trim_end_matches('.').trim_end();
    let base = n.split('.').next().unwrap_or("").trim_end().to_ascii_uppercase();
    let dev = matches!(base.as_str(), "CON" | "PRN" | "AUX" | "NUL") || (base.len() == 4 && (base.starts_with("COM") || base.starts_with("LPT")) && base.as_bytes()[3].is_ascii_digit());
    let bad = n.is_empty() || n.chars().count() > 60 || dev || n.chars().any(|c| c.is_control() || "<>:\"/\\|?*".contains(c));
    (!bad).then(|| n.to_string())
}

/// ضبط المايك اللي في الملف. اللي مو مكتوب فيه يصير على الأساسي، إلا البيب يبقى على اللي عندك
pub fn read(p: &Path, cur: &Mic) -> Result<Mic, String> {
    let xml = std::fs::read_to_string(p).map_err(|e| e.to_string())?;
    let mut m = Mic { bleep: cur.bleep, gate_mode: cur.gate_mode, comp_select: cur.comp_select, ..Mic::default() };
    apply(&xml, &mut m).then_some(m).ok_or("not a mic profile".into())
}
/// الضبط التلقائي اللي كان في 1.5.0 لين 1.7.0 يترك هذي الأرقام: بوابة ما تقفل كامل، فينسمع هواء وصوت الغرفة
pub fn auto_made(m: &Mic) -> bool {
    (m.gate.atten, m.gate.attack, m.gate.release, m.gate.amount) == (80, 0, 9, 15)
}
/// يرجع المايك مثل ما كان في GoXLR App (`file`)، والبوابة تقفل كامل
pub fn mend(cur: &Mic, file: Option<Mic>) -> Mic {
    let none = file.is_none();
    let mut m = match file {
        // نوع المايك الشغال الحين هو الصح، وكسبه معه
        Some(f) if f.kind == cur.kind => f,
        Some(f) => Mic { kind: cur.kind, gain: cur.gain, ..f },
        None => Mic { kind: cur.kind, gain: cur.gain, bleep: cur.bleep, ..Mic::default() },
    };
    if none || auto_made(&m) || !m.gate.on {
        m.gate = crate::state::Gate { on: true, thr: -39, atten: 100, attack: 0, release: 19, amount: 34 };
    }
    m
}
/// يحط اللي في الملف على الضبط. false لو الملف مو بروفايل مايك
pub fn apply(xml: &str, m: &mut Mic) -> bool {
    let mut ok = false;
    for (name, a) in xml_elems(xml) {
        match name.as_str() {
            "setupTreeMicProfile" => {
                ok = true;
                if let Some(v) = num(&a, "MIC_TYPE") {
                    m.kind = (v as u8).min(2);
                }
                for (i, k) in ["DYNAMIC_MIC_GAIN", "CONDENSER_MIC_GAIN", "TRS_MIC_GAIN"].iter().enumerate() {
                    if let Some(v) = num(&a, k) {
                        m.gain[i] = ((v as u64 / 65536) as u16).min(72);
                    }
                }
            }
            "dspTreeMicProfile" => {
                ok = true;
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
                if let Some(v) = a.get("MIC_COMP_ENABLE") {
                    m.comp.on = v != "0";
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
                    for (i, b) in BIG.iter().enumerate() {
                        if let (Some(g), Some(f)) = (num(&a, &format!("MIC_EQ_{b}_GAIN")), num(&a, &format!("MIC_EQ_{b}_F"))) {
                            m.eq[i] = g.clamp(-9.0, 9.0) as i8;
                            m.freq[i] = f.clamp(20.0, 20000.0) as f32;
                        }
                    }
                }
                for (i, b) in BANDS.iter().enumerate() {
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
    ok
}

/// يغير خانة في العنصر أو يضيفها، وباقي الملف ما ينلمس
fn set(xml: &mut String, elem: &str, key: &str, val: &str) {
    let Some(s) = xml.find(&format!("<{elem}")) else { return };
    let Some(e) = xml[s..].find('>').map(|i| s + i) else { return };
    let mut from = s;
    while let Some(i) = xml[from..e].find(key).map(|i| from + i) {
        let end = i + key.len();
        if xml.as_bytes()[i - 1].is_ascii_whitespace() && xml[end..e].starts_with("=\"") {
            let v = end + 2;
            if let Some(q) = xml[v..e].find('"') {
                xml.replace_range(v..v + q, val);
                return;
            }
        }
        from = end;
    }
    let at = if xml[..e].ends_with('/') { e - 1 } else { e };
    xml.insert_str(at, &format!(" {key}=\"{val}\""));
}
/// محتوى الملف بعد ما نحط فيه الضبط. `base` هو الملف قبل، أو فاضي لملف جديد. `full` للمكسر الكبير
pub fn render(base: &str, m: &Mic, full: bool) -> String {
    let good = base.contains("<dspTreeMicProfile") && base.contains("<setupTreeMicProfile");
    let mut x = if good { base.to_string() } else { NEW.to_string() };
    let d = "dspTreeMicProfile";
    let has_comp = x.contains("MIC_COMP_ENABLE=");
    let mut put = |k: &str, v: String| set(&mut x, d, k, &v);
    put("MIC_DEESS_AMOUNT", m.deess.to_string());
    // هذي مو من GoXLR App، فما تنكتب إلا لو طفى الكومبريسر
    if has_comp || !m.comp.on {
        put("MIC_COMP_ENABLE", (m.comp.on as u8).to_string());
    }
    put("MIC_COMP_THRESHOLD", m.comp.thr.to_string());
    put("MIC_COMP_RATIO", m.comp.ratio.to_string());
    put("MIC_COMP_ATTACK", m.comp.attack.to_string());
    put("MIC_COMP_RELEASE", m.comp.release.to_string());
    put("MIC_COMP_MAKEUPGAIN", m.comp.makeup.to_string());
    put("MIC_COMP_SELECT", m.comp_select.to_string());
    put("MIC_GATE_MACRO_AMOUNT", m.gate.amount.to_string());
    put("MIC_GATE_THRESOLD", m.gate.thr.to_string());
    put("MIC_GATE_ATTACK", m.gate.attack.to_string());
    put("MIC_GATE_RELEASE", m.gate.release.to_string());
    put("MIC_GATE_ENABLE", (m.gate.on as u8).to_string());
    put("MIC_GATE_ATTEN", m.gate.atten.to_string());
    put("BLEEP_LEVEL", m.bleep.to_string());
    for i in 0..6 {
        put(&format!("MIC_MINI_EQ_{}_GAIN", BANDS[i]), m.eq[i].to_string());
        put(&format!("MIC_MINI_EQ_{}_F", BANDS[i]), m.freq[i].to_string());
        if full || !good {
            put(&format!("MIC_EQ_{}_GAIN", BIG[i]), m.eq[i].to_string());
            put(&format!("MIC_EQ_{}_F", BIG[i]), m.freq[i].to_string());
        }
    }
    let s = "setupTreeMicProfile";
    set(&mut x, s, "MIC_TYPE", &m.kind.to_string());
    for (i, k) in ["DYNAMIC_MIC_GAIN", "CONDENSER_MIC_GAIN", "TRS_MIC_GAIN"].iter().enumerate() {
        set(&mut x, s, k, &(m.gain[i] as u32 * 65536).to_string());
    }
    x
}
/// يكتب الملف مرة وحدة، فما يخرب لو طفى الجهاز في النص
pub fn write(p: &Path, xml: &str) -> std::io::Result<()> {
    if let Some(d) = p.parent() {
        std::fs::create_dir_all(d)?;
    }
    let t = p.with_extension("inizio-tmp");
    std::fs::write(&t, xml)?;
    std::fs::rename(&t, p).inspect_err(|_| {
        let _ = std::fs::remove_file(&t);
    })
}
/// لسلة المحذوفات، عشان يرجع لو انحذف بالغلط
pub fn bin(p: &Path) -> bool {
    use std::os::windows::ffi::OsStrExt;
    use windows::{core::PCWSTR, Win32::UI::Shell::*};
    let w: Vec<u16> = p.as_os_str().encode_wide().chain([0, 0]).collect();
    let mut op = SHFILEOPSTRUCTW { wFunc: FO_DELETE, pFrom: PCWSTR(w.as_ptr()), fFlags: (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_SILENT | FOF_NOERRORUI).0 as u16, ..Default::default() };
    unsafe { SHFileOperationW(&mut op) == 0 && !op.fAnyOperationsAborted.as_bool() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::{Comp, Gate};

    // شكل ملف من GoXLR App: ما فيه ترددات الإيكولايزر
    const OLD: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\r\n\r\n<MicProfileTree>\r\n  <dspTreeMicProfile MIC_EQ_63HZ_GAIN=\"4\" MIC_EQ_63HZ_F=\"63.0\" MIC_DEESS_AMOUNT=\"0\"\r\n                     MIC_GATE_THRESOLD=\"-39\" MIC_GATE_ATTACK=\"0\" MIC_GATE_RELEASE=\"19\"\r\n                     MIC_GATE_ENABLE=\"1\" MIC_GATE_ATTEN=\"100\" MIC_MINI_EQ_90HZ_GAIN=\"0.0\"/>\r\n  <setupTreeMicProfile MIC_TYPE=\"1\" DYNAMIC_MIC_GAIN=\"4718592\" CONDENSER_MIC_GAIN=\"3407872\" TRS_MIC_GAIN=\"1966080\"/>\r\n  <micProfileUIMicProfile eqAdvanced=\"1\"/>\r\n</MicProfileTree>\r\n";

    fn mic() -> Mic {
        Mic { kind: 1, gain: [72, 51, 30], gate: Gate { on: false, thr: -44, atten: 88, attack: 3, release: 21, amount: 12 }, comp: Comp { on: true, thr: -18, ratio: 7, attack: 2, release: 8, makeup: 5 }, eq: [1, -2, 3, -4, 5, -6], freq: [91.0, 161.5, 480.0, 1500.0, 4500.0, 7800.25], deess: 33, bleep: -11, ..Mic::default() }
    }
    #[test]
    fn round_trip() {
        for base in ["", OLD, "junk"] {
            for full in [false, true] {
                let x = render(base, &mic(), full);
                let mut m = Mic::default();
                assert!(apply(&x, &mut m));
                assert_eq!(m, mic());
                assert_eq!(render(&x, &mic(), full), x);
            }
        }
    }
    #[test]
    fn compressor_switch() {
        let off = Mic { comp: Comp { on: false, ..mic().comp }, ..mic() };
        let back = |x: &str| {
            let mut m = Mic::default();
            assert!(apply(x, &mut m));
            m
        };
        // ملف GoXLR App ما فيه المفتاح: شغال، وما نزيده عليه
        assert!(back(OLD).comp.on && !render(OLD, &mic(), false).contains("MIC_COMP_ENABLE"));
        let x = render(OLD, &off, false);
        assert_eq!(back(&x), off);
        assert_eq!(render(&x, &off, false), x);
        assert_eq!(back(&render(&x, &mic(), false)), mic());
    }
    #[test]
    fn keeps_the_rest_of_the_file() {
        let x = render(OLD, &mic(), false);
        assert!(x.contains("MIC_EQ_63HZ_GAIN=\"4\" MIC_EQ_63HZ_F=\"63.0\"") && x.contains("<micProfileUIMicProfile eqAdvanced=\"1\"/>"));
        assert_eq!(x.matches("MIC_GATE_ATTEN=").count(), 1);
        assert!(render(OLD, &mic(), true).contains("MIC_EQ_63HZ_GAIN=\"1\""));
    }
    #[test]
    fn missing_means_default() {
        let d = std::env::temp_dir().join(format!("inizio-mics-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let p = file(&d, "مايكي (2)");
        write(&p, OLD).unwrap();
        // ترددات بروفايل قبله ما تبقى
        let m = read(&p, &mic()).unwrap();
        assert_eq!((m.freq, m.bleep, m.gain, m.gate.thr), (Mic::default().freq, -11, [72, 52, 30], -39));
        write(&file(&d, "bad"), "hello").unwrap();
        assert!(read(&file(&d, "bad"), &mic()).is_err());
        assert_eq!(list(&d), ["bad", "مايكي (2)"]);
        std::fs::remove_dir_all(&d).unwrap();
    }
    #[test]
    fn mends_what_the_auto_broke() {
        let auto = Gate { on: true, thr: -33, atten: 80, attack: 0, release: 9, amount: 15 };
        let bad = Mic { gate: auto.clone(), gain: [72, 60, 30], ..mic() };
        assert!(auto_made(&bad) && !auto_made(&mic()) && !auto_made(&Mic::default()));
        // له ملف بنفس النوع: يرجع مثله بالضبط
        let own = Mic { gate: Gate { on: true, ..mic().gate }, ..mic() };
        assert_eq!(mend(&bad, Some(own.clone())), own);
        // ملفه لنوع ثاني: النوع والكسب يبقون
        let m = mend(&bad, Some(Mic { kind: 0, gain: [40, 30, 30], ..own.clone() }));
        assert_eq!((m.kind, m.gain, m.gate), (1, [72, 60, 30], own.gate));
        // ملف المصنع أو بدون ملف: بوابة تقفل
        for f in [None, Some(Mic { gate: Gate { thr: -50, ..auto }, ..mic() })] {
            let m = mend(&bad, f);
            assert_eq!((m.kind, m.gate.on, m.gate.thr, m.gate.atten), (1, true, -39, 100));
            assert!(!auto_made(&m));
        }
    }
    #[test]
    fn names() {
        for n in ["", "  ", "a/b", "..\\x", "con", "COM1.x", "a\nb", "..."] {
            assert_eq!(clean(n), None, "{n}");
        }
        assert_eq!(clean(" مايك الستريم. "), Some("مايك الستريم".into()));
        assert_eq!((stem("DEFAULT (2).goxlrMicProfile"), stem("Sleep"), stem("مايك.GOXLRMICPROFILE")), ("DEFAULT (2)", "Sleep", "مايك"));
    }
}
