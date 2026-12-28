// «ستريم ديك»: أزرار المكسر الستة (كتم الفيدرات الأربعة، Bleep، كتم المايك) تفتح برنامج أو ملف أو موقع بدل شغلها
use crate::{apps, Ev, Proxy};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Com::*;
use windows::Win32::UI::Input::KeyboardAndMouse::{SendInput, INPUT, INPUT_MOUSE};
use windows::Win32::UI::Shell::Common::ITEMIDLIST;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::{AllowSetForegroundWindow, ASFW_ANY, SW_SHOWNORMAL};

pub const KEYS: usize = 6;
pub const NONE: u8 = 0;
/// برنامج من قائمة ابدأ (v = معرّفه عند ويندوز)
pub const APP: u8 = 1;
/// ملف أو برنامج أو مجلد (v = مساره)
pub const FILE: u8 = 2;
/// موقع (v = رابطه)
pub const SITE: u8 = 3;

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Key {
    pub k: u8,
    pub v: String,
    pub n: String,
}
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Set {
    pub on: bool,
    pub keys: [Key; KEYS],
}
impl Key {
    /// اللي يجي من الواجهة: نوع معروف وفيه شي ينفتح، وإلا الزر فاضي
    pub fn from(m: &Value) -> Key {
        let s = |k: &str, n: usize| m[k].as_str().unwrap_or("").trim().chars().take(n).collect::<String>();
        let (k, mut v, mut n) = (m["k"].as_u64().unwrap_or(0) as u8, s("v", 2000), s("n", 60));
        if k == SITE {
            v = site(&v).unwrap_or_default();
            if n.is_empty() {
                n = host(&v);
            }
        }
        if v.is_empty() || !(APP..=SITE).contains(&k) {
            return Key::default();
        }
        Key { k, v, n }
    }
}
/// رابط الموقع كامل. الناس تكتبه بدون https، وغير المواقع ما نقبله
fn site(v: &str) -> Option<String> {
    let l = v.to_ascii_lowercase();
    let u = if l.starts_with("http://") || l.starts_with("https://") {
        v.to_string()
    } else if v.contains("://") || v.contains('\\') {
        return None;
    } else {
        format!("https://{v}")
    };
    let h = host(&u);
    (!u.contains(char::is_whitespace) && h.contains('.') && !h.starts_with('.') && !h.ends_with('.')).then_some(u)
}
fn host(u: &str) -> String {
    let h = u.split("://").nth(1).unwrap_or("").split(['/', '?', '#']).next().unwrap_or("");
    let h = h.rsplit('@').next().unwrap_or("").split(':').next().unwrap_or("");
    h.strip_prefix("www.").unwrap_or(h).chars().take(60).collect()
}

/// وين يلقاه ويندوز
fn place(k: u8, v: &str) -> HSTRING {
    if k == APP { HSTRING::from(format!("shell:AppsFolder\\{v}")) } else { HSTRING::from(v) }
}
struct Pidl(*mut ITEMIDLIST);
impl Drop for Pidl {
    fn drop(&mut self) {
        unsafe { CoTaskMemFree(Some(self.0 as *const _)) }
    }
}
unsafe fn pidl(p: &HSTRING) -> Option<Pidl> {
    let mut i = std::ptr::null_mut();
    SHParseDisplayName(p, None, &mut i, 0, None).ok()?;
    (!i.is_null()).then_some(Pidl(i))
}

/// يفتحه الحين، في خيط لحاله عشان المكسر ما يوقف
pub fn open(key: Key, px: Proxy) {
    let _ = std::thread::Builder::new().name("deck".into()).spawn(move || {
        if !unsafe { launch(&key) } {
            let _ = px.send_event(Ev::Js("TOAST('dk_gone',1)".into()));
        }
    });
}
unsafe fn launch(key: &Key) -> bool {
    let com = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE).is_ok();
    // زر المكسر مو كيبورد ولا ماوس، فويندوز ما يعطينا حق الواجهة ويفتح البرنامج ورا اللي قدامه.
    // حركة ماوس مقدارها صفر تعطينا الحق، ونعطيه للبرنامج اللي بينفتح
    let nudge = INPUT { r#type: INPUT_MOUSE, ..Default::default() };
    SendInput(&[nudge], std::mem::size_of::<INPUT>() as i32);
    let _ = AllowSetForegroundWindow(ASFW_ANY);
    let at = place(key.k, &key.v);
    let dir = HSTRING::from(std::path::Path::new(&key.v).parent().filter(|_| key.k == FILE).map(|p| p.to_path_buf()).unwrap_or_default().as_os_str());
    let mut x = SHELLEXECUTEINFOW { cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32, fMask: SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI, nShow: SW_SHOWNORMAL.0, ..Default::default() };
    if !dir.is_empty() {
        x.lpDirectory = PCWSTR(dir.as_ptr());
    }
    let mut id = None;
    if key.k == APP {
        id = pidl(&at);
        let Some(i) = &id else {
            if com {
                CoUninitialize();
            }
            return false;
        };
        x.fMask |= SEE_MASK_IDLIST;
        x.lpIDList = i.0 as *mut _;
    } else {
        x.lpFile = PCWSTR(at.as_ptr());
    }
    let ok = ShellExecuteExW(&mut x).is_ok();
    drop(id);
    if com {
        CoUninitialize();
    }
    ok
}

