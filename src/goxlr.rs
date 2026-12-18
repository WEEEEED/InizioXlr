// بروتوكول الجهاز: كل أمر = رأس 16 بايت (رقم الأمر، الطول، رقم الطلب) + البيانات
use crate::tusb::{api, Api, Found, PID_MINI};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;
use std::time::Duration;
use windows::Win32::Foundation::{CloseHandle, WAIT_TIMEOUT};
use windows::Win32::System::Threading::{CreateEventW, WaitForSingleObject};

pub type R<T = ()> = Result<T, String>;

pub mod cmd {
    pub const RESET: u32 = 0;
    pub fn fader(f: usize) -> u32 { (0x805 << 12) | f as u32 }
    pub fn volume(ch: usize) -> u32 { (0x806 << 12) | ch as u32 }
    pub fn state(ch: usize) -> u32 { (0x809 << 12) | ch as u32 }
    pub fn routing(id: u8) -> u32 { (0x804 << 12) | id as u32 }
    pub const COLOURS: u32 = 0x803 << 12;
    pub const BUTTONS: u32 = 0x808 << 12;
    pub fn display(f: usize) -> u32 { (0x814 << 12) | f as u32 }
    pub const GET_BUTTONS: u32 = 0x800 << 12;
    pub fn hardware(sub: u32) -> u32 { (0x80f << 12) | sub }
    pub const MIC_LEVEL: u32 = 0x80c << 12;
    pub const MIC_PARAMS: u32 = 0x80b << 12;
    pub const EFFECTS: u32 = 0x801 << 12;
    pub const ANIMATION: u32 = 0x816 << 12;
    pub const MIXES: u32 = 0x817 << 12;
    pub const MONITORED: u32 = 0x818 << 12;
}

pub struct Dev {
    api: &'static Api,
    h: u32,
    n: u16,
    rx: Receiver<bool>,
    stop: Arc<AtomicBool>,
    pub serial: String,
    pub made: String,
    pub fw: [u32; 4],
    pub mini: bool,
    pub model: String,
}

impl Drop for Dev {
    fn drop(&mut self) {
        self.stop.store(true, Relaxed);
        self.api.close(self.h);
    }
}

impl Dev {
    /// يفتح الجهاز ويشغل خيط التنبيهات. on_input(true) = زر أو فيدر تحرك ، on_input(false) = الجهاز انفصل
    pub fn connect(found: &Found, on_input: Box<dyn Fn(bool) + Send>) -> R<Dev> {
        let api = api()?;
        let (tx, rx) = channel::<bool>();
        let (rtx, rrx) = channel::<bool>();
        let stop = Arc::new(AtomicBool::new(false));
        let st = stop.clone();
        let idx = found.idx;
        std::thread::spawn(move || {
            let Ok(h) = api.open(idx) else {
                let _ = rtx.send(false);
                return;
            };
            let Ok(ev) = (unsafe { CreateEventW(None, false, false, None) }) else {
                let _ = rtx.send(false);
                return;
            };
            if api.register(h, ev) != 0 {
                let _ = rtx.send(false);
                api.close(h);
                return;
            }
            let _ = rtx.send(true);
            let mut buf = vec![0u8; 1024];
            let mut lost = false;
            loop {
                let w = unsafe { WaitForSingleObject(ev, 400) };
                if w != WAIT_TIMEOUT {
                    while let Some(d) = api.note(h, &mut buf) {
                        if d.len() == 6 && d[0] == 1 && d[1] == 1 {
                            if d[2] == 1 {
                                let _ = tx.send(true);
                            } else if d[2] == 0 {
                                on_input(true);
                            }
                        }
                    }
                }
                if st.load(Relaxed) {
                    break;
                }
                if api.id(h).is_err() {
                    lost = true;
                    break;
                }
            }
            api.close(h);
            unsafe {
                let _ = CloseHandle(ev);
            }
            if lost && !st.load(Relaxed) {
                let _ = tx.send(false);
                on_input(false);
            }
        });
        if rrx.recv_timeout(Duration::from_secs(3)) != Ok(true) {
            stop.store(true, Relaxed);
            return Err("notify".into());
        }
        let h = match api.open(found.idx) {
            Ok(h) => h,
            Err(e) => {
                stop.store(true, Relaxed);
                return Err(e);
            }
        };
        let mut d = Dev { api, h, n: 0, rx, stop, serial: String::new(), made: String::new(), fw: [0; 4], mini: found.pid == PID_MINI, model: found.model.clone() };
        // تفعيل واجهة الأوامر + إعادة تهيئة خفيفة (نفس اللي يسويه البرنامج الرسمي)
        d.api.recv(d.h, 0, 24)?;
        d.drain();
        d.api.send(d.h, 1, &[])?;
        d.wait()?;
        d.api.recv(d.h, 3, 1040)?;

        let r = d.req(cmd::hardware(0), &[])?;
        if r.len() >= 8 {
            let p = u32::from_le_bytes([r[0], r[1], r[2], r[3]]);
            let b = u32::from_le_bytes([r[4], r[5], r[6], r[7]]);
            d.fw = [p >> 12, (p >> 8) & 0xF, p & 0xFF, b];
        }
        let r = d.req(cmd::hardware(1), &[])?;
        let cstr = |b: &[u8]| String::from_utf8_lossy(&b[..b.iter().position(|&c| c == 0).unwrap_or(b.len())]).trim().to_string();
        if r.len() >= 24 {
            d.serial = cstr(&r[..24]);
            d.made = cstr(&r[24..]);
        }
        Ok(d)
    }

