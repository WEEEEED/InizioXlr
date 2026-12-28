// المحرك: خيط واحد يملك الجهاز والحالة، يستقبل أوامر الواجهة وأزرار الجهاز
use crate::full::{self, EX_BTN, EX_N, EX_POS, PITCH, X_BANK, X_CLEAR, X_FX, X_HARD, X_MEGA, X_PAD, X_ROBOT};
use crate::goxlr::{Dev, R};
use crate::sb::{self, Back, Board, Cmd, Now, Rec, SbEv};
use crate::song::{self, Songs};
use crate::state::*;
use crate::voice::{Fx, Voice, Way};
use crate::{dc, deck, duck, gate, level, micprof, obs, share, sys, tusb, Ev, Proxy};
use serde_json::{json, Value};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

pub enum Msg {
    Ui(Value),
    Input,
    /// انقطع الاتصال رقم كذا
    Lost(u32),
    Visible(bool),
    /// خبر من خيط مغيّر الصوت: None = اشتغل، Some(سبب) = وقف
    Fx(u32, Option<String>),
    /// «صوتي بس»: الشخص بدا يتكلم أو سكت
    Talk(u32, bool),
    /// نفس الشي من خيط الأغاني
    Song(u32, Result<song::Way, String>),
    /// خبر من الساوند بورد أو التسجيل
    Sb(SbEv),
    /// الأغنية وطت (أو رجعت) لأن فيه أحد يتكلم
    Duck(bool),
    /// صفحة «ستريم ديك» مفتوحة أو لا
    Page(bool),
    /// تغير شي في OBS أو دسكورد، فممكن تتغير لمبة زر
    Deck,
    /// الكمبيوتر يطفي: نحفظ الحين
    Save,
    End, // ويندوز يطفي
    Quit,
}

/// مدة سؤال "وين تحط التسجيل؟"
const ASK: Duration = Duration::from_secs(15);

const GATE_ATTEN: [i8; 26] = [-6, -7, -8, -9, -10, -11, -12, -13, -14, -15, -16, -17, -18, -19, -20, -21, -22, -23, -24, -25, -26, -27, -28, -30, -32, -61];
/// سلايدر «القوة» لآخره. فوق 97% وما وصل 100 كان ينقص 30 ديسيبل بس، فيبقى الهوا مسموع
fn gate_atten(v: u8) -> i8 {
    GATE_ATTEN[if v >= 97 { 25 } else { (v as f32 * 0.24) as usize }]
}
const RATIOS: [f32; 15] = [1.0, 1.1, 1.2, 1.4, 1.6, 1.8, 2.0, 2.5, 3.2, 4.0, 5.6, 8.0, 16.0, 32.0, 64.0];
const HOLD: Duration = Duration::from_millis(500);
// أرقام أزرار الميني في خريطة الأزرار
const B_MUTE: [u32; 4] = [4, 9, 14, 19];
const B_BLEEP: u32 = 22;
const B_COUGH: u32 = 23;
/// الأزرار الستة اللي تصير «ستريم ديك»، بترتيبها في الصفحة
const B_DECK: [u32; deck::KEYS] = [B_MUTE[0], B_MUTE[1], B_MUTE[2], B_MUTE[3], B_BLEEP, B_COUGH];

/// ضغطة زر كتم: تسوي شغلها من أول ما ينضغط
#[derive(Clone, Copy, PartialEq, Default)]
enum Press {
    #[default]
    No,
    /// كتمت: لو بقى ماسكه تصير كتم كامل
    Made,
    /// مكتوم عن جهة وحدة (الشات مثلاً): ما نفتحه لين يتركه، لأنه ممكن ماسكه عشان يكتم الكل
    Wait,
}

struct Feat {
    anim: bool,
    submix: bool,
    mix2: bool,
    out_fix: bool, // نسخ فيها غلطة: السماعات واللاين أوت ما يرجع صوتهم بعد فك الكتم
}

/// جهاز توه انوصل يضبط نفسه وفيدراته أول، وقبلها يعطي مواقع غلط
const SETTLE: Duration = Duration::from_secs(2);
#[derive(Default)]
struct Plug {
    away: bool,
    at: Option<Instant>, // متى يصير جاهز
}
impl Plug {
    fn ready(&mut self, here: bool, now: Instant) -> bool {
        if !here {
            *self = Plug { away: true, at: None };
            return false;
        }
        if std::mem::take(&mut self.away) {
            self.at = Some(now + SETTLE);
        }
        if self.at.is_some_and(|t| now < t) {
            return false;
        }
        self.at = None;
        true
    }
}

/// ترتيب إرسال الأصوات: السماعات واللاين أوت أول لو بينزلون وآخر شي لو بيعلون، عشان ما يطلع صوت عالي بينهم
fn vol_order(old: Option<&[u8; 11]>, new: &[u8; 11]) -> Vec<usize> {
    let up = |c: &usize| old.is_some_and(|o| new[*c] > o[*c]);
    let outs = [HEADPHONES, LINEOUT];
    let mut v: Vec<usize> = outs.into_iter().filter(|c| !up(c)).collect();
    v.extend([MIC, LINEIN, CONSOLE, SYSTEM, GAME, CHAT, SAMPLE, MUSIC, MICMON]);
    v.extend(outs.into_iter().filter(up));
    v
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
    /// الميني: فيدرات ما قال الجهاز موقعها من يوم اشتغل. كل واحد يبقى يقول صفر لين يتحرك هو
    unread: [bool; 4],
    /// من متى الفيدرات الأربعة تقول إنها تحت كلها مرة وحدة
    zero_t: Option<Instant>,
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
    conn: u32, // رقم الاتصال، عشان خبر انقطاع متأخر ما يفصل الاتصال اللي بعده
    plug: Plug,
    level: f32,
    // مغيّر الصوت
    fx_on: bool,
    fx_live: bool,
    talk: bool, // «صوتي بس» يسمعه يتكلم الحين
    near: bool, // آخر توجيه انرسل كان والشخص يسمع نفسه من المايك مباشرة
    voice: Option<Voice>,
    fx_id: u32,
    fx_retry: Option<Instant>,
    fx_tries: u8, // كم محاولة باقية قبل ما نقول إنه ما اشتغل
    fx_err: String,
    solo_err: String, // «صوتي بس» ما قدر يشتغل، ونعيد المحاولة
    // الأغاني مع مغيّر الصوت
    song: Option<Songs>,
    song_id: u32,
    song_live: bool,
    song_way: song::Way,
    song_want: u8,
    song_game: Option<Instant>, // آخر مرة أخذت فيها لعبة قناتها منا
    song_vol: u8, // مستوى القناة اللي تطلع منها، لو كانت لنا لحالنا
    song_retry: Option<Instant>,
    song_tries: u32,
    song_flips: u32, // كم مرة ورا بعض انأخذت منا القناة بعد لحظات من ما بدينا
    song_since: Option<Instant>,
    song_err: String,
    // الأغنية توطى مع الكلام
    duck: Option<duck::Duck>,
    duck_low: bool,
    // الساوند بورد
    board: Option<Board>,
    sb_vol: f32, // آخر مستوى أرسلناه له
    rec: Option<Rec>,
    back: Option<Back>,
    back_t: Option<Instant>,
    rec_t: Option<Instant>,
    rec_busy: bool,
    pend: Option<(String, f32)>,
    ask_until: Option<Instant>,
    sb_play: Vec<Now>,
    sb_len: Vec<Vec<f32>>, // طول كل صوت في كل خانة: 0 = يجهز، 1- = ما انقرأ
    sb_err: String,
    keys_sent: Option<(Vec<bool>, bool, bool)>,
    // المكسر الكبير
    mini: bool,
    aim: [Option<(u8, Instant)>; 4], // الفيدرات تتحرك لحالها، فنتجاهل مواقعها لين توصل
    /// الكبير: القنوات المكتومة اللي نزّلنا فيدرها لتحت، رقم القناة = رقم البت. صوتها المحفوظ يرجع لما تنفك
    down: u16,
    dials: [i8; 4],
    clr: bool,                         // زر المسح مضغوط: الزر الجاي ينمسح صوته
    mute_p: [Press; 5], // الفيدرات الأربعة وزر كتم المايك
    taken: u32, // أزرار ضغطتها راحت لـ«ستريم ديك»
    obs: obs::Link,
    dc: dc::Link,
    deck_page: bool,
    /// تغير شي يخص الأزرار
    deck_look: bool,
    /// وش طلبنا من الاثنين: نبقى متصلين مع OBS، مع دسكورد، والاختصارات اللي يضيفها
    deck_want: (bool, bool, Vec<String>),
    /// لمبة كل زر من حالة اللي عليه. None = ما له حالة
    deck_lit: [Option<u8>; deck::KEYS],
    /// زر دسكورد ماسكينه مع زر المكسر
    deck_key: [Option<(String, bool)>; deck::KEYS],
    /// الشير اللي فتحناه من زر
    deck_share: String,
    room: gate::Room,
    room_for: (u8, u16), // نوع المايك وكسبه لما تعلمنا الغرفة
    gate_sent: i8,       // الحد اللي عند الجهاز
    heard: Option<Instant>,
    held: [Option<usize>; 4],          // خانة كل زر سامبلر ماسكه الشخص (ممكن يغيّر المجموعة قبل ما يتركه)
    rec_pad: Option<(usize, Instant)>, // تسجيل على زر ماسكه
    rec_to: Option<(usize, bool)>,     // وين يروح التسجيل لما يخلص (false = انرمى)
    mics: Vec<String>,     // بروفايلات المايك في مجلد GoXLR App
    mic_file: Option<Mic>, // الضبط المحفوظ في البروفايل الشغال
    full_mic: Option<level::Hold>, // يمسك مستوى المايك في ويندوز على 100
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
    k: f32,      // خفوت النبض
    force: bool, // الحركة تغطي كل الألوان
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
    // خبر من OBS أو دسكورد: الحالة تجينا، والرسالة تطلع على الشاشة على طول
    let news = |tx: &Sender<Msg>, px: &Proxy| {
        let (tx, px) = (tx.clone(), px.clone());
        move |n| match n {
            obs::Note::Live => drop(tx.send(Msg::Deck)),
            obs::Note::Osd(mut v) => {
                v["k"] = json!("deck");
                let _ = px.send_event(Ev::Osd(v));
            }
        }
    };
    let (obs, dc) = (obs::Link::new(news(&tx, &px)), dc::Link::new(news(&tx, &px)));
    let mut e = Engine {
        dev: None,
        st,
        px,
        tx,
        feat: Feat { anim: true, submix: false, mix2: false, out_fix: false },
        pressed: 0,
        press_t: [None; 32],
        hold_done: [false; 32],
        seen: [None; 4],
        unread: [false; 4],
        zero_t: None,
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
        conn: 0,
        plug: Plug::default(),
        level: -72.2,
        fx_on: false,
        fx_live: false,
        talk: false,
        near: false,
        voice: None,
        fx_id: 0,
        fx_retry: None,
        fx_tries: 0,
        fx_err: String::new(),
        solo_err: String::new(),
        song: None,
        song_id: 0,
        song_live: false,
        song_way: Default::default(),
        song_want: 255,
        song_game: None,
        song_vol: 255,
        song_retry: None,
        song_tries: 0,
        song_flips: 0,
        song_since: None,
        song_err: String::new(),
        duck: None,
        duck_low: false,
        board: None,
        sb_vol: 0.0,
        rec: None,
        back: None,
        back_t: None,
        rec_t: None,
        rec_busy: false,
        pend: None,
        ask_until: None,
        sb_play: vec![],
        sb_len: vec![],
        sb_err: String::new(),
        keys_sent: None,
        mini: true,
        aim: [None; 4],
        down: 0,
        dials: [0; 4],
        clr: false,
        mute_p: [Press::No; 5],
        taken: 0,
        obs,
        dc,
        deck_page: false,
        deck_look: true,
        deck_want: (false, false, vec![]),
        deck_lit: [None; deck::KEYS],
        deck_key: Default::default(),
        deck_share: String::new(),
        room: gate::Room::new(),
        room_for: (0, 0),
        gate_sent: 0,
        heard: None,
        held: [None; 4],
        rec_pad: None,
        rec_to: None,
        mics: vec![],
        mic_file: None,
        full_mic: None,
    };
    e.st.full.fix();
    // «صوتي» صار هو «Chat»
    if e.st.sb.src == 0 {
        e.st.sb.src = 2;
        e.mark();
    }
    if e.st.mend_monitor() {
        e.mark();
    }
    e.prof_boot();
    e.push_state();
    e.sb_boot();
    e.mic_hold();
    if e.st.duck.on {
        e.duck_sync();
    } else {
        duck::mend();
    }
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
                // قفل البرنامج وهو ماسك زر الكتم: ما بيبقى أحد يفك المايك بعدنا
                if e.let_go() && e.dev.is_some() {
                    let _ = e.cough_apply();
                }
                e.gate_rest();
                e.rec = None;
                e.back = None;
                e.board = None;
                e.fx_stop();
                e.duck = None;
                e.full_mic = None;
                e.save();
                break;
            }
            Ok(Msg::Save) => e.save(),
            Ok(Msg::End) => {
                // ويندوز يطفي: المايك يرجع لطريقه العادي على الجهاز، عشان يشتغل من أول ما يقوم الكمبيوتر
                e.save();
                e.gate_rest();
                e.fx_stop();
            }
            Ok(Msg::Ui(v)) => e.ui(v),
            Ok(Msg::Input) => {
                if e.dev.is_some() {
                    e.poll();
                    last_poll = Instant::now();
                }
            }
            Ok(Msg::Lost(id)) => {
                if id == e.conn {
                    e.lost("lost");
                }
            }
            Ok(Msg::Visible(b)) => {
                e.visible = b;
                e.deck_look = true;
            }
            Ok(Msg::Fx(id, r)) => e.fx_msg(id, r),
            Ok(Msg::Talk(id, on)) => e.talk_msg(id, on),
            Ok(Msg::Song(id, r)) => e.song_msg(id, r),
            Ok(Msg::Sb(ev)) => e.sb_msg(ev),
            Ok(Msg::Duck(low)) => {
                e.duck_low = low && e.duck.is_some();
                e.js(format!("DK({})", e.duck_low));
            }
            Ok(Msg::Page(on)) => {
                e.deck_page = on;
                e.deck_look = true;
                e.deck_news();
            }
            Ok(Msg::Deck) => {
                e.deck_look = true;
                e.deck_news();
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }
        let now = Instant::now();
        if e.ask_until.is_some_and(|t| now >= t) {
            e.ask_close();
        }
        if e.dev.is_none() && now >= next_connect {
            e.try_connect();
            next_connect = e.plug.at.filter(|t| *t > now).unwrap_or(now + Duration::from_millis(1500));
        }
        if e.wants_voice() && e.voice.is_none() && e.dev.is_some() && e.fx_retry.is_some_and(|t| now >= t) {
            e.fx_retry = None;
            e.fx_start();
        }
        if e.song_retry.is_some_and(|t| now >= t) {
            e.song_retry = None;
            e.song_sync();
        }
        e.song_gain();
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
            let seen = e.visible || (e.duck.is_some() && e.st.duck.me);
            if (seen || e.gate_on()) && last_level.elapsed() >= Duration::from_millis(if seen { 33 } else { 60 }) {
                last_level = Instant::now();
                e.levels();
            }
            if last_official.elapsed() >= Duration::from_secs(3) {
                last_official = Instant::now();
                if rival_up() {
                    // البرنامج الرسمي اشتغل وحنا متصلين: نقفله أو نفصل عشان ما يتضاربون
                    if e.takeover {
                        e.close_official();
                    } else {
                        e.drop_dev();
                        e.set_status(json!({"conn": false, "msg": "official", "official": true}));
                    }
                }
            }
        }
        e.flush();
    }
}

