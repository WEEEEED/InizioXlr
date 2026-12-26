// لما الكمبيوتر يطفي أو يعيد التشغيل: نحفظ حالة المكسر في نفس اللحظة، قبل ما يقفل ويندوز البرنامج
//
// البرنامج يحفظ بعد كل تغيير بأقل من ثانية، بس ويندوز وقت الإطفاء يقفله على طول. نافذة مخفية تسمع رسالة الإطفاء
// وتطلب من المحرك يحفظ الحين، وتستنى شوي لين يخلص
use crate::engine::Msg;
use std::sync::mpsc::Sender;
use std::sync::{Mutex, OnceLock};
use std::time::Duration;
use windows::core::w;
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, RegisterClassW, MSG, WINDOW_EX_STYLE, WM_ENDSESSION, WM_QUERYENDSESSION, WNDCLASSW,
    WS_OVERLAPPED,
};

static TX: OnceLock<Mutex<Sender<Msg>>> = OnceLock::new();

fn tell(m: Msg) {
    if let Some(tx) = TX.get() {
        let _ = tx.lock().unwrap_or_else(|e| e.into_inner()).send(m);
    }
}

unsafe extern "system" fn on_msg(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match m {
        WM_QUERYENDSESSION => {
            tell(Msg::Save);
            LRESULT(1)
        }
        WM_ENDSESSION => {
            if wp.0 != 0 {
                tell(Msg::End);
                // المحرك يرد كل 12 جزء من الثانية، والملف صغير
                std::thread::sleep(Duration::from_millis(400));
            }
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(h, m, wp, lp) },
    }
}

pub fn watch(tx: Sender<Msg>) {
    if TX.set(Mutex::new(tx)).is_err() {
        return;
    }
    std::thread::spawn(|| unsafe {
        let inst = HINSTANCE(GetModuleHandleW(None).map(|m| m.0).unwrap_or_default());
        let class = w!("InizioXlrEnding");
        let wc = WNDCLASSW { lpfnWndProc: Some(on_msg), hInstance: inst, lpszClassName: class, ..Default::default() };
        RegisterClassW(&wc);
        // نافذة عادية ما تنعرض: رسالة الإطفاء توصل لكل النوافذ اللي فوق، المخفية بعد
        let Ok(_h) = CreateWindowExW(WINDOW_EX_STYLE(0), class, w!(""), WS_OVERLAPPED, 0, 0, 0, 0, None, None, Some(inst), None) else { return };
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() {
            DispatchMessageW(&m);
        }
    });
}
