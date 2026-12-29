// «ستريم ديك» مع دسكورد و OBS: الأسماء والأيقونات والرسايل، للصفحة وللرسالة اللي تطلع على الشاشة
const DW = {
  ar: {
    chat: { mute: 'ميوت المايك', deaf: 'دفن (ميوت وسماعة)', share: 'شير اللعبة', cam: 'الكاميرا', leave: 'اطلع من الروم', clip: 'احفظ كليب', hide: 'وضع الستريمر', board: 'الساوند بورد', ptt: 'اضغط عشان تتكلم', ptm: 'ميوت وانت ضاغط' },
    more: { mute: 'ضغطة تكتم وضغطة تفتح', deaf: 'ما تسمع أحد ولا أحد يسمعك', cam: 'ضغطة تفتحها وضغطة تقفلها', leave: 'يطلعك من الروم الصوتي', clip: 'لازم الكليبات شغالة في دسكورد', hide: 'يخفي معلوماتك في دسكورد', board: 'تطلع وانت ضاغط الزر', ptt: 'صوتك يطلع وانت ضاغط الزر', ptm: 'صوتك ينكتم وانت ضاغط الزر' },
    sh: 'الشير', sh_m: 'شاشة أو برنامج أو اللعبة', scr: n => `شير شاشة ${n}`, app: n => `شير ${n}`,
    obs: { stream: 'البث', rec: 'التسجيل', pause: 'وقّف التسجيل مؤقت', replay: 'احفظ آخر لقطة', rbuf: 'تشغيل اللقطات', vcam: 'الكاميرا الوهمية', shot: 'صورة للشاشة' },
    obsm: { stream: 'يبدا البث ويقفله', rec: 'يبدا التسجيل ويقفله', pause: 'ضغطة توقفه وضغطة تكمله', replay: 'Replay Buffer: يحفظ اللي صار قبل شوي', rbuf: 'يشغل Replay Buffer ويقفله', vcam: 'Virtual Camera: تشغلها وتقفلها', shot: 'يحفظ صورة من المشهد' },
    say: {
      stream: ['بدا البث', 'وقف البث'], rec: ['بدا التسجيل', 'وقف التسجيل'], pause: ['التسجيل موقف مؤقت', 'كمل التسجيل'], rbuf: ['اللقطات اشتغلت', 'اللقطات طفت'], vcam: ['الكاميرا الوهمية اشتغلت', 'الكاميرا الوهمية طفت'],
      replay: 'انحفظت اللقطة', rfirst: 'اللقطات كانت طافية وشغلناها. اضغط مرة ثانية وقت ما تبي تحفظ', shot: 'انحفظت الصورة', scene: 'المشهد: @', show: ['ظهر @', 'اختفى @'], mute: ['انفتح صوت @', 'انكتم @'],
      gone: '@ ما هو موجود في OBS. اختاره من جديد', norec: 'ما فيه تسجيل شغال', nopause: 'التسجيل ما يتوقف مؤقت وجودته مثل البث. غيرها من إعدادات OBS', norb: 'فعّل Replay Buffer من إعدادات OBS أول', novc: 'الكاميرا الوهمية مو موجودة في OBS', err: 'OBS ما قبل الأمر',
      shut: 'افتح OBS أول', off: 'اربط OBS أول من صفحة ستريم ديك', none: 'ما لقينا OBS في جهازك', pass: 'OBS ما قبل كلمة السر. اقفله وافتحه',
      dmute: ['انكتم مايكك في دسكورد', 'انفتح مايكك في دسكورد'], ddeaf: ['اندفنت في دسكورد', 'رجع صوت دسكورد'], dshare: ['بدا الشير', 'وقف الشير'], dleave: 'طلعت من الروم', dcam: ['انفتحت الكاميرا', 'تقفلت الكاميرا'],
      droom: 'ادخل روم صوتي أول', dgame: 'ما لقينا لعبة شغالة', dapp: 'البرنامج مو شغال', dscreen: 'الشاشة مو موصولة', dneed: 'افتح دسكورد أول', dnew: 'نسخة دسكورد هذي ما نقدر نختار لها الشاشة أو البرنامج', dold: 'هالدسكورد ما نقدر نختار له وش يعرض. حدّث اللانشر', dnocam: 'الكاميرا ما انفتحت. شوفها في إعدادات دسكورد', dsoon: 'اقفل دسكورد وافتحه مرة وحدة وبيشتغل الزر', derr: 'دسكورد ما قبل الأمر',
    },
  },
  en: {
    chat: { mute: 'Mute mic', deaf: 'Deafen', share: 'Share the game', cam: 'Camera', leave: 'Leave the room', clip: 'Save a clip', hide: 'Streamer Mode', board: 'Soundboard', ptt: 'Push to talk', ptm: 'Push to mute' },
    more: { mute: 'Press to mute, press to unmute', deaf: 'You hear no one and no one hears you', cam: 'Press to turn on, press to turn off', leave: 'Leaves the voice channel', clip: 'Clips must be on in Discord', hide: 'Hides your details in Discord', board: 'Opens while you hold the button', ptt: 'You are heard while you hold the button', ptm: 'You are muted while you hold the button' },
    sh: 'Screen share', sh_m: 'A screen, an app or the game', scr: n => `Share screen ${n}`, app: n => `Share ${n}`,
    obs: { stream: 'Stream', rec: 'Recording', pause: 'Pause recording', replay: 'Save replay', rbuf: 'Replay Buffer', vcam: 'Virtual Camera', shot: 'Screenshot' },
    obsm: { stream: 'Starts and stops the stream', rec: 'Starts and stops recording', pause: 'Press to pause, press to go on', replay: 'Saves what just happened', rbuf: 'Turns the Replay Buffer on and off', vcam: 'Turns the Virtual Camera on and off', shot: 'Saves a picture of the scene' },
    say: {
      stream: ['Stream started', 'Stream stopped'], rec: ['Recording started', 'Recording stopped'], pause: ['Recording paused', 'Recording resumed'], rbuf: ['Replay Buffer is on', 'Replay Buffer is off'], vcam: ['Virtual Camera is on', 'Virtual Camera is off'],
      replay: 'Replay saved', rfirst: 'The Replay Buffer was off, it is on now. Press again when you want to save', shot: 'Screenshot saved', scene: 'Scene: @', show: ['@ is shown', '@ is hidden'], mute: ['@ unmuted', '@ muted'],
      gone: '@ is not in OBS any more. Choose it again', norec: 'Nothing is being recorded', nopause: 'OBS can\'t pause while the recording quality is “Same as stream”. Change it in the OBS settings', norb: 'Turn on Replay Buffer in the OBS settings first', novc: 'OBS has no Virtual Camera here', err: 'OBS refused it',
      shut: 'Open OBS first', off: 'Connect OBS first on the Stream Deck page', none: 'OBS was not found on this PC', pass: 'OBS refused the password. Close and open it',
      dmute: ['Discord mic muted', 'Discord mic on'], ddeaf: ['Discord deafened', 'Discord sound is back'], dshare: ['Screen share started', 'Screen share stopped'], dleave: 'You left the room', dcam: ['Camera is on', 'Camera is off'],
      droom: 'Join a voice channel first', dgame: 'No game is running', dapp: 'That app is not running', dscreen: 'That screen is not connected', dneed: 'Open Discord first', dnew: 'This Discord version can\'t be told which screen or app to share', dold: 'This Discord can\'t be told what to share. Update the launcher', dnocam: 'The camera did not start. Check it in the Discord settings', dsoon: 'Close Discord and open it once, then the button works', derr: 'Discord refused it',
    },
  },
};
const DG = {
  mute: '<path d="M2 2l20 20M9 9v3a3 3 0 0 0 5.1 2.1M15 9.3V5a3 3 0 0 0-5.9-.7"/><path d="M17 16.9A7 7 0 0 1 5 12v-2M19 10v2a7 7 0 0 1-.1 1.2M12 19v3M8 22h8"/>',
  deaf: '<path d="M3 13v-1a9 9 0 0 1 3-6.7M9 3.5A9 9 0 0 1 21 12v5"/><path d="M3 14h3a2 2 0 0 1 2 2v3a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2zM16.5 14.7A2 2 0 0 1 18 14h3"/><path d="M2 2l20 20"/>',
  share: '<rect x="2" y="3" width="20" height="14" rx="2"/><path d="M8 21h8M12 17v4M12 13.5v-7M9 9.3l3-3 3 3"/>',
  cam: '<path d="m22 7-6 5 6 5V7z"/><rect x="2" y="5" width="14" height="14" rx="2"/>',
  leave: '<path d="M22 13.5c0-1.2-.5-2.2-1.5-2.9C18.3 9 15.3 8 12 8s-6.3 1-8.5 2.6C2.5 11.3 2 12.3 2 13.5V16l5 .5.5-3.3a14 14 0 0 1 9 0L17 16.5l5-.5z"/>',
  clip: '<circle cx="6" cy="6" r="3"/><circle cx="6" cy="18" r="3"/><path d="M20 4 8.1 15.9M14.5 14.5 20 20M8.1 8.1 12 12"/>',
  hide: '<path d="M17.9 17.9A10 10 0 0 1 12 20C5 20 1 12 1 12a18 18 0 0 1 5.1-5.9M9.9 4.2A9 9 0 0 1 12 4c7 0 11 8 11 8a18 18 0 0 1-2.2 3.2M14.1 14.1a3 3 0 1 1-4.2-4.2M1 1l22 22"/>',
  board: '<rect x="3" y="3" width="7" height="7" rx="1.5"/><rect x="14" y="3" width="7" height="7" rx="1.5"/><rect x="3" y="14" width="7" height="7" rx="1.5"/><rect x="14" y="14" width="7" height="7" rx="1.5"/>',
  ptt: '<rect x="9" y="2" width="6" height="12" rx="3"/><path d="M5 10v1a7 7 0 0 0 14 0v-1M12 18v4M8 22h8"/>',
  game: '<path d="M6 11h4M8 9v4M15 12h.01M18 10h.01"/><path d="M17.3 5H6.7a4 4 0 0 0-4 3.6C2.6 9.4 2 14.5 2 16a3 3 0 0 0 3 3c1 0 1.5-.5 2-1l1.4-1.4A2 2 0 0 1 9.8 16h4.4a2 2 0 0 1 1.4.6L17 18c.5.5 1 1 2 1a3 3 0 0 0 3-3c0-1.5-.6-6.6-.7-7.4a4 4 0 0 0-4-3.6z"/>',
  stream: '<circle cx="12" cy="12" r="2"/><path d="M16.2 7.8a6 6 0 0 1 0 8.4M7.8 16.2a6 6 0 0 1 0-8.4M19.1 4.9a10 10 0 0 1 0 14.2M4.9 19.1a10 10 0 0 1 0-14.2"/>',
  rec: '<circle cx="12" cy="12" r="9"/><circle cx="12" cy="12" r="4" fill="currentColor"/>',
  pause: '<path d="M8.5 5v14M15.5 5v14"/>',
  replay: '<path d="M3 12a9 9 0 1 0 3-6.7L3 8M3 3v5h5"/><path d="m10.5 9 5 3-5 3z"/>',
  rbuf: '<path d="M3 12a9 9 0 1 0 3-6.7L3 8M3 3v5h5M12 7v5l3.5 2"/>',
  shot: '<rect x="3" y="3" width="18" height="18" rx="2"/><circle cx="8.5" cy="8.5" r="1.5"/><path d="m21 15-5-5L5 21"/>',
  scene: '<path d="m12 2 10 5-10 5L2 7zM2 17l10 5 10-5M2 12l10 5 10-5"/>',
  show: '<path d="M1 12s4-8 11-8 11 8 11 8-4 8-11 8S1 12 1 12z"/><circle cx="12" cy="12" r="3"/>',
  vol: '<path d="M11 5 6 9H2v6h4l5 4V5z"/><path d="m22 9-6 6M16 9l6 6"/>',
  alert: '<path d="M12 3 2 20h20L12 3zM12 10v4.5M12 17.5h.01"/>',
};
DG.ptm = DG.mute; DG.vcam = DG.cam;
const dwOf = l => DW[l === 'en' ? 'en' : 'ar'];
// أيقونة اللي على الزر: k = 4 دسكورد، 5 = OBS
function dwIcon(k, v) {
  const p = v.split('\n');
  return DG[k === 5 && p[0] === 'mute' ? 'vol' : v === 'share' ? 'game' : p[0]] || DG.alert;
}
// اسم اللي على الزر بلغة البرنامج
function dwName(k, v, n, l) {
  const w = dwOf(l), p = v.split('\n');
  if (k === 4) return p[1] === 'screen' ? w.scr(p[2]) : p[1] === 'app' ? w.app(n || '') : w.chat[p[0]] || '';
  return w.obs[p[0]] && p.length === 1 ? w.obs[p[0]] : p[p.length - 1];
}
// رسالة من الزر: النص والأيقونة
function dwSay(d, l) {
  const w = dwOf(l).say, x = w[d.a] || w.err, s = Array.isArray(x) ? x[d.off ? 1 : 0] : x;
  const swap = d.a === 'mute' ? (d.off ? 'vol' : 'ptt') : d.a === 'show' ? (d.off ? 'hide' : 'show') : d.a === 'dmute' ? (d.off ? 'ptt' : 'mute') : { rfirst: 'rbuf', ddeaf: 'deaf', dshare: 'share', dleave: 'leave', dcam: 'cam' }[d.a] || d.a;
  return { text: s.replace('@', () => d.name || ''), icon: DG[d.bad ? 'alert' : swap] || DG.alert };
}
