// البرامج على القنوات: أي برنامج صوته على أي قناة، ونقله من قناة لقناة بالسحب.
// النقل هو نفس إعداد ويندوز «مخرج الصوت لكل برنامج»، فيبقى حتى بعد ما يتقفل البرنامج.
use crate::{voice, Ev, Proxy};
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, HashSet};
use std::ffi::c_void;
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Media::Audio::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Threading::*;
use windows::Win32::System::WinRT::RoGetActivationFactory;
use windows::Win32::UI::Shell::SHDefExtractIconW;
use windows::Win32::UI::WindowsAndMessaging::{DestroyIcon, GetIconInfo, HICON, ICONINFO};

/// قنوات الكمبيوتر بنفس ترتيب الميكسر. المايك مو منها: هو مصدر مو مخرج
const CHANNELS: [(u8, &str); 5] = [(crate::state::CHAT as u8, "Chat"), (crate::state::MUSIC as u8, "Music"), (crate::state::GAME as u8, "Game"), (crate::state::SYSTEM as u8, "System"), (crate::state::SAMPLE as u8, "Sample")];

pub enum Cmd {
    /// صفحة الميكسر مفتوحة
    On(bool),
    /// النافذة باينة
    Seen(bool),
    Move(usize, u8),
}

pub fn start(px: Proxy) -> Sender<Cmd> {
    let (tx, rx) = channel();
    let _ = std::thread::Builder::new().name("apps".into()).spawn(move || unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        if let Ok(en) = CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL) {
            run(&en, rx, &px);
        }
    });
    tx
}

#[derive(Default)]
struct App {
    pids: Vec<u32>,
    act: Vec<u8>,
    idle: Vec<u8>,
}

struct Moved {
    id: usize,
    ch: u8,
    at: Instant,
}
/// الصوت ياخذ لحظة لين ينتقل، فنعرضه بمكانه الجديد على طول
const HOP: Duration = Duration::from_millis(1500);
/// بعدها لو باقي صوته بالقناة القديمة فهو ماسكها من إعداداته
const STUCK: Duration = Duration::from_millis(4000);

/// وين نعرض البرنامج: وين صوته طالع الحين، وإلا وين بيطلع
fn place(a: &App, want: Option<u8>, def: Option<u8>) -> Vec<u8> {
    if !a.act.is_empty() {
        return a.act.clone();
    }
    want.or(def.filter(|d| a.idle.contains(d))).or(a.idle.first().copied()).into_iter().collect()
}

unsafe fn run(en: &IMMDeviceEnumerator, rx: Receiver<Cmd>, px: &Proxy) {
    let (mut on, mut seen) = (false, false);
    let mut paths: Vec<String> = vec![];
    let mut names: Vec<String> = vec![];
    let mut sent: HashSet<usize> = HashSet::new();
    let mut last = Value::Null;
    let mut moved: Option<Moved> = None;
    let pol = Policy::get();
    loop {
        let c = if on && seen {
            match rx.recv_timeout(Duration::from_millis(900)) {
                Ok(c) => Some(c),
                Err(RecvTimeoutError::Timeout) => None,
                Err(_) => return,
            }
        } else {
            match rx.recv() {
                Ok(c) => Some(c),
                Err(_) => return,
            }
        };
        let mut mv = None;
        match c {
            Some(Cmd::On(v)) => {
                on = v;
                if v {
                    sent.clear();
                    last = Value::Null;
                }
            }
            // تغيير مقاس النافذة يرسلها كثير
            Some(Cmd::Seen(v)) if v == seen => continue,
            Some(Cmd::Seen(v)) => seen = v,
            Some(Cmd::Move(i, ch)) => mv = Some((i, ch)),
            None => {}
        }
        if !(on && seen) {
            continue;
        }
        let devs: Vec<(u8, String, IMMDevice)> = CHANNELS.iter().filter_map(|&(ch, n)| voice::active(en, eRender, n).and_then(|d| Some((ch, id_of(&d)?, d)))).collect();
        let apps = scan(&devs, &mut paths, &mut names);
        if let Some((i, ch)) = mv {
            let ok = match (apps.get(&i), devs.iter().find(|d| d.0 == ch), &pol) {
                (Some(a), Some(d), Some(p)) => a.pids.iter().filter(|&&pid| p.set(pid, &d.1)).count() > 0,
                _ => false,
            };
            moved = ok.then(|| Moved { id: i, ch, at: Instant::now() });
            if !ok {
                last = Value::Null;
                let _ = px.send_event(Ev::Js("TOAST('app_fail',1)".into()));
            }
        }
        let def = en.GetDefaultAudioEndpoint(eRender, eMultimedia).ok().and_then(|d| id_of(&d)).and_then(|id| devs.iter().find(|d| d.1 == id)).map(|d| d.0);
        let mut icons = Map::new();
        let list: Vec<Value> = apps
            .iter()
            .map(|(&i, a)| {
                if sent.insert(i) {
                    if let Some(p) = icon(&paths[i]) {
                        icons.insert(i.to_string(), json!(p));
                    }
                }
                let hop = moved.as_ref().filter(|m| m.id == i && m.at.elapsed() < HOP).map(|m| vec![m.ch]);
                let want = || if a.act.is_empty() { pol.as_ref().and_then(|p| p.of(a.pids[0])).and_then(|w| devs.iter().find(|d| w.contains(&d.1)).map(|d| d.0)) } else { None };
                json!({"i": i, "n": names[i], "c": hop.unwrap_or_else(|| place(a, want(), def))})
            })
            .collect();
        if let Some(m) = moved.take_if(|m| m.at.elapsed() >= STUCK) {
            if apps.get(&m.id).is_some_and(|a| !a.act.is_empty() && !a.act.contains(&m.ch)) {
                let _ = px.send_event(Ev::Js("TOAST('app_own',1)".into()));
            }
        }
        let v = json!({"cols": devs.iter().map(|d| d.0).collect::<Vec<_>>(), "apps": list});
        if v != last || !icons.is_empty() {
            let _ = px.send_event(Ev::Js(format!("APPS({v},{})", Value::Object(icons))));
            last = v;
        }
    }
}