// ---------- قائمة البرامج ----------
/// برامج قائمة ابدأ: الاسم والمعرّف
unsafe fn list() -> Option<Vec<(String, String, IShellItem)>> {
    let f: IShellItem = SHGetKnownFolderItem(&FOLDERID_AppsFolder, KF_FLAG_DONT_VERIFY, None).ok()?;
    let e: IEnumShellItems = f.BindToHandler(None, &BHID_EnumItems).ok()?;
    let mut out = vec![];
    loop {
        let mut a = [None];
        let mut n = 0;
        if e.Next(&mut a, Some(&mut n)).is_err() || n == 0 {
            break;
        }
        let Some(i) = a[0].take() else { break };
        let text = |s| {
            let p = i.GetDisplayName(s).ok()?;
            let t = p.to_string().ok();
            CoTaskMemFree(Some(p.0 as *const _));
            t
        };
        if let (Some(n), Some(v)) = (text(SIGDN_NORMALDISPLAY), text(SIGDN_PARENTRELATIVEPARSING)) {
            if useful(&n, &v) {
                out.push((n, v, i));
            }
        }
    }
    out.sort_by_key(|x| x.0.to_lowercase());
    out.dedup_by(|a, b| a.1 == b.1);
    Some(out)
}
/// قائمة ابدأ فيها بعد روابط مواقع وملفات إزالة، ما أحد يبيها بزر
fn useful(n: &str, v: &str) -> bool {
    let (n, v) = (n.to_lowercase(), v.to_lowercase());
    !(n.is_empty() || v.starts_with("http://") || v.starts_with("https://") || n.contains("uninstall") || n.starts_with("إزالة") || v.ends_with(".chm") || v.ends_with(".txt"))
}
/// يرسل الأسماء على طول، وبعدها الأيقونات شوي شوي
pub fn apps(px: Proxy) {
    let _ = std::thread::Builder::new().name("deck-apps".into()).spawn(move || unsafe {
        let com = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE).is_ok();
        {
            let l = list().unwrap_or_default();
            let names: Vec<_> = l.iter().map(|x| json!([x.0, x.1])).collect();
            let _ = px.send_event(Ev::Js(format!("DKA({})", json!(names))));
            for c in l.chunks(16) {
                let m: Map<String, Value> = c.iter().filter_map(|x| Some((format!("{APP}{}", x.1), json!(picture(&x.2)?)))).collect();
                if px.send_event(Ev::Js(format!("DKI({})", json!(m)))).is_err() {
                    break;
                }
            }
        }
        if com {
            CoUninitialize();
        }
    });
}
/// أيقونات الأزرار اللي فيها شي: [[النوع، الشي]، ...]
pub fn pictures(want: Vec<(u8, String)>, px: Proxy) {
    let _ = std::thread::Builder::new().name("deck-pics".into()).spawn(move || unsafe {
        let com = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE).is_ok();
        let m: Map<String, Value> = want
            .iter()
            .filter(|(k, _)| matches!(*k, APP | FILE))
            .map(|(k, v)| {
                let i = SHCreateItemFromParsingName::<_, _, IShellItem>(&place(*k, v), None).ok();
                (format!("{k}{v}"), i.and_then(|i| picture(&i)).map_or(Value::Bool(false), Value::String))
            })
            .collect();
        let _ = px.send_event(Ev::Js(format!("DKI({})", json!(m))));
        if com {
            CoUninitialize();
        }
    });
}
unsafe fn picture(i: &IShellItem) -> Option<String> {
    let f: IShellItemImageFactory = i.cast().ok()?;
    let h = f.GetImage(SIZE { cx: 64, cy: 64 }, SIIGBF_ICONONLY | SIIGBF_BIGGERSIZEOK).ok()?;
    let mut bm = BITMAP::default();
    GetObjectW(h.into(), std::mem::size_of::<BITMAP>() as i32, Some(&mut bm as *mut _ as _));
    let (w, t) = (bm.bmWidth, bm.bmHeight.abs());
    let mut out = None;
    if w > 0 && t > 0 && w <= 256 && t <= 256 {
        let mut bi = BITMAPINFO::default();
        bi.bmiHeader = BITMAPINFOHEADER { biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -t, biPlanes: 1, biBitCount: 32, ..Default::default() };
        let mut px = vec![0u8; (w * t * 4) as usize];
        let dc = GetDC(None);
        let n = GetDIBits(dc, h, 0, t as u32, Some(px.as_mut_ptr() as _), &mut bi, DIB_RGB_COLORS);
        ReleaseDC(None, dc);
        if n > 0 {
            straight(&mut px);
            out = Some(apps::data_url(w as u32, t as u32, &px));
        }
    }
    let _ = DeleteObject(h.into());
    out
}
/// ويندوز يعطي الألوان مضروبة بالشفافية وبالمقلوب (أزرق أول)
fn straight(px: &mut [u8]) {
    let solid = px.chunks_exact(4).all(|p| p[3] == 0);
    for p in px.chunks_exact_mut(4) {
        if solid {
            p[3] = 255;
        } else if p[3] > 0 && p[3] < 255 {
            for c in 0..3 {
                p[c] = (p[c] as u32 * 255 / p[3] as u32).min(255) as u8;
            }
        }
        p.swap(0, 2);
    }
}

