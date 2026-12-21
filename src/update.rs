// التحديثات: البرنامج يسأل عن آخر نسخة أول ما يشتغل وكل ساعتين. لو اشتغل مع ويندوز وهو مخفي يحدّث نفسه بهدوء قبل
// ما يستخدمه أحد، ولو نافذته مفتوحة يطلع له شباك فيه الجديد وزر التحديث. الملف ما يتبدل إلا لو بصمته صحيحة.
use crate::{names, net, Ev, Proxy};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::time::Duration;
use std::{fs, thread};

pub const VER: &str = env!("CARGO_PKG_VERSION");

fn me() -> PathBuf {
    std::env::current_exe().unwrap_or_default()
}

/// النسخة الجديدة لو فيه وحدة: رقمها أعلى، وبصمتها غير بصمة الملف هذا
pub fn look() -> Option<Value> {
    fresh(&net::newest()?)
}
fn fresh(n: &Value) -> Option<Value> {
    let same = || fs::read(me()).is_ok_and(|b| n["sha256"].as_str().is_some_and(|s| s.eq_ignore_ascii_case(&net::sha256(&b))));
    (net::newer(n["version"].as_str()?, VER) && !same()).then(|| shaped(n))
}

/// الجديد من كل نسخة فاتت الشخص، الأحدث أول
fn shaped(n: &Value) -> Value {
    let log: Vec<Value> = n["log"].as_array().into_iter().flatten().filter(|e| e["v"].as_str().is_some_and(|v| net::newer(v, VER))).take(12).cloned().collect();
    json!({ "version": n["version"], "sha256": n["sha256"], "log": log })
}

pub fn watch(px: Proxy) {
    thread::spawn(move || {
        clean(false);
        let mut told = String::new();
        // مع بداية ويندوز النت يتأخر شوي، فأول مرات السؤال قريبة من بعض
        for (i, wait) in [2u64, 15, 45, 120].into_iter().chain(std::iter::repeat(2 * 3600)).enumerate() {
            thread::sleep(Duration::from_secs(wait));
            // هذي النسخة شغالة زين، فالقديمة ما عاد نحتاجها
            if i == 1 {
                clean(true);
            }
            let Some(n) = net::newest() else { continue };
            if let Some(v) = n["version"].as_str().filter(|v| *v != told && net::newer(v, VER)) {
                told = v.into();
                if let Some(n) = fresh(&n) {
                    let _ = px.send_event(Ev::New(n));
                }
            }
        }
    });
}

/// ينزّل النسخة الجديدة ويحطها مكان هذي، والنافذة الرئيسية تشغلها. `quiet`: بدون ما يقول شي
pub fn go(px: Proxy, n: Value, quiet: bool) {
    thread::spawn(move || {
        let say = |v: Value| {
            let _ = px.send_event(Ev::Js(format!("UPD_AT({v})")));
        };
        let mut last = 0;
        let body = net::exe(&n, &mut |a, b| {
            let p = if b > 0 { a * 100 / b } else { 0 };
            if !quiet && p != last {
                last = p;
                say(json!({ "p": p }));
            }
        });
        let r = match body {
            Some(b) => swap(&me(), &b),
            None => Err("net"),
        };
        let _ = px.send_event(Ev::Swapped(r));
    });
}

/// الجديد يدخل مكان القديم بخطوة وحدة من ويندوز نفسه (ReplaceFile)، والقديم ما يتحرك من مكانه إلا والجديد جاهز. قبل
/// كذا كان القديم ينحّى أول، ولو كان برنامج الحماية يفحص الجديد بنفس اللحظة يبقى المكان فاضي ويختفي البرنامج.
fn swap(exe: &Path, body: &[u8]) -> Result<PathBuf, &'static str> {
    let id = std::process::id();
    let (new, old) = (exe.with_extension(format!("new-{id}")), exe.with_extension(format!("old-{id}")));
    if put(&new, body).is_err() || !fs::read(&new).is_ok_and(|b| b == body) {
        let _ = fs::remove_file(&new);
        return Err("write");
    }
    // الفحص يمسك الملف الجديد كم ثانية: ننتظره والقديم مكانه
    for _ in 0..80 {
        let done = replace(exe, &new, &old);
        back(exe, &old);
        if done {
            return Ok(old);
        }
        if !new.exists() {
            break;
        }
        thread::sleep(Duration::from_millis(250));
    }
    let _ = fs::remove_file(&new);
    Err("write")
}

/// ينكتب على القرص فعلاً قبل ما نعتمد عليه، عشان لو انطفى الكمبيوتر ما يطلع فاضي
fn put(to: &Path, body: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let mut f = fs::File::create(to)?;
    f.write_all(body)?;
    f.sync_all()
}

fn replace(exe: &Path, new: &Path, old: &Path) -> bool {
    use windows::core::HSTRING;
    use windows::Win32::Storage::FileSystem::{ReplaceFileW, REPLACE_FILE_FLAGS};
    unsafe { ReplaceFileW(&HSTRING::from(exe), &HSTRING::from(new), &HSTRING::from(old), REPLACE_FILE_FLAGS(0), None, None).is_ok() }
}

/// لو المكان فاضي يرجع القديم له
fn back(exe: &Path, old: &Path) {
    for _ in 0..40 {
        if exe.exists() || !old.exists() || fs::rename(old, exe).is_ok() {
            return;
        }
        thread::sleep(Duration::from_millis(100));
    }
}

