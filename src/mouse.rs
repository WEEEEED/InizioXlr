// أزرار الماوس كاختصارات (الوسط والجانبين): ويندوز ما يسجّلها مثل الكيبورد، فنراقب الماوس بخيط لحاله
// يشتغل بس لو فيه زر ماوس مربوط بشي، ويرجع فوراً لأي حركة عشان ما يأثر على الألعاب.
use crate::{Ev, Proxy};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Mutex;
use windows::Win32::Foundation::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VIRTUAL_KEY, VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT};
use windows::Win32::UI::WindowsAndMessaging::*;

pub const NAMES: [&str; 3] = ["Mouse3", "Mouse4", "Mouse5"];

static MAP: Mutex<Option<(HashMap<String, String>, Proxy)>> = Mutex::new(None);
static ON: AtomicBool = AtomicBool::new(false);
static TID: AtomicU32 = AtomicU32::new(0);
/// الأمر اللي بدأ من كل زر، عشان نقول متى تركه
static HELD: Mutex<[String; 3]> = Mutex::new([String::new(), String::new(), String::new()]);
static EAT: [AtomicBool; 3] = [AtomicBool::new(false), AtomicBool::new(false), AtomicBool::new(false)];

pub fn is_mouse(k: &str) -> bool {
    k.rsplit('+').next().is_some_and(|c| NAMES.contains(&c))
}

/// الأزرار المربوطة: "ctrl+Mouse4" -> الأمر
pub fn set(map: HashMap<String, String>, px: Proxy) {
    let want = !map.is_empty();
    if let Ok(mut g) = MAP.lock() {
        *g = Some((map, px));
    }
    ON.store(want, Ordering::SeqCst);
    let tid = TID.load(Ordering::SeqCst);
    if want && tid == 0 {
        start();
    } else if !want && tid != 0 {
        TID.store(0, Ordering::SeqCst);
        unsafe {
            let _ = PostThreadMessageW(tid, WM_QUIT, WPARAM(0), LPARAM(0));
        }
    }
}
/// وقت تسجيل زر جديد: الماوس يمشي عادي بدون ما ننفذ شي
pub fn pause() {
    ON.store(false, Ordering::SeqCst);
}

fn start() {
    let (tx, rx) = std::sync::mpsc::channel();
    let ok = std::thread::Builder::new().name("mouse".into()).spawn(move || unsafe {
        let mut m = MSG::default();
        // نسوي طابور الرسائل قبل ما نعطي رقم الخيط
        let _ = PeekMessageW(&mut m, None, WM_USER, WM_USER, PM_NOREMOVE);
        let _ = tx.send(GetCurrentThreadId());
        let hi = GetModuleHandleW(None).ok().map(|h| HINSTANCE(h.0));
        let h = SetWindowsHookExW(WH_MOUSE_LL, Some(hook), hi, 0);
        while GetMessageW(&mut m, None, 0, 0).0 > 0 {}
        if let Ok(h) = h {
            let _ = UnhookWindowsHookEx(h);
        }
    });
    if ok.is_ok() {
        if let Ok(t) = rx.recv() {
            TID.store(t, Ordering::SeqCst);
        }
    }
}

unsafe extern "system" fn hook(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let msg = wp.0 as u32;
    if code == HC_ACTION as i32 && msg != WM_MOUSEMOVE && ON.load(Ordering::Relaxed) {
        let btn = match msg {
            WM_MBUTTONDOWN | WM_MBUTTONUP => Some(0),
            WM_XBUTTONDOWN | WM_XBUTTONUP => match ((*(lp.0 as *const MSLLHOOKSTRUCT)).mouseData >> 16) & 0xffff {
                1 => Some(1),
                2 => Some(2),
                _ => None,
            },
            _ => None,
        };
        if let Some(b) = btn {
            if msg == WM_MBUTTONDOWN || msg == WM_XBUTTONDOWN {
                let held = |v: VIRTUAL_KEY| (GetAsyncKeyState(v.0 as i32) as u16) & 0x8000 != 0;
                let mut k = String::new();
                if held(VK_CONTROL) {
                    k.push_str("ctrl+");
                }
                if held(VK_MENU) {
                    k.push_str("alt+");
                }
                if held(VK_SHIFT) {
                    k.push_str("shift+");
                }
                if held(VK_LWIN) || held(VK_RWIN) {
                    k.push_str("super+");
                }
                k.push_str(NAMES[b]);
                if let Ok(g) = MAP.try_lock() {
                    if let Some((m, px)) = g.as_ref() {
                        if let Some(a) = m.get(&k) {
                            let _ = px.send_event(Ev::Act(crate::key_down(a)));
                            if let Ok(mut h) = HELD.try_lock() {
                                h[b] = crate::key_up(a).unwrap_or_default();
                            }
                            // الزر لنا: ما يوصل للبرنامج اللي قدامك (مثل الرجوع في المتصفح)
                            EAT[b].store(true, Ordering::Relaxed);
                            return LRESULT(1);
                        }
                    }
                }
            } else if EAT[b].swap(false, Ordering::Relaxed) {
                let up = HELD.try_lock().map(|mut h| std::mem::take(&mut h[b])).unwrap_or_default();
                if !up.is_empty() {
                    if let Some((_, px)) = MAP.try_lock().ok().as_ref().and_then(|g| g.as_ref()) {
                        let _ = px.send_event(Ev::Act(up));
                    }
                }
                return LRESULT(1);
            }
        }
    }
    CallNextHookEx(None, code, wp, lp)
}