/// تجربة: `--deck` يطبع البرامج، و `--deck <رقم النوع> <الشي>` يفتحه
#[cfg(debug_assertions)]
pub fn selftest(a: &[String]) {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
        if let [k, v, ..] = a {
            let key = Key { k: k.parse().unwrap_or(0), v: v.clone(), n: String::new() };
            println!("picture {}", SHCreateItemFromParsingName::<_, _, IShellItem>(&place(key.k, v), None).ok().and_then(|i| picture(&i)).map_or(0, |s| s.len()));
            println!("opened {}", launch(&key));
            return;
        }
        let t = std::time::Instant::now();
        let l = list().unwrap_or_default();
        println!("{} programs in {:?}", l.len(), t.elapsed());
        for x in &l {
            println!("{} | {} | {}", x.0, x.1, picture(&x.2).map_or(0, |s| s.len()));
        }
        println!("with pictures {:?}", t.elapsed());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sites() {
        assert_eq!(site("youtube.com").as_deref(), Some("https://youtube.com"));
        assert_eq!(site("HTTP://a.b/c?d=1#e").as_deref(), Some("HTTP://a.b/c?d=1#e"));
        assert_eq!(host("https://www.twitch.tv/x"), "twitch.tv");
        assert_eq!(host("https://a@b.com:80/x"), "b.com");
        for bad in ["", "abc", "file:///C:/x.exe", r"C:\Windows\x.exe", "javascript:alert(1)", "a b.com", "https://", "ms-settings://x", ".com"] {
            assert_eq!(site(bad), None, "{bad}");
        }
    }
    #[test]
    fn a_key_from_the_page() {
        let k = |v: Value| Key::from(&v);
        assert_eq!(k(json!({"k": 3, "v": " www.kick.com/x "})), Key { k: SITE, v: "https://www.kick.com/x".into(), n: "kick.com".into() });
        assert_eq!(k(json!({"k": 1, "v": "Microsoft.WindowsCalculator_8wekyb3d8bbwe!App", "n": "Calculator"})).n, "Calculator");
        for bad in [json!({"k": 0, "v": "x"}), json!({"k": 9, "v": "x"}), json!({"k": 2, "v": "  "}), json!({"k": 3, "v": "nothing"}), json!({})] {
            assert_eq!(k(bad), Key::default());
        }
    }
    #[test]
    fn only_programs_in_the_list() {
        assert!(useful("Discord", "com.squirrel.Discord.Discord") && useful("GTA", "steam://rungameid/271590"));
        assert!(!useful("Uninstall X", "x") && !useful("Site", "https://a.b") && !useful("إزالة س", "x") && !useful("Help", "a.chm"));
    }
    #[test]
    fn colours_come_out_straight() {
        let mut p = [10, 20, 30, 0, 50, 0, 100, 128];
        straight(&mut p);
        assert_eq!(p, [30, 20, 10, 0, 199, 0, 99, 128]);
        let mut p = [1, 2, 3, 0];
        straight(&mut p);
        assert_eq!(p, [3, 2, 1, 255]);
    }
}
