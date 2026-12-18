// المحرك: خيط واحد يملك الجهاز والحالة، يستقبل أوامر الواجهة وأزرار الجهاز
use crate::goxlr::{Dev, R};
use crate::sb::{Board, Cmd, Rec, SbEv};
use crate::state::*;
use crate::voice::{Fx, Voice};
use crate::{sys, tusb, Ev, Proxy};
use serde_json::{json, Value};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

pub enum Msg {
    Ui(Value),
    Input,
    Lost,
    Visible(bool),
    /// خبر من خيط مغيّر الصوت: None = اشتغل، Some(سبب) = وقف
    Fx(u32, Option<String>),
    /// خبر من الساوند بورد أو التسجيل
    Sb(SbEv),
    Quit,
}

/// مدة سؤال "وين تحط التسجيل؟"
const ASK: Duration = Duration::from_secs(15);

const GATE_ATTEN: [i8; 26] = [-6, -7, -8, -9, -10, -11, -12, -13, -14, -15, -16, -17, -18, -19, -20, -21, -22, -23, -24, -25, -26, -27, -28, -30, -32, -61];
const RATIOS: [f32; 15] = [1.0, 1.1, 1.2, 1.4, 1.6, 1.8, 2.0, 2.5, 3.2, 4.0, 5.6, 8.0, 16.0, 32.0, 64.0];
const HOLD: Duration = Duration::from_millis(500);
// أرقام أزرار الميني في خريطة الأزرار
const B_MUTE: [u32; 4] = [4, 9, 14, 19];
const B_BLEEP: u32 = 22;
const B_COUGH: u32 = 23;

struct Feat {
    anim: bool,
    submix: bool,
    mix2: bool,
}

pub struct Engine {
    dev: Option<Dev>,
    st: State,
    px: Proxy,
    tx: Sender<Msg>,
    feat: Feat,
    pressed: u32,
    press_t: [Option<Instant>; 32],
    hold_done: [bool; 32],
    seen: [Option<u8>; 4],
    bleep_on: bool,
    mic_test: bool,
    visible: bool,
    takeover: bool,
    step: u8,
    save_at: Option<Instant>,
    push_at: Option<Instant>,
    status: Value,
    last_err: String,
    closing: Option<Instant>,
    level: f32,
    // مغيّر الصوت
    fx_on: bool,
    fx_live: bool,
    voice: Option<Voice>,
    fx_id: u32,
    fx_retry: Option<Instant>,
    fx_err: String,
    // الساوند بورد
    board: Option<Board>,
    rec: Option<Rec>,
    rec_t: Option<Instant>,
    rec_busy: bool,
    pend: Option<(String, f32)>,
    ask_until: Option<Instant>,
    sb_play: Vec<usize>,
    sb_len: Vec<f32>,
    sb_err: String,
    keys_sent: Option<(Vec<bool>, bool)>,
}