unsafe fn id_of(d: &IMMDevice) -> Option<String> {
    let p = d.GetId().ok()?;
    let s = p.to_string().ok();
    CoTaskMemFree(Some(p.0 as *const c_void));
    s
}

unsafe fn scan(devs: &[(u8, String, IMMDevice)], paths: &mut Vec<String>, names: &mut Vec<String>) -> BTreeMap<usize, App> {
    let me = std::process::id();
    let mut m: BTreeMap<usize, App> = BTreeMap::new();
    for (ch, _, d) in devs {
        let Ok(l) = d.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None).and_then(|m| m.GetSessionEnumerator()) else { continue };
        for k in 0..l.GetCount().unwrap_or(0) {
            let Ok(s) = l.GetSession(k).and_then(|s| s.cast::<IAudioSessionControl2>()) else { continue };
            let st = s.GetState().unwrap_or(AudioSessionStateExpired);
            let pid = s.GetProcessId().unwrap_or(0);
            if st == AudioSessionStateExpired || pid == 0 || pid == me || s.IsSystemSoundsSession() == S_OK {
                continue;
            }
            let Some(p) = exe(pid) else { continue };
            let i = paths.iter().position(|x| x.eq_ignore_ascii_case(&p)).unwrap_or_else(|| {
                names.push(title(&p));
                paths.push(p);
                paths.len() - 1
            });
            let a = m.entry(i).or_default();
            if !a.pids.contains(&pid) {
                a.pids.push(pid);
            }
            let v = if st == AudioSessionStateActive { &mut a.act } else { &mut a.idle };
            if !v.contains(ch) {
                v.push(*ch);
            }
        }
    }
    m
}

// ---------- إعداد ويندوز لكل برنامج ----------
/// نفس اللي تستخدمه صفحة «خلاط الصوت» في إعدادات ويندوز
struct Policy(*mut c_void);
impl Policy {
    unsafe fn get() -> Option<Policy> {
        let f: IInspectable = RoGetActivationFactory(&HSTRING::from("Windows.Media.Internal.AudioPolicyConfig")).ok()?;
        // ويندوز 11 و 10 الجديد، ثم ويندوز 10 القديم
        for iid in [0xab3d4648_e242_459f_b02f_541c70306324u128, 0x2a59116d_6c4f_45e0_a74f_707e3fef9258] {
            let mut p = std::ptr::null_mut();
            if f.query(&GUID::from_u128(iid), &mut p).is_ok() && !p.is_null() {
                return Some(Policy(p));
            }
        }
        None
    }
    unsafe fn slot(&self, n: usize) -> usize {
        *(*(self.0 as *const *const usize)).add(n)
    }
    unsafe fn set(&self, pid: u32, dev: &str) -> bool {
        let f: extern "system" fn(*mut c_void, u32, i32, i32, *mut c_void) -> HRESULT = std::mem::transmute(self.slot(25));
        let h = if dev.is_empty() { HSTRING::new() } else { HSTRING::from(format!(r"\\?\SWD#MMDEVAPI#{dev}#{{e6327cad-dcec-4949-ae8a-991e976a79d2}}")) };
        let raw: *mut c_void = std::mem::transmute_copy(&h);
        let a = f(self.0, pid, eRender.0, eConsole.0, raw).is_ok();
        let b = f(self.0, pid, eRender.0, eMultimedia.0, raw).is_ok();
        // برامج المكالمات تاخذ مخرجها من هنا، وبعض نسخ ويندوز ما تقبلها
        let _ = f(self.0, pid, eRender.0, eCommunications.0, raw);
        a || b
    }
    unsafe fn of(&self, pid: u32) -> Option<String> {
        let f: extern "system" fn(*mut c_void, u32, i32, i32, *mut *mut c_void) -> HRESULT = std::mem::transmute(self.slot(26));
        let mut raw = std::ptr::null_mut();
        f(self.0, pid, eRender.0, eMultimedia.0, &mut raw).ok().ok()?;
        let h: HSTRING = std::mem::transmute(raw);
        Some(h.to_string()).filter(|s| !s.is_empty())
    }
}
impl Drop for Policy {
    fn drop(&mut self) {
        unsafe { drop(IUnknown::from_raw(self.0)) }
    }
}

