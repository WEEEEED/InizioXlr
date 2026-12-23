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
    pub fn screen(f: usize) -> u32 { (0x802 << 12) | f as u32 }
    pub fn dial(i: usize) -> u32 { (0x80a << 12) | i as u32 }
    pub fn dial_mode(i: usize) -> u32 { (0x811 << 12) | i as u32 }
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
    #[cfg(debug_assertions)]
    fake: Option<fake::Fake>,
    api: Option<&'static Api>,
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
        if let Some(a) = self.api {
            a.close(self.h);
        }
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
        let mut d = Dev {
            #[cfg(debug_assertions)]
            fake: None,
            api: Some(api),
            h, n: 0, rx, stop, serial: String::new(), made: String::new(), fw: [0; 4], mini: found.pid == PID_MINI, model: found.model.clone() };
        // تفعيل واجهة الأوامر + إعادة تهيئة خفيفة (نفس اللي يسويه البرنامج الرسمي)
        api.recv(d.h, 0, 24)?;
        d.drain();
        api.send(d.h, 1, &[])?;
        d.wait()?;
        api.recv(d.h, 3, 1040)?;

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
        #[cfg(debug_assertions)]
        if let Some(f) = self.fake.as_mut() {
            return f.req(command, body);
        }
        let Some(api) = self.api else { return Err("nodev".into()) };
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
        api.send(self.h, 2, &p)?;
        self.wait()?;
        let mut r = api.recv(self.h, 3, 1040)?;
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
    /// رسمة الشاشة الصغيرة فوق الفيدر (الكبير بس): 128×64 نقطة
    pub fn set_screen(&mut self, f: usize, px: &[u8]) -> R {
        self.req(cmd::screen(f), px).map(|_| ())
    }
    pub fn set_dial(&mut self, i: usize, v: i8) -> R {
        self.req(cmd::dial(i), &[v as u8]).map(|_| ())
    }
    pub fn set_dial_mode(&mut self, i: usize, mode: u8, res: u8) -> R {
        self.req(cmd::dial_mode(i), &[mode, res]).map(|_| ())
    }
    /// (الأزرار المضغوطة، مواقع الفيدرات الأربعة، مواقع الدواليب الأربعة في الكبير)
    pub fn buttons(&mut self) -> R<(u32, [u8; 4], [i8; 4])> {
        let r = self.req(cmd::GET_BUTTONS, &[])?;
        if r.len() < 12 {
            return Err("short".into());
        }
        Ok((u32::from_le_bytes([r[0], r[1], r[2], r[3]]), [r[8], r[9], r[10], r[11]], [r[4] as i8, r[5] as i8, r[6] as i8, r[7] as i8]))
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

/// مكسر كبير وهمي للتجربة (نسخة التطوير بس): WXLR_FAKE = مجلد، الأوامر تنكتب في log.txt
/// WXLR_FAKE_COLD: توه اشتغل، ما يعرف إلا الفيدر اللي تحرك
/// والأزرار تنقرا من in.txt: down N، up N، dial i v، fader i v
#[cfg(debug_assertions)]
mod fake {
    use super::*;
    use std::io::Write;
    use std::path::PathBuf;

    pub struct Fake {
        log: std::fs::File,
        input: PathBuf,
        mask: u32,
        dial: [i8; 4],
        at: [u8; 4],   // موقع الفيدر
        goal: [u8; 4], // وين المحرك رايح
        ch: [usize; 4],
        mic: f32,  // صوت وهمي قبل الكسب
        gain: f32,
    }
    impl Dev {
        pub fn fake(on_input: Box<dyn Fn(bool) + Send>) -> Option<Dev> {
            let dir = PathBuf::from(std::env::var_os("WXLR_FAKE")?);
            let log = std::fs::File::create(dir.join("log.txt")).ok()?;
            let (_, rx) = channel::<bool>();
            let stop = Arc::new(AtomicBool::new(false));
            let st = stop.clone();
            std::thread::spawn(move || {
                while !st.load(Relaxed) {
                    std::thread::sleep(Duration::from_millis(25));
                    on_input(true);
                }
            });
            let mut fw = if std::env::var_os("WXLR_FAKE_OLD").is_some() { [1, 3, 30, 0] } else { [1, 5, 0, 1] };
            // إصدار معين: WXLR_FAKE_FW=1.2.0.46
            for (n, v) in fw.iter_mut().zip(std::env::var("WXLR_FAKE_FW").unwrap_or_default().split('.')) {
                *n = v.parse().unwrap_or(*n);
            }
            let f = Fake { log, input: dir.join("in.txt"), mask: 0, dial: [0; 4], at: [0; 4], goal: [0; 4], ch: [0; 4], mic: -120.0, gain: 0.0 };
            Some(Dev { fake: Some(f), api: None, h: 0, n: 0, rx, stop, serial: "FAKE".into(), made: String::new(), fw, mini: std::env::var_os("WXLR_FAKE_MINI").is_some(), model: "GoXLR".into() })
        }
    }
    impl Fake {
        pub fn req(&mut self, c: u32, b: &[u8]) -> R<Vec<u8>> {
            let (group, sub) = (c >> 12, (c & 0xfff) as usize);
            match group {
                0x800 => {
                    if let Ok(t) = std::fs::read_to_string(&self.input) {
                        let _ = std::fs::remove_file(&self.input);
                        for l in t.lines() {
                            let w: Vec<&str> = l.split_whitespace().collect();
                            let n = |i: usize| w.get(i).and_then(|x| x.parse::<i32>().ok()).unwrap_or(0);
                            match w.first().copied().unwrap_or("") {
                                "down" => self.mask |= 1 << n(1),
                                "up" => self.mask &= !(1 << n(1)),
                                "dial" => self.dial[n(1) as usize] = n(2) as i8,
                                "mic" => self.mic = n(1) as f32,
                                "fader" => {
                                    self.at[n(1) as usize] = n(2) as u8;
                                    self.goal[n(1) as usize] = n(2) as u8;
                                }
                                _ => {}
                            }
                        }
                    }
                    // المحرك يمشي شوي شوي
                    for f in 0..4 {
                        let d = self.goal[f] as i32 - self.at[f] as i32;
                        self.at[f] = (self.at[f] as i32 + d.clamp(-12, 12)) as u8;
                    }
                    let mut r = self.mask.to_le_bytes().to_vec();
                    r.extend(self.dial.iter().map(|v| *v as u8));
                    r.extend(self.at);
                    return Ok(r);
                }
                0x80c => {
                    let l = 10f32.powf(((self.mic + self.gain).min(0.0) + 72.2) / 20.0) as u16;
                    return Ok(l.to_le_bytes().to_vec());
                }
                0x80b => {
                    for p in b.chunks(8) {
                        if (1..4).contains(&p[0]) && p[1..4] == [0; 3] {
                            self.gain = p[6] as f32;
                        }
                    }
                }
                0x805 => self.ch[sub] = b[0] as usize,
                0x806 => {
                    for f in 0..4 {
                        if self.ch[f] == sub && std::env::var_os("WXLR_FAKE_COLD").is_none() {
                            self.goal[f] = b[0];
                            // الميني ما فيه محرك
                            if std::env::var_os("WXLR_FAKE_MINI").is_some() {
                                self.at[f] = b[0];
                            }
                        }
                    }
                }
                0x80a => self.dial[sub] = b[0] as i8,
                _ => {}
            }
            let hex: String = b.iter().map(|x| format!("{x:02x}")).collect();
            let _ = writeln!(self.log, "{group:03x} {sub} {hex}");
            Ok(vec![])
        }
    }
}
