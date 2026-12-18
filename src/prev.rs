//! المكسر اللي كان الشخص يستخدمه قبلنا، وبروفايلاته: GoXLR App أو GoXLR Utility. ملفاتهم بنفس الشكل
use crate::micprof;
use crate::state::official_dirs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

#[derive(Default, Debug, PartialEq)]
pub struct Prev {
    pub prof: Option<PathBuf>,
    pub mic: Option<PathBuf>,
}

fn when(p: &Path) -> SystemTime {
    p.metadata().and_then(|m| m.modified()).unwrap_or(SystemTime::UNIX_EPOCH)
}
/// الملفات اللي تجي جاهزة مع GoXLR App، مو من ضبط الشخص
fn stock(stem: &str) -> bool {
    stem == "Sleep" || stem == "Default" || stem.starts_with("Default - ") || stem.starts_with("GoXLR - ") || stem.starts_with("GoXLR mini - ")
}
/// الملف اللي كان شغال. لو ما انعرف: آخر واحد عدله الشخص بنفسه
fn pick(d: &Path, last: &str, ext: &str) -> Option<PathBuf> {
    if !last.is_empty() {
        for n in [last.to_string(), format!("{last}{ext}")] {
            let p = d.join(n);
            if p.is_file() {
                return Some(p);
            }
        }
    }
    let end = ext.to_ascii_lowercase();
    std::fs::read_dir(d)
        .ok()?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().to_ascii_lowercase().ends_with(&end)) && !stock(&p.file_stem().unwrap_or_default().to_string_lossy()))
        .max_by_key(|p| when(p))
}