// ---------- اسم البرنامج وأيقونته ----------
unsafe fn exe(pid: u32) -> Option<String> {
    let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
    let (mut b, mut n) = ([0u16; 1024], 1024u32);
    let r = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n);
    let _ = CloseHandle(h);
    r.ok()?;
    Some(String::from_utf16_lossy(&b[..n as usize]))
}
pub fn title(path: &str) -> String {
    let file = std::path::Path::new(path).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    unsafe { description(path) }.filter(|d| !d.is_empty() && d.chars().count() <= 40).unwrap_or(file)
}
unsafe fn description(path: &str) -> Option<String> {
    let p = HSTRING::from(path);
    let n = GetFileVersionInfoSizeW(&p, None);
    if n == 0 {
        return None;
    }
    let mut b = vec![0u8; n as usize];
    GetFileVersionInfoW(&p, None, n, b.as_mut_ptr() as _).ok()?;
    let (mut q, mut l) = (std::ptr::null_mut(), 0u32);
    if !VerQueryValueW(b.as_ptr() as _, w!("\\VarFileInfo\\Translation"), &mut q, &mut l).as_bool() || l < 4 {
        return None;
    }
    let t = std::slice::from_raw_parts(q as *const u16, 2);
    let k = HSTRING::from(format!("\\StringFileInfo\\{:04x}{:04x}\\FileDescription", t[0], t[1]));
    if !VerQueryValueW(b.as_ptr() as _, &k, &mut q, &mut l).as_bool() || l < 2 {
        return None;
    }
    Some(String::from_utf16_lossy(std::slice::from_raw_parts(q as *const u16, l as usize)).trim_end_matches('\0').trim().to_string())
}
unsafe fn icon(path: &str) -> Option<String> {
    let mut h = HICON::default();
    SHDefExtractIconW(&HSTRING::from(path), 0, 0, Some(&mut h), None, 48).ok().ok()?;
    if h.is_invalid() {
        return None;
    }
    let mut i = ICONINFO::default();
    let mut out = None;
    if GetIconInfo(h, &mut i).is_ok() {
        let mut bm = BITMAP::default();
        GetObjectW(i.hbmColor.into(), std::mem::size_of::<BITMAP>() as i32, Some(&mut bm as *mut _ as _));
        let (w, t) = (bm.bmWidth, bm.bmHeight);
        if w > 0 && t > 0 && w <= 256 && t <= 256 {
            let mut bi = BITMAPINFO::default();
            bi.bmiHeader = BITMAPINFOHEADER { biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -t, biPlanes: 1, biBitCount: 32, ..Default::default() };
            let mut px = vec![0u8; (w * t * 4) as usize];
            let dc = GetDC(None);
            GetDIBits(dc, i.hbmColor, 0, t as u32, Some(px.as_mut_ptr() as _), &mut bi, DIB_RGB_COLORS);
            // أيقونات قديمة ما فيها شفافية: شفافيتها في القناع
            if px.chunks_exact(4).all(|p| p[3] == 0) {
                let mut mk = vec![0u8; px.len()];
                GetDIBits(dc, i.hbmMask, 0, t as u32, Some(mk.as_mut_ptr() as _), &mut bi, DIB_RGB_COLORS);
                for (p, m) in px.chunks_exact_mut(4).zip(mk.chunks_exact(4)) {
                    p[3] = if m[0] == 0 { 255 } else { 0 };
                }
            }
            ReleaseDC(None, dc);
            for p in px.chunks_exact_mut(4) {
                p.swap(0, 2);
            }
            out = Some(data_url(w as u32, t as u32, &px));
        }
        let _ = DeleteObject(i.hbmColor.into());
        let _ = DeleteObject(i.hbmMask.into());
    }
    let _ = DestroyIcon(h);
    out
}
pub fn data_url(w: u32, h: u32, rgba: &[u8]) -> String {
    format!("data:image/png;base64,{}", b64(&png(w, h, rgba)))
}
fn png(w: u32, h: u32, rgba: &[u8]) -> Vec<u8> {
    let mut o = vec![0x89, b'P', b'N', b'G', 13, 10, 26, 10];
    let mut part = |k: &[u8; 4], d: &[u8]| {
        o.extend((d.len() as u32).to_be_bytes());
        let at = o.len();
        o.extend(k);
        o.extend(d);
        let c = !o[at..].iter().fold(!0u32, |c, &b| (0..8).fold(c ^ b as u32, |c, _| if c & 1 == 1 { c >> 1 ^ 0xEDB8_8320 } else { c >> 1 }));
        o.extend(c.to_be_bytes());
    };
    let mut hd = [w.to_be_bytes(), h.to_be_bytes()].concat();
    hd.extend([8, 6, 0, 0, 0]);
    part(b"IHDR", &hd);
    let mut raw = Vec::with_capacity(rgba.len() + h as usize);
    for r in rgba.chunks_exact(w as usize * 4) {
        raw.push(0);
        raw.extend(r);
    }
    part(b"IDAT", &miniz_oxide::deflate::compress_to_vec_zlib(&raw, 6));
    part(b"IEND", &[]);
    o
}
pub fn b64(b: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::with_capacity(b.len() * 4 / 3 + 4);
    for c in b.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            s.push(if i <= c.len() { T[(n >> (18 - 6 * i)) as usize & 63] as char } else { '=' });
        }
    }
    s
}