/// يشغّل الجديد. لو ما اشتغل، أو طاح أول ما فتح، أو انحذف، يرجع القديم مكانه ويكمّل شغله
pub fn start(old: &Path, hidden: bool) -> bool {
    let exe = me_new(old);
    let mut c = std::process::Command::new(&exe);
    c.arg("--updated");
    if hidden {
        c.arg("--hidden");
    }
    if let Some(d) = exe.parent() {
        c.current_dir(d);
    }
    // الجديد ينتظر هذا يقفل، فلو طلع قبله فهو ما اشتغل
    if let Ok(mut new) = c.spawn() {
        let ok = (0..12).all(|_| {
            thread::sleep(Duration::from_millis(100));
            exe.exists() && matches!(new.try_wait(), Ok(None))
        });
        if ok {
            return true;
        }
        let _ = new.kill();
        let _ = new.wait();
    }
    let _ = fs::remove_file(&exe);
    back(&exe, old);
    false
}

/// اسم الملف الأصلي من اسم القديم اللي تنحّى
fn me_new(old: &Path) -> PathBuf {
    old.with_extension("exe")
}

/// النسخة الجديدة تنتظر القديمة تقفل (القديمة ترتب أمورها مع الجهاز أول)
pub fn wait_old(tag: &str) {
    for _ in 0..400 {
        if !names::up(tag) {
            return;
        }
        thread::sleep(Duration::from_millis(100));
    }
}

/// يشيل اللي باقي من تحديث سابق، ويكتب رقم النسخة في قائمة برامج ويندوز
fn clean(old: bool) {
    let exe = me();
    let (Some(dir), Some(stem)) = (exe.parent(), exe.file_stem().map(|s| s.to_string_lossy().to_lowercase())) else { return };
    for _ in 0..5 {
        let mut left = false;
        for e in fs::read_dir(dir).into_iter().flatten().flatten() {
            let n = e.file_name().to_string_lossy().to_lowercase();
            if ours(&n, &stem) && (old || n.contains(".new-")) {
                left |= fs::remove_file(e.path()).is_err();
            }
        }
        if !left {
            break;
        }
        thread::sleep(Duration::from_secs(1));
    }
    if std::env::var_os("WXLR_DATA").is_some() {
        return;
    }
    use winreg::enums::{HKEY_CURRENT_USER, KEY_READ, KEY_WRITE};
    if let Ok(k) = winreg::RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(format!(r"{}\{}", names::UNINST, names::NAME), KEY_READ | KEY_WRITE) {
        let at: String = k.get_value("InstallLocation").unwrap_or_default();
        if !at.is_empty() && dir.to_string_lossy().eq_ignore_ascii_case(&at) {
            let _ = k.set_value("DisplayVersion", &VER);
        }
    }
}

/// ملف تركه تحديث: «الاسم.old-رقم» أو «الاسم.new-رقم»
fn ours(file: &str, stem: &str) -> bool {
    let Some(r) = file.strip_prefix(stem).and_then(|r| r.strip_prefix(".old-").or_else(|| r.strip_prefix(".new-"))) else { return false };
    !r.is_empty() && r.bytes().all(|b| b.is_ascii_digit())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn swaps_and_cleans() {
        let d = std::env::temp_dir().join(format!("xlr-upd-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        let exe = d.join("App.exe");
        fs::write(&exe, "old").unwrap();
        let old = swap(&exe, b"new").unwrap();
        assert_eq!(fs::read_to_string(&exe).unwrap(), "new");
        assert_eq!(fs::read_to_string(&old).unwrap(), "old");
        assert_eq!(me_new(&old), exe);
        assert!(ours(&old.file_name().unwrap().to_string_lossy().to_lowercase(), "app"));
        for n in ["app.exe", "app.old-", "app.old-x1", "app.json", "other.old-12"] {
            assert!(!ours(n, "app"), "{n}");
        }
        // برنامج الحماية ماسك الجديد: القديم يبقى مكانه طول الوقت، والتحديث يكمل أول ما يفكه
        fs::remove_file(&old).unwrap();
        let (new, seen) = (exe.with_extension(format!("new-{}", std::process::id())), std::sync::atomic::AtomicU32::new(0));
        thread::scope(|t| {
            use std::os::windows::fs::OpenOptionsExt;
            use std::sync::atomic::Ordering::SeqCst;
            t.spawn(|| {
                let hold = loop {
                    // يقرا بس، وما يخلي أحد ينقله
                    if let Ok(f) = fs::OpenOptions::new().read(true).share_mode(1).open(&new) {
                        break f;
                    }
                };
                for _ in 0..100 {
                    assert!(exe.exists() && fs::read_to_string(&exe).unwrap() == "new");
                    seen.fetch_add(1, SeqCst);
                    thread::sleep(Duration::from_millis(10));
                }
                drop(hold);
            });
            assert!(swap(&exe, &vec![b'x'; 1 << 22]).is_ok());
        });
        assert_eq!((seen.into_inner(), fs::metadata(&exe).unwrap().len()), (100, 1 << 22));
        // ما بقى إلا القديم: يرجع مكانه
        fs::remove_file(&exe).unwrap();
        back(&exe, &old);
        assert_eq!(fs::read_to_string(&exe).unwrap(), "new");
        // مجلد ما ينكتب فيه: القديم يبقى مثل ما هو
        assert!(swap(&d.join("none").join("App.exe"), b"new").is_err());
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn only_what_was_missed() {
        let n = json!({ "version": "99.1.0", "sha256": "a", "log": [{ "v": "99.1.0", "ar": ["x"] }, { "v": "99.0.0" }, { "v": VER }, { "v": "1.0.0" }] });
        assert_eq!(shaped(&n)["log"].as_array().unwrap().len(), 2);
        // نفس الجواب اللي وصل يكفي، بدون سؤال ثاني. ونسختنا نفسها ما تنحسب جديدة
        assert_eq!(fresh(&n).unwrap()["version"], "99.1.0");
        assert!(fresh(&json!({ "version": VER, "sha256": "a" })).is_none());
    }
}
