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
    let n = net::newest()?;
    let same = || fs::read(me()).is_ok_and(|b| n["sha256"].as_str().is_some_and(|s| s.eq_ignore_ascii_case(&net::sha256(&b))));
    (net::newer(n["version"].as_str()?, VER) && !same()).then(|| shaped(&n))
}

/// الجديد من كل نسخة فاتت الشخص، الأحدث أول
fn shaped(n: &Value) -> Value {
    let log: Vec<Value> = n["log"].as_array().into_iter().flatten().filter(|e| e["v"].as_str().is_some_and(|v| net::newer(v, VER))).take(12).cloned().collect();
    json!({ "version": n["version"], "sha256": n["sha256"], "log": log })
}

pub fn watch(px: Proxy) {
    thread::spawn(move || {
        clean();
        let mut told = String::new();
        // مع بداية ويندوز النت يتأخر شوي، فأول مرات السؤال قريبة من بعض
        for wait in [2u64, 15, 45, 120].into_iter().chain(std::iter::repeat(2 * 3600)) {
            thread::sleep(Duration::from_secs(wait));
            let Some(n) = net::newest() else { continue };
            if let Some(v) = n["version"].as_str().filter(|v| *v != told && net::newer(v, VER)) {
                told = v.into();
                if let Some(n) = look() {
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

/// ويندوز يخلي الملف الشغال يتغير اسمه: القديم ينحّى، والجديد يجي مكانه، ولو ما ضبط يرجع القديم
fn swap(exe: &Path, body: &[u8]) -> Result<PathBuf, &'static str> {
    let id = std::process::id();
    let (new, old) = (exe.with_extension(format!("new-{id}")), exe.with_extension(format!("old-{id}")));
    if fs::write(&new, body).is_err() {
        let _ = fs::remove_file(&new);
        return Err("write");
    }
    if fs::rename(exe, &old).is_err() {
        let _ = fs::remove_file(&new);
        return Err("write");
    }
    for _ in 0..20 {
        if fs::rename(&new, exe).is_ok() {
            return Ok(old);
        }
        thread::sleep(Duration::from_millis(150));
    }
    let _ = fs::rename(&old, exe);
    let _ = fs::remove_file(&new);
    Err("write")
}

/// يشغّل الجديد. لو ما اشتغل يرجع القديم مكانه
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
    if c.spawn().is_ok() {
        return true;
    }
    let _ = fs::remove_file(&exe);
    let _ = fs::rename(old, &exe);
    false
}

/// اسم الملف الأصلي من اسم القديم اللي تنحّى
fn me_new(old: &Path) -> PathBuf {
    old.with_extension("exe")
}

/// النسخة الجديدة تنتظر القديمة تقفل (القديمة ترتب أمورها مع الجهاز أول)
pub fn wait_old(tag: &str) {
    for _ in 0..150 {
        if !names::up(tag) {
            return;
        }
        thread::sleep(Duration::from_millis(100));
    }
}

/// يشيل اللي باقي من تحديث سابق، ويكتب رقم النسخة في قائمة برامج ويندوز
fn clean() {
    let exe = me();
    let (Some(dir), Some(stem)) = (exe.parent(), exe.file_stem().map(|s| s.to_string_lossy().to_lowercase())) else { return };
    for _ in 0..5 {
        let mut left = false;
        for e in fs::read_dir(dir).into_iter().flatten().flatten() {
            let n = e.file_name().to_string_lossy().to_lowercase();
            if ours(&n, &stem) {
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
        // مجلد ما ينكتب فيه: القديم يبقى مثل ما هو
        assert!(swap(&d.join("none").join("App.exe"), b"new").is_err());
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn only_what_was_missed() {
        let n = json!({ "version": "99.1.0", "sha256": "a", "log": [{ "v": "99.1.0", "ar": ["x"] }, { "v": "99.0.0" }, { "v": VER }, { "v": "1.0.0" }] });
        assert_eq!(shaped(&n)["log"].as_array().unwrap().len(), 2);
    }
}