    fn drain(&self) {
        while self.rx.try_recv().is_ok() {}
    }
    fn wait(&self) -> R {
        match self.rx.recv_timeout(Duration::from_millis(1200)) {
            Ok(true) => Ok(()),
            Ok(false) => Err("lost".into()),
            Err(_) => Err("timeout".into()),
        }
    }

    pub fn req(&mut self, command: u32, body: &[u8]) -> R<Vec<u8>> {
        self.req_inner(command, body, false)
    }
    fn req_inner(&mut self, command: u32, body: &[u8], retry: bool) -> R<Vec<u8>> {
        if command == cmd::RESET {
            self.n = 0;
        } else {
            if self.n == u16::MAX {
                self.req_inner(cmd::RESET, &[], true)?;
            }
            self.n += 1;
        }
        let mut p = Vec::with_capacity(16 + body.len());
        p.extend_from_slice(&command.to_le_bytes());
        p.extend_from_slice(&(body.len() as u16).to_le_bytes());
        p.extend_from_slice(&self.n.to_le_bytes());
        p.extend_from_slice(&[0u8; 8]);
        p.extend_from_slice(body);
        self.drain();
        self.api.send(self.h, 2, &p)?;
        self.wait()?;
        let mut r = self.api.recv(self.h, 3, 1040)?;
        if r.len() < 16 {
            return Err("short".into());
        }
        let idx = u16::from_le_bytes([r[6], r[7]]);
        if idx != self.n {
            if retry {
                return Err("desync".into());
            }
            self.req_inner(cmd::RESET, &[], true)?;
            return self.req_inner(command, body, true);
        }
        Ok(r.split_off(16))
    }

    pub fn fw_at_least(&self, v: [u32; 4]) -> bool {
        self.fw >= v
    }

    // ---- الأوامر ----
    pub fn set_fader(&mut self, f: usize, ch: usize) -> R {
        self.req(cmd::fader(f), &[ch as u8, 0, 0, 0]).map(|_| ())
    }
    pub fn set_volume(&mut self, ch: usize, v: u8) -> R {
        self.req(cmd::volume(ch), &[v]).map(|_| ())
    }
    pub fn set_muted(&mut self, ch: usize, muted: bool) -> R {
        self.req(cmd::state(ch), &[muted as u8]).map(|_| ())
    }
    pub fn set_buttons(&mut self, s: &[u8; 24]) -> R {
        self.req(cmd::BUTTONS, s).map(|_| ())
    }
    pub fn set_colours(&mut self, m: &[u8]) -> R {
        self.req(cmd::COLOURS, m).map(|_| ())
    }
    pub fn set_display(&mut self, f: usize, gradient: bool, meter: bool) -> R {
        self.req(cmd::display(f), &[gradient as u8, meter as u8]).map(|_| ())
    }
    pub fn set_routing(&mut self, id: u8, data: &[u8]) -> R {
        self.req(cmd::routing(id), data).map(|_| ())
    }
    pub fn set_mic_params(&mut self, p: &[(u32, [u8; 4])]) -> R {
        let mut b = Vec::with_capacity(p.len() * 8);
        for (k, v) in p {
            b.extend_from_slice(&k.to_le_bytes());
            b.extend_from_slice(v);
        }
        self.req(cmd::MIC_PARAMS, &b).map(|_| ())
    }
    pub fn set_effects(&mut self, p: &[(u32, i32)]) -> R {
        let mut b = Vec::with_capacity(p.len() * 8);
        for (k, v) in p {
            b.extend_from_slice(&k.to_le_bytes());
            b.extend_from_slice(&v.to_le_bytes());
        }
        self.req(cmd::EFFECTS, &b).map(|_| ())
    }
    pub fn set_animation(&mut self, on: bool, mode: u8, m1: u8, m2: u8, wf: u8) -> R {
        self.req(cmd::ANIMATION, &[on as u8, mode, m1.min(100), m2.min(100), wf]).map(|_| ())
    }
    pub fn set_mixes(&mut self, data: &[u8]) -> R {
        self.req(cmd::MIXES, data).map(|_| ())
    }
    pub fn set_monitored(&mut self, mix: u8) -> R {
        self.req(cmd::MONITORED, &[mix]).map(|_| ())
    }
    /// (الأزرار المضغوطة، مواقع الفيدرات الأربعة)
    pub fn buttons(&mut self) -> R<(u32, [u8; 4])> {
        let r = self.req(cmd::GET_BUTTONS, &[])?;
        if r.len() < 12 {
            return Err("short".into());
        }
        Ok((u32::from_le_bytes([r[0], r[1], r[2], r[3]]), [r[8], r[9], r[10], r[11]]))
    }
    /// مستوى المايك بالديسيبل (-72.2 .. 0)
    pub fn mic_level(&mut self) -> R<f32> {
        let r = self.req(cmd::MIC_LEVEL, &[])?;
        if r.len() < 2 {
            return Err("short".into());
        }
        let l = u16::from_le_bytes([r[0], r[1]]) as f32;
        Ok(if l <= 0.0 { -72.2 } else { (20.0 * l.log10() - 72.2).clamp(-72.2, 0.0) })
    }
}