fn hexc(s: &str) -> [u8; 4] {
    let v = u32::from_str_radix(s.trim_start_matches('#'), 16).unwrap_or(0);
    let (r, g, b) = ((v >> 16) as u8, (v >> 8) as u8, v as u8);
    [b, g, r, if v == 0 { 0 } else { 0xff }]
}
// ---------- ألوان الحركات ----------
fn rgb_of(s: &str) -> (f32, f32, f32) {
    let v = u32::from_str_radix(s.trim_start_matches('#'), 16).unwrap_or(0);
    (((v >> 16) & 255) as f32 / 255.0, ((v >> 8) & 255) as f32 / 255.0, (v & 255) as f32 / 255.0)
}
fn hex_of(r: f32, g: f32, b: f32) -> String {
    let q = |x: f32| (x.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!("{:02x}{:02x}{:02x}", q(r), q(g), q(b))
}
fn hsv(h: f32, s: f32, v: f32) -> String {
    let h = h.rem_euclid(360.0) / 60.0;
    let c = v * s;
    let x = c * (1.0 - ((h % 2.0) - 1.0).abs());
    let (r, g, b) = match h as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = v - c;
    hex_of(r + m, g + m, b + m)
}
fn scale_hex(s: &str, k: f32) -> String {
    let (r, g, b) = rgb_of(s);
    hex_of(r * k, g * k, b * k)
}
/// يرفع اللون لأقوى إضاءة بدون ما يغير لونه
fn boost(s: &str) -> String {
    let (r, g, b) = rgb_of(s);
    let m = r.max(g).max(b);
    if m <= 0.0 {
        return "000000".into();
    }
    hex_of(r / m, g / m, b / m)
}
#[derive(Clone)]
struct Look {
    top: [String; 4],
    bottom: [String; 4],
    on: [String; 4],
    off: [String; 4],
    bleep: [String; 2],
    cough: [String; 2],
    accent: [String; 2],
    global: [String; 2],
}
fn f32b(v: f32) -> [u8; 4] {
    v.to_le_bytes()
}

pub fn run(rx: Receiver<Msg>, tx: Sender<Msg>, px: Proxy, takeover: bool, step: u8) {
    let st = load_state();
    let mut e = Engine {
        dev: None,
        st,
        px,
        tx,
        feat: Feat { anim: true, submix: false, mix2: false },
        pressed: 0,
        press_t: [None; 32],
        hold_done: [false; 32],
        seen: [None; 4],
        bleep_on: false,
        mic_test: false,
        visible: true,
        takeover,
        step,
        save_at: None,
        push_at: None,
        status: json!({"conn": false, "msg": "search"}),
        last_err: String::new(),
        closing: None,
        level: -72.2,
        fx_on: false,
        fx_live: false,
        voice: None,
        fx_id: 0,
        fx_retry: None,
        fx_err: String::new(),
        board: None,
        rec: None,
        rec_t: None,
        rec_busy: false,
        pend: None,
        ask_until: None,
        sb_play: vec![],
        sb_len: vec![],
        sb_err: String::new(),
        keys_sent: None,
    };
    e.push_state();
    e.sb_boot();
    let mut next_connect = Instant::now();
    let mut last_poll = Instant::now();
    let mut last_level = Instant::now();
    let mut last_official = Instant::now();
    let soft_t0 = Instant::now();
    let mut last_soft = Instant::now();
    loop {
        let to = if e.dev.is_some() { Duration::from_millis(12) } else { Duration::from_millis(250) };
        match rx.recv_timeout(to) {
            Ok(Msg::Quit) => {
                e.rec = None;
                e.board = None;
                e.fx_stop();
                e.save();
                break;
            }
            Ok(Msg::Ui(v)) => e.ui(v),
            Ok(Msg::Input) => {
                if e.dev.is_some() {
                    e.poll();
                    last_poll = Instant::now();
                }
            }
            Ok(Msg::Lost) => e.lost("lost"),
            Ok(Msg::Visible(b)) => e.visible = b,
            Ok(Msg::Fx(id, r)) => e.fx_msg(id, r),
            Ok(Msg::Sb(ev)) => e.sb_msg(ev),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }
        let now = Instant::now();
        if e.ask_until.is_some_and(|t| now >= t) {
            e.ask_close();
        }
        if e.dev.is_none() && now >= next_connect {
            e.try_connect();
            next_connect = now + Duration::from_millis(1500);
        }
        if e.fx_on && e.voice.is_none() && e.dev.is_some() && e.fx_retry.is_some_and(|t| now >= t) {
            e.fx_retry = None;
            e.fx_start();
        }
        if e.dev.is_some() && e.st.anim.mode >= 10 && last_soft.elapsed() >= Duration::from_millis(40) {
            last_soft = Instant::now();
            let m = e.colour_map_of(&e.soft_look(soft_t0.elapsed().as_secs_f32()));
            if let Some(d) = e.dev.as_mut() {
                if let Err(er) = d.set_colours(&m) {
                    e.lost(&er);
                }
            }
        }
        if e.dev.is_some() {
            e.holds();
            if last_poll.elapsed() >= Duration::from_millis(90) {
                e.poll();
                last_poll = Instant::now();
            }
            if e.visible && last_level.elapsed() >= Duration::from_millis(33) {
                e.levels();
                last_level = Instant::now();
            }
            if last_official.elapsed() >= Duration::from_secs(3) {
                last_official = Instant::now();
                if sys::official_running() {
                    // البرنامج الرسمي اشتغل وحنا متصلين: نقفله أو نفصل عشان ما يتضاربون
                    if e.takeover {
                        e.close_official();
                    } else {
                        e.dev = None;
                        e.set_status(json!({"conn": false, "msg": "official", "official": true}));
                    }
                }
            }
        }
        e.flush();
    }
}

fn data_file() -> std::path::PathBuf {
    sys::data().join("state.json")
}
fn load_state() -> State {
    if let Some(s) = std::fs::read(data_file()).ok().and_then(|b| serde_json::from_slice::<State>(&b).ok()) {
        return s;
    }
    let mut s = State::from_official().unwrap_or_default();
    // حالة الكتم في ملف البروفايل قديمة، فنبدأ والكل شغال
    for f in s.faders.iter_mut() {
        f.muted = false;
        f.all = false;
    }
    s.cough.on = false;
    s.cough.all = false;
    let _ = std::fs::write(data_file(), serde_json::to_vec_pretty(&s).unwrap_or_default());
    s
}

impl Engine {
    fn js(&self, s: String) {
        let _ = self.px.send_event(Ev::Js(s));
    }
    fn set_status(&mut self, v: Value) {
        if v != self.status {
            self.status = v;
            self.js(format!("DEV({})", self.status));
        }
    }
    fn mark(&mut self) {
        self.save_at = Some(Instant::now() + Duration::from_millis(900));
        if self.push_at.is_none() {
            self.push_at = Some(Instant::now() + Duration::from_millis(30));
        }
    }
    fn flush(&mut self) {
        let now = Instant::now();
        if self.push_at.is_some_and(|t| now >= t) {
            self.push_at = None;
            self.push_state();
        }
        if self.save_at.is_some_and(|t| now >= t) {
            self.save();
        }
    }
    fn save(&mut self) {
        self.save_at = None;
        let p = data_file();
        let tmp = p.with_extension("tmp");
        if std::fs::write(&tmp, serde_json::to_vec_pretty(&self.st).unwrap_or_default()).is_ok() {
            let _ = std::fs::rename(&tmp, &p);
        }
    }
    fn push_state(&self) {
        let mut v = serde_json::to_value(&self.st).unwrap_or(Value::Null);
        v["mic_test"] = json!(self.mic_test);
        v["bleep_on"] = json!(self.bleep_on);
        v["pressed"] = json!(self.pressed);
        v["mix2"] = json!(self.feat.mix2);
        v["fx_on"] = json!(self.fx_on);
        v["fx_live"] = json!(self.fx_live);
        v["fx_err"] = json!(self.fx_err);
        v["sb_play"] = json!(self.sb_play);
        v["sb_len"] = json!(self.sb_len);
        v["sb_err"] = json!(self.sb_err);
        v["rec_on"] = json!(self.rec.is_some());
        v["rec_busy"] = json!(self.rec_busy);
        v["rec_ms"] = json!(self.rec_t.map(|t| t.elapsed().as_millis() as u64).unwrap_or(0));
        v["pend"] = self.pend.as_ref().map(|(f, s)| json!({"file": f, "secs": s})).unwrap_or(Value::Null);
        v["ask"] = json!(self.ask_until.is_some());
        self.js(format!("ST({v})"));
    }

    // ---------- الاتصال ----------
    fn close_official(&mut self) {
        if self.closing.is_some_and(|t| t.elapsed() < Duration::from_secs(8)) {
            return;
        }
        self.closing = Some(Instant::now());
        self.dev = None;
        self.set_status(json!({"conn": false, "msg": "closing", "official": true}));
        std::thread::spawn(sys::close_official);
    }
    fn try_connect(&mut self) {
        if sys::official_running() {
            if self.takeover {
                self.close_official();
            } else {
                self.set_status(json!({"conn": false, "msg": "official", "official": true}));
            }
            return;
        }
        let api = match tusb::api() {
            Ok(a) => a,
            Err(_) => {
                self.set_status(json!({"conn": false, "msg": "driver"}));
                return;
            }
        };
        let list = api.devices();
        let Some(f) = list.iter().find(|d| d.pid == tusb::PID_MINI || d.pid == tusb::PID_FULL).or(list.first()) else {
            self.set_status(json!({"conn": false, "msg": "nodevice"}));
            return;
        };
        let tx = std::sync::Mutex::new(self.tx.clone());
        match Dev::connect(f, Box::new(move |input| {
            let _ = tx.lock().unwrap().send(if input { Msg::Input } else { Msg::Lost });
        })) {
            Ok(d) => {
                let mini = d.mini;
                let fw = d.fw;
                self.feat = if mini {
                    Feat { anim: d.fw_at_least([1, 1, 8, 0]), submix: d.fw_at_least([1, 2, 0, 46]), mix2: d.fw_at_least([1, 3, 0, 0]) }
                } else {
                    Feat { anim: d.fw_at_least([1, 3, 40, 0]), submix: d.fw_at_least([1, 4, 2, 107]), mix2: d.fw_at_least([1, 5, 0, 0]) }
                };
                let info = json!({"conn": true, "msg": "ok", "mini": mini, "serial": d.serial, "made": d.made, "model": d.model,
                    "fw": format!("{}.{}.{}.{}", fw[0], fw[1], fw[2], fw[3]), "drv": api.driver_version(), "anim": self.feat.anim, "mix2": self.feat.mix2});
                self.dev = Some(d);
                self.pressed = 0;
                self.seen = [None; 4];
                // الميني فيدراته مو مموترة: موقع الفيدر الحقيقي هو الصوت اللي تسمعه، فناخذه بدل القيمة المحفوظة
                if let Some(d) = self.dev.as_mut() {
                    if let Ok((p, v)) = d.buttons() {
                        self.pressed = p;
                        self.seen = [Some(v[0]), Some(v[1]), Some(v[2]), Some(v[3])];
                        if mini {
                            for f in 0..4 {
                                let ch = self.st.faders[f].ch;
                                self.st.vol[ch] = v[f];
                            }
                        }
                    }
                }
                if let Err(e) = self.apply_all() {
                    self.lost(&e);
                    return;
                }
                self.set_status(info);
                if self.fx_on && self.voice.is_none() {
                    self.fx_start();
                }
                self.push_state();
            }
            Err(e) => {
                self.last_err = e.clone();
                self.set_status(json!({"conn": false, "msg": "error", "err": e}));
            }
        }
    }
    fn lost(&mut self, why: &str) {
        if self.voice.is_some() {
            self.voice = None;
            self.fx_live = false;
            self.fx_retry = Some(Instant::now() + Duration::from_secs(2));
        }
        if self.dev.take().is_some() {
            self.last_err = why.to_string();
            self.set_status(json!({"conn": false, "msg": "lost", "err": why}));
        }
    }
    fn dev(&mut self) -> R<&mut Dev> {
        self.dev.as_mut().ok_or_else(|| "nodev".to_string())
    }
    fn guard(&mut self, r: R) {
        if let Err(e) = r {
            if e != "nodev" {
                self.lost(&e);
            }
        }
    }

    // ---------- تطبيق كل الإعدادات ----------
    fn apply_all(&mut self) -> R {
        for f in 0..4 {
            let ch = self.st.faders[f].ch;
            self.dev()?.set_fader(f, ch)?;
        }
        for ch in 0..11 {
            if ch == MIC {
                continue;
            }
            let m = self.fader_of(ch).map(|f| self.fader_mutes_channel(f)).unwrap_or(false);
            self.dev()?.set_muted(ch, m)?;
        }
        self.mic_state()?;
        // السماعات واللاين أوت أول لو بتنزل، عشان ما يطلع صوت عالي لحظة التحميل
        let order = [HEADPHONES, LINEOUT, MIC, LINEIN, CONSOLE, SYSTEM, GAME, CHAT, SAMPLE, MUSIC, MICMON];
        for ch in order {
            let v = self.st.vol[ch];
            self.dev()?.set_volume(ch, v)?;
        }
        if self.feat.submix {
            // كل المخارج على المكسة A (بدون مكسة ثانية) والسماعات تراقب A
            let n = if self.feat.mix2 { 5 } else { 4 };
            let mut a = vec![0xFFu8; n];
            let b = vec![0xFFu8; n];
            let outs: &[u8] = if self.feat.mix2 { &[1, 2, 3, 4, 5] } else { &[1, 2, 3, 4] };
            for (i, o) in outs.iter().enumerate() {
                a[i] = o * 2;
            }
            let mixes = [a, b].concat();
            self.dev()?.set_mixes(&mixes)?;
            self.dev()?.set_monitored(0)?;
            let v = self.st.vol[MICMON];
            self.dev()?.set_volume(MICMON, v)?;
        }
        self.lighting()?;
        for i in 0..8 {
            self.route(i)?;
        }
        self.mic_all()?;
        if self.fx_live {
            self.fx_routes()?;
        }
        Ok(())
    }

    // ---------- الإضاءة ----------
    fn look(&self) -> Look {
        let s = &self.st;
        let b = |x: &String| if s.bright { boost(x) } else { x.clone() };
        let f4 = |g: &dyn Fn(&crate::state::Fader) -> &String| [b(g(&s.faders[0])), b(g(&s.faders[1])), b(g(&s.faders[2])), b(g(&s.faders[3]))];
        Look {
            top: f4(&|f| &f.top),
            bottom: f4(&|f| &f.bottom),
            on: f4(&|f| &f.on),
            off: f4(&|f| &f.off),
            bleep: [b(&s.bleep.on), b(&s.bleep.off)],
            cough: [b(&s.cough.con), b(&s.cough.coff)],
            accent: [b(&s.accent[0]), b(&s.accent[1])],
            global: [b(&s.global[0]), b(&s.global[1])],
        }
    }
    /// إطار من الحركات اللي يسويها البرنامج نفسه (نبض، دوران، موجة...)
    fn soft_look(&self, t: f32) -> Look {
        let mut l = self.look();
        let x = t * (0.25 + self.st.anim.speed as f32 / 100.0 * 1.75);
        match self.st.anim.mode {
            10 => {
                let k = 0.12 + 0.88 * (0.5 - 0.5 * (std::f32::consts::TAU * x / 3.0).cos());
                for a in [&mut l.top, &mut l.bottom, &mut l.on, &mut l.off] {
                    for c in a.iter_mut() {
                        *c = scale_hex(c, k);
                    }
                }
                for a in [&mut l.bleep, &mut l.cough, &mut l.accent, &mut l.global] {
                    for c in a.iter_mut() {
                        *c = scale_hex(c, k);
                    }
                }
            }
            11 | 12 | 15 | 14 => {
                let m = self.st.anim.mode;
                let pair = |i: usize| -> (String, String) {
                    let f = i as f32;
                    match m {
                        11 => {
                            let h = x * 60.0;
                            (hsv(h, 1.0, 1.0), hsv(h + 50.0, 1.0, 1.0))
                        }
                        12 => {
                            let h = x * 90.0 + f * 55.0;
                            (hsv(h, 1.0, 1.0), hsv(h + 70.0, 1.0, 1.0))
                        }
                        15 => (hsv(205.0 + 75.0 * (x * 0.9 + f * 0.8).sin(), 0.85, 1.0), hsv(150.0 + 50.0 * (x * 0.7 + f * 1.1 + 2.0).sin(), 0.9, 1.0)),
                        _ => {
                            let n = 0.55 + 0.225 * (x * 7.3 + f * 1.7).sin() + 0.225 * (x * 12.7 + f * 2.9).sin();
                            (scale_hex("ffa000", n), scale_hex("ff2000", 0.6 + 0.4 * n))
                        }
                    }
                };
                for f in 0..4 {
                    let (a, b) = pair(f);
                    l.top[f] = a.clone();
                    l.bottom[f] = b.clone();
                    l.on[f] = a;
                    l.off[f] = b;
                }
                let (a, b) = pair(4);
                l.bleep = [a, b];
                let (a, b) = pair(5);
                l.cough = [a, b];
                let (a, b) = pair(6);
                l.global[0] = a;
                l.accent[0] = b;
            }
            13 => {
                let blink = (x * 8.0).floor() as i64 % 2 == 0;
                let side = (x * 2.0).floor() as i64 % 2 == 0;
                let col = |left: bool| if left == side { "ff0000" } else { "0030ff" };
                let lit = |c: &str| if blink { c.to_string() } else { "000000".to_string() };
                for f in 0..4 {
                    let c = lit(col(f < 2));
                    l.top[f] = c.clone();
                    l.bottom[f] = c.clone();
                    l.on[f] = c.clone();
                    l.off[f] = c;
                }
                l.bleep = [lit(col(true)), lit(col(true))];
                l.cough = [lit(col(false)), lit(col(false))];
                l.global[0] = col(true).to_string();
                l.accent[0] = lit("ffffff");
            }
            _ => {}
        }
        l
    }
    fn colour_map(&self) -> Vec<u8> {
        self.colour_map_of(&self.look())
    }
    fn colour_map_of(&self, l: &Look) -> Vec<u8> {
        let new = self.feat.anim;
        let mut m = vec![0u8; 520];
        let mut put = |start: usize, idx: usize, hex: &str| {
            let p = start * 4 + idx * 4;
            m[p..p + 4].copy_from_slice(&hexc(hex));
        };
        for f in 0..4 {
            put([12, 14, 16, 18][f], 0, &l.on[f]);
            put([12, 14, 16, 18][f], 1, &l.off[f]);
            let meter = if new { [20, 34, 48, 62][f] } else { [20, 22, 24, 26][f] };
            // الميني يطفي إضاءة الفيدر لما تكون القناة مكتومة بالكامل
            let dark = self.fader_mutes_channel(f);
            put(meter, 0, if dark { "000000" } else { &l.top[f] });
            put(meter, 1, if dark { "000000" } else { &l.bottom[f] });
        }
        let (bl, co) = if new { (126, 128) } else { (78, 80) };
        put(bl, 0, &l.bleep[0]);
        put(bl, 1, &l.bleep[1]);
        put(co, 0, &l.cough[0]);
        put(co, 1, &l.cough[1]);
        put(10, 0, &l.accent[0]);
        put(10, 1, &l.accent[1]);
        put(8, 0, &l.global[0]);
        put(8, 1, &l.global[1]);
        m.truncate(if new { 520 } else { 328 });
        m
    }
    fn button_states(&self) -> [u8; 24] {
        let st = |on: bool, blink: bool, offs: u8| -> u8 {
            if blink {
                3
            } else if on {
                1
            } else {
                match offs {
                    1 => 0,
                    2 => 4,
                    _ => 2,
                }
            }
        };
        let mut a = [2u8; 24];
        for f in 0..4 {
            let fd = &self.st.faders[f];
            a[B_MUTE[f] as usize] = st(fd.muted || fd.all, fd.all, fd.offs);
        }
        a[B_BLEEP as usize] = st(self.bleep_on, false, self.st.bleep.offs);
        let c = &self.st.cough;
        a[B_COUGH as usize] = st(c.on || c.all, c.all, c.offs);
        a
    }
    fn buttons(&mut self) -> R {
        let b = self.button_states();
        self.dev()?.set_buttons(&b)
    }
    fn colours(&mut self) -> R {
        let m = self.colour_map();
        self.dev()?.set_colours(&m)
    }
    fn lighting(&mut self) -> R {
        self.colours()?;
        if self.feat.anim {
            let a = self.st.anim.clone();
            let hw = if a.mode >= 10 { 5 } else { a.mode };
            self.dev()?.set_animation(hw != 5, hw, a.m1, a.m2, a.wf)?;
            if matches!(hw, 3 | 4 | 5) {
                self.colours()?;
            }
        }
        for f in 0..4 {
            let s = self.st.faders[f].style;
            self.dev()?.set_display(f, s == 1 || s == 3, s == 2 || s == 3)?;
        }
        self.buttons()
    }

    // ---------- التوجيه والكتم ----------
    fn fader_of(&self, ch: usize) -> Option<usize> {
        self.st.faders.iter().position(|f| f.ch == ch)
    }
    /// وظيفة الكتم الفعلية: القنوات اللي ما لها توجيه (سماعات/لاين أوت) تنكتم بالكامل دايم
    fn eff_fn(&self, f: usize) -> u8 {
        let fd = &self.st.faders[f];
        if input_of(fd.ch).is_none() {
            0
        } else {
            fd.mfn
        }
    }
    fn fader_mutes_channel(&self, f: usize) -> bool {
        let fd = &self.st.faders[f];
        fd.all || (fd.muted && self.eff_fn(f) == 0)
    }
    fn cough_mutes_mic(&self) -> bool {
        let c = &self.st.cough;
        c.all || (c.on && c.mfn == 0)
    }
    fn mic_muted(&self) -> bool {
        self.cough_mutes_mic() || self.fader_of(MIC).is_some_and(|f| self.fader_mutes_channel(f))
    }
    fn mic_state(&mut self) -> R {
        let m = self.mic_muted();
        self.dev()?.set_muted(MIC, m)?;
        self.dev()?.set_effects(&[(0x0158, m as i32)])
    }
    fn transient(r: &mut [bool; 6], muted: bool, all: bool, mfn: u8, is_mic: bool) {
        if !muted || all || mfn == 0 {
            if is_mic && (all || (muted && mfn == 0)) {
                *r = [false; 6];
            }
            return;
        }
        match mfn {
            1 => r[1] = false,
            2 => r[2] = false,
            3 => r[0] = false,
            4 => r[4] = false,
            5 => r[5] = false,
            6 => {
                r[1] = false;
                r[5] = false
            }
            _ => {}
        }
    }
    /// التوجيه بعد مغيّر الصوت: المايك يروح للسامبلر بس، والسامبل (الصوت المتغير) ياخذ مكان المايك
    fn route_fx(&self, i: usize) -> [bool; 6] {
        if !self.fx_live {
            return self.route_bits(i);
        }
        // وضع تجربة (نسخة المطور بس): المايك يمشي عادي ونسخة منه للسامبلر، والصوت المتغير ما يروح لأي مكان
        #[cfg(debug_assertions)]
        if std::env::var("WXLR_FXTAP").is_ok() {
            let mut r = if i == 7 { [false; 6] } else { self.route_bits(i) };
            if i == 0 {
                r[3] = true;
            } else if i != 7 {
                r[3] = false;
            }
            return r;
        }
        match i {
            0 => {
                let mut r = [false; 6];
                r[3] = true;
                r
            }
            7 => {
                let mut r = self.route_bits(0);
                r[3] = false;
                r
            }
            _ => {
                let mut r = self.route_bits(i);
                r[3] = false;
                r
            }
        }
    }
    fn route(&mut self, i: usize) -> R {
        self.send_route(i)?;
        if i == 0 && self.fx_live {
            self.send_route(7)?;
        }
        Ok(())
    }
    fn send_route(&mut self, i: usize) -> R {
        let r = self.route_fx(i);
        let len = if self.feat.mix2 { 26 } else { 22 };
        let (mut l, mut rr) = (vec![0u8; len], vec![0u8; len]);
        for o in 0..6 {
            if r[o] && OUT_POS[o].1 < len {
                l[OUT_POS[o].0] = 0x20;
                rr[OUT_POS[o].1] = 0x20;
            }
        }
        let (a, b) = IN_ID[i];
        self.dev()?.set_routing(a, &l)?;
        self.dev()?.set_routing(b, &rr)
    }
    fn route_bits(&self, i: usize) -> [bool; 6] {
        let mut r = self.st.route[i];
        if !self.feat.mix2 {
            r[5] = false;
        }
        let ch = IN_CH[i];
        if i == 0 && self.mic_test {
            r[0] = true;
        }
        if self.st.monitor > 0 && (self.st.monitor as usize) < 6 {
            r[0] = r[self.st.monitor as usize] || (i == 0 && self.mic_test);
        }
        for f in 0..4 {
            if self.st.faders[f].ch == ch {
                let fd = &self.st.faders[f];
                let (m, a, mf) = (fd.muted, fd.all, self.eff_fn(f));
                Self::transient(&mut r, m, a, mf, ch == MIC);
            }
        }
        if ch == MIC {
            let c = &self.st.cough;
            let (m, a, mf) = (c.on, c.all, c.mfn);
            Self::transient(&mut r, m, a, mf, true);
        }
        if !self.feat.mix2 {
            r[5] = false;
        }
        r
    }

    // ---------- مغيّر الصوت ----------
    fn fx_start(&mut self) {
        self.fx_id = self.fx_id.wrapping_add(1);
        self.fx_err.clear();
        self.voice = Some(Voice::start(self.fx_id, self.st.fx.clone(), self.tx.clone()));
    }
    fn fx_stop(&mut self) {
        let was = self.fx_live;
        self.fx_live = false;
        if was && self.dev.is_some() {
            let r = self.fx_routes();
            self.guard(r);
        }
        self.voice = None;
        self.sb_mon_sync();
    }
    fn fx_routes(&mut self) -> R {
        for i in 0..8 {
            self.send_route(i)?;
        }
        // السامبل كامل وقت التغيير عشان صوتك يطلع بنفس مستواه
        let v = if self.fx_live { 255 } else { self.st.vol[SAMPLE] };
        self.dev()?.set_volume(SAMPLE, v)?;
        if self.fx_live {
            self.dev()?.set_muted(SAMPLE, false)?;
        } else {
            let m = self.fader_of(SAMPLE).map(|f| self.fader_mutes_channel(f)).unwrap_or(false);
            self.dev()?.set_muted(SAMPLE, m)?;
        }
        Ok(())
    }
    fn fx_msg(&mut self, id: u32, r: Option<String>) {
        if id != self.fx_id || self.voice.is_none() {
            return;
        }
        match r {
            None => {
                if !self.fx_on {
                    self.voice = None;
                    return;
                }
                self.fx_live = true;
                self.fx_err.clear();
                if self.dev.is_some() {
                    let r = self.fx_routes();
                    self.guard(r);
                }
                self.sb_mon_sync();
            }
            Some(why) => {
                let was = self.fx_live;
                self.fx_live = false;
                self.voice = None;
                if self.dev.is_some() {
                    let r = self.fx_routes();
                    self.guard(r);
                }
                self.sb_mon_sync();
                if self.fx_on {
                    if was {
                        // كان شغال ووقف (مثلا الجهاز انفصل): نحاول مرة ثانية بعد شوي
                        self.fx_retry = Some(Instant::now() + Duration::from_secs(2));
                    } else {
                        self.fx_on = false;
                        self.fx_err = if why.is_empty() { "fail".into() } else { why };
                    }
                }
            }
        }
        self.push_state();
    }
    fn fx_toggle(&mut self, on: bool) {
        if on == self.fx_on {
            return;
        }
        self.fx_on = on;
        self.fx_err.clear();
        self.fx_retry = None;
        if on {
            if self.dev.is_some() && self.voice.is_none() {
                self.fx_start();
            }
        } else {
            self.fx_stop();
        }
        self.push_state();
    }

    // ---------- الساوند بورد ----------
    fn sb_dir() -> std::path::PathBuf {
        sys::data().join("sounds")
    }
    fn board(&mut self) -> &Board {
        if self.board.is_none() {
            let b = Board::start(self.tx.clone());
            b.send(Cmd::Vol(self.st.sb.vol as f32 / 100.0));
            b.send(Cmd::Mon(self.sb_mon()));
            for (i, s) in self.st.sb.slots.iter().enumerate() {
                b.send(Cmd::Gain(i, s.gain as f32 / 100.0));
                if !s.file.is_empty() {
                    b.send(Cmd::Load(i, Self::sb_dir().join(&s.file)));
                }
            }
            self.board = Some(b);
        }
        self.board.as_ref().unwrap()
    }
    /// وقت مغيّر الصوت قناة السامبل ما توصل للسماعات، فنحتاج نسخة لك
    fn sb_mon(&self) -> bool {
        self.fx_live && self.st.route[7][0]
    }
    fn sb_mon_sync(&self) {
        if let Some(b) = &self.board {
            b.send(Cmd::Mon(self.sb_mon()));
        }
    }
    fn sb_boot(&mut self) {
        if self.st.sb.slots.is_empty() {
            self.st.sb.slots.push(Slot::default());
        }
        self.st.sb.slots.truncate(SB_MAX);
        self.sb_len = vec![0.0; self.st.sb.slots.len()];
        if self.st.sb.slots.iter().any(|s| !s.file.is_empty()) {
            self.board();
        }
        self.keys_update();
    }
    /// نقول للواجهة أي أزرار تسجلها: الخانات اللي فيها صوت، وكلها وقت سؤال التسجيل
    fn keys_update(&mut self) {
        let filled: Vec<bool> = self.st.sb.slots.iter().map(|s| !s.file.is_empty()).collect();
        let k = (filled, self.ask_until.is_some());
        if self.keys_sent.as_ref() != Some(&k) {
            self.keys_sent = Some(k.clone());
            let _ = self.px.send_event(Ev::SbKeys(k.0, k.1));
        }
    }
    fn sb_used(&self, f: &str) -> bool {
        self.st.sb.slots.iter().any(|s| s.file == f) || self.pend.as_ref().is_some_and(|p| p.0 == f)
    }
    fn sb_forget(&self, f: String) {
        if !f.is_empty() && !f.contains(['/', '\\']) && !self.sb_used(&f) {
            let _ = std::fs::remove_file(Self::sb_dir().join(&f));
        }
    }
    /// أول مرة نحط صوت: نوصل قناة السامبل للسماعات والشات والستريم لو كانت مو موصلة لشي
    fn sb_route_init(&mut self) {
        if self.st.sb.routed {
            return;
        }
        self.st.sb.routed = true;
        if self.st.route[7].iter().all(|x| !x) {
            self.st.route[7] = [true, true, true, false, false, true];
            if self.dev.is_some() {
                let r = self.route(7);
                self.guard(r);
            }
            self.sb_mon_sync();
        }
    }
    fn sb_set(&mut self, i: usize, file: String, name: String) {
        if i >= self.st.sb.slots.len() || file.contains(['/', '\\']) {
            return;
        }
        let old = std::mem::replace(&mut self.st.sb.slots[i].file, file.clone());
        self.st.sb.slots[i].name = name;
        self.sb_forget(old);
        if self.sb_len.len() < self.st.sb.slots.len() {
            self.sb_len.resize(self.st.sb.slots.len(), 0.0);
        }
        self.sb_len[i] = 0.0;
        if file.is_empty() {
            if let Some(b) = &self.board {
                b.send(Cmd::Clear(i));
            }
        } else {
            self.sb_route_init();
            let p = Self::sb_dir().join(&file);
            self.board().send(Cmd::Load(i, p));
        }
        self.keys_update();
        self.mark();
    }
    fn sb_start(&mut self, i: usize) -> bool {
        if self.st.sb.slots.get(i).is_none_or(|s| s.file.is_empty()) {
            return false;
        }
        self.sb_route_init();
        self.board().send(Cmd::Play(i));
        true
    }
    fn rec_toggle(&mut self) {
        if let Some(r) = self.rec.take() {
            // يوقف، والملف يوصل بعد ما ينحفظ
            drop(r);
            self.rec_t = None;
            self.rec_busy = true;
        } else if !self.rec_busy {
            if self.ask_until.take().is_some() {
                self.keys_update();
            }
            self.sb_err.clear();
            self.rec = Some(Rec::start(self.st.sb.src, self.fx_live, Self::sb_dir(), self.tx.clone()));
            self.rec_t = Some(Instant::now());
        }
        self.push_state();
    }
    fn rec_put(&mut self, i: usize) -> bool {
        if i >= self.st.sb.slots.len() {
            return false;
        }
        let Some((f, _)) = self.pend.take() else { return false };
        self.ask_until = None;
        self.sb_set(i, f, String::new());
        self.push_state();
        true
    }
    fn ask_close(&mut self) {
        if self.ask_until.take().is_some() {
            self.keys_update();
            let _ = self.px.send_event(Ev::Osd(json!({"k": "hide"})));
            self.push_state();
        }
    }
    fn sb_msg(&mut self, ev: SbEv) {
        match ev {
            SbEv::Playing(v) => {
                if !v.is_empty() {
                    self.sb_err.clear();
                }
                self.sb_play = v;
            }
            SbEv::Loaded(i, r) => {
                if self.sb_len.len() <= i {
                    self.sb_len.resize(i + 1, 0.0);
                }
                self.sb_len[i] = match r {
                    Ok(s) => s.max(0.01),
                    Err(_) => -1.0,
                };
            }
            SbEv::Err(e) => self.sb_err = e,
            SbEv::Rec(r) => {
                self.rec = None;
                self.rec_t = None;
                self.rec_busy = false;
                match r {
                    Ok((file, secs)) => {
                        if let Some((old, _)) = self.pend.take() {
                            self.sb_forget(old);
                        }
                        self.pend = Some((file, secs));
                        self.ask_until = Some(Instant::now() + ASK);
                        self.keys_update();
                        let slots: Vec<Value> = self.st.sb.slots.iter().enumerate().map(|(i, s)| json!({"i": i, "name": s.name, "has": !s.file.is_empty()})).collect();
                        let _ = self.px.send_event(Ev::Osd(json!({"k": "recq", "secs": secs, "slots": slots})));
                    }
                    Err(e) => {
                        self.sb_err = format!("rec_{e}");
                        let _ = self.px.send_event(Ev::Osd(json!({"k": "recerr", "why": e})));
                    }
                }
            }
        }
        self.push_state();
    }

    fn fader_mute(&mut self, f: usize, held: bool) -> R {
        let (mx, ma) = (self.st.faders[f].muted, self.st.faders[f].all);
        let mf = self.eff_fn(f);
        if held || (!mx && mf == 0) {
            if held && ma {
                return Ok(());
            }
            self.mute_all(f, held)?;
        }
        if !held && mx {
            self.unmute(f)?;
        }
        if !held && !mx && mf != 0 {
            self.st.faders[f].muted = true;
            if let Some(i) = input_of(self.st.faders[f].ch) {
                self.route(i)?;
            }
        }
        self.buttons()?;
        self.mark();
        Ok(())
    }
    fn mute_all(&mut self, f: usize, blink: bool) -> R {
        let ch = self.st.faders[f].ch;
        let already = self.fader_mutes_channel(f);
        self.st.faders[f].muted = true;
        if blink {
            self.st.faders[f].all = true;
        }
        if !already {
            if ch == MIC {
                self.mic_state()?;
            } else {
                self.dev()?.set_muted(ch, true)?;
            }
        }
        self.colours()?;
        if ch == MIC || ch == CHAT {
            self.route(0)?;
        }
        if let Some(i) = input_of(ch) {
            self.route(i)?;
        }
        Ok(())
    }
    fn unmute(&mut self, f: usize) -> R {
        let ch = self.st.faders[f].ch;
        let was_full = self.fader_mutes_channel(f);
        self.st.faders[f].muted = false;
        self.st.faders[f].all = false;
        if was_full {
            if ch == MIC {
                self.mic_state()?;
            } else {
                self.dev()?.set_muted(ch, false)?;
            }
            self.colours()?;
            if ch == CHAT {
                self.route(0)?;
            }
        }
        if let Some(i) = input_of(ch) {
            self.route(i)?;
        }
        Ok(())
    }

    fn cough_apply(&mut self) -> R {
        self.mic_state()?;
        self.route(0)?;
        self.buttons()?;
        self.mark();
        Ok(())
    }
    fn cough_down(&mut self) -> R {
        if self.st.cough.toggle {
            return Ok(());
        }
        self.st.cough.on = true;
        self.cough_apply()
    }
    fn cough_hold(&mut self) -> R {
        if !self.st.cough.toggle {
            return Ok(());
        }
        self.st.cough.on = true;
        self.st.cough.all = true;
        self.cough_apply()
    }
    fn cough_up(&mut self, held: bool) -> R {
        let c = &mut self.st.cough;
        if c.toggle {
            if held {
                return Ok(());
            }
            if c.on || c.all {
                c.on = false;
                c.all = false;
            } else {
                c.on = true;
            }
        } else {
            c.on = false;
            c.all = false;
        }
        self.cough_apply()
    }

    // ---------- المايك ----------
    fn mic_all(&mut self) -> R {
        let m = self.st.mic.clone();
        let mut gain = [0u8; 4];
        let g = m.gain[m.kind.min(2) as usize].min(72);
        gain[2..4].copy_from_slice(&g.to_le_bytes());
        let atten = GATE_ATTEN[if m.gate.atten > 99 { 25 } else { (m.gate.atten as f32 * 0.24) as usize }];
        let ratio = RATIOS[(m.comp.ratio as usize).min(14)];
        let mut p: Vec<(u32, [u8; 4])> = vec![
            (0x000, [(m.kind == 1) as u8, 0, 0, 0]),
            (0x001 + m.kind.min(2) as u32, gain),
            (0x30200, f32b(m.gate.thr as f32)),
            (0x30400, f32b(m.gate.attack as f32)),
            (0x30600, f32b(m.gate.release as f32)),
            (0x30900, f32b(atten as f32)),
            (0x60200, f32b(m.comp.thr as f32)),
            (0x60300, f32b(ratio)),
            (0x60400, f32b(m.comp.attack as f32)),
            (0x60600, f32b(m.comp.release as f32)),
            (0x60700, f32b(m.comp.makeup as f32)),
            (0x70100, f32b(m.bleep as f32 * 65536.0)),
        ];
        let keys = [(0x40000, 0x40001), (0x40003, 0x40004), (0x40006, 0x40007), (0x50000, 0x50001), (0x50003, 0x50004), (0x50006, 0x50007)];
        for (i, (kf, kg)) in keys.iter().enumerate() {
            p.push((*kf, f32b(m.freq[i])));
            p.push((*kg, f32b(m.eq[i] as f32)));
        }
        self.dev()?.set_mic_params(&p)?;
        let muted = self.mic_muted();
        let fx: Vec<(u32, i32)> = vec![
            (0x000b, m.deess as i32),
            (0x0010, m.gate_mode as i32),
            (0x0011, m.gate.thr as i32),
            (0x0014, m.gate.on as i32),
            (0x0015, atten as i32),
            (0x0016, m.gate.attack as i32),
            (0x0017, m.gate.release as i32),
            (0x013d, m.comp.thr as i32),
            (0x013c, m.comp.ratio as i32),
            (0x013e, m.comp.attack as i32),
            (0x013f, m.comp.release as i32),
            (0x0140, m.comp.makeup as i32),
            (0x0073, m.bleep as i32),
            (0x0158, muted as i32),
        ];
        self.dev()?.set_effects(&fx)
    }

    // ---------- قراءة الجهاز ----------
    fn poll(&mut self) {
        let r = match self.dev.as_mut() {
            Some(d) => d.buttons(),
            None => return,
        };
        let (pressed, vols) = match r {
            Ok(x) => x,
            Err(e) => return self.lost(&e),
        };
        let mut changed = false;
        for f in 0..4 {
            let v = vols[f];
            if self.seen[f] != Some(v) {
                if self.seen[f].is_some() {
                    let ch = self.st.faders[f].ch;
                    if self.st.vol[ch] != v {
                        self.st.vol[ch] = v;
                        changed = true;
                    }
                }
                self.seen[f] = Some(v);
            }
        }
        let down = pressed & !self.pressed;
        let up = self.pressed & !pressed;
        self.pressed = pressed;
        for b in 0..32u32 {
            if down & (1 << b) != 0 {
                self.press_t[b as usize] = Some(Instant::now());
                self.hold_done[b as usize] = false;
                let r = self.on_down(b);
                self.guard(r);
                changed = true;
            }
            if up & (1 << b) != 0 {
                let held = self.hold_done[b as usize];
                self.press_t[b as usize] = None;
                let r = self.on_up(b, held);
                self.guard(r);
                changed = true;
            }
        }
        if changed {
            self.mark();
        }
    }
    fn holds(&mut self) {
        for b in 0..32usize {
            if let Some(t) = self.press_t[b] {
                if !self.hold_done[b] && t.elapsed() >= HOLD {
                    self.hold_done[b] = true;
                    let r = self.on_hold(b as u32);
                    self.guard(r);
                }
            }
        }
    }
    fn on_down(&mut self, b: u32) -> R {
        match b {
            B_COUGH => self.cough_down(),
            B_BLEEP => {
                self.bleep_on = true;
                self.buttons()
            }
            _ => Ok(()),
        }
    }
    fn on_hold(&mut self, b: u32) -> R {
        if let Some(f) = B_MUTE.iter().position(|&x| x == b) {
            return self.fader_mute(f, true);
        }
        if b == B_COUGH {
            return self.cough_hold();
        }
        Ok(())
    }
    fn on_up(&mut self, b: u32, held: bool) -> R {
        if let Some(f) = B_MUTE.iter().position(|&x| x == b) {
            if !held {
                return self.fader_mute(f, false);
            }
            return Ok(());
        }
        match b {
            B_COUGH => self.cough_up(held),
            B_BLEEP => {
                self.bleep_on = false;
                self.buttons()
            }
            _ => Ok(()),
        }
    }
    fn levels(&mut self) {
        let Some(d) = self.dev.as_mut() else { return };
        match d.mic_level() {
            Ok(l) => {
                self.level = l;
                let fx = self.voice.as_ref().filter(|_| self.fx_live).map(|v| v.peak_db()).unwrap_or(-72.0);
                self.js(format!("LV({:.1},{:.1})", l, fx));
            }
            Err(e) => self.lost(&e),
        }
    }

    // ---------- أوامر الواجهة ----------
    fn ui(&mut self, m: Value) {
        let r = self.ui_inner(&m);
        self.guard(r);
        self.mark();
    }
    fn ui_inner(&mut self, m: &Value) -> R {
        let t = m["t"].as_str().unwrap_or("");
        let u = |k: &str| m[k].as_u64().unwrap_or(0) as usize;
        let s = |k: &str| m[k].as_str().unwrap_or("").to_string();
        let connected = self.dev.is_some();
        match t {
            "cfgdev" => {
                self.takeover = m["takeover"].as_bool().unwrap_or(self.takeover);
                self.step = m["step"].as_u64().unwrap_or(self.step as u64).clamp(1, 50) as u8;
            }
            "takeover" => self.close_official(),
            "retry" => {
                self.dev = None;
                self.set_status(json!({"conn": false, "msg": "search"}));
            }
            "vol" => {
                let ch = u("ch").min(10);
                let v = m["v"].as_u64().unwrap_or(0).min(255) as u8;
                self.st.vol[ch] = v;
                if connected && !(self.fx_live && ch == SAMPLE) {
                    self.dev()?.set_volume(ch, v)?;
                }
            }
            "assign" => {
                let (f, ch) = (u("f").min(3), u("ch").min(10));
                self.assign(f, ch)?;
            }
            "mute" => {
                if connected {
                    self.fader_mute(u("f").min(3), m["hold"].as_bool().unwrap_or(false))?;
                } else {
                    let fd = &mut self.st.faders[u("f").min(3)];
                    fd.muted = !(fd.muted || fd.all);
                    fd.all = false;
                }
            }
            "mutefn" => {
                let f = u("f").min(3);
                let was = (self.st.faders[f].muted, self.st.faders[f].all);
                if connected && (was.0 || was.1) {
                    self.unmute(f)?;
                }
                self.st.faders[f].mfn = (u("v") as u8).min(6);
                if connected {
                    self.buttons()?;
                }
            }
            "cough" => {
                let c = &mut self.st.cough;
                if c.on || c.all {
                    c.on = false;
                    c.all = false;
                } else {
                    c.on = true;
                }
                if connected {
                    self.cough_apply()?;
                }
            }
            "coughcfg" => {
                if let Some(v) = m["toggle"].as_bool() {
                    self.st.cough.toggle = v;
                    self.st.cough.on = false;
                    self.st.cough.all = false;
                }
                if let Some(v) = m["fn"].as_u64() {
                    self.st.cough.mfn = (v as u8).min(6);
                }
                if connected {
                    self.cough_apply()?;
                }
            }
            "route" => {
                let (i, o) = (u("i").min(7), u("o").min(5));
                self.st.route[i][o] = m["v"].as_bool().unwrap_or(false);
                if i == 7 {
                    self.st.sb.routed = true;
                    self.sb_mon_sync();
                }
                if connected {
                    self.route(i)?;
                }
            }
            "monitor" => {
                self.st.monitor = (u("v") as u8).min(5);
                if connected {
                    for i in 0..8 {
                        self.route(i)?;
                    }
                }
            }
            "mictest" => {
                self.mic_test = m["v"].as_bool().unwrap_or(false);
                if connected {
                    self.route(0)?;
                }
            }
            "fx" => self.fx_toggle(m["on"].as_bool().unwrap_or(false)),
            "fxset" => {
                if let Ok(f) = serde_json::from_value::<Fx>(m["v"].clone()) {
                    self.st.fx = f.clamped();
                    if let Some(v) = &self.voice {
                        v.set(&self.st.fx);
                    }
                    self.save_at = Some(Instant::now() + Duration::from_millis(900));
                }
            }
            "mic" => {
                self.mic_set(&s("k"), &m["v"]);
                if connected {
                    self.mic_all()?;
                }
            }
            "light" => {
                self.light_set(&s("k"), &m["v"]);
                if connected {
                    self.lighting()?;
                }
            }
            "act" => self.action(&s("a"))?,
            "sbplay" => {
                self.sb_start(u("i"));
            }
            "sbstop" => {
                if let Some(b) = &self.board {
                    b.send(Cmd::StopAll);
                }
            }
            "sbfile" => self.sb_set(u("i"), s("file"), s("name").chars().take(40).collect()),
            "sbclear" => self.sb_set(u("i"), String::new(), String::new()),
            "sbname" => {
                if let Some(x) = self.st.sb.slots.get_mut(u("i")) {
                    x.name = s("v").trim().chars().take(40).collect();
                }
            }
            "sbgain" => {
                let (i, g) = (u("i"), u("v").min(200) as u8);
                if let Some(x) = self.st.sb.slots.get_mut(i) {
                    x.gain = g;
                }
                if let Some(b) = &self.board {
                    b.send(Cmd::Gain(i, g as f32 / 100.0));
                }
            }
            "sbvol" => {
                self.st.sb.vol = u("v").min(100) as u8;
                if let Some(b) = &self.board {
                    b.send(Cmd::Vol(self.st.sb.vol as f32 / 100.0));
                }
            }
            "sbadd" => {
                if self.st.sb.slots.len() < SB_MAX {
                    self.st.sb.slots.push(Slot::default());
                    self.sb_len.resize(self.st.sb.slots.len(), 0.0);
                    if let Some(b) = &self.board {
                        b.send(Cmd::Gain(self.st.sb.slots.len() - 1, 1.0));
                    }
                    self.keys_update();
                }
            }
            "sbdel" => {
                if self.st.sb.slots.len() > 1 {
                    let i = self.st.sb.slots.len() - 1;
                    self.sb_set(i, String::new(), String::new());
                    self.st.sb.slots.pop();
                    self.sb_len.truncate(self.st.sb.slots.len());
                    self.keys_update();
                }
            }
            "sbhear" => {
                let o = match s("o").as_str() {
                    "me" => 0,
                    "stream" => 1,
                    "chat" => 2,
                    _ => return Ok(()),
                };
                let v = m["v"].as_bool().unwrap_or(false);
                self.st.route[7][o] = v;
                if o == 1 {
                    self.st.route[7][5] = v;
                }
                self.st.sb.routed = true;
                self.sb_mon_sync();
                if connected {
                    self.route(7)?;
                }
            }
            "rec" => self.rec_toggle(),
            "recsrc" => self.st.sb.src = (u("v") as u8).min(2),
            "recput" => {
                self.rec_put(u("i"));
            }
            "recask" => self.ask_close(),
            "recdrop" => {
                if let Some((f, _)) = self.pend.take() {
                    self.sb_forget(f);
                }
                self.ask_close();
            }
            "scene_save" => {
                let id = format!("s{:x}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0));
                let sc = Scene {
                    id,
                    name: s("name").chars().take(32).collect(),
                    vol: self.st.vol.to_vec(),
                    route: self.st.route.to_vec(),
                    mutes: self.st.faders.iter().map(|f| (f.muted, f.all)).collect(),
                    cough: (self.st.cough.on, self.st.cough.all),
                };
                self.st.scenes.push(sc);
            }
            "scene_del" => {
                let id = s("id");
                self.st.scenes.retain(|x| x.id != id);
            }
            "scene_rename" => {
                let (id, name) = (s("id"), s("name").chars().take(32).collect::<String>());
                if let Some(x) = self.st.scenes.iter_mut().find(|x| x.id == id) {
                    x.name = name;
                }
            }
            "scene" => self.scene(&s("id"))?,
            "import" => {
                let (pdir, mdir, _, _) = official_dirs();
                let mut st = self.st.clone();
                let p = s("p");
                let mic = s("mic");
                if !p.is_empty() {
                    st.import_profile(&pdir.join(&p))?;
                }
                if !mic.is_empty() {
                    st.import_mic(&mdir.join(&mic))?;
                }
                st.scenes = self.st.scenes.clone();
                self.st = st;
                self.adopt_faders();
                if connected {
                    self.apply_all()?;
                }
                self.js("TOAST('imported')".into());
            }
            "reset_state" => {
                let scenes = self.st.scenes.clone();
                self.st = State::from_official().unwrap_or_default();
                self.st.scenes = scenes;
                self.adopt_faders();
                if connected {
                    self.apply_all()?;
                }
            }
            "reapply" => {
                if connected {
                    self.apply_all()?;
                }
            }
            "push" => {
                self.push_state();
                self.js(format!("DEV({})", self.status));
            }
            _ => {}
        }
        Ok(())
    }

    fn assign(&mut self, f: usize, ch: usize) -> R {
        let old = self.st.faders[f].ch;
        let connected = self.dev.is_some();
        if old == ch {
            if connected {
                self.dev()?.set_fader(f, ch)?;
            }
            return Ok(());
        }
        if let Some(g) = self.fader_of(ch) {
            // تبديل: القناتين يتبادلون الفيدرات ومعهم إعدادات الكتم
            let (a, b) = (self.st.faders[f].clone(), self.st.faders[g].clone());
            let fa = &mut self.st.faders[f];
            fa.ch = b.ch;
            fa.mfn = b.mfn;
            fa.muted = b.muted;
            fa.all = b.all;
            let fb = &mut self.st.faders[g];
            fb.ch = a.ch;
            fb.mfn = a.mfn;
            fb.muted = a.muted;
            fb.all = a.all;
            if connected {
                self.dev()?.set_fader(f, ch)?;
                self.dev()?.set_fader(g, old)?;
            }
            self.seen[g] = None;
        } else {
            if connected {
                self.unmute(f)?;
            } else {
                self.st.faders[f].muted = false;
                self.st.faders[f].all = false;
            }
            self.st.faders[f].ch = ch;
            if connected {
                self.dev()?.set_fader(f, ch)?;
                let v = self.st.vol[old];
                self.dev()?.set_volume(old, v)?;
                let v = self.st.vol[ch];
                self.dev()?.set_volume(ch, v)?;
            }
        }
        self.seen[f] = None;
        if connected {
            self.colours()?;
            self.buttons()?;
            for i in 0..8 {
                self.route(i)?;
            }
        }
        Ok(())
    }

    fn scene(&mut self, id: &str) -> R {
        let Some(sc) = self.st.scenes.iter().find(|x| x.id == id).cloned() else { return Ok(()) };
        let connected = self.dev.is_some();
        let (old_route, old_m, old_c) = (self.st.route, self.st.faders.iter().map(|f| (f.muted, f.all)).collect::<Vec<_>>(), (self.st.cough.on, self.st.cough.all));
        let old_full: Vec<bool> = (0..4).map(|f| self.fader_mutes_channel(f)).collect();
        for (ch, v) in sc.vol.iter().enumerate().take(11) {
            if self.st.vol[ch] != *v {
                self.st.vol[ch] = *v;
                if connected {
                    self.dev()?.set_volume(ch, *v)?;
                }
            }
        }
        for (i, r) in sc.route.iter().enumerate().take(8) {
            self.st.route[i] = *r;
        }
        for (f, (m, a)) in sc.mutes.iter().enumerate().take(4) {
            self.st.faders[f].muted = *m;
            self.st.faders[f].all = *a;
        }
        self.st.cough.on = sc.cough.0;
        self.st.cough.all = sc.cough.1;
        if connected {
            let mutes_changed = old_m != self.st.faders.iter().map(|f| (f.muted, f.all)).collect::<Vec<_>>() || old_c != (self.st.cough.on, self.st.cough.all);
            if mutes_changed {
                for f in 0..4 {
                    let ch = self.st.faders[f].ch;
                    let full = self.fader_mutes_channel(f);
                    if ch != MIC && full != old_full[f] {
                        self.dev()?.set_muted(ch, full)?;
                    }
                }
                self.mic_state()?;
                self.colours()?;
                self.buttons()?;
            }
            for i in 0..8 {
                if mutes_changed || old_route[i] != self.st.route[i] {
                    self.route(i)?;
                }
            }
        }
        // الفيدرات الحقيقية ترجع تتحكم أول ما تتحرك
        Ok(())
    }

    /// الميني فيدراته مو مموترة: نخلي صوت قنوات الفيدرات على موقعها الحقيقي
    fn adopt_faders(&mut self) {
        if self.status["mini"].as_bool() != Some(true) {
            return;
        }
        for f in 0..4 {
            if let Some(v) = self.seen[f] {
                let ch = self.st.faders[f].ch;
                self.st.vol[ch] = v;
            }
        }
    }

    /// أوامر الاختصارات
    fn action(&mut self, a: &str) -> R {
        let step = ((self.step as f32 / 100.0) * 255.0).round().max(1.0) as i32;
        let parts: Vec<&str> = a.split(':').collect();
        let connected = self.dev.is_some();
        let ch_of = |k: &str| CH_KEYS.iter().position(|x| *x == k);
        let mut osd: Option<Value> = None;
        match parts.as_slice() {
            ["up", k] | ["down", k] => {
                if let Some(ch) = ch_of(k) {
                    let d = if parts[0] == "up" { step } else { -step };
                    let v = (self.st.vol[ch] as i32 + d).clamp(0, 255) as u8;
                    self.st.vol[ch] = v;
                    if connected {
                        self.dev()?.set_volume(ch, v)?;
                    }
                    osd = Some(json!({"k": k, "v": v}));
                }
            }
            ["mute", k] => {
                if let Some(ch) = ch_of(k) {
                    if let Some(f) = self.fader_of(ch) {
                        if connected {
                            self.fader_mute(f, false)?;
                        }
                        let fd = &self.st.faders[f];
                        osd = Some(json!({"k": k, "v": self.st.vol[ch], "off": fd.muted || fd.all}));
                    }
                }
            }
            ["cough"] => {
                self.ui_inner(&json!({"t": "cough"}))?;
                osd = Some(json!({"k": "mic", "v": self.st.vol[MIC], "off": self.st.cough.on || self.st.cough.all}));
            }
            ["fx"] => {
                let on = !self.fx_on;
                self.fx_toggle(on);
                osd = Some(json!({"k": "fx", "off": !on}));
            }
            ["mictest"] => {
                self.mic_test = !self.mic_test;
                if connected {
                    self.route(0)?;
                }
                osd = Some(json!({"k": "mictest", "off": !self.mic_test}));
            }
            ["monitor"] => {
                self.st.monitor = if self.st.monitor == 0 { 1 } else { 0 };
                if connected {
                    for i in 0..8 {
                        self.route(i)?;
                    }
                }
                osd = Some(json!({"k": "monitor", "off": self.st.monitor == 0}));
            }
            ["sb", n] => {
                if let Ok(i) = n.parse::<usize>() {
                    if self.ask_until.is_some() && self.pend.is_some() {
                        if self.rec_put(i) {
                            osd = Some(json!({"k": "recput", "i": i}));
                        }
                    } else {
                        let was = self.sb_play.contains(&i);
                        if self.sb_start(i) {
                            let name = self.st.sb.slots[i].name.clone();
                            osd = Some(json!({"k": "sb", "i": i, "name": name, "off": was}));
                        }
                    }
                }
            }
            ["sbrec"] => {
                self.rec_toggle();
                osd = Some(json!({"k": "rec", "on": self.rec.is_some()}));
            }
            ["sbesc"] => self.ask_close(),
            ["scene", id] => {
                let name = self.st.scenes.iter().find(|x| x.id == *id).map(|x| x.name.clone());
                self.scene(id)?;
                if let Some(n) = name {
                    osd = Some(json!({"k": "scene", "name": n}));
                }
            }
            _ => {}
        }
        if let Some(o) = osd {
            let _ = self.px.send_event(Ev::Osd(o));
        }
        Ok(())
    }

    fn mic_set(&mut self, k: &str, v: &Value) {
        let m = &mut self.st.mic;
        let i = v.as_f64().unwrap_or(0.0);
        let b = v.as_bool().unwrap_or(false);
        match k {
            "kind" => m.kind = (i as u8).min(2),
            "gain" => {
                let kd = m.kind.min(2) as usize;
                m.gain[kd] = i.clamp(0.0, 72.0) as u16;
            }
            "gate.on" => m.gate.on = b,
            "gate.thr" => m.gate.thr = i.clamp(-59.0, 0.0) as i8,
            "gate.atten" => m.gate.atten = i.clamp(0.0, 100.0) as u8,
            "gate.attack" => m.gate.attack = i.clamp(0.0, 45.0) as u8,
            "gate.release" => m.gate.release = i.clamp(0.0, 45.0) as u8,
            "comp.thr" => m.comp.thr = i.clamp(-40.0, 0.0) as i8,
            "comp.ratio" => m.comp.ratio = i.clamp(0.0, 14.0) as u8,
            "comp.attack" => m.comp.attack = i.clamp(0.0, 19.0) as u8,
            "comp.release" => m.comp.release = i.clamp(0.0, 19.0) as u8,
            "comp.makeup" => m.comp.makeup = i.clamp(-6.0, 24.0) as i8,
            "deess" => m.deess = i.clamp(0.0, 100.0) as u8,
            "bleep" => m.bleep = i.clamp(-36.0, 0.0) as i8,
            "eqreset" => m.eq = [0; 6],
            _ => {
                if let Some(n) = k.strip_prefix("eq.").and_then(|x| x.parse::<usize>().ok()).filter(|n| *n < 6) {
                    m.eq[n] = i.clamp(-9.0, 9.0) as i8;
                }
            }
        }
    }

    fn light_set(&mut self, k: &str, v: &Value) {
        let s = v.as_str().unwrap_or("").trim_start_matches('#').to_ascii_lowercase();
        let hex_ok = s.len() == 6 && s.chars().all(|c| c.is_ascii_hexdigit());
        let n = v.as_u64().unwrap_or(0) as u8;
        let parts: Vec<&str> = k.split('.').collect();
        let st = &mut self.st;
        match parts.as_slice() {
            ["fader", i, f] => {
                let Some(fd) = i.parse::<usize>().ok().filter(|x| *x < 4).map(|x| &mut st.faders[x]) else { return };
                match *f {
                    "top" if hex_ok => fd.top = s,
                    "bottom" if hex_ok => fd.bottom = s,
                    "style" => fd.style = n.min(3),
                    "on" if hex_ok => fd.on = s,
                    "off" if hex_ok => fd.off = s,
                    "offs" => fd.offs = n.min(2),
                    _ => {}
                }
            }
            ["allfaders", f] => {
                for fd in st.faders.iter_mut() {
                    match *f {
                        "top" if hex_ok => fd.top = s.clone(),
                        "bottom" if hex_ok => fd.bottom = s.clone(),
                        "style" => fd.style = n.min(3),
                        "on" if hex_ok => fd.on = s.clone(),
                        "off" if hex_ok => fd.off = s.clone(),
                        "offs" => fd.offs = n.min(2),
                        _ => {}
                    }
                }
            }
            ["cough", f] => match *f {
                "on" if hex_ok => st.cough.con = s,
                "off" if hex_ok => st.cough.coff = s,
                "offs" => st.cough.offs = n.min(2),
                _ => {}
            },
            ["bleep", f] => match *f {
                "on" if hex_ok => st.bleep.on = s,
                "off" if hex_ok => st.bleep.off = s,
                "offs" => st.bleep.offs = n.min(2),
                _ => {}
            },
            ["bright"] => st.bright = v.as_bool().unwrap_or(true),
            ["global"] if hex_ok => st.global[0] = s,
            ["accent"] if hex_ok => st.accent[0] = s,
            ["anim", f] => match *f {
                "mode" => st.anim.mode = if n >= 10 { n.min(15) } else { n.min(5) },
                "speed" => st.anim.speed = n.min(100),
                "m1" => st.anim.m1 = n.min(100),
                "m2" => st.anim.m2 = n.min(100),
                "wf" => st.anim.wf = n.min(2),
                _ => {}
            },
            ["theme"] => {
                // ثيم جاهز: [فيدر فوق، فيدر تحت، زر شغال، زر طافي، عام]
                if let Some(a) = v.as_array() {
                    let g = |i: usize| a.get(i).and_then(|x| x.as_str()).map(|x| x.trim_start_matches('#').to_ascii_lowercase());
                    if let (Some(t), Some(b), Some(on), Some(off), Some(gl)) = (g(0), g(1), g(2), g(3), g(4)) {
                        for fd in st.faders.iter_mut() {
                            fd.top = t.clone();
                            fd.bottom = b.clone();
                            fd.on = on.clone();
                            fd.off = off.clone();
                        }
                        st.cough.con = on.clone();
                        st.bleep.on = on.clone();
                        st.global[0] = gl.clone();
                        st.accent[0] = gl;
                    }
                }
            }
            _ => {}
        }
    }
}