fn app(roaming: &Path) -> (SystemTime, Prev) {
    let (p, m, last, last_mic) = official_dirs();
    let mut prof = pick(&p, &last, ".goxlr");
    if prof.is_none() {
        prof = Some(p.join("Default.goxlr")).filter(|x| x.is_file());
    }
    (when(&roaming.join("TC-Helicon").join("GoXLR").join("GoXLR.settings")), Prev { prof, mic: pick(&m, &last_mic, micprof::EXT) })
}
fn utility(roaming: &Path) -> (SystemTime, Prev) {
    let home = roaming.join("GoXLR-on-Linux").join("GoXLR-Utility");
    let f = home.join("config").join("settings.json");
    let Some(v) = std::fs::read(&f).ok().and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok()) else { return (SystemTime::UNIX_EPOCH, Prev::default()) };
    let dir = |k: &str, d: &str| v[k].as_str().map(PathBuf::from).unwrap_or_else(|| home.join("data").join(d));
    let (p, m) = (dir("profile_directory", "profiles"), dir("mic_profile_directory", "mic-profiles"));
    // اللي عنده أكثر من جهاز: أول واحد له ملف
    let dev: Vec<&serde_json::Value> = v["devices"].as_object().map(|o| o.values().collect()).unwrap_or_default();
    let of = |d: &Path, k: &str, ext: &str| {
        dev.iter().filter_map(|x| x[k].as_str()).map(|n| d.join(format!("{n}{ext}"))).find(|x| x.is_file()).or_else(|| pick(d, "", ext))
    };
    (when(&f), Prev { prof: of(&p, "profile", ".goxlr"), mic: of(&m, "mic_profile", micprof::EXT) })
}
/// الأحدث استخداما أول، واللي ناقص منه يكمله الثاني
fn join(mut l: Vec<(SystemTime, Prev)>) -> Prev {
    l.sort_by_key(|x| std::cmp::Reverse(x.0));
    l.into_iter().fold(Prev::default(), |a, (_, b)| Prev { prof: a.prof.or(b.prof), mic: a.mic.or(b.mic) })
}
pub fn find() -> Prev {
    let r = PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default());
    join(vec![app(&r), utility(&r)])
}
/// يحط الملف في مجلد GoXLR App عشان يطلع في القائمة. اللي بنفس الاسم وغير محتواه ما ينلمس
pub fn adopt(f: &Path, d: &Path) -> Option<PathBuf> {
    if f.parent() == Some(d) {
        return Some(f.into());
    }
    let (stem, ext) = (f.file_stem()?.to_string_lossy().to_string(), f.extension()?.to_string_lossy().to_string());
    let data = std::fs::read(f).ok()?;
    let _ = std::fs::create_dir_all(d);
    for i in 1..100 {
        let p = d.join(if i == 1 { format!("{stem}.{ext}") } else { format!("{stem} ({i}).{ext}") });
        match std::fs::read(&p) {
            Ok(x) if x == data => return Some(p),
            Ok(_) => continue,
            Err(_) => return std::fs::write(&p, &data).ok().map(|_| p),
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn put(p: &Path, s: &str, ago: u64) {
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, s).unwrap();
        std::fs::File::options().write(true).open(p).unwrap().set_modified(SystemTime::now() - Duration::from_secs(ago)).unwrap();
    }
    #[test]
    fn finds_what_was_used() {
        let r = std::env::temp_dir().join(format!("inizio-prev-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&r);
        // GoXLR Utility: الاسم بدون امتداد، ومجلداته المعتادة
        let h = r.join("GoXLR-on-Linux").join("GoXLR-Utility");
        put(&h.join("config/settings.json"), r#"{"profile_directory":null,"devices":{"S1":{"profile":"Gone","mic_profile":"My mic"},"S2":{"profile":"Stream","mic_profile":""}}}"#, 0);
        put(&h.join("data/profiles/Stream.goxlr"), "a", 0);
        put(&h.join("data/mic-profiles/My mic.goxlrMicProfile"), "m", 0);
        let u = utility(&r);
        assert_eq!(u.1.prof, Some(h.join("data").join("profiles").join("Stream.goxlr")));
        assert_eq!(u.1.mic, Some(h.join("data").join("mic-profiles").join("My mic.goxlrMicProfile")));
        assert_eq!(utility(&r.join("none")).1, Prev::default());
        // ما انعرف الأخير: آخر ملف عدله الشخص، والجاهزة ما تنحسب
        let d = r.join("d");
        for (n, t) in [("Sleep", 0), ("GoXLR mini - Headset", 1), ("Old", 90), ("Mine", 50)] {
            put(&d.join(format!("{n}.goxlrMicProfile")), n, t);
        }
        assert_eq!(pick(&d, "", micprof::EXT), Some(d.join("Mine.goxlrMicProfile")));
        assert_eq!(pick(&d, "Gone", micprof::EXT), Some(d.join("Mine.goxlrMicProfile")));
        assert_eq!(pick(&d, "Old.goxlrMicProfile", micprof::EXT), Some(d.join("Old.goxlrMicProfile")));
        assert_eq!(pick(&d, "GoXLR mini - Headset", micprof::EXT), Some(d.join("GoXLR mini - Headset.goxlrMicProfile")));
        assert_eq!(pick(&d, "", ".goxlr"), None);
        // النسخ ما يكتب فوق ملف غيره
        let f = h.join("data/mic-profiles/My mic.goxlrMicProfile");
        assert_eq!(adopt(&f, &d), Some(d.join("My mic.goxlrMicProfile")));
        assert_eq!(adopt(&f, &d), Some(d.join("My mic.goxlrMicProfile")));
        put(&d.join("My mic.goxlrMicProfile"), "other", 0);
        assert_eq!(adopt(&f, &d), Some(d.join("My mic (2).goxlrMicProfile")));
        assert_eq!(std::fs::read_to_string(d.join("My mic.goxlrMicProfile")).unwrap(), "other");
        std::fs::remove_dir_all(&r).unwrap();
    }
    #[test]
    fn newest_first() {
        let t = SystemTime::now();
        let p = |a: &str, b: Option<&str>| Prev { prof: Some(a.into()), mic: b.map(Into::into) };
        assert_eq!(join(vec![(t - Duration::from_secs(9), p("old", Some("oldmic"))), (t, p("new", None))]), p("new", Some("oldmic")));
    }
}