/// تجربة: `--apps` يطبع البرامج وقنواتها، و `--apps <جزء من المسار> <قناة>` ينقل، و «-» يرجعه لضبط ويندوز
#[cfg(debug_assertions)]
pub fn selftest(a: &[String]) {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let Ok(en) = CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL) else { return };
        let pol = Policy::get();
        println!("policy {}", pol.is_some());
        let devs: Vec<_> = CHANNELS.iter().filter_map(|&(ch, n)| voice::active(&en, eRender, n).and_then(|d| Some((ch, id_of(&d)?, d)))).collect();
        let (mut paths, mut names) = (vec![], vec![]);
        for (i, x) in scan(&devs, &mut paths, &mut names) {
            let want = pol.as_ref().and_then(|p| p.of(x.pids[0]));
            println!("{} | {} | pids {:?} playing {:?} idle {:?} want {:?} icon {}", names[i], paths[i].rsplit('\\').next().unwrap_or(""), x.pids, x.act, x.idle, want.and_then(|w| devs.iter().find(|d| w.contains(&d.1)).map(|d| d.0)), icon(&paths[i]).map_or(0, |s| s.len()));
            if let (Some(f), Some(c), Some(p)) = (a.first(), a.get(1), &pol) {
                if paths[i].to_lowercase().contains(&f.to_lowercase()) {
                    let d = devs.iter().find(|d| d.0.to_string() == *c).map(|d| d.1.clone()).unwrap_or_default();
                    println!("  move to {c}: {:?}", x.pids.iter().map(|&q| p.set(q, &d)).collect::<Vec<_>>());
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn where_it_shows() {
        let a = |act: &[u8], idle: &[u8]| App { pids: vec![1], act: act.to_vec(), idle: idle.to_vec() };
        // صوته طالع الحين: هناك، حتى لو ويندوز كاتب غيرها
        assert_eq!(place(&a(&[7], &[3]), Some(5), Some(3)), [7]);
        assert_eq!(place(&a(&[7, 5], &[]), None, None), [7, 5]);
        // ساكت: وين بيطلع صوته
        assert_eq!(place(&a(&[], &[3]), Some(5), Some(3)), [5]);
        assert_eq!(place(&a(&[], &[7, 3]), None, Some(3)), [3]);
        assert_eq!(place(&a(&[], &[7, 3]), None, Some(4)), [7]);
    }
    #[test]
    fn picture() {
        assert_eq!(b64(b"Ma"), "TWE=");
        let p = png(1, 1, &[255, 0, 0, 255]);
        assert_eq!(&p[12..29], b"IHDR\0\0\0\x01\0\0\0\x01\x08\x06\0\0\0");
        assert_eq!(p[29..33], 0x1F15C489u32.to_be_bytes());
        assert!(p.ends_with(&[0, 0, 0, 0, b'I', b'E', b'N', b'D', 0xAE, 0x42, 0x60, 0x82]));
    }
}