/// وين توصل أصوات الساوند بورد والتسجيلات. المكسر الصغير: لو ما اختار الشخص شي في التوجيه توصل للسماعات والستريم
/// والشات ومربعاته تبقى مطفية، ولو اختار فعلى اختياره. الكبير على اختياره دايم
fn sample_to(r: [bool; 6], mini: bool, two: bool) -> [bool; 6] {
    if mini && !(r[0] || r[1] || r[2] || (r[5] && two)) { [true, true, true, r[3], r[4], true] } else { r }
}
/// المربعات اللي فعّلها البرنامج من نفسه تنطفي، واختيار الشخص في 1.9.3 يبقى
fn sample_own(r: [bool; 6], ran193: bool) -> [bool; 6] {
    if !ran193 || (r[0] && r[1] && r[2]) { [false, false, false, r[3], r[4], false] } else { r }
}
/// قناة السامبل ما توصل لأي مخرج
fn sb_lost(r: &[bool; 6], two: bool) -> bool {
    !(r[0] || r[1] || r[2] || r[4] || (r[5] && two))
}
/// بعد الانقطاع نحاول نرجّع مغيّر الصوت دقيقة، كل ثانيتين
const FX_TRIES: u8 = 30;
/// الفيدرات الأربعة تقول إنها تحت كلها: الجهاز لسا ما قرأها أو هو ينطفي مع الكمبيوتر
fn faders_unread(v: [u8; 4]) -> bool {
    v == [0; 4]
}
fn rival_up() -> bool {
    // المكسر الوهمي ما يشاركنا فيه أحد، فما نقفل برنامج الشخص وقت التجربة
    #[cfg(debug_assertions)]
    if std::env::var_os("WXLR_FAKE").is_some() {
        return false;
    }
    sys::official_running()
}
fn data_file() -> std::path::PathBuf {
    sys::data().join("state.json")
}
fn load_state() -> State {
    if let Some(s) = read_kept::<State>(&data_file()) {
        return s;
    }
    let s = State::from_prev();
    write_kept(&data_file(), &serde_json::to_vec_pretty(&s).unwrap_or_default());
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
        self.deck_look = true;
        self.save_at = Some(Instant::now() + Duration::from_millis(900));
        if self.push_at.is_none() {
            self.push_at = Some(Instant::now() + Duration::from_millis(30));
        }
    }
    fn flush(&mut self) {
        let now = Instant::now();
        self.sb_loud();
        self.deck_sync();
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
        write_kept(&data_file(), &serde_json::to_vec_pretty(&self.st).unwrap_or_default());
    }
    fn push_state(&self) {
        let mut v = serde_json::to_value(&self.st).unwrap_or(Value::Null);
        v["mic_test"] = json!(self.mic_test);
        v["gate_at"] = json!(self.gate_on().then_some(self.gate_sent));
        v["bleep_on"] = json!(self.bleep_on);
        v["pressed"] = json!(self.pressed);
        v["mix2"] = json!(self.feat.mix2);
        v["fx_on"] = json!(self.fx_on);
        v["fx_live"] = json!(self.fx_live);
        v["fx_err"] = json!(self.fx_err);
        v["solo_live"] = json!(self.fx_live && self.st.solo.on);
        v["solo_err"] = json!(self.solo_err);
        v["song_live"] = json!(self.song_live);
        v["song_err"] = json!(self.song_err);
        v["duck_low"] = json!(self.duck_low);
        v["sb_play"] = json!(self.sb_play.iter().map(|n| n.slot).collect::<Vec<_>>());
        v["sb_trk"] = json!(self.sb_play.iter().map(|n| (n.slot, n.track, n.fading, n.id)).collect::<Vec<_>>());
        v["sb_len"] = json!(self.sb_len.iter().map(|l| l.first().copied().unwrap_or(0.0)).collect::<Vec<_>>());
        v["sb_lens"] = json!(self.sb_len);
        v["sb_err"] = json!(self.sb_err);
        v["sb_dir"] = json!(Self::sb_dir().to_string_lossy());
        v["rec_on"] = json!(self.rec.is_some());
        v["rec_busy"] = json!(self.rec_busy);
        v["rec_ms"] = json!(self.rec_t.map(|t| t.elapsed().as_millis() as u64).unwrap_or(0));
        v["pend"] = self.pend.as_ref().map(|(f, s)| json!({"file": f, "secs": s})).unwrap_or(Value::Null);
        v["ask"] = json!(self.ask_until.is_some());
        v["clr"] = json!(self.clr);
        v["rec_pad"] = json!(self.rec_pad.map(|p| p.0));
        v["deck_lit"] = json!(self.deck_lit);
        v["mp"] = json!({"list": self.mics, "cur": self.mic_cur(), "dirty": self.mic_dirty()});
        // الواجهة ما تحتاج الرسومات ولا أرقام المؤثرات
        v["full"]["pic"] = Value::Null;
        if let Some(a) = v["full"]["fx"].as_array_mut() {
            for p in a {
                p["raw"] = Value::Null;
            }
        }
        self.js(format!("ST({v})"));
    }

    // ---------- الاتصال ----------
    fn close_official(&mut self) {
        if self.closing.is_some_and(|t| t.elapsed() < Duration::from_secs(8)) {
            return;
        }
        self.closing = Some(Instant::now());
        self.drop_dev();
        self.set_status(json!({"conn": false, "msg": "closing", "official": true}));
        std::thread::spawn(sys::close_official);
    }
    fn drop_dev(&mut self) {
        self.dev = None;
        self.let_go();
    }
    /// بنترك الجهاز: الأزرار اللي ماسكها الشخص ما راح يوصلنا تركها، فنعتبره تركها. true لو كان كاتم المايك بزر الكتم
    fn let_go(&mut self) -> bool {
        let c = &mut self.st.cough;
        let held = self.pressed & (1 << B_COUGH) != 0 && !c.toggle && (c.on || c.all);
        if held {
            c.on = false;
            c.all = false;
            self.mark();
        }
        self.pressed = 0;
        self.press_t = [None; 32];
        self.hold_done = [false; 32];
        self.mute_p = [Press::No; 5];
        self.taken = 0;
        (0..deck::KEYS).for_each(|i| self.deck_up(i));
        self.bleep_on = false;
        if self.rec_pad.is_some() {
            let _ = self.ex_up(X_PAD);
        }
        for p in 0..4 {
            self.pad_up(p);
        }
        held
    }
    fn try_connect(&mut self) {
        #[cfg(debug_assertions)]
        if std::env::var_os("WXLR_FAKE").is_some() {
            let tx = std::sync::Mutex::new(self.tx.clone());
            if let Some(d) = Dev::fake(Box::new(move |_| {
                let _ = tx.lock().unwrap().send(Msg::Input);
            })) {
                self.connected(d, "test".into());
            }
            return;
        }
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
        let found = list.iter().find(|d| d.pid == tusb::PID_MINI || d.pid == tusb::PID_FULL).or(list.first());
        let ready = self.plug.ready(found.is_some(), Instant::now());
        let Some(f) = found else {
            self.set_status(json!({"conn": false, "msg": "nodevice"}));
            return;
        };
        if !ready {
            self.set_status(json!({"conn": false, "msg": "search"}));
            return;
        }
        self.conn = self.conn.wrapping_add(1);
        let id = self.conn;
        let tx = std::sync::Mutex::new(self.tx.clone());
        match Dev::connect(f, Box::new(move |input| {
            let _ = tx.lock().unwrap().send(if input { Msg::Input } else { Msg::Lost(id) });
        })) {
            Ok(d) => self.connected(d, api.driver_version()),
            Err(e) => {
                self.last_err = e.clone();
                self.set_status(json!({"conn": false, "msg": "error", "err": e}));
            }
        }
    }
    fn connected(&mut self, d: Dev, drv: String) {
        let mini = d.mini;
        let fw = d.fw;
        self.feat = if mini {
            Feat { anim: d.fw_at_least([1, 1, 8, 0]), submix: d.fw_at_least([1, 2, 0, 46]), mix2: d.fw_at_least([1, 3, 0, 0]), out_fix: d.fw_at_least([1, 2, 0, 46]) && !d.fw_at_least([1, 2, 0, 47]) }
        } else {
            Feat { anim: d.fw_at_least([1, 3, 40, 0]), submix: d.fw_at_least([1, 4, 2, 107]), mix2: d.fw_at_least([1, 5, 0, 0]), out_fix: d.fw_at_least([1, 4, 2, 107]) && !d.fw_at_least([1, 4, 2, 110]) }
        };
        let info = json!({"conn": true, "msg": "ok", "mini": mini, "serial": d.serial, "made": d.made, "model": d.model,
            "fw": format!("{}.{}.{}.{}", fw[0], fw[1], fw[2], fw[3]), "drv": drv, "anim": self.feat.anim, "mix2": self.feat.mix2});
        self.dev = Some(d);
        self.pressed = 0;
        self.seen = [None; 4];
        self.unread = [mini; 4];
        self.mini = mini;
        self.smp_boot();
        self.aim = [None; 4];
        self.clr = false;
        if !mini {
            self.full_boot();
        }
        // الميني فيدراته مو مموترة: موقع الفيدر الحقيقي هو الصوت اللي تسمعه، فناخذه بدل القيمة المحفوظة. بس الجهاز أول ما
        // يشتغل مع الكمبيوتر يقول إن الأربعة تحت، وكل واحد يبقى يقول صفر لين يتحرك هو (حركة واحد ما تعلّمه عن الباقي): الصفر هذا
        // ما نصدقه، ويبقى آخر صوت حفظناه لكل فيدر لين يقول الجهاز موقعه هو
        self.zero_t = None;
        if let Some(d) = self.dev.as_mut() {
            if let Ok((p, v, _)) = d.buttons() {
                self.pressed = p;
                for f in 0..4 {
                    if mini && v[f] > 0 {
                        self.unread[f] = false;
                        let ch = self.st.faders[f].ch;
                        self.st.vol[ch] = v[f];
                    }
                    if !self.unread[f] && (mini || !faders_unread(v)) {
                        self.seen[f] = Some(v[f]);
                    }
                }
            }
        }
        // ماسك زر الكتم من قبل ما نتصل: المايك يبقى مكتوم لين يتركه
        if self.pressed & (1 << B_COUGH) != 0 && !self.st.cough.toggle {
            self.st.cough.on = true;
        }
        if let Err(e) = self.apply_all(None) {
            self.lost(&e);
            return;
        }
        self.set_status(info);
        if self.wants_voice() {
            // توه انوصل أو الكمبيوتر توه صحى: قنوات الصوت في ويندوز ممكن ترجع بعد الجهاز بشوي
            self.fx_tries = FX_TRIES;
            if self.voice.is_none() {
                self.fx_start();
            }
        }
        self.push_state();
    }
    fn lost(&mut self, why: &str) {
        if self.voice.is_some() {
            self.voice = None;
            self.fx_live = false;
            self.fx_retry = Some(Instant::now() + Duration::from_secs(2));
        }
        self.song = None;
        self.song_live = false;
        if self.dev.take().is_some() {
            self.let_go();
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
    /// `old`: الأصوات اللي على الجهاز الحين، لو نعرفها
    fn apply_all(&mut self, old: Option<[u8; 11]>) -> R {
        for f in 0..4 {
            let ch = self.st.faders[f].ch;
            self.dev()?.set_fader(f, ch)?;
        }
        for ch in 0..11 {
            if ch == MIC {
                continue;
            }
            let m = !self.held(ch) && self.fader_of(ch).map(|f| self.fader_mutes_channel(f)).unwrap_or(false);
            self.dev()?.set_muted(ch, m)?;
        }
        self.mic_state()?;
        self.down = 0;
        for f in 0..4 {
            if self.fader_down(f) {
                self.down |= 1 << self.st.faders[f].ch;
            }
        }
        for ch in vol_order(old.as_ref(), &self.st.vol) {
            let v = self.st.vol[ch];
            self.send_vol(ch, v)?;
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
        if !self.mini {
            self.hw_apply()?;
            self.screens()?;
        }
        if self.fx_live {
            self.fx_routes()?;
        }
        Ok(())
    }
    /// صوت قناة: في الكبير الفيدر يتحرك لحاله، فنستنى يوصل قبل ما نصدق موقعه
    fn send_vol(&mut self, ch: usize, v: u8) -> R {
        // قناة الأغاني المتغيرة تبقى كاملة، والمستوى من قناة الأغنية نفسها
        if self.song_has(ch) {
            return Ok(());
        }
        // مكتومة وفيدرها تحت: الصوت يبقى محفوظ ويرجع لما تنفك
        let v = if self.my_voice(ch) {
            255
        } else if self.down & (1 << ch) != 0 {
            0
        } else {
            v
        };
        if !self.mini {
            if let Some(f) = self.fader_of(ch) {
                self.aim[f] = Some((v, Instant::now()));
            }
        }
        self.dev()?.set_volume(ch, v)
    }
    /// الكبير: فيدر قناة مكتومة عن الكل (أو المايك بزر الكتم) ينزل لتحت. اللي يكتم عن مخرج واحد بس يبقى مكانه
    fn fader_down(&self, f: usize) -> bool {
        let ch = self.st.faders[f].ch;
        !self.mini && !self.held(ch) && (self.fader_mutes_channel(f) || (ch == MIC && self.cough_mutes_mic()))
    }
    /// الصوت اللي الفيدر لازم يكون عليه الحين
    fn want(&self, ch: usize) -> u8 {
        if self.my_voice(ch) {
            255
        } else if self.down & (1 << ch) != 0 {
            0
        } else {
            self.st.vol[ch]
        }
    }
    /// الكبير: ينزل فيدرات القنوات اللي انكتمت ويرجع اللي انفكت لصوتها المحفوظ
    fn motors(&mut self) -> R {
        if self.mini {
            self.down = 0;
            return Ok(());
        }
        let mut should = 0u16;
        for f in 0..4 {
            if self.fader_down(f) {
                should |= 1 << self.st.faders[f].ch;
            }
        }
        for ch in 0..11 {
            let bit = 1u16 << ch;
            if (should ^ self.down) & bit == 0 {
                continue;
            }
            self.down ^= bit;
            let v = self.want(ch);
            if let Some(f) = self.fader_of(ch) {
                self.aim[f] = Some((v, Instant::now()));
            }
            self.dev()?.set_volume(ch, v)?;
        }
        Ok(())
    }

    // ---------- الإضاءة ----------
    fn look(&self) -> Look {
        let s = &self.st;
        let b = |x: &String| if s.bright { boost(x) } else { x.clone() };
        let f4 = |g: &dyn Fn(&crate::state::Fader) -> &String| [b(g(&s.faders[0])), b(g(&s.faders[1])), b(g(&s.faders[2])), b(g(&s.faders[3]))];
        Look {
            k: 1.0,
            force: false,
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
                l.k = k;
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
                l.force = true;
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
                l.force = true;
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
        if !self.mini {
            self.full_colours(l, new, &mut put);
        }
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
        if self.st.deck.on {
            for (i, l) in self.deck_lit.iter().enumerate() {
                if let Some(l) = l {
                    a[B_DECK[i] as usize] = st(*l > 0, *l == 3, 0);
                }
            }
        }
        if !self.mini {
            let fu = &self.st.full;
            let p = fu.preset();
            for i in 0..EX_N {
                let on = match i {
                    0..=5 => fu.cur as usize == i,
                    X_MEGA => p.mega,
                    X_ROBOT => p.robot,
                    X_HARD => p.hard,
                    X_FX => fu.fx_on,
                    X_BANK..=12 => fu.bank as usize == i - X_BANK,
                    _ => false,
                };
                a[EX_BTN[i] as usize] = match i {
                    X_PAD..=16 => {
                        let s = self.pad_slot(i - X_PAD);
                        let has = self.st.sb.slots.get(s).is_some_and(|x| !x.file.is_empty());
                        if self.rec_pad.is_some_and(|r| r.0 == s) || (self.clr && has) {
                            3
                        } else if self.sb_play.iter().any(|n| n.slot == s) {
                            1
                        } else if has {
                            0
                        } else {
                            2
                        }
                    }
                    X_CLEAR => st(self.clr, self.clr, fu.ex[i].offs),
                    _ => st(on, false, fu.ex[i].offs),
                };
            }
        }
        a
    }
    fn buttons(&mut self) -> R {
        let b = self.button_states();
        self.dev()?.set_buttons(&b)?;
        // كل تغيير في الكتم يمر من هنا
        self.sb_loud();
        self.motors()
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

    // ---------- المكسر الكبير ----------
    /// أول اتصال بمكسر كبير: ناخذ مؤثراته من البرنامج الرسمي، ونجهز 12 خانة للسامبلر (A وB وC)
    fn full_boot(&mut self) {
        if !self.st.full.ready {
            let (p, _, last, _) = official_dirs();
            if let Some(x) = (!last.is_empty()).then(|| profile_xml(&p.join(&last)).ok()).flatten() {
                self.st.full.import(&x, false);
                self.sb_official(&x);
            }
            self.st.full.ready = true;
            self.mark();
        }
        self.st.full.fix();
        let n = self.st.sb.slots.len();
        if n < SB_PADS {
            self.st.sb.slots.resize(SB_PADS, Slot::default());
            self.sb_len.resize(SB_PADS, vec![]);
            self.keys_update();
            self.mark();
        }
    }
    fn full_colours(&self, l: &Look, new: bool, put: &mut dyn FnMut(usize, usize, &str)) {
        let sh = if new { full::NEW_SHIFT } else { 0 };
        let fu = &self.st.full;
        // اللون اللي اختاره الشخص، أو لون الفيدر اللي يتبعه
        let own = |c: &String| -> Option<String> {
            if l.force || c.is_empty() {
                return None;
            }
            let c = if self.st.bright { boost(c) } else { c.clone() };
            Some(if l.k < 1.0 { scale_hex(&c, l.k) } else { c })
        };
        let pick = |c: &[&str]| if l.force { c[0].to_string() } else { full::lit(c).to_string() };
        for i in 0..EX_N {
            let f = full::ex_fader(i);
            let on = own(&fu.ex[i].on).unwrap_or_else(|| pick(&[&l.on[f], &l.top[f], &l.bottom[f], &l.global[0]]));
            let mut off = own(&fu.ex[i].off).unwrap_or_else(|| l.off[f].clone());
            if (X_PAD..X_CLEAR).contains(&i) && off == "000000" && !l.force {
                off = on.clone();
            }
            put(EX_POS[i] + sh, 0, &on);
            put(EX_POS[i] + sh, 1, &off);
        }
        for d in 0..4 {
            let main = pick(&[&l.top[d], &l.bottom[d], &l.global[0]]);
            let side = if d >= full::REVERB { "000000".to_string() } else { pick(&[&l.bottom[d], &l.top[d], &l.global[0]]) };
            let c = [own(&fu.dial[d][0]).unwrap_or(side), own(&fu.dial[d][1]).unwrap_or_else(|| main.clone()), own(&fu.dial[d][2]).unwrap_or(main)];
            // ترتيب ألوان الدولاب عند الجهاز: الثاني ثم الأول ثم الثالث
            put(full::DIAL_POS[d] + sh, 1, &c[0]);
            put(full::DIAL_POS[d] + sh, 0, &c[1]);
            put(full::DIAL_POS[d] + sh, 2, &c[2]);
        }
        for f in 0..4 {
            let c = own(&fu.scr[f]).unwrap_or_else(|| pick(&[&l.top[f], &l.bottom[f], &l.global[0]]));
            put(f * 2, 0, &c);
        }
    }
    fn pad_slot(&self, pad: usize) -> usize {
        self.st.full.bank as usize * 4 + pad
    }
    /// أزرار السامبلر تنور حسب الصوت
    fn pads(&mut self) {
        if !self.mini && self.dev.is_some() {
            let r = self.buttons();
            self.guard(r);
        }
    }
    fn screen(&mut self, f: usize) -> R {
        let h = self.st.full.pic[f].clone();
        if h.len() != 2048 {
            return Ok(());
        }
        let px: Vec<u8> = (0..1024).map(|i| u8::from_str_radix(&h[i * 2..i * 2 + 2], 16).unwrap_or(255)).collect();
        self.dev()?.set_screen(f, &px)
    }
    fn screens(&mut self) -> R {
        for f in 0..4 {
            self.screen(f)?;
        }
        Ok(())
    }
    /// يرسل المؤثر الحالي كامل مع مواقع الدواليب
    fn hw_apply(&mut self) -> R {
        let mut k = self.st.full.preset().keys(self.st.full.fx_on);
        k.push((0x0158, self.mic_muted() as i32));
        self.dev()?.set_effects(&k)?;
        self.hw_dials()
    }
    fn hw_dials(&mut self) -> R {
        let (m, r) = self.st.full.preset().pitch_mode();
        self.dev()?.set_dial_mode(PITCH, m, r)?;
        for i in 0..4 {
            let v = self.st.full.preset().dial(i);
            self.dev()?.set_dial(i, v)?;
            self.dials[i] = v;
        }
        Ok(())
    }
    fn hw_knob(&mut self, i: usize, v: i8) -> R {
        self.st.full.preset_mut().knob[i] = v;
        let k = self.st.full.preset().knob_key(i);
        self.dev()?.set_effects(&[k])
    }
    fn hw_osd(&self, name: &str, off: bool) {
        let _ = self.px.send_event(Ev::Osd(json!({"k": "hw", "name": name, "off": off})));
    }
    fn hw_preset(&mut self, i: usize) -> R {
        let src = self.st.full.preset().src;
        self.st.full.cur = i.min(5) as u8;
        let name = self.st.full.preset().name.clone();
        self.hw_osd(&name, !self.st.full.fx_on);
        if self.dev.is_none() || self.mini {
            return Ok(());
        }
        self.hw_apply()?;
        if self.st.full.preset().src != src {
            for i in [2, 3, 5, 6] {
                self.send_route(i)?;
            }
        }
        self.buttons()
    }
    /// ميقافون، روبوت، هاردتيون، أو زر المؤثرات كلها
    fn hw_toggle(&mut self, i: usize) -> R {
        let fu = &mut self.st.full;
        let (name, on) = match i {
            X_MEGA => {
                fu.preset_mut().mega ^= true;
                ("Megaphone", fu.preset().mega)
            }
            X_ROBOT => {
                fu.preset_mut().robot ^= true;
                ("Robot", fu.preset().robot)
            }
            X_HARD => {
                let p = fu.preset_mut();
                p.hard ^= true;
                if p.hard {
                    // مع الهاردتيون الطبقة تمشي بالأوكتاف
                    p.knob[PITCH] = p.dial(PITCH) * 12;
                }
                ("Hardtune", p.hard)
            }
            _ => {
                fu.fx_on ^= true;
                ("FX", fu.fx_on)
            }
        };
        self.hw_osd(name, !on);
        if self.dev.is_none() || self.mini {
            return Ok(());
        }
        let mut k = self.st.full.preset().enabled(self.st.full.fx_on);
        if i == X_HARD {
            k.push(self.st.full.preset().knob_key(PITCH));
        }
        self.dev()?.set_effects(&k)?;
        if i == X_HARD {
            self.hw_dials()?;
        }
        self.buttons()
    }
    fn ex_down(&mut self, i: usize) -> R {
        match i {
            0..=5 => self.hw_preset(i),
            X_MEGA..=X_FX => self.hw_toggle(i),
            X_BANK..=12 => self.bank((i - X_BANK) as u8),
            X_CLEAR => {
                self.clr = !self.clr;
                self.buttons()
            }
            _ => {
                // صفحة السامبلر تعرض الزر اللي ضغطه
                self.js(format!("PADN({})", i - X_PAD));
                self.pad_down(i - X_PAD, true, true)
            }
        }
    }
    fn ex_up(&mut self, i: usize) -> R {
        if (X_PAD..X_CLEAR).contains(&i) {
            self.pad_up(i - X_PAD);
            // ترك الزر: يوقف التسجيل اللي بدا من نفس الزر (اللمسة السريعة ما تنحسب)
            if let Some((s, t)) = self.rec_pad.take() {
                self.rec_to = Some((s, t.elapsed() >= Duration::from_millis(350)));
                if let Some(r) = self.rec.take() {
                    drop(r);
                    self.rec_t = None;
                    self.rec_busy = true;
                }
                self.push_state();
                return self.buttons();
            }
        }
        Ok(())
    }
    fn bank(&mut self, b: u8) -> R {
        self.st.full.bank = b.min(2);
        self.clr = false;
        if self.dev.is_some() && !self.mini {
            self.buttons()?;
        }
        Ok(())
    }
    /// ترك زر السامبلر: «يوقف لما تتركه» و«يخفت لما تتركه»
    fn pad_up(&mut self, pad: usize) {
        if let (Some(s), Some(b)) = (self.held[pad].take(), &self.board) {
            b.send(Cmd::Up(s));
        }
    }
    /// زر سامبلر: فيه صوت = وظيفته المختارة، فاضي = يسجل طول ما أنت ماسكه.
    /// real: من الجهاز نفسه، hold: بيوصلنا خبر تركه
    fn pad_down(&mut self, pad: usize, real: bool, hold: bool) -> R {
        let s = self.pad_slot(pad);
        let has = self.st.sb.slots.get(s).is_some_and(|x| !x.file.is_empty());
        if self.clr {
            self.clr = false;
            if has {
                self.sb_set(s, String::new(), String::new());
            }
        } else if has {
            self.held[pad] = hold.then_some(s);
            self.sb_start(s, hold, true);
        } else if real && self.rec.is_none() && !self.rec_busy && s < self.st.sb.slots.len() {
            if self.ask_until.take().is_some() {
                self.keys_update();
            }
            self.sb_err.clear();
            self.rec = Some(Rec::start(self.st.sb.src, Self::sb_dir(), self.tx.clone()));
            self.rec_t = Some(Instant::now());
            self.rec_pad = Some((s, Instant::now()));
            let _ = self.px.send_event(Ev::Osd(json!({"k": "rec", "on": true, "pad": true})));
            self.push_state();
        }
        if self.dev.is_some() && !self.mini {
            self.buttons()?;
        }
        Ok(())
    }
    /// نفس الأزرار من الواجهة
    fn hw_ui(&mut self, m: &Value) -> R {
        let v = m["v"].as_i64().unwrap_or(0);
        match m["k"].as_str().unwrap_or("") {
            "cur" => self.hw_preset(v.clamp(0, 5) as usize),
            "mega" => self.hw_toggle(X_MEGA),
            "robot" => self.hw_toggle(X_ROBOT),
            "hard" => self.hw_toggle(X_HARD),
            "on" => self.hw_toggle(X_FX),
            "bank" => self.bank(v.clamp(0, 2) as u8),
            "pad" => self.pad_down(v.clamp(0, 3) as usize, false, m["h"] == true),
            "padup" => {
                self.pad_up(v.clamp(0, 3) as usize);
                Ok(())
            }
            "clear" => {
                self.clr = !self.clr;
                self.pads();
                Ok(())
            }
            "name" => {
                let n: String = m["n"].as_str().unwrap_or("").trim().chars().take(32).collect();
                if !n.is_empty() {
                    self.st.full.fx[v.clamp(0, 5) as usize].name = n;
                }
                Ok(())
            }
            "knob" => {
                let i = m["i"].as_u64().unwrap_or(0).min(3) as usize;
                let Some(x) = self.st.full.preset().turned(i, v.clamp(-24, 24) as i8) else { return Ok(()) };
                if self.dev.is_none() || self.mini {
                    self.st.full.preset_mut().knob[i] = x;
                    return Ok(());
                }
                self.hw_knob(i, x)?;
                let d = self.st.full.preset().dial(i);
                self.dev()?.set_dial(i, d)?;
                self.dials[i] = d;
                Ok(())
            }
            _ => Ok(()),
        }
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
        if let Some(v) = &self.voice {
            v.mute(m);
        }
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
    /// «صوتي بس» لحاله: الشخص يسمع نفسه من المايك مباشرة، لأن الصوت اللي يمر على البرنامج يوصله متأخر. الباقين لهم الصافي.
    /// وسماعته تنفتح وهو يتكلم بس (talk)، فالكيبورد والتصفيق وهو ساكت ما يسمعهم هو بعد.
    /// مع مغيّر الصوت يبي يسمع صوته المتغير، ومع «اسمع الستريم» يبي يسمع اللي يوصلهم، فهذولي من البرنامج
    fn hears_mic(&self) -> bool {
        self.fx_live && !self.fx_on && self.st.monitor == 0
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
        // في الميني مع التعريف الجديد قناة اللقط (VOD) ممكن تاخذ من السامبلر أو من الستريم 2،
        // فنودي المايك للثنتين، ونمنع الصوت المتغير عنهم عشان ما يصير صدى
        let vod = self.mini && self.feat.mix2 && crate::voice::VOD.load(std::sync::atomic::Ordering::SeqCst);
        let mut r = match i {
            0 => [false; 6],
            // المايك مكتوم: ما فيه صوت نوديه، فالساوند بورد يرجع يوصل للي يوصل لهم بالعادة
            // (نسخة السماعات تطلع من System، شوف sb_mon)
            7 if self.mic_muted() => {
                let mut r = self.route_bits(7);
                r[0] = false;
                r
            }
            7 => self.route_bits(0),
            _ if self.song_live && song::OUTS.iter().any(|l| l.0 == i) => {
                let (out, inc) = self.song_now().plan(&self.song_way);
                if song::OUTS[self.song_way.out].0 == i {
                    if self.song_way.shared { self.route_bits(i) } else { out }
                } else if song::LINES.iter().position(|l| l.0 == i).is_some_and(|k| inc[k]) {
                    [false; 6]
                } else {
                    self.route_bits(i)
                }
            }
            _ => self.route_bits(i),
        };
        if self.hears_mic() {
            match i {
                0 => r[0] = self.talk && self.route_bits(0)[0],
                7 => r[0] = false,
                _ => {}
            }
        }
        r[3] = i == 0;
        if vod {
            r[5] = i == 0;
        }
        r
    }
    /// يبي يسمع نفسه والمراقبة على صفر: نرفعها، وإلا ما يطلع له صوت
    fn hear_me(&mut self) -> R {
        if self.st.vol[MICMON] == 0 {
            self.st.vol[MICMON] = 255;
            if self.dev.is_some() {
                self.send_vol(MICMON, 255)?;
            }
        }
        Ok(())
    }
    fn route(&mut self, i: usize) -> R {
        self.send_route(i)?;
        if i == 0 && self.fx_live {
            self.send_route(7)?;
        }
        if self.song_live && (i == 0 || song::OUTS.iter().any(|l| l.0 == i)) {
            self.song_routes()?;
        }
        Ok(())
    }
    fn send_route(&mut self, i: usize) -> R {
        let r = self.route_fx(i);
        if i == 0 {
            self.near = self.hears_mic();
        }
        let len = if self.feat.mix2 { 26 } else { 22 };
        let (mut l, mut rr) = (vec![0u8; len], vec![0u8; len]);
        for o in 0..6 {
            if r[o] && OUT_POS[o].1 < len {
                l[OUT_POS[o].0] = 0x20;
                rr[OUT_POS[o].1] = 0x20;
            }
        }
        if !self.mini {
            let h = self.st.full.preset().tune_route(i);
            l[len - 1] = h;
            rr[len - 1] = h;
        }
        let (a, b) = IN_ID[i];
        self.dev()?.set_routing(a, &l)?;
        self.dev()?.set_routing(b, &rr)
    }
    /// مرة وحدة في الصغير
    fn smp_boot(&mut self) {
        if self.mini && !std::mem::replace(&mut self.st.smp_own, true) {
            self.st.route[7] = sample_own(self.st.route[7], self.st.smp_ok);
            self.mark();
        }
    }
    fn sample_route(&self) -> [bool; 6] {
        sample_to(self.st.route[7], self.mini, self.feat.mix2)
    }
    fn route_bits(&self, i: usize) -> [bool; 6] {
        let mut r = if i == 7 { self.sample_route() } else { self.st.route[i] };
        if !self.feat.mix2 {
            r[5] = false;
        }
        let ch = IN_CH[i];
        if i == 0 && self.mic_test {
            r[0] = true;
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
        // «اسمع الستريم» بعد الكتم، عشان تسمع اللي يوصلهم بالضبط
        let mon = self.st.monitor as usize;
        if (1..6).contains(&mon) {
            r[0] = r[mon] || (i == 0 && self.mic_test && r[0]);
        }
        r
    }

    // ---------- مغيّر الصوت و«صوتي بس» ----------
    // الاثنين بنفس الطريق: صوت المايك يجي للبرنامج ويرجع من السامبل. fx_live يعني الطريق شغال، أياً كان السبب
    fn wants_voice(&self) -> bool {
        self.fx_on || self.st.solo.on
    }
    /// الصوت متغير الحين
    fn fx_now(&self) -> bool {
        self.fx_live && self.fx_on
    }
    fn way(&self) -> Way {
        Way { fx: if self.fx_on { self.st.fx.clone() } else { Fx::plain() }, solo: self.st.solo.on.then_some(self.st.solo.v) }
    }
    /// بعد ما يتغير أي واحد منهم: يشغل الطريق أو يوقفه أو يعطيه الجديد
    fn voice_sync(&mut self) {
        if !self.wants_voice() {
            self.fx_retry = None;
            self.fx_stop();
            return;
        }
        match &self.voice {
            Some(v) => {
                v.set(self.way());
                // مغيّر الصوت اشتغل أو طفى و«صوتي بس» شغال: سماعة الشخص تتبدل
                if self.dev.is_some() && self.near != self.hears_mic() {
                    let r = self.route(0);
                    self.guard(r);
                }
                self.song_sync();
                self.sb_mon_sync();
            }
            None if self.dev.is_some() => self.fx_start(),
            None => {}
        }
    }
    fn fx_start(&mut self) {
        self.fx_id = self.fx_id.wrapping_add(1);
        self.fx_err.clear();
        self.talk = false;
        self.voice = Some(Voice::start(self.fx_id, self.way(), self.mic_muted(), self.tx.clone()));
    }
    fn fx_stop(&mut self) {
        let was = self.fx_live;
        self.fx_live = false;
        self.song_sync();
        if was && self.dev.is_some() {
            let r = self.fx_routes();
            self.guard(r);
        }
        self.voice = None;
        self.sb_mon_sync();
    }

    // ---------- الأغنية توطى مع الكلام ----------
    fn duck_sync(&mut self) {
        let s = self.st.duck.clone();
        match &self.duck {
            Some(d) if s.on => d.set(s),
            None if s.on => self.duck = Some(duck::Duck::start(s, self.tx.clone())),
            // يرجّع المستويات قبل ما يوقف
            _ => {
                self.duck = None;
                self.duck_low = false;
            }
        }
    }

    // ---------- الأغاني مع مغيّر الصوت ----------
    /// يشغلها أو يوقفها على حسب الزر ومغيّر الصوت. الزر نفسه ما يغيّره إلا الشخص: لو صارت مشكلة نحاول مرة ثانية لحالنا
    fn song_sync(&mut self) {
        let want = self.st.fx_songs && self.fx_now() && self.dev.is_some();
        if !want {
            self.song_retry = None;
            self.song_tries = 0;
            self.song_flips = 0;
            self.song_err.clear();
        }
        if want == self.song.is_some() {
            return;
        }
        if want {
            self.song_retry = None;
            self.song_id = self.song_id.wrapping_add(1);
            self.song = Some(Songs::start(self.song_id, self.st.fx.clone(), self.song_now().ways(self.song_game.is_some_and(|t| t.elapsed() < Duration::from_secs(60))), self.tx.clone()));
        } else {
            self.song_end();
        }
    }
    /// الأغاني المتغيرة طالعة من هذي القناة الحين، فصوتها وكتمها نتركهم لين تخلص
    fn song_has(&self, ch: usize) -> bool {
        self.song_live && !self.song_way.shared && ch == song::OUTS[self.song_way.out].1
    }
    /// صوت الشخص المتغير طالع من قناة السامبل: تبقى كاملة ومفتوحة، وفيدرها وكتمها للساوند بورد بس
    fn my_voice(&self, ch: usize) -> bool {
        self.fx_live && ch == SAMPLE
    }
    /// قناة نستخدمها الحين لشي ثاني، فالكتم والمستوى ما يوصلون لها
    fn held(&self, ch: usize) -> bool {
        self.song_has(ch) || self.my_voice(ch)
    }
    fn song_end(&mut self) {
        let was = std::mem::replace(&mut self.song_live, false);
        if was && self.dev.is_some() {
            let ch = song::OUTS[self.song_way.out].1;
            let r = self.song_routes().and_then(|_| {
                if self.song_way.shared {
                    return Ok(());
                }
                let v = self.st.vol[ch];
                self.send_vol(ch, v)?;
                let m = self.fader_of(ch).map(|f| self.fader_mutes_channel(f)).unwrap_or(false);
                self.dev()?.set_muted(ch, m)
            });
            self.guard(r);
        }
        self.song = None;
    }
    fn song_msg(&mut self, id: u32, r: Result<song::Way, String>) {
        if id != self.song_id || self.song.is_none() {
            return;
        }
        match r {
            Ok(way) => {
                self.song_way = way;
                self.song_vol = self.song_level();
                self.song_want = self.song_vol;
                if !way.shared {
                    let ch = song::OUTS[way.out].1;
                    let r = self.song_out().and_then(|_| self.dev()?.set_muted(ch, false));
                    self.guard(r);
                    if self.dev.is_none() {
                        return;
                    }
                }
                self.song_live = true;
                self.song_since = Some(Instant::now());
                self.song_err.clear();
                self.song_gain();
                let r = self.song_routes();
                self.guard(r);
            }
            Err(why) => {
                let was = self.song_live;
                self.song_end();
                if was && why == song::BUSY {
                    // فتح برنامج على القناة اللي نطلع منها: ندوّر غيرها على طول
                    if self.song_way.out == 0 {
                        self.song_game = Some(Instant::now());
                    }
                    let quick = self.song_since.is_some_and(|t| t.elapsed() < Duration::from_secs(5));
                    self.song_flips = if quick { self.song_flips.saturating_add(1) } else { 0 };
                    let rest = song::rest(self.song_flips);
                    self.song_retry = Some(Instant::now() + rest);
                    if rest.is_zero() {
                        return;
                    }
                    // ترجع الأغنية على قناتها وتبقى، ونقول له ليش ما تتغير
                    self.song_err = why;
                    self.push_state();
                    return;
                }
                if self.song_since.take().is_some_and(|t| t.elapsed() > Duration::from_secs(10)) {
                    self.song_tries = 0;
                }
                self.song_tries = self.song_tries.saturating_add(1);
                self.song_retry = Some(Instant::now() + song::again(self.song_tries, &why));
                let err = if !song::tell(self.song_tries, &why) { String::new() } else if why.is_empty() { "fail".into() } else { why };
                if err == self.song_err && !was {
                    return;
                }
                self.song_err = err;
            }
        }
        self.push_state();
    }
    /// العلامات والمستويات الحين. القناة اللي علاماتها غير تبقى على صوتها الأصلي
    fn song_now(&self) -> song::Now {
        let row = |(i, ch, _): (usize, usize, &str)| {
            let mut r = self.route_bits(i);
            r[3] = false;
            if self.fader_of(ch).is_some_and(|f| self.fader_mutes_channel(f)) { [false; 6] } else { r }
        };
        song::Now { rows: song::LINES.map(row), vols: song::LINES.map(|l| self.st.vol[l.1]), outs: song::OUTS.map(row), ovols: song::OUTS.map(|l| self.st.vol[l.1]), hear: self.mic_test }
    }
    /// مستوى القناة اللي نطلع منها لحالنا: Game كاملة، وغيرها على مستوى الأغنية نفسها، عشان لو طلع منها تنبيه ما يصير عالي
    fn song_level(&self) -> u8 {
        let on = self.song_way.lines();
        if self.song_way.out == 0 { 255 } else { (0..song::LINES.len()).filter(|&k| on[k]).map(|k| self.st.vol[song::LINES[k].1]).max().unwrap_or(255) }
    }
    fn song_out(&mut self) -> R {
        let (ch, v) = (song::OUTS[self.song_way.out].1, self.song_vol);
        if !self.mini && ch != GAME {
            if let Some(f) = self.fader_of(ch) {
                self.aim[f] = Some((v, Instant::now()));
            }
        }
        self.dev()?.set_volume(ch, v)
    }
    fn song_routes(&mut self) -> R {
        for l in song::OUTS.iter().rev() {
            self.send_route(l.0)?;
        }
        Ok(())
    }
    fn song_gain(&mut self) {
        if self.song.is_none() || !self.song_live {
            return;
        }
        let now = self.song_now();
        if !now.holds(&self.song_way) {
            // غيّر التوجيه أو المستوى وما عادت تنفع مع البرنامج اللي عليها
            self.song_end();
            self.song_retry = Some(Instant::now());
            return;
        }
        if !self.song_way.shared {
            let v = self.song_level();
            if v != self.song_want {
                self.song_want = v;
                self.song_vol = v;
                let r = self.song_out();
                self.guard(r);
            }
        }
        let (_, inc) = now.plan(&self.song_way);
        let Some(s) = self.song.as_ref() else { return };
        s.out(if self.song_way.shared { self.st.vol[song::OUTS[self.song_way.out].1] } else { self.song_vol });
        for (k, (i, ch, _)) in song::LINES.into_iter().enumerate() {
            let mut r = self.route_bits(i);
            r[3] = false;
            let off = !inc[k] || !r.iter().any(|x| *x) || self.fader_of(ch).is_some_and(|f| self.fader_mutes_channel(f));
            s.gain(k, if off { 0.0 } else { song::loud(self.st.vol[ch]) });
        }
    }
    fn fx_routes(&mut self) -> R {
        for i in 0..8 {
            self.send_route(i)?;
        }
        // السامبل كامل وقت التغيير عشان صوتك يطلع بنفس مستواه، وبعده يرجع مثل ما كان: مستواه أو مكتوم
        let f = self.fader_of(SAMPLE);
        if f.is_some_and(|f| self.fader_down(f)) {
            self.down |= 1 << SAMPLE;
        } else {
            self.down &= !(1 << SAMPLE);
        }
        self.sb_loud();
        let v = self.want(SAMPLE);
        self.send_vol(SAMPLE, v)?;
        let m = !self.fx_live && f.is_some_and(|f| self.fader_mutes_channel(f));
        self.dev()?.set_muted(SAMPLE, m)
    }
    fn talk_msg(&mut self, id: u32, on: bool) {
        if id != self.fx_id || self.voice.is_none() {
            return;
        }
        self.talk = on;
        if self.dev.is_some() && self.hears_mic() && self.route_bits(0)[0] {
            let r = self.send_route(0);
            self.guard(r);
        }
    }
    fn fx_msg(&mut self, id: u32, r: Option<String>) {
        if id != self.fx_id || self.voice.is_none() {
            return;
        }
        match r {
            None => {
                if !self.wants_voice() {
                    self.voice = None;
                    return;
                }
                self.fx_live = true;
                self.fx_tries = 0;
                self.fx_err.clear();
                self.solo_err.clear();
                if self.dev.is_some() {
                    let r = self.fx_routes();
                    self.guard(r);
                }
                self.sb_mon_sync();
                self.song_sync();
            }
            Some(why) => {
                let was = self.fx_live;
                self.fx_live = false;
                self.voice = None;
                self.song_sync();
                if self.dev.is_some() {
                    let r = self.fx_routes();
                    self.guard(r);
                }
                self.sb_mon_sync();
                if self.wants_voice() {
                    if was {
                        self.fx_tries = FX_TRIES;
                    }
                    if self.fx_tries > 0 {
                        // كان شغال ووقف (مثلا الجهاز انفصل): نحاول مرة ثانية بعد شوي
                        self.fx_tries -= 1;
                        self.fx_retry = Some(Instant::now() + Duration::from_secs(2));
                    } else {
                        let why = if why.is_empty() { "fail".to_string() } else { why };
                        if std::mem::take(&mut self.fx_on) {
                            self.fx_err = why.clone();
                        }
                        // «صوتي بس» خيار ثابت: ما نطفيه على الشخص. صوته يمشي عادي لين يضبط
                        if self.st.solo.on {
                            self.solo_err = why;
                            self.fx_retry = Some(Instant::now() + Duration::from_secs(15));
                        }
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
        self.fx_tries = 0;
        self.voice_sync();
        self.push_state();
    }

    // ---------- الساوند بورد ----------
    fn sb_dir() -> std::path::PathBuf {
        crate::sb::dir()
    }
    fn board(&mut self) -> &Board {
        if self.board.is_none() {
            let b = Board::start(self.tx.clone());
            self.sb_vol = self.sb_want();
            b.send(Cmd::Vol(self.sb_vol));
            b.send(Cmd::Mon(self.sb_mon()));
            b.send(Cmd::Fx(self.sb_fx()));
            for (i, s) in self.st.sb.slots.iter().enumerate() {
                b.send(Cmd::Gain(i, s.gain as f32 / 100.0));
                b.send(Cmd::Mode(i, s.mode, s.rnd));
                Self::sb_load(&b, i, s);
            }
            self.board = Some(b);
        }
        self.board.as_ref().unwrap()
    }
    /// يحمّل كل أصوات الخانة
    fn sb_load(b: &Board, i: usize, s: &Slot) {
        for (k, t) in s.tracks().into_iter().enumerate() {
            b.send(Cmd::Load(i, k, Self::sb_dir().join(&t.file)));
            b.send(Cmd::Trim(i, k, t.a, t.b));
        }
    }
    /// مستوى الساوند بورد. وصوت الشخص طالع من السامبل تبقى كاملة، فكتمها ومستواها يمشون على الأصوات من هنا
    fn sb_want(&self) -> f32 {
        let v = self.st.sb.vol as f32 / 100.0;
        if !self.my_voice(SAMPLE) {
            v
        } else if self.fader_of(SAMPLE).is_some_and(|f| self.fader_mutes_channel(f)) {
            0.0
        } else {
            v * song::loud(self.st.vol[SAMPLE])
        }
    }
    fn sb_loud(&mut self) {
        let v = self.sb_want();
        if let Some(b) = self.board.as_ref().filter(|_| v != self.sb_vol) {
            b.send(Cmd::Vol(v));
            self.sb_vol = v;
        }
    }
    /// وقت مغيّر الصوت قناة السامبل ما توصل للسماعات، فنحتاج نسخة لك
    fn sb_mon(&self) -> Vec<&'static str> {
        if !(self.fx_live && self.sample_route()[0]) {
            return vec![];
        }
        // وقت «والأغاني بعد» قناة System تتغير مع صوتك، فالنسخة عليها تتغير مرتين. Chat ما تتغير، وما نستخدمها لو توصل لأصحابك
        let r = self.route_bits(1);
        if self.song_live && r[0] && !r[2] {
            vec!["Chat", "System"]
        } else {
            vec!["System"]
        }
    }
    /// الأصوات تطلع على اللي مختاره في مغيّر الصوت
    fn sb_fx(&self) -> Option<Fx> {
        self.fx_now().then(|| self.st.fx.clone())
    }
    fn sb_mon_sync(&self) {
        if let Some(b) = &self.board {
            b.send(Cmd::Mon(self.sb_mon()));
            b.send(Cmd::Fx(self.sb_fx()));
        }
    }
    fn sb_boot(&mut self) {
        crate::sb::set_dir(&self.st.sb.dir);
        if self.st.sb.slots.is_empty() {
            self.st.sb.slots.push(Slot::default());
        }
        self.sb_len = self.st.sb.slots.iter().map(|s| vec![0.0; s.tracks().len()]).collect();
        if self.st.sb.slots.iter().any(|s| !s.file.is_empty()) {
            self.board();
        }
        self.back_sync();
        self.keys_update();
    }
    /// يشغل أو يطفي ماسك آخر الثواني حسب الإعداد
    fn back_sync(&mut self) {
        let sb = &mut self.st.sb;
        sb.back_s = sb.back_s.clamp(crate::sb::BACK.0, crate::sb::BACK.1);
        if !sb.back {
            self.back = None;
        } else if let Some(b) = self.back.as_ref().filter(|b| b.src() == sb.src) {
            b.secs(sb.back_s);
        } else {
            self.back = Some(Back::start(sb.src, sb.back_s));
        }
    }
    /// يحفظ آخر الثواني، وبعدها نفس سؤال «وين تحطه»
    fn back_save(&mut self) {
        // ضغطتين ورا بعض بالغلط: الثانية ما تمسح اللي انحفظ قبل لحظة
        if self.back_t.is_some_and(|t| t.elapsed() < Duration::from_millis(1000)) {
            return;
        }
        if let Some(b) = &self.back {
            self.back_t = Some(Instant::now());
            self.sb_err.clear();
            b.save(Self::sb_dir(), self.tx.clone());
        }
    }
    /// نقول للواجهة أي أزرار تسجلها: الخانات اللي فيها صوت، وكلها وقت سؤال التسجيل
    fn keys_update(&mut self) {
        let filled: Vec<bool> = self.st.sb.slots.iter().map(|s| !s.file.is_empty()).collect();
        let k = (filled, self.ask_until.is_some(), self.st.sb.back);
        if self.keys_sent.as_ref() != Some(&k) {
            self.keys_sent = Some(k.clone());
            let _ = self.px.send_event(Ev::SbKeys(k.0, k.1, k.2));
        }
    }
    fn sb_used(&self, f: &str) -> bool {
        self.st.sb.slots.iter().any(|s| s.file == f || s.more.iter().any(|t| t.file == f)) || self.pend.as_ref().is_some_and(|p| p.0 == f)
    }
    fn sb_forget(&self, f: String) {
        if !f.is_empty() && !f.contains(['/', '\\']) && !self.sb_used(&f) {
            let _ = std::fs::remove_file(Self::sb_dir().join(&f));
        }
    }
    /// قناة السامبل مو موصلة لأي مكان: الزر بيشتغل وما يسمعه أحد، فنوصلها للسماعات والشات والستريم
    fn sb_route_init(&mut self) {
        // الصغير يوصلها من نفسه (sample_to)، ومربعات الشخص ما نلمسها
        if self.mini {
            return;
        }
        // الستريم 2 ما ينحسب لو الجهاز ما يعرفه
        let two = self.dev.is_none() || self.feat.mix2;
        if !sb_lost(&self.st.route[7], two) {
            return;
        }
        self.st.route[7] = [true, true, true, false, false, true];
        if self.dev.is_some() {
            let r = self.route(7);
            self.guard(r);
        }
        self.sb_mon_sync();
        self.mark();
        self.push_state();
    }
    fn sb_set(&mut self, i: usize, file: String, name: String) {
        if i >= self.st.sb.slots.len() || file.contains(['/', '\\']) {
            return;
        }
        let old = self.st.sb.slots[i].tracks();
        self.sb_len.resize(self.st.sb.slots.len(), vec![]);
        if file.is_empty() {
            // يشيل كل أصوات الخانة
            self.st.sb.slots[i].set_tracks(vec![]);
            self.sb_len[i].clear();
            old.into_iter().for_each(|t| self.sb_forget(t.file));
            if let Some(b) = &self.board {
                b.send(Cmd::Clear(i));
            }
        } else {
            // صوت جديد مكان الأول، وبدون قص
            self.board();
            let s = &mut self.st.sb.slots[i];
            (s.name, s.file, s.a, s.b) = (name, file, 0, 0);
            self.sb_new(i, 0);
            if let Some(t) = old.into_iter().next() {
                self.sb_forget(t.file);
            }
        }
        self.keys_update();
        self.pads();
        self.mark();
    }
    /// صوت جديد انحط في الخانة i مكان k: يتحمّل
    fn sb_new(&mut self, i: usize, k: usize) {
        self.sb_route_init();
        self.sb_len.resize(self.st.sb.slots.len(), vec![]);
        if self.sb_len[i].len() <= k {
            self.sb_len[i].resize(k + 1, 0.0);
        }
        self.sb_len[i][k] = 0.0;
        if let Some(t) = self.st.sb.slots[i].tracks().get(k) {
            let b = self.board();
            b.send(Cmd::Load(i, k, Self::sb_dir().join(&t.file)));
            b.send(Cmd::Trim(i, k, t.a, t.b));
        }
    }
    /// يزيد صوت على أصوات الخانة
    fn sb_more(&mut self, i: usize, t: Track) {
        if i >= self.st.sb.slots.len() || t.file.is_empty() || t.file.contains(['/', '\\']) {
            return;
        }
        self.board();
        let s = &mut self.st.sb.slots[i];
        let mut v = s.tracks();
        let k = v.len();
        v.push(t);
        s.set_tracks(v);
        self.sb_new(i, k);
        self.keys_update();
        self.pads();
        self.mark();
    }
    /// يشيل صوت واحد من أصوات الخانة
    fn sb_less(&mut self, i: usize, k: usize) {
        let Some(s) = self.st.sb.slots.get_mut(i) else { return };
        let mut v = s.tracks();
        if k >= v.len() {
            return;
        }
        let t = v.remove(k);
        s.set_tracks(v);
        if self.sb_len.get(i).is_some_and(|l| k < l.len()) {
            self.sb_len[i].remove(k);
        }
        if let Some(b) = &self.board {
            b.send(Cmd::Del(i, k));
        }
        self.sb_forget(t.file);
        self.keys_update();
        self.pads();
        self.mark();
    }
    /// سامبلر البروفايل الرسمي: الملفات تنسخ في خيط لحاله، وترجع لنا رسالة sbofficial
    fn sb_official(&self, xml: &str) {
        let list = full::samples(xml);
        if list.is_empty() {
            return;
        }
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            for (i, mode, rnd, files) in list {
                let v: Vec<Track> = files.into_iter().filter_map(|(f, a, b)| crate::official_sound(&f, a, b)).collect();
                if !v.is_empty() {
                    let _ = tx.send(Msg::Ui(json!({"t": "sbofficial", "i": i, "mode": mode, "rnd": rnd, "v": v})));
                }
            }
        });
    }
    /// يسحب الصوت من خانة لخانة: ينتقل ومعه اسمه ومستواه وقصّه، والخانتين يتبادلون لو الثانية فيها صوت. الأزرار تبقى للخانات
    fn sb_swap(&mut self, i: usize, j: usize) {
        let n = self.st.sb.slots.len();
        if i == j || i >= n || j >= n {
            return;
        }
        self.st.sb.slots.swap(i, j);
        // وظيفة الزر تبقى للزر، واللي ينتقل الأصوات
        let sl = &mut self.st.sb.slots;
        ((sl[i].mode, sl[i].rnd), (sl[j].mode, sl[j].rnd)) = ((sl[j].mode, sl[j].rnd), (sl[i].mode, sl[i].rnd));
        self.sb_len.resize(n, vec![]);
        self.sb_len.swap(i, j);
        for p in &mut self.sb_play {
            p.slot = if p.slot == i { j } else if p.slot == j { i } else { p.slot };
        }
        if let Some(b) = &self.board {
            b.send(Cmd::Swap(i, j));
            for k in [i, j] {
                let s = &self.st.sb.slots[k];
                b.send(Cmd::Gain(k, s.gain as f32 / 100.0));
                b.send(Cmd::Mode(k, s.mode, s.rnd));
            }
        }
        self.keys_update();
        self.pads();
        self.mark();
        self.push_state();
    }
    /// ضغطة على الخانة. hold: بيجينا خبر ترك الزر، tell: تطلع على الشاشة
    fn sb_start(&mut self, i: usize, hold: bool, tell: bool) {
        if self.st.sb.slots.get(i).is_none_or(|s| s.file.is_empty()) {
            return;
        }
        self.sb_route_init();
        self.sb_mon_sync();
        self.board().send(Cmd::Press { i, hold, tell });
    }
    /// ينقل ملفات الخانات لمجلد ثاني يختاره الشخص (فاضي = مجلد البرنامج)، والتسجيلات الجديدة تنحفظ فيه
    fn sb_move(&mut self, to: &str) {
        let old = Self::sb_dir();
        let new = if to.is_empty() { crate::sb::default_dir() } else { std::path::PathBuf::from(to) };
        if self.rec.is_some() || self.rec_busy {
            return self.js("TOAST('sb_dirbusy',1)".into());
        }
        let same = |a: &std::path::Path, b: &std::path::Path| a.canonicalize().ok().zip(b.canonicalize().ok()).is_some_and(|(a, b)| a == b);
        if std::fs::create_dir_all(&new).is_err() || !new.is_dir() {
            return self.js("TOAST('sb_dirbad',1)".into());
        }
        if same(&old, &new) {
            return;
        }
        {
            // ننسخ كل شي أول، ولو فشل ملف نرجع كأن ما صار شي
            let mut names: Vec<String> = self.st.sb.slots.iter().flat_map(|s| s.tracks()).map(|t| t.file).chain(self.pend.iter().map(|p| p.0.clone())).collect();
            names.sort();
            names.dedup();
            let mut done: Vec<(String, String)> = vec![];
            let mut ok = true;
            for f in &names {
                let src = old.join(f);
                if !src.is_file() {
                    // ملف ضايع من قبل: الخانة تبقى مثل ما هي
                    done.push((f.clone(), f.clone()));
                    continue;
                }
                // ملف بنفس الاسم موجود هناك وهو مو حقنا: ما نكتب فوقه
                let p = std::path::Path::new(f);
                let (stem, ext) = (p.file_stem().and_then(|s| s.to_str()).unwrap_or("sound"), p.extension().and_then(|s| s.to_str()).unwrap_or("wav"));
                let name = crate::sb::free_name(&new, stem, ext);
                if std::fs::copy(&src, new.join(&name)).is_err() {
                    let _ = std::fs::remove_file(new.join(&name));
                    ok = false;
                    break;
                }
                done.push((f.clone(), name));
            }
            if !ok {
                for (f, n) in &done {
                    if old.join(f).is_file() {
                        let _ = std::fs::remove_file(new.join(n));
                    }
                }
                return self.js("TOAST('sb_dirbad',1)".into());
            }
            for (f, n) in &done {
                if new.join(n).is_file() {
                    let _ = std::fs::remove_file(old.join(f));
                }
                for s in self.st.sb.slots.iter_mut() {
                    for x in std::iter::once(&mut s.file).chain(s.more.iter_mut().map(|t| &mut t.file)).filter(|x| *x == f) {
                        *x = n.clone();
                    }
                }
                if let Some(p) = self.pend.as_mut().filter(|p| &p.0 == f) {
                    p.0 = n.clone();
                }
            }
        }
        self.st.sb.dir = if same(&new, &crate::sb::default_dir()) { String::new() } else { new.to_string_lossy().into_owned() };
        crate::sb::set_dir(&self.st.sb.dir);
        if let Some(b) = &self.board {
            for (i, s) in self.st.sb.slots.iter().enumerate() {
                Self::sb_load(b, i, s);
            }
        }
        self.save();
        self.push_state();
        self.js("TOAST('sb_dirok')".into());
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
            self.rec = Some(Rec::start(self.st.sb.src, Self::sb_dir(), self.tx.clone()));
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
    /// تسجيل جاهز: نسأل وين ينحط
    fn rec_got(&mut self, r: Result<(String, f32), String>) {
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
    fn sb_msg(&mut self, ev: SbEv) {
        match ev {
            SbEv::Playing(v) => {
                if !v.is_empty() {
                    self.sb_err.clear();
                }
                self.sb_play = v;
                self.pads();
            }
            SbEv::Loaded(i, k, r) => {
                // خبر متأخر عن صوت انشال
                if let Some(l) = self.sb_len.get_mut(i).and_then(|v| v.get_mut(k)) {
                    *l = match r {
                        Ok(s) => s.max(0.01),
                        Err(_) => -1.0,
                    };
                }
            }
            SbEv::Did(i, k) => {
                let t = self.st.sb.slots.get(i).map(|s| s.tracks()).unwrap_or_default();
                let name = t.get(k.unwrap_or(0)).map(|t| t.name.clone()).unwrap_or_default();
                let _ = self.px.send_event(Ev::Osd(json!({"k": "sb", "i": i, "name": name, "off": k.is_none()})));
                return;
            }
            SbEv::Err(e) => self.sb_err = e,
            SbEv::Wave(i, k, w) => return self.js(format!("WAVE({i},{},{k})", json!(w))),
            SbEv::Rec(r) => {
                self.rec = None;
                self.rec_t = None;
                self.rec_busy = false;
                // وصل الحد الأقصى وهو ماسك الزر: ينحفظ بعد على نفس الزر
                let held = self.rec_pad.take().map(|p| (p.0, true));
                let to = self.rec_to.take().or(held);
                match r {
                    // تسجيل من زر في المكسر الكبير: ينحفظ على نفس الزر على طول
                    Ok((file, _)) if to.is_some() => {
                        let (i, keep) = to.unwrap_or((0, false));
                        if keep && self.st.sb.slots.get(i).is_some_and(|s| s.file.is_empty()) {
                            self.sb_set(i, file, String::new());
                            let _ = self.px.send_event(Ev::Osd(json!({"k": "recput", "i": i})));
                        } else {
                            self.sb_forget(file);
                            let _ = self.px.send_event(Ev::Osd(json!({"k": "hide"})));
                        }
                        self.pads();
                    }
                    Err(_) if to.is_some_and(|t| !t.1) => {
                        let _ = self.px.send_event(Ev::Osd(json!({"k": "hide"})));
                        self.pads();
                    }
                    r => {
                        if r.is_err() {
                            self.pads();
                        }
                        self.rec_got(r);
                    }
                }
            }
            SbEv::Back(r) => self.rec_got(r),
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
            } else if !self.held(ch) {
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
            } else if !self.held(ch) {
                self.dev()?.set_muted(ch, false)?;
                if self.feat.out_fix && (ch == HEADPHONES || ch == LINEOUT) {
                    let v = self.st.vol[ch];
                    self.send_vol(ch, v)?;
                }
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
    /// نزل زر كتم الفيدر
    fn mute_down(&mut self, f: usize) -> R {
        let on = self.st.faders[f].muted || self.st.faders[f].all;
        self.mute_p[f] = match (on, self.fader_mutes_channel(f)) {
            (false, _) => Press::Made,
            (true, true) => Press::No,
            (true, false) => Press::Wait,
        };
        if self.mute_p[f] == Press::Wait { Ok(()) } else { self.fader_mute(f, false) }
    }
    /// بقى ماسكه نص ثانية
    fn mute_hold(&mut self, f: usize) -> R {
        if std::mem::take(&mut self.mute_p[f]) == Press::No { Ok(()) } else { self.fader_mute(f, true) }
    }
    fn mute_up(&mut self, f: usize) -> R {
        if std::mem::take(&mut self.mute_p[f]) == Press::Wait { self.fader_mute(f, false) } else { Ok(()) }
    }
    fn cough_down(&mut self) -> R {
        let c = &mut self.st.cough;
        if !c.toggle || !(c.on || c.all) {
            c.on = true;
            self.mute_p[4] = Press::Made;
        } else if c.all || c.mfn == 0 {
            c.on = false;
            c.all = false;
            self.mute_p[4] = Press::No;
        } else {
            self.mute_p[4] = Press::Wait;
            return Ok(());
        }
        self.cough_apply()
    }
    fn cough_hold(&mut self) -> R {
        if !self.st.cough.toggle || std::mem::take(&mut self.mute_p[4]) == Press::No {
            return Ok(());
        }
        self.st.cough.on = true;
        self.st.cough.all = true;
        self.cough_apply()
    }
    fn cough_up(&mut self) -> R {
        let p = std::mem::take(&mut self.mute_p[4]);
        if self.st.cough.toggle && p != Press::Wait {
            return Ok(());
        }
        self.st.cough.on = false;
        self.st.cough.all = false;
        self.cough_apply()
    }

    // ---------- المايك ----------
    /// -59 آخر السلايدر: ما فيه عزل أبداً، والهوا يطلع مثل ما هو. من -58 وفوق يشتغل
    fn gate_on(&self) -> bool {
        self.st.mic.gate.on && self.st.mic.gate.thr > gate::OFF
    }
    /// الحد اللي يوصل للجهاز: حد الشخص، وما ينزل داخل ضجة الغرفة
    fn gate_thr(&self) -> i8 {
        if !self.gate_on() {
            return gate::OFF;
        }
        if self.room.open() { gate::OFF } else { self.room.limit(self.st.mic.gate.thr) }
    }
    /// بدا يتكلم: نفتحها وتبقى مفتوحة لين يسكت، فما ينقطع كلامه. وترجع للحد، ويمشي مع ضجة الغرفة
    fn gate_follow(&mut self) -> R {
        let thr = self.gate_thr();
        let turn = (thr == gate::OFF) != (self.gate_sent == gate::OFF);
        if !self.gate_on() || (!turn && (thr - self.gate_sent).abs() < 2) {
            return Ok(());
        }
        self.gate_send(thr)
    }
    fn gate_send(&mut self, thr: i8) -> R {
        self.gate_sent = thr;
        self.dev()?.set_mic_params(&[(0x30200, f32b(thr as f32))])?;
        self.dev()?.set_effects(&[(0x0011, thr as i32)])
    }
    /// البرنامج يقفل وهو يتكلم: ما بيبقى أحد يرجع الحد بعدنا
    fn gate_rest(&mut self) {
        if self.gate_on() && self.gate_sent == gate::OFF && self.dev.is_some() {
            let _ = self.gate_send(self.room.limit(self.st.mic.gate.thr));
        }
    }
    fn mic_all(&mut self) -> R {
        let m = self.st.mic.clone();
        let mut gain = [0u8; 4];
        let g = m.gain[m.kind.min(2) as usize].min(72);
        gain[2..4].copy_from_slice(&g.to_le_bytes());
        // الكسب تغيّر: ضجة الغرفة تغيرت معه، فنتعلمها من جديد
        if self.room_for != (m.kind, g) {
            self.room_for = (m.kind, g);
            self.room = gate::Room::new();
        }
        let on = self.gate_on();
        let thr = self.gate_thr();
        self.gate_sent = thr;
        let atten = if on { gate_atten(m.gate.atten) } else { GATE_ATTEN[0] };
        // الجهاز ما عنده أمر يطفي الكومبريسر، فنرسل له ضبط ما يغير الصوت: 1:1 وبدون تعويض
        let comp = if m.comp.on { m.comp.clone() } else { Comp { thr: 0, ratio: 0, makeup: 0, ..m.comp.clone() } };
        let ratio = RATIOS[(comp.ratio as usize).min(14)];
        let mut p: Vec<(u32, [u8; 4])> = vec![
            (0x000, [(m.kind == 1) as u8, 0, 0, 0]),
            (0x001 + m.kind.min(2) as u32, gain),
            (0x30200, f32b(thr as f32)),
            (0x30400, f32b(m.gate.attack as f32)),
            (0x30600, f32b(m.gate.release as f32)),
            (0x30900, f32b(atten as f32)),
            (0x60200, f32b(comp.thr as f32)),
            (0x60300, f32b(ratio)),
            (0x60400, f32b(comp.attack as f32)),
            (0x60600, f32b(comp.release as f32)),
            (0x60700, f32b(comp.makeup as f32)),
            (0x70100, f32b(m.bleep as f32 * 65536.0)),
        ];
        let keys = [(0x40000, 0x40001), (0x40003, 0x40004), (0x40006, 0x40007), (0x50000, 0x50001), (0x50003, 0x50004), (0x50006, 0x50007)];
        for (i, (kf, kg)) in keys.iter().enumerate() {
            p.push((*kf, f32b(m.freq[i])));
            p.push((*kg, f32b(m.eq[i] as f32)));
        }
        self.dev()?.set_mic_params(&p)?;
        let muted = self.mic_muted();
        let mut fx: Vec<(u32, i32)> = vec![
            (0x000b, m.deess as i32),
            (0x0010, m.gate_mode as i32),
            (0x0011, thr as i32),
            (0x0014, on as i32),
            (0x0015, atten as i32),
            (0x0016, m.gate.attack as i32),
            (0x0017, m.gate.release as i32),
            (0x013d, comp.thr as i32),
            (0x013c, comp.ratio as i32),
            (0x013e, comp.attack as i32),
            (0x013f, comp.release as i32),
            (0x0140, comp.makeup as i32),
            (0x0073, m.bleep as i32),
            (0x0158, muted as i32),
        ];
        if !self.mini {
            fx.extend(full::eq_keys(&m.freq, &m.eq));
        }
        self.dev()?.set_effects(&fx)
    }

    // ---------- قراءة الجهاز ----------
    fn poll(&mut self) {
        let r = match self.dev.as_mut() {
            Some(d) => d.buttons(),
            None => return,
        };
        let (pressed, vols, turn) = match r {
            Ok(x) => x,
            Err(e) => return self.lost(&e),
        };
        let mut changed = false;
        // الأربعة تحت مرة وحدة: الجهاز ينطفي مع الكمبيوتر، فما ننزل الأصوات ونحفظها كذا. لو بقت كذا ثانيتين فهي صدق
        let mut hold = false;
        if self.mini && faders_unread(vols) && self.seen.iter().any(|s| s.is_some_and(|x| x > 0)) {
            hold = self.zero_t.get_or_insert_with(Instant::now).elapsed() < Duration::from_secs(2);
        } else {
            self.zero_t = None;
        }
        // فيدر ما قال الجهاز موقعه من أول ما اتصلنا: أول موقع صحيح يقوله هو الصوت، والباقي ما نلمسها
        let mut learned = false;
        for f in 0..4 {
            if self.unread[f] && vols[f] > 0 {
                self.unread[f] = false;
                learned = true;
                let ch = self.st.faders[f].ch;
                self.seen[f] = Some(vols[f]);
                if !self.song_has(ch) && self.st.vol[ch] != vols[f] {
                    self.st.vol[ch] = vols[f];
                    let r = self.send_vol(ch, vols[f]);
                    self.guard(r);
                    changed = true;
                }
            }
        }
        if learned {
            // لو الجهاز نزّل الباقي معه: ترجع على صوتها المحفوظ
            for f in 0..4 {
                if self.unread[f] {
                    let ch = self.st.faders[f].ch;
                    let v = self.st.vol[ch];
                    let r = self.send_vol(ch, v);
                    self.guard(r);
                }
            }
        }
        for f in 0..4 {
            if hold {
                break;
            }
            if self.unread[f] {
                continue;
            }
            let v = vols[f];
            // الكبير: فيدر قناة مكتومة نزّلناه لتحت. وهو يوصل ويستقر (4 ثم 0 مثلاً) ما نحسبها صوت جديد، والصوت المحفوظ
            // يبقى عشان يرجع له لما ينفك الكتم. كان يتبدل بالصفر فما يرجع السن مكانه
            if self.down & (1 << self.st.faders[f].ch) != 0 {
                self.seen[f] = Some(v);
                continue;
            }
            if let Some((a, t)) = self.aim[f] {
                if v.abs_diff(a) <= 5 {
                    self.aim[f] = None;
                    self.seen[f] = Some(v);
                    continue;
                }
                if t.elapsed() < Duration::from_millis(1500) {
                    continue;
                }
                self.aim[f] = None;
            }
            if self.seen[f] != Some(v) {
                if self.seen[f].is_some() {
                    let ch = self.st.faders[f].ch;
                    if self.song_has(ch) {
                        // الأغاني المتغيرة طالعة منها، فمستواها اللي حطه الشخص يبقى محفوظ لين تخلص
                        if v != self.song_vol {
                            if ch != GAME && self.st.vol[ch] != v {
                                self.st.vol[ch] = v;
                                changed = true;
                            }
                            if self.mini {
                                let sv = self.song_vol;
                                let r = self.dev().and_then(|d| d.set_volume(ch, sv));
                                self.guard(r);
                            } else if ch != GAME {
                                // في الكبير الفيدر بيده، فنعوض الأغنية بدل ما نعانده
                                self.song_vol = v;
                            }
                        }
                    } else if self.my_voice(ch) {
                        // فيدر السامبل ما يوطي صوت الشخص المتغير. في الميني ينحفظ مكانه، وفي الكبير يرجع لفوق
                        if v < 250 {
                            if self.mini {
                                self.st.vol[ch] = v;
                                changed = true;
                            }
                            let r = self.send_vol(ch, 255);
                            self.guard(r);
                        }
                    } else if self.st.vol[ch] != v {
                        self.st.vol[ch] = v;
                        changed = true;
                    }
                }
                self.seen[f] = Some(v);
            }
        }
        if !self.mini {
            for i in 0..4 {
                if turn[i] != self.dials[i] {
                    self.dials[i] = turn[i];
                    if let Some(v) = self.st.full.preset().turned(i, turn[i]) {
                        let r = self.hw_knob(i, v);
                        self.guard(r);
                        changed = true;
                    }
                }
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
                self.press_t[b as usize] = None;
                let r = self.on_up(b);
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
    /// «ستريم ديك» شغال: الزر اللي عليه شي يفتحه وبس، والفاضي يبقى على شغله (الكتم)
    fn deck_open(&mut self, i: usize) {
        let Some(k) = self.st.deck.keys.get(i).cloned() else { return };
        match k.k {
            deck::NONE => {}
            deck::OBS => self.obs.go(k.v),
            deck::CHAT => self.deck_chat(i, k.v),
            _ => deck::open(k, self.px.clone()),
        }
    }
    fn deck_say(&self, a: &str) {
        let _ = self.px.send_event(Ev::Osd(json!({"k": "deck", "a": a, "bad": true})));
    }
    /// أمر لدسكورد: مباشر لو دسكورد اينزو مربوط معنا، وإلا باختصاره في دسكورد
    fn deck_chat(&mut self, i: usize, v: String) {
        let l = self.dc.live();
        if l.up {
            if v.starts_with("share") {
                if self.deck_shares(&l, &v) {
                    return self.dc.go("stop".into());
                }
                return match share::source(&v) {
                    Ok(s) => {
                        self.deck_share = v;
                        self.dc.go(format!("share\t{s}"));
                    }
                    Err(a) => self.deck_say(a),
                };
            }
            if matches!(v.as_str(), "mute" | "deaf" | "cam" | "leave") {
                return self.dc.go(v);
            }
            if matches!(v.as_str(), "ptt" | "ptm") {
                self.deck_up(i);
                self.dc.go(format!("{v}\t1"));
                self.deck_key[i] = Some((v, true));
                return;
            }
            if l.soon.contains(&v.as_str()) {
                return self.deck_say("dsoon");
            }
        } else if v.starts_with("share\n") {
            // دسكورد العادي ما يخلي أحد يختار له الشاشة أو البرنامج
            return self.deck_say("dneed");
        }
        self.deck_up(i);
        deck::press(&v, true);
        self.deck_key[i] = Some((v, false));
    }
    fn deck_up(&mut self, i: usize) {
        match self.deck_key[i].take() {
            Some((v, false)) => deck::press(&v, false),
            Some((v, _)) if self.dc.live().up => self.dc.go(format!("{v}\t0")),
            _ => {}
        }
    }
    /// الشير الشغال هو حق هالزر؟ واللي فتحه بنفسه من دسكورد يقفله أي زر شير
    fn deck_shares(&self, l: &dc::Live, v: &str) -> bool {
        l.share && (l.src.is_empty() || self.deck_share == v)
    }
    fn deck_light(&self, k: &deck::Key) -> Option<u8> {
        if k.k == deck::OBS {
            let l = self.obs.live();
            return if l.st == "ok" { l.lit(&k.v) } else { l.lit(&k.v).map(|_| 0) };
        }
        let l = self.dc.live();
        if k.k != deck::CHAT || !l.up {
            return None;
        }
        match k.v.as_str() {
            "mute" => Some(l.mute as u8),
            "deaf" => Some(l.deaf as u8),
            "cam" => Some(l.cam as u8),
            v if v.starts_with("share") => Some(self.deck_shares(&l, v) as u8),
            _ => None,
        }
    }
    /// نتصل مع OBS ودسكورد بس لو فيه زر عليه شي منهم، أو الصفحة قدام الشخص
    fn deck_sync(&mut self) {
        if !std::mem::take(&mut self.deck_look) {
            return;
        }
        let d = &self.st.deck;
        let see = self.deck_page && self.visible;
        let any = |k: u8| see || (d.on && d.keys.iter().any(|x| x.k == k));
        let mut binds: Vec<String> = d.keys.iter().filter(|x| d.on && x.k == deck::CHAT).filter_map(|x| deck::bind(&x.v)).collect();
        binds.dedup();
        let want = (any(deck::OBS), any(deck::CHAT), binds);
        if want.0 != self.deck_want.0 {
            self.obs.want(want.0);
        }
        if want.1 != self.deck_want.1 {
            self.dc.want(want.1);
        }
        if want.2 != self.deck_want.2 {
            self.dc.binds(want.2.clone());
        }
        self.deck_want = want;
        let lit: [Option<u8>; deck::KEYS] = std::array::from_fn(|i| self.deck_light(&d.keys[i]));
        if lit != self.deck_lit {
            self.deck_lit = lit;
            if self.push_at.is_none() {
                self.push_at = Some(Instant::now());
            }
            if self.dev.is_some() {
                let r = self.buttons();
                self.guard(r);
            }
        }
    }
    /// الصفحة تعرض مشاهد OBS ومصادره، وهل دسكورد مربوط
    fn deck_news(&mut self) {
        if self.deck_page {
            self.js(format!("DKO({},{})", json!(self.obs.live()), json!(self.dc.live())));
        }
    }
    fn on_down(&mut self, b: u32) -> R {
        if let Some(i) = B_DECK.iter().position(|&x| x == b).filter(|&i| self.st.deck.on && self.st.deck.keys[i].k != deck::NONE) {
            self.taken |= 1 << b;
            self.deck_open(i);
            return Ok(());
        }
        if !self.mini {
            if let Some(i) = EX_BTN.iter().position(|&x| x == b) {
                return self.ex_down(i);
            }
        }
        if let Some(f) = B_MUTE.iter().position(|&x| x == b) {
            return self.mute_down(f);
        }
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
        if self.taken & (1 << b) != 0 {
            return Ok(());
        }
        if let Some(f) = B_MUTE.iter().position(|&x| x == b) {
            return self.mute_hold(f);
        }
        if b == B_COUGH {
            return self.cough_hold();
        }
        Ok(())
    }
    fn on_up(&mut self, b: u32) -> R {
        // ضغطة أخذها «ستريم ديك»: تركها ما يسوي شي، حتى لو انطفى وهو ماسك
        if self.taken & (1 << b) != 0 {
            self.taken &= !(1 << b);
            if let Some(i) = B_DECK.iter().position(|&x| x == b) {
                self.deck_up(i);
            }
            return Ok(());
        }
        if let Some(f) = B_MUTE.iter().position(|&x| x == b) {
            return self.mute_up(f);
        }
        if !self.mini {
            if let Some(i) = EX_BTN.iter().position(|&x| x == b) {
                return self.ex_up(i);
            }
        }
        match b {
            B_COUGH => self.cough_up(),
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
                let muted = self.mic_muted();
                if let Some(d) = &self.duck {
                    d.mic(if muted { None } else { Some(l) });
                }
                let now = Instant::now();
                let dt = self.heard.replace(now).map_or(0.05, |t| now.duration_since(t).as_secs_f32().min(0.2));
                // المقياس يقرأ المايك قبل الكتم، فنتعلم الغرفة حتى وهو مكتوم
                self.room.hear(l, dt, self.st.mic.gate.thr);
                let r = self.gate_follow();
                self.guard(r);
                if !self.visible {
                    return;
                }
                let fx = self.voice.as_ref().filter(|_| self.fx_now()).map(|v| v.peak_db()).unwrap_or(-72.0);
                let shut = if self.gate_on() { self.gate_sent.to_string() } else { "null".into() };
                self.js(format!("LV({:.1},{:.1},{shut})", l, fx));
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
                self.drop_dev();
                self.set_status(json!({"conn": false, "msg": "search"}));
            }
            "vol" => {
                let ch = u("ch").min(10);
                let v = m["v"].as_u64().unwrap_or(0).min(255) as u8;
                self.st.vol[ch] = v;
                if connected && !self.my_voice(ch) {
                    self.send_vol(ch, v)?;
                }
            }
            "assign" => {
                let (f, ch) = (u("f").min(3), u("ch").min(10));
                self.assign(f, ch)?;
            }
            "mute" => {
                let f = u("f").min(3);
                if connected {
                    match m["k"].as_str() {
                        Some("down") => self.mute_down(f)?,
                        Some("hold") => self.mute_hold(f)?,
                        Some("up") => self.mute_up(f)?,
                        // طلع الماوس عن الزر وهو ماسك
                        Some(_) => self.mute_p[f] = Press::No,
                        None => self.fader_mute(f, false)?,
                    }
                } else if matches!(m["k"].as_str(), None | Some("down")) {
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
            "deck" => {
                self.st.deck.on = m["on"].as_bool().unwrap_or(false);
                if connected {
                    self.buttons()?;
                }
            }
            "deckkey" => {
                if u("i") < deck::KEYS {
                    self.deck_up(u("i"));
                    self.st.deck.keys[u("i")] = deck::Key::from(m);
                }
            }
            // من الصفحة: ضغطة كاملة
            "deckgo" => {
                self.deck_open(u("i"));
                if u("i") < deck::KEYS {
                    self.deck_up(u("i"));
                }
            }
            "decksend" => deck::tap(s("v"), m["wait"].as_u64().unwrap_or(0).min(10)),
            "decklive" => self.deck_news(),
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
                if i == 0 && o == 0 && self.st.route[0][0] {
                    self.hear_me()?;
                }
                if i == 7 {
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
                if self.mic_test {
                    self.hear_me()?;
                }
                if connected {
                    self.route(0)?;
                }
            }
            "fx" => self.fx_toggle(m["on"].as_bool().unwrap_or(false)),
            "fxsongs" => {
                self.st.fx_songs = m["v"].as_bool().unwrap_or(false);
                self.song_err.clear();
                self.song_tries = 0;
                self.song_sync();
            }
            "solo" => {
                if let Ok(v) = serde_json::from_value::<crate::solo::Set>(m["v"].clone()) {
                    let was = std::mem::replace(&mut self.st.solo, v.clamped());
                    if was.on != self.st.solo.on {
                        self.solo_err.clear();
                        self.fx_retry = None;
                        self.fx_tries = 0;
                    }
                    self.voice_sync();
                }
            }
            "duck" => {
                if let Ok(v) = serde_json::from_value::<duck::Set>(m["v"].clone()) {
                    self.st.duck = v;
                    self.duck_sync();
                }
            }
            "fxset" => {
                if let Ok(f) = serde_json::from_value::<Fx>(m["v"].clone()) {
                    self.st.fx = f.clamped();
                    if let Some(v) = &self.voice {
                        v.set(self.way());
                    }
                    if let Some(v) = &self.song {
                        v.set(&self.st.fx);
                    }
                    self.sb_mon_sync();
                    self.save_at = Some(Instant::now() + Duration::from_millis(900));
                }
            }
            "mic" => {
                self.mic_set(&s("k"), &m["v"]);
                if connected {
                    self.mic_all()?;
                }
            }
            "micfull" => {
                self.st.mic_full = m["v"] == true;
                self.mic_hold();
            }
            "mp" => {
                let ok = self.mic_prof(&s("a"), &s("n"), &s("to"), m["def"] == true)?;
                // «احفظ ثم بدّل»: ما نبدّل إلا لو انحفظ
                if ok && !s("then").is_empty() {
                    self.mic_prof("load", &s("then"), "", false)?;
                }
            }
            "light" => {
                self.light_set(&s("k"), &m["v"]);
                if connected {
                    self.lighting()?;
                }
            }
            "hw" => self.hw_ui(m)?,
            "scr" => {
                // الواجهة ترسم الشاشات الصغيرة وترسلها هنا
                let (f, d) = (u("f").min(3), s("d"));
                if d.len() == 2048 && d.bytes().all(|c| c.is_ascii_hexdigit()) {
                    self.st.full.pic[f] = d;
                    self.st.full.pick[f] = s("k").chars().take(80).collect();
                    if connected && !self.mini {
                        self.screen(f)?;
                    }
                }
            }
            "act" => self.action(&s("a"))?,
            "sbplay" => self.sb_start(u("i"), false, false),
            // السامبلر: صوت واحد بعينه، ووظيفة الزر، وترتيب أصواته
            "sbtry" => {
                if self.st.sb.slots.get(u("i")).is_some_and(|s| u("k") < s.tracks().len()) {
                    self.sb_route_init();
                    self.sb_mon_sync();
                    self.board().send(Cmd::Try(u("i"), u("k")));
                }
            }
            "sbmode" | "sbrnd" => {
                let i = u("i");
                if let Some(x) = self.st.sb.slots.get_mut(i) {
                    if s("t") == "sbmode" {
                        x.mode = u("v").min(sb::LOOP as usize) as u8;
                    } else {
                        x.rnd = m["v"] == true;
                    }
                    if let Some(b) = &self.board {
                        b.send(Cmd::Mode(i, x.mode, x.rnd));
                    }
                }
            }
            "sbmore" => self.sb_more(u("i"), Track { name: s("name").chars().take(40).collect(), file: s("file"), a: 0, b: 0 }),
            "sbless" => self.sb_less(u("i"), u("k")),
            "sbofficial" => {
                let (i, v) = (u("i"), serde_json::from_value::<Vec<Track>>(m["v"].clone()).unwrap_or_default());
                if self.st.sb.slots.get(i).is_some_and(|x| x.file.is_empty()) {
                    let x = &mut self.st.sb.slots[i];
                    (x.mode, x.rnd) = (u("mode").min(sb::LOOP as usize) as u8, m["rnd"] == true);
                    let c = Cmd::Mode(i, x.mode, x.rnd);
                    self.board().send(c);
                    v.into_iter().for_each(|t| self.sb_more(i, t));
                } else {
                    // الزر عليه صوت حطه الشخص: يبقى
                    v.into_iter().for_each(|t| self.sb_forget(t.file));
                }
            }
            "sbstop" => {
                if let Some(b) = &self.board {
                    b.send(Cmd::StopAll);
                }
            }
            "sbfile" => self.sb_set(u("i"), s("file"), s("name").chars().take(40).collect()),
            "sbclear" => self.sb_set(u("i"), String::new(), String::new()),
            "sbswap" => self.sb_swap(u("i"), u("to")),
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
            "sbtrim" => {
                let (i, k, a, b) = (u("i"), u("k"), u("a").min(u32::MAX as usize) as u32, u("b").min(u32::MAX as usize) as u32);
                if b == 0 || b >= a.saturating_add(50) {
                    if let Some(x) = self.st.sb.slots.get_mut(i) {
                        let mut v = x.tracks();
                        if let Some(t) = v.get_mut(k) {
                            (t.a, t.b) = (a, b);
                            x.set_tracks(v);
                            if let Some(bd) = &self.board {
                                bd.send(Cmd::Trim(i, k, a, b));
                            }
                        }
                    }
                }
            }
            "sbwave" => {
                if self.st.sb.slots.get(u("i")).is_some_and(|x| u("k") < x.tracks().len()) {
                    self.board().send(Cmd::Wave(u("i"), u("k")));
                }
            }
            "sbdir" => self.sb_move(&s("p")),
            "sbvol" => {
                self.st.sb.vol = u("v").min(100) as u8;
                self.sb_loud();
            }
            // الخانات بدون حد
            "sbadd" => {
                self.st.sb.slots.push(Slot::default());
                self.sb_len.resize(self.st.sb.slots.len(), vec![]);
                if let Some(b) = &self.board {
                    let i = self.st.sb.slots.len() - 1;
                    b.send(Cmd::Gain(i, 1.0));
                    b.send(Cmd::Mode(i, sb::PLAY_STOP, false));
                }
                self.keys_update();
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
            "rec" => self.rec_toggle(),
            "recsrc" => {
                self.st.sb.src = (u("v") as u8).clamp(1, 2);
                self.back_sync();
            }
            "back" => {
                self.st.sb.back = m["v"] == true;
                self.back_sync();
                self.keys_update();
            }
            "backs" => {
                self.st.sb.back_s = u("v").min(999) as u16;
                self.back_sync();
            }
            "backsave" => self.back_save(),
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
            "import" => {
                let (pdir, _, _, _) = official_dirs();
                let mut st = self.st.clone();
                let p = s("p");
                let mic = s("mic");
                if !p.is_empty() {
                    st.import_profile(&pdir.join(&p))?;
                    // أصوات السامبلر تنحط على الأزرار الفاضية بس
                    if !self.mini {
                        if let Ok(x) = profile_xml(&pdir.join(&p)) {
                            self.sb_official(&x);
                        }
                    }
                    // بروفايل الصغير ما فيه ساوند بورد، فما يطفي مربعات السامبل
                    if self.mini {
                        st.route[7] = self.st.route[7];
                    }
                }
                if !mic.is_empty() {
                    st.import_mic(&micprof::file(&micprof::dir(), micprof::stem(&mic)))?;
                }
                let old = std::mem::replace(&mut self.st, st).vol;
                self.mics_read();
                self.adopt_faders();
                if connected {
                    self.apply_all(Some(old))?;
                }
                self.js("TOAST('imported')".into());
            }
            "reset_state" => {
                let old = std::mem::replace(&mut self.st, State::from_prev()).vol;
                self.st.mon_ok = true;
                self.prof_boot();
                if connected {
                    self.smp_boot();
                    if !self.mini {
                        self.full_boot();
                    }
                }
                self.adopt_faders();
                // اللي شغال الحين ياخذ الضبط الجديد: الساوند بورد، ومغيّر الصوت، والأغاني معه، وخفض الأغنية
                self.board = None;
                self.sb_play.clear();
                self.sb_err.clear();
                self.sb_boot();
                self.voice_sync();
                if let Some(v) = &self.song {
                    v.set(&self.st.fx);
                }
                self.song_sync();
                self.duck_sync();
                self.mic_hold();
                if connected {
                    self.apply_all(Some(old))?;
                }
            }
            "reapply" => {
                if connected {
                    self.apply_all(None)?;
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
                if !self.mini {
                    let now = Instant::now();
                    self.aim[f] = Some((self.want(ch), now));
                    self.aim[g] = Some((self.want(old), now));
                }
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
                if !self.held(old) {
                    let v = self.st.vol[old];
                    self.dev()?.set_volume(old, v)?;
                }
                let v = self.st.vol[ch];
                self.send_vol(ch, v)?;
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
                        self.send_vol(ch, v)?;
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
                if self.mic_test {
                    self.hear_me()?;
                }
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
            // sbdn: من زر كيبورد أو ماوس نعرف متى ينترك، وبعدها تجي sbup
            ["sbup", n] => {
                if let (Ok(i), Some(b)) = (n.parse::<usize>(), &self.board) {
                    b.send(Cmd::Up(i));
                }
            }
            ["sb" | "sbdn", n] => {
                if let Ok(i) = n.parse::<usize>() {
                    if self.ask_until.is_some() && self.pend.is_some() {
                        if self.rec_put(i) {
                            osd = Some(json!({"k": "recput", "i": i}));
                        }
                    } else {
                        self.sb_start(i, parts[0] == "sbdn", true);
                    }
                }
            }
            ["sbrec"] => {
                self.rec_toggle();
                osd = Some(json!({"k": "rec", "on": self.rec.is_some()}));
            }
            ["sbback"] => self.back_save(),
            ["sbesc"] => self.ask_close(),
            _ => {}
        }
        if let Some(o) = osd {
            let _ = self.px.send_event(Ev::Osd(o));
        }
        Ok(())
    }

    /// يشغّل أو يطفي ماسك مستوى المايك في ويندوز حسب الإعداد
    fn mic_hold(&mut self) {
        // المكسر الوهمي للتجربة: ما نلمس مايك الشخص
        #[cfg(debug_assertions)]
        if std::env::var_os("WXLR_FAKE").is_some() {
            return;
        }
        if !self.st.mic_full {
            self.full_mic = None;
        } else if self.full_mic.is_none() {
            self.full_mic = Some(level::Hold::start(&["Chat Mic", "Sample"]));
        }
    }
    /// القائمة من المجلد، والضبط المحفوظ في ملف البروفايل الشغال
    fn mics_read(&mut self) {
        let d = micprof::dir();
        self.mics = micprof::list(&d);
        if self.st.mic_prof.is_none() {
            // أول مرة: اللي كان شغال في GoXLR App
            self.st.mic_prof = Some(micprof::stem(&official_dirs().3).to_string());
            // اللي خرب مايكه الضبط التلقائي القديم يتصلح هنا مرة وحدة، والباقين ما نلمس ضبطهم
            if micprof::auto_made(&self.st.mic) {
                let f = micprof::read(&micprof::file(&d, self.mic_cur()), &self.st.mic).ok();
                self.st.mic = micprof::mend(&self.st.mic, f);
            }
            self.mark();
        }
        let cur = self.mic_cur().to_string();
        self.mic_file = (!cur.is_empty()).then(|| micprof::read(&micprof::file(&d, &cur), &self.st.mic).ok()).flatten();
    }
    /// اللي ما عنده بروفايل: ياخذ بروفايله من المكسر اللي كان يستخدمه، وإلا نسوي له واحد من ضبطه. اللي ضبط شي بنفسه يبقى عليه
    fn prof_boot(&mut self) {
        self.mics_read();
        // 1.10.4: الكومبريسر كان شغال عند الكل ويخفض الصوت لما يعلى. ينطفي مرة وحدة، وخانته تبقى لمن يبي يشغله بنفسه
        if !std::mem::replace(&mut self.st.comp_ok, true) {
            self.st.mic.comp.on = false;
            self.mark();
        }
        let first = !std::mem::replace(&mut self.st.prof_ok, true);
        if first {
            self.mark();
        }
        if !self.mic_cur().is_empty() || !(first || self.mics.is_empty()) {
            return;
        }
        let p = crate::prev::find();
        if first && self.st.untouched() {
            if let Some(f) = &p.prof {
                self.st.take_profile(f);
            }
        }
        let fresh = Mic { bleep: self.st.mic.bleep, ..Mic::default() } == self.st.mic;
        if !(fresh && p.mic.is_some_and(|f| self.st.take_mic(&f))) {
            let d = micprof::dir();
            let name = std::iter::once("My Mic".to_string()).chain((2..).map(|i| format!("My Mic ({i})"))).find(|n| !micprof::file(&d, n).exists()).unwrap_or_default();
            if micprof::write(&micprof::file(&d, &name), &micprof::render("", &self.st.mic, !self.mini)).is_ok() {
                self.st.mic_prof = Some(name);
            }
        }
        self.mark();
        self.mics_read();
    }
    /// اسم البروفايل الشغال، وفاضي لو ما فيه أو انحذف ملفه
    fn mic_cur(&self) -> &str {
        let n = self.st.mic_prof.as_deref().unwrap_or("");
        self.mics.iter().find(|x| x.eq_ignore_ascii_case(n)).map(|x| x.as_str()).unwrap_or("")
    }
    /// تغير الضبط من بعد آخر حفظ. مستوى البيب مو من البروفايل
    fn mic_dirty(&self) -> bool {
        let f = self.mic_file.clone().unwrap_or_default();
        Mic { bleep: self.st.mic.bleep, ..f } != self.st.mic
    }
    /// بروفايلات المايك: load و save و new و ren و del، و list تعيد قراءة المجلد
    fn mic_prof(&mut self, a: &str, n: &str, to: &str, def: bool) -> R<bool> {
        self.mics_read();
        let (d, cur) = (micprof::dir(), self.mic_cur().to_string());
        let path = micprof::file(&d, n);
        let has = self.mics.iter().any(|x| x == n);
        let taken = |to: &str| self.mics.iter().any(|x| x.to_lowercase() == to.to_lowercase() && !(a == "ren" && x == n));
        let full = !self.mini;
        let mut say = "";
        let mut send = false;
        match a {
            "load" if has => match micprof::read(&path, &self.st.mic) {
                Ok(m) => {
                    self.st.mic = m;
                    self.st.mic_prof = Some(n.into());
                    send = true;
                }
                Err(_) => say = "mp_bad",
            },
            "save" if !cur.is_empty() => {
                let p = micprof::file(&d, &cur);
                let old = std::fs::read_to_string(&p).unwrap_or_default();
                say = if micprof::write(&p, &micprof::render(&old, &self.st.mic, full)).is_ok() { "mp_saved" } else { "mp_err" };
            }
            "new" | "ren" => match micprof::clean(to) {
                None => say = "mp_name",
                Some(to) if taken(&to) => say = "mp_dup",
                Some(to) if a == "ren" => {
                    if has && std::fs::rename(&path, micprof::file(&d, &to)).is_ok() {
                        if cur == n {
                            self.st.mic_prof = Some(to);
                        }
                    } else {
                        say = "mp_err";
                    }
                }
                Some(to) => {
                    let now = &self.st.mic;
                    let m = if def { Mic { kind: now.kind, bleep: now.bleep, ..Mic::default() } } else { now.clone() };
                    let old = if def || cur.is_empty() { String::new() } else { std::fs::read_to_string(micprof::file(&d, &cur)).unwrap_or_default() };
                    if micprof::write(&micprof::file(&d, &to), &micprof::render(&old, &m, full)).is_ok() {
                        send = m != self.st.mic;
                        self.st.mic = m;
                        self.st.mic_prof = Some(to);
                        say = "mp_saved";
                    } else {
                        say = "mp_err";
                    }
                }
            },
            "del" if has => {
                if !micprof::bin(&path) {
                    say = "mp_err";
                } else if cur == n {
                    self.st.mic_prof = Some(String::new());
                }
            }
            _ => {}
        }
        self.mics_read();
        if !say.is_empty() {
            self.js(format!("TOAST('{say}')"));
        }
        if send && self.dev.is_some() {
            self.mic_all()?;
        }
        Ok(matches!(say, "" | "mp_saved"))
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
            "comp.on" => m.comp.on = b,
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
            // أجزاء الكبير: زر واحد، مجموعة أزرار، دولاب، شاشة
            ["ex", i, f] | ["exg", i, f] => {
                let Ok(i) = i.parse::<usize>() else { return };
                let r = if parts[0] == "ex" {
                    i..i + 1
                } else {
                    match i {
                        0 => 0..X_MEGA,
                        1 => X_MEGA..X_BANK,
                        _ => X_BANK..EX_N,
                    }
                };
                if r.end > st.full.ex.len() {
                    return;
                }
                for b in &mut st.full.ex[r] {
                    match *f {
                        "on" if hex_ok => b.on = s.clone(),
                        "off" if hex_ok => b.off = s.clone(),
                        "offs" => b.offs = n.min(2),
                        _ => {}
                    }
                }
            }
            ["dial", i] | ["scr", i] if hex_ok => {
                let r = match i.parse::<usize>() {
                    Ok(i) if i < 4 => i..i + 1,
                    _ => 0..4,
                };
                for d in r {
                    if parts[0] == "scr" {
                        st.full.scr[d] = s.clone();
                    } else {
                        st.full.dial[d] = [if d >= 2 { "000000".into() } else { s.clone() }, s.clone(), s.clone()];
                    }
                }
            }
            ["exfollow"] => st.full.follow(),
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
                        st.full.follow();
                    }
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// المحرك كامل على مكسر وهمي ومجلد تجربة: مغيّر الصوت مع فيدر السامبل، والرجوع للضبط. لحاله:
    /// cargo test sample_and_voice -- --ignored
    #[cfg(debug_assertions)]
    #[test]
    #[ignore]
    fn sample_and_voice() {
        use tao::platform::windows::EventLoopBuilderExtWindows;
        let el = tao::event_loop::EventLoopBuilder::<Ev>::with_user_event().with_any_thread(true).build();
        for mini in [true, false] {
            let d = std::env::temp_dir().join(format!("wxlr-engine-{}-{mini}", std::process::id()));
            let _ = std::fs::remove_dir_all(&d);
            std::fs::create_dir_all(d.join("mics")).unwrap();
            for (k, v) in [("WXLR_DATA", d.join("data")), ("WXLR_FAKE", d.clone()), ("WXLR_MICS", d.join("mics")), ("USERPROFILE", d.clone()), ("APPDATA", d.clone())] {
                std::env::set_var(k, v);
            }
            std::env::set_var("WXLR_FAKE_FX", "3");
            if mini { std::env::set_var("WXLR_FAKE_MINI", "1") } else { std::env::remove_var("WXLR_FAKE_MINI") }
            std::fs::create_dir_all(d.join("data")).unwrap();
            let mut st = State::default();
            st.faders[2].ch = SAMPLE;
            st.vol[SAMPLE] = 120;
            (st.prof_ok, st.comp_ok, st.smp_own) = (true, true, true);
            std::fs::write(d.join("data").join("state.json"), serde_json::to_vec(&st).unwrap()).unwrap();
            let (px, (tx, rx)) = (el.create_proxy(), std::sync::mpsc::channel());
            let t = { let tx = tx.clone(); std::thread::spawn(move || run(rx, tx, px, false, 5)) };
            let wait = |ms| std::thread::sleep(Duration::from_millis(ms));
            let ui = |v: Value| tx.send(Msg::Ui(v)).unwrap();
            let hand = |s: &str| std::fs::write(d.join("in.txt"), s).unwrap();
            // آخر مستوى وآخر كتم وصلوا للجهاز على قناة السامبل
            let last = |g: &str| {
                let l = std::fs::read_to_string(d.join("log.txt")).unwrap();
                l.lines().rev().find_map(|x| x.strip_prefix(&format!("{g} {SAMPLE} ")).map(|x| u8::from_str_radix(&x[..2], 16).unwrap()))
            };
            let kept = || { tx.send(Msg::Save).unwrap(); wait(150); read_kept::<State>(&data_file()).unwrap() };
            wait(1200);
            assert_eq!((last("806"), last("809")), (Some(120), Some(0)), "mini {mini}");
            // الشخص شغّله وما اشتغل: ينطفي على طول، والرابعة تشتغل
            for _ in 0..4 {
                ui(json!({"t": "fx", "on": true}));
                wait(400);
            }
            wait(1200);
            assert_eq!((last("806"), last("809"), kept().vol[SAMPLE]), (Some(255), Some(0), 120), "mini {mini}");
            // كل شي يوطي السامبل أو يكتمه: صوت الشخص يبقى كامل
            ui(json!({"t": "act", "a": "down:sample"}));
            wait(200);
            assert_eq!((last("806"), kept().vol[SAMPLE]), (Some(255), 107));
            ui(json!({"t": "mute", "f": 2}));
            wait(1700);
            assert_eq!((last("806"), last("809"), kept().faders[2].muted), (Some(255), Some(0), true), "mini {mini}");
            hand("fader 2 60\n");
            wait(2500);
            assert_eq!((last("806"), kept().vol[SAMPLE]), (Some(255), if mini { 60 } else { 107 }), "mini {mini}");
            // يوقف وهي مكتومة: ترجع مكتومة وعلى مستواها
            ui(json!({"t": "fx", "on": false}));
            wait(1500);
            assert_eq!((last("806"), last("809")), (Some(if mini { 60 } else { 0 }), Some(1)), "mini {mini}");
            ui(json!({"t": "mute", "f": 2}));
            wait(1500);
            assert_eq!((last("806"), last("809")), (Some(if mini { 60 } else { 107 }), Some(0)), "mini {mini}");
            // مع مغيّر الصوت: نقل السامبل لغير فيدر ما يوطيه
            ui(json!({"t": "fx", "on": true}));
            wait(1500);
            ui(json!({"t": "assign", "f": 2, "ch": GAME}));
            wait(600);
            assert_eq!(last("806"), Some(255), "mini {mini}");
            // الرجوع للضبط: 12 خانة في الكبير، والمحرك شغال
            ui(json!({"t": "reset_state"}));
            wait(1500);
            let s = kept();
            assert_eq!((last("806"), s.sb.slots.len() >= 12), (Some(255), !mini), "mini {mini}");
            // انفصل الجهاز ورجع، وقنوات الصوت تأخرت بعده: يرجع مغيّر الصوت لحاله
            ui(json!({"t": "vol", "ch": SAMPLE, "v": 90}));
            std::env::set_var("WXLR_FAKE_FX", "999");
            tx.send(Msg::Lost(0)).unwrap();
            wait(4500);
            assert_eq!(last("806"), Some(90), "mini {mini}");
            std::env::set_var("WXLR_FAKE_FX", "0");
            wait(2600);
            assert_eq!(last("806"), Some(255), "mini {mini}");
            tx.send(Msg::Quit).unwrap();
            t.join().unwrap();
            let _ = std::fs::remove_dir_all(&d);
        }
    }
    /// «صوتي بس» على مكسر وهمي: المايك يمشي من طريق البرنامج، ويرجع لطريقه العادي لو طفى أو ما ضبط. لحاله:
    /// cargo test solo_and_the_device -- --ignored
    #[cfg(debug_assertions)]
    #[test]
    #[ignore]
    fn solo_and_the_device() {
        use tao::platform::windows::EventLoopBuilderExtWindows;
        let el = tao::event_loop::EventLoopBuilder::<Ev>::with_user_event().with_any_thread(true).build();
        for mini in [true, false] {
            let d = std::env::temp_dir().join(format!("wxlr-solo-{}-{mini}", std::process::id()));
            let _ = std::fs::remove_dir_all(&d);
            std::fs::create_dir_all(d.join("mics")).unwrap();
            for (k, v) in [("WXLR_DATA", d.join("data")), ("WXLR_FAKE", d.clone()), ("WXLR_MICS", d.join("mics")), ("USERPROFILE", d.clone()), ("APPDATA", d.clone())] {
                std::env::set_var(k, v);
            }
            std::env::set_var("WXLR_FAKE_FX", "0");
            if mini { std::env::set_var("WXLR_FAKE_MINI", "1") } else { std::env::remove_var("WXLR_FAKE_MINI") }
            std::fs::create_dir_all(d.join("data")).unwrap();
            let mut st = State::default();
            st.vol[SAMPLE] = 120;
            // المايك للستريم والشات، والسامبل للكل
            (st.route[0], st.route[7]) = ([false, true, true, false, false, true], [true, true, true, false, false, true]);
            (st.prof_ok, st.comp_ok, st.smp_own) = (true, true, true);
            std::fs::write(d.join("data").join("state.json"), serde_json::to_vec(&st).unwrap()).unwrap();
            let (px, (tx, rx)) = (el.create_proxy(), std::sync::mpsc::channel());
            let t = { let tx = tx.clone(); std::thread::spawn(move || run(rx, tx, px, false, 5)) };
            let wait = |ms| std::thread::sleep(Duration::from_millis(ms));
            let ui = |v: Value| { tx.send(Msg::Ui(v)).unwrap(); wait(400) };
            let log = || std::fs::read_to_string(d.join("log.txt")).unwrap();
            let vol = || { let l = log(); let r = l.lines().rev().find_map(|x| x.strip_prefix(&format!("806 {SAMPLE} ")).map(|x| u8::from_str_radix(&x[..2], 16).unwrap())); r };
            // وين يوصل صف من صفوف التوجيه الحين: السماعات، الستريم، الشات، السامبلر
            let to = |i: usize| {
                let l = log();
                let h = l.lines().rev().find_map(|x| x.strip_prefix(&format!("804 {} ", IN_ID[i].0))).unwrap().to_string();
                [0, 1, 2, 3].map(|o: usize| &h[OUT_POS[o].0 * 2..OUT_POS[o].0 * 2 + 2] == "20")
            };
            let (mic, all, box_) = ([false, true, true, false], [true, true, true, false], [false, false, false, true]);
            wait(1200);
            assert_eq!((to(0), to(7), vol()), (mic, all, Some(120)), "off: nothing changes, mini {mini}");
            ui(json!({"t": "solo", "v": {"on": true, "v": 60}}));
            assert_eq!((to(0), to(7), vol()), (box_, mic, Some(255)), "on, mini {mini}");
            // مغيّر الصوت يشتغل ويطفي، و«صوتي بس» يبقى
            ui(json!({"t": "fx", "on": true}));
            ui(json!({"t": "fx", "on": false}));
            assert_eq!((to(0), to(7), vol()), (box_, mic, Some(255)), "after the voice changer, mini {mini}");
            // المايك مكتوم: صوت الشخص ما يوصل لأحد، والساوند بورد يبقى يوصل (والسماعات لها نسختها)
            ui(json!({"t": "cough"}));
            assert_eq!((to(0), to(7)), (box_, [false, true, true, false]), "muted, mini {mini}");
            ui(json!({"t": "cough"}));
            assert_eq!((to(0), to(7)), (box_, mic), "unmuted, mini {mini}");
            // يسمع نفسه: سماعته من المايك مباشرة بدون تأخير وهو يتكلم بس، والباقين من البرنامج، ولا يجيه صوته مرتين
            let near = [true, false, false, true];
            // الرقم يزيد كل ما بدا الطريق من جديد، والرسايل من طريق قديم ما تنحسب
            let talk = |on: bool| { (0..40).for_each(|id| tx.send(Msg::Talk(id, on)).unwrap()); wait(150) };
            talk(true);
            assert_eq!((to(0), to(7)), (box_, mic), "talks, and does not hear himself, mini {mini}");
            talk(false);
            ui(json!({"t": "route", "i": 0, "o": 0, "v": true}));
            assert_eq!((to(0), to(7)), (box_, mic), "hears himself, quiet, mini {mini}");
            talk(true);
            assert_eq!((to(0), to(7)), (near, mic), "hears himself, talks, mini {mini}");
            talk(false);
            assert_eq!((to(0), to(7)), (box_, mic), "hears himself, quiet again, mini {mini}");
            talk(true);
            assert_eq!((to(0), to(7)), (near, mic), "hears himself, mini {mini}");
            ui(json!({"t": "fx", "on": true}));
            assert_eq!((to(0), to(7)), (box_, all), "with the voice changer he hears the changed voice, mini {mini}");
            ui(json!({"t": "fx", "on": false}));
            assert_eq!((to(0), to(7)), (near, mic), "the voice changer off again, mini {mini}");
            ui(json!({"t": "monitor", "v": 1}));
            assert_eq!((to(0), to(7)), (box_, all), "listens to the stream, mini {mini}");
            ui(json!({"t": "monitor", "v": 0}));
            assert_eq!((to(0), to(7)), (near, mic), "back to his own, mini {mini}");
            ui(json!({"t": "cough"}));
            assert_eq!((to(0), to(7)), (box_, [false, true, true, false]), "muted while hearing himself, mini {mini}");
            ui(json!({"t": "cough"}));
            assert_eq!((to(0), to(7)), (near, mic), "unmuted while hearing himself, mini {mini}");
            ui(json!({"t": "solo", "v": {"on": false, "v": 60}}));
            assert_eq!((to(0), to(7)), ([true, true, true, false], all), "off while hearing himself, mini {mini}");
            ui(json!({"t": "solo", "v": {"on": true, "v": 60}}));
            assert_eq!((to(0), to(7)), (box_, mic), "on while hearing himself, starts quiet, mini {mini}");
            talk(true);
            assert_eq!((to(0), to(7)), (near, mic), "on while hearing himself, mini {mini}");
            ui(json!({"t": "route", "i": 0, "o": 0, "v": false}));
            assert_eq!((to(0), to(7)), (box_, mic), "does not hear himself, mini {mini}");
            ui(json!({"t": "mictest", "v": true}));
            assert_eq!((to(0), to(7)), (near, mic), "the hear yourself button, mini {mini}");
            ui(json!({"t": "mictest", "v": false}));
            assert_eq!((to(0), to(7)), (box_, mic), "the button off, mini {mini}");
            // انفصل ورجع
            tx.send(Msg::Lost(0)).unwrap();
            wait(4500);
            assert_eq!((to(0), to(7), vol()), (box_, mic, Some(255)), "plugged again, mini {mini}");
            // ما ضبط: الصوت يمشي عادي، والخيار يبقى شغال ويرجع يحاول
            std::env::set_var("WXLR_FAKE_FX", "999");
            ui(json!({"t": "solo", "v": {"on": false, "v": 60}}));
            assert_eq!((to(0), to(7), vol()), (mic, all, Some(120)), "off again, mini {mini}");
            ui(json!({"t": "solo", "v": {"on": true, "v": 200}}));
            assert_eq!((to(0), to(7), vol()), (mic, all, Some(120)), "failed, mini {mini}");
            tx.send(Msg::Save).unwrap();
            wait(150);
            assert_eq!(read_kept::<State>(&data_file()).unwrap().solo, crate::solo::Set { on: true, v: 100 });
            std::env::set_var("WXLR_FAKE_FX", "0");
            wait(16000);
            assert_eq!((to(0), to(7), vol()), (box_, mic, Some(255)), "came back by itself, mini {mini}");
            // ويندوز يطفي: المايك يرجع لطريقه العادي، والخيار محفوظ
            tx.send(Msg::End).unwrap();
            wait(500);
            assert_eq!((to(0), to(7), vol()), (mic, all, Some(120)), "windows ends, mini {mini}");
            assert!(read_kept::<State>(&data_file()).unwrap().solo.on);
            tx.send(Msg::Quit).unwrap();
            t.join().unwrap();
            let _ = std::fs::remove_dir_all(&d);
        }
    }
    /// الكتم من أول الضغطة، والماسك نص ثانية كتم كامل، و«ستريم ديك» يوقف الكتم، وحد البوابة فوق ضجة الغرفة. لحاله:
    /// cargo test buttons_and_gate -- --ignored
    #[cfg(debug_assertions)]
    #[test]
    #[ignore]
    fn buttons_and_gate() {
        use tao::platform::windows::EventLoopBuilderExtWindows;
        let el = tao::event_loop::EventLoopBuilder::<Ev>::with_user_event().with_any_thread(true).build();
        for mini in [true, false] {
            let d = std::env::temp_dir().join(format!("wxlr-press-{}-{mini}", std::process::id()));
            let _ = std::fs::remove_dir_all(&d);
            std::fs::create_dir_all(d.join("mics")).unwrap();
            std::fs::create_dir_all(d.join("data")).unwrap();
            for (k, v) in [("WXLR_DATA", d.join("data")), ("WXLR_FAKE", d.clone()), ("WXLR_MICS", d.join("mics")), ("USERPROFILE", d.clone()), ("APPDATA", d.clone())] {
                std::env::set_var(k, v);
            }
            if mini { std::env::set_var("WXLR_FAKE_MINI", "1") } else { std::env::remove_var("WXLR_FAKE_MINI") }
            let mut st = State::default();
            (st.prof_ok, st.comp_ok, st.smp_own) = (true, true, true);
            (st.mic.kind, st.mic.gain) = (1, [72, 52, 30]);
            (st.mic.gate.on, st.mic.gate.thr, st.mic.gate.atten) = (true, -50, 99);
            std::fs::write(d.join("data").join("state.json"), serde_json::to_vec(&st).unwrap()).unwrap();
            let (px, (tx, rx)) = (el.create_proxy(), std::sync::mpsc::channel());
            let t = { let tx = tx.clone(); std::thread::spawn(move || run(rx, tx, px, false, 5)) };
            let wait = |ms| std::thread::sleep(Duration::from_millis(ms));
            let hand = |s: &str| { std::fs::write(d.join("in.txt"), s).unwrap(); wait(170) };
            let ui = |v: Value| { tx.send(Msg::Ui(v)).unwrap(); wait(120) };
            let log = || std::fs::read_to_string(d.join("log.txt")).unwrap();
            // آخر قيمة وصلت للجهاز لمفتاح في رسالة من أزواج (مفتاح، قيمة)
            let key = |g: &str, k: u32| {
                log().lines().rev().find_map(|l| {
                    let h = l.strip_prefix(&format!("{g} 0 "))?;
                    let b: Vec<u8> = (0..h.len() / 2).map(|i| u8::from_str_radix(&h[i * 2..i * 2 + 2], 16).unwrap()).collect();
                    b.chunks(8).find(|c| c[..4] == k.to_le_bytes()).map(|c| [c[4], c[5], c[6], c[7]])
                })
            };
            let fx = |k: u32| key("801", k).map(i32::from_le_bytes).unwrap();
            let muted = |ch: usize| log().lines().rev().find_map(|x| x.strip_prefix(&format!("809 {ch} ")).map(|x| x.starts_with("01"))).unwrap_or(false);
            let kept = || { tx.send(Msg::Save).unwrap(); wait(120); read_kept::<State>(&data_file()).unwrap() };
            let fd = |f: usize| { let k = kept(); (k.faders[f].muted, k.faders[f].all) };
            wait(1200);
            let (b, ch) = (B_MUTE[1], MUSIC);
            // أول ما ينزل الزر، قبل ما يتركه
            hand(&format!("down {b}\n"));
            assert_eq!((muted(ch), fd(1)), (true, (true, false)), "press, mini {mini}");
            hand(&format!("up {b}\n"));
            assert_eq!((muted(ch), fd(1)), (true, (true, false)), "release, mini {mini}");
            hand(&format!("down {b}\n"));
            assert_eq!((muted(ch), fd(1)), (false, (false, false)), "press again, mini {mini}");
            // ضغطة بطيئة عشان يفتح: تبقى مفتوحة
            wait(700);
            assert_eq!(fd(1), (false, false), "slow, mini {mini}");
            hand(&format!("up {b}\n"));
            // ماسكه: كتم كامل
            hand(&format!("down {b}\n"));
            wait(600);
            assert_eq!((muted(ch), fd(1)), (true, (true, true)), "held, mini {mini}");
            hand(&format!("up {b}\n"));
            assert_eq!(fd(1), (true, true));
            hand(&format!("down {b}\nup {b}\n"));
            hand(&format!("down {b}\n"));
            hand(&format!("up {b}\n"));
            // مكتوم عن الشات بس: يفتح مع الترك، والماسك يكتم الكل بدون ما يفتح لحظة
            ui(json!({"t": "mutefn", "f": 1, "v": 2}));
            if fd(1).0 { ui(json!({"t": "mute", "f": 1})) }
            hand(&format!("down {b}\n"));
            hand(&format!("up {b}\n"));
            assert_eq!((muted(ch), fd(1)), (false, (true, false)), "chat only, mini {mini}");
            hand(&format!("down {b}\n"));
            assert_eq!(fd(1), (true, false), "still closed while held, mini {mini}");
            wait(600);
            assert_eq!((muted(ch), fd(1)), (true, (true, true)), "chat only then all, mini {mini}");
            hand(&format!("up {b}\n"));
            hand(&format!("down {b}\n"));
            hand(&format!("up {b}\n"));
            assert_eq!((muted(ch), fd(1)), (false, (false, false)));
            // من الصفحة نفس الشي
            ui(json!({"t": "mutefn", "f": 1, "v": 0}));
            ui(json!({"t": "mute", "f": 1, "k": "down"}));
            assert!(muted(ch));
            ui(json!({"t": "mute", "f": 1, "k": "hold"}));
            ui(json!({"t": "mute", "f": 1, "k": "up"}));
            assert_eq!(fd(1), (true, true));
            ui(json!({"t": "mute", "f": 1, "k": "down"}));
            ui(json!({"t": "mute", "f": 1, "k": "off"}));
            assert_eq!((muted(ch), fd(1)), (false, (false, false)));
            // زر كتم المايك بالطريقتين
            hand(&format!("down {B_COUGH}\n"));
            assert!(muted(MIC), "cough, mini {mini}");
            hand(&format!("up {B_COUGH}\n"));
            assert!(!muted(MIC));
            ui(json!({"t": "coughcfg", "toggle": true}));
            hand(&format!("down {B_COUGH}\n"));
            assert!(muted(MIC), "cough toggle, mini {mini}");
            hand(&format!("up {B_COUGH}\n"));
            assert!(muted(MIC));
            hand(&format!("down {B_COUGH}\n"));
            assert!(!muted(MIC));
            wait(600);
            hand(&format!("up {B_COUGH}\n"));
            assert!(!muted(MIC), "a slow press opens, mini {mini}");
            ui(json!({"t": "coughcfg", "toggle": false}));
            // «ستريم ديك» شغال وفاضي: كل زر على شغله
            ui(json!({"t": "deck", "on": true}));
            hand(&format!("down {b}\n"));
            assert!(muted(ch), "empty mutes, mini {mini}");
            hand(&format!("up {b}\n"));
            hand(&format!("down {b}\n"));
            hand(&format!("up {b}\n"));
            hand(&format!("down {B_COUGH}\n"));
            assert!(muted(MIC), "empty cough, mini {mini}");
            hand(&format!("up {B_COUGH}\n"));
            assert!(!muted(MIC) && !muted(ch));
            // زر واحد عليه شي: هو بس ما يكتم
            ui(json!({"t": "deckkey", "i": 0, "k": 2, "v": "C:\\no-such-place\\x.txt"}));
            hand(&format!("down {}\n", B_MUTE[0]));
            hand(&format!("up {}\n", B_MUTE[0]));
            hand(&format!("down {b}\n"));
            hand(&format!("up {b}\n"));
            assert_eq!((fd(0).0, fd(1).0), (false, true), "one of them, mini {mini}");
            hand(&format!("down {b}\n"));
            hand(&format!("up {b}\n"));
            // كلها عليها شي: ولا زر يكتم، والفيدرات مثل ما هي
            for i in 0..deck::KEYS {
                ui(json!({"t": "deckkey", "i": i, "k": 2, "v": "C:\\no-such-place\\x.txt"}));
            }
            for b in B_DECK {
                hand(&format!("down {b}\n"));
                wait(550);
                hand(&format!("up {b}\n"));
            }
            let k = kept();
            assert!(k.faders.iter().all(|f| !f.muted && !f.all) && !k.cough.on && !k.cough.all && !muted(MIC) && !muted(ch), "deck, mini {mini}");
            hand("fader 1 77\n");
            wait(400);
            assert_eq!(kept().vol[ch], 77, "slider, mini {mini}");
            // يطفي وهو ماسك زر: الترك ما يسوي شي، وبعدها يرجع الكتم
            hand(&format!("down {b}\n"));
            ui(json!({"t": "deck", "on": false}));
            hand(&format!("up {b}\n"));
            assert_eq!(fd(1), (false, false));
            hand(&format!("down {b}\n"));
            assert!(muted(ch), "mutes again, mini {mini}");
            hand(&format!("up {b}\n"));
            ui(json!({"t": "deckkey", "i": 5, "k": 3, "v": "kick.com"}));
            ui(json!({"t": "deckkey", "i": 9, "k": 3, "v": "kick.com"}));
            assert_eq!(kept().deck.keys[5].v, "https://kick.com");
            // البوابة: ضجة الغرفة -41 (الكسب 52) والحد -50، فالجهاز ياخذ حد أعلى من الضجة. واختياره يبقى
            hand("mic -93\n");
            wait(4500);
            assert_eq!((fx(0x14), fx(0x11), fx(0x15), kept().mic.gate.thr), (1, -28, -61, -50), "gate, mini {mini}");
            assert_eq!(key("80b", 0x30200).map(f32::from_le_bytes), Some(-28.0));
            // يتكلم: تفتح على الآخر وتبقى، حتى لو غيّر شي في المايك وهو يتكلم. ويسكت: ترجع للحد
            hand("mic -70\n");
            wait(400);
            assert_eq!((fx(0x14), fx(0x11), fx(0x15)), (1, -59, -61), "talking, mini {mini}");
            assert_eq!(key("80b", 0x30200).map(f32::from_le_bytes), Some(-59.0));
            ui(json!({"t": "mic", "k": "gate.release", "v": 18}));
            assert_eq!((fx(0x14), fx(0x11), fx(0x17)), (1, -59, 18), "changed while talking, mini {mini}");
            hand("mic -93\n");
            wait(1500);
            assert_eq!((fx(0x14), fx(0x11), kept().mic.gate.thr), (1, -28, -50), "quiet again, mini {mini}");
            // حده أعلى من الغرفة: حده هو
            ui(json!({"t": "mic", "k": "gate.thr", "v": -20}));
            assert_eq!(fx(0x11), -20);
            // آخر السلايدر: مطفية تماماً، وخطوة وحدة فوق ترجع تعزل
            ui(json!({"t": "mic", "k": "gate.thr", "v": -59}));
            assert_eq!((fx(0x14), fx(0x11), fx(0x15)), (0, -59, -6), "off, mini {mini}");
            wait(1500);
            assert_eq!((fx(0x14), fx(0x11)), (0, -59));
            ui(json!({"t": "mic", "k": "gate.thr", "v": -58}));
            assert_eq!((fx(0x14), fx(0x11), fx(0x15)), (1, -28, -61), "on again, mini {mini}");
            ui(json!({"t": "mic", "k": "gate.on", "v": false}));
            assert_eq!(fx(0x14), 0);
            // يقفل البرنامج وهو يتكلم: الحد يرجع قبل ما نطلع
            ui(json!({"t": "mic", "k": "gate.on", "v": true}));
            hand("mic -70\n");
            wait(400);
            assert_eq!(fx(0x11), -59);
            tx.send(Msg::Quit).unwrap();
            t.join().unwrap();
            assert_eq!(fx(0x11), -28, "after closing, mini {mini}");
            let _ = std::fs::remove_dir_all(&d);
        }
    }
    /// ميني توه اشتغل مع الكمبيوتر: يقول إن الأربعة تحت، وكل واحد يقول موقعه لما يتحرك هو بس. لحاله:
    /// cargo test faders_after_a_cold_start -- --ignored
    #[cfg(debug_assertions)]
    #[test]
    #[ignore]
    fn faders_after_a_cold_start() {
        use tao::platform::windows::EventLoopBuilderExtWindows;
        let el = tao::event_loop::EventLoopBuilder::<Ev>::with_user_event().with_any_thread(true).build();
        let d = std::env::temp_dir().join(format!("wxlr-cold-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("mics")).unwrap();
        std::fs::create_dir_all(d.join("data")).unwrap();
        for (k, v) in [("WXLR_DATA", d.join("data")), ("WXLR_FAKE", d.clone()), ("WXLR_MICS", d.join("mics")), ("USERPROFILE", d.clone()), ("APPDATA", d.clone())] {
            std::env::set_var(k, v);
        }
        std::env::set_var("WXLR_FAKE_MINI", "1");
        std::env::set_var("WXLR_FAKE_COLD", "1");
        // نفس ترتيب المقطع: Game، Music، Sample، System
        let chs = [GAME, MUSIC, SAMPLE, SYSTEM];
        let mut st = State::default();
        for (f, (ch, v)) in chs.into_iter().zip([148, 143, 200, 180]).enumerate() {
            st.faders[f].ch = ch;
            st.vol[ch] = v;
        }
        (st.prof_ok, st.comp_ok, st.smp_own) = (true, true, true);
        std::fs::write(d.join("data").join("state.json"), serde_json::to_vec(&st).unwrap()).unwrap();
        let (px, (tx, rx)) = (el.create_proxy(), std::sync::mpsc::channel());
        let t = { let tx = tx.clone(); std::thread::spawn(move || run(rx, tx, px, false, 5)) };
        let wait = |ms| std::thread::sleep(Duration::from_millis(ms));
        let hand = |s: &str| { std::fs::write(d.join("in.txt"), s).unwrap(); wait(400) };
        // المحفوظ، وآخر مستوى وصل للجهاز
        let now = || {
            tx.send(Msg::Save).unwrap();
            wait(150);
            let (k, l) = (read_kept::<State>(&data_file()).unwrap(), std::fs::read_to_string(d.join("log.txt")).unwrap());
            chs.map(|ch| (k.vol[ch], l.lines().rev().find_map(|x| x.strip_prefix(&format!("806 {ch} ")).map(|x| u8::from_str_radix(&x[..2], 16).unwrap())).unwrap()))
        };
        let same = |v: [u8; 4]| v.map(|x| (x, x));
        wait(1200);
        assert_eq!(now(), same([148, 143, 200, 180]), "start");
        // أول سن يتحرك: هو بس يتغير، والباقي على صوته حتى بعد وقت
        hand("fader 0 158\n");
        assert_eq!(now(), same([158, 143, 200, 180]), "one moved");
        wait(2500);
        assert_eq!(now(), same([158, 143, 200, 180]), "later");
        // الثاني، وبعدها ينزل لتحت من صدق
        hand("fader 1 90\n");
        assert_eq!(now(), same([158, 90, 200, 180]), "second moved");
        hand("fader 1 0\n");
        assert_eq!(now().map(|x| x.0), [158, 0, 200, 180], "really down");
        // انفصل ورجع وهو يعرف اثنين منها بس
        tx.send(Msg::Lost(0)).unwrap();
        std::fs::write(d.join("in.txt"), "fader 0 70\n").unwrap();
        wait(4500);
        assert_eq!(now().map(|x| x.0), [70, 0, 200, 180], "back");
        tx.send(Msg::Quit).unwrap();
        t.join().unwrap();
        std::env::remove_var("WXLR_FAKE_COLD");
        let _ = std::fs::remove_dir_all(&d);
    }
    /// أزرار السامبلر على مكسر كبير وهمي، من ضغطة الزر لين إضاءته. الأصوات بمستوى صفر فما ينسمع شي. لحاله:
    /// cargo test sampler_pads -- --ignored
    #[cfg(debug_assertions)]
    #[test]
    #[ignore]
    fn sampler_pads() {
        use tao::platform::windows::EventLoopBuilderExtWindows;
        let el = tao::event_loop::EventLoopBuilder::<Ev>::with_user_event().with_any_thread(true).build();
        let d = std::env::temp_dir().join(format!("wxlr-pads-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let snd = d.join("data").join("sounds");
        std::fs::create_dir_all(&snd).unwrap();
        std::fs::create_dir_all(d.join("mics")).unwrap();
        for (k, v) in [("WXLR_DATA", d.join("data")), ("WXLR_FAKE", d.clone()), ("WXLR_MICS", d.join("mics")), ("USERPROFILE", d.clone()), ("APPDATA", d.clone())] {
            std::env::set_var(k, v);
        }
        std::env::remove_var("WXLR_FAKE_MINI");
        let wav = |n: &str, ms: usize| {
            sb::write_wav(&snd.join(n), &vec![900i16; 48 * ms * 2], 48000).unwrap();
            Track { file: n.into(), ..Default::default() }
        };
        let mut st = State::default();
        (st.prof_ok, st.comp_ok, st.smp_own, st.full.ready, st.sb.vol) = (true, true, true, true, 0);
        st.sb.slots = vec![Slot::default(); 12];
        // فوق يسار: صوتين (قصير وطويل)، وفوق يمين: صوت طويل
        st.sb.slots[0].set_tracks(vec![wav("a.wav", 500), wav("b.wav", 6000)]);
        st.sb.slots[1].set_tracks(vec![wav("c.wav", 6000)]);
        std::fs::write(d.join("data").join("state.json"), serde_json::to_vec(&st).unwrap()).unwrap();
        let (px, (tx, rx)) = (el.create_proxy(), std::sync::mpsc::channel());
        let t = { let tx = tx.clone(); std::thread::spawn(move || run(rx, tx, px, false, 5)) };
        let wait = |ms| std::thread::sleep(Duration::from_millis(ms));
        let ui = |v: Value| { tx.send(Msg::Ui(v)).unwrap(); wait(120) };
        let hand = |s: &str| { std::fs::write(d.join("in.txt"), s).unwrap(); wait(160) };
        let (a, b, clear, bank_b, bank_a) = (EX_BTN[X_PAD], EX_BTN[X_PAD + 1], EX_BTN[X_CLEAR], EX_BTN[X_BANK + 1], EX_BTN[X_BANK]);
        // إضاءة الزر في الجهاز: 1 شغال، 0 فيه صوت، 2 فاضي، 3 يرمش
        let lit = |n: u32| {
            let l = std::fs::read_to_string(d.join("log.txt")).unwrap();
            let h = l.lines().rev().find_map(|x| x.strip_prefix("808 0 ").map(String::from)).unwrap();
            u8::from_str_radix(&h[n as usize * 2..n as usize * 2 + 2], 16).unwrap()
        };
        let tap = |n: u32| { hand(&format!("down {n}\n")); hand(&format!("up {n}\n")) };
        let kept = || { tx.send(Msg::Save).unwrap(); wait(150); read_kept::<State>(&data_file()).unwrap() };
        wait(1800);
        assert_eq!((lit(a), lit(b), lit(EX_BTN[X_PAD + 2])), (0, 0, 2));
        // الأصل مثل قبل: ضغطة تشغّل، والثانية توقف، والجاية تشغّل الصوت اللي بعده
        tap(b);
        assert_eq!(lit(b), 1);
        tap(b);
        assert_eq!(lit(b), 0);
        tap(a);
        assert_eq!(lit(a), 1);
        wait(700);
        assert_eq!(lit(a), 0, "الأول قصير وخلص");
        tap(a);
        wait(900);
        assert_eq!(lit(a), 1, "الثاني طويل");
        tap(a);
        assert_eq!(lit(a), 0);
        // شغّل التالي: كل ضغطة تبدأ وما توقف
        ui(json!({"t": "sbmode", "i": 1, "v": sb::PLAY_NEXT}));
        tap(b);
        tap(b);
        assert_eq!(lit(b), 1);
        // يخفت: يبقى مضيء نص ثانية ثم يوقف
        ui(json!({"t": "sbmode", "i": 1, "v": sb::PLAY_FADE}));
        tap(b);
        assert_eq!(lit(b), 1);
        wait(600);
        assert_eq!(lit(b), 0);
        // طول ما هو ماسكه، حتى لو غيّر المجموعة وهو ماسك
        ui(json!({"t": "sbmode", "i": 1, "v": sb::STOP_UP}));
        hand(&format!("down {b}\n"));
        wait(400);
        assert_eq!(lit(b), 1);
        tap(bank_b);
        hand(&format!("up {b}\n"));
        tap(bank_a);
        assert_eq!(lit(b), 0);
        ui(json!({"t": "sbmode", "i": 1, "v": sb::FADE_UP}));
        hand(&format!("down {b}\n"));
        hand(&format!("up {b}\n"));
        assert_eq!(lit(b), 1);
        wait(600);
        assert_eq!(lit(b), 0);
        // من الكيبورد: نفس الشي، ومن زر التشغيل في البرنامج الضغطة الثانية توقف
        ui(json!({"t": "act", "a": "sbdn:1"}));
        assert_eq!(lit(b), 1);
        ui(json!({"t": "act", "a": "sbup:1"}));
        wait(600);
        assert_eq!(lit(b), 0);
        ui(json!({"t": "sbmode", "i": 1, "v": sb::STOP_UP}));
        ui(json!({"t": "sbplay", "i": 1}));
        assert_eq!(lit(b), 1);
        ui(json!({"t": "sbplay", "i": 1}));
        assert_eq!(lit(b), 0);
        // يعيد نفسه: صوت نص ثانية يبقى شغال، وتغيير الوظيفة يخليه يخلص
        ui(json!({"t": "sbless", "i": 0, "k": 1}));
        assert!(!snd.join("b.wav").exists());
        ui(json!({"t": "sbmode", "i": 0, "v": sb::LOOP}));
        tap(a);
        wait(1500);
        assert_eq!(lit(a), 1);
        ui(json!({"t": "sbmode", "i": 0, "v": sb::PLAY_STOP}));
        wait(700);
        assert_eq!(lit(a), 0);
        // صوتين زيادة، وقص الثاني، وعشوائي، ونقل الخانة: الأصوات تنتقل ووظيفة الزر تبقى
        wav("d.wav", 1000);
        wav("e.wav", 1000);
        ui(json!({"t": "sbmore", "i": 0, "file": "d.wav", "name": "D"}));
        ui(json!({"t": "sbmore", "i": 0, "file": "e.wav", "name": "E"}));
        ui(json!({"t": "sbtrim", "i": 0, "k": 1, "a": 200, "b": 600}));
        ui(json!({"t": "sbrnd", "i": 0, "v": true}));
        ui(json!({"t": "sbtry", "i": 0, "k": 2}));
        assert_eq!(lit(a), 1);
        ui(json!({"t": "sbtry", "i": 0, "k": 2}));
        assert_eq!(lit(a), 0);
        ui(json!({"t": "sbswap", "i": 0, "to": 5}));
        let s = kept().sb.slots;
        let v = s[5].tracks();
        assert_eq!((v.len(), v[1].name.as_str(), v[1].a, v[1].b, v[2].file.as_str()), (3, "D", 200, 600, "e.wav"));
        assert_eq!((s[0].rnd, s[5].rnd, s[0].tracks().len(), s[1].mode), (true, false, 0, sb::STOP_UP));
        assert_eq!(lit(a), 2);
        // زر المسح ثم زر الصوت: كل أصواته تنشال مع ملفاتها
        tap(bank_b);
        tap(clear);
        assert_eq!(lit(b), 3);
        tap(b);
        assert_eq!((lit(b), lit(clear)), (2, 2));
        assert!(kept().sb.slots[5].tracks().is_empty() && !snd.join("e.wav").exists() && !snd.join("a.wav").exists() && snd.join("c.wav").exists());
        // أصوات البروفايل الرسمي: للزر الفاضي بس
        wav("o.wav", 300);
        ui(json!({"t": "sbofficial", "i": 1, "mode": 0, "rnd": false, "v": [{"file": "o.wav", "name": "O", "a": 0, "b": 0}]}));
        assert!(!snd.join("o.wav").exists());
        wav("o.wav", 300);
        ui(json!({"t": "sbofficial", "i": 9, "mode": 4, "rnd": true, "v": [{"file": "o.wav", "name": "O", "a": 0, "b": 0}]}));
        let s = kept().sb.slots;
        assert_eq!((s[9].file.as_str(), s[9].mode, s[9].rnd, s[1].file.as_str()), ("o.wav", 4, true, "c.wav"));
        // مجلد ثاني: كل الأصوات تنتقل
        wav("p.wav", 300);
        ui(json!({"t": "sbmore", "i": 9, "file": "p.wav", "name": ""}));
        ui(json!({"t": "sbdir", "p": d.join("new").to_string_lossy()}));
        wait(300);
        assert!(["c.wav", "o.wav", "p.wav"].iter().all(|f| d.join("new").join(f).is_file() && !snd.join(f).exists()));
        tx.send(Msg::Quit).unwrap();
        t.join().unwrap();
        let _ = std::fs::remove_dir_all(&d);
    }
    #[test]
    fn just_plugged_in() {
        let t = Instant::now();
        let s = |n: u64| t + Duration::from_millis(n);
        // موجود من قبل ما نشتغل: على طول
        let mut p = Plug::default();
        assert!(p.ready(true, t));
        // انفصل وانوصل: ننتظره
        assert!(!p.ready(false, t));
        assert!(!p.ready(true, s(100)) && p.at == Some(s(2100)));
        assert!(!p.ready(true, s(2000)) && p.ready(true, s(2100)) && p.ready(true, s(2200)));
        // انفصل وهو ينتظر: من أول
        assert!(!p.ready(false, s(3000)) && !p.ready(true, s(3100)));
        assert!(!p.ready(false, s(3200)) && !p.ready(true, s(5300)) && p.ready(true, s(7300)));
    }
    #[test]
    fn mini_samples_always_heard() {
        let (none, all) = ([false; 6], [true, true, true, false, false, true]);
        // الصغير بدون ولا مربع: للسماعات والستريم والشات، واللاين أوت مثل ما اختار
        assert_eq!(sample_to(none, true, false), all);
        assert_eq!(sample_to([false, false, false, false, true, false], true, false), [true, true, true, false, true, true]);
        // علامة ستريم 2 الباقية ما تنحسب لو الجهاز ما يعرفه
        assert_eq!(sample_to([false, false, false, false, false, true], true, false), all);
        // اختار: على اختياره، والكبير ما يتغير
        let hp = [true, false, false, false, false, false];
        assert_eq!((sample_to(hp, true, false), sample_to(none, false, false)), (hp, none));
    }
    #[test]
    fn samples_ticked_by_us_go_off() {
        let all = [true, true, true, false, true, true];
        let off = [false, false, false, false, true, false];
        assert_eq!((sample_own(all, true), sample_own(all, false)), (off, off));
        // طفى الشات بنفسه في 1.9.3
        let his = [true, true, false, false, false, true];
        assert_eq!(sample_own(his, true), his);
    }
    #[test]
    fn buttons_reach_someone() {
        assert!(sb_lost(&[false; 6], true));
        // جهاز ما عنده ستريم 2: علامته الباقية ما توصل لأحد
        let two = [false, false, false, false, false, true];
        assert!(sb_lost(&two, false) && !sb_lost(&two, true));
        // أي مخرج شغال = اختياره، ما نلمسه
        for o in [0, 1, 2, 4] {
            let mut r = [false; 6];
            r[o] = true;
            assert!(!sb_lost(&r, false));
        }
    }
    #[test]
    fn no_loud_moment() {
        let new = State::default().vol;
        let at = |v: &[usize], c: usize| v.iter().position(|x| *x == c).unwrap();
        let with = |h: u8, l: u8| {
            let mut o = new;
            (o[HEADPHONES], o[LINEOUT]) = (h, l);
            vol_order(Some(&o), &new)
        };
        for v in [vol_order(None, &new), with(255, 255), with(0, 0), with(255, 0)] {
            let mut all = v.clone();
            all.sort();
            assert_eq!(all, (0..11).collect::<Vec<_>>());
        }
        let v = with(255, 0);
        assert!(at(&v, HEADPHONES) < at(&v, MIC) && at(&v, LINEOUT) > at(&v, MICMON));
        assert!(at(&vol_order(None, &new), HEADPHONES) < at(&v, MIC));
    }
}
