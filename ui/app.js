'use strict';
// InizioXlr - واجهة التحكم
const $ = (s, r = document) => r.querySelector(s), $$ = (s, r = document) => [...r.querySelectorAll(s)];
const el = h => { const t = document.createElement('template'); t.innerHTML = h.trim(); return t.content.firstElementChild; };
const clamp = (v, a, b) => Math.min(b, Math.max(a, v));
const esc = s => String(s ?? '').replace(/[&<>"']/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
const MOCK = !window.ipc;
const post = m => MOCK ? mock(m) : window.ipc.postMessage(JSON.stringify(m));
const store = (k, v) => { try { if (v === undefined) return localStorage.getItem('wx.' + k); localStorage.setItem('wx.' + k, v); } catch (e) { return null; } };

// ---------- الأيقونات ----------
const I = {
  fig: '<circle cx="12" cy="7.5" r="4"/><path d="M4 21a8 8 0 0 1 16 0"/>',
  mixer: '<path d="M4 21v-7M4 10V3M12 21v-9M12 8V3M20 21v-5M20 12V3M1 14h6M9 8h6M17 16h6"/>',
  route: '<circle cx="5" cy="6" r="2.2"/><circle cx="5" cy="18" r="2.2"/><circle cx="19" cy="12" r="2.2"/><path d="M7.2 6H10a4 4 0 0 1 4 4 2 2 0 0 0 2 2h.8M7.2 18H10a4 4 0 0 0 4-4"/>',
  mic: '<rect x="9" y="3" width="6" height="11" rx="3"/><path d="M5 11a7 7 0 0 0 14 0M12 18v3M8 21h8"/>',
  micoff: '<path d="M3 3l18 18M9 9v2a3 3 0 0 0 5.1 2.1M15 9.3V6a3 3 0 0 0-5.7-1.3"/><path d="M19 11a7 7 0 0 1-1.1 3.7M5 11a7 7 0 0 0 11.5 5.4M12 18v3M8 21h8"/>',
  light: '<path d="M9 18h6M10 22h4M12 2a7 7 0 0 0-4 12.7V17h8v-2.3A7 7 0 0 0 12 2z"/>',
  gear: '<circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.7 1.7 0 0 0 .3 1.8l.1.1a2 2 0 1 1-2.8 2.8l-.1-.1a1.7 1.7 0 0 0-1.8-.3 1.7 1.7 0 0 0-1 1.5V21a2 2 0 1 1-4 0v-.1a1.7 1.7 0 0 0-1.1-1.5 1.7 1.7 0 0 0-1.8.3l-.1.1a2 2 0 1 1-2.8-2.8l.1-.1a1.7 1.7 0 0 0 .3-1.8 1.7 1.7 0 0 0-1.5-1H3a2 2 0 1 1 0-4h.1a1.7 1.7 0 0 0 1.5-1.1 1.7 1.7 0 0 0-.3-1.8l-.1-.1a2 2 0 1 1 2.8-2.8l.1.1a1.7 1.7 0 0 0 1.8.3H9a1.7 1.7 0 0 0 1-1.5V3a2 2 0 1 1 4 0v.1a1.7 1.7 0 0 0 1 1.5 1.7 1.7 0 0 0 1.8-.3l.1-.1a2 2 0 1 1 2.8 2.8l-.1.1a1.7 1.7 0 0 0-.3 1.8V9a1.7 1.7 0 0 0 1.5 1H21a2 2 0 1 1 0 4h-.1a1.7 1.7 0 0 0-1.5 1z"/>',
  music: '<path d="M9 18V5l11-2v13"/><circle cx="6" cy="18" r="3"/><circle cx="17" cy="16" r="3"/>',
  chat: '<path d="M21 11.5a8.4 8.4 0 0 1-12.2 7.5L3 21l1.9-5.4A8.4 8.4 0 1 1 21 11.5z"/>',
  monitor: '<rect x="3" y="4" width="18" height="12" rx="2"/><path d="M8 20h8M12 16v4"/>',
  game: '<path d="M6 11h4M8 9v4M15 12h.01M18 10h.01"/><path d="M17.3 5H6.7a4 4 0 0 0-4 3.6l-.7 6.5A3 3 0 0 0 5 18.5c1 0 2-.5 2.6-1.4L9 15h6l1.4 2.1c.6.9 1.6 1.4 2.6 1.4a3 3 0 0 0 3-3.4l-.7-6.5A4 4 0 0 0 17.3 5z"/>',
  console: '<rect x="2" y="8" width="20" height="11" rx="3"/><path d="M8 4l4 4 4-4M6 13.5h3M7.5 12v3M16 13h.01M18 14.5h.01"/>',
  plug: '<path d="M12 22v-5M9 8V2M15 8V2M18 8v3a6 6 0 0 1-12 0V8z"/>',
  pads: '<rect x="3" y="3" width="7.5" height="7.5" rx="2"/><rect x="13.5" y="3" width="7.5" height="7.5" rx="2"/><rect x="3" y="13.5" width="7.5" height="7.5" rx="2"/><rect x="13.5" y="13.5" width="7.5" height="7.5" rx="2"/>',
  hp: '<path d="M3 18v-6a9 9 0 0 1 18 0v6"/><path d="M21 19a2 2 0 0 1-2 2h-1a2 2 0 0 1-2-2v-3a2 2 0 0 1 2-2h3zM3 19a2 2 0 0 0 2 2h1a2 2 0 0 0 2-2v-3a2 2 0 0 0-2-2H3z"/>',
  ear: '<path d="M6 8.5a6 6 0 1 1 12 0c0 6-6 6-6 10a3 3 0 0 1-6 0"/><path d="M9.5 9a2.5 2.5 0 1 1 5 0"/>',
  speaker: '<rect x="5" y="2" width="14" height="20" rx="2.5"/><circle cx="12" cy="14" r="4"/><path d="M12 6.5h.01"/>',
  stream: '<circle cx="12" cy="12" r="2"/><path d="M16.2 7.8a6 6 0 0 1 0 8.4M7.8 16.2a6 6 0 0 1 0-8.4M19.1 4.9a10 10 0 0 1 0 14.2M4.9 19.1a10 10 0 0 1 0-14.2"/>',
  chatmic: '<path d="M21 11.5a8.4 8.4 0 0 1-12.2 7.5L3 21l1.9-5.4A8.4 8.4 0 1 1 21 11.5z"/><path d="M12 7.5v5M9.5 10.5a2.5 2.5 0 0 0 5 0"/>',
  sampler: '<circle cx="12" cy="12" r="9"/><circle cx="12" cy="12" r="3.2"/>',
  sun: '<circle cx="12" cy="12" r="4"/><path d="M12 2v2M12 20v2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M2 12h2M20 12h2M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4"/>',
  moon: '<path d="M21 12.8A9 9 0 1 1 11.2 3a7 7 0 0 0 9.8 9.8z"/>',
  min: '<path d="M6 12h12"/>',
  max: '<rect x="5.5" y="5.5" width="13" height="13" rx="2.5"/>',
  restore: '<rect x="4.5" y="8.5" width="11" height="11" rx="2.2"/><path d="M8.5 8.5V7a2.5 2.5 0 0 1 2.5-2.5h6A2.5 2.5 0 0 1 19.5 7v6a2.5 2.5 0 0 1-2.5 2.5h-1.5"/>',
  close: '<path d="M6.5 6.5l11 11M17.5 6.5l-11 11"/>',
  down: '<path d="m6 9 6 6 6-6"/>',
  chevu: '<path d="m6 15 6-6 6 6"/>',
  next: '<path d="m9 6 6 6-6 6"/>',
  vol: '<path d="M11 5 6 9H2v6h4l5 4V5z"/><path d="M15.5 8.5a5 5 0 0 1 0 7M19 5a10 10 0 0 1 0 14"/>',
  volx: '<path d="M11 5 6 9H2v6h4l5 4V5z"/><path d="m22 9-6 6M16 9l6 6"/>',
  plus: '<path d="M12 5v14M5 12h14"/>',
  minus: '<path d="M5 12h14"/>',
  trash: '<path d="M3 6h18M8 6V4h8v2M19 6l-1 14H6L5 6M10 11v5M14 11v5"/>',
  save: '<path d="M5 3h11l4 4v13a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1z"/><path d="M8 3v5h7V3M8 21v-7h8v7"/>',
  filep: '<path d="M14 3H7a1 1 0 0 0-1 1v16a1 1 0 0 0 1 1h10a1 1 0 0 0 1-1V7z"/><path d="M14 3v4h4M12 11v6M9 14h6"/>',
  copy: '<rect x="9" y="8" width="11" height="13" rx="1.5"/><path d="M5 16H4V4a1 1 0 0 1 1-1h10v2"/>',
  edit: '<path d="M12 20h9M16.5 3.5a2.1 2.1 0 0 1 3 3L7 19l-4 1 1-4z"/>',
  check: '<path d="m5 12 5 5L20 7"/>',
  refresh: '<path d="M21 12a9 9 0 1 1-2.6-6.4L21 8M21 3v5h-5"/>',
  folder: '<path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/>',
  import: '<path d="M12 3v12M7 10l5 5 5-5M5 21h14"/>',
  key: '<rect x="2" y="6" width="20" height="12" rx="2.5"/><path d="M6 10h.01M10 10h.01M14 10h.01M18 10h.01M7 14h10"/>',
  alert: '<path d="M12 9v4M12 17h.01"/><path d="M10.3 3.9 1.8 18a2 2 0 0 0 1.7 3h17a2 2 0 0 0 1.7-3L13.7 3.9a2 2 0 0 0-3.4 0z"/>',
  spin: '<path d="M21 12a9 9 0 1 1-9-9"/>',
  usb: '<path d="M12 2v15M12 17a2.5 2.5 0 1 0 0 5 2.5 2.5 0 0 0 0-5zM8 6l4-4 4 4M7 10v2l5 3M17 9v3l-5 3"/>',
  palette: '<circle cx="13.5" cy="6.5" r="1.4"/><circle cx="17.5" cy="10.5" r="1.4"/><circle cx="8.5" cy="7.5" r="1.4"/><circle cx="6.5" cy="12.5" r="1.4"/><path d="M12 2a10 10 0 0 0 0 20c1.1 0 2-.9 2-2 0-.5-.2-1-.5-1.3-.3-.4-.5-.8-.5-1.3 0-1.1.9-2 2-2h2.4A5.6 5.6 0 0 0 22 9.8C22 5.5 17.5 2 12 2z"/>',
  spark: '<path d="M12 3v4M12 17v4M3 12h4M17 12h4M6 6l2.5 2.5M15.5 15.5 18 18M6 18l2.5-2.5M15.5 8.5 18 6"/>',
  discord: '<path fill="currentColor" stroke="none" d="M19.73 4.87a18.2 18.2 0 0 0-4.6-1.44c-.21.4-.4.8-.58 1.21-1.69-.25-3.4-.25-5.1 0-.18-.41-.37-.82-.59-1.2-1.6.27-3.14.75-4.6 1.43A19.04 19.04 0 0 0 .96 17.7a18.43 18.43 0 0 0 5.63 2.87c.46-.62.86-1.28 1.2-1.98-.65-.25-1.29-.55-1.9-.92.17-.12.32-.24.47-.37 3.58 1.7 7.7 1.7 11.28 0l.46.37c-.6.36-1.25.67-1.9.92.35.7.75 1.35 1.2 1.98 2.03-.63 3.94-1.6 5.64-2.87.47-4.87-.78-9.09-3.3-12.83ZM8.3 15.12c-1.1 0-2-1.02-2-2.27 0-1.24.88-2.26 2-2.26s2.02 1.02 2 2.26c0 1.25-.89 2.27-2 2.27Zm7.4 0c-1.1 0-2-1.02-2-2.27 0-1.24.88-2.26 2-2.26s2.02 1.02 2 2.26c0 1.25-.88 2.27-2 2.27Z"/>',
  globe: '<circle cx="12" cy="12" r="9"/><path d="M3 12h18M12 3a14 14 0 0 1 0 18M12 3a14 14 0 0 0 0 18"/>',
  power: '<path d="M12 2v10M18.4 6.6a9 9 0 1 1-12.8 0"/>',
  bleep: '<path d="M2 12h3l2.5-6 4 12 3-9 2 3h5.5"/>',
  gate: '<path d="M4 20V8l8-5 8 5v12M9 20v-6h6v6"/>',
  comp: '<path d="M4 14h4l2-6 4 10 2-4h4"/><path d="M3 4h18M3 20h18" opacity=".5"/>',
  eq: '<path d="M2 14c2.5 0 3-7 5.5-7S10 17 12.5 17 15 10 17.5 10 20 13 22 13"/>',
  sliders: '<path d="M4 6h10M18 6h2M4 12h4M12 12h8M4 18h12M20 18h0"/><circle cx="16" cy="6" r="2"/><circle cx="10" cy="12" r="2"/><circle cx="18" cy="18" r="2"/>',
  tray: '<rect x="3" y="4" width="18" height="16" rx="2.5"/><path d="M3 14h5l1.5 2h5L16 14h5"/>',
  bell: '<path d="M6 8a6 6 0 0 1 12 0c0 7 3 9 3 9H3s3-2 3-9M10.3 21a1.9 1.9 0 0 0 3.4 0"/>',
  step: '<path d="M12 19V5M5 12l7-7 7 7"/>',
  wave: '<path d="M2 12c2 0 2-5 4-5s2 10 4 10 2-14 4-14 2 18 4 18 2-9 4-9"/>',
  save: '<path d="M5 3h11l5 5v11a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2z"/><path d="M7 3v6h9M7 21v-7h10v7"/>',
  fx: '<path d="M2 13h2l2-5 3 9 3-13 3 11 2-4h5"/><path d="M19 3v4M17 5h4"/>',
  power: '<path d="M12 3v8"/><path d="M6.4 6.6a8 8 0 1 0 11.2 0"/>',
  vdeep: '<path d="M3 8c2.2-3 4.2 3 6 0s4 3 6 0 4 3 6 0"/><path d="M12 12v9M8.5 17.5 12 21l3.5-3.5"/>',
  vhigh: '<path d="M3 16c2.2-3 4.2 3 6 0s4 3 6 0 4 3 6 0"/><path d="M12 12V3M8.5 6.5 12 3l3.5 3.5"/>',
  monster: '<path d="M5 2.5 7 8M19 2.5 17 8"/><path d="M12 6c-4.4 0-7.5 3-7.5 7.3C4.5 18 8 21.5 12 21.5s7.5-3.5 7.5-8.2C19.5 9 16.4 6 12 6z"/><path d="m8.5 11.5 2 1.2M15.5 11.5l-2 1.2M8.5 16.5l1.75 1.5 1.75-1.5 1.75 1.5 1.75-1.5"/>',
  child: '<circle cx="12" cy="13" r="8"/><path d="M9.5 11.5h.01M14.5 11.5h.01M9.5 15.5c1.4 1.4 3.6 1.4 5 0M12 5c0-2 2.2-2.4 2.6-1"/>',
  chip: '<path d="M7.5 7.5 5 3l4.5 2.5M16.5 7.5 19 3l-4.5 2.5"/><circle cx="12" cy="13" r="7.5"/><path d="M9.5 11.5h.01M14.5 11.5h.01M11 15.5v3h2v-3M9.5 15.5h5"/>',
  robot: '<rect x="5" y="8" width="14" height="12" rx="2"/><path d="M12 4.5V8M9.5 13h.01M14.5 13h.01M9.5 16.5h5M2.5 12.5v4M21.5 12.5v4"/><circle cx="12" cy="3.5" r="1"/>',
  radio: '<rect x="3" y="8" width="18" height="13" rx="2"/><path d="m7 8 10-5"/><circle cx="15.5" cy="14.5" r="3"/><path d="M6.5 12.5h4M6.5 16.5h4"/>',
  mega: '<path d="M3 10v4h3l10 5.5v-15L6 10H3z"/><path d="M19 9a4.5 4.5 0 0 1 0 6M7 14.5l1.2 5h3l-1-4"/>',
  silver: '<circle cx="4.8" cy="12" r="1.8"/><path d="M9 8.6a5 5 0 0 1 0 6.8M12.6 6a9 9 0 0 1 0 12M16.2 3.4a13 13 0 0 1 0 17.2"/>',
  cave: '<path d="M2.5 20.5h19M4.5 20.5v-9a7.5 7.5 0 0 1 15 0v9"/><path d="M9 20.5V16a3 3 0 0 1 6 0v4.5"/>',
  ghost: '<path d="M5.5 21V10.5a6.5 6.5 0 0 1 13 0V21l-2.2-1.8-2.1 1.8-2.2-1.8-2.2 1.8-2.1-1.8z"/><path d="M9.8 10.5h.01M14.2 10.5h.01"/>',
  alien: '<path d="M12 2.5c-5 0-8.5 3.2-8.5 7.5 0 5.3 5.3 10.6 8.5 11.5 3.2-.9 8.5-6.2 8.5-11.5 0-4.3-3.5-7.5-8.5-7.5z"/><path d="M6.8 11c2.2 0 3.5 1.2 3.5 3.3-2.2 0-3.5-1.2-3.5-3.3zM17.2 11c-2.2 0-3.5 1.2-3.5 3.3 2.2 0 3.5-1.2 3.5-3.3z"/>',
  play: '<path d="M7.5 4.8v14.4L19 12z"/>',
  stop: '<rect x="6.5" y="6.5" width="11" height="11" rx="1.5"/>',
  back: '<path d="M4 4v5h5"/><path d="M4.6 9A8.5 8.5 0 1 1 3.5 13.5"/><path d="M12 8v4.5l3 1.8"/>',
  grip: '<path d="M9 5.5h.01M15 5.5h.01M9 12h.01M15 12h.01M9 18.5h.01M15 18.5h.01" stroke-width="3"/>',
  cut: '<circle cx="6" cy="6" r="3"/><circle cx="6" cy="18" r="3"/><path d="M20 4L8.1 15.9M14.5 14.5L20 20M8.1 8.1L12 12"/>',
  sb: '<rect x="3" y="3" width="7.5" height="7.5" rx="1.5"/><rect x="13.5" y="3" width="7.5" height="7.5" rx="1.5"/><rect x="3" y="13.5" width="7.5" height="7.5" rx="1.5"/><path d="M15 14.2v6.1l5.2-3z"/>',
  tune: '<path d="M4 21v-7M4 10V3M12 21v-9M12 8V3M20 21v-5M20 12V3M1 14h6M9 8h6M17 16h6"/>'
};
const ic = (n, c = '') => `<svg class="ic ${c}" viewBox="0 0 24 24">${I[n] || ''}</svg>`;

// ---------- النصوص ----------
const L = {
  ar: {
    nav: { mixer: 'الميكسر', route: 'التوجيه', mic: 'المايك', fx: 'مغيّر الصوت', smp: 'السامبلر', sb: 'الساوند بورد', light: 'الإضاءة', settings: 'النظام', deck: 'ستريم ديك' },
    sub_set: 'الإعدادات', sub_light: 'الإضاءة', bx_faders: 'الفيدرات', bx_channel: 'الفيدر', bx_input: 'الصوت', bx_mute: 'الكتم', bx_option: 'وش ينكتم', bx_mixer: 'الميكسر', bx_apps: 'البرامج', app_fail: 'ويندوز ما قبل النقل، جرب مرة ثانية', app_own: 'ما انتقل. خل مخرج الصوت Default من إعدادات البرنامج نفسه، أو سكره وشغله من جديد', mute_now: 'اكتم الحين',
    hint: { smp: 'اختار الزر ووظيفته، وحط عليه صوت أو أكثر. تقدر تسحب الملفات للصفحة', sb: 'حط صوت في أي خانة وشغّله بزره من أي مكان، حتى وانت داخل لعبة', mixer: 'غيّر أي صوت بـ + و − أو الفيدر أو عجلة الماوس، واسحب أي برنامج لقناة ثانية', route: 'اضغط أي مربع عشان توديه للمخرج أو تشيله', mic: 'الصوت يمشي من اليمين: الكسب ثم البوابة ثم الكومبريسر', fx: 'اختار صوت، واضغط اسمع صوتك عشان تسمع التغيير بنفسك', light: 'اضغط على أي جزء في صورة الجهاز فوق عشان تعدل لونه', settings: 'كل التغييرات تنحفظ تلقائي', deck: 'اضغط أي زر واختار وش يفتح' },
    ch: ['المايك', 'لاين إن', 'الكونسول', 'النظام', 'اللعبة', 'الشات', 'السامبل', 'الموسيقى', 'السماعات', 'مراقبة المايك', 'لاين أوت'],
    outs: ['السماعات', 'الستريم', 'شات مايك', 'السامبلر', 'لاين أوت', 'الستريم 2'],
    inputs: 'المداخل', outputs: 'المخارج', faders_row: 'الفيدرات في الجهاز', to_fader: 'على فيدر', on_fader: 'فيدر',
    quick: 'تحكم سريع', hp_vol: 'صوت السماعات', keys_any: 'من أي مكان', prof_tab: 'بروفايلات GoXLR', qmt: 'اسمع صوتك', qmon: 'اسمع الستريم',
    hide_dev: 'اخفي الجهاز', show_dev: 'اظهر الجهاز', lang_ar: 'عربي', lang_en: 'English', dark: 'داكن', lightm: 'فاتح',
    fader: 'فيدر', mute: 'كتم', muted: 'مكتوم', muted_all: 'الكل',
    mfn: ['كتم كامل', 'كتم عن الستريم', 'كتم عن الشات', 'كتم عن السماعات', 'كتم عن اللاين أوت', 'كتم عن الستريم 2', 'كتم عن الستريمين'],
    deck_n: 'أزرار المكسر الستة تفتح لك البرامج والمواقع، وتتحكم في دسكورد و OBS بضغطة. الزر اللي عليه شي ما يكتم، والفاضي يكتم عادي. السلايدات تبقى مثل ما هي',
    dk_t: ['برامج', 'دسكورد', 'OBS'], dk_find2: 'ابحث في OBS', dk_none2: 'ما فيه شي بهذا الاسم', dk_how: 'طريقة الربط',
    dk_dc1: 'مربوط مع دسكورد اينزو. اختار وخلاص', dk_dc2: 'دسكورد مربوط. اختار وخلاص، ما تحتاج تسوي شي في دسكورد', dk_dc3: 'اختار الأمر وبيطلع لك كيف تربطه', dk_dc0: 'اختار الحين وافتح دسكورد. كل شي يشتغل على طول، وما تحتاج تربط شي',
    dk_sh_t: 'وش يفتح الشير؟', dk_sh_g: 'اللعبة', dk_sh_g1: 'يلقط اللعبة الشغالة لحاله', dk_sh_g2: n => 'الشغالة الحين: ' + n, dk_scr: n => 'شاشة ' + n, dk_scr1: 'الأساسية', dk_sh_a: 'البرامج الشغالة الحين', dk_sh_no: 'اختيار الشاشة والبرنامج ما يشتغل مع نسخة دسكورد القديمة. شير اللعبة يشتغل',
    dk_g_t: n => `اربط «${n}» مع دسكورد`, dk_g: ['افتح صفحة <em>Keybinds</em> في إعدادات دسكورد', n => `اضغط <em>Add a Keybind</em> واختار <em>${n}</em>`, 'اضغط <em>Record Keybind</em> وبعدها اضغط زر المكسر نفسه، ثم سكّر الإعدادات'], dk_g_o: 'افتحها لي', dk_g_s: 'ما عندك المكسر الحين؟ أرسله أنا بعد 3 ثواني', dk_g_s2: 'روح لدسكورد…', dk_g_n: 'هذا الأمر دسكورد ما يسويه إلا باختصار. تربطه مرة وحدة بس، وبعدها يشتغل حتى وانت داخل اللعبة.',
    dk_o_ok: 'مربوط مع OBS', dk_o_shut: 'افتح OBS عشان تطلع مشاهدك ومصادرك هنا', dk_o_none: 'ما لقينا OBS في جهازك', dk_o_pass: 'OBS ما قبل كلمة السر. اقفله وافتحه من جديد', dk_o_wait: 'نتصل مع OBS…',
    dk_o_t: 'اربط OBS مرة وحدة', dk_o: ['افتح OBS واضغط <em>Tools</em> فوق، ثم <em>WebSocket Server Settings</em>', 'حط صح على <em>Enable WebSocket server</em>', 'اضغط <em>OK</em>. وبس، حنا نتصل لحالنا'],
    dk_o_m: 'تحكم', dk_o_s: 'المشاهد', dk_o_i: n => 'إظهار وإخفاء: ' + n, dk_o_a: 'كتم الصوت', dk_s: { on: 'شغال', off: 'طافي', need: 'اضغط هنا عشان تربطه', shut: 'OBS مقفل', dshut: 'افتح دسكورد', dnew: 'ما يشتغل مع دسكورد القديم', soon: 'اقفل دسكورد وافتحه مرة وبيشتغل' },
    dk_add: 'اختار', dk_prog: 'برنامج', dk_file: 'ملف', dk_dir: 'مجلد', dk_site: 'موقع', dk_find: 'ابحث عن برنامج', dk_none: 'ما فيه برنامج بهذا الاسم', dk_try: 'جرّب', dk_back: 'رجوع', dk_rm: 'شيل', dk_ok: 'تم',
    dk_site_t: 'وش الموقع اللي يفتحه الزر؟', dk_site_bad: 'اكتب رابط الموقع، مثل youtube.com', dk_gone: 'ما قدرنا نفتحه. اختاره من جديد في صفحة ستريم ديك',
    mfn_h: 'وش يسوي زر الكتم', hold_h: 'ضغطة مطوّلة = كتم كامل لكل شي', mfn_na: 'هذي القناة تنكتم كامل دايم',
    cough: 'كتم المايك', cough_mode: 'طريقة زر الكتم', cough_hold: 'اضغط وامسك', cough_toggle: 'ضغطة تشغيل وطفي', cough_fn: 'وين ينكتم',
    mictest: 'اسمع صوتك', monitor: 'اسمع الستريم', level: 'صوت المايك', assign: 'اختار القناة', pick_fader: 'حطه على أي فيدر',
    hp_mon: 'اللي تسمعه في السماعات', hp_mon_n: 'تقدر تسمع الستريم نفسه عشان تتأكد وش يسمعون', mon: ['مكسة السماعات', 'الستريم', 'شات مايك', '', 'لاين أوت'],
    route_n: 'المربع المضيء يعني الصوت رايح لهذا المخرج', route_x: 'ما ينفع', from: 'من', to: 'إلى',
    rt_title: 'التوجيه', rt_in: 'المداخل', rt_out: 'المخارج', rt_outs: ['السماعات', 'ميكس الستريم', 'شات مايك', 'السامبلر', 'لاين أوت', 'ميكس الستريم 2'],
    solo: 'صوتي بس', solo_n: 'عزل بالذكاء الاصطناعي: يطلع كلامك بس، وصوتك يبقى مثل ما هو. الكيبورد والتصفيق والطرق تنشال', solo_v: 'الشدة', solo_vn: 'زيدها لو ينسمع كيبورد أو ناس حولك، ونقصها لو ينقطع كلامك', solo_me: 'تسمع نفسك بالسماعات بدون تأخير، وتسكت سماعتك إذا سكت',
    dk: 'خفض الأغنية وقت الكلام', dk_n: 'إذا تكلمت أنت أو أحد معك، في أي روم أو برنامج، الأغنية تصير خفيفة مرة وترجع لحالها إذا سكتوا', dk_low: 'واطية الحين', dk_me: 'إذا تكلمت أنا', dk_them: 'إذا تكلم اللي معي', dk_ch: 'الأغنية على',
    kind: 'نوع المايك', kinds: ['دايناميك', 'كوندنسر 48V', 'جاك 3.5'], gain: 'الكسب', gain_n: 'تكلم عادي وخل الشريط يوصل للأصفر بدون الأحمر',
    gate: 'البوابة', gate_n: 'تسكت المايك لما ما تتكلم. الحد لآخره تحت = بدون عزل', thr: 'الحد', atten: 'القوة', attack: 'الفتح', release: 'القفل',
    comp: 'الكومبريسر', comp_n: 'يقرب صوتك العالي والواطي من بعض', ratio: 'النسبة', makeup: 'التعويض',
    eq: 'الإيكولايزر', eq_n: 'اسحب النقاط فوق وتحت، دبل كلك يرجعها للصفر', reset: 'تصفير',
    extra: 'إضافات', extra_n: 'مزيل الصفير وصوت الصفارة والمراقبة', deess: 'الصفير', bleep: 'Bleep', micmon: 'المراقبة', on: 'شغال', off: 'طافي',
    l_faders: 'الفيدرات', l_cough: 'زر الكتم', l_bleep: 'زر Bleep', l_dev: 'الجهاز', all: 'الكل', edit_l: 'تعديل الألوان',
    l_fx: 'المؤثرات', l_voice: 'أزرار الصوت', l_smp: 'السامبلر', l_dials: 'الدواليب', l_scr: 'الشاشات', l_follow: 'خلها مثل ألوان الفيدرات', b_play: 'الزر يشتغل', b_has: 'فيه صوت', pad: 'زر', pad_clear: 'امسح صوت زر', sampler_b: 'مجموعة',
    hw_fx: 'مؤثرات المكسر', hw_fx_n: 'نفس الأزرار والدواليب اللي على جهازك', hw_ren: 'دبل كلك يغيّر الاسم', dials: ['الطبقة', 'الجندر', 'الريفيرب', 'الإيكو'], hwk: ['ميقافون', 'روبوت', 'هاردتيون', 'شغّل المؤثرات'],
    pads: ['فوق يسار', 'فوق يمين', 'تحت يسار', 'تحت يمين'], pads_n: 'A1 فوق يسار، A2 فوق يمين، A3 تحت يسار، A4 تحت يمين. امسك زر فاضي في الجهاز وسجّل عليه على طول.',
    top: 'لون فوق', bottom: 'لون تحت', b_on: 'الزر شغال', b_off: 'الزر طافي', style: 'شكل إضاءة الفيدر', styles: ['لونين', 'تدرج', 'ميتر', 'تدرج وميتر'],
    offs: 'الزر وهو طافي', offs_l: ['خافت', 'اللون الثاني', 'الثاني خافت'], global: 'الإضاءة الداخلية', logo: 'الشعار',
    themes: 'ثيمات جاهزة', anims: 'حركة الإضاءة', anim_m: { 5: 'بدون', 0: 'قوس قزح كلاسيك', 1: 'قوس قزح غامق', 2: 'قوس قزح فاتح', 3: 'بسيط', 4: 'تموج', 10: 'نبض', 11: 'دوران الألوان', 12: 'موجة', 13: 'شرطة', 14: 'نار', 15: 'شفق' },
    speed: 'السرعة', bright: 'ألوان ساطعة في الجهاز', bright_n: 'كل لون يطلع بأقوى إضاءة عشان يبان واضح', pick_hint: 'اضغط على أي جزء في صورة الجهاز وغيّر لونه على طول', an_hw: 'من الجهاز', an_sw: 'من البرنامج',
    m1: 'الشدة', m2: 'النطاق', wf: 'اتجاه الشلال', wfs: ['لتحت', 'لفوق', 'بدون'], noanim: 'حركة الإضاءة تحتاج إصدار أحدث للجهاز',
    look: 'الشكل', skins: 'الثيمات', skins_n: 'شكل البرنامج كامل: الخلفية والألوان والحدود', skin0: 'الأصلي', skdev: 'لوّن الجهاز مثل الثيم', skdev_n: 'يغيّر إضاءة المكسر نفسه لألوان الثيم', skdev_ok: 'تلوّن الجهاز', anim: 'الأنميشن', anim_n: 'حركات ناعمة بكل مكان', accent: 'لون البرنامج', lang: 'اللغة', mode: 'الوضع',
    figs: 'الفيقرات', figs_n: 'شخصية أنمي فوق سن كل صوت، تطلع وتنزل معه', fig_known: 'المعروفة', fig_own: 'من تصميمنا', fig_none: 'بدون',
    run: 'التشغيل', autostart: 'يشتغل مع الويندوز', autostart_n: 'يفتح بالخلفية ويضبط الجهاز أول ما يشتغل الكمبيوتر',
    takeover: 'يسكر أي مكسر ثاني تلقائي', takeover_n: 'لو اشتغل GoXLR App أو GoXLR Utility يسكره عشان ما يتضاربون',
    trayo: 'يبقى عند الساعة', tray_n: 'زر الإغلاق يخفيه بدل ما يقفله', osd: 'شريط على الشاشة', osd_n: 'يطلع لك شريط صغير لما تستخدم الاختصارات',
    step: 'مقدار الزيادة', step_n: 'كم يرفع أو ينزل كل ضغطة على + و − والاختصارات',
    keys: 'الاختصارات', keys_n: 'تشتغل من أي مكان حتى وأنت داخل اللعبة', rec: 'اضغط زر أو زر ماوس', none: 'بدون', badkey: 'مستخدم من برنامج ثاني', need_mod: 'لازم معه Ctrl أو Alt أو Shift',
    up: 'ارفع', dn: 'نزّل', mute_a: 'كتم',
    fx: 'مغيّر الصوت', fx_wait: 'يشغّل...', fx_live_n: 'صوتك يطلع متغير للستريم والشات والسماعات', fx_off_n: 'صوتك الأصلي يطلع عادي، اختار صوت عشان يشتغل', fx_wait_n: 'يجهز قناة Sample في الجهاز',
    discord: 'سيرفرنا في ديسكورد', songs: 'والأغاني بعد', songs_n: 'اللي شغّال في Music و System يتغيّر مع صوتك، لك ولكل اللي توصله لهم من التوجيه', songs_live: 'صوتك والأغاني يطلعون متغيرين مع بعض', songs_busy: 'فيه برامج شغالة على Game و Music و System مع بعض. أول ما توقف وحدة منها تتغير الأغاني لحالها', songs_err: 'الأغاني ما تغيرت للحين، يحاول مرة ثانية لحاله',
    fx_err: { nosample: 'ما لقيت قنوات صوت المكسر في ويندوز. شبك الجهاز من جديد، ولو ما ضبط ثبّت تعريف GoXLR', enable: 'ويندوز ما شغّل قناة Sample. افتح إعدادات الصوت وشغّلها من قائمة التسجيل والتشغيل', stall: 'وقف الصوت فجأة، جرب مرة ثانية', fail: 'ما اشتغل، جرب مرة ثانية' },
    smp: {
      box: 'المجموعة', bank: 'المجموعة', bank_n: 'ثلاث مجموعات، في كل وحدة أربع أصوات: المجموع 12 زر', btn: 'الزر', btn_n: 'الزر اللي تشتغل عليه الحين في جهازك',
      fn: 'الوظيفة', fn_n: 'كيف يشتغل الصوت لما تضغط الزر', ord: 'الترتيب', ord_n: 'ترتيب التشغيل لو على الزر أكثر من صوت',
      fns: [['شغّل التالي', 'اضغط عشان يشتغل، واضغط مرة ثانية عشان يبدأ من أول. ولو على الزر أكثر من صوت، كل ضغطة تشغّل اللي بعده'], ['شغّل ووقّف', 'اضغط عشان يشتغل، واضغط مرة ثانية عشان يوقف ويرجع لبدايته'], ['شغّل ويخفت', 'اضغط عشان يشتغل، واضغط مرة ثانية عشان ينزل صوته شوي شوي لين يختفي'], ['يوقف لما تتركه', 'امسك الزر عشان يشتغل، واتركه عشان يوقف'], ['يخفت لما تتركه', 'امسك الزر عشان يشتغل، واتركه عشان ينزل صوته شوي شوي'], ['يعيد نفسه', 'اضغط عشان يشتغل ويعيد نفسه، واضغط مرة ثانية عشان يوقف']],
      ords: [['بالترتيب', 'أصوات الزر تشتغل ورا بعض بالترتيب'], ['عشوائي', 'أصوات الزر تشتغل عشوائي']],
      smp: 'السامبلر', list: 'الأصوات', list_n: 'الأصوات اللي على الزر المختار', add_n: 'ضيف صوت أو أكثر، أو اسحب الملفات هنا', empty: 'ضيف صوت أو اسحبه هنا', wave: 'الموجة', wave_n: 'رسمة الصوت المختار', del_n: 'شيل الصوت المختار من الزر'
    },
    smp_play: 'شغّل الصوت المختار', wave_n: 'اسحب الطرفين عشان تختار من وين يبدأ الصوت ووين يوقف', sb_more: '# أصوات', sb_more2: 'صوتين',
    mfull: 'ثبّت مستوى ويندوز على 100', mfull_n: 'برامج المكالمات تنزّل مستوى المايك في ويندوز لحالها لما يعلى صوتك. وهو شغال يبقى على 100 دايم',
    bx_pads: 'الأزرار', bx_rec: 'التسجيل', sb_key: 'الزر', sb_sound: 'الصوت', sb_gain: 'علوّه',
    sb_empty: 'فاضي', sb_pick: 'اختار ملف صوت', sb_drop: 'اختار ملف أو اسحبه هنا', sb_add: 'خانة جديدة', sb_del: 'احذف آخر خانة', sb_clear: 'شيل الصوت',
    sb_stopall: 'وقّف الكل', sb_play: 'شغّل', sb_stop: 'وقّف', sb_vol: 'صوت الأزرار', sb_load: 'يجهز...', sb_bad: 'ما قدرت أقرأ هذا الملف', sb_s: 'ث',
    sb_keyset: 'اضغط عشان تغيّر الزر', sb_recn: 'تسجيل', later: 'بعدين',
    sb_mv: 'اسحبه لأي خانة', sb_trim: 'قص الصوت', trim_n: 'اسحب الطرفين عشان تختار من وين يبدأ الصوت ووين يوقف', trim_all: 'الصوت كله', trim_file: 'وين الملف',
    sb_dir: 'مجلد الأصوات', sb_dir_n: 'أصواتك والتسجيلات الجديدة تنحفظ هنا', sb_open: 'افتح', sb_change: 'غيّر', sb_default: 'الأصلي',
    sb_dirok: 'انتقلت الأصوات للمجلد الجديد', sb_dirbad: 'ما قدرت أستخدم هذا المجلد', sb_dirbusy: 'خل التسجيل يخلص أول',
    rec_go: 'سجّل', rec_stop: 'وقّف', rec_save: 'يحفظ...', rec_key: 'زر التسجيل', rec_src: 'وش يسجّل',
    srcs: ['Broadcast', 'Chat'], srcn: ['كل اللي في الجهاز، أنت وغيرك', 'صوتك أنت بس'],
    rec_n: 'بعد ما يخلص اضغط زر الخانة اللي تبي تحطه فيها',
    rec_t: 'اضغط مرة يبدأ ومرة يوقف', bk_go: 'احفظ آخر', bk_on: 'شغّله', bk_off: 'مطفي', bk_key: 'زر آخر الثواني', bk_len: 'آخر كم ثانية', bk_cus: 'كوستم', bk_cn: 'اكتب كم ثانية، من 5 إلى 300',
    bk_n: 'يحفظ آخر اللي صار بضغطة، وكل حفظة فيها بس اللي صار بعد اللي قبلها. وهو شغال يمسك آخر الثواني في الذاكرة بس، وما ينحفظ شي إلا لما تضغط الزر',
    rec_last: 'آخر تسجيل', rec_put: 'حطه على خانة', rec_drop: 'احذفه', rec_fail: 'ما انحفظ التسجيل',
    rec_err: { silent: 'ما انسمع أي صوت في التسجيل', nodev: 'ما لقيت مخرج الصوت في الجهاز', crash: 'صار خطأ، جرب مرة ثانية' },
    ask: 'وين تحط التسجيل؟', ask_n: 'اضغط زر الخانة من الكيبورد أو اختارها هنا. Esc يخليه لبعدين',
    sb_err: { nosample: 'قناة Sample طافية في الجهاز', empty: 'هذي الخانة فاضية' },
    voices: 'الأصوات', fx_out: 'الصوت الطالع',
    pv: { natural: 'طبيعي', deep: 'ضخم', monster: 'وحش', soft: 'ناعم', child: 'طفل', chip: 'سنجاب', robot: 'روبوت', radio: 'راديو', mega: 'ميقافون', silver: 'الصدى الفضي', cave: 'كهف', ghost: 'شبح', alien: 'فضائي', custom: 'مخصص' },
    pvn: { natural: 'صوتك نفسه', deep: 'أعمق وأثقل', monster: 'غليظ ومرعب', soft: 'أخف وأنعم', child: 'صغير', chip: 'حاد وسريع', robot: 'آلي معدني', radio: 'لاسلكي', mega: 'مكبر صوت', silver: 'كهف مسكون', cave: 'صدى ومكان', ghost: 'بعيد وبارد', alien: 'من الفضاء', custom: 'إعداداتك' },
    f_pitch: 'الطبقة', f_form: 'الحنجرة', f_robot: 'روبوت', f_mega: 'ميقافون', f_grit: 'خشونة', f_echo: 'صدى', f_time: 'الوقت', f_rev: 'المكان', f_silver: 'الفضي', f_gain: 'المستوى',
    g_pitch: 'الطبقة والحنجرة', g_pitch_n: 'تحت = أضخم، فوق = أصغر. دبل كلك يرجع للصفر', g_color: 'لون الصوت', g_color_n: 'روبوت، مكبر صوت، وخشونة', g_space: 'صدى ومكان', g_space_n: 'الصدى يكرر كلامك، والمكان يخليك في كهف أو قاعة', g_out: 'المستوى', g_out_n: 'لو طلع أعلى أو أوطى من العادي',
    quality: 'الجودة', q_fast: 'أسرع', q_hq: 'أنقى', q_n: 'أنقى = صوت أصفى، وأسرع = تأخير أقل',
    fx_reset: 'رجّع صوتي طبيعي', fx_reset_done: 'رجع صوتك طبيعي', sz_n: 'حرّك الشريط عشان تضخّم صوتك أو تصغّره', sz_deep: 'أضخم', sz_high: 'أصغر', sz_nat: 'طبيعي',
    sv_n: 'حرّك الشريط عشان تخفف الصدى أو تقويه', sv_low: 'أخف', sv_high: 'أقوى',
    adv: 'تعديل متقدم', adv_n: 'الطبقة والحنجرة والروبوت والصدى وغيرها',
    mpt: 'بروفايلات المايك', mp_none: 'ما فيه بروفايلات للحين', mp_save: 'احفظ التغييرات في البروفايل الشغال', mp_new: 'بروفايل جديد', mp_copy: 'انسخ البروفايل الشغال', mp_del: 'احذف البروفايل الشغال', mp_ren: 'غيّر الاسم', mp_rm: 'احذف', mp_ph: 'اسم البروفايل',
    mp_from: 'يبدأ من', mp_now: 'ضبطي الحالي', mp_def: 'الضبط الأساسي', mp_add: 'أضف', mp_ok: 'احفظ', mp_x: 'إلغاء', mp_drop: 'بدون حفظ', mp_back: 'رجّعه',
    mp_d1: 'فيه تغييرات ما انحفظت', mp_d1n: 'غيّرت ضبط المايك في «%». تحفظها قبل ما تبدّل؟', mp_d0n: 'ضبط مايكك الحالي مو محفوظ في بروفايل. تحفظه قبل ما تبدّل؟', mp_d2: 'ترجّع المحفوظ؟', mp_d2n: 'يرجع المايك مثل آخر مرة حفظت فيها «%».',
    mp_rmt: 'تحذف البروفايل؟', mp_rmn: '«%» ينتقل لسلة المحذوفات. ضبط مايكك الحالي ما يتغير.',
    mp_saved: 'انحفظ البروفايل', mp_bad: 'الملف هذا مو بروفايل مايك', mp_err: 'ما قدرنا نوصل لملف البروفايل', mp_name: 'الاسم ما ينفع. لا تستخدم \\ / : * ? " < > |', mp_dup: 'فيه بروفايل بنفس الاسم',
    imp: 'من GoXLR App', imp_n: 'خذ إعداداتك من البرنامج الرسمي', prof: 'البروفايل', micprof: 'بروفايل المايك', do_imp: 'استورد', imported: 'تم الاستيراد وانطبق على الجهاز', tuned: 'انضبط كل شي على نوع مايكك',
    no_files: 'ما فيه ملفات',
    reset_off: 'رجّع إعدادات GoXLR App', sure: 'اضغط مرة ثانية للتأكيد', done: 'تم',
    device: 'الجهاز', model: 'الموديل', serial: 'الرقم التسلسلي', fw: 'إصدار الجهاز', drv: 'التعريف', made: 'تاريخ الصنع',
    reconnect: 'أعد الاتصال', reapply: 'أعد إرسال الإعدادات', datadir: 'مجلد الإعدادات', sound: 'إعدادات الصوت', quit: 'سكّر InizioXlr', ver: 'الإصدار',
    st: { search: 'يدور على الجهاز', official: 'فيه مكسر ثاني شغال', closing: 'يسكر المكسر الثاني', driver: 'تعريف GoXLR مو موجود', nodevice: 'الجهاز مو موصول', error: 'تعذر الاتصال', lost: 'انقطع الاتصال', ok: 'متصل' },
    close_off: 'سكّره', retry: 'حاول مرة ثانية',
    note_t: 'عندك اقتراح؟', note_1: 'أي أحد عنده اقتراح يكتبه لي بالخاص على طول في الدسكورد، حسابي:', note_2: 'لا ترسل طلب صداقة، لأن الأصدقاء عندي 200 شخص.', note_ok: 'تمام',
    upd_b: 'تحديث', upd_t: 'فيه تحديث جديد', upd_n: 'ينزل ويفتح لحاله في ثواني، وإعداداتك تبقى مثل ما هي.', upd_go: 'حدّث الحين', upd_dl: 'ينزّل التحديث', upd_re: 'يفتح النسخة الجديدة', upd_ok: 'تحدّث البرنامج، استمتع بالجديد', upd_none: 'عندك آخر نسخة', upd_chk: 'شيك على تحديث', upd_net: 'ما نزل التحديث. تأكد من النت وجرّب مرة ثانية.', upd_write: 'ما قدرنا نبدّل ملف البرنامج. سكّره وثبّته من جديد من صفحته.',
    bn: {
      official: ['فيه مكسر ثاني ماسك الجهاز', 'سكّره عشان InizioXlr يتحكم بالجهاز'],
      closing: ['يسكر المكسر الثاني', 'لحظة ويتصل بالجهاز'],
      driver: ['تعريف GoXLR مو مثبت', 'التعريف يجي مع GoXLR App من موقع TC-Helicon'],
      nodevice: ['وصّل GoXLR بالكمبيوتر', 'أول ما توصله يتصل تلقائي'],
      error: ['تعذر الاتصال بالجهاز', 'جرب تفصله وتوصله مرة ثانية'],
      lost: ['انقطع الاتصال بالجهاز', 'يحاول يرجع يتصل تلقائي'],
      search: ['يدور على الجهاز', 'لحظة']
    }
  },
  en: {
    nav: { mixer: 'Mixer', route: 'Routing', mic: 'Mic', fx: 'Voice Changer', smp: 'Sampler', sb: 'Soundboard', light: 'Lighting', settings: 'System', deck: 'Stream Deck' },
    chs: ['Mic', 'Line In', 'Console', 'System', 'Game', 'Chat', 'Sample', 'Music', 'Phones', 'Mic Mon', 'Line Out'],
    sub_set: 'Settings', sub_light: 'Lighting', bx_faders: 'Faders', bx_channel: 'Channel', bx_input: 'Input', bx_mute: 'Mute', bx_option: 'Option', bx_mixer: 'Mixer', bx_apps: 'Apps', app_fail: 'Windows did not accept the move, try again', app_own: 'It did not move. Set its sound output to Default in its own settings, or restart it', mute_now: 'Mute now',
    hint: { smp: 'Pick a button and how it plays, and put one or more samples on it. You can drop files on the page', sb: 'Put a sound in any slot and play it with its key from anywhere, even inside a game', mixer: 'Change any sound with + and −, the fader or the wheel, and drag an app to another channel', route: 'Click a square to send a source to that output or take it off', mic: 'Sound flows left to right: gain, gate, then compressor', fx: 'Pick a voice, then press Hear yourself to hear the change', light: 'Click any part of the device picture above to change its colour', settings: 'Everything saves on its own', deck: 'Click a button and choose what it opens' },
    ch: ['Mic', 'Line In', 'Console', 'System', 'Game', 'Chat', 'Samples', 'Music', 'Headphones', 'Mic Monitor', 'Line Out'],
    outs: ['Headphones', 'Stream', 'Chat Mic', 'Sampler', 'Line Out', 'Stream 2'],
    inputs: 'Inputs', outputs: 'Outputs', faders_row: 'Device faders', to_fader: 'To fader', on_fader: 'Fader',
    quick: 'Quick control', hp_vol: 'Headphones', keys_any: 'From anywhere', prof_tab: 'GoXLR profiles', qmt: 'Hear me', qmon: 'Hear stream',
    hide_dev: 'Hide device', show_dev: 'Show device', lang_ar: 'عربي', lang_en: 'English', dark: 'Dark', lightm: 'Light',
    fader: 'Fader', mute: 'Mute', muted: 'Muted', muted_all: 'All',
    mfn: ['Mute all', 'Mute to stream', 'Mute to chat', 'Mute to headphones', 'Mute to line out', 'Mute to stream 2', 'Mute to both streams'],
    deck_n: 'The six buttons on the mixer open your apps and sites, and control Discord and OBS with one press. A button with something on it does not mute, an empty one mutes as usual. The sliders stay as they are',
    dk_t: ['Apps', 'Discord', 'OBS'], dk_find2: 'Find in OBS', dk_none2: 'Nothing with that name', dk_how: 'How to connect',
    dk_dc1: 'Connected to Inizio Discord. Just choose', dk_dc2: 'Discord is connected. Just choose, there is nothing to set up in Discord', dk_dc3: 'Choose what you want and you will see how to connect it', dk_dc0: 'Choose now and open Discord. Everything works right away, there is nothing to connect',
    dk_sh_t: 'What should it share?', dk_sh_g: 'The game', dk_sh_g1: 'Finds the running game by itself', dk_sh_g2: n => 'Running now: ' + n, dk_scr: n => 'Screen ' + n, dk_scr1: 'Main', dk_sh_a: 'Apps running now', dk_sh_no: 'The old Discord version can\'t be told which screen or app to share. Sharing the game works',
    dk_g_t: n => `Connect “${n}” to Discord`, dk_g: ['Open <em>Keybinds</em> in the Discord settings', n => `Press <em>Add a Keybind</em> and choose <em>${n}</em>`, 'Press <em>Record Keybind</em>, then press the same mixer button, and close the settings'], dk_g_o: 'Open it for me', dk_g_s: 'Mixer not at hand? Send it after 3 seconds', dk_g_s2: 'Go to Discord…', dk_g_n: 'Discord only does this one with a keybind. You connect it once, and after that it works even inside a game.',
    dk_o_ok: 'Connected to OBS', dk_o_shut: 'Open OBS to see your scenes and sources here', dk_o_none: 'OBS was not found on this PC', dk_o_pass: 'OBS refused the password. Close and open it again', dk_o_wait: 'Connecting to OBS…',
    dk_o_t: 'Connect OBS once', dk_o: ['Open OBS and press <em>Tools</em> at the top, then <em>WebSocket Server Settings</em>', 'Tick <em>Enable WebSocket server</em>', 'Press <em>OK</em>. That is all, we connect by ourselves'],
    dk_o_m: 'Control', dk_o_s: 'Scenes', dk_o_i: n => 'Show and hide: ' + n, dk_o_a: 'Mute sound', dk_s: { on: 'On', off: 'Off', need: 'Press here to connect it', shut: 'OBS is closed', dshut: 'Open Discord', dnew: 'Not with the old Discord', soon: 'Close Discord and open it once' },
    dk_add: 'Choose', dk_prog: 'App', dk_file: 'File', dk_dir: 'Folder', dk_site: 'Website', dk_find: 'Find an app', dk_none: 'No app with that name', dk_try: 'Try', dk_back: 'Back', dk_rm: 'Remove', dk_ok: 'Done',
    dk_site_t: 'Which site should this button open?', dk_site_bad: 'Type the site, like youtube.com', dk_gone: 'Could not open it. Choose it again on the Stream Deck page',
    mfn_h: 'What the mute button does', hold_h: 'Hold = mute everything', mfn_na: 'This channel always mutes fully',
    cough: 'Mute mic', cough_mode: 'Button behaviour', cough_hold: 'Hold to mute', cough_toggle: 'Press to toggle', cough_fn: 'Mute where',
    mictest: 'Hear yourself', monitor: 'Hear the stream', level: 'Mic level', assign: 'Pick a channel', pick_fader: 'Put it on a fader',
    hp_mon: 'What you hear in headphones', hp_mon_n: 'Listen to the stream mix itself to check what viewers hear', mon: ['Headphone mix', 'Stream', 'Chat Mic', '', 'Line Out'],
    route_n: 'A lit square means the sound goes to that output', route_x: 'Not possible', from: 'From', to: 'To',
    rt_title: 'Routing', rt_in: 'Inputs', rt_out: 'Outputs', rt_outs: ['Headphones', 'Broadcast Stream Mix', 'Chat Mic', 'Sampler', 'Line Out', 'Stream Mix 2'],
    solo: 'Only my voice', solo_n: 'AI noise isolation: only your words go out, and your voice stays as it is. Keys, claps and knocks are taken out', solo_v: 'Strength', solo_vn: 'Raise it if keys or people around you are heard, lower it if your words get cut', solo_me: 'You hear yourself in the headphones with no delay, and only while you talk',
    dk: 'Lower the song while talking', dk_n: 'When you or anyone with you talks, in any room or app, the song goes very low and comes back by itself when it is quiet', dk_low: 'Lowered now', dk_me: 'When I talk', dk_them: 'When others talk', dk_ch: 'Song plays on',
    kind: 'Mic type', kinds: ['Dynamic', 'Condenser 48V', 'Jack 3.5'], gain: 'Gain', gain_n: 'Talk normally and reach yellow without red',
    gate: 'Gate', gate_n: 'Silences the mic when you are quiet. Thresh all the way down = no isolation', thr: 'Thresh', atten: 'Amount', attack: 'Attack', release: 'Release',
    comp: 'Compressor', comp_n: 'Brings loud and quiet parts closer', ratio: 'Ratio', makeup: 'Make-up',
    eq: 'Equalizer', eq_n: 'Drag the points up and down, double click resets one', reset: 'Reset',
    extra: 'Extras', extra_n: 'De-esser, bleep and monitoring', deess: 'De-esser', bleep: 'Bleep', micmon: 'Monitor', on: 'On', off: 'Off',
    l_faders: 'Faders', l_cough: 'Mute button', l_bleep: 'Bleep button', l_dev: 'Device', all: 'All', edit_l: 'Edit colours',
    top: 'Top colour', bottom: 'Bottom colour', b_on: 'Button on', b_off: 'Button off', style: 'Fader light style', styles: ['Two colour', 'Gradient', 'Meter', 'Gradient meter'],
    l_fx: 'Effects', l_voice: 'Voice buttons', l_smp: 'Sampler', l_dials: 'Dials', l_scr: 'Screens', l_follow: 'Match the fader colours', b_play: 'Playing', b_has: 'Has a sound', pad: 'Pad', pad_clear: 'Clear a pad', sampler_b: 'Bank',
    hw_fx: 'Device effects', hw_fx_n: 'The same buttons and dials as on your GoXLR', hw_ren: 'Double-click to rename', dials: ['Pitch', 'Gender', 'Reverb', 'Echo'], hwk: ['Megaphone', 'Robot', 'Hardtune', 'Effects on'],
    pads: ['Top left', 'Top right', 'Bottom left', 'Bottom right'], pads_n: 'A1 is top left, A2 top right, A3 bottom left, A4 bottom right. Hold an empty pad on the device to record onto it.',
    offs: 'Button when off', offs_l: ['Dimmed', 'Second colour', 'Second dimmed'], global: 'Inner light', logo: 'Logo',
    themes: 'Ready themes', anims: 'Light animation', anim_m: { 5: 'None', 0: 'Retro rainbow', 1: 'Dark rainbow', 2: 'Bright rainbow', 3: 'Simple', 4: 'Ripple', 10: 'Breathe', 11: 'Colour cycle', 12: 'Wave', 13: 'Police', 14: 'Fire', 15: 'Aurora' },
    speed: 'Speed', bright: 'Bright colours on the device', bright_n: 'Every colour at full brightness so it shows clearly', pick_hint: 'Click any part of the device picture to change its colour', an_hw: 'From the device', an_sw: 'From the app',
    m1: 'Strength', m2: 'Range', wf: 'Waterfall', wfs: ['Down', 'Up', 'Off'], noanim: 'Light animation needs newer device firmware',
    look: 'Look', skins: 'Themes', skins_n: 'The whole app: background, colours and edges', skin0: 'Classic', skdev: 'Match the device', skdev_n: 'Sets the mixer lights to the theme colours', skdev_ok: 'Device colours set', anim: 'Animations', anim_n: 'Smooth motion everywhere', accent: 'App colour', lang: 'Language', mode: 'Mode',
    figs: 'Figures', figs_n: 'An anime character on every slider, moving up and down with it', fig_known: 'Known', fig_own: 'Our own', fig_none: 'None',
    run: 'Startup', autostart: 'Start with Windows', autostart_n: 'Opens in the background and sets up the device at boot',
    takeover: 'Close other mixer apps automatically', takeover_n: 'If GoXLR App or GoXLR Utility starts it gets closed so they do not fight',
    trayo: 'Keep in tray', tray_n: 'The close button hides the window instead of quitting', osd: 'On-screen bar', osd_n: 'A small bar shows up when you use hotkeys',
    step: 'Step size', step_n: 'How much each press of + and − or a hotkey changes',
    keys: 'Hotkeys', keys_n: 'Work from anywhere, even inside a game', rec: 'Press keys or a mouse button', none: 'None', badkey: 'Taken by another app', need_mod: 'Needs Ctrl, Alt or Shift',
    up: 'Raise', dn: 'Lower', mute_a: 'Mute',
    fx: 'Voice changer', fx_wait: 'Starting...', fx_live_n: 'Your changed voice goes to stream, chat and headphones', fx_off_n: 'Your normal voice goes out. Pick a voice to start', fx_wait_n: 'Getting the Sample channel ready',
    discord: 'Our Discord server', songs: 'Songs too', songs_n: 'Whatever plays on Music and System changes with your voice, for you and for everyone you send it to in Routing', songs_live: 'Your changed voice and the songs go out together', songs_busy: 'Programs are playing on Game, Music and System all at once. As soon as one of them stops, the songs change by themselves', songs_err: 'The songs are not changed yet, trying again by itself',
    fx_err: { nosample: 'Windows does not show the GoXLR sound channels. Plug the device in again, and if that does not help install the GoXLR driver', enable: 'Windows did not turn on the Sample channel. Turn it on in the sound settings, under playback and recording', stall: 'The sound stopped, try again', fail: 'Did not start, try again' },
    smp: {
      box: 'Bank', bank: 'Bank', bank_n: 'Three banks of four samples each: 12 in total', btn: 'Button', btn_n: "The button on your device you're working on now",
      fn: 'Function', fn_n: 'How the sample plays when you press the button', ord: 'Play order', ord_n: 'The order a stack of samples plays in',
      fns: [['Play-Next', 'Press to play, press again to start over. In a stack, pressing starts the next sample'], ['Play-Stop', 'Press to play, press again to stop and go back to the beginning'], ['Play-Fade', 'Press to play, press again to fade out slowly'], ['Stop On Release', 'Hold the button to play, release it to stop'], ['Fade On Release', 'Hold the button to play, release it to fade out'], ['Loop', 'Press to play over and over, press again to stop']],
      ords: [['Sequential', 'Plays the stack in order'], ['Random', 'Plays the stack in random order']],
      smp: 'Sampler', list: 'Samples', list_n: 'The samples on the selected button', add_n: 'Add one or more samples, or drag files here', empty: 'Add a sample or drop it here', wave: 'Waveform', wave_n: 'The waveform of the selected sample', del_n: 'Remove the selected sample from the button'
    },
    smp_play: 'Play the selected sample', wave_n: 'Drag the two edges to choose where the sound starts and where it ends', sb_more: '# sounds', sb_more2: '2 sounds',
    mfull: 'Keep the Windows level at 100', mfull_n: 'Call apps lower the mic level in Windows by themselves when you get loud. While this is on it always stays at 100',
    bx_pads: 'Buttons', bx_rec: 'Record', sb_key: 'Key', sb_sound: 'Sound', sb_gain: 'Level',
    sb_empty: 'Empty', sb_pick: 'Choose a sound file', sb_drop: 'Choose a file or drop it here', sb_add: 'New slot', sb_del: 'Remove last slot', sb_clear: 'Remove sound',
    sb_stopall: 'Stop all', sb_play: 'Play', sb_stop: 'Stop', sb_vol: 'Button volume', sb_load: 'Loading...', sb_bad: "Couldn't read this file", sb_s: 's',
    sb_keyset: 'Click to change the key', sb_recn: 'Recording', later: 'Later',
    sb_mv: 'Drag it to any slot', sb_trim: 'Trim sound', trim_n: 'Drag the two edges to choose where the sound starts and where it ends', trim_all: 'Whole sound', trim_file: 'Show file',
    sb_dir: 'Sounds folder', sb_dir_n: 'Your sounds and new recordings are kept here', sb_open: 'Open', sb_change: 'Change', sb_default: 'Default',
    sb_dirok: 'Sounds moved to the new folder', sb_dirbad: "Couldn't use this folder", sb_dirbusy: 'Wait for the recording to finish first',
    rec_go: 'Record', rec_stop: 'Stop', rec_save: 'Saving...', rec_key: 'Record key', rec_src: 'What it records',
    srcs: ['Broadcast', 'Chat'], srcn: ['Everything on the device, you and others', 'Only your voice'],
    rec_n: 'When it is done, press the key of the slot you want',
    rec_t: 'Press once to start and again to stop', bk_go: 'Save last', bk_on: 'Turn on', bk_off: 'Off', bk_key: 'Key for the last seconds', bk_len: 'Seconds', bk_cus: 'Custom', bk_cn: 'Type the seconds, from 5 to 300',
    bk_n: 'Saves what just happened with one press. Each clip holds only what came after the one before. While it is on, the last seconds stay in memory only. Nothing is saved until you press the key',
    rec_last: 'Last recording', rec_put: 'Put it on a slot', rec_drop: 'Delete', rec_fail: 'The recording was not saved',
    rec_err: { silent: 'No sound was recorded', nodev: 'The device output was not found', crash: 'Something went wrong, try again' },
    ask: 'Where should the recording go?', ask_n: 'Press a slot key on the keyboard or pick it here. Esc keeps it for later',
    sb_err: { nosample: 'The Sample channel is off on the device', empty: 'This slot is empty' },
    voices: 'Voices', fx_out: 'Output',
    pv: { natural: 'Natural', deep: 'Deep', monster: 'Monster', soft: 'Soft', child: 'Kid', chip: 'Chipmunk', robot: 'Robot', radio: 'Radio', mega: 'Megaphone', silver: 'Haunted Cavern', cave: 'Cave', ghost: 'Ghost', alien: 'Alien', custom: 'Custom' },
    pvn: { natural: 'Your own voice', deep: 'Lower and heavier', monster: 'Big and scary', soft: 'Lighter', child: 'Small', chip: 'Fast and sharp', robot: 'Metal', radio: 'Walkie-talkie', mega: 'Loudspeaker', silver: 'Silver card echo', cave: 'Echo and space', ghost: 'Far and cold', alien: 'Out of space', custom: 'Your settings' },
    f_pitch: 'Pitch', f_form: 'Throat', f_robot: 'Robot', f_mega: 'Mega', f_grit: 'Grit', f_echo: 'Echo', f_time: 'Time', f_rev: 'Space', f_silver: 'Haunted', f_gain: 'Level',
    g_pitch: 'Pitch and throat', g_pitch_n: 'Down = deeper, up = higher. Double-click resets', g_color: 'Colour', g_color_n: 'Robot, loudspeaker and grit', g_space: 'Echo and space', g_space_n: 'Echo repeats you, space puts you in a cave or hall', g_out: 'Level', g_out_n: 'If it comes out louder or quieter',
    quality: 'Quality', q_fast: 'Faster', q_hq: 'Cleaner', q_n: 'Cleaner = clearer voice, Faster = less delay',
    fx_reset: 'Back to my voice', fx_reset_done: 'Your voice is back to normal', sz_n: 'Move the bar to make your voice deeper or higher', sz_deep: 'Deeper', sz_high: 'Higher', sz_nat: 'Natural',
    sv_n: 'Move the slider to make the echo lighter or stronger', sv_low: 'Lighter', sv_high: 'Stronger',
    adv: 'Advanced', adv_n: 'Pitch, throat, robot, echo and more',
    mpt: 'Mic profiles', mp_none: 'No profiles yet', mp_save: 'Save the changes to the active profile', mp_new: 'New profile', mp_copy: 'Copy the active profile', mp_del: 'Delete the active profile', mp_ren: 'Rename', mp_rm: 'Delete', mp_ph: 'Profile name',
    mp_from: 'Start from', mp_now: 'My current settings', mp_def: 'Default settings', mp_add: 'Add', mp_ok: 'Save', mp_x: 'Cancel', mp_drop: 'Don\'t save', mp_back: 'Bring it back',
    mp_d1: 'Unsaved changes', mp_d1n: 'You changed the mic settings of “%”. Save them before switching?', mp_d0n: 'Your current mic settings are not saved in a profile. Save them before switching?', mp_d2: 'Go back to the saved settings?', mp_d2n: 'The mic goes back to how “%” was last saved.',
    mp_rmt: 'Delete the profile?', mp_rmn: '“%” goes to the Recycle Bin. Your current mic settings stay.',
    mp_saved: 'Profile saved', mp_bad: 'This file is not a mic profile', mp_err: 'Couldn\'t reach the profile file', mp_name: 'That name can\'t be used. Leave out \\ / : * ? " < > |', mp_dup: 'There is a profile with this name',
    imp: 'From GoXLR App', imp_n: 'Bring your settings over from the official app', prof: 'Profile', micprof: 'Mic profile', do_imp: 'Import', imported: 'Imported and applied to the device', tuned: 'Everything is set for your mic type',
    no_files: 'No files',
    reset_off: 'Reload GoXLR App settings', sure: 'Click again to confirm', done: 'Done',
    device: 'Device', model: 'Model', serial: 'Serial', fw: 'Firmware', drv: 'Driver', made: 'Made',
    reconnect: 'Reconnect', reapply: 'Resend settings', datadir: 'Settings folder', sound: 'Sound settings', quit: 'Quit InizioXlr', ver: 'Version',
    st: { search: 'Looking for the device', official: 'Another mixer app is running', closing: 'Closing the other mixer app', driver: 'GoXLR driver missing', nodevice: 'Device not plugged in', error: 'Could not connect', lost: 'Connection lost', ok: 'Connected' },
    close_off: 'Close it', retry: 'Try again',
    note_t: 'Got a suggestion?', note_1: 'Anyone with a suggestion, send it to me in a DM on Discord right away. My account:', note_2: "Please don't send a friend request, I already have 200 friends.", note_ok: 'OK',
    upd_b: 'Update', upd_t: 'A new update is here', upd_n: 'It downloads and opens by itself in seconds, and your settings stay as they are.', upd_go: 'Update now', upd_dl: 'Downloading the update', upd_re: 'Opening the new version', upd_ok: 'Updated, enjoy what is new', upd_none: 'You have the newest version', upd_chk: 'Check for updates', upd_net: 'The update did not download. Check your connection and try again.', upd_write: 'The app file could not be replaced. Quit the app and install it again from its page.',
    bn: {
      official: ['Another mixer app holds the device', 'Close it so InizioXlr can take control'],
      closing: ['Closing the other mixer app', 'Connecting in a moment'],
      driver: ['GoXLR driver is not installed', 'The driver comes with GoXLR App from TC-Helicon'],
      nodevice: ['Plug in your GoXLR', 'It connects on its own'],
      error: ['Could not connect to the device', 'Try unplugging it and plugging it back in'],
      lost: ['Lost the device', 'Reconnecting on its own'],
      search: ['Looking for the device', 'One moment']
    }
  }
};
const T = () => L[C.lang] || L.ar;
const t = k => T()[k] ?? L.ar[k] ?? k;

// ---------- الثوابت ----------
const CH = ['mic', 'linein', 'console', 'system', 'game', 'chat', 'sample', 'music', 'headphones', 'micmon', 'lineout'];
const CHI = ['mic', 'plug', 'console', 'monitor', 'game', 'chat', 'pads', 'music', 'hp', 'ear', 'speaker'];
const IN_CH = [0, 5, 7, 4, 2, 1, 3, 6];
const OUT_CH = [8, 9, 10];
const OUTI = ['hp', 'stream', 'chatmic', 'sampler', 'speaker', 'stream'];
const NO_ROUTE = { '1,2': 1, '7,3': 1 };
const GT = [...Array(20)].map((_, i) => 10 + i * 10).concat([...Array(16)].map((_, i) => 250 + i * 50), [...Array(10)].map((_, i) => 1100 + i * 100));
const CATT = [0, 2, 3, 4, 5, 6, 7, 8, 9, 10, 12, 14, 16, 18, 20, 23, 26, 30, 35, 40];
const CREL = [0, 15, 25, 35, 45, 55, 65, 75, 85, 100, 115, 140, 170, 230, 340, 680, 1000, 1500, 2000, 3000];
const RATIO = [1, 1.1, 1.2, 1.4, 1.6, 1.8, 2, 2.5, 3.2, 4, 5.6, 8, 16, 32, 64];
const DEF_ACC = '#59b1b6';
const ACCENTS = [DEF_ACC, '#34d3c4', '#14c8ff', '#5b6cff', '#a855f7', '#ff4fd8', '#ff2e4d', '#ff6a1a', '#ffc21a', '#2fd27c'];
const THEMES = [
  ['GoXLR', 'GoXLR', '34d3c4', '0a6b66', '34d3c4', '0a6b66', '34d3c4'],
  ['Inizio', 'Inizio', 'ff2e4d', 'ff6ad5', 'ff2e4d', 'ff6ad5', 'ff2e4d'],
  ['سايبر', 'Cyber', '00e5ff', '7a00ff', '00e5ff', '7a00ff', '00e5ff'],
  ['غروب', 'Sunset', 'ffb800', 'ff0055', 'ff5a00', 'ffb800', 'ff3c00'],
  ['زمرد', 'Emerald', '00ff9c', '0077ff', '00ff9c', '0077ff', '00ff9c'],
  ['ثلج', 'Ice', 'ffffff', '5ab4ff', 'ffffff', '5ab4ff', 'ffffff'],
  ['ذهب', 'Gold', 'ffd000', 'ff6a00', 'ffd000', 'ff6a00', 'ffd000'],
  ['بنفسج', 'Violet', 'd86bff', '3b0bff', 'd86bff', '3b0bff', 'b44bff'],
  ['دم', 'Blood', 'ff0000', '3a0000', 'ff0000', '550000', 'ff0000'],
  ['محيط', 'Ocean', '00c8ff', '0033ff', '00c8ff', '0033ff', '00a0ff'],
  ['نيون', 'Neon', 'ff00e5', '00fff0', 'ff00e5', '00fff0', 'ff00e5'],
  ['فراولة', 'Strawberry', 'ff1744', 'ff80ab', 'ff1744', 'ff80ab', 'ff1744'],
  ['ليمون', 'Lime', 'c6ff00', '00ff40', 'c6ff00', '00ff40', '9dff00'],
  ['منتصف الليل', 'Midnight', '3d5afe', '7c00ff', '3d5afe', '7c00ff', '304ffe'],
  ['قطبي', 'Polar', 'e0f7ff', '00b0ff', 'e0f7ff', '00b0ff', 'ffffff'],
  ['حلاوة', 'Candy', 'ff6ec7', '7df9ff', 'ff6ec7', '7df9ff', 'ff6ec7'],
  ['برتقال', 'Orange', 'ff8c00', 'ff3d00', 'ff8c00', 'ff3d00', 'ff6d00'],
  ['حمم', 'Lava', 'ff3d00', 'ffea00', 'ff3d00', 'ffea00', 'ff1744'],
  ['سام', 'Toxic', '76ff03', 'aa00ff', '76ff03', 'aa00ff', '76ff03'],
  ['ملكي', 'Royal', 'ffd700', '6a00ff', 'ffd700', '6a00ff', 'ffd700'],
  ['كرز', 'Cherry', 'ff0050', 'ff4da6', 'ff0050', 'ff4da6', 'ff0050'],
  ['ساكورا', 'Sakura', 'ffb7d5', 'ff4fa0', 'ffb7d5', 'ff4fa0', 'ff8fc4'],
  ['فيروزي', 'Teal', '00ffd5', '008cff', '00ffd5', '008cff', '00ffd5'],
  ['رعد', 'Thunder', 'fff200', '4d4dff', 'fff200', '4d4dff', 'fff200'],
  ['أبيض', 'Pure white', 'ffffff', 'ffffff', 'ffffff', 'ffffff', 'ffffff'],
  ['ثمانينات', 'Vaporwave', 'ff71ce', '01cdfe', 'ff71ce', '01cdfe', 'b967ff'],
  ['غابة', 'Forest', '00e676', 'ffd600', '00e676', 'ffd600', '00e676'],
  ['ماتركس', 'Matrix', '00ff41', '008f11', '00ff41', '008f11', '00ff41'],
  ['مجرة', 'Galaxy', 'b400ff', '00d4ff', 'b400ff', '00d4ff', '7a00ff']
];
const pct = v => Math.round(v / 2.55);
const msf = v => v >= 1000 ? (v / 1000).toFixed(v % 1000 ? 1 : 0) + ' s' : v + ' ms';
const isRtl = () => C.lang !== 'en';

// ---------- الحالة ----------
let C = { theme: 'dark', anim: true, lang: 'ar', accent: DEF_ACC, skin: '', skin_acc: '', step: 5, hotkeys: {}, autostart: true, takeover: true, tray: true, osd: true };
let S = null, D = { conn: false, msg: 'search' }, P = { profiles: [], mics: [], last: '', last_mic: '' }, VER = '1.0.0', BAD = [];
// إذا انفتحت من جنب الساعة ترجع لآخر صفحة
let page = (/[#&]at=(\w+)/.exec(location.hash) || [])[1] || 'mixer', binds = [], lvs = [], skey = '', LVL = -72, FXL = -72, booted = false, LT = 'f0';
let profSel = '';

function bind(f) { binds.push(f); }
// حركات البرنامج: نحرك صورة الجهاز مع الجهاز
setInterval(() => { if (C.anim && S && S.anim && S.anim.mode >= 10) { const sv = $('.dv svg'); if (sv && sv._draw) sv._draw(); } }, 50);
const cap = (x, e) => { try { x.setPointerCapture(e.pointerId); } catch (_) { } };
function sync() { if (!S) return; for (const f of binds) try { f(); } catch (e) { console.error(e); } }
let sq = 0;
const syncSoon = () => { if (!sq) sq = requestAnimationFrame(() => { sq = 0; sync(); }); };

// إرسال مجمّع للسحب المستمر
const pend = new Map(); let ptm = 0;
function later(key, m) { pend.set(key, m); if (!ptm) ptm = setTimeout(() => { ptm = 0; for (const v of pend.values()) post(v); pend.clear(); }, 28); }

// تغيير الصوت من أي مكان في الواجهة
const stepV = () => Math.max(1, Math.round((C.step || 5) * 2.55));
function setVol(ch, v) {
  v = clamp(Math.round(v), 0, 255);
  if (S.vol[ch] === v) return;
  S.vol[ch] = v;
  later('v' + ch, { t: 'vol', ch, v });
  syncSoon();
}
// ضغطة ومسك = يكرر
function rep(b, f) {
  let t1 = 0, t2 = 0;
  const stop = () => { clearTimeout(t1); clearInterval(t2); b.classList.remove('act'); };
  b.onpointerdown = e => { if (e.button) return; cap(b, e); f(); b.classList.add('act'); t1 = setTimeout(() => { t2 = setInterval(f, 65); }, 380); };
  b.onpointerup = b.onpointercancel = b.onlostpointercapture = stop;
}

// ---------- الألوان ----------
const hx = h => { h = (h || '000000').replace('#', ''); return [parseInt(h.slice(0, 2), 16) || 0, parseInt(h.slice(2, 4), 16) || 0, parseInt(h.slice(4, 6), 16) || 0]; };
const toHex = (r, g, b) => [r, g, b].map(x => clamp(Math.round(x), 0, 255).toString(16).padStart(2, '0')).join('');
const mix = (a, b, k) => { const x = hx(a), y = hx(b); return toHex(x[0] + (y[0] - x[0]) * k, x[1] + (y[1] - x[1]) * k, x[2] + (y[2] - x[2]) * k); };
function hsv2hex(h, s, v) { const f = n => { const k = (n + h / 60) % 6; return v - v * s * Math.max(0, Math.min(k, 4 - k, 1)); }; return toHex(f(5) * 255, f(3) * 255, f(1) * 255); }
const scaleHex = (c, k) => { const x = hx(c); return toHex(x[0] * k, x[1] * k, x[2] * k); };
const boostHex = c => { const x = hx(c), m = Math.max(...x); return m ? toHex(x[0] / m * 255, x[1] / m * 255, x[2] / m * 255) : '000000'; };
const SOFT0 = performance.now();
// الألوان اللي تطلع في الجهاز الحين: ساطعة + إطار الحركة (نفس حساب البرنامج)
// ---------- المكسر الكبير: كل شي زايد عن الميني ----------
// الأزرار: المؤثرات 0..5، ميقافون، روبوت، هاردتيون، FX، بنك A B C، أزرار السامبلر الأربعة، مسح
const XG = [[0, 6], [6, 10], [10, 18]], XNAME = ['1', '2', '3', '4', '5', '6', 'Megaphone', 'Robot', 'Hardtune', 'FX', 'A', 'B', 'C', '', '', '', '', 'Clear'];
const DNAME = ['Pitch', 'Gender', 'Reverb', 'Echo'];
const exF = i => i < 6 ? i % 4 : i < 10 ? i - 6 : i < 13 ? i - 10 : i < 17 ? i - 13 : 3;
const litC = (...c) => c.find(x => x && x !== '000000') || 'ffffff';
const hwP = () => S.full.fx[S.full.cur];
const padSlot = p => S.full.bank * 4 + p;
// حالة الزر بنفس أرقام الجهاز: 0 الثاني، 1 الأول، 2 الأول خافت، 3 يرمش، 4 الثاني خافت
function exState(i) {
  const u = S.full, p = hwP(), offs = u.ex[i].offs;
  if (i >= 13 && i < 17) {
    const s = padSlot(i - 13), has = !!(S.sb.slots[s] || {}).file;
    return S.rec_pad === s || (S.clr && has) ? 3 : (S.sb_play || []).includes(s) ? 1 : has ? 0 : 2;
  }
  if (i === 17 && S.clr) return 3;
  const on = i < 6 ? u.cur === i : i === 6 ? p.mega : i === 7 ? p.robot : i === 8 ? p.hard : i === 9 ? u.fx_on : i < 13 ? u.bank === i - 10 : false;
  return on ? 1 : offs === 1 ? 0 : offs === 2 ? 4 : 2;
}
// ألوانه: اللي اختاره الشخص، أو لون الفيدر اللي يتبعه
function fullLight(L) {
  const b = S.bright !== false ? boostHex : x => x, u = S.full, k = L.k ?? 1;
  const own = c => L.force || !c ? '' : k < 1 ? scaleHex(b(c), k) : b(c), pick = (...c) => L.force ? c[0] : litC(...c);
  L.x = u.ex.map((e, i) => {
    const f = L.f[exF(i)], on = own(e.on) || pick(f.on, f.top, f.bottom, L.global);
    let off = own(e.off) || f.off;
    if (i >= 13 && i < 17 && off === '000000' && !L.force) off = on;
    return [on, off];
  });
  L.d = L.f.map((f, d) => { const m = pick(f.top, f.bottom, L.global), c = u.dial[d]; return [own(c[0]) || (d >= 2 ? '000000' : pick(f.bottom, f.top, L.global)), own(c[1]) || m]; });
  L.s = L.f.map((f, i) => own(u.scr[i]) || pick(f.top, f.bottom, L.global));
}
const fullFollow = () => { if (S.full) { S.full.ex.forEach(b => { b.on = b.off = ''; }); S.full.dial = S.full.dial.map(() => ['', '', '']); S.full.scr = ['', '', '', '']; } };
// الدواليب: القيمة اللي تظهر، وأقصاها
const dialMax = i => i === 0 ? (hwP().hard ? (hwP().pwide ? 2 : 1) : hwP().pwide ? 24 : 12) : 24;
const dialGet = i => i === 0 && hwP().hard ? Math.round(hwP().knob[0] / 12) : hwP().knob[i];
function dialSet(i, v) {
  const p = hwP(), m = dialMax(i);
  v = clamp(Math.round(v), i < 2 ? -m : 0, m);
  if (v === dialGet(i)) return;
  p.knob[i] = i === 0 && p.hard ? v * 12 : v;
  later('dial' + i, { t: 'hw', k: 'knob', i, v: i === 0 && !p.hard && !p.pwide ? v * 2 : v });
  syncSoon();
}
const dialTxt = (i, v) => i > 1 ? Math.round(v / 24 * 100) + '%' : i === 0 && hwP().hard ? sgn(v) + ' oct' : sgn(v);
function exPress(i) {
  if (i < 6) { S.full.cur = i; post({ t: 'hw', k: 'cur', v: i }); }
  else if (i < 10) {
    const k = ['mega', 'robot', 'hard', 'on'][i - 6], p = hwP();
    if (i === 9) S.full.fx_on = !S.full.fx_on; else p[k] = !p[k];
    post({ t: 'hw', k });
  } else if (i < 13) { S.full.bank = i - 10; post({ t: 'hw', k: 'bank', v: i - 10 }); }
  else if (i === 17) post({ t: 'hw', k: 'clear' });
  else {
    const s = padSlot(i - 13);
    if (page === 'smp') PADN(i - 13);
    post((S.sb.slots[s] || {}).file || S.clr ? { t: 'hw', k: 'pad', v: i - 13 } : { t: 'sbpick', i: s, more: true });
  }
  syncSoon();
}
const exTitle = i => i < 6 ? S.full.fx[i].name : i < 10 ? XNAME[i] : i < 13 ? t('sampler_b') + ' ' + XNAME[i] : i === 17 ? t('pad_clear') : 'ABC'[S.full.bank] + (i - 12) + ' \u00b7 ' + (slotName(S.sb.slots[padSlot(i - 13)] || {}, padSlot(i - 13)) || t('sb_empty'));
// الشاشات الصغيرة فوق الفيدرات: نرسم الأيقونة واسم القناة ونرسلها للجهاز (128 في 64 نقطة، أبيض وأسود)
const scrKey = f => S.faders[f].ch + '|' + (C.lang === 'en' ? 'en' : 'ar') + '|1';
let scrBusy = false;
async function scrDraw(ch) {
  const cv = document.createElement('canvas'); cv.width = 128; cv.height = 64;
  const x = cv.getContext('2d', { willReadFrequently: true });
  x.fillStyle = '#fff'; x.fillRect(0, 0, 128, 64);
  const im = new Image();
  im.src = 'data:image/svg+xml,' + encodeURIComponent(`<svg xmlns="http://www.w3.org/2000/svg" width="34" height="34" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="2.3" stroke-linecap="round" stroke-linejoin="round">${I[CHI[ch]]}</svg>`);
  await im.decode(); x.drawImage(im, 47, 2, 34, 34);
  x.fillStyle = '#000'; x.textAlign = 'center'; x.textBaseline = 'alphabetic'; x.direction = isRtl() ? 'rtl' : 'ltr';
  let z = 23; const font = () => { x.font = `700 ${z}px Rx,"Segoe UI",Arial`; };
  font(); try { await document.fonts.load(x.font, chName(ch)); } catch (e) { }
  while (z > 11 && x.measureText(chName(ch)).width > 120) { z--; font(); }
  x.fillText(chName(ch), 64, 56);
  const p = x.getImageData(0, 0, 128, 64).data, o = new Uint8Array(1024).fill(255);
  for (let j = 0; j < 64; j++) for (let i = 0; i < 128; i++) if (p[(j * 128 + i) * 4] < 130) o[128 * (j >> 3) + i] &= ~(1 << (j & 7));
  return [...o].map(v => v.toString(16).padStart(2, '0')).join('');
}
async function scrSync() {
  if (scrBusy || !S || !S.full || !D.conn || !devFull()) return;
  scrBusy = true;
  try {
    for (let f = 0; f < 4; f++) {
      const k = scrKey(f);
      if (S.full.pick[f] === k) continue;
      const d = await scrDraw(S.faders[f].ch);
      if (k !== scrKey(f)) continue;
      S.full.pick[f] = k; post({ t: 'scr', f, k, d });
    }
  } catch (e) { console.error(e); }
  scrBusy = false;
}
function lightNow() {
  const L = lightBase();
  if (S.full && devFull()) fullLight(L);
  return L;
}
function lightBase() {
  const b = S.bright !== false ? boostHex : x => x;
  const L = { f: S.faders.map(f => ({ top: b(f.top), bottom: b(f.bottom), on: b(f.on), off: b(f.off) })), bleep: [b(S.bleep.on), b(S.bleep.off)], cough: [b(S.cough.con), b(S.cough.coff)], accent: b(S.accent[0]), global: b(S.global[0]) };
  const m = S.anim.mode;
  if (m < 10 || !C.anim) return L;
  const x = (performance.now() - SOFT0) / 1000 * (0.25 + (S.anim.speed ?? 50) / 100 * 1.75);
  const H = (h, s = 1) => hsv2hex(((h % 360) + 360) % 360, s, 1);
  const each = f => { L.f.forEach(o => { for (const k in o) o[k] = f(o[k]); }); L.bleep = L.bleep.map(f); L.cough = L.cough.map(f); L.accent = f(L.accent); L.global = f(L.global); };
  if (m === 10) { const k = .12 + .88 * (.5 - .5 * Math.cos(Math.PI * 2 * x / 3)); each(c => scaleHex(c, k)); L.k = k; return L; }
  L.force = true;
  if (m === 13) {
    const blink = Math.floor(x * 8) % 2 === 0, side = Math.floor(x * 2) % 2 === 0;
    const col = left => left === side ? 'ff0000' : '0030ff', lit = c => blink ? c : '000000';
    L.f.forEach((o, f) => { const c = lit(col(f < 2)); o.top = o.bottom = o.on = o.off = c; });
    L.bleep = [lit(col(true)), lit(col(true))]; L.cough = [lit(col(false)), lit(col(false))];
    L.global = col(true); L.accent = lit('ffffff');
    return L;
  }
  const pair = f => m === 11 ? [H(x * 60), H(x * 60 + 50)] : m === 12 ? [H(x * 90 + f * 55), H(x * 90 + f * 55 + 70)]
    : m === 15 ? [H(205 + 75 * Math.sin(x * .9 + f * .8), .85), H(150 + 50 * Math.sin(x * .7 + f * 1.1 + 2), .9)]
    : (n => [scaleHex('ffa000', n), scaleHex('ff2000', .6 + .4 * n)])(.55 + .225 * Math.sin(x * 7.3 + f * 1.7) + .225 * Math.sin(x * 12.7 + f * 2.9));
  L.f.forEach((o, f) => { const [a, c] = pair(f); o.top = o.on = a; o.bottom = o.off = c; });
  L.bleep = pair(4); L.cough = pair(5); [L.global, L.accent] = pair(6);
  return L;
}
function hex2hsv(hh) { const [r, g, b] = hx(hh).map(x => x / 255), mx = Math.max(r, g, b), mn = Math.min(r, g, b), d = mx - mn; let h = 0; if (d) { h = mx === r ? ((g - b) / d) % 6 : mx === g ? (b - r) / d + 2 : (r - g) / d + 4; h *= 60; if (h < 0) h += 360; } return [h, mx ? d / mx : 0, mx]; }

// ---------- الهيكل ----------
// صفحة السامبلر للمكسر الكبير بس
const NAV = [['mic', 'mic'], ['mixer', 'mixer'], ['fx', 'fx'], ['smp', 'pads'], ['sb', 'sb'], ['light', 'light'], ['route', 'route'], ['settings', 'gear'], ['deck', 'pads']];
const tabOf = p => p;
function shell() {
  const top = $('#top');
  top.innerHTML = `<div class="logo"><div class="wm"><b>Inizio</b><em>X</em><b>LR</b></div></div>
    <button class="skb anb" title="${esc(t('anim_n'))}">${ic('spark')}<span>${esc(t('anim'))}</span><i></i></button>
    <button class="dsb" title="${esc(t('discord'))}">${ic('discord')}</button>
    <div class="drag"></div>
    <button class="updb" hidden>${ic('import')}<span>${esc(t('upd_b'))}</span></button>
    <div class="tsw lng" title="${esc(t('lang'))}">${ic('globe')}<button data-l="ar">${L.ar.lang_ar}</button><button data-l="en">${L.en.lang_en}</button></div>
    <button class="skb" data-popsrc title="${esc(t('skins_n'))}">${ic('palette')}<span>${esc(t('skins'))}</span></button>
    <div class="tsw thm2" title="${esc(t('mode'))}"><button data-th="dark" title="${esc(t('dark'))}">${ic('moon')}</button><button data-th="light" title="${esc(t('lightm'))}">${ic('sun')}</button></div>
    <div class="tb"><button class="tbtn" data-w="min">${ic('min')}</button><button class="tbtn" data-w="max" id="mxb">${ic(document.body.classList.contains('max') ? 'restore' : 'max')}</button><button class="tbtn x" data-w="close">${ic('close')}</button></div>`;
  $$('[data-w]', top).forEach(b => b.onclick = () => post({ t: 'win', a: b.dataset.w }));
  $$('[data-l]', top).forEach(b => b.onclick = () => setLang(b.dataset.l));
  $$('[data-th]', top).forEach(b => b.onclick = e => setTheme(b.dataset.th, e));
  $('.skb[data-popsrc]', top).onclick = e => skinPop(e.currentTarget);
  $('.anb', top).onclick = () => setAnim(!C.anim);
  $('.dsb', top).onclick = () => post({ t: 'open', u: 'discord' });
  $('.updb', top).onclick = () => updOpen(true);
  top.onmousedown = e => { if (e.button === 0 && !e.target.closest('button,.tsw')) post({ t: 'win', a: 'drag' }); };
  top.ondblclick = e => { if (!e.target.closest('button,.tsw')) post({ t: 'win', a: 'max' }); };
  $$('#edges i').forEach(i => i.onmousedown = e => { if (e.button === 0) post({ t: 'win', a: i.dataset.d }); });
  const tabs = $('#tabs');
  tabs.innerHTML = '<i id="tabi"></i>' + NAV.filter(n => n[0] !== 'smp' || devFull()).map(([p, i]) => `<button class="tab" data-p="${p}">${ic(i)}<span>${esc(T().nav[p])}</span></button>`).join('') + `<div class="sp"></div><button class="dkt" id="dkt"></button>`;
  $$('.tab', tabs).forEach(b => b.onclick = () => go(b.dataset.p));
  $('#dkt').onclick = () => { const h = !document.body.classList.contains('nodeck'); store('deck', h ? '0' : '1'); const d = $('#deck'); d.classList.add('mv'); void d.offsetHeight; document.body.classList.toggle('nodeck', h); deckBtn(); setTimeout(() => d.classList.remove('mv'), 500); };
  $('#sb').innerHTML = `<div class="sst"><span class="dot"></span><span class="tx"></span></div><div class="hint"></div><div class="vr">InizioXlr</div>`;
  topState(); deckBtn(); status(); hint(); tabi(true); updPaint();
}
function topState() {
  $$('#top .anb').forEach(b => b.classList.toggle('on', !!C.anim));
  $$('#top [data-l]').forEach(b => b.classList.toggle('on', b.dataset.l === (C.lang === 'en' ? 'en' : 'ar')));
  $$('#top [data-th]').forEach(b => b.classList.toggle('on', b.dataset.th === (C.theme === 'light' ? 'light' : 'dark')));
}
function deckBtn() { const b = $('#dkt'); if (!b) return; const hid = document.body.classList.contains('nodeck'); b.innerHTML = `${ic(hid ? 'down' : 'chevu')}<span>${esc(hid ? t('show_dev') : t('hide_dev'))}</span>`; }
function hint() { const h = $('#sb .hint'); if (h) h.textContent = T().hint[page] || ''; }
function tabi(instant) {
  const b = $(`.tab[data-p="${tabOf(page)}"]`), p = $('#tabi');
  if (!p) return;
  $$('.tab').forEach(x => x.classList.toggle('on', x === b));
  p.style.visibility = b ? '' : 'hidden';
  if (!b) return;
  if (instant) { p.style.transition = 'none'; }
  p.style.left = b.offsetLeft + 'px'; p.style.width = b.offsetWidth + 'px';
  if (instant) { p.offsetWidth; requestAnimationFrame(() => p.style.transition = ''); }
}
function go(p) {
  if (p === page) return;
  page = p; tabi(); hint();
  post({ t: 'at', p });
  closePop();
  const pv = $('#pv');
  if (C.anim && pv.firstElementChild) {
    const want = p; let done = false;
    const fin = () => { if (done || page !== want) return; done = true; render(true, true); };
    pv.firstElementChild.animate([{ opacity: 1, transform: 'none' }, { opacity: 0, transform: 'translateY(6px)' }], { duration: 110, easing: 'ease-in', fill: 'forwards' }).finished.then(fin, fin);
    setTimeout(fin, 160);
  } else render(true, true);
}
let drawn = ''; // الصفحة اللي مرسومة الحين
function render(animate, keepDeck) {
  if (!S) return;
  // نفس الصفحة انرسمت من جديد (زر اختصار تغيّر مثلاً): يبقى مكانه وما يرجع لفوق
  const top = drawn === page ? $('#page').scrollTop : 0;
  if (page === 'smp' && !(S.full && devFull())) { page = 'mixer'; tabi(); hint(); }
  drawn = page;
  binds = []; lvs = []; skey = structKey();
  buildDeck();
  const pv = $('#pv');
  const n = PAGES[page]();
  if (!animate) n.classList.add('still');
  pv.replaceChildren(n);
  appsLook();
  $('#page').scrollTop = top;
  sync();
}
function structKey() {
  return JSON.stringify([page, S.faders.map(f => f.ch), S.mix2, C.lang, page === 'settings' ? [C.hotkeys, BAD] : 0, page === 'light' ? [D.anim, LT] : 0, page === 'fx' && S.full && devFull() ? dialMax(0) : 0, page === 'mic' ? S.mp.list : 0, page === 'sb' ? [S.sb.slots.map(x => x.file + '|' + x.name + '|' + (x.more || []).length), C.hotkeys, BAD] : page === 'smp' && S.full && devFull() ? smpKey() : 0]);
}

// ---------- الثيم ----------
function applyCfg() {
  document.body.classList.toggle('dark', C.theme !== 'light');
  document.body.classList.toggle('light', C.theme === 'light');
  document.body.classList.toggle('na', !C.anim);
  const k = skin();
  document.body.classList.toggle('skin', !!k);
  document.documentElement.style.setProperty('--acc', accent());
  for (const [n, v] of [['--on', k && k.on], ['--bg', k && k.bg[1]], ['--bg1', k && k.bg[0]]]) v ? document.body.style.setProperty(n, v) : document.body.style.removeProperty(n);
  document.documentElement.lang = C.lang === 'en' ? 'en' : 'ar';
  document.documentElement.dir = C.lang === 'en' ? 'ltr' : 'rtl';
  topState(); skinPaint();
}
// الثيم المختار (الثيمات للوضع الداكن بس)
const skin = () => C.theme !== 'light' && SKINS.by[C.skin] || null;
const accent = () => (skin() || {}).acc || C.accent || DEF_ACC;
// ارتفاع قسم الجهاز، نفس --dh في app.css
const deckH = () => innerHeight <= 780 ? 214 : Math.max(252, Math.min(innerHeight * .46, innerHeight - 560));
let skKey = '', skVis = true, skFoc = true;
function skinPaint() {
  const k = skin(); let key = '';
  if (k) {
    const dk = deckH(), full = devFull(), W = innerWidth;
    key = [k.id, W, innerHeight, full, isRtl(), devicePixelRatio].join();
    if (key !== skKey) SKINS.paint(k.id, $('#bgp'), $('#bgd'), { deck: dk + 36, pw: full ? Math.min(W * 6 / 11 - 18, dk * 1.55 + 22) : dk * .84, rtl: isRtl() });
  }
  if (key !== skKey) { skKey = key; skinMotion(); }
}
// بدون أنميشن: كل شي واقف، حتى اللي يتحرك في الخلفية وإضاءة الصورة
function setAnim(v) { setCfg('anim', !!v); applyCfg(); skinMotion(); sync(); }
function skinMotion() { const k = skin(); SKINS.motion(k && k.id, $('#bgf'), !!k && C.anim && skVis && skFoc); }
window.VIS = v => { skVis = !!v; skFoc = true; skinMotion(); };
window.addEventListener('blur', () => { skFoc = false; skinMotion(); });
window.addEventListener('focus', () => { skFoc = true; skinMotion(); });
let skT = 0;
window.addEventListener('resize', () => { clearTimeout(skT); skT = setTimeout(skinPaint, 90); });
function setSkin(id, e) {
  const back = C.theme === 'light' && id;
  if (id === (C.skin || '') && !back) return;
  const k = SKINS.by[id];
  post({ t: 'skin', v: id, acc: k ? k.acc : '' });
  swap(() => { C.skin = id; C.skin_acc = k ? k.acc : ''; if (back) C.theme = 'dark'; applyCfg(); sync(); }, e);
}
// يلوّن إضاءة المكسر نفسه بألوان الثيم
function skinDev() {
  const k = skin(); if (!k || !S) return;
  const [a, b] = k.lt, v = [a, b, a, b, a];
  S.faders.forEach(f => { f.top = a; f.bottom = b; f.on = a; f.off = b; }); S.cough.con = a; S.bleep.on = a; S.global[0] = a; S.accent[0] = a; fullFollow();
  sync(); post({ t: 'light', k: 'theme', v }); toast(t('skdev_ok'));
}
function skinGrid(w, h) {
  const g = el('<div class="skg"></div>'), q = [];
  for (const k of [{ id: '', ar: t('skin0'), en: t('skin0'), acc: C.accent || DEF_ACC }, ...SKINS.list]) {
    const n = el(`<button class="skc" data-s="${k.id}" style="--c:${k.acc}"><span class="im">${k.id ? '' : '<i class="cl"><b></b><b></b><b></b><b></b></i>'}</span><span class="nm"><i></i>${esc(isRtl() ? k.ar : k.en)}</span></button>`);
    n.onclick = e => setSkin(k.id, e);
    bind(() => n.classList.toggle('on', C.theme !== 'light' && (C.skin || '') === k.id));
    if (k.id) q.push(() => { const i = new Image(); i.src = SKINS.thumb(k.id, w, h, isRtl()); $('.im', n).appendChild(i); });
    g.appendChild(n);
  }
  const next = () => { const f = q.shift(); if (f) { f(); setTimeout(next, 8); } };
  setTimeout(next, 30);
  return g;
}
function skinPop(a) {
  if (popEl && popEl._src === a) return closePop();
  closePop();
  const p = el(`<div class="skp"><div class="skh"><b>${esc(t('skins'))}</b><small>${esc(t('skins_n'))}</small><button class="btn sm" title="${esc(t('skdev_n'))}">${ic('light')}${esc(t('skdev'))}</button></div></div>`);
  p.appendChild(skinGrid(204, 124));
  const b = $('.btn', p); b.onclick = skinDev; bind(() => b.disabled = !skin());
  $('#pop').appendChild(p); place(p, a); sync();
  popEl = p; p._src = a;
  setTimeout(() => document.addEventListener('pointerdown', outside, true));
}
function setTheme(th, e) {
  if (th === C.theme) return;
  post({ t: 'cfg', k: 'theme', v: th });
  swap(() => { C.theme = th; applyCfg(); sync(); }, e);
}
// الشكل الجديد يفتح مثل دائرة من مكان الضغطة
function swap(doit, e) {
  if (!C.anim || !document.startViewTransition) return doit();
  const x = e ? e.clientX : innerWidth / 2, y = e ? e.clientY : 0;
  const r = Math.hypot(Math.max(x, innerWidth - x), Math.max(y, innerHeight - y));
  const vt = document.startViewTransition(doit);
  vt.ready.then(() => document.documentElement.animate({ clipPath: [`circle(0px at ${x}px ${y}px)`, `circle(${r}px at ${x}px ${y}px)`] }, { duration: 650, easing: 'cubic-bezier(.2,.8,.2,1)', pseudoElement: '::view-transition-new(root)' }));
}
function setLang(v) {
  if (v === C.lang) return;
  setCfg('lang', v); applyCfg(); shell(); render(false);
  if (C.anim) { const a = $('#app'); a.classList.remove('flip'); a.offsetWidth; a.classList.add('flip'); }
}
function setCfg(k, v) { C[k] = v; post({ t: 'cfg', k, v }); }

// ---------- الحالة والبانر ----------
function status() {
  const s = $('#sb .sst'); if (!s) return;
  s.classList.toggle('ok', !!D.conn);
  s.classList.toggle('bad', !D.conn && ['driver', 'error', 'lost', 'nodevice'].includes(D.msg));
  let m = T().st[D.msg] || D.msg;
  if (D.conn) m += ' · ' + (D.mini ? 'GoXLR Mini' : 'GoXLR') + (D.serial ? ' · ' + D.serial : '');
  $('.tx', s).textContent = m;
  const bn = $('#bn');
  if (D.conn || !booted) { bn.innerHTML = ''; delete bn.dataset.h; return; }
  const [a, b] = T().bn[D.msg] || T().bn.search;
  const bad = ['driver', 'error', 'lost', 'nodevice'].includes(D.msg);
  const spin = ['search', 'closing', 'lost'].includes(D.msg);
  const html = `<div class="banner ${bad ? 'bad' : ''}">${spin ? ic('spin', 'spin') : ic(D.msg === 'nodevice' ? 'usb' : 'alert')}<div class="tx"><b>${esc(a)}</b><small>${esc(b)}</small></div>${D.msg === 'official' ? `<button class="btn pri" id="bnb">${ic('power')}${t('close_off')}</button>` : (bad ? `<button class="btn" id="bnr">${ic('refresh')}${t('retry')}</button>` : '')}</div>`;
  if (bn.dataset.h !== html) {
    bn.dataset.h = html; bn.innerHTML = html;
    const b1 = $('#bnb'), b2 = $('#bnr');
    if (b1) b1.onclick = () => post({ t: 'takeover' });
    if (b2) b2.onclick = () => post({ t: 'retry' });
  }
}

// ---------- مكونات ----------
// منزلقة أفقية
function slider(o) {
  const s = el(`<div class="hs" tabindex="0"><div class="tr">${o.lv ? '<div class="lv"></div>' : ''}<div class="fl"></div></div><div class="th"></div></div>`);
  const st = o.step || 1;
  let drag = false, cur = o.get();
  if (o.bi) s.classList.add('bi');
  const show = v => { const p = (v - o.min) / (o.max - o.min); s.style.setProperty('--p', p); if (o.bi) { s.style.setProperty('--b', Math.min(p, .5)); s.style.setProperty('--h', Math.abs(p - .5)); } if (o.out) o.out(v); };
  const at = e => { const r = s.getBoundingClientRect(); let p = (e.clientX - r.left - 9) / (r.width - 18); if (getComputedStyle(s).direction === 'rtl') p = 1 - p; p = clamp(p, 0, 1); return Math.round((o.min + p * (o.max - o.min)) / st) * st; };
  const put = v => { v = clamp(v, o.min, o.max); if (v === cur) return; cur = v; show(v); o.set(v); };
  s.onpointerdown = e => { drag = true; cap(s, e); s.classList.add('drag'); put(at(e)); };
  s.onpointermove = e => { if (drag) put(at(e)); };
  s.onpointerup = s.onpointercancel = () => { drag = false; s.classList.remove('drag'); };
  s.onwheel = e => { e.preventDefault(); put(cur + (e.deltaY < 0 ? 1 : -1) * (o.wstep || st)); };
  s.onkeydown = e => { const r = getComputedStyle(s).direction === 'rtl'; const d = { ArrowUp: 1, ArrowDown: -1, ArrowRight: r ? -1 : 1, ArrowLeft: r ? 1 : -1 }[e.key]; if (d) { e.preventDefault(); put(cur + d * (o.kstep || st)); } };
  show(cur);
  bind(() => { if (drag) return; const v = o.get(); if (v !== cur) { if (C.anim && Math.abs(v - cur) > (o.max - o.min) * .08) { s.classList.add('anim'); setTimeout(() => s.classList.remove('anim'), 400); } cur = v; show(v); } });
  if (o.lv) lvs.push(db => s.style.setProperty('--l', clamp((db - o.lv[0]) / (o.lv[1] - o.lv[0]), 0, 1)));
  return s;
}
function hs(o) {
  const n = el(`<div class="row"><div class="lb">${o.icon ? ic(o.icon) : ''}<span>${esc(o.label)}</span></div><output></output></div>`);
  const out = $('output', n);
  n.insertBefore(slider({ ...o, out: v => out.textContent = o.fmt ? o.fmt(v) : v }), out);
  if (o.dis) bind(() => n.classList.toggle('dis', !!o.dis()));
  return n;
}
// منزلقة عمودية بشكل GoXLR
function vs(o) {
  const n = el(`<div class="vs"><div class="vl">${esc(o.label)}</div><div class="vt" tabindex="0"><div class="tr">${o.lv ? '<div class="lv"></div>' : ''}<div class="fl"></div></div><div class="th"></div></div><div class="vb"></div></div>`);
  const s = $('.vt', n), out = $('.vb', n), st = o.step || 1;
  let drag = false, cur = o.get();
  if (o.bi) s.classList.add('bi');
  const show = v => { const p = (v - o.min) / (o.max - o.min); s.style.setProperty('--p', p); if (o.bi) { s.style.setProperty('--b', Math.min(p, .5)); s.style.setProperty('--h', Math.abs(p - .5)); } out.textContent = o.fmt ? o.fmt(v) : v; };
  const at = e => { const r = s.getBoundingClientRect(); const p = clamp((r.bottom - 9 - e.clientY) / (r.height - 18), 0, 1); return Math.round((o.min + p * (o.max - o.min)) / st) * st; };
  const put = v => { v = clamp(v, o.min, o.max); if (v === cur) return; cur = v; show(v); o.set(v); };
  s.onpointerdown = e => { drag = true; cap(s, e); s.classList.add('drag'); put(at(e)); };
  s.onpointermove = e => { if (drag) put(at(e)); };
  s.onpointerup = s.onpointercancel = () => { drag = false; s.classList.remove('drag'); };
  s.onwheel = e => { e.preventDefault(); put(cur + (e.deltaY < 0 ? 1 : -1) * (o.wstep || st)); };
  s.onkeydown = e => { const d = { ArrowUp: 1, ArrowRight: 1, ArrowDown: -1, ArrowLeft: -1 }[e.key]; if (d) { e.preventDefault(); put(cur + d * st); } };
  if (o.def !== undefined) s.ondblclick = () => put(o.def);
  show(cur);
  bind(() => { if (drag) return; const v = o.get(); if (v !== cur) { if (C.anim && Math.abs(v - cur) > (o.max - o.min) * .08) { s.classList.add('anim'); setTimeout(() => s.classList.remove('anim'), 400); } cur = v; show(v); } });
  // خط المستوى يبهت طول ما البوابة قافلة: الصوت هذا ما يطلع
  if (o.lv) lvs.push(db => { s.style.setProperty('--l', clamp((db - o.lv[0]) / (o.lv[1] - o.lv[0]), 0, 1)); if (o.shut) s.classList.toggle('shut', o.shut(db)); });
  if (o.dis) bind(() => n.classList.toggle('dis', !!o.dis()));
  return n;
}
// مفتاح
function swt(get, set) {
  const b = el('<button class="sw"></button>');
  b.onclick = () => { set(!get()); b.classList.toggle('on', !!get()); };
  b.classList.toggle('on', !!get());
  bind(() => b.classList.toggle('on', !!get()));
  return b;
}
// اختيار مقسم
function seg(items, get, set, full) {
  const n = el(`<div class="seg ${full ? 'full' : ''}"><i></i>${items.map(([v, l, i]) => `<button data-v="${v}">${i ? ic(i) : ''}${esc(l)}</button>`).join('')}</div>`);
  const pill = $('i', n);
  const upd = () => {
    const v = String(get());
    let on = null;
    $$('button', n).forEach(b => { const o = b.dataset.v === v; b.classList.toggle('on', o); if (o) on = b; });
    if (on) { pill.style.opacity = 1; pill.style.left = on.offsetLeft + 'px'; pill.style.width = on.offsetWidth + 'px'; } else pill.style.opacity = 0;
  };
  $$('button', n).forEach(b => b.onclick = () => { set(isNaN(+b.dataset.v) ? b.dataset.v : +b.dataset.v); upd(); });
  bind(upd);
  requestAnimationFrame(() => { pill.style.transition = 'none'; upd(); requestAnimationFrame(() => pill.style.transition = ''); });
  new ResizeObserver(() => { pill.style.transition = 'none'; upd(); requestAnimationFrame(() => pill.style.transition = ''); }).observe(n);
  return n;
}
// قائمة منبثقة
let popEl = null;
function closePop() {
  if (!popEl) return;
  const p = popEl; popEl = null;
  if (C.anim) { p.classList.add('out'); setTimeout(() => p.remove(), 160); } else p.remove();
  document.removeEventListener('pointerdown', outside, true);
}
function outside(e) { if (popEl && !popEl.contains(e.target) && !e.target.closest('[data-popsrc]')) closePop(); }
function place(p, a) {
  const r = a.getBoundingClientRect(), w = p.offsetWidth, h = p.offsetHeight;
  let x = isRtl() ? r.right - w : r.left, y = r.bottom + 6;
  if (y + h > innerHeight - 10) y = Math.max(10, r.top - h - 6);
  x = clamp(x, 10, innerWidth - w - 10);
  p.style.left = x + 'px'; p.style.top = y + 'px';
  p.style.transformOrigin = (y < r.top ? 'bottom' : 'top') + ' center';
}
function menu(a, items, pick) {
  if (popEl && popEl._src === a) return closePop();
  closePop();
  const m = el('<div class="menu"></div>');
  for (const it of items) {
    if (it === '-') { m.appendChild(el('<hr>')); continue; }
    if (it.h) { m.appendChild(el(`<div class="mh">${esc(it.h)}</div>`)); continue; }
    const b = el(`<button class="${it.on ? 'on' : ''}" ${it.dis ? 'disabled' : ''}>${it.icon ? ic(it.icon) : ''}<span>${esc(it.l)}</span></button>`);
    b.onclick = () => { closePop(); pick(it.v); };
    m.appendChild(b);
  }
  m.style.minWidth = Math.max(210, a.offsetWidth) + 'px';
  $('#pop').appendChild(m); place(m, a);
  popEl = m; m._src = a;
  setTimeout(() => document.addEventListener('pointerdown', outside, true));
}
// منتقي الألوان
const PAL = ['ff0000', 'ff2e4d', 'ff4fd8', 'a855f7', '5b3bff', '0077ff', '00c8ff', '34d3c4', '00ff6a', '9dff00', 'ffe600', 'ffb000', 'ff6a00', 'ffffff', '8a8a8a', '000000'];
function picker(a, get, set) {
  if (popEl && popEl._src === a) return closePop();
  closePop();
  let [h, s, v] = hex2hsv(get());
  const p = el(`<div class="cp"><div class="sv"><b></b></div><div class="hue"><b></b></div><div class="pal">${PAL.map(c => `<button data-c="${c}" style="background:#${c}"></button>`).join('')}</div><div class="hx"><i></i><input maxlength="7" spellcheck="false"></div></div>`);
  const sv = $('.sv', p), hu = $('.hue', p), inp = $('input', p), sw = $('.hx i', p);
  const upd = (send, fromInput) => {
    const c = hsv2hex(h, s, v);
    sv.style.background = `hsl(${h} 100% 50%)`;
    $('b', sv).style.left = s * 100 + '%'; $('b', sv).style.top = (1 - v) * 100 + '%'; $('b', sv).style.background = '#' + c;
    $('b', hu).style.left = h / 360 * 100 + '%'; $('b', hu).style.background = `hsl(${h} 100% 50%)`;
    sw.style.background = '#' + c;
    if (!fromInput) inp.value = '#' + c.toUpperCase();
    if (send) set(c);
  };
  const drag = (elx, f) => { elx.onpointerdown = e => { cap(elx, e); f(e); elx.onpointermove = f; }; elx.onpointerup = () => elx.onpointermove = null; };
  drag(sv, e => { const r = sv.getBoundingClientRect(); s = clamp((e.clientX - r.left) / r.width, 0, 1); v = clamp(1 - (e.clientY - r.top) / r.height, 0, 1); upd(true); });
  drag(hu, e => { const r = hu.getBoundingClientRect(); h = clamp((e.clientX - r.left) / r.width, 0, 1) * 359.9; upd(true); });
  $$('.pal button', p).forEach(b => b.onclick = () => { [h, s, v] = hex2hsv(b.dataset.c); if (b.dataset.c === '000000') v = 0; upd(true); });
  inp.oninput = () => { const x = inp.value.replace('#', ''); if (/^[0-9a-f]{6}$/i.test(x)) { [h, s, v] = hex2hsv(x); upd(true, true); } };
  $('#pop').appendChild(p); place(p, a); upd(false);
  popEl = p; p._src = a;
  setTimeout(() => document.addEventListener('pointerdown', outside, true));
}
function toast(msg, warn) {
  const tt = $('#toast');
  tt.innerHTML = ic(warn ? 'alert' : 'check') + '<span></span>';
  $('span', tt).textContent = msg;
  tt.classList.add('on');
  clearTimeout(tt._t); tt._t = setTimeout(() => tt.classList.remove('on'), warn ? 7000 : 2200);
}
const panel = (icon, title, extra = '') => el(`<div class="panel"><div class="ph">${icon ? ic(icon) : ''}<span>${esc(title)}</span>${extra}</div></div>`);
const chName = ch => T().ch[ch];
const fader = ch => S.faders.findIndex(f => f.ch === ch);

// أفعال مشتركة
function toggleCough() { const c = S.cough; const now = c.on || c.all; c.on = !now; c.all = false; post({ t: 'cough' }); syncSoon(); }
function toggleMicTest() { S.mic_test = !S.mic_test; post({ t: 'mictest', v: S.mic_test }); syncSoon(); }
function toggleMon() { S.monitor = S.monitor === 1 ? 0 : 1; post({ t: 'monitor', v: S.monitor }); syncSoon(); }
function coughMenu(a) {
  menu(a, [{ h: t('cough_mode') }, { v: 'h', l: t('cough_hold'), on: !S.cough.toggle }, { v: 't', l: t('cough_toggle'), on: S.cough.toggle }, '-', { h: t('cough_fn') },
    ...T().mfn.map((l, i) => ({ v: i, l, on: S.cough.mfn === i, dis: i >= 5 && !S.mix2 }))], v => {
      if (v === 'h' || v === 't') { S.cough.toggle = v === 't'; post({ t: 'coughcfg', toggle: S.cough.toggle }); }
      else { S.cough.mfn = v; post({ t: 'coughcfg', fn: v }); }
    });
}
function assignMenu(a, f) {
  menu(a, [{ h: t('assign') }, ...[0, 7, 5, 4, 3, 2, 1, 6, 8, 10, 9].map(ch => ({ v: ch, l: chName(ch), icon: CHI[ch], on: S.faders[f].ch === ch }))], ch => post({ t: 'assign', f, ch }));
}
function mfnMenu(a, f) {
  const noR = [8, 9, 10].includes(S.faders[f].ch);
  menu(a, [{ h: noR ? t('mfn_na') : t('mfn_h') }, ...T().mfn.map((l, i) => ({ v: i, l, on: S.faders[f].mfn === i && !noR, dis: noR || (i >= 5 && !S.mix2) })), '-', { h: t('hold_h') }], v => post({ t: 'mutefn', f, v }));
}
// زر الكتم: يشتغل من أول ما ينضغط، ولو بقى ماسكه نص ثانية يصير كتم كامل.
// deck: زر في صورة الجهاز، فلو «ستريم ديك» شغال وعليه شي يفتحه بدل الكتم
function muteHold(b, f, deck) {
  let ht = 0, down = false;
  const say = k => post({ t: 'mute', f, k });
  const end = k => { if (!down) return; down = false; clearTimeout(ht); b.classList.remove('pressing'); say(k); };
  b.onpointerdown = e => {
    if (e.button) return;
    if (deck && dkOn(f)) return dkHit(f);
    down = true; b.classList.add('pressing');
    const x = S.faders[f], on = x.muted || x.all;
    // مكتوم عن جهة وحدة: المحرك ينتظر لين يتركه
    if (!on || x.all || !x.mfn || [8, 9, 10].includes(x.ch)) { x.muted = !on; x.all = false; syncSoon(); }
    say('down');
    ht = setTimeout(() => { b.classList.remove('pressing'); say('hold'); }, 500);
  };
  b.onpointerup = () => end('up');
  b.onpointerleave = () => end('off');
}
// يشتغل مع النزلة مو مع الترك، والكيبورد يبقى يقدر يضغطه
function onPress(b, f) { b.onpointerdown = e => { if (!e.button) f(e); }; b.onclick = e => { if (!e.detail) f(e); }; }
// ---------- الجزء العلوي: البروفايلات + الجهاز + التحكم السريع ----------
function buildDeck() {
  const d = $('#deck');
  const first = !d.firstElementChild;
  d.replaceChildren(leftPanel(), devPanel());
  if (first && C.anim) d.classList.add('enter');
}
// الملف اللي كان شغال في GoXLR App. اسمه ينكتب هناك مع الامتداد أو بدونه
const lastFile = (list, last) => { const n = x => x.replace(/\.goxlr(micprofile)?$/i, '').toLowerCase(); return list.find(x => last && n(x) === n(last)); };
function leftPanel() {
  const p = el(`<div class="panel lp"><div class="ptabs"><b>${esc(t('prof_tab'))}</b></div><div class="plist"></div><div class="pbar"></div></div>`);
  const list = $('.plist', p), bar = $('.pbar', p);
  if (!P.profiles.length) list.appendChild(el(`<div class="pe">${ic('import')}<span>${esc(t('no_files'))}</span></div>`));
  if (!profSel || !P.profiles.includes(profSel)) profSel = lastFile(P.profiles, P.last) || P.profiles[0] || '';
  P.profiles.forEach(x => {
    const b = el(`<button class="pi"><i></i><span></span></button>`);
    $('span', b).textContent = x.replace(/\.goxlr$/i, '');
    b.classList.toggle('on', x === profSel);
    b.onclick = () => { profSel = x; $$('.pi', list).forEach(y => y.classList.toggle('on', y === b)); };
    list.appendChild(b);
  });
  const im = el(`<button class="btn sm pri">${ic('import')}<span>${esc(t('do_imp'))}</span></button>`);
  im.onclick = () => {
    if (!profSel) return;
    if (!im.dataset.sure) { im.dataset.sure = 1; $('span', im).textContent = t('sure'); setTimeout(() => { delete im.dataset.sure; $('span', im).textContent = t('do_imp'); }, 2600); return; }
    delete im.dataset.sure; $('span', im).textContent = t('do_imp');
    post({ t: 'import', p: profSel, mic: '' });
  };
  bar.append(im);
  return p;
}
function devPanel() {
  const p = el(`<div class="panel devp"><div class="dv"></div></div>`);
  devSvg($('.dv', p));
  return p;
}
function quickPanel() {
  const p = el(`<div class="panel qp"><div class="ph">${ic('hp')}<span>${esc(t('hp_vol'))}</span><b class="qv"></b></div>
    <div class="qh"><button class="pm" title="−">${ic('minus')}</button><div class="qs"></div><button class="pm" title="+">${ic('plus')}</button></div>
    <div class="qm">${ic('mic')}<div class="mtr"></div><span class="db"></span></div>
    <div class="qb3"><div class="qbw"><button class="qb cough">${ic('micoff')}<span>${esc(t('cough'))}</span></button><button class="qo" data-popsrc>${ic('down')}</button><button class="qb qfx" title="${esc(t('fx'))}">${ic('fx')}<span></span></button></div><button class="qb mt" title="${esc(t('mictest'))}">${ic('ear')}<span>${esc(t('qmt'))}</span></button><button class="qb qmon" title="${esc(t('monitor'))}">${ic('stream')}<span>${esc(t('qmon'))}</span></button></div>
    <div class="qk"></div></div>`);
  const qv = $('.qv', p);
  $('.qs', p).appendChild(slider({ min: 0, max: 255, step: 1, wstep: 5, kstep: 5, get: () => S.vol[8], set: v => setVol(8, v), out: v => qv.textContent = pct(v) + '%' }));
  const [mn, pl] = $$('.pm', p);
  rep(mn, () => setVol(8, S.vol[8] - stepV()));
  rep(pl, () => setVol(8, S.vol[8] + stepV()));
  $('.mtr', p).replaceWith(micMeter(true));
  const db = $('.db', p);
  lvs.push(v => db.textContent = (v <= -71 ? '-∞' : v.toFixed(0)) + ' dB');
  const cb = $('.cough', p), mt = $('.mt', p), mo = $('.qmon', p), qo = $('.qo', p);
  onPress(cb, toggleCough); mt.onclick = toggleMicTest; mo.onclick = toggleMon; qo.onclick = () => coughMenu(qo);
  const qf = $('.qfx', p);
  qf.onclick = () => toggleFx();
  bind(() => {
    const on = !!S.fx_on, pr = S.fx && S.fx.preset;
    qf.classList.toggle('on', on); qf.classList.toggle('wait', on && !S.fx_live);
    $('span', qf).textContent = on ? (T().pv[pr] || T().pv.custom) : T().nav.fx;
  });
  bind(() => {
    cb.classList.toggle('on', S.cough.on || S.cough.all); cb.classList.toggle('blink', !!S.cough.all);
    mt.classList.toggle('on', !!S.mic_test); mo.classList.toggle('on', S.monitor === 1);
  });
  const up = C.hotkeys['up:headphones'], dn = C.hotkeys['down:headphones'];
  if (up || dn) {
    const a = (up || '').split('+'), b = (dn || '').split('+');
    const same = up && dn && a.length === b.length && a.slice(0, -1).join('+') === b.slice(0, -1).join('+');
    $('.qk', p).innerHTML = `<span>${esc(t('keys_any'))}</span>` + (same ? keyHtml(a.slice(0, -1).concat(a[a.length - 1]).join('+')).replace(/<\/span>$/, '<b>/</b>' + keyHtml(b[b.length - 1]).replace(/^<span class="kbs">|<\/span>$/g, '') + '</span>') : `${up ? keyHtml(up) : ''}${up && dn ? '<b>/</b>' : ''}${dn ? keyHtml(dn) : ''}`);
  }
  return p;
}

// ---------- صورة الجهاز (تتحكم فيها مباشرة) ----------
const chamf = (x, y, w, h, c) => `M${x + c} ${y}H${x + w}V${y + h - c}L${x + w - c} ${y + h}H${x}V${y + c}Z`;
const LED_N = 15, SL_Y = 99, SL_H = 129;
const DCX = f => 67.5 + f * 55;
function miniSvg(cur) {
  let s = `<svg viewBox="0 0 300 396" preserveAspectRatio="xMidYMid meet"><defs>
    <linearGradient id="dbody" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#272727"/><stop offset="1" stop-color="#1a1a1a"/></linearGradient>
    <linearGradient id="dface" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#1c1c1c"/><stop offset="1" stop-color="#141414"/></linearGradient>
    <linearGradient id="dknob" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#d6d6d6"/><stop offset=".13" stop-color="#ababab"/><stop offset=".14" stop-color="#8e8e8e"/><stop offset=".5" stop-color="#6f6f6f"/><stop offset="1" stop-color="#4a4a4a"/></linearGradient>
    <linearGradient id="dknobx" x1="0" y1="0" x2="1" y2="0"><stop offset="0" stop-color="#000" stop-opacity=".4"/><stop offset=".22" stop-color="#fff" stop-opacity=".06"/><stop offset=".5" stop-color="#fff" stop-opacity=".2"/><stop offset=".78" stop-color="#fff" stop-opacity=".04"/><stop offset="1" stop-color="#000" stop-opacity=".45"/></linearGradient>
    <filter id="dgl" x="-50%" y="-50%" width="200%" height="200%"><feGaussianBlur stdDeviation="2.2"/></filter>
    <filter id="dgl2" x="-20%" y="-400%" width="140%" height="900%"><feGaussianBlur stdDeviation="3.5"/></filter></defs>`;
  // الجسم + الشعار + الإضاءة السفلية
  const L = (d, w) => `<path d="${d}" stroke="#5e5e5e" stroke-width="${w || 4.4}" stroke-linecap="round" stroke-linejoin="round"/><path d="${d}" stroke="#1b1b1b" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round"/>`;
  s += `<g class="hit" data-t="global"><path class="hl" d="M19 0H281L293 12V333L297 337V355L273 371H27L3 355V337L7 333V12Z" fill="none"/>
    <path class="dglow" d="M-26 390H326" stroke-width="5" filter="url(#dgl2)" opacity=".75"/><path class="dline" d="M-26 390H326" stroke-width="1.8"/>
    <rect x="46" y="367" width="208" height="10" rx="1.5" fill="#080808"/><path d="M141 373.5h4M155 373.5h4" stroke="#2a2a2a" stroke-width="1.2"/>
    <path d="M22 4H278L288 14V334L292 338V352L270 366H30L8 352V338L12 334V14Z" fill="url(#dbody)" stroke="#303030" stroke-width="1.2"/>
    <path d="M23 5.4H277" stroke="rgba(255,255,255,.09)"/>
    <rect x="20" y="12" width="260" height="333" rx="10" fill="url(#dface)" stroke="#0b0b0b" stroke-width="1.6"/>
    <rect x="21.4" y="13.4" width="257.2" height="330.2" rx="9" fill="none" stroke="rgba(255,255,255,.045)"/>
    <g fill="none">${L('M115 33.5V32Q115 30 113 30H99Q97 30 97 32V48Q97 50 99 50H113Q115 50 115 48V41H107')}${L('M122 30H136Q138 30 138 32V48Q138 50 136 50H122Q120 50 120 48V32Q120 30 122 30Z')}${L('M167 30V50H181')}${L('M186 50V30H199Q203 30 203 34V36Q203 40 199 40H186M196 40L203 50')}</g>
    <circle cx="142.5" cy="40" r="1.7" fill="#5c5c5c"/>
    <path class="lgg" d="M147 30.5 163 49.5M163 30.5 147 49.5" stroke-width="4" stroke-linecap="round" filter="url(#dgl)" opacity=".7"/><path class="lg" d="M147 30.5 163 49.5M163 30.5 147 49.5" stroke-width="3" stroke-linecap="round"/>
    <text x="205.5" y="50" font-size="5.6" fill="#5c5c5c" font-family="Arial,Segoe UI" font-weight="700" letter-spacing=".4" direction="ltr">MINI</text>
    <text x="150" y="353" text-anchor="middle" font-size="9.2" fill="#4c4c4c" font-family="Arial,Segoe UI" letter-spacing=".2" direction="ltr"><tspan font-weight="700">TC</tspan> HELICON</text></g>`;
  for (let f = 0; f < 4; f++) {
    const fd = S.faders[f], c = DCX(f);
    s += `<g class="hit fdr${f === cur ? ' cur' : ''}" data-t="f${f}" data-f="${f}"><rect class="hl" x="${c - 28}" y="58" width="56" height="251" rx="5" fill="none"/>`;
    s += `<text class="fnm" x="${c}" y="68.5" text-anchor="middle" font-size="8.2" fill="${f === cur ? '#d9d9d9' : '#8c8c8c'}" font-family="Rx,Segoe UI">${esc(chName(fd.ch))}</text>`;
    s += `<rect x="${c - 2.6}" y="89" width="5.2" height="148" rx="2.6" fill="#0a0a0a" stroke="#242424" stroke-width=".6"/>`;
    for (let i = 0; i < LED_N; i++) {
      const y = (231.5 - (i + 1) * 9 + 1.7).toFixed(1);
      s += `<rect data-l="${f}-${i}" x="${c - 22}" y="${y}" width="8.5" height="5.6" rx=".8" fill="#232323"/><rect data-l="${f}-${i}" x="${c + 13.5}" y="${y}" width="8.5" height="5.6" rx=".8" fill="#232323"/>`;
    }
    s += `<g class="cap" data-c="${f}"><rect x="${c - 12}" y="-23.5" width="24" height="53" rx="2.5" fill="#000" opacity=".55"/>
      <rect x="${c - 11.5}" y="-26" width="23" height="52" rx="2" fill="url(#dknob)" stroke="#262626" stroke-width=".7"/><rect x="${c - 11.5}" y="-26" width="23" height="52" rx="2" fill="url(#dknobx)"/>
      <rect x="${c - 10.6}" y="-25.3" width="21.2" height="1.1" rx=".55" fill="#f2f2f2" opacity=".75"/><path d="M${c - 10} -18.6H${c + 10}" stroke="#e0e0e0" stroke-width=".5" opacity=".45"/>
      <path d="M${c - 9} -.6H${c + 9}" stroke="#353535" stroke-width="1"/><path d="M${c - 9} .6H${c + 9}" stroke="#9a9a9a" stroke-width=".5" opacity=".6"/></g>`;
    s += `<rect class="dz" data-dz="${f}" x="${c - 25}" y="${SL_Y - 10}" width="50" height="${SL_H + 20}" fill="transparent"/>`;
    s += `<g class="mbg" data-mb="${f}"><title class="mbt"></title><rect class="mbl" x="${c - 23}" y="276" width="46" height="28" rx="3.5" fill="none" stroke-width="3" filter="url(#dgl)" opacity="0"/>
      <rect class="mb" x="${c - 23}" y="276" width="46" height="28" rx="3.5" stroke-width="1.4"/>
      <path class="mbi" d="M${c - 6} 288h2.4l3.2-2.8v9.6l-3.2-2.8h-2.4z"/><path class="mbx" d="M${c + 1.6} 288l4 4M${c + 5.6} 288l-4 4" fill="none" stroke-width="1.3" stroke-linecap="round"/></g></g>`;
  }
  s += `<g class="hit" data-t="bleep"><rect class="hl" x="68" y="308.5" width="53" height="34" rx="5" fill="none"/><rect class="bll" x="71.5" y="312" width="46" height="27" rx="3.5" fill="none" stroke-width="3" filter="url(#dgl)" opacity="0"/><rect class="bl" x="71.5" y="312" width="46" height="27" rx="3.5" stroke-width="1.4"/><text class="blt" x="94.5" y="328.3" text-anchor="middle" font-size="8.4" font-family="Arial,Segoe UI" font-weight="700" direction="ltr">!@#$?*</text></g>`;
  s += `<g class="hit cgh" data-t="cough"><rect class="hl" x="177.5" y="308.5" width="53" height="34" rx="5" fill="none"/><rect class="cbl" x="181" y="312" width="46" height="27" rx="3.5" fill="none" stroke-width="3" filter="url(#dgl)" opacity="0"/><rect class="cb" x="181" y="312" width="46" height="27" rx="3.5" stroke-width="1.4"/><g class="cic" transform="translate(196.8 318.3) scale(.6)" fill="none" stroke-width="2.3" stroke-linecap="round" stroke-linejoin="round">${I.micoff}</g></g>`;
  return s + dkMarks([...[0, 1, 2, 3].map(f => [DCX(f), 290]), [94.5, 325.5], [204, 325.5]], 19) + '</svg>';
}
// «ستريم ديك» شغال: أيقونة اللي يفتحه الزر مكان علامته. ما تاخذ الماوس من الزر
const dkMarks = (at, z) => at.map(([x, y], i) => `<g class="dkm" data-dk="${i}" transform="translate(${x - z / 2} ${y - z / 2}) scale(${z / 24})"></g>`).join('');
// ---------- صورة الجهاز الكبير (الجوإكس إل آر الكامل) ----------
const MINIG = { y: SL_Y, h: SL_H, m: 10 }, FULLG = { y: 250, h: 285, m: 22 };
let lastFull = /[#&]at=smp\b/.test(location.hash); // آخر صفحة كانت السامبلر = مكسر كبير
function devFull() { if (D && D.conn) lastFull = D.mini === false; return lastFull; }
const FCX = f => 125.5 + f * 113.7;
// الدواليب في الصورة: رقمه ومكانه
const DIALS = [[2, 760, 160], [0, 958, 160], [3, 760, 322], [1, 958, 322]];
const arcP = (x, y, v, r) => { const a = (135 + 270 * v) * Math.PI / 180; return (x + r * Math.cos(a)).toFixed(1) + ' ' + (y + r * Math.sin(a)).toFixed(1); };
const arc = (x, y, a, b) => `M${arcP(x, y, a, 50)}A50 50 0 ${b - a > 2 / 3 ? 1 : 0} 1 ${arcP(x, y, b, 50)}`;
function poly(pts) { return 'M' + pts.map(p => p.join(' ')).join('L') + 'Z'; }
function fullSvg(cur) {
  // زر يتلون: i = رقمه، d = شكله، hl = إطار الاختيار
  const X = (i, d, tx, ty, fs) => `<g class="hit xb" data-t="x${i}" data-x="${i}"><title></title><path class="hl" d="${d}" fill="none" style="stroke-width:13"/><path class="xl" d="${d}" fill="none" stroke-width="6" stroke-linejoin="round" filter="url(#dgl)" opacity="0"/><path class="xs" d="${d}" stroke-width="3" stroke-linejoin="round"/>${XNAME[i] ? `<text class="xt" x="${tx}" y="${ty + fs * .36}" text-anchor="middle" font-size="${fs}" font-weight="700" font-family="Arial,Segoe UI" direction="ltr">${XNAME[i]}</text>` : ''}</g>`;
  const B = (i, x, y, w, h, fs) => X(i, `M${x + 7} ${y}H${x + w - 7}Q${x + w} ${y} ${x + w} ${y + 7}V${y + h - 7}Q${x + w} ${y + h} ${x + w - 7} ${y + h}H${x + 7}Q${x} ${y + h} ${x} ${y + h - 7}V${y + 7}Q${x} ${y} ${x + 7} ${y}Z`, x + w / 2, y + h / 2, fs);
  let s = `<svg viewBox="0 0 1272 830" preserveAspectRatio="xMidYMid meet"><defs>
    <linearGradient id="dbody" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#2a2a2a"/><stop offset="1" stop-color="#1b1b1b"/></linearGradient>
    <linearGradient id="dface" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#202020"/><stop offset="1" stop-color="#171717"/></linearGradient>
    <linearGradient id="dknob" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#d6d6d6"/><stop offset=".13" stop-color="#ababab"/><stop offset=".14" stop-color="#8e8e8e"/><stop offset=".5" stop-color="#6f6f6f"/><stop offset="1" stop-color="#4a4a4a"/></linearGradient>
    <linearGradient id="dknobx" x1="0" y1="0" x2="1" y2="0"><stop offset="0" stop-color="#000" stop-opacity=".4"/><stop offset=".22" stop-color="#fff" stop-opacity=".06"/><stop offset=".5" stop-color="#fff" stop-opacity=".2"/><stop offset=".78" stop-color="#fff" stop-opacity=".04"/><stop offset="1" stop-color="#000" stop-opacity=".45"/></linearGradient>
    <radialGradient id="denc" cx=".42" cy=".32" r=".75"><stop offset="0" stop-color="#4c4c4c"/><stop offset=".55" stop-color="#232323"/><stop offset="1" stop-color="#121212"/></radialGradient>
    <filter id="dgl" x="-50%" y="-50%" width="200%" height="200%"><feGaussianBlur stdDeviation="5"/></filter>
    <filter id="dgls" x="-50%" y="-50%" width="200%" height="200%"><feGaussianBlur stdDeviation="2.4"/></filter>
    <filter id="dgl2" x="-20%" y="-400%" width="140%" height="900%"><feGaussianBlur stdDeviation="8"/></filter></defs>`;
  // الجسم + الشعار + الخطوط
  s += `<g class="hit" data-t="global"><path class="hl" d="M76 -8H1196L1280 76V750L1238 792H34L-8 750V76Z" fill="none"/>
    <path class="dglow" d="M70 812H1202" stroke-width="10" filter="url(#dgl2)" opacity=".75"/><path class="dline" d="M70 812H1202" stroke-width="4"/>
    <path d="M80 4H1192L1268 80V690L1272 696V744L1232 784H40L0 744V696L4 690V80Z" fill="url(#dbody)" stroke="#353535" stroke-width="2.5"/>
    <path d="M82 7H1190" stroke="rgba(255,255,255,.1)" stroke-width="2"/>
    <rect x="80" y="750" width="1112" height="34" fill="#0d0d0d"/>
    <path d="M4 700H30V738H4ZM1268 700H1242V738H1268Z" fill="#101010"/>
    <path d="M92 20H1180L1252 92V688L1198 742H74L20 688V92Z" fill="url(#dface)" stroke="#0c0c0c" stroke-width="3"/>
    <path d="M93 23H1179L1249 93V687L1197 739H75L23 687V93Z" fill="none" stroke="rgba(255,255,255,.05)" stroke-width="2"/>
    <path d="M549 85V405L570 427H1018L1040 449V700L1060 721H1155M570 427L549 449V700L528 721H125M549 700L570 721H1018L1040 700M1040 449L1062 427H1188" fill="none" stroke="#3d3d3d" stroke-width="2.2"/>
    <g font-size="17" fill="#525252" font-family="Arial,Segoe UI" text-anchor="middle" direction="ltr"><text x="330" y="714">Mixer</text><text x="858" y="420">Effects</text><text x="858" y="714">Sampler</text></g>
    <g fill="none" stroke="#d4d4d4" stroke-width="4.2" stroke-linecap="round" stroke-linejoin="round" transform="translate(567.7 -15) scale(1.9)"><path d="M115 33.5V32Q115 30 113 30H99Q97 30 97 32V48Q97 50 99 50H113Q115 50 115 48V41H107"/><path d="M122 30H136Q138 30 138 32V48Q138 50 136 50H122Q120 50 120 48V32Q120 30 122 30Z"/><path d="M167 30V50H181"/><path d="M186 50V30H199Q203 30 203 34V36Q203 40 199 40H186M196 40L203 50"/><circle cx="142.5" cy="40" r="1.7" fill="#d4d4d4" stroke="none"/>
    <path class="lgg" d="M147 30.5 163 49.5M163 30.5 147 49.5" stroke-width="4" filter="url(#dgls)" opacity=".7"/><path class="lg" d="M147 30.5 163 49.5M163 30.5 147 49.5" stroke-width="3"/></g>`;
  // أزرار المؤثرات الستة + العجلات الأربع + أزرار الصوت
  for (let i = 0; i < 6; i++) s += B(i, 566, 76 + i * 54, 110, 40, 18);
  DIALS.forEach(([d, x, y]) => {
    const n = DNAME[d];
    s += `<g class="hit dlg" data-t="d${d}" data-d="${d}"><title></title><circle class="hl" cx="${x}" cy="${y}" r="62" fill="none"/><circle cx="${x}" cy="${y}" r="58" fill="transparent"/><path d="${arc(x, y, 0, 1)}" fill="none" stroke="#232323" stroke-width="12"/><path class="enb" d="${arc(x, y, 0, 1)}" fill="none" stroke-width="7" stroke-linecap="round"/><path class="enc" fill="none" stroke-width="7" stroke-linecap="round"/>
      <circle cx="${x}" cy="${y + 3}" r="37" fill="#000" opacity=".5"/><circle cx="${x}" cy="${y}" r="36" fill="url(#denc)" stroke="#0a0a0a" stroke-width="2"/><path class="enp" stroke="#e2e2e2" stroke-width="4" stroke-linecap="round"/>
      <text x="${x}" y="${y + 77}" text-anchor="middle" font-size="18" fill="#9a9a9a" font-family="Arial,Segoe UI" direction="ltr">${n}</text></g>`;
  });
  s += B(6, 1070, 83, 118, 47, 17) + B(7, 1070, 156, 118, 47, 17) + B(8, 1070, 229, 118, 47, 17) + B(9, 1070, 302, 118, 78, 20);
  // السامبلر
  s += B(10, 580, 472, 66, 48, 19) + B(11, 580, 545, 66, 48, 19) + B(12, 580, 617, 66, 48, 19);
  [[[702, 450], [843, 450], [843, 512], [785, 512], [785, 555], [702, 555]], [[868, 450], [1010, 450], [1010, 555], [932, 555], [932, 512], [868, 512]],
   [[702, 580], [778, 580], [778, 622], [843, 622], [843, 686], [702, 686]], [[932, 580], [1010, 580], [1010, 686], [868, 686], [868, 622], [932, 622]]]
    .forEach((p, i) => { s += X(13 + i, poly(p), 0, 0, 0); });
  s += B(17, 806, 536, 100, 64, 18);
  // الفيدرات
  for (let f = 0; f < 4; f++) {
    const fd = S.faders[f], c = FCX(f), sx = c - 48.5;
    s += `<g class="hit fdr${f === cur ? ' cur' : ''}" data-t="f${f}" data-f="${f}"><rect class="hl" x="${c - 56}" y="98" width="112" height="604" rx="9" fill="none"/>`;
    s += `<g class="hit scg" data-t="s${f}"><rect class="hl" x="${sx - 4}" y="104" width="105" height="66" rx="6" fill="none"/><rect x="${sx}" y="108" width="97" height="58" rx="4" fill="#0a0a0a" stroke="#353535" stroke-width="2"/><rect class="scb" data-s="${f}" x="${sx + 5}" y="113" width="87" height="48" rx="2" fill="#dcdcdc"/>`;
    s += `<g transform="translate(${c - 9} 119) scale(.75)" fill="none" stroke="#151515" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round">${I[CHI[fd.ch]]}</g><text x="${c}" y="154" text-anchor="middle" font-size="14" font-weight="700" fill="#151515" font-family="Rx,Segoe UI">${esc(chName(fd.ch))}</text></g>`;
    s += `<rect x="${c - 5.5}" y="226" width="11" height="330" rx="5.5" fill="#070707" stroke="#2c2c2c" stroke-width="1.5"/>`;
    for (let i = 0; i < LED_N; i++) {
      const y = 537.5 - (i + 1) * 20 + 4;
      s += `<rect data-l="${f}-${i}" x="${c - 46}" y="${y}" width="16" height="12" rx="2" fill="#232323"/><rect data-l="${f}-${i}" x="${c + 30}" y="${y}" width="16" height="12" rx="2" fill="#232323"/>`;
    }
    s += `<g class="cap" data-c="${f}"><rect x="${c - 25}" y="-46" width="50" height="102" rx="5" fill="#000" opacity=".55"/>
      <rect x="${c - 24}" y="-50" width="48" height="100" rx="4" fill="url(#dknob)" stroke="#262626" stroke-width="1.5"/><rect x="${c - 24}" y="-50" width="48" height="100" rx="4" fill="url(#dknobx)"/>
      <rect x="${c - 22}" y="-48.6" width="44" height="2.2" rx="1.1" fill="#f2f2f2" opacity=".75"/><path d="M${c - 21} -36H${c + 21}" stroke="#e0e0e0" stroke-width="1" opacity=".45"/>
      <path d="M${c - 19} -1.2H${c + 19}" stroke="#353535" stroke-width="2"/><path d="M${c - 19} 1.2H${c + 19}" stroke="#9a9a9a" stroke-width="1" opacity=".6"/></g>`;
    s += `<rect class="dz" data-dz="${f}" x="${c - 52}" y="${FULLG.y - FULLG.m}" width="104" height="${FULLG.h + 2 * FULLG.m}" fill="transparent"/>`;
    s += `<g class="mbg" data-mb="${f}"><title class="mbt"></title><rect class="mbl" x="${c - 46}" y="637" width="92" height="53" rx="7" fill="none" stroke-width="6" filter="url(#dgl)" opacity="0"/>
      <rect class="mb" x="${c - 46}" y="637" width="92" height="53" rx="7" stroke-width="3"/>
      <g transform="translate(${c - 1} 663.5) scale(2.1)"><path class="mbi" d="M-6 -2h2.4l3.2-2.8v9.6l-3.2-2.8h-2.4z"/><path class="mbx" d="M1.6 -2l4 4M5.6 -2l-4 4" fill="none" stroke-width="1.3" stroke-linecap="round"/></g></g></g>`;
  }
  // التنقيط + الكتم
  s += `<g class="hit" data-t="bleep"><rect class="hl" x="1062" y="442" width="134" height="90" rx="11" fill="none"/><rect class="bll" x="1070" y="450" width="118" height="74" rx="8" fill="none" stroke-width="6" filter="url(#dgl)" opacity="0"/><rect class="bl" x="1070" y="450" width="118" height="74" rx="8" stroke-width="3"/><text class="blt" x="1129" y="494" text-anchor="middle" font-size="20" font-family="Arial,Segoe UI" font-weight="700" direction="ltr">!@#$?*</text></g>`;
  const cp = 'M1078 549H1180Q1188 549 1188 557V641L1143 686H1078Q1070 686 1070 678V557Q1070 549 1078 549Z';
  s += `<g class="hit cgh" data-t="cough"><path class="hl" d="M1074 541H1184Q1196 541 1196 553V645L1147 694H1074Q1062 694 1062 682V553Q1062 541 1074 541Z" fill="none"/><path class="cbl" d="${cp}" fill="none" stroke-width="6" filter="url(#dgl)" opacity="0"/><path class="cb" d="${cp}" stroke-width="3"/><g class="cic" transform="translate(1109 597) scale(1.65)" fill="none" stroke-width="2.3" stroke-linecap="round" stroke-linejoin="round">${I.micoff}</g></g>`;
  return s + dkMarks([...[0, 1, 2, 3].map(f => [FCX(f) - 1, 663.5]), [1129, 487], [1129, 614]], 38) + '</svg>';
}
// ---------- الفيقرات ----------
// شخصية فوق سن كل صوت، في صورة الجهاز وفي سلايدات «الميكسر». مطفية لين يشغّلها
const figSel = () => C.figs && C.figs.length === FIGS.first.length ? C.figs : FIGS.first;
const figOf = ch => C.fig_on ? FIGS.by[figSel()[ch]] : undefined;
const figSize = (x, h, w) => { const k = Math.min(h / 288, w / x[1]); return [x[1] * k, 288 * k]; };
// مسكها من الفيقرة نفسها: السن يمشي مع اليد وما ينط لمكان الماوس
const onFig = (n, e) => { if (!n) return false; const r = n.getBoundingClientRect(); return e.clientX >= r.left && e.clientX <= r.right && e.clientY >= r.top && e.clientY <= r.bottom; };
function figCap(sv, f, full) {
  const g = $(`[data-c="${f}"]`, sv), x = figOf(S.faders[f].ch), old = $('.fig', g), nm = $('.fnm', g.parentNode);
  if (old) old.remove();
  if (nm) nm.setAttribute('y', x ? 266.5 : 68.5); // اسم الصوت تحت السلايد عشان ما تغطيه
  if (!x) return null;
  const n = document.createElementNS('http://www.w3.org/2000/svg', 'image'), c = full ? FCX(f) : DCX(f), [w, h] = full ? figSize(x, 104, 106) : figSize(x, 62, 54);
  for (const [k, v] of Object.entries({ class: 'fig', href: `fig/${x[0]}.webp`, x: c - w / 2, y: (full ? 34 : 12) - h, width: w, height: h })) n.setAttribute(k, v);
  g.appendChild(n);
  return n;
}
function figPaint() { $$('.dv svg').forEach(s => s._fig && s._fig()); $$('.strip').forEach(s => s._fig && s._fig()); }
let figTab = 0;
function figPop(a) {
  if (popEl && popEl.classList.contains('fgp')) return closePop();
  closePop();
  let ch = S.faders[mxF].ch;
  const p = el(`<div class="skp fgp"><div class="skh"><b>${esc(t('figs'))}</b><small>${esc(t('figs_n'))}</small></div><div class="fgc">${IN_CH.concat(OUT_CH).map(i => `<button data-i="${i}">${esc((T().chs || T().ch)[i])}</button>`).join('')}</div><div class="fgt"></div><div class="fgg"></div></div>`);
  const g = $('.fgg', p);
  const upd = () => {
    $$('.fgc button', p).forEach(b => b.classList.toggle('on', +b.dataset.i === ch));
    $$('.fgk', g).forEach(b => b.classList.toggle('on', !!C.fig_on && (figSel()[ch] || '') === b.dataset.k));
  };
  const list = () => {
    g.innerHTML = `<button class="fgk no" data-k=""><i></i><span>${esc(t('fig_none'))}</span></button>` + FIGS.filter(f => !!f[4] === !!figTab).map(f => `<button class="fgk" data-k="${f[0]}"><img src="fig/${f[0]}.webp" loading="lazy" draggable="false" alt=""><span>${esc(isRtl() ? f[2] : f[3])}</span></button>`).join('');
    $$('.fgk', g).forEach(b => b.onclick = () => { const v = [...figSel()]; v[ch] = b.dataset.k; setCfg('figs', v); if (!C.fig_on) setCfg('fig_on', true); figPaint(); sync(); upd(); });
    g.scrollTop = 0; upd();
  };
  $('.skh', p).appendChild(swt(() => !!C.fig_on, v => { setCfg('fig_on', v); figPaint(); upd(); }));
  $('.fgt', p).appendChild(seg([[0, t('fig_known')], [1, t('fig_own')]], () => figTab, v => { figTab = v; list(); }, true));
  $$('.fgc button', p).forEach(b => b.onclick = () => { ch = +b.dataset.i; upd(); });
  $('#pop').appendChild(p); list();
  // بعيد عن المكسر عشان يشوف الفيقرة وهي تتركب
  const r = a.getBoundingClientRect(), left = r.left + r.width / 2 > innerWidth / 2;
  p.style.left = (left ? 12 : innerWidth - p.offsetWidth - 12) + 'px'; p.style.top = '50px';
  popEl = p; p._src = a;
  setTimeout(() => document.addEventListener('pointerdown', outside, true));
}
function devSvg(holder) {
  const pick = page === 'light', cur = page === 'mixer' ? mxF : -1, full = devFull(), G = full ? FULLG : MINIG;
  holder.classList.toggle('pick', pick); holder.classList.toggle('full', full);
  holder.innerHTML = full ? fullSvg(cur) : miniSvg(cur);
  const sv = holder.firstElementChild;
  if (pick) {
    sv.onclick = e => { const h = e.target.closest('[data-t]'), x = e.clientX, y = e.clientY; if (h && LT !== h.dataset.t) { LT = h.dataset.t; render(false, true); } const s2 = $('.dv svg'); if (s2 && s2._recol) s2._recol({ clientX: x, clientY: y, preventDefault() { } }); };
    const sel = LT === 'fall' ? ['f0', 'f1', 'f2', 'f3'] : LT === 'dall' || LT === 'sall' ? [0, 1, 2, 3].map(i => LT[0] + i) : LT.startsWith('xg') ? Array.from({ length: XG[+LT[2]][1] - XG[+LT[2]][0] }, (_, i) => 'x' + (XG[+LT[2]][0] + i)) : [LT];
    $$('[data-t]', sv).forEach(g => g.classList.toggle('sel', sel.includes(g.dataset.t)));
  } else {
    // سحب الفيدرات من الصورة
    const grab = (n, z, f) => {
      let drag = false, off = 0;
      const at = e => { const r = z.getBoundingClientRect(), k = r.height / (G.h + 2 * G.m); return (r.bottom - G.m * k - e.clientY) / (G.h * k) * 255; };
      n.onpointerdown = e => { if (e.button) return; drag = true; cap(n, e); holder.classList.add('dragging'); const ch = S.faders[f].ch; off = onFig($(`[data-c="${f}"] .fig`, sv), e) ? at(e) - S.vol[ch] : 0; setVol(ch, at(e) - off); };
      n.onpointermove = e => { if (drag) setVol(S.faders[f].ch, at(e) - off); };
      n.onpointerup = n.onpointercancel = () => { drag = false; holder.classList.remove('dragging'); };
      n.onwheel = e => { e.preventDefault(); const ch = S.faders[f].ch; setVol(ch, S.vol[ch] + (e.deltaY < 0 ? 5 : -5)); };
    };
    $$('.dz', sv).forEach(z => grab(z, z, +z.dataset.dz));
    // الفيقرة تنمسك من أي مكان فيها، حتى لو طلعت فوق السلايد
    sv._fig = () => { for (let f = 0; f < 4; f++) { const n = figCap(sv, f, full); if (n) grab(n, $(`[data-dz="${f}"]`, sv), f); } };
    sv._fig();
    $$('.mbg', sv).forEach(g => muteHold(g, +g.dataset.mb, true));
    onPress($('.cgh', sv), () => dkOn(5) ? dkHit(5) : toggleCough());
    onPress($('.hit[data-t="bleep"]', sv), () => { if (dkOn(4)) dkHit(4); });
    // أزرار الكبير ودواليبه تشتغل من الصورة
    $$('.xb', sv).forEach(g => {
      const i = +g.dataset.x, p = i - 13;
      // «يوقف لما تتركه»: يشتغل طول ما الماوس ماسكه
      const hold = () => p >= 0 && p < 4 && !S.clr && [3, 4].includes((S.sb.slots[padSlot(p)] || {}).mode) && (S.sb.slots[padSlot(p)] || {}).file;
      let held = false;
      g.onpointerdown = e => {
        if (e.button || !hold()) return;
        held = true;
        post({ t: 'hw', k: 'pad', v: p, h: true });
        // الصورة ممكن تنرسم من جديد وهو ماسك، فنسمع الترك من النافذة كلها
        const evs = ['pointerup', 'pointercancel', 'blur'], up = e => { if (e.type === 'blur' && e.target !== window) return; evs.forEach(n => removeEventListener(n, up, true)); post({ t: 'hw', k: 'padup', v: p }); };
        evs.forEach(n => addEventListener(n, up, true));
        if (page === 'smp') PADN(p);
      };
      g.onclick = () => { if (held) { held = false; return; } exPress(i); };
    });
    $$('.dlg', sv).forEach(g => {
      const i = +g.dataset.d; let y0 = null, v0 = 0;
      g.onpointerdown = e => { if (e.button) return; y0 = e.clientY; v0 = dialGet(i); cap(g, e); };
      g.onpointermove = e => { if (y0 !== null) { const m = dialMax(i); dialSet(i, v0 + (y0 - e.clientY) / 110 * (i < 2 ? 2 * m : m)); } };
      g.onpointerup = g.onpointercancel = () => { y0 = null; };
      g.onwheel = e => { e.preventDefault(); dialSet(i, dialGet(i) + (e.deltaY < 0 ? 1 : -1)); };
      g.ondblclick = () => dialSet(i, 0);
    });
  }
  // لون الزر: مضيء = اللون الأول، مطفي = حسب نوع الإطفاء
  const bc = (on, offs, c1, c2) => '#' + (on ? c1 : offs === 1 ? c2 : mix('0b0b0b', offs === 2 ? c2 : c1, .58));
  const paint = (box, glow, col, on, inks, strokes) => {
    box.setAttribute('stroke', col); box.setAttribute('fill', '#' + mix('070707', col.slice(1), on ? .26 : .05));
    glow.setAttribute('stroke', col); glow.setAttribute('opacity', on ? .75 : 0);
    inks.forEach(x => x.setAttribute('fill', col)); strokes.forEach(x => x.setAttribute('stroke', col));
  };
  const draw = () => {
    if (!sv.isConnected) return;
    const L = lightNow();
    dkDraw(sv);
    for (let f = 0; f < 4; f++) {
      const fd = { ...S.faders[f], ...L.f[f] }, v = S.vol[fd.ch] / 255;
      $(`[data-c="${f}"]`, sv).style.transform = `translateY(${(G.y + G.h * (1 - v)).toFixed(1)}px)`;
      const on = fd.muted || fd.all, g = $(`[data-mb="${f}"]`, sv);
      paint($('.mb', g), $('.mbl', g), bc(on, fd.offs, fd.on, fd.off), on, [$('.mbi', g)], [$('.mbx', g)]);
      g.classList.toggle('blinkr', !!fd.all && C.anim);
      $('.mbt', g).textContent = dkOn(f) ? dkName(S.deck.keys[f]) : fd.all ? t('muted_all') : on ? t('muted') : t('mute');
    }
    $('.dline', sv).setAttribute('stroke', '#' + L.global); $('.dglow', sv).setAttribute('stroke', '#' + L.global);
    $('.lg', sv).setAttribute('stroke', '#' + L.accent); $('.lgg', sv).setAttribute('stroke', '#' + L.accent);
    paint($('.bl', sv), $('.bll', sv), bc(S.bleep_on, S.bleep.offs, L.bleep[0], L.bleep[1]), !!S.bleep_on, [$('.blt', sv)], []);
    const cg = S.cough, cOn = cg.on || cg.all;
    paint($('.cb', sv), $('.cbl', sv), bc(cOn, cg.offs, L.cough[0], L.cough[1]), cOn, [], [$('.cic', sv)]);
    $('.cgh', sv).classList.toggle('blinkr', !!cg.all && C.anim);
    if (full && L.x) {
      $$('.scb', sv).forEach(r => r.setAttribute('fill', '#' + mix('e8e8e8', L.s[+r.dataset.s], .55)));
      $$('.xb', sv).forEach(g => {
        const i = +g.dataset.x, st = exState(i), [a, c] = L.x[i], lit = st === 1 || st === 3;
        const tx = $('.xt', g);
        paint($('.xs', g), $('.xl', g), '#' + (lit ? a : st === 0 ? c : mix('0b0b0b', st === 4 ? c : a, .58)), lit, tx ? [tx] : [], []);
        g.classList.toggle('blinkr', st === 3 && C.anim);
        const n = exTitle(i), ti = $('title', g); if (ti.textContent !== n) ti.textContent = n;
      });
      DIALS.forEach(([d, x, y]) => {
        const g = $(`[data-d="${d}"]`, sv), m = dialMax(d), v = d < 2 ? (clamp(dialGet(d), -m, m) + m) / (2 * m) : clamp(dialGet(d), 0, m) / m;
        $('.enb', g).setAttribute('stroke', '#' + mix('232323', L.d[d][0], .5));
        const en = $('.enc', g), [a, b] = d < 2 ? [Math.min(v, .5), Math.max(v, .5)] : [0, v];
        en.setAttribute('d', arc(x, y, a, Math.max(b, a + .002))); en.setAttribute('stroke', '#' + L.d[d][1]);
        $('.enp', g).setAttribute('d', `M${x} ${y}L${arcP(x, y, v, 27)}`);
        const n = T().dials[d] + ' ' + dialTxt(d, dialGet(d)), ti = $('title', g); if (ti.textContent !== n) ti.textContent = n;
      });
    }
    leds(sv, L);
  };
  sv._draw = draw;
  bind(draw);
  // اضغط على أي جزء = غيّر لونه (صفحة الإضاءة بالضغط، باقي الصفحات بالزر اليمين)
  const recol = e => {
    const pt = partAt(e, sv);
    if (!pt) return false;
    e.preventDefault();
    const a = pickAnchor(e.clientX, e.clientY);
    closePop();
    picker(a, () => getL(pt), col => { setL(pt, col); later('l' + pt, { t: 'light', k: pt, v: col }); syncSoon(); });
    return true;
  };
  sv.addEventListener('contextmenu', e => { if (!pick) recol(e); });
  if (pick) sv._recol = recol;
}
// يعرف أي جزء من الجهاز تحت الماوس ويرجع مفتاح لونه
function partAt(e, sv) {
  const els = document.elementsFromPoint(e.clientX, e.clientY).filter(x => sv.contains(x));
  const lg = $('.lg', sv), lr = lg && lg.getBoundingClientRect();
  if (lr && e.clientX >= lr.left - 6 && e.clientX <= lr.right + 6 && e.clientY >= lr.top - 6 && e.clientY <= lr.bottom + 6) return 'accent';
  for (const x of els) {
    if (x.dataset && x.dataset.s) return 'scr.' + x.dataset.s;
    const xb = x.closest && x.closest('.xb');
    if (xb) { const i = +xb.dataset.x, st = exState(i); return `ex.${i}.${st === 0 || st === 4 ? 'off' : 'on'}`; }
    const dl = x.closest && x.closest('.dlg');
    if (dl) return 'dial.' + dl.dataset.d;
    if (x.closest && x.closest('.scg')) return 'scr.' + x.closest('.scg').dataset.t[1];
    if (x.dataset && x.dataset.l) { const [f, i] = x.dataset.l.split('-').map(Number); return `fader.${f}.${i >= LED_N / 2 ? 'top' : 'bottom'}`; }
    const mb = x.closest && x.closest('.mbg');
    if (mb) { const f = +mb.dataset.mb, fd = S.faders[f]; return `fader.${f}.${fd.muted || fd.all || fd.offs !== 1 ? 'on' : 'off'}`; }
    const g = x.closest && x.closest('[data-t]');
    if (!g) continue;
    const tt = g.dataset.t;
    if (tt === 'bleep') return `bleep.${S.bleep_on || S.bleep.offs !== 1 ? 'on' : 'off'}`;
    if (tt === 'cough') { const cg = S.cough; return `cough.${cg.on || cg.all || cg.offs !== 1 ? 'on' : 'off'}`; }
    if (tt === 'global') return 'global';
    if (tt[0] === 'f') {
      const f = +tt.slice(1), cp = $(`[data-c="${f}"]`, sv), r = cp && cp.getBoundingClientRect();
      return `fader.${f}.${r && e.clientY < r.top + r.height / 2 ? 'top' : 'bottom'}`;
    }
  }
  return null;
}
function getL(k) {
  const p = k.split('.');
  if (p[0] === 'fader') return S.faders[+p[1]][p[2]];
  if (['ex', 'exg', 'dial', 'scr'].includes(p[0])) {
    const i = p[0] === 'exg' ? XG[+p[1]][0] : +p[1] || 0, f = S.faders[p[0] === 'ex' || p[0] === 'exg' ? exF(i) : i];
    if (p[0] === 'scr') return S.full.scr[i] || litC(f.top, f.bottom, S.global[0]);
    if (p[0] === 'dial') return S.full.dial[i][1] || litC(f.top, f.bottom, S.global[0]);
    return p[2] === 'off' ? S.full.ex[i].off || f.off : S.full.ex[i].on || litC(f.on, f.top, f.bottom, S.global[0]);
  }
  if (p[0] === 'cough') return p[1] === 'on' ? S.cough.con : S.cough.coff;
  if (p[0] === 'bleep') return S.bleep[p[1]];
  if (p[0] === 'global') return S.global[0];
  return S.accent[0];
}
function pickAnchor(x, y) {
  let a = document.getElementById('panc');
  if (!a) { a = document.createElement('div'); a.id = 'panc'; a.style.cssText = 'position:fixed;width:1px;height:1px;pointer-events:none'; document.body.appendChild(a); }
  a.style.left = x + 'px'; a.style.top = y + 'px';
  return a;
}
function ledCols(fd) {
  const v = S.vol[fd.ch] / 255;
  const dark = fd.all || (fd.muted && (fd.mfn === 0 || [8, 9, 10].includes(fd.ch)));
  const out = [];
  for (let i = 0; i < LED_N; i++) {
    const k = i / (LED_N - 1), below = (i + .5) / LED_N <= v;
    let c = null;
    if (!dark) {
      if (fd.style === 0) c = below ? fd.bottom : fd.top;
      else if (fd.style === 1) c = mix(fd.bottom, fd.top, k);
      else { const lit = v >= (i + .5) / LED_N; c = lit ? mix(fd.bottom, fd.top, k) : (fd.style === 3 ? mix('101214', mix(fd.bottom, fd.top, k), .25) : null); }
    }
    out.push(c);
  }
  return out;
}
function leds(sv, L) {
  if (!S || !sv || !sv.isConnected) return;
  L = L || lightNow();
  if (!sv._L) sv._L = [0, 1, 2, 3].map(f => Array.from({ length: LED_N }, (_, i) => [...sv.querySelectorAll(`[data-l="${f}-${i}"]`)]));
  for (let f = 0; f < 4; f++) {
    ledCols({ ...S.faders[f], ...L.f[f] }).forEach((c, i) => {
      const a = sv._L[f][i], col = c ? '#' + c : '#232323';
      if (a.length && a[0].getAttribute('fill') !== col) a.forEach(x => x.setAttribute('fill', col));
    });
  }
}

// ---------- الميكسر ----------
function micMeter(withGate, vert) {
  const n = el(`<div class="meter ${vert ? 'vm' : ''}"><div class="fl"></div><div class="pk"></div>${withGate ? '<div class="gt"></div>' : ''}</div>`);
  let peak = 0, pt = 0;
  lvs.push(db => {
    const l = clamp((db + 60) / 60, 0, 1);
    const now = performance.now();
    if (l >= peak || now - pt > 1200) { peak = l; pt = now; } else peak = Math.max(l, peak - .006);
    n.style.setProperty('--l', l); n.style.setProperty('--k', peak);
  });
  if (withGate) bind(() => { n.style.setProperty('--g', clamp((S.mic.gate.thr + 60) / 60, 0, 1)); $('.gt', n).style.display = S.mic.gate.on ? '' : 'none'; });
  return n;
}
let mxF = clamp(+(store('mxf') || 0) || 0, 0, 3);
const MX_IN = [0, 5, 7, 4, 2, 1, 3, 6, 8, 9, 10];
function subTabs(cur) {
  const n = el(`<div class="subt"><button data-p="mixer">${esc(t('sub_set'))}</button><button data-p="light">${esc(t('sub_light'))}</button></div>`);
  $$('button', n).forEach(b => { b.classList.toggle('on', b.dataset.p === cur); b.onclick = () => go(b.dataset.p); });
  return n;
}
function pMixer() {
  const root = el('<div class="pg mx"></div>');
  const row = el('<div class="mxrow"></div>');
  // FADERS: اختار الفيدر ثم الصوت اللي عليه
  const fb = el(`<div class="panel box fdb"><div class="ph"><span>${esc(t('bx_faders'))}</span></div><div class="bxi"><div class="sbx"><div class="sbh">${esc(t('bx_channel'))}</div><div class="sbl ch"></div></div><div class="sbx"><div class="sbh">${esc(t('bx_input'))}</div><div class="sbl in"></div></div></div></div>`);
  const pickF = f => { if (f === mxF) return; mxF = f; store('mxf', f); render(false, true); };
  for (let f = 0; f < 4; f++) {
    const b = el(`<button class="li"><span>${esc(t('fader'))} ${f + 1}</span><em></em></button>`);
    b.classList.toggle('on', f === mxF);
    b.onclick = () => pickF(f);
    bind(() => { const ch = S.faders[f].ch; if (b.dataset.ch !== String(ch)) { b.dataset.ch = ch; $('em', b).innerHTML = ic(CHI[ch]); b.title = chName(ch); } });
    $('.sbl.ch', fb).appendChild(b);
  }
  MX_IN.forEach(ch => {
    const b = el(`<button class="li"><span>${esc(chName(ch))}</span><em></em></button>`);
    b.onclick = () => { if (S.faders[mxF].ch !== ch) post({ t: 'assign', f: mxF, ch }); };
    bind(() => {
      const on = S.faders[mxF].ch === ch, o = fader(ch);
      b.classList.toggle('on', on);
      $('em', b).textContent = o >= 0 && !on ? String(o + 1) : '';
    });
    $('.sbl.in', fb).appendChild(b);
  });
  // MUTE: وش يسوي زر الكتم للفيدر المختار
  const mb = el(`<div class="panel box mub"><div class="ph"><span>${esc(t('bx_mute'))}</span></div><div class="sbx"><div class="sbh">${esc(t('bx_option'))}</div><div class="sbl"></div><button class="bigm"><i class="hold"></i><span class="mi"></span><span class="ml"></span></button></div></div>`);
  const ol = $('.sbl', mb);
  T().mfn.forEach((l, i) => {
    if (i >= 5 && !S.mix2) return;
    const b = el(`<button class="li"><span>${esc(l)}</span></button>`);
    b.onclick = () => { S.faders[mxF].mfn = i; post({ t: 'mutefn', f: mxF, v: i }); syncSoon(); };
    bind(() => { const noR = [8, 9, 10].includes(S.faders[mxF].ch); b.disabled = noR && i > 0; b.classList.toggle('on', (noR ? 0 : S.faders[mxF].mfn) === i); });
    ol.appendChild(b);
  });
  const bm = $('.bigm', mb);
  bind(() => { bm.title = [8, 9, 10].includes(S.faders[mxF].ch) ? t('mfn_na') : t('hold_h'); });
  muteHold(bm, mxF);
  bind(() => {
    const x = S.faders[mxF], m = x.muted || x.all, ch = x.ch;
    bm.classList.toggle('on', m); bm.classList.toggle('all', !!x.all);
    $('.mi', bm).innerHTML = ic(m ? (ch === 0 ? 'micoff' : 'volx') : (ch === 0 ? 'mic' : 'vol'));
    $('.ml', bm).textContent = x.all ? t('muted_all') : m ? t('muted') : t('mute_now');
  });
  // MIXER: كل القنوات
  const xb = el(`<div class="panel box mxb"><div class="ph"><span>${esc(t('bx_mixer'))}</span><button class="btn sm fgo" data-popsrc title="${esc(t('figs_n'))}">${ic('fig')}${esc(t('figs'))}</button></div><div class="strips"></div></div>`);
  $('.fgo', xb).onclick = e => figPop(e.currentTarget);
  const grp = (cls, list) => { const g = el(`<div class="grp gr ${cls}"></div>`); list.forEach(ch => g.appendChild(strip(ch))); return g; };
  const sts = $('.strips', xb);
  sts.append(grp('gi', IN_CH), grp('go', OUT_CH));
  sts.onwheel = e => { if (e.target.closest('.vsl') || sts.scrollWidth <= sts.clientWidth) return; e.preventDefault(); sts.scrollBy({ left: (isRtl() ? -1 : 1) * (e.deltaY || e.deltaX) }); };
  row.append(fb, mb, xb);
  root.append(row, appsBox());
  return root;
}
// البرامج تحت القنوات: اسحب البرنامج لأي قناة (تحت أو على شريطها فوق) وينتقل صوته لها
let AP = { cols: [], apps: [] }, apOn = false, apDrag = false;
const AIC = {};
// المكسر الصغير: شات وميوزك وسيستم بس. الكبير: كل القنوات
const apCols = () => devFull() ? AP.cols : AP.cols.filter(c => [5, 7, 3].includes(c));
function appsLook() { const v = page === 'mixer'; if (v !== apOn) { apOn = v; post({ t: 'apps', on: v }); } }
function appsBox() {
  const n = el(`<div class="panel apx"><div class="apt"><span>${esc(t('bx_apps'))}</span></div><div class="apw"></div></div>`);
  appsPaint($('.apw', n));
  return n;
}
function appsPaint(w = $('.apw')) {
  if (!w || apDrag) return;
  w.replaceChildren(...apCols().map(ch => {
    const c = el(`<div class="sbx" data-apch="${ch}"><div class="sbh">${ic(CHI[ch])}<span>${esc((T().chs || T().ch)[ch])}</span></div><div class="apl"></div></div>`);
    AP.apps.filter(a => a.c.includes(ch)).forEach(a => $('.apl', c).appendChild(appChip(a, ch)));
    return c;
  }));
}
function appChip(a, ch) {
  const n = el(`<div class="apc" title="${esc(a.n)}">${AIC[a.i] ? `<img src="${AIC[a.i]}" alt="" draggable="false">` : `<b>${esc(a.n.slice(0, 1))}</b>`}<span>${esc(a.n)}</span></div>`);
  n.onmousedown = e => e.preventDefault(); // بدونها المتصفح يحرك الصفحة وقت السحب
  n.onpointerdown = e => {
    if (e.button || apDrag) return;
    e.preventDefault(); cap(n, e); apDrag = true;
    const r = n.getBoundingClientRect(), dx = e.clientX - r.left, dy = e.clientY - r.top;
    let g = null, over = null;
    const aim = o => { if (o === over) return; if (over) over.classList.remove('ov'); over = o; if (o) o.classList.add('ov'); };
    const key = k => { if (k.key === 'Escape') end(false); };
    const end = ok => {
      n.onpointermove = n.onpointerup = n.onpointercancel = n.onlostpointercapture = null;
      window.removeEventListener('keydown', key, true);
      const to = ok && over ? +over.dataset.apch : ch;
      aim(null); if (g) g.remove();
      document.body.classList.remove('apdrag'); apDrag = false;
      if (to !== ch) { a.c = [to]; post({ t: 'appmove', i: a.i, ch: to }); }
      appsPaint();
    };
    const move = m => {
      if (!g) {
        if (Math.hypot(m.clientX - e.clientX, m.clientY - e.clientY) < 5) return;
        g = n.cloneNode(true); g.classList.add('gh'); g.style.width = r.width + 'px';
        document.body.appendChild(g); document.body.classList.add('apdrag'); n.classList.add('src');
      }
      g.style.transform = `translate(${m.clientX - dx}px,${m.clientY - dy}px)`;
      const o = document.elementFromPoint(m.clientX, m.clientY), c = o && o.closest('[data-apch]');
      aim(c && apCols().includes(+c.dataset.apch) ? c : null);
    };
    n.onpointermove = move;
    n.onpointerup = u => { move(u); end(true); };
    n.onpointercancel = n.onlostpointercapture = () => end(false);
    window.addEventListener('keydown', key, true);
  };
  return n;
}
window.APPS = (d, icons) => { Object.assign(AIC, icons); AP = d; appsPaint(); };
function strip(ch) {
  const f = fader(ch);
  const n = el(`<div class="strip ${f >= 0 ? 'onf' : ''}" data-apch="${ch}"><div class="shd" title="${esc(chName(ch))}">${f >= 0 ? `<i class="fb" title="${esc(t('fader') + ' ' + (f + 1))}">${f + 1}</i>` : ''}<span>${esc((T().chs || T().ch)[ch])}</span></div>
    <div class="vsl" tabindex="0"><div class="tr"><div class="fl"></div>${ch === 0 ? '<div class="lv"></div>' : ''}</div><div class="th"></div></div>
    <div class="svb"><button class="pm dn" title="−">${ic('minus')}</button><div class="sv"></div><button class="pm up" title="+">${ic('plus')}</button></div></div>`);
  const vf = $('.vsl', n), vv = $('.sv', n);
  let drag = false, cur = -1, off = 0;
  const show = v => { vf.style.setProperty('--p', v / 255); vv.textContent = pct(v) + ' %'; };
  // مع الفيقرة يبدأ السلايد أنزل شوي عشان ما تغطي الاسم فوقه
  const top = () => figOf(ch) ? 34 : 10;
  const at = e => { const r = vf.getBoundingClientRect(); return (r.bottom - 10 - e.clientY) / (r.height - 10 - top()) * 255; };
  n._fig = () => {
    const x = figOf(ch), h = $('.th', n);
    vf.style.setProperty('--pt', top() + 'px'); vf.classList.toggle('figd', !!x);
    if (x) { const [w, hh] = figSize(x, 58, 62); h.innerHTML = `<img class="fig" src="fig/${x[0]}.webp" draggable="false" alt="" style="width:${w}px;height:${hh}px;left:${9 - w / 2}px;top:${27 - hh}px">`; } else h.innerHTML = '';
  };
  n._fig();
  const put = v => { v = clamp(Math.round(v), 0, 255); if (v === cur) return; cur = v; show(v); setVol(ch, v); };
  vf.onpointerdown = e => { drag = true; cap(vf, e); vf.classList.add('drag'); off = onFig($('.fig', vf), e) ? at(e) - cur : 0; put(at(e) - off); };
  vf.onpointermove = e => { if (drag) put(at(e) - off); };
  vf.onpointerup = vf.onpointercancel = () => { drag = false; vf.classList.remove('drag'); };
  vf.onwheel = e => { e.preventDefault(); put(cur + (e.deltaY < 0 ? 5 : -5)); };
  vf.onkeydown = e => { const d = { ArrowUp: 5, ArrowRight: 5, ArrowDown: -5, ArrowLeft: -5, PageUp: 25, PageDown: -25 }[e.key]; if (d) { e.preventDefault(); put(cur + d); } };
  rep($('.up', n), () => setVol(ch, S.vol[ch] + stepV()));
  rep($('.dn', n), () => setVol(ch, S.vol[ch] - stepV()));
  if (ch === 0) lvs.push(db => vf.style.setProperty('--l', clamp((db + 60) / 60, 0, 1)));
  if (f >= 0) bind(() => { const x = S.faders[f], fn = [8, 9, 10].includes(ch) ? 0 : x.mfn; n.classList.toggle('muted', !!(x.all || (x.muted && fn === 0))); });
  bind(() => {
    const v = S.vol[ch];
    if (!drag && v !== cur) { if (C.anim && cur >= 0 && Math.abs(v - cur) > 30) { vf.classList.add('anim'); setTimeout(() => vf.classList.remove('anim'), 450); } cur = v; show(v); }
  });
  return n;
}

// ---------- التوجيه ----------
function pRoute() {
  const root = el('<div class="pg rt2"></div>');
  // نفس ترتيب البرنامج الرسمي: المداخل فوق، المخارج على الجنب
  const rows = [0, 1, ...(S.mix2 ? [5] : []), 4, 2, ...(devFull() ? [3] : [])];
  const chk = '<svg viewBox="0 0 20 20"><circle cx="10" cy="10" r="9"/><path d="M5.8 10.4l2.8 2.8 5.6-6.2"/></svg>';
  const card = el(`<div class="panel rt3"><div class="rth">${esc(t('rt_title'))}</div><table><colgroup><col class="rc1"><col class="rc2"></colgroup><thead>
    <tr><th class="nb" colspan="2"></th><th class="rtin" colspan="${IN_CH.length}">${esc(t('rt_in'))}</th></tr>
    <tr><th class="nb" colspan="2"></th>${IN_CH.map(ch => `<th class="ih">${esc(chName(ch))}</th>`).join('')}</tr></thead><tbody></tbody></table></div>`);
  const tb = $('tbody', card);
  rows.forEach((o, r) => {
    const tr = el(`<tr>${r === 0 ? `<td class="rtout" rowspan="${rows.length}"><span>${esc(t('rt_out'))}</span></td>` : ''}<td class="ol">${esc(T().rt_outs[o])}</td></tr>`);
    IN_CH.forEach((ch, i) => {
      const td = el('<td class="cx"></td>');
      if (NO_ROUTE[i + ',' + o]) { td.classList.add('na'); td.title = t('route_x'); tr.appendChild(td); return; }
      const b = el(`<button class="rtk">${chk}</button>`);
      b.onclick = () => { const v = !S.route[i][o]; S.route[i][o] = v; b.classList.toggle('on', v); post({ t: 'route', i, o, v }); };
      bind(() => b.classList.toggle('on', !!S.route[i][o]));
      td.appendChild(b); tr.appendChild(td);
    });
    tb.appendChild(tr);
  });
  root.appendChild(card);
  root.appendChild(duckBox());
  return root;
}
// الأغنية توطى مع الكلام
const dkSend = () => later('duck', { t: 'duck', v: S.duck });
function duckBox() {
  const n = el(`<div class="panel lwp"><div class="lwh"><div class="lwt"><b>${esc(t('dk'))}</b><span class="lwl">${esc(t('dk_low'))}</span><p>${esc(t('dk_n'))}</p></div></div><div class="lwo"><div class="lwb"></div><div class="lwb ch"><small>${esc(t('dk_ch'))}</small></div></div></div>`);
  const flip = k => { S.duck[k] = !S.duck[k]; if (k === 'on' && !S.duck.on) S.duck_low = false; dkSend(); sync(); if (k === 'on') n.scrollIntoView({ block: 'nearest', behavior: C.anim ? 'smooth' : 'auto' }); };
  $('.lwh', n).prepend(swt(() => S.duck.on, () => flip('on')));
  const btn = (k, label, icon) => { const b = el(`<button class="qb">${icon ? ic(icon) : ''}<span>${esc(label)}</span></button>`); b.onclick = () => flip(k); bind(() => b.classList.toggle('on', !!S.duck[k])); return b; };
  $('.lwb', n).append(btn('me', t('dk_me'), 'mic'), btn('them', t('dk_them'), 'ear'));
  $('.lwb.ch', n).append(btn('music', chName(7)), btn('system', chName(3)));
  bind(() => { n.classList.toggle('on', !!S.duck.on); n.classList.toggle('low', !!(S.duck.on && S.duck_low)); });
  return n;
}
window.DK = low => { if (!S) return; S.duck_low = low; sync(); };

// ---------- المايك ----------
// بروفايلات المايك: نفس ملفات GoXLR App
const mpDo = (a, o) => post(Object.assign({ t: 'mp', a }, o));
const mpT = (k, n) => t(k).replace('%', () => n);
function mpDlg(title, note, btns, body) {
  const old = $('#mpd'); if (old) old.remove();
  const a = el(`<div id="mpd" tabindex="-1"><div class="dlg"><div class="dh"><b>${esc(title)}</b></div>${note ? `<p>${esc(note)}</p>` : ''}<div class="db"><span class="sp"></span></div></div></div>`);
  const close = () => { a.classList.remove('in'); setTimeout(() => a.remove(), 220); };
  if (body) $('.db', a).before(body);
  btns.forEach(([l, f, pri]) => {
    const b = el(`<button class="btn sm${pri ? ' pri' : ''}">${esc(l)}</button>`);
    b.onclick = () => { if (!f || f() !== false) close(); };
    $('.db', a).appendChild(b);
  });
  a.onkeydown = e => { e.stopPropagation(); if (e.key === 'Escape') close(); if (e.key === 'Enter' && e.target.tagName !== 'BUTTON') { e.preventDefault(); $('.pri', a).click(); } };
  document.body.appendChild(a); a.offsetWidth; a.classList.add('in');
  const i = $('input', a); if (i) { i.focus(); i.select(); } else a.focus({ preventScroll: true });
}
function mpAskName(title, val, ok, f, from) {
  const b = el(`<div class="mpn"><input class="inp" maxlength="60" spellcheck="false" placeholder="${esc(t('mp_ph'))}"><small class="bad"></small></div>`);
  const i = $('input', b), er = $('small', b); i.value = val;
  let def = 'now';
  if (from) { const r = el(`<div class="row"><span class="lb">${esc(t('mp_from'))}</span></div>`); r.appendChild(seg([['now', t('mp_now')], ['def', t('mp_def')]], () => def, v => { def = v; }, true)); b.appendChild(r); }
  i.oninput = () => er.textContent = '';
  mpDlg(title, '', [[t('mp_x')], [ok, () => {
    const v = i.value.trim().replace(/[.\s]+$/, '');
    if (!v || /[<>:"/\\|?*]/.test(v)) { er.textContent = t('mp_name'); i.focus(); return false; }
    if (v.toLowerCase() !== val.toLowerCase() || from !== undefined) if (S.mp.list.some(x => x.toLowerCase() === v.toLowerCase())) { er.textContent = t('mp_dup'); i.focus(); return false; }
    f(v, def === 'def');
  }, true]], b);
}
function mpFree(n) { const b = n.replace(/ \(\d+\)$/, ''); for (let i = 2; ; i++) { const x = `${b} (${i})`; if (!S.mp.list.some(y => y.toLowerCase() === x.toLowerCase())) return x; } }
function mpPick(n) {
  const { cur, dirty } = S.mp, load = () => mpDo('load', { n });
  if (!dirty) { if (n !== cur) load(); return; }
  if (n === cur) return mpDlg(t('mp_d2'), mpT('mp_d2n', cur), [[t('mp_x')], [t('mp_back'), load, true]]);
  mpDlg(t('mp_d1'), cur ? mpT('mp_d1n', cur) : t('mp_d0n'), [[t('mp_x')], [t('mp_drop'), load], [t('mp_ok'), () => {
    if (cur) mpDo('save', { then: n }); else setTimeout(() => mpAskName(t('mp_new'), '', t('mp_ok'), to => mpDo('new', { to, then: n }), false), 230);
  }, true]]);
}
const mpDel = n => mpDlg(t('mp_rmt'), mpT('mp_rmn', n), [[t('mp_x')], [t('mp_rm'), () => mpDo('del', { n }), true]]);
function micProfiles() {
  const c = panel('mic', t('mpt'));
  c.classList.add('mp', 'mpp');
  const list = el('<div class="plist"></div>'), bar = el('<div class="pbar"></div>');
  if (!S.mp.list.length) list.appendChild(el(`<div class="pe">${ic('mic')}<span>${esc(t('mp_none'))}</span></div>`));
  S.mp.list.forEach(n => {
    const b = el('<button class="pi" data-popsrc><i></i><span></span><u></u></button>');
    $('span', b).textContent = b.title = n;
    b.onclick = () => mpPick(n);
    b.oncontextmenu = () => menu(b, [{ v: 'r', l: t('mp_ren'), icon: 'edit' }, { v: 'd', l: t('mp_rm'), icon: 'trash' }], v => v === 'd' ? mpDel(n) : mpAskName(t('mp_ren'), n, t('mp_ok'), to => { if (to !== n) mpDo('ren', { n, to }); }));
    bind(() => { const on = S.mp.cur === n; b.classList.toggle('on', on); b.classList.toggle('dirty', on && S.mp.dirty); });
    list.appendChild(b);
  });
  const add = () => mpAskName(t('mp_new'), '', t('mp_add'), (to, def) => mpDo('new', { to, def }), true);
  [['save', 'mp_save', () => S.mp.cur ? mpDo('save') : add()], ['filep', 'mp_new', add],
    ['copy', 'mp_copy', () => mpAskName(t('mp_copy'), mpFree(S.mp.cur), t('mp_add'), to => mpDo('new', { to }), false), 1], ['trash', 'mp_del', () => mpDel(S.mp.cur), 1]].forEach(([i, k, f, need]) => {
    const b = el(`<button class="btn sm" title="${esc(t(k))}" aria-label="${esc(t(k))}">${ic(i)}</button>`);
    b.onclick = f;
    if (need) bind(() => b.disabled = !S.mp.cur);
    if (k === 'mp_save') bind(() => b.classList.toggle('hot', S.mp.dirty));
    bar.appendChild(b);
  });
  c.append(list, bar);
  requestAnimationFrame(() => { const o = $('.pi.on', list); if (o) list.scrollTop = o.offsetTop - list.offsetTop - list.clientHeight / 2 + 14; });
  return c;
}
const micSet = (k, v) => later('m' + k, { t: 'mic', k, v });
function pMic() {
  const root = el('<div class="pg mc"></div>');
  const row = el('<div class="mflow"></div>');
  const arrow = () => el(`<div class="arr">${ic('next')}</div>`);
  // النوع والكسب
  const c1 = panel('mic', t('kind'));
  c1.classList.add('mp');
  const b1 = el('<div class="mb1"><div class="lst"></div><div class="gw"></div></div>');
  T().kinds.forEach((l, i) => {
    const b = el(`<button>${esc(l)}</button>`);
    b.onclick = () => { S.mic.kind = i; micSet('kind', i); sync(); };
    bind(() => b.classList.toggle('on', S.mic.kind === i));
    $('.lst', b1).appendChild(b);
  });
  const gi = () => Math.min(S.mic.kind, 2);
  $('.gw', b1).append(vs({ label: t('gain'), min: 0, max: 72, get: () => S.mic.gain[gi()], set: v => { S.mic.gain[gi()] = v; micSet('gain', v); }, fmt: v => v + ' dB' }), micMeter(false, true));
  c1.append(b1, el(`<p class="pn">${esc(t('gain_n'))}</p>`));
  // مستوى المايك في ويندوز: برامج المكالمات تنزّله لحالها لما يعلى الصوت
  const fl = el(`<label class="mfl" title="${esc(t('mfull_n'))}"><span>${esc(t('mfull'))}</span></label>`);
  fl.appendChild(swt(() => S.mic_full !== false, v => { S.mic_full = v; post({ t: 'micfull', v }); sync(); }));
  c1.append(fl);
  // البوابة
  const c2 = panel('gate', t('gate'));
  c2.classList.add('mp');
  $('.ph', c2).appendChild(swt(() => S.mic.gate.on, v => { S.mic.gate.on = v; post({ t: 'mic', k: 'gate.on', v }); sync(); }));
  const gd = () => !S.mic.gate.on;
  const g2 = el('<div class="vsr"></div>');
  g2.append(
    vs({ label: t('thr'), min: -59, max: 0, get: () => S.mic.gate.thr, set: v => { S.mic.gate.thr = v; micSet('gate.thr', v); }, fmt: v => v + ' dB', lv: [-59, 0], shut: db => S.mic.gate.on && S.mic.gate.thr > -59 && db <= S.mic.gate.thr, dis: gd }),
    vs({ label: t('atten'), min: 0, max: 100, get: () => S.mic.gate.atten, set: v => { S.mic.gate.atten = v; micSet('gate.atten', v); }, fmt: v => v + '%', dis: gd }),
    vs({ label: t('attack'), min: 0, max: 45, get: () => S.mic.gate.attack, set: v => { S.mic.gate.attack = v; micSet('gate.attack', v); }, fmt: v => msf(GT[v]), dis: gd }),
    vs({ label: t('release'), min: 0, max: 45, get: () => S.mic.gate.release, set: v => { S.mic.gate.release = v; micSet('gate.release', v); }, fmt: v => msf(GT[v]), dis: gd }));
  c2.append(g2, el(`<p class="pn">${esc(t('gate_n'))}</p>`));
  // الكومبريسر
  const c3 = panel('comp', t('comp'));
  c3.classList.add('mp');
  $('.ph', c3).appendChild(swt(() => S.mic.comp.on, v => { S.mic.comp.on = v; post({ t: 'mic', k: 'comp.on', v }); sync(); }));
  const cd = () => !S.mic.comp.on;
  const g3 = el('<div class="vsr"></div>');
  g3.append(
    vs({ label: t('thr'), min: -40, max: 0, get: () => S.mic.comp.thr, set: v => { S.mic.comp.thr = v; micSet('comp.thr', v); }, fmt: v => v + ' dB', lv: [-40, 0], dis: cd }),
    vs({ label: t('ratio'), min: 0, max: 14, get: () => S.mic.comp.ratio, set: v => { S.mic.comp.ratio = v; micSet('comp.ratio', v); }, fmt: v => RATIO[v] + ':1', dis: cd }),
    vs({ label: t('attack'), min: 0, max: 19, get: () => S.mic.comp.attack, set: v => { S.mic.comp.attack = v; micSet('comp.attack', v); }, fmt: v => CATT[v] + ' ms', dis: cd }),
    vs({ label: t('release'), min: 0, max: 19, get: () => S.mic.comp.release, set: v => { S.mic.comp.release = v; micSet('comp.release', v); }, fmt: v => msf(CREL[v]), dis: cd }),
    vs({ label: t('makeup'), min: -6, max: 24, get: () => S.mic.comp.makeup, set: v => { S.mic.comp.makeup = v; micSet('comp.makeup', v); }, fmt: v => (v > 0 ? '+' : '') + v + ' dB', dis: cd }));
  c3.append(g3, el(`<p class="pn">${esc(t('comp_n'))}</p>`));
  // إضافات
  const c4 = panel('spark', t('extra'));
  c4.classList.add('mp');
  const g4 = el('<div class="vsr"></div>');
  g4.append(
    vs({ label: t('deess'), min: 0, max: 100, get: () => S.mic.deess, set: v => { S.mic.deess = v; micSet('deess', v); }, fmt: v => v + '%' }),
    vs({ label: t('bleep'), min: -36, max: 0, get: () => S.mic.bleep, set: v => { S.mic.bleep = v; micSet('bleep', v); }, fmt: v => v + ' dB' }),
    vs({ label: t('micmon'), min: 0, max: 255, wstep: 5, get: () => S.vol[9], set: v => setVol(9, v), fmt: v => pct(v) + '%' }));
  c4.append(g4, el(`<p class="pn">${esc(t('extra_n'))}</p>`));
  row.append(micProfiles(), c1, arrow(), c2, arrow(), c3, c4);
  root.appendChild(row);
  mpDo('list');
  root.appendChild(soloBox());
  // الإيكولايزر
  const c5 = el(`<div class="panel eqp"><div class="ph">${ic('eq')}<span>${esc(t('eq'))}</span><small>${esc(t('eq_n'))}</small><div class="sp"></div><button class="btn sm">${ic('refresh')}${esc(t('reset'))}</button></div><div class="eqw"><canvas></canvas></div><div class="eqb"></div></div>`);
  $('.ph .btn', c5).onclick = () => { S.mic.eq = [0, 0, 0, 0, 0, 0]; post({ t: 'mic', k: 'eqreset', v: 0 }); sync(); };
  eqCanvas($('canvas', c5), $('.eqb', c5));
  root.appendChild(c5);
  return root;
}
// «صوتي بس»: كلام الشخص بس يطلع من المايك
function soloBox() {
  const n = el(`<div class="panel lwp slo"><div class="lwh"><div class="lwt"><b>${esc(t('solo'))}</b><p></p></div></div><div class="lwo"></div></div>`), p = $('p', n);
  const send = () => later('solo', { t: 'solo', v: S.solo });
  $('.lwh', n).prepend(swt(() => S.solo.on, v => { S.solo.on = v; S.solo_live = false; S.solo_err = ''; send(); sync(); }));
  $('.lwo', n).append(hs({ label: t('solo_v'), min: 0, max: 100, wstep: 5, kstep: 5, get: () => S.solo.v, set: v => { S.solo.v = v; send(); }, fmt: v => v + '%' }), el('<small></small>'));
  bind(() => {
    const on = !!S.solo.on, err = on && S.solo_err;
    n.classList.toggle('on', on); n.classList.toggle('err', !!err);
    p.textContent = err ? T().fx_err[err.split(':')[0]] || T().fx_err.fail : on && !S.solo_live && D.conn ? t('fx_wait') : t('solo_n');
    $('small', n).textContent = t('solo_vn') + ((S.route[0][0] || S.mic_test) && !S.fx_on && !S.monitor ? '. ' + t('solo_me') : '');
  });
  return n;
}
function eqCanvas(cv, lab) {
  let act = -1, hov = -1;
  const fmtF = f => f >= 1000 ? (f / 1000).toFixed(f % 1000 ? 1 : 0) + 'k' : Math.round(f) + '';
  lab.innerHTML = S.mic.freq.map((f, i) => `<div><b data-i="${i}"></b>${fmtF(f)} Hz</div>`).join('');
  const geo = () => { const r = cv.getBoundingClientRect(); const pad = 20; return { w: r.width, h: r.height, pad, fx: f => pad + Math.log10(f / 30) / Math.log10(16000 / 30) * (r.width - 2 * pad), gy: db => r.height / 2 - db / 12 * (r.height / 2 - pad) }; };
  const draw = () => {
    const r = cv.getBoundingClientRect(); if (!r.width) return;
    const dpr = devicePixelRatio || 1;
    if (cv.width !== Math.round(r.width * dpr)) { cv.width = Math.round(r.width * dpr); cv.height = Math.round(r.height * dpr); }
    const g = cv.getContext('2d'); g.setTransform(dpr, 0, 0, dpr, 0, 0); g.clearRect(0, 0, r.width, r.height);
    const { w, h, pad, fx, gy } = geo(), cs = getComputedStyle(document.body);
    const line = cs.getPropertyValue('--line2').trim(), tx3 = cs.getPropertyValue('--tx3').trim();
    const acc = accent().replace('#', ''), acc2 = mix(acc, 'ffffff', .35);
    g.lineWidth = 1; g.strokeStyle = line; g.fillStyle = tx3; g.font = '11px Rx, Segoe UI'; g.textAlign = 'left';
    for (const db of [-9, -6, -3, 0, 3, 6, 9]) { g.globalAlpha = db === 0 ? 1 : .5; g.beginPath(); g.moveTo(pad, gy(db) + .5); g.lineTo(w - pad, gy(db) + .5); g.stroke(); }
    g.globalAlpha = .45;
    for (const f of [50, 100, 200, 500, 1000, 2000, 5000, 10000]) { g.beginPath(); g.moveTo(fx(f) + .5, pad); g.lineTo(fx(f) + .5, h - pad); g.stroke(); }
    g.globalAlpha = 1;
    g.fillText('+9', 0, gy(9) + 4); g.fillText('0', 4, gy(0) + 4); g.fillText('-9', 1, gy(-9) + 4);
    const pts = [];
    for (let x = pad; x <= w - pad; x += 2) {
      const f = 30 * Math.pow(16000 / 30, (x - pad) / (w - 2 * pad));
      let db = 0;
      S.mic.freq.forEach((fc, i) => { const o = Math.log2(f / fc); db += S.mic.eq[i] * Math.exp(-(o * o) / (2 * .55 * .55)); });
      pts.push([x, gy(clamp(db, -12, 12))]);
    }
    const gr = g.createLinearGradient(0, pad, 0, h - pad);
    gr.addColorStop(0, '#' + acc + '55'); gr.addColorStop(.5, '#' + acc + '14'); gr.addColorStop(1, '#' + acc + '00');
    g.beginPath(); g.moveTo(pts[0][0], gy(0)); pts.forEach(p => g.lineTo(p[0], p[1])); g.lineTo(pts[pts.length - 1][0], gy(0)); g.closePath(); g.fillStyle = gr; g.fill();
    g.beginPath(); pts.forEach((p, i) => i ? g.lineTo(p[0], p[1]) : g.moveTo(p[0], p[1])); g.strokeStyle = '#' + acc; g.lineWidth = 2.4; g.shadowColor = '#' + acc; g.shadowBlur = 12; g.stroke(); g.shadowBlur = 0;
    S.mic.freq.forEach((fc, i) => {
      const x = fx(fc), y = gy(S.mic.eq[i]), big = i === act || i === hov;
      g.beginPath(); g.arc(x, y, big ? 9.5 : 7, 0, 7); g.fillStyle = '#' + acc; g.fill();
      g.lineWidth = 3; g.strokeStyle = cs.getPropertyValue('--well').trim() || '#000'; g.stroke();
      if (big) { g.beginPath(); g.arc(x, y, 14, 0, 7); g.strokeStyle = '#' + acc2 + '66'; g.lineWidth = 2; g.stroke(); }
    });
    $$('b', lab).forEach((b, i) => b.textContent = (S.mic.eq[i] > 0 ? '+' : '') + S.mic.eq[i] + ' dB');
  };
  const near = e => { const { fx, gy } = geo(), r = cv.getBoundingClientRect(), x = e.clientX - r.left, y = e.clientY - r.top; let best = -1, bd = 46; S.mic.freq.forEach((f, i) => { const d = Math.hypot(fx(f) - x, (gy(S.mic.eq[i]) - y) * .5); if (d < bd) { bd = d; best = i; } }); return best; };
  const setY = e => { const { h, pad } = geo(), r = cv.getBoundingClientRect(); const db = clamp(Math.round((h / 2 - (e.clientY - r.top)) / (h / 2 - pad) * 12), -9, 9); if (S.mic.eq[act] !== db) { S.mic.eq[act] = db; micSet('eq.' + act, db); draw(); } };
  cv.onpointerdown = e => { act = near(e); if (act < 0) return; cap(cv, e); setY(e); };
  cv.onpointermove = e => { if (act >= 0) return setY(e); const n = near(e); if (n !== hov) { hov = n; cv.style.cursor = n >= 0 ? 'ns-resize' : 'default'; draw(); } };
  cv.onpointerup = cv.onpointercancel = () => { act = -1; draw(); };
  cv.onpointerleave = () => { if (act < 0 && hov >= 0) { hov = -1; draw(); } };
  cv.ondblclick = e => { const i = near(e); if (i >= 0) { S.mic.eq[i] = 0; post({ t: 'mic', k: 'eq.' + i, v: 0 }); draw(); } };
  bind(() => { if (act < 0) draw(); });
  new ResizeObserver(() => draw()).observe(cv);
}

// ---------- الإضاءة ----------
// ---------- مغيّر الصوت ----------
// pitch, formant, robot, mega, grit, echo, echo_ms, reverb, gain, silver
const FXP = {
  deep: [-4, -3, 0, 0, 0, 0, 280, 0, 1.5], monster: [-9, -6, 0, 0, 25, 0, 280, 22, 1], soft: [4, 3, 0, 0, 0, 0, 280, 0, 1.5], child: [6, 4, 0, 0, 0, 0, 280, 0, 1.5],
  chip: [10, 9, 0, 0, 0, 0, 280, 0, 1], robot: [-2, 0, 85, 0, 0, 0, 280, 10, 0.5], radio: [0, 0, 0, 65, 10, 0, 280, 0, -4], mega: [0, 0, 0, 95, 35, 0, 280, 8, -5],
  cave: [-1, 0, 0, 0, 0, 45, 320, 45, 0.5], ghost: [2, -4, 15, 0, 0, 25, 400, 70, 2.5], alien: [4, -5, 40, 0, 0, 20, 120, 20, 6],
  silver: [0, 0, 0, 0, 0, 0, 280, 0, 0, 60]
};
const FXK = ['pitch', 'formant', 'robot', 'mega', 'grit', 'echo', 'echo_ms', 'reverb', 'gain', 'silver'];
const FXI = { natural: 'mic', deep: 'vdeep', monster: 'monster', soft: 'vhigh', child: 'child', chip: 'chip', robot: 'robot', radio: 'radio', mega: 'mega', silver: 'silver', cave: 'cave', ghost: 'ghost', alien: 'alien', custom: 'tune' };
const fxSend = () => later('fx', { t: 'fxset', v: S.fx });
function toggleFx(v) { const on = v ?? !S.fx_on; S.fx_on = on; if (!on) S.fx_live = false; S.fx_err = ''; post({ t: 'fx', on }); syncSoon(); }
// الأغاني تتغير مع الصوت
function toggleSongs() { S.fx_songs = !S.fx_songs; post({ t: 'fxsongs', v: S.fx_songs }); syncSoon(); }
function fxPreset(k) {
  if (k === 'natural') { toggleFx(false); return; }
  let vals = FXP[k];
  if (k === 'custom') vals = fxCustomVals();
  if (k === 'silver') { vals = vals.slice(); vals[9] = svVal(); }
  FXK.forEach((x, i) => S.fx[x] = vals[i] ?? 0);
  S.fx.preset = k; post({ t: 'fxset', v: S.fx });
  if (!S.fx_on) toggleFx(true); else syncSoon();
}
const FXZ = [0, 0, 0, 0, 0, 0, 280, 0, 0, 0];
function fxCustomVals() { try { const v = JSON.parse(store('fxc')); if (Array.isArray(v) && v.length > 8) return FXZ.map((z, i) => v[i] ?? z); } catch (_) { } return FXZ.slice(); }
const fxSizeVal = () => S.fx.preset === 'custom' ? S.fx.pitch : fxCustomVals()[0];
// مخصص: شريط واحد يضخم أو يصغر الصوت (الطبقة والحنجرة مع بعض)
function fxSize(v) {
  v = clamp(Math.round(v), -12, 12);
  if (S.fx.preset !== 'custom') { const c = fxCustomVals(); FXK.forEach((x, i) => S.fx[x] = c[i]); S.fx.preset = 'custom'; }
  S.fx.pitch = v; S.fx.formant = Math.round(v * 1.5) / 2;
  store('fxc', JSON.stringify(FXK.map(x => S.fx[x])));
  fxSend();
  if (!S.fx_on && v !== 0) toggleFx(true); else syncSoon();
}
// الصدى الفضي: قوته يختارها الشخص، وتبقى لو راح لصوت ثاني ورجع
const svVal = () => { const v = parseInt(store('fxsv'), 10); return v >= 0 && v <= 100 ? v : FXP.silver[9]; };
function svSet(v) { v = clamp(Math.round(v), 0, 100); S.fx.silver = v; store('fxsv', v); fxSend(); syncSoon(); }
function fxReset() {
  store('fxc', JSON.stringify(FXZ));
  if (S.fx.preset === 'custom') { FXK.forEach((x, i) => S.fx[x] = FXZ[i]); post({ t: 'fxset', v: S.fx }); }
  toggleFx(false);
  toast(t('fx_reset_done'));
}
function fxEdit(k, v) { S.fx[k] = v; S.fx.preset = 'custom'; store('fxc', JSON.stringify(FXK.map(x => S.fx[x]))); fxSend(); syncSoon(); }
const sgn = (v, u = '') => (v > 0 ? '+' : v < 0 ? '−' : '') + Math.abs(+v.toFixed(1)) + u;
function hwPanel() {
  const p = el(`<div class="panel hwx"><div class="ph">${ic('tune')}<span>${esc(t('hw_fx'))}</span><small>${esc(t('hw_fx_n'))}</small></div><div class="hwp"></div><div class="hwb"><div class="hwd"></div><div class="hwt"></div></div></div>`);
  S.full.fx.forEach((x, i) => {
    const b = el(`<button class="fxv hwv"><em>${i + 1}</em><b></b></button>`);
    b.onclick = () => exPress(i);
    b.ondblclick = () => {
      const old = $('b', b), inp = el('<input class="inp" maxlength="32" spellcheck="false">');
      inp.value = S.full.fx[i].name; old.replaceWith(inp); inp.focus(); inp.select();
      const done = () => { const v = inp.value.trim(); if (v && v !== S.full.fx[i].name) { S.full.fx[i].name = v; post({ t: 'hw', k: 'name', v: i, n: v }); } if (inp.isConnected) inp.replaceWith(old); sync(); };
      inp.onclick = inp.ondblclick = e => e.stopPropagation();
      inp.onkeydown = e => { e.stopPropagation(); if (e.key === 'Enter') inp.blur(); if (e.key === 'Escape') { inp.value = S.full.fx[i].name; inp.blur(); } };
      inp.onblur = done;
    };
    b.title = t('hw_ren');
    bind(() => { $('b', b) && ($('b', b).textContent = S.full.fx[i].name); b.classList.toggle('on', S.full.cur === i); });
    $('.hwp', p).appendChild(b);
  });
  // الطبقة، الجندر، الريفيرب، الإيكو
  const dials = () => {
    const h = $('.hwd', p); h.replaceChildren();
    [0, 1, 2, 3].forEach(i => { const m = dialMax(i); h.appendChild(hs({ label: T().dials[i], min: i < 2 ? -m : 0, max: m, bi: i < 2, get: () => clamp(dialGet(i), i < 2 ? -m : 0, m), set: v => dialSet(i, v), fmt: v => dialTxt(i, v) })); });
  };
  dials();
  [[9, 'power'], [6, 'mega'], [7, 'robot'], [8, 'music']].forEach(([i, icn]) => {
    const b = el(`<button class="qb${i === 9 ? ' big' : ''}">${ic(icn)}<span>${esc(T().hwk[i - 6])}</span></button>`);
    b.onclick = () => exPress(i);
    bind(() => b.classList.toggle('on', exState(i) === 1));
    $('.hwt', p).appendChild(b);
  });
  bind(() => p.classList.toggle('off', !S.full.fx_on));
  return p;
}
function pFx() {
  const root = el('<div class="pg fxg"></div>');
  // مؤثرات المكسر الكبير: نفس أزراره ودواليبه
  if (devFull() && S.full) root.appendChild(hwPanel());
  // التشغيل
  const hero = el(`<div class="panel fxh"><button class="fxpw">${ic('power')}</button><div class="fxs"><div class="fxt"><b>${esc(t('fx'))}</b><span class="fxst"></span></div><div class="fxn"></div><div class="fxm"><span>${esc(t('fx_out'))}</span><div class="meter fxmt"><div class="fl"></div></div><em></em></div></div><div class="fxr"><div class="fxb2"><button class="qb sg" title="${esc(t('songs_n'))}">${ic('music')}<span>${esc(t('songs'))}</span></button><button class="qb mt">${ic('ear')}<span>${esc(t('qmt'))}</span></button><button class="qb rst">${ic('refresh')}<span>${esc(t('fx_reset'))}</span></button></div><div class="fxq"><small>${esc(t('quality'))}</small></div></div></div>`);
  const pw = $('.fxpw', hero), st = $('.fxst', hero), nt = $('.fxn', hero), mt = $('.mt', hero), sg = $('.sg', hero), em = $('em', hero), bar = $('.fxmt', hero);
  pw.onclick = () => toggleFx(); mt.onclick = toggleMicTest; sg.onclick = toggleSongs; $('.rst', hero).onclick = fxReset;
  $('.fxq', hero).appendChild(seg([[0, t('q_fast')], [1, t('q_hq')]], () => S.fx.hq ? 1 : 0, v => { S.fx.hq = !!v; fxSend(); sync(); }));
  $('.fxq', hero).title = t('q_n');
  bind(() => {
    const on = !!S.fx_on, live = on && !!S.fx_live, err = S.fx_err;
    hero.classList.toggle('on', on); hero.classList.toggle('live', live); hero.classList.toggle('err', !!err);
    st.textContent = err ? '' : live ? (T().pv[S.fx.preset] || '') : on ? t('fx_wait') : t('off');
    nt.textContent = err ? (T().fx_err[err] || T().fx_err.fail) : live && S.fx_songs && S.song_err ? t(S.song_err === 'busy' ? 'songs_busy' : 'songs_err') : live ? t(S.song_live ? 'songs_live' : 'fx_live_n') : on ? t('fx_wait_n') : t('fx_off_n');
    mt.classList.toggle('on', !!S.mic_test); sg.classList.toggle('on', !!S.fx_songs);
  });
  lvs.push((db, fx) => { const p = clamp((fx + 60) / 60, 0, 1); bar.style.setProperty('--l', p); em.textContent = fx <= -71 ? '-∞' : fx.toFixed(0) + ' dB'; });
  // الأصوات الجاهزة
  const pp = panel('fx', t('voices'));
  pp.classList.add('fxpp');
  const grid = el('<div class="fxgrid"></div>');
  ['natural', ...Object.keys(FXP)].forEach((k, i) => {
    const b = el(`<button class="fxv" data-k="${k}" style="--i:${i}"><span class="fi">${ic(FXI[k])}</span><b>${esc(T().pv[k])}</b><small>${esc(T().pvn[k])}</small></button>`);
    b.onclick = () => fxPreset(k);
    bind(() => b.classList.toggle('on', k === 'natural' ? !S.fx_on : (!!S.fx_on && S.fx.preset === k)));
    grid.appendChild(b);
  });
  pp.appendChild(grid);
  // الصدى الفضي: يخف ويقوى، ويطلع إذا كان هو المختار
  const sv = el(`<div class="panel fxsz fxsv on"><div class="ph">${ic('silver')}<span>${esc(T().pv.silver)}</span><small>${esc(t('sv_n'))}</small></div>
    <div class="szb"><button class="szk dn">${ic('minus')}<span>${esc(t('sv_low'))}</span></button><div class="szs"><div class="szl"><span>0%</span><span>50%</span><span>100%</span></div></div><button class="szk up">${ic('plus')}<span>${esc(t('sv_high'))}</span></button><div class="szv"><b></b></div></div></div>`);
  $('.szs', sv).prepend(slider({ min: 0, max: 100, wstep: 5, kstep: 5, get: () => S.fx.silver, set: svSet, out: v => $('.szv b', sv).textContent = Math.round(v) + '%' }));
  rep($('.szk.dn', sv), () => svSet(S.fx.silver - 5));
  rep($('.szk.up', sv), () => svSet(S.fx.silver + 5));
  $('.hs', sv).ondblclick = () => svSet(FXP.silver[9]);
  bind(() => sv.hidden = !(S.fx_on && S.fx.preset === 'silver'));
  // مخصص: تضخيم وتصغير بس
  const cz = el(`<div class="panel fxsz"><div class="ph">${ic('tune')}<span>${esc(T().pv.custom)}</span><small>${esc(t('sz_n'))}</small></div>
    <div class="szb"><button class="szk dn">${ic('vdeep')}<span>${esc(t('sz_deep'))}</span></button><div class="szs"><div class="szl"><span>${esc(t('sz_deep'))}</span><span>${esc(t('sz_nat'))}</span><span>${esc(t('sz_high'))}</span></div></div><button class="szk up">${ic('vhigh')}<span>${esc(t('sz_high'))}</span></button><div class="szv"><b></b><small></small></div></div></div>`);
  const szs = $('.szs', cz), szv = $('.szv b', cz), szc = $('.szv small', cz);
  szs.prepend(slider({ min: -12, max: 12, step: 1, bi: true, get: fxSizeVal, set: fxSize, out: v => { szv.textContent = v ? sgn(v) : '0'; szc.textContent = v < 0 ? t('sz_deep') : v > 0 ? t('sz_high') : t('sz_nat'); } }));
  rep($('.szk.dn', cz), () => fxSize(fxSizeVal() - 1));
  rep($('.szk.up', cz), () => fxSize(fxSizeVal() + 1));
  $('.hs', cz).ondblclick = () => fxSize(0);
  bind(() => cz.classList.toggle('on', !!S.fx_on && S.fx.preset === 'custom'));
  // التعديل المتقدم (مقفول من البداية)
  const adv = el(`<div class="fxadv"><button class="advh">${ic('sliders')}<span>${esc(t('adv'))}</span><small>${esc(t('adv_n'))}</small><i>${ic('down')}</i></button><div class="advb"><div class="advi"></div></div></div>`);
  adv.classList.toggle('open', store('fxadv') === '1');
  $('.advh', adv).onclick = () => { const o = !adv.classList.contains('open'); adv.classList.toggle('open', o); store('fxadv', o ? '1' : '0'); };
  const row = el('<div class="mflow fxrow"></div>');
  const grp = (icon, title, note, list) => { const c = panel(icon, title); c.classList.add('mp'); const g = el('<div class="vsr"></div>'); g.append(...list); c.append(g, el(`<p class="pn">${esc(note)}</p>`)); return c; };
  const fs = (k, label, min, max, fmt, extra = {}) => vs(Object.assign({ label, min, max, get: () => S.fx[k], set: v => fxEdit(k, v), fmt }, extra));
  row.append(
    grp('vdeep', t('g_pitch'), t('g_pitch_n'), [fs('pitch', t('f_pitch'), -12, 12, v => sgn(v), { bi: true, def: 0 }), fs('formant', t('f_form'), -12, 12, v => sgn(v), { bi: true, def: 0 })]),
    grp('robot', t('g_color'), t('g_color_n'), [fs('robot', t('f_robot'), 0, 100, v => v + '%', { wstep: 5, def: 0 }), fs('mega', t('f_mega'), 0, 100, v => v + '%', { wstep: 5, def: 0 }), fs('grit', t('f_grit'), 0, 100, v => v + '%', { wstep: 5, def: 0 })]),
    grp('cave', t('g_space'), t('g_space_n'), [fs('echo', t('f_echo'), 0, 100, v => v + '%', { wstep: 5, def: 0 }), fs('echo_ms', t('f_time'), 60, 800, v => Math.round(v) + ' ms', { step: 10, wstep: 20, def: 280, dis: () => !S.fx.echo }), fs('reverb', t('f_rev'), 0, 100, v => v + '%', { wstep: 5, def: 0 }), fs('silver', t('f_silver'), 0, 100, v => v + '%', { wstep: 5, def: 0, set: v => S.fx.preset === 'silver' ? svSet(v) : fxEdit('silver', v) })]),
    grp('vol', t('g_out'), t('g_out_n'), [fs('gain', t('f_gain'), -12, 12, v => sgn(v, ' dB'), { bi: true, def: 0, step: 0.5, wstep: 1 })]));
  $('.advi', adv).appendChild(row);
  root.append(hero, pp, sv, cz, adv);
  return root;
}

// ---------- الساوند بورد ----------
let recT0 = 0;
const fmtT = ms => { const x = Math.floor(ms / 1000); return Math.floor(x / 60) + ':' + String(x % 60).padStart(2, '0'); };
const secs = v => (v >= 10 ? Math.round(v) : v.toFixed(1)) + ' ' + t('sb_s');
function slotName(z, i) { return z.name || (z.file ? (z.file.startsWith('rec-') ? t('sb_recn') + ' ' + (i + 1) : z.file.replace(/\.[^.]+$/, '')) : ''); }
// طول الصوت بعد القص
function cutLen(z, len) { const a = z.a || 0, b = z.b || 0; return Math.max(0, (b ? Math.min(b / 1000, len) : len) - Math.min(a / 1000, len)); }
// رسمة الموجة وطرفين ينسحبون: نافذة القص في الساوند بورد، وخانة WAVEFORM في السامبلر. الصوت k من الخانة i
let WV = {}, trimDraw = null;
window.WAVE = (i, w, k) => { WV[i + '.' + (k || 0)] = w; if (trimDraw) trimDraw(); };
const tracks = z => z && z.file ? [z, ...(z.more || [])] : [];
const trkLen = (i, k) => ((S.sb_lens || [])[i] || [])[k] ?? (k ? 0 : (S.sb_len || [])[i] || 0);
// رقم التشغيلة لو الصوت شغال الحين، وإلا صفر
let trkT0 = {}; // متى بدت كل تشغيلة، عشان خط الموجة يبقى صح لو انرسمت الصفحة من جديد
const trkOn = (i, k) => ((S.sb_trk || []).find(x => x[0] === i && x[1] === k) || [])[3] || 0;
function waveBox(i, k, ply, label) {
  const z = tracks(S.sb.slots[i])[k], len = trkLen(i, k), MIN = Math.min(.1, len / 2);
  let a = Math.min((z.a || 0) / 1000, len - MIN), b = z.b ? Math.min(z.b / 1000, len) : len;
  if (b - a < MIN) { a = 0; b = len; }
  const tm = v => { const m = Math.floor(v / 60); return m + ':' + (v - m * 60).toFixed(2).padStart(5, '0'); };
  const wv = el('<div class="twv"><canvas></canvas><i class="sh l"></i><i class="sh r"></i><i class="hd a"></i><i class="hd b"></i><i class="hp"></i></div>');
  const tl = el('<div class="trl"><span class="ta"></span><b dir="auto"></b><span class="te"></span></div>'), cv = $('canvas', wv);
  wv.title = t('wave_n');
  const msg = () => ({ t: 'sbtrim', i, k, a: Math.round(a * 1000), b: b >= len - .005 ? 0 : Math.round(b * 1000) });
  const draw = () => {
    const w = WV[i + '.' + k] || [], r = wv.getBoundingClientRect(), d = devicePixelRatio || 1;
    if (!r.width) return;
    cv.width = Math.round(r.width * d); cv.height = Math.round(r.height * d);
    const g = cv.getContext('2d'), cs = getComputedStyle(document.body), n = Math.floor(cv.width / (3 * d)), H = cv.height;
    for (let q = 0; q < n; q++) {
      const x0 = Math.floor(q * w.length / n), x1 = Math.max(x0 + 1, Math.floor((q + 1) * w.length / n));
      let p = 0; for (let j = x0; j < x1; j++) p = Math.max(p, w[j] || 0);
      const h = Math.max(2 * d, p / 255 * (H - 8 * d)), tt = (q + .5) / n * len;
      g.fillStyle = cs.getPropertyValue(tt >= a && tt <= b ? '--acc' : '--tx3'); g.globalAlpha = tt >= a && tt <= b ? 1 : .45;
      g.fillRect(q * 3 * d, (H - h) / 2, 2 * d, h);
    }
  };
  const paint = () => {
    const pa = a / len * 100, pb = b / len * 100;
    $('.hd.a', wv).style.left = pa + '%'; $('.hd.b', wv).style.left = pb + '%';
    $('.sh.l', wv).style.width = pa + '%'; $('.sh.r', wv).style.width = (100 - pb) + '%';
    $('.ta', tl).textContent = tm(a); $('.te', tl).textContent = tm(b); $('b', tl).textContent = secs(b - a);
    draw();
  };
  const put = (x, y) => { a = x; b = y; const m = msg(); Object.assign(z, { a: m.a, b: m.b }); paint(); return m; };
  wv.onpointerdown = e => {
    if (e.button) return;
    const fr = ev => { const r = wv.getBoundingClientRect(); return clamp((ev.clientX - r.left) / r.width, 0, 1) * len; };
    const x = fr(e), end = Math.abs(x - b) < Math.abs(x - a) || (x > b);
    const mv = ev => { const v = fr(ev); later('sbtrim' + i + '.' + k, end ? put(a, Math.max(v, a + MIN)) : put(Math.min(v, b - MIN), b)); };
    cap(wv, e); mv(e);
    wv.onpointermove = mv;
    wv.onpointerup = wv.onpointercancel = () => { wv.onpointermove = wv.onpointerup = wv.onpointercancel = null; };
  };
  trimDraw = paint;
  if (MOCK) WAVE(i, Array.from({ length: 600 }, (_, q) => 40 + Math.abs(Math.sin(q / (9 + k * 4)) * Math.sin(q / 47)) * 200), k);
  else if (!WV[i + '.' + k] || !WV[i + '.' + k].length) post({ t: 'sbwave', i, k });
  requestAnimationFrame(paint);
  // خط يمشي مع الصوت وهو شغال
  let on = 0;
  const tick = () => {
    if (!wv.isConnected) { if (trimDraw === paint) trimDraw = null; return; }
    const now = trkOn(i, k), hp = $('.hp', wv);
    on = now;
    const q = on ? 'stop' : 'play';
    if (ply.dataset.k !== q) { ply.dataset.k = q; ply.innerHTML = ic(q) + (label ? esc(t(on ? 'sb_stop' : 'sb_play')) : ''); if (!label) ply.title = t(on ? 'sb_stop' : 'smp_play'); }
    hp.style.display = on ? '' : 'none';
    if (on) { let p = (performance.now() - (trkT0[on] || performance.now())) / 1000; if (S.sb.slots[i] && S.sb.slots[i].mode === 5) p %= b - a; hp.style.left = Math.min(100, (a + p) / len * 100) + '%'; }
    requestAnimationFrame(tick);
  };
  requestAnimationFrame(tick);
  ply.onclick = () => post({ t: 'sbtry', i, k });
  return { wv, tl, all: () => post(put(0, len)) };
}
// صوت جديد في نفس المكان = موجة جديدة
const waveKey = {};
function waveFresh(i, k, f) { const q = i + '.' + k; if (waveKey[q] !== f) { waveKey[q] = f; delete WV[q]; } }
function trimDlg(i) {
  const z = S.sb.slots[i], len = (S.sb_len || [])[i] || 0;
  if (!z || !z.file || len <= 0) return;
  const o = [z.a || 0, z.b || 0];
  waveFresh(i, 0, z.file);
  const ply = el('<button class="btn sm ply"></button>'), w = waveBox(i, 0, ply, true);
  const body = el(`<div class="trw"><div class="trb"><button class="btn sm all">${esc(t('trim_all'))}</button><span class="sp"></span><button class="btn sm fil">${ic('folder')}${esc(t('trim_file'))}</button></div></div>`);
  body.prepend(w.wv, w.tl); $('.trb', body).prepend(ply);
  $('.all', body).onclick = w.all;
  $('.fil', body).onclick = () => post({ t: 'sbopen', f: z.file });
  const back = () => post({ t: 'sbtrim', i, k: 0, a: o[0], b: o[1] });
  mpDlg(t('sb_trim') + ' \u00b7 ' + slotName(z, i), t('trim_n'), [[t('mp_x'), back], [t('mp_ok'), null, true]], body);
  const dl = $('#mpd'), kd = dl.onkeydown;
  dl.classList.add('trm');
  dl.onkeydown = e => { if (e.key === 'Escape') back(); if (e.key === ' ' && e.target.tagName !== 'BUTTON') { e.preventDefault(); ply.click(); } kd(e); };
}
function keyChip(action) {
  const b = el('<button class="key"></button>');
  const v = C.hotkeys[action];
  b.classList.toggle('set', !!v); b.classList.toggle('badk', BAD.includes(action));
  b.innerHTML = v ? keyHtml(v) : esc(t('none'));
  b.title = BAD.includes(action) ? t('badkey') : t('sb_keyset');
  b.onclick = e => { e.stopPropagation(); recKey(b, action); };
  return b;
}
// وين وصل في قائمة الخانات، عشان ما ترجع لفوق كل ما تغيّر شي
// sbEnd: كم خانة كانت وقت الضغط على «خانة جديدة»، وينزل لآخرها يوم توصل الجديدة
let sbTop = 0, sbEnd = 0;
// سحب صوت أو تسجيل لأي خانة. from: خانته (أو -1 للتسجيل اللي ما له خانة)، skip: أماكن ما تبدأ السحب، drop: وين انفلت
let sbDrag = false;
function dragSlot(n, from, name, skip, drop) {
  n.addEventListener('pointerdown', e => {
    if (e.button || sbDrag || skip && e.target.closest(skip) || e.target === document.activeElement && e.target.tagName === 'INPUT') return;
    const list = $('.sbs'); let g = null, over = null, sc = 0, y = 0;
    const aim = o => { if (o === over) return; if (over) over.classList.remove('ov'); over = o; if (o) o.classList.add('ov'); };
    const key = k => { if (k.key === 'Escape') { k.stopPropagation(); end(false); } };
    const look = (px, py) => { const o = document.elementFromPoint(px, py), r = o && o.closest('.sbr'); aim(r && list.contains(r) && +r.dataset.i !== from ? r : null); };
    // قريب من طرف القائمة: تتحرك لحالها عشان توصل للخانات البعيدة
    const roll = () => {
      const b = list.getBoundingClientRect(), d = y < b.top + 30 ? y - b.top - 30 : y > b.bottom - 30 ? y - b.bottom + 30 : 0;
      if (d) { list.scrollTop += clamp(d / 4, -11, 11); look(g._x, y); }
      sc = requestAnimationFrame(roll);
    };
    const end = ok => {
      n.removeEventListener('pointermove', move); for (const x of ['pointerup', 'pointercancel', 'lostpointercapture']) n.removeEventListener(x, x === 'pointerup' ? up : off);
      window.removeEventListener('keydown', key, true); cancelAnimationFrame(sc);
      const to = ok && over ? +over.dataset.i : -1;
      aim(null); document.body.classList.remove('sbdrag'); sbDrag = false; n.classList.remove('src');
      if (!g) return;
      g.remove();
      // الفلتة ما تنحسب ضغطة على الزر اللي بدأ منه السحب
      const no = c => { c.stopPropagation(); c.preventDefault(); }; window.addEventListener('click', no, true); setTimeout(() => window.removeEventListener('click', no, true));
      if (to >= 0) drop(to);
    };
    const move = m => {
      if (!g) {
        if (Math.hypot(m.clientX - e.clientX, m.clientY - e.clientY) < 6) return;
        cap(n, m); if (document.activeElement && document.activeElement.tagName === 'INPUT') document.activeElement.blur();
        getSelection().removeAllRanges();
        g = el(`<div class="sbg">${ic('wave')}<span dir="auto">${esc(name())}</span></div>`); document.body.appendChild(g);
        document.body.classList.add('sbdrag'); sbDrag = true; n.classList.add('src'); sc = requestAnimationFrame(roll);
      }
      m.preventDefault(); y = m.clientY; g._x = m.clientX;
      g.style.transform = `translate(${m.clientX + 12}px,${m.clientY - 17}px)`;
      look(m.clientX, m.clientY);
    };
    const up = u => { if (g) move(u); end(true); }, off = () => end(false);
    n.addEventListener('pointermove', move); n.addEventListener('pointerup', up);
    n.addEventListener('pointercancel', off); n.addEventListener('lostpointercapture', off);
    window.addEventListener('keydown', key, true);
  });
}
// يبان على طول، والبرنامج يأكده بعدها
function sbSwap(i, j) {
  const w = a => { if (a) [a[i], a[j]] = [a[j], a[i]]; };
  w(S.sb.slots); w(S.sb_len); w(S.sb_lens); { const [x, y] = [S.sb.slots[i], S.sb.slots[j]];[x.mode, y.mode] = [y.mode, x.mode];[x.rnd, y.rnd] = [y.rnd, x.rnd]; } S.sb_play = (S.sb_play || []).map(p => p === i ? j : p === j ? i : p);
  post({ t: 'sbswap', i, to: j }); skey = structKey(); render(false, true);
  const r = $(`.sbr[data-i="${j}"]`); if (r) { r.classList.add('got'); setTimeout(() => r.classList.remove('got'), 700); }
}
function pSb() {
  const root = el('<div class="pg sbp"></div>');
  const row = el('<div class="sbrow"></div>');
  // الأزرار
  const pb = el(`<div class="panel box sbb"><div class="ph"><span>${esc(t('bx_pads'))}</span></div><div class="sbx"><div class="sbh sbcols"><span>${esc(t('sb_key'))}</span><span></span><span>${esc(t('sb_sound'))}</span><span>${esc(t('sb_gain'))}</span><span></span></div><div class="sbl sbs"></div></div><div class="sbft"><button class="btn sm add">${ic('plus')}${esc(t('sb_add'))}</button><button class="btn sm del">${ic('minus')}${esc(t('sb_del'))}</button><span class="sp"></span><div class="vrow"><span>${esc(t('sb_vol'))}</span><output></output></div><button class="btn sm stp">${ic('stop')}${esc(t('sb_stopall'))}</button></div><p class="pn sbe"></p></div>`);
  const list = $('.sbs', pb), big = devFull() && !!S.full;
  pb.classList.toggle('big', big);
  if (big) $('.sbft', pb).before(el(`<p class="pn pdn">${esc(t('pads_n'))}</p>`));
  S.sb.slots.forEach((z, i) => {
    const r = el(`<div class="sbr" data-i="${i}"><button class="pl"></button><div class="nm"><input maxlength="40" spellcheck="false"><small></small></div><div class="gn"><output></output></div><div class="tb"><button class="tbx grip" title="${esc(t('sb_mv'))}">${ic('grip')}</button><button class="tbx trim" title="${esc(t('sb_trim'))}">${ic('cut')}</button><button class="tbx pick" title="${esc(t('sb_pick'))}">${ic('folder')}</button><button class="tbx clr" title="${esc(t('sb_clear'))}">${ic('close')}</button></div></div>`);
    r.prepend(keyChip('sb:' + i));
    // أزرار الجهاز 12 بس، والخانات اللي بعدها تشتغل من الكيبورد والبرنامج
    if (big && i < 12) { r.classList.add('pd'); r.prepend(el(`<b class="pdl" title="${esc(T().pads[i % 4])}">${'ABC'[i >> 2]}${i % 4 + 1}</b>`)); bind(() => r.classList.toggle('bnk', S.full.bank === i >> 2)); }
    else if (big) { r.classList.add('pd'); r.prepend(el('<b class="pdl"></b>')); }
    const pl = $('.pl', r), inp = $('input', r), sm = $('small', r), gout = $('.gn output', r);
    inp.value = z.name || ''; inp.placeholder = z.file ? slotName(z, i) : t('sb_empty');
    inp.onchange = () => post({ t: 'sbname', i, v: inp.value });
    inp.onkeydown = e => { if (e.key === 'Enter') inp.blur(); };
    pl.onclick = () => post(z.file ? { t: 'sbplay', i } : { t: 'sbpick', i });
    $('.pick', r).onclick = () => post({ t: 'sbpick', i });
    $('.clr', r).onclick = () => post({ t: 'sbclear', i });
    $('.trim', r).onclick = () => trimDlg(i);
    if (z.file) dragSlot(r, i, () => slotName(S.sb.slots[i] || z, i), '.gn,.key,.tbx:not(.grip)', to => sbSwap(i, to));
    $('.gn', r).prepend(slider({ min: 0, max: 200, step: 5, get: () => (S.sb.slots[i] || {}).gain ?? 100, set: v => { S.sb.slots[i].gain = v; later('sbg' + i, { t: 'sbgain', i, v }); }, out: v => gout.textContent = v + '%' }));
    bind(() => {
      const on = (S.sb_play || []).includes(i), len = (S.sb_len || [])[i] || 0, has = !!z.file, zz = S.sb.slots[i] || z, cut = has && len > 0 && !!(zz.a || zz.b);
      r.classList.toggle('on', on); r.classList.toggle('empty', !has); r.classList.toggle('bad', len < 0); r.classList.toggle('cut', cut);
      $('.trim', r).disabled = !(has && len > 0);
      const k = !has ? 'plus' : on ? 'stop' : 'play';
      if (pl.dataset.k !== k) { pl.dataset.k = k; pl.innerHTML = ic(k); }
      pl.title = !has ? t('sb_pick') : on ? t('sb_stop') : t('sb_play');
      sm.textContent = !has ? t('sb_drop') : len < 0 ? t('sb_bad') : len === 0 ? t('sb_load') : secs(cut ? cutLen(zz, len) : len) + ((zz.more || []).length ? ' \u00b7 ' + (zz.more.length === 1 ? t('sb_more2') : t('sb_more').replace('#', zz.more.length + 1)) : '');
    });
    list.appendChild(r);
  });
  const vo = $('.vrow output', pb);
  $('.vrow', pb).insertBefore(slider({ min: 0, max: 100, get: () => S.sb.vol, set: v => { S.sb.vol = v; later('sbvol', { t: 'sbvol', v }); }, out: v => vo.textContent = v + '%' }), vo);
  bind(() => { const er = S.sb_err || ''; $('.sbe', pb).textContent = er && !er.startsWith('rec_') ? ((T().sb_err || {})[er] || er) : ''; });
  $('.add', pb).onclick = () => { sbEnd = S.sb.slots.length; post({ t: 'sbadd' }); };
  list.onscroll = () => { if (list.isConnected) sbTop = list.scrollTop; };
  if (sbEnd && S.sb.slots.length > sbEnd) { sbEnd = 0; sbTop = 1e9; }
  queueMicrotask(() => { list.scrollTop = sbTop; });
  $('.del', pb).onclick = () => post({ t: 'sbdel' });
  $('.stp', pb).onclick = () => post({ t: 'sbstop' });
  bind(() => { $('.del', pb).disabled = S.sb.slots.length <= (big ? 12 : 1); $('.stp', pb).disabled = !(S.sb_play || []).length; });
  // التسجيل
  const rb = el(`<div class="panel box rcb"><div class="ph"><span>${esc(t('bx_rec'))}</span></div><div class="rcm"><div class="rc1"><button class="rbig r1" title="${esc(t('rec_t'))}"><i></i><b class="rl"></b><em class="rt">0:00</em></button><div class="rk" title="${esc(t('rec_key'))}"></div></div><div class="rc1"><button class="rbig bk" title="${esc(t('bk_n'))}">${ic('back')}<b class="rl"></b><em class="rt"></em></button><div class="rk" title="${esc(t('bk_key'))}"></div></div></div><div class="bks"></div><div class="rsrc"><small>${esc(t('rec_src'))}</small></div><div class="rlast"></div><div class="rdir" title="${esc(t('sb_dir_n'))}"><div class="dh2"><small>${esc(t('sb_dir'))}</small><em class="dp"></em></div><div class="lb2"><button class="btn sm opn">${ic('folder')}${esc(t('sb_open'))}</button><button class="btn sm chg">${esc(t('sb_change'))}</button><button class="btn sm dfl">${esc(t('sb_default'))}</button></div></div></div>`);
  $('.opn', rb).onclick = () => post({ t: 'sbopen' });
  $('.chg', rb).onclick = () => post({ t: 'sbdirpick' });
  $('.dfl', rb).onclick = () => post({ t: 'sbdir', p: '' });
  bind(() => { const d = $('.rdir .dp', rb); d.textContent = d.title = S.sb_dir || ''; $('.dfl', rb).hidden = !S.sb.dir; });
  $$('.rk', rb).forEach((n, k) => n.appendChild(keyChip(k ? 'sbback' : 'sbrec')));
  const rbig = $('.rbig', rb);
  // آخر الثواني: يشتغل من المفتاح، وبعدها الزر يحفظ اللي صار قبل شوي
  const bk = $('.rbig.bk', rb), bks = $('.bks', rb);
  const bkSet = v => { S.sb.back = v; post({ t: 'back', v }); syncSoon(); };
  const bkLen = v => { S.sb.back_s = v; post({ t: 'backs', v }); syncSoon(); };
  bk.onclick = () => S.sb.back ? post({ t: 'backsave' }) : bkSet(true);
  const bsw = swt(() => S.sb.back, bkSet); bsw.title = t('bk_n');
  const bsg = seg([[30, '30'], [60, '60']], () => S.sb.back_s, bkLen);
  const cus = el(`<input class="bcu" inputmode="numeric" maxlength="3" placeholder="${esc(t('bk_cus'))}" title="${esc(t('bk_cn'))}">`);
  cus.oninput = () => { cus.value = cus.value.replace(/[٠-٩]/g, d => d.charCodeAt(0) - 1632).replace(/\D/g, ''); };
  cus.onfocus = () => cus.select();
  cus.onblur = () => { const v = +cus.value; if (v) bkLen(Math.min(300, Math.max(5, v))); else sync(); };
  cus.onkeydown = e => { if (e.key === 'Enter') cus.blur(); if (e.key === 'Escape') { cus.value = ''; cus.blur(); } };
  bks.append(bsw, el(`<small>${esc(t('bk_len'))}</small>`), bsg, cus);
  bind(() => {
    const on = !!S.sb.back, n = S.sb.back_s, c = n !== 30 && n !== 60;
    bk.classList.toggle('idle', !on); bks.classList.toggle('off', !on);
    $('.rl', bk).textContent = on ? t('bk_go') : t('bk_on');
    $('.rt', bk).textContent = on ? n + ' ' + t('sb_s') : t('bk_off');
    cus.classList.toggle('on', c); if (document.activeElement !== cus) cus.value = c ? n : '';
  });
  rbig.onclick = () => post({ t: 'rec' });
  bind(() => {
    rbig.classList.toggle('on', !!S.rec_on); rbig.classList.toggle('busy', !!S.rec_busy);
    $('.rl', rbig).textContent = S.rec_on ? t('rec_stop') : S.rec_busy ? t('rec_save') : t('rec_go');
    if (!S.rec_on) $('.rt', rbig).textContent = S.pend ? secs(S.pend.secs) : '0:00';
    else if (recT0) $('.rt', rbig).textContent = fmtT(Date.now() - recT0);
  });
  const sg = seg(T().srcs.map((l, k) => [k + 1, l]), () => S.sb.src, v => { S.sb.src = v; post({ t: 'recsrc', v }); syncSoon(); }, true);
  $$('button', sg).forEach((b, k) => b.title = T().srcn[k]);
  $('.rsrc', rb).append(sg, el(`<em class="sn"></em>`));
  bind(() => { $('.rsrc .sn', rb).textContent = T().srcn[S.sb.src - 1] || ''; });
  const last = $('.rlast', rb);
  bind(() => {
    const p = S.pend, er = S.sb_err || '';
    const h = p ? `<div class="lr">${ic('grip')}<span class="dot"></span><b>${esc(t('rec_last'))}</b><em>${esc(secs(p.secs))}</em></div><div class="lb2"><button class="btn sm pri put" data-popsrc>${ic('down')}${esc(t('rec_put'))}</button><button class="btn sm drp">${ic('trash')}${esc(t('rec_drop'))}</button></div>`
      : er.startsWith('rec_') ? `<div class="lr err">${ic('alert')}<b>${esc((T().rec_err || {})[er.slice(4)] || t('rec_fail'))}</b></div>` : `<p class="pn">${esc(t('rec_n'))}</p>`;
    if (last.dataset.h === h) return;
    last.dataset.h = h; last.innerHTML = h;
    const put = $('.put', last);
    if (put) put.onclick = e => menu(e.currentTarget, S.sb.slots.map((z, i) => ({ v: i, l: (C.hotkeys['sb:' + i] ? keyTxt(C.hotkeys['sb:' + i]) + '   ' : '') + (slotName(z, i) || t('sb_empty')) })), v => post({ t: 'recput', i: +v }));
    const drp = $('.drp', last);
    if (drp) drp.onclick = () => post({ t: 'recdrop' });
    if (p) { const lr = $('.lr', last); lr.title = t('sb_mv'); dragSlot(lr, -1, () => t('rec_last'), '', i => post({ t: 'recput', i })); }
  });
  row.append(pb, rb);
  root.appendChild(row);
  return root;
}
// ---------- السامبلر: للمكسر الكبير، بنفس أقسام GoXLR App ----------
// الأزرار هي أول 12 خانة في الساوند بورد. smP: الزر المختار، smK: الصوت المختار من أصواته
let smP = clamp(+store('smp') || 0, 0, 3), smK = 0, smAt = '';
const PCOR = ['M4 4h16v8h-8v8H4z', 'M4 4h16v16h-8v-8H4z', 'M4 4h8v8h8v8H4z', 'M12 4h8v16H4v-8h8z'];
// ضغط زر في الجهاز: الصفحة تعرضه
window.PADN = p => { if (p === smP) return; smP = p; store('smp', p); if (page === 'smp' && S && booted) { skey = structKey(); render(false, true); } };
function smpKey() {
  const i = padSlot(smP), v = tracks(S.sb.slots[i]);
  if (smAt !== i + '|' + v.length) { const [j, n] = smAt.split('|').map(Number); smK = j === i && v.length > n ? v.length - 1 : j === i ? Math.min(smK, Math.max(0, v.length - 1)) : 0; smAt = i + '|' + v.length; }
  return [S.full.bank, smP, smK, v.map(x => x.file + '|' + x.name), v[smK] ? Math.sign(trkLen(i, smK)) : 0];
}
function pSmp() {
  const root = el('<div class="pg smg"></div>'), row = el('<div class="smr"></div>');
  const i = padSlot(smP), z = S.sb.slots[i] || {}, v = tracks(z), T2 = T().smp;
  const again = () => { skey = structKey(); render(false, true); };
  const list = (cls, h, tip) => `<div class="sbx ${cls}"><div class="sbh" title="${esc(tip)}">${esc(h)}</div><div class="sbl"></div></div>`;
  const li = (box, html, tip, on, f) => { const b = el(`<button class="li" title="${esc(tip)}">${html}</button>`); b.onclick = f; bind(() => b.classList.toggle('on', on())); $('.sbl', box).appendChild(b); return b; };
  // BANK
  const pb = el(`<div class="panel box smb"><div class="ph"><span>${esc(T2.box)}</span></div><div class="bxi">${list('bk1', T2.bank, T2.bank_n)}${list('bt1', T2.btn, T2.btn_n)}${list('fn1', T2.fn, T2.fn_n)}${list('or1', T2.ord, T2.ord_n)}</div></div>`);
  'ABC'.split('').forEach((c, k) => li($('.bk1', pb), `<span>${c}</span>`, T2.bank_n, () => S.full.bank === k, () => { if (S.full.bank !== k) { exPress(10 + k); again(); } }));
  T().pads.forEach((l, k) => li($('.bt1', pb), `<svg class="ic" viewBox="0 0 24 24"><path d="${PCOR[k]}"/></svg><span>${esc(l)}</span>`, T2.btn_n, () => smP === k, () => PADN(k)));
  T2.fns.forEach(([l, n], k) => li($('.fn1', pb), `<span>${esc(l)}</span>`, n, () => (S.sb.slots[i] || {}).mode === k, () => { S.sb.slots[i].mode = k; post({ t: 'sbmode', i, v: k }); syncSoon(); }));
  T2.ords.forEach(([l, n], k) => li($('.or1', pb), `<span>${esc(l)}</span>`, n, () => !!(S.sb.slots[i] || {}).rnd === !!k, () => { S.sb.slots[i].rnd = !!k; post({ t: 'sbrnd', i, v: !!k }); syncSoon(); }));
  // SAMPLER
  const ps = el(`<div class="panel box sms"><div class="ph"><span>${esc(T2.smp)}</span></div><div class="bxi"><div class="sbx sml"><div class="sbh" title="${esc(T2.list_n)}">${esc(T2.list)}<button class="sma" title="${esc(T2.add_n)}">${ic('plus')}</button></div><div class="sbl"></div></div><div class="sbx smw"><div class="sbh" title="${esc(T2.wave_n)}">${esc(T2.wave)}</div><div class="swb"></div></div></div></div>`);
  const add = () => post({ t: 'sbpick', i, more: true });
  $('.sma', ps).onclick = add;
  v.forEach((x, k) => {
    const b = li($('.sml', ps), `<span dir="auto">${esc(slotName(x, k))}</span><em></em>`, slotName(x, k), () => smK === k, () => { if (smK !== k) { smK = k; again(); } });
    bind(() => { const l = trkLen(i, k); $('em', b).innerHTML = trkOn(i, k) ? ic('vol') : l < 0 ? ic('alert') : ''; });
  });
  if (!v.length) { const n = el(`<button class="sme">${ic('plus')}<span>${esc(T2.empty)}</span></button>`); n.onclick = add; $('.sml .sbl', ps).appendChild(n); }
  const w = $('.swb', ps), x = v[smK], len = x ? trkLen(i, smK) : 0;
  const ply = el(`<button class="smo ply" title="${esc(t('smp_play'))}">${ic('play')}</button>`), del = el(`<button class="smo" title="${esc(T2.del_n)}">${ic('trash')}</button>`);
  if (x) del.onclick = () => post(v.length > 1 ? { t: 'sbless', i, k: smK } : { t: 'sbclear', i }); else del.disabled = true;
  let mid = el('<div class="smm"></div>');
  if (x && len > 0) { waveFresh(i, smK, x.file); const q = waveBox(i, smK, ply); mid.append(q.wv, q.tl); }
  else { ply.disabled = true; mid.append(el(`<div class="twv off"><p>${esc(!x ? '' : len < 0 ? t('sb_bad') : t('sb_load'))}</p></div>`), el('<div class="trl"></div>')); }
  w.append(ply, mid, del);
  row.append(pb, ps); root.appendChild(row);
  return root;
}
// سؤال "وين تحط التسجيل؟" داخل البرنامج
function askUi() {
  let a = $('#ask');
  if (!(S && S.ask && S.pend)) {
    if (a && !a.dataset.out) { a.dataset.out = 1; a.classList.remove('in'); setTimeout(() => { if (a.dataset.out) a.remove(); }, 220); }
    return;
  }
  const h = JSON.stringify([S.pend, S.sb.slots.map(z => z.file + z.name), C.hotkeys, C.lang]);
  if (a && !a.dataset.out && a.dataset.h === h) return;
  if (!a) { a = el('<div id="ask"></div>'); document.body.appendChild(a); a.offsetWidth; }
  delete a.dataset.out; a.classList.add('in');
  a.dataset.h = h;
  a.innerHTML = `<div class="dlg"><div class="dh"><span class="dot"></span><b>${esc(t('ask'))}</b><em>${esc(secs(S.pend.secs))}</em></div><p>${esc(t('ask_n'))}</p><div class="dg"></div><div class="db"><button class="btn sm drp">${ic('trash')}${esc(t('rec_drop'))}</button><span class="sp"></span><button class="btn sm cl">${esc(t('later'))}</button></div></div>`;
  S.sb.slots.forEach((z, i) => {
    const k = C.hotkeys['sb:' + i];
    const b = el(`<button class="dc${z.file ? ' has' : ''}">${k ? keyHtml(k) : '<span class="kbs"><kbd>-</kbd></span>'}<span>${esc(slotName(z, i) || t('sb_empty'))}</span></button>`);
    b.onclick = () => post({ t: 'recput', i });
    $('.dg', a).appendChild(b);
  });
  $('.cl', a).onclick = () => post({ t: 'recask' });
  $('.drp', a).onclick = () => post({ t: 'recdrop' });
}
setInterval(() => { if (S && S.rec_on && recT0) { const v = fmtT(Date.now() - recT0); $$('.rbig .rt').forEach(x => x.textContent = v); } }, 250);

function pLight() {
  const root = el('<div class="pg lt2"></div>');
  // المحرر
  const grp = LT.startsWith('f') ? 'f' : LT;
  const ed = panel('edit', t('edit_l'));
  ed.classList.add('led');
  ed.appendChild(seg([['f', t('l_faders')], ['cough', t('l_cough')], ['bleep', t('l_bleep')], ['global', t('l_dev')]], () => grp, v => { LT = v === 'f' ? 'f0' : v; render(false, true); }, true));
  const big = devFull() && !!S.full;
  if (!big && /^[xds]/.test(LT)) { LT = 'f0'; return pLight(); }
  const xi = /^x\d/.test(LT) ? +LT.slice(1) : -1, xg = LT.startsWith('xg') ? +LT[2] : xi < 0 ? -1 : xi < 6 ? 0 : xi < 10 ? 1 : 2;
  if (big) ed.appendChild(seg([['xg0', t('l_fx')], ['xg1', t('l_voice')], ['xg2', t('l_smp')], ['dall', t('l_dials')], ['sall', t('l_scr')]], () => xg >= 0 ? 'xg' + xg : /^d/.test(LT) ? 'dall' : /^s/.test(LT) ? 'sall' : '', v => { LT = v; render(false, true); }, true));
  const cp = (label, get, key) => {
    const r = el(`<div class="cpk"><span class="lb">${esc(label)}</span><button class="sw2" data-popsrc></button></div>`);
    const b = $('.sw2', r);
    const upd = () => b.style.background = '#' + get();
    b.onclick = () => picker(b, get, c => { setL(key, c); upd(); later('l' + key, { t: 'light', k: key, v: c }); syncSoon(); });
    bind(upd);
    return r;
  };
  const body = el('<div class="ledb"></div>');
  if (grp === 'f') {
    const sel = LT === 'fall' ? 'all' : +LT.slice(1);
    const fs = seg([[0, '1'], [1, '2'], [2, '3'], [3, '4'], ['all', t('all')]], () => sel, v => { LT = v === 'all' ? 'fall' : 'f' + v; render(false, true); }, true);
    fs.classList.add('phys'); ed.appendChild(fs);
    const fi = sel === 'all' ? 0 : sel, pre = sel === 'all' ? 'allfaders.' : `fader.${fi}.`;
    const F = () => S.faders[fi];
    body.appendChild(cp(t('top'), () => F().top, pre + 'top'));
    body.appendChild(cp(t('bottom'), () => F().bottom, pre + 'bottom'));
    body.appendChild(cp(t('b_on'), () => F().on, pre + 'on'));
    body.appendChild(cp(t('b_off'), () => F().off, pre + 'off'));
    ed.appendChild(body);
    ed.appendChild(el(`<div class="sl">${esc(t('style'))}</div>`));
    ed.appendChild(seg(T().styles.map((l, i) => [i, l]), () => F().style, v => { setL(pre + 'style', v); post({ t: 'light', k: pre + 'style', v }); syncSoon(); }, true));
    ed.appendChild(el(`<div class="sl">${esc(t('offs'))}</div>`));
    ed.appendChild(seg(T().offs_l.map((l, i) => [i, l]), () => F().offs, v => { setL(pre + 'offs', v); post({ t: 'light', k: pre + 'offs', v }); syncSoon(); }, true));
  } else if (xg >= 0) {
    // أزرار المكسر الكبير: المجموعة كاملة أو زر واحد
    const one = xi >= 0, pre = one ? `ex.${xi}.` : `exg.${xg}.`, i0 = one ? xi : XG[xg][0];
    if (one) ed.appendChild(seg([['all', t('all')], ['one', XNAME[xi] || t('pad') + ' ' + (xi - 12)]], () => 'one', v => { if (v === 'all') { LT = 'xg' + xg; render(false, true); } }, true));
    body.appendChild(cp(t(xg === 2 && (!one || XNAME[xi] === '') ? 'b_play' : 'b_on'), () => getL(`ex.${i0}.on`), pre + 'on'));
    body.appendChild(cp(t(xg === 2 && (!one || XNAME[xi] === '') ? 'b_has' : 'b_off'), () => getL(`ex.${i0}.off`), pre + 'off'));
    ed.appendChild(body);
    if (!one || XNAME[xi]) {
      ed.appendChild(el(`<div class="sl">${esc(t('offs'))}</div>`));
      ed.appendChild(seg(T().offs_l.map((l, i) => [i, l]), () => S.full.ex[i0].offs, v => { setL(pre + 'offs', v); post({ t: 'light', k: pre + 'offs', v }); syncSoon(); }, true));
    }
  } else if (/^[ds]\d|^dall|^sall/.test(LT)) {
    const d = LT[0] === 'd', i = LT.endsWith('all') ? 'all' : +LT[1], k = (d ? 'dial.' : 'scr.') + i;
    const s = seg([0, 1, 2, 3].map(n => [n, d ? DNAME[n] : String(n + 1)]).concat([['all', t('all')]]), () => i, v => { LT = LT[0] + v; render(false, true); }, true);
    s.classList.add('phys'); ed.appendChild(s);
    body.appendChild(cp(t(d ? 'l_dials' : 'l_scr'), () => getL(d ? 'dial.' + (+i || 0) : 'scr.' + (+i || 0)), k));
    ed.appendChild(body);
  } else if (grp === 'cough' || grp === 'bleep') {
    const o = () => grp === 'cough' ? { on: S.cough.con, off: S.cough.coff, offs: S.cough.offs } : S.bleep;
    body.appendChild(cp(t('b_on'), () => o().on, grp + '.on'));
    body.appendChild(cp(t('b_off'), () => o().off, grp + '.off'));
    ed.appendChild(body);
    ed.appendChild(el(`<div class="sl">${esc(t('offs'))}</div>`));
    ed.appendChild(seg(T().offs_l.map((l, i) => [i, l]), () => o().offs, v => { setL(grp + '.offs', v); post({ t: 'light', k: grp + '.offs', v }); syncSoon(); }, true));
  } else {
    body.appendChild(cp(t('global'), () => S.global[0], 'global'));
    body.appendChild(cp(t('logo'), () => S.accent[0], 'accent'));
    ed.appendChild(body);
  }
  if (big && /^[xds]/.test(LT)) {
    const b = el(`<button class="btn sm">${ic('refresh')}${esc(t('l_follow'))}</button>`);
    b.onclick = () => { fullFollow(); post({ t: 'light', k: 'exfollow', v: 1 }); sync(); toast(t('done')); };
    ed.appendChild(b);
  }
  ed.appendChild(opt(t('bright'), t('bright_n'), swt(() => S.bright !== false, v => { S.bright = v; post({ t: 'light', k: 'bright', v }); sync(); })));
  ed.insertBefore(el(`<p class="note pkh">${ic('edit')}<span>${esc(t('pick_hint'))}</span></p>`), ed.children[1]);
  root.appendChild(ed);
  // ثيمات
  const th = panel('palette', t('themes'));
  const tg = el('<div class="themes stag"></div>');
  THEMES.forEach(x => {
    const b = el(`<button class="thm" style="--a:#${x[2]};--b:#${x[3]}"><i></i><span>${esc(C.lang === 'en' ? x[1] : x[0])}</span></button>`);
    b.onclick = () => { const v = x.slice(2); S.faders.forEach(f => { f.top = v[0]; f.bottom = v[1]; f.on = v[2]; f.off = v[3]; }); S.cough.con = v[2]; S.bleep.on = v[2]; S.global[0] = v[4]; S.accent[0] = v[4]; fullFollow(); sync(); post({ t: 'light', k: 'theme', v }); };
    tg.appendChild(b);
  });
  th.appendChild(tg);
  root.appendChild(th);
  // حركة الإضاءة
  const an = panel('spark', t('anims'));
  const bars = { 5: 'background:var(--line2)', 0: '', 1: 'filter:brightness(.6)', 2: 'filter:saturate(.6) brightness(1.25)', 3: 'background:linear-gradient(90deg,var(--acc),var(--acc2))', 4: 'background:linear-gradient(90deg,var(--acc),#fff,var(--acc));background-size:200% 100%;animation:rbm 1.6s linear infinite',
    10: 'background:var(--acc);animation:brth 2.2s ease-in-out infinite', 11: 'background:linear-gradient(90deg,#f00,#ff0,#0f0,#0ff,#00f,#f0f,#f00);background-size:200% 100%;animation:rbm 3s linear infinite',
    12: 'background:repeating-linear-gradient(90deg,#00e5ff,#7a00ff 25%,#00e5ff 50%);background-size:200% 100%;animation:rbm 1.4s linear infinite', 13: 'background:linear-gradient(90deg,#ff1a1a 25%,#000 25% 50%,#000 50% 75%,#1a4dff 75%);background-size:200% 100%;animation:plc .5s steps(1) infinite',
    14: 'background:linear-gradient(90deg,#ff2000,#ffa000,#ff5000,#ffd000,#ff2000);background-size:200% 100%;animation:rbm 1s linear infinite', 15: 'background:linear-gradient(90deg,#00ffa0,#0080ff,#8a2be2,#00ffa0);background-size:200% 100%;animation:rbm 4s linear infinite' };
  const amb = m => {
    const b = el(`<button class="am"><i class="bar ${m < 3 ? 'rb' : ''}" style="${bars[m]}"></i><span>${esc(T().anim_m[m])}</span></button>`);
    b.onclick = () => { S.anim.mode = m; sync(); post({ t: 'light', k: 'anim.mode', v: m }); };
    bind(() => b.classList.toggle('on', S.anim.mode === m));
    return b;
  };
  const hw = D.conn && D.anim === false ? [5] : [5, 0, 1, 2, 3, 4];
  an.appendChild(el(`<div class="sl">${esc(t('an_sw'))}</div>`));
  const g2 = el('<div class="anims"></div>');
  [10, 11, 12, 13, 14, 15].forEach(m => g2.appendChild(amb(m)));
  an.appendChild(g2);
  an.appendChild(hs({ label: t('speed'), min: 0, max: 100, get: () => S.anim.speed ?? 50, set: v => { S.anim.speed = v; later('asp', { t: 'light', k: 'anim.speed', v }); }, fmt: v => v + '%', dis: () => S.anim.mode < 10 }));
  an.appendChild(el(`<div class="sl">${esc(t('an_hw'))}</div>`));
  if (hw.length === 1) an.appendChild(el(`<p class="note">${esc(t('noanim'))}</p>`));
  const grid = el('<div class="anims"></div>');
  hw.forEach(m => grid.appendChild(amb(m)));
  an.appendChild(grid);
  if (hw.length > 1) {
    const dis = () => S.anim.mode === 5 || S.anim.mode >= 10;
    an.appendChild(hs({ label: t('m1'), min: 0, max: 100, get: () => S.anim.m1, set: v => { S.anim.m1 = v; later('am1', { t: 'light', k: 'anim.m1', v }); }, fmt: v => v + '%', dis }));
    an.appendChild(hs({ label: t('m2'), min: 0, max: 100, get: () => S.anim.m2, set: v => { S.anim.m2 = v; later('am2', { t: 'light', k: 'anim.m2', v }); }, fmt: v => v + '%', dis }));
    const wr = el(`<div class="row"><div class="lb"><span>${esc(t('wf'))}</span></div></div>`);
    wr.appendChild(seg(T().wfs.map((l, i) => [i, l]), () => S.anim.wf, v => { S.anim.wf = v; post({ t: 'light', k: 'anim.wf', v }); }));
    bind(() => wr.classList.toggle('dis', dis()));
    an.appendChild(wr);
  }
  root.appendChild(an);
  return root;
}
function setL(k, v) {
  const p = k.split('.');
  const apply = fd => { fd[p[p.length - 1]] = v; };
  if (p[0] === 'fader') apply(S.faders[+p[1]]);
  else if (p[0] === 'allfaders') S.faders.forEach(apply);
  else if (p[0] === 'cough') { if (p[1] === 'on') S.cough.con = v; else if (p[1] === 'off') S.cough.coff = v; else S.cough.offs = v; }
  else if (p[0] === 'bleep') S.bleep[p[1]] = v;
  else if (p[0] === 'global') S.global[0] = v;
  else if (p[0] === 'accent') S.accent[0] = v;
  else if (p[0] === 'ex') apply(S.full.ex[+p[1]]);
  else if (p[0] === 'exg') S.full.ex.slice(...XG[+p[1]]).forEach(apply);
  else if (p[0] === 'dial') S.full.dial.forEach((c, i) => { if (p[1] === 'all' || i === +p[1]) S.full.dial[i] = [i >= 2 ? '000000' : v, v, v]; });
  else if (p[0] === 'scr') S.full.scr = S.full.scr.map((c, i) => p[1] === 'all' || i === +p[1] ? v : c);
}

// ---------- الاختصارات ----------
const KEYN = { ArrowUp: '\u2191', ArrowDown: '\u2193', ArrowLeft: '\u2190', ArrowRight: '\u2192', Space: 'Space', Backquote: '`', Minus: '-', Equal: '=', BracketLeft: '[', BracketRight: ']', Semicolon: ';', Quote: "'", Comma: ',', Period: '.', Slash: '/', Backslash: '\\', PageUp: 'PgUp', PageDown: 'PgDn' };
function keyParts(k) {
  return k.split('+').map(p => {
    let n = { ctrl: 'Ctrl', control: 'Ctrl', alt: 'Alt', shift: 'Shift', super: 'Win' }[p.toLowerCase()];
    if (!n && /^Mouse\d$/.test(p)) n = (C.lang === 'en' ? 'Mouse ' : 'ماوس ') + p.slice(5);
    if (!n) n = KEYN[p] || p.replace(/^Key/, '').replace(/^Digit/, '').replace(/^Numpad/, 'Num ').replace(/^Media/, '').replace(/^Audio/, '');
    return n;
  });
}
function keyHtml(k) {
  return '<span class="kbs">' + keyParts(k).map(n => `<kbd>${esc(n)}</kbd>`).join('+') + '</span>';
}
const keyTxt = k => keyParts(k).join('+');
let recState = null;
function recKey(box, action) {
  if (recState) stopRec(false);
  post({ t: 'hkrec', on: true });
  const k = box.closest('.key') || box;
  k.classList.add('rec'); k.dataset.prev = k.innerHTML; k.textContent = t('rec');
  recState = { k, action };
}
function stopRec(keep) {
  if (!recState) return;
  const { k } = recState;
  k.classList.remove('rec');
  if (!keep) k.innerHTML = k.dataset.prev || '';
  recState = null;
  post({ t: 'hkrec', on: false });
}
// زر الماوس الوسط والجانبين ينفعون كاختصار (اليسار واليمين لا)
const MBTN = { 1: 'Mouse3', 3: 'Mouse4', 4: 'Mouse5' };
document.addEventListener('pointerdown', e => {
  if (!recState) return;
  if (MBTN[e.button]) {
    e.preventDefault(); e.stopPropagation();
    const { k, action } = recState;
    const key = [e.ctrlKey && 'ctrl', e.altKey && 'alt', e.shiftKey && 'shift', e.metaKey && 'super', MBTN[e.button]].filter(Boolean).join('+');
    C.hotkeys = { ...C.hotkeys, [action]: key };
    post({ t: 'hk', a: action, k: key });
    recState = null;
    k.classList.remove('rec'); k.classList.add('set'); k.innerHTML = keyHtml(key);
    return;
  }
  if (!recState.k.contains(e.target)) stopRec(false);
}, true);
// الأزرار الجانبية ما ترجّع الصفحة لورا
['mouseup', 'pointerup', 'auxclick'].forEach(n => document.addEventListener(n, e => { if (e.button === 3 || e.button === 4 || (e.button === 1 && n === 'auxclick')) e.preventDefault(); }, true));
window.addEventListener('blur', () => { if (recState) stopRec(false); });
document.addEventListener('keydown', e => {
  if (!recState) return;
  e.preventDefault(); e.stopPropagation();
  const { k, action } = recState;
  if (e.code === 'Escape') return stopRec(false);
  if (e.code === 'Backspace' || e.code === 'Delete') { post({ t: 'hk', a: action, k: '' }); C.hotkeys = { ...C.hotkeys }; delete C.hotkeys[action]; stopRec(true); k.classList.remove('set', 'badk'); k.textContent = t('none'); return; }
  if (/^(Control|Shift|Alt|Meta|OS)(Left|Right)?$/.test(e.code) || !e.code) return;
  const mods = [e.ctrlKey && 'ctrl', e.altKey && 'alt', e.shiftKey && 'shift', e.metaKey && 'super'].filter(Boolean);
  if (!mods.length && !/^(F\d+|Media\w+|Audio\w+|Pause|ScrollLock|Insert|Numpad\w+)$/.test(e.code)) { k.textContent = t('need_mod'); k.classList.add('badk'); setTimeout(() => { k.classList.remove('badk'); if (recState) k.textContent = t('rec'); }, 1300); return; }
  const key = [...mods, e.code].join('+');
  C.hotkeys = { ...C.hotkeys, [action]: key };
  post({ t: 'hk', a: action, k: key });
  recState = null;
  k.classList.remove('rec'); k.innerHTML = keyHtml(key);
}, true);

// ---------- الإعدادات ----------
function opt(title, sub, ctl) {
  const n = el(`<div class="opt"><div class="tx"><b>${esc(title)}</b>${sub ? `<small>${esc(sub)}</small>` : ''}</div></div>`);
  n.appendChild(ctl);
  return n;
}
function pSettings() {
  const root = el('<div class="pg"></div>');
  const g = el('<div class="st"></div>');
  // الشكل
  const look = panel('palette', t('look'));
  const thp = el('<div class="thp"></div>');
  [['dark', '#141617', '#1f2325', '#2b3033'], ['light', '#dde2e4', '#f5f7f8', '#cbd2d5']].forEach(([k, a, b, c]) => {
    const n = el(`<div class="thc"><div class="pv" style="background:${a}"><i style="background:${b}"></i><i style="background:${c}"></i></div><span>${esc(k === 'dark' ? t('dark') : t('lightm'))}</span></div>`);
    n.onclick = e => setTheme(k, e);
    bind(() => n.classList.toggle('on', (C.theme === 'light' ? 'light' : 'dark') === k));
    thp.appendChild(n);
  });
  look.appendChild(thp);
  look.appendChild(el(`<div class="sl">${esc(t('skins'))}</div>`));
  look.appendChild(skinGrid(204, 124));
  look.appendChild(opt(t('lang'), '', seg([['ar', 'العربية'], ['en', 'English']], () => C.lang, v => setLang(v))));
  look.appendChild(opt(t('anim'), t('anim_n'), swt(() => C.anim, setAnim)));
  const ac = el('<div class="accs"></div>');
  ACCENTS.forEach(a => {
    const b = el(`<button class="acc" style="background:${a};color:${a}"></button>`);
    b.onclick = () => { setCfg('accent', a); applyCfg(); $$('.acc', ac).forEach(x => x.classList.toggle('on', x === b)); syncSoon(); };
    b.classList.toggle('on', (C.accent || '').toLowerCase() === a);
    ac.appendChild(b);
  });
  const aco = opt(t('accent'), '', ac);
  bind(() => aco.classList.toggle('off', !!skin()));
  look.appendChild(aco);
  g.appendChild(look);
  // التشغيل
  const run = panel('power', t('run'));
  run.appendChild(opt(t('autostart'), t('autostart_n'), swt(() => C.autostart, v => setCfg('autostart', v))));
  run.appendChild(opt(t('takeover'), t('takeover_n'), swt(() => C.takeover, v => setCfg('takeover', v))));
  run.appendChild(opt(t('trayo'), t('tray_n'), swt(() => C.tray, v => setCfg('tray', v))));
  run.appendChild(opt(t('osd'), t('osd_n'), swt(() => C.osd, v => setCfg('osd', v))));
  const sw = el('<div class="stpw"><output></output></div>');
  sw.insertBefore(slider({ min: 1, max: 20, get: () => C.step, set: v => { C.step = v; later('step', { t: 'cfg', k: 'step', v }); }, out: v => $('output', sw).textContent = v + '%' }), $('output', sw));
  run.appendChild(opt(t('step'), t('step_n'), sw));
  g.appendChild(run);
  // الاختصارات
  const keys = panel('key', t('keys'), `<small>${esc(t('keys_n'))}</small>`);
  const acts = ['up:headphones', 'down:headphones', 'up:game', 'down:game', 'up:music', 'down:music', 'up:chat', 'down:chat', 'up:system', 'down:system', 'cough', 'mictest', 'monitor', 'fx'];
  S.faders.forEach(f => { if (f.ch !== 0) acts.push('mute:' + CH[f.ch]); });
  acts.forEach(a => {
    const [k, c] = a.split(':');
    const lb = k === 'up' ? t('up') + ' ' + chName(CH.indexOf(c)) : k === 'down' ? t('dn') + ' ' + chName(CH.indexOf(c)) : k === 'mute' ? t('mute_a') + ' ' + chName(CH.indexOf(c)) : t(k);
    const r = el(`<div class="hk"><span class="tx">${esc(lb)}</span><button class="key"></button></div>`);
    const b = $('.key', r), v = C.hotkeys[a];
    b.classList.toggle('set', !!v); b.classList.toggle('badk', BAD.includes(a));
    b.innerHTML = v ? keyHtml(v) : esc(t('none'));
    if (BAD.includes(a)) b.title = t('badkey');
    b.onclick = () => recKey(b, a);
    keys.appendChild(r);
  });
  g.appendChild(keys);
  // الاستيراد + الجهاز
  const right = el('<div class="col"></div>');
  const imp = panel('import', t('imp'), `<small>${esc(t('imp_n'))}</small>`);
  imp.appendChild(el(`<div class="row"><span class="lb">${esc(t('prof'))}</span><button class="sel" data-popsrc data-k="p"></button></div>`));
  imp.appendChild(el(`<div class="row"><span class="lb">${esc(t('micprof'))}</span><button class="sel" data-popsrc data-k="m"></button></div>`));
  imp.appendChild(el(`<div class="row btns"><button class="btn pri" id="doimp">${ic('import')}${esc(t('do_imp'))}</button><button class="btn" id="rsoff">${ic('refresh')}${esc(t('reset_off'))}</button></div>`));
  let pSel = lastFile(P.profiles, P.last) || P.profiles[0] || '', mSel = S.mp.cur || lastFile(S.mp.list, P.last_mic) || S.mp.list[0] || '';
  const showSel = () => {
    $('[data-k=p]', imp).innerHTML = `<span>${esc(pSel.replace(/\.goxlr$/i, '') || t('no_files'))}</span>${ic('down')}`;
    $('[data-k=m]', imp).innerHTML = `<span>${esc(mSel || t('no_files'))}</span>${ic('down')}`;
  };
  showSel();
  $('[data-k=p]', imp).onclick = e => menu(e.currentTarget, P.profiles.map(x => ({ v: x, l: x.replace(/\.goxlr$/i, ''), on: x === pSel })), v => { pSel = v; showSel(); });
  $('[data-k=m]', imp).onclick = e => menu(e.currentTarget, S.mp.list.map(x => ({ v: x, l: x, on: x === mSel })), v => { mSel = v; showSel(); });
  $('#doimp', imp).onclick = () => post({ t: 'import', p: pSel, mic: mSel });
  const rs = $('#rsoff', imp);
  rs.onclick = () => { if (rs.dataset.sure) { post({ t: 'reset_state' }); rs.innerHTML = ic('check') + esc(t('done')); delete rs.dataset.sure; } else { rs.dataset.sure = 1; rs.innerHTML = ic('alert') + esc(t('sure')); setTimeout(() => { if (rs.dataset.sure) { delete rs.dataset.sure; rs.innerHTML = ic('refresh') + esc(t('reset_off')); } }, 3000); } };
  right.appendChild(imp);
  const dev = panel('usb', t('device'));
  dev.appendChild(el('<dl class="info"></dl>'));
  dev.appendChild(el('<div class="row btns wrap"></div>'));
  bind(() => {
    const rows = [[t('model'), D.conn ? (D.mini ? 'GoXLR Mini' : 'GoXLR') : '-'], [t('serial'), D.serial || '-'], [t('fw'), D.fw || '-'], [t('drv'), D.drv || '-'], [t('made'), D.made || '-'], [t('ver'), VER], ['FX', 'Signalsmith Stretch \u00b7 MIT \u00b7 \u00a9 2025 Signalsmith Audio']];
    const h = rows.map(([a, b]) => `<dt>${esc(a)}</dt><dd>${esc(b)}</dd>`).join('');
    const dl = $('.info', dev); if (dl.innerHTML !== h) dl.innerHTML = h;
  });
  const br = $('.btns', dev);
  [['refresh', t('reconnect'), () => post({ t: 'retry' })], ['import', t('reapply'), () => { post({ t: 'reapply' }); toast(t('done')); }], ['folder', t('datadir'), () => post({ t: 'open', u: 'data' })], ['vol', t('sound'), () => post({ t: 'open', u: 'sound' })], ['import', t('upd_chk'), () => post({ t: 'upd' })], ['power', t('quit'), () => post({ t: 'quit' })]].forEach(([i, l, f]) => { const b = el(`<button class="btn sm">${ic(i)}${esc(l)}</button>`); b.onclick = f; br.appendChild(b); });
  right.appendChild(dev);
  g.appendChild(right);
  root.appendChild(g);
  return root;
}

const PAGES = { mixer: pMixer, route: pRoute, mic: pMic, fx: pFx, smp: pSmp, sb: pSb, light: pLight, settings: pSettings, deck: pDeck };

// ---------- ستريم ديك ----------
let DKP = {}, DKL = null, dkAsk = {}; // الأيقونات، وقائمة برامج الكمبيوتر، واللي سألنا عن أيقونته
const dkId = z => z.k + z.v;
// صورة الزر: أيقونة البرنامج أو الملف، والموقع له كرة، والفاضي زائد
const dkGlyph = z => z.k > 3 ? dwIcon(z.k, z.v) : I[!z.k ? 'plus' : z.k === 3 ? 'globe' : z.k === 2 ? 'folder' : 'play'];
const dkName = z => z.k > 3 ? dwName(z.k, z.v, z.n, C.lang) : z.n;
// حالة OBS ودسكورد، والشاشات والبرامج الشغالة
let OBS = { st: '' }, DC = { up: false }, DCV = '', DKW = null;
window.DKO = (o, d, via) => { OBS = o; DC = d; DCV = via || ''; if (popEl && popEl._live) popEl._live(); sync(); };
window.DKS = o => { DKW = o; if (popEl && popEl._list) popEl._list(); };
window.DKN = d => { const w = dwSay(d, C.lang); toast(w.text, d.bad); };
function dkPics() {
  const l = S.deck.keys.map(z => z.k === 4 && z.v.startsWith('share\napp\n') ? { k: 2, v: z.v.slice(10) } : z).filter(z => (z.k === 1 || z.k === 2) && !(dkId(z) in DKP) && !dkAsk[dkId(z)]);
  if (!l.length) return;
  l.forEach(z => dkAsk[dkId(z)] = 1);
  post({ t: 'deckpics', l: l.map(z => [z.k, z.v]) });
}
window.DKI = o => { Object.assign(DKP, o); if (popEl && popEl._pics) popEl._pics(o); sync(); };
window.DKA = l => { DKL = l; if (popEl && popEl._list) popEl._list(); };
// الزر يفتح شي: القسم شغال وعليه شي. الفاضي يبقى على شغله
const dkOn = i => !!(S.deck.on && S.deck.keys[i].k);
// ضغطة على زر في صورة الجهاز
const dkHit = i => post({ t: 'deckgo', i });
function dkDraw(sv) {
  for (let i = 0; i < 6; i++) sv.classList.toggle('dk' + i, dkOn(i));
  if (!S.deck.on) return;
  dkPics();
  $$('.dkm', sv).forEach(g => {
    const z = S.deck.keys[+g.dataset.dk], pic = DKP[dkId(z)], h = (pic || '') + dkId(z);
    if (g._h === h) return;
    g._h = h;
    g.innerHTML = pic ? '<image width="24" height="24"/>' : `<g fill="none" stroke="#e8e8e8" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">${dkGlyph(z)}</g>`;
    if (pic) $('image', g).setAttribute('href', pic);
  });
}
const dkSet = (i, k, v, n) => { S.deck.keys[i] = { k, v, n }; post({ t: 'deckkey', i, k, v, n }); closePop(); sync(); };
function dkSite(i) {
  const z = S.deck.keys[i], b = el(`<div class="mpn"><input class="inp" dir="ltr" maxlength="2000" spellcheck="false" placeholder="youtube.com"><small class="bad"></small></div>`);
  const inp = $('input', b), er = $('small', b);
  if (z.k === 3) inp.value = z.v;
  inp.oninput = () => er.textContent = '';
  mpDlg(t('dk_site_t'), '', [[t('mp_x')], [t('dk_ok'), () => {
    const v = inp.value.trim(), u = /^https?:\/\//i.test(v) ? v : 'https://' + v;
    let h = ''; try { h = new URL(u).hostname; } catch { }
    if (!v || /\s|\\/.test(v) || !/^[^.].*\.[^.]+$/.test(h) || (u !== v && v.includes('://'))) { er.textContent = t('dk_site_bad'); inp.focus(); return false; }
    dkSet(i, 3, u, h.replace(/^www\./, ''));
  }, true]], b);
}
// الربط مع دسكورد العادي: مرة وحدة من صفحة الاختصارات فيه
const DKE = { mute: 'Toggle Mute', deaf: 'Toggle Deafen', share: 'Toggle Screen Share', cam: 'Toggle Camera', leave: 'Disconnect from Voice Channel', clip: 'Save Clip', hide: 'Toggle Streamer Mode', board: 'Open Soundboard (Hold)', ptt: 'Push to Talk (Normal)', ptm: 'Push to Mute' };
function dkSteps(l) { return el(`<ol class="dkg3">${l.map(x => `<li><div>${x}</div></li>`).join('')}</ol>`); }
function dkGuide(v) {
  const p = v.split('\n')[0], g = t('dk_g'), b = el('<div></div>'), o = dkSteps([g[0], g[1](esc(DKE[p])), g[2]]);
  const op = el(`<button class="btn sm">${esc(t('dk_g_o'))}</button>`), se = el(`<button class="btn sm">${esc(t('dk_g_s'))}</button>`), li = $$('li>div', o);
  op.onclick = () => post({ t: 'dcopen' });
  se.onclick = () => { se.disabled = true; se.textContent = t('dk_g_s2'); post({ t: 'decksend', v, wait: 3 }); setTimeout(() => { se.disabled = false; se.textContent = t('dk_g_s'); }, 3400); };
  li[0].append(document.createElement('br'), op); li[2].append(document.createElement('br'), se);
  b.append(o);
  mpDlg(t('dk_g_t')(dwOf(C.lang).chat[p]), t('dk_g_n'), [[t('dk_ok'), null, true]], b);
}
function dkObsGuide() { mpDlg(t('dk_o_t'), '', [[t('dk_ok'), null, true]], dkSteps(t('dk_o'))); }
// دسكورد العادي (DCV: new فينكس، old القديم، link نسخ ثانية، فاضي = مقفل) البرنامج يضغط أزراره لحاله، إلا أوامر ما لها زر فيه
const dkCan = v => {
  const p = v.split('\n'), key = DCV === 'old' || DCV === 'link';
  if (['clip', 'hide', 'board'].includes(p[0])) return 'dc';
  if (!DCV) return 'dshut';
  if (p[0] === 'share') return !key ? '' : p[1] ? 'dnew' : 'dc';
  return DCV === 'link' ? 'dc' : '';
};
// وش يحتاج الزر عشان يشتغل: فاضي = جاهز
const dkNeed = z => z.k === 4 ? !DC.up ? dkCan(z.v) : (DC.soon || []).includes(z.v) ? 'soon' : '' : z.k === 5 && OBS.st && OBS.st !== 'ok' ? OBS.st : '';
let dkTab = 0;
function dkPop(a, i) {
  if (popEl && popEl._src === a) return closePop();
  closePop();
  const z = S.deck.keys[i], w = dwOf(C.lang);
  let tab = z.k ? Math.max(0, z.k - 3) : dkTab, sub = false;
  const p = el(`<div class="cp dkp"><div class="dkt3"></div><div class="dkw"></div><div class="dkh"></div><input class="inp" spellcheck="false"><div class="dkl"></div></div>`);
  const inp = $('input', p), list = $('.dkl', p), head = $('.dkh', p), files = $('.dkw', p), tabs = $('.dkt3', p);
  t('dk_t').forEach((n, k) => { const b = el(`<button>${esc(n)}</button>`); b.onclick = () => { dkTab = tab = k; sub = false; inp.value = ''; list.scrollTop = 0; show(); }; tabs.appendChild(b); });
  [['filep', 'dk_file', () => post({ t: 'deckpick', i })], ['folder', 'dk_dir', () => post({ t: 'deckpick', i, dir: true })], ['globe', 'dk_site', () => dkSite(i)]].forEach(([c, k, f]) => {
    const b = el(`<button class="btn sm">${ic(c)}${esc(t(k))}</button>`);
    b.onclick = () => { closePop(); f(); };
    files.appendChild(b);
  });
  const imgs = {};
  // سطر في القائمة. pic = معرّف أيقونة برنامج، وإلا g = رسمة
  const line = (n, o = {}) => {
    const b = el(`<button class="pi${o.more ? ' two' : ''}">${o.pic ? '<img alt="">' : `<div class="gl"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round">${o.g}</svg></div>`}<span></span>${o.sub ? '<div class="ch"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="m9 5 7 7-7 7"/></svg></div>' : ''}</button>`), sp = $('span', b);
    sp.textContent = b.title = n;
    if (o.more) { const m = el('<small></small>'); m.textContent = o.more; sp.appendChild(m); }
    if (o.pic) { const m = $('img', b); if (DKP[o.pic]) m.src = DKP[o.pic]; else imgs[o.pic] = m; }
    b.classList.toggle('on', !!o.on); b.classList.toggle('no', !!o.no);
    if (!o.no) b.onclick = o.f;
    list.appendChild(b); return b;
  };
  const title = n => { const s = el('<div class="ps"></div>'); s.textContent = n; list.appendChild(s); };
  const none = n => list.appendChild(el(`<div class="pe">${esc(n)}</div>`));
  const is = (k, v) => S.deck.keys[i].k === k && S.deck.keys[i].v === v;
  const pick = (v, n) => { dkSet(i, 4, v, n); if (dkNeed({ k: 4, v }) === 'dc') dkGuide(v); };
  const apps = q => {
    const l = (DKL || []).filter(x => x[0].toLowerCase().includes(q));
    if (!l.length) return none(t(DKL ? 'dk_none' : 'sb_load'));
    l.forEach(([n, v]) => line(n, { pic: '1' + v, on: is(1, v), f: () => dkSet(i, 1, v, n) }));
  };
  const chat = () => Object.keys(w.chat).forEach(k => k === 'share'
    ? line(w.sh, { g: DG.share, more: w.sh_m, sub: true, on: z.k === 4 && z.v.startsWith('share'), f: () => { sub = true; list.scrollTop = 0; DKW = null; post({ t: 'sharelist' }); show(); } })
    : line(w.chat[k], { g: DG[k], more: w.more[k], on: is(4, k), f: () => pick(k, w.chat[k]) }));
  const old = () => !DC.up && (DCV === 'old' || DCV === 'link');
  const share = () => {
    line(t('dk_sh_g'), { g: DG.game, more: DKW && DKW.game ? t('dk_sh_g2')(DKW.game) : t('dk_sh_g1'), on: is(4, 'share'), f: () => pick('share', w.chat.share) });
    if (!DKW) return none(t('sb_load'));
    const no = old();
    DKW.screens.forEach(s => { const v = 'share\nscreen\n' + s.n; line(t('dk_scr')(s.n), { g: DG.share, more: `${s.w} × ${s.h}${s.main ? ' · ' + t('dk_scr1') : ''}`, no, on: is(4, v), f: () => pick(v, w.scr(s.n)) }); });
    if (DKW.apps.length) title(t('dk_sh_a'));
    const ask = DKW.apps.filter(x => !(('2' + x.v) in DKP) && !dkAsk['2' + x.v]);
    if (ask.length) { ask.forEach(x => dkAsk['2' + x.v] = 1); post({ t: 'deckpics', l: ask.map(x => [2, x.v]) }); }
    DKW.apps.forEach(x => { const v = 'share\napp\n' + x.v; line(x.n, { pic: '2' + x.v, more: x.t !== x.n ? x.t : '', no, on: is(4, v), f: () => pick(v, x.n) }); });
  };
  const obs = q => {
    const hit = n => n.toLowerCase().includes(q), put = v => () => dkSet(i, 5, v, v.split('\n').pop());
    let any = false;
    const grp = (n, l) => { if (!l.length) return; any = true; title(n); l.forEach(([nm, v, g, more, on]) => line(nm, { g, more, on: is(5, v), f: put(v) }).classList.toggle('lit', !!on)); };
    grp(t('dk_o_m'), Object.keys(w.obs).filter(k => hit(w.obs[k]) || hit(w.obsm[k])).map(k => [w.obs[k], k, DG[k], w.obsm[k]]));
    const sc = OBS.scenes || [];
    grp(t('dk_o_s'), sc.filter(s => hit(s.n)).map(s => [s.n, 'scene\n' + s.n, DG.scene]));
    sc.forEach(s => { const seen = {}; grp(t('dk_o_i')(s.n), s.items.filter(x => (hit(x.n) || hit(s.n)) && !seen[x.n] && (seen[x.n] = 1)).map(x => [x.n, `show\n${s.n}\n${x.n}`, DG.show])); });
    grp(t('dk_o_a'), (OBS.inputs || []).filter(x => hit(x[0])).map(x => [x[0], 'mute\n' + x[0], DG.vol]));
    if (!any) none(t('dk_none2'));
  };
  const hint = () => {
    head.style.display = tab ? '' : 'none';
    if (!tab) return;
    const ok = tab === 1 ? DC.up || !!DCV : OBS.st === 'ok';
    head.classList.toggle('ok', ok);
    head.innerHTML = '<i></i><div></div>';
    const d = $('div', head);
    if (tab === 1 && sub) {
      d.innerHTML = `<b>${esc(t('dk_sh_t'))}</b>${old() ? '<br>' + esc(t('dk_sh_no')) : ''}`;
      const b = el(`<button class="btn sm">${esc(t('dk_back'))}</button>`); b.onclick = () => { sub = false; show(); }; head.appendChild(b); return;
    }
    if (tab === 1) d.textContent = t(DC.up ? 'dk_dc1' : DCV === 'link' ? 'dk_dc3' : DCV ? 'dk_dc2' : 'dk_dc0');
    else if (OBS.st === 'off') { d.innerHTML = `<b>${esc(t('dk_o_t'))}</b>`; d.appendChild(dkSteps(t('dk_o'))); }
    else d.textContent = t('dk_o_' + (OBS.st || 'wait'));
  };
  const draw = () => {
    const q = inp.value.trim().toLowerCase(), at = list.scrollTop;
    list.innerHTML = ''; for (const k in imgs) delete imgs[k];
    if (tab === 0) apps(q); else if (tab === 2) obs(q); else if (sub) share(); else chat();
    list.scrollTop = at;
  };
  const show = () => {
    $$('button', tabs).forEach((b, k) => b.classList.toggle('on', k === tab));
    files.style.display = tab ? 'none' : ''; inp.style.display = tab === 1 ? 'none' : '';
    inp.placeholder = t(tab ? 'dk_find2' : 'dk_find');
    hint(); draw(); place(p, a);
    if (tab !== 1) inp.focus({ preventScroll: true });
  };
  inp.oninput = () => { list.scrollTop = 0; draw(); };
  p.onkeydown = e => { e.stopPropagation(); if (e.key === 'Escape') closePop(); if (e.key === 'Enter' && e.target === inp) { const b = $('.pi', list); if (b) b.click(); } };
  let was = '';
  // حالة جديدة: نرسم بس لو تغير شي نعرضه، عشان القائمة ما ترجف
  p._live = () => { const n = JSON.stringify([DC.up, DCV, OBS.st, (OBS.scenes || []).map(s => [s.n, s.items.map(x => x.n)]), (OBS.inputs || []).map(x => x[0])]); if (n !== was) { was = n; hint(); draw(); } };
  p._list = draw; p._pics = o => { for (const k in o) if (imgs[k] && o[k]) imgs[k].src = o[k]; };
  $('#pop').appendChild(p); popEl = p; p._src = a;
  show();
  // القائمة تنقرا كل مرة: ممكن نزّل برنامج جديد
  post({ t: 'deckapps' }); post({ t: 'decklive' });
  setTimeout(() => document.addEventListener('pointerdown', outside, true));
}
function pDeck() {
  const root = el('<div class="pg dkpg"></div>');
  const n = el(`<div class="panel lwp"><div class="lwh"><div class="lwt"><b>${esc(T().nav.deck)}</b><p>${esc(t('deck_n'))}</p></div></div></div>`);
  $('.lwh', n).prepend(swt(() => S.deck.on, v => { S.deck.on = v; post({ t: 'deck', on: v }); sync(); }));
  // نفس أماكنها في الجهاز: الأربعة فوق والاثنين تحت
  const g = el('<div class="dkg"></div>');
  for (let i = 0; i < 6; i++) {
    const c = el(`<div class="panel dkc" data-i="${i}"><small></small><button class="dkb" data-popsrc><span class="dkx"></span><b></b></button><button class="dks"></button><div class="dkf"><button class="btn sm tr">${ic('play')}${esc(t('dk_try'))}</button><button class="btn sm rm" title="${esc(t('dk_rm'))}" aria-label="${esc(t('dk_rm'))}">${ic('trash')}</button></div></div>`);
    const b = $('.dkb', c), x = $('.dkx', c);
    b.onclick = () => dkPop(b, i);
    $('.tr', c).onclick = () => post({ t: 'deckgo', i });
    $('.rm', c).onclick = () => dkSet(i, 0, '', '');
    const st = $('.dks', c);
    st.onclick = () => { const z = S.deck.keys[i], n = dkNeed(z); if (n === 'dc') dkGuide(z.v); else if (n === 'off') dkObsGuide(); };
    bind(() => {
      const z = S.deck.keys[i], pic = DKP[dkId(z)], h = (pic || '') + dkId(z);
      $('small', c).textContent = i < 4 ? chName(S.faders[i].ch) : t(i === 4 ? 'bleep' : 'cough');
      $('b', c).textContent = b.title = z.k ? dkName(z) : t('dk_add');
      c.classList.toggle('set', !!z.k);
      const need = dkNeed(z), lit = (S.deck_lit || [])[i], w = t('dk_s');
      c.classList.toggle('lit', !need && lit > 0);
      st.disabled = !(need === 'dc' || need === 'off');
      st.classList.toggle('go', !st.disabled);
      st.textContent = need === 'dc' ? t('dk_how') : need === 'off' ? w.need : need ? w[need] || t('dk_o_' + need) : lit == null ? '' : lit ? w.on : w.off;
      if (x._h === h) return;
      x._h = h; x.innerHTML = pic ? '<img alt="">' : `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">${dkGlyph(z)}</svg>`;
      if (pic) $('img', x).src = pic;
    });
    g.appendChild(c);
  }
  bind(() => { n.classList.toggle('on', !!S.deck.on); g.classList.toggle('on', !!S.deck.on); dkPics(); });
  root.append(n, g);
  return root;
}

// ---------- من البرنامج ----------
window.INIT = i => {
  C = Object.assign(C, i.cfg || {}); VER = i.ver || VER;
  P = { profiles: i.profiles || [], mics: i.mics || [], last: i.last || '', last_mic: i.last_mic || '' };
  document.body.classList.toggle('nodeck', store('deck') === '0');
  if (!PAGES[page]) page = 'mixer';
  applyCfg(); shell();
  const go2 = () => {
    booted = true; status(); setTimeout(noteOpen, 400);
    if (S) { skey = structKey(); render(true); }
    $('#splash').classList.add('out'); $('#app').classList.add('in');
    setTimeout(() => tabi(true), 50);
  };
  if (C.anim && !location.hash.includes('fast')) setTimeout(go2, 1250); else go2();
};
window.CFG = c => {
  const old = C.lang;
  C = Object.assign(C, c); applyCfg();
  if (c.lang && c.lang !== old) { shell(); render(false); }
  else if (!recState && (page === 'settings' || page === 'mixer' || page === 'sb')) { const k = structKey(); if (k !== skey) { skey = k; render(false, true); } else sync(); }
};
window.ST = s => {
  const first = !S; S = s;
  trkT0 = Object.fromEntries((s.sb_trk || []).map(x => [x[3], trkT0[x[3]] || performance.now()]));
  if (s.rec_on) { if (!recT0) recT0 = Date.now() - (s.rec_ms || 0); } else recT0 = 0;
  if (!booted) return;
  const k = structKey();
  if (first || k !== skey) { skey = k; if (!recState) render(first); }
  else sync();
  askUi(); scrSync();
};
window.DROP = (x, y) => {
  if (!S || !S.sb) return;
  if (page === 'smp') return post({ t: 'sbdrop', i: padSlot(smP), more: true });
  const d = devicePixelRatio || 1, e = document.elementFromPoint(x / d, y / d), r = e && e.closest('.sbr');
  let i = r ? +r.dataset.i : S.sb.slots.findIndex(z => !z.file);
  if (i < 0) i = 0;
  post({ t: 'sbdrop', i });
  if (page !== 'sb') go('sb');
};
window.DEV = d => {
  const prev = D; D = d; status(); skinPaint();
  // تبويب السامبلر يطلع أول ما نعرف إن الجهاز كبير
  if ($('.tab') && !!$('.tab[data-p="smp"]') !== devFull()) shell();
  if (booted && S && d.conn && prev.mini !== d.mini) { skey = structKey(); render(false, true); }
  else if (booted && S && page === 'light' && prev.anim !== d.anim) { skey = structKey(); render(false, true); }
  else sync();
  scrSync();
};
window.LV = (db, fx) => { LVL = db; FXL = fx ?? -72; for (const f of lvs) f(db, FXL); };
window.HK = bad => { BAD = bad || []; if (booted && S && (page === 'settings' || page === 'sb') && !recState) { skey = structKey(); render(false, true); } };
window.W = m => { document.body.classList.toggle('max', !!m); const b = $('#mxb'); if (b) b.innerHTML = ic(m ? 'restore' : 'max'); };
window.PROFILES = p => { P = p; if (S && booted) render(false, page !== 'settings'); };
window.TOAST = (k, warn) => toast(t(k), warn);

// ---------- رسالة من المطور: تطلع مرة وحدة بنص البرنامج، بلغته. الاسم في قطعة من اليسار لليمين عشان نقطته ما تنقلب ----------
const NOTE = 'dm-suggest-1';
function noteOpen() {
  if (!C || C.note === NOTE || $('#note')) return;
  // بعد شاشة البداية، وما تطلع فوق نافذة ثانية
  if (!booted || $('#ask') || $('#mpd') || $('#upd')) { setTimeout(noteOpen, 900); return; }
  const a = el(`<div id="note" tabindex="-1"><div class="dlg"><div class="dh">${ic('chat')}<b>${esc(t('note_t'))}</b></div><p>${esc(t('note_1'))} <bdi dir="ltr" class="nm">o702.</bdi></p><p>${esc(t('note_2'))}</p><div class="db"><span class="sp"></span><button class="btn sm pri yes">${esc(t('note_ok'))}</button></div></div></div>`);
  document.body.appendChild(a); a.offsetWidth; a.classList.add('in');
  const done = () => { C.note = NOTE; post({ t: 'cfg', k: 'note', v: NOTE }); a.classList.remove('in'); setTimeout(() => a.remove(), 220); };
  $('.yes', a).onclick = done;
  a.onkeydown = e => { if (e.key === 'Escape' || e.key === 'Enter') done(); };
  a.focus({ preventScroll: true });
}

// ---------- التحديثات ----------
let NEW = null, UPS = null, updNo = ''; // النسخة الجديدة، وين وصل تنزيلها، والنسخة اللي قال لها "بعدين"
window.UPD = (n, open) => { NEW = n; updPaint(); if (open || n.version !== updNo) updOpen(open); };
window.UPD_AT = s => { UPS = s; updPaint(); if (s.err) updOpen(true); };
window.UPD_NO = v => { updNo = v; };
window.UPD_NONE = () => toast(t('upd_none'));
window.UPD_DONE = () => setTimeout(() => toast(t('upd_ok')), 1800);
function updOpen(force) {
  if (!NEW || $('#upd')) return;
  // بعد شاشة البداية، وما يطلع فوق نافذة ثانية
  if (!booted || $('#ask') || $('#mpd')) { setTimeout(() => updOpen(force), 900); return; }
  if (!force && NEW.version === updNo) return;
  const a = el('<div id="upd" tabindex="-1"></div>'); document.body.appendChild(a); a.offsetWidth; a.classList.add('in');
  a.onkeydown = e => { if (e.key === 'Escape') updClose(); };
  updPaint(); a.focus({ preventScroll: true });
}
function updClose() {
  const a = $('#upd'); if (!a || (UPS && !UPS.err)) return;
  updNo = NEW.version; UPS = null; post({ t: 'updno', v: updNo }); a.classList.remove('in'); setTimeout(() => a.remove(), 220);
}
function updPaint() {
  const b = $('#top .updb'); if (b) b.hidden = !NEW;
  const a = $('#upd'); if (!a || !NEW) return;
  const busy = UPS && !UPS.err, log = NEW.log || [], en = C.lang === 'en';
  const h = JSON.stringify([NEW.version, C.lang, !!busy, UPS && UPS.err]);
  if (a.dataset.h !== h) {
    a.dataset.h = h;
    const list = log.map(e => `<section><small dir="ltr">${esc(e.v)}</small><ul>${((en ? e.en : e.ar) || e.ar || []).map(x => `<li>${esc(x)}</li>`).join('')}</ul></section>`).join('');
    const note = busy ? t('upd_dl') : UPS && UPS.err ? t('upd_' + UPS.err) : t('upd_n');
    const foot = busy ? '<div class="msp"><i></i></div>' : `<div class="db"><span class="sp"></span><button class="btn sm no">${esc(t('later'))}</button><button class="btn sm pri yes">${esc(t('upd_go'))}</button></div>`;
    a.innerHTML = `<div class="dlg"><div class="dh">${ic('import')}<b>${esc(t('upd_t'))}</b></div>${list ? `<div class="ul">${list}</div>` : ''}<p class="${UPS && UPS.err ? 'bad' : ''}">${esc(note)}</p>${foot}</div>`;
    const y = $('.yes', a), n = $('.no', a);
    if (y) y.onclick = () => { UPS = { p: 0 }; updPaint(); post({ t: 'upd', go: true }); };
    if (n) n.onclick = updClose;
  }
  if (busy) { $('.msp i', a).style.width = (UPS.p || 0) + '%'; if (UPS.p >= 100) $('p', a).textContent = t('upd_re'); }
}

window.addEventListener('resize', () => { tabi(true); if (popEl) closePop(); });
document.addEventListener('contextmenu', e => { if (!e.target.closest('input')) e.preventDefault(); });

// ---------- معاينة بدون البرنامج ----------
function mockState() {
  const q = new URLSearchParams(location.hash.slice(1));
  const F = (ch, top, bottom) => ({ ch, mfn: 0, muted: false, all: false, top, bottom, style: 2, on: '34d3c4', off: '0a6b66', offs: 0 });
  const route = [...Array(8)].map((_, i) => [i !== 0, i !== 1, i === 0, false, i !== 0, false]);
  return {
    faders: [F(0, '34d3c4', '0a6b66'), F(5, '34d3c4', '0a6b66'), F(7, '34d3c4', '0a6b66'), F(3, '34d3c4', '0a6b66')], vol: [254, 128, 128, 90, 200, 183, 255, 154, 200, 0, 230], route,
    deck: { on: q.get('deck') === '1', keys: [...Array(6)].map((_, i) => q.get('deck') && i !== 2 ? { k: i === 4 ? 3 : 1, v: ['Discord', 'Steam', '', 'OBS Studio', 'https://youtube.com', 'Notepad'][i], n: ['Discord', 'Steam', '', 'OBS Studio', 'youtube.com', 'Notepad'][i] } : { k: 0, v: '', n: '' }) },
    cough: { toggle: false, mfn: 0, on: false, all: false, con: '34d3c4', coff: '0a6b66', offs: 0 }, bleep: { on: '34d3c4', off: '0a6b66', offs: 0 }, global: ['34d3c4', '000000'], accent: ['34d3c4', 'ffffff'],
    anim: { mode: 5, m1: 50, m2: 50, wf: 0, speed: 50 }, bright: true, mic: { kind: 1, gain: [40, 52, 30], gate: { on: true, thr: -39, atten: 100, attack: 0, release: 19, amount: 0 }, comp: { on: true, thr: 0, ratio: 9, attack: 1, release: 9, makeup: 0 }, eq: [2, 0, -2, 1, 3, 2], freq: [90, 160, 480, 1500, 4500, 7800], deess: 0, bleep: -20, gate_mode: 2, comp_select: 1 },
    mp: { list: ['DEFAULT (2)', 'GoXLR mini - Condenser', 'GoXLR mini - Dynamic', 'GoXLR mini - Headset', 'Stream'], cur: 'DEFAULT (2)', dirty: false },
    monitor: 0, source: '', mic_test: false, bleep_on: false, pressed: 0, mix2: false,
    fx: { preset: 'monster', pitch: -9, formant: -6, robot: 0, mega: 0, grit: 25, echo: 0, echo_ms: 280, reverb: 22, silver: 0, gain: 1, hq: true }, fx_on: true, fx_live: true, fx_err: '',
    solo: { on: /[#&]solo=1/.test(location.hash), v: 70 }, solo_live: !/[#&]swait=1/.test(location.hash), solo_err: /[#&]serr=1/.test(location.hash) ? 'nosample' : '',
    duck: { on: /[#&]duck=1/.test(location.hash), me: true, them: true, music: true, system: false }, duck_low: /[#&]low=1/.test(location.hash),
    sb: { slots: [{ name: 'ضحكة', file: 'laugh.mp3', gain: 100 }, { name: '', file: 'rec-19a2.wav', gain: 120 }, { name: 'Airhorn', file: 'airhorn.mp3', gain: 80 }, { name: '', file: '', gain: 100 }, { name: '', file: '', gain: 100 }], vol: 80, src: 2, back: /[#&]back=1/.test(location.hash), back_s: +((/[#&]backs=(\d+)/.exec(location.hash) || [])[1] || 30) },
    full: { ready: true, ex: Array.from({ length: 18 }, () => ({ on: '', off: '', offs: 0 })), dial: [['', '', ''], ['', '', ''], ['', '', ''], ['', '', '']], scr: ['', '', '', ''], pick: ['', '', '', ''], cur: 3, fx_on: true, bank: 0,
      fx: [['Big Verb', [0, 0, 15, 0]], ['Comms Radio', [0, 0, 0, 0], 'mega'], ['HardTune Music', [0, 0, 7, 0], 'hard'], ['Kid Robot', [12, 17, 13, 12], 'robot'], ['PitchDn Echo', [-12, -10, 0, 21]], ['Tank', [0, 0, 18, 6], 'mega']].map(([name, knob, k], i) => ({ name, knob, pwide: i === 2 || i === 3 || i === 5, gstyle: 0, slap: false, mega: k === 'mega', robot: k === 'robot', hard: k === 'hard', src: 0 })) },
    sb_play: [0], sb_len: [2.4, 3.1, 1.2, 0, 0], sb_err: '', sb_dir: 'C:\\Users\\You\\AppData\\Roaming\\InizioXlr\\sounds', rec_on: false, rec_busy: false, rec_ms: 0, pend: null, ask: false
  };
}
function mock(m) {
  if (m.t === 'ready') {
    const q = new URLSearchParams(location.hash.slice(1));
    if (q.get('theme')) C.theme = q.get('theme');
    if (q.get('skin')) C.skin = q.get('skin');
    if (q.get('lang')) C.lang = q.get('lang');
    if (q.get('anim') === '0') C.anim = false;
    C.hotkeys = { 'up:headphones': 'ctrl+alt+ArrowUp', 'down:headphones': 'ctrl+alt+ArrowDown', cough: 'ctrl+alt+KeyM', 'sb:0': 'F1', 'sb:1': 'F2', 'sb:2': 'F3', 'sb:3': 'F4', 'sb:4': 'F5', sbrec: 'F6', sbback: 'F7' };
    setTimeout(() => {
      INIT({ cfg: C, ver: '1.5.0', profiles: ['Default_-_Red.goxlr', 'Stream.goxlr'], mics: ['DEFAULT (2).goxlrMicProfile'], last: 'Default_-_Red', last_mic: 'DEFAULT (2)' });
      { const z = mockState(); if (q.get('full')) while (z.sb.slots.length < 12) z.sb.slots.push({ name: '', file: '', gain: 100 }); z.sb.slots.forEach(x => { x.mode = 1; x.rnd = false; x.more = []; });
        if (q.get('stack')) { Object.assign(z.sb.slots[0], { mode: +q.get('stack') - 1, a: 300, b: 1900, more: [{ name: 'طبول', file: 'drums.wav' }, { name: 'Crowd cheering at the stadium', file: 'crowd.mp3' }] }); z.sb_lens = [[2.4, 6.2, 11.4]]; z.sb_play = [0]; z.sb_trk = [[0, 0, false, 1]]; } else z.sb_trk = [];
        ST(z); }
      DEV(q.get('dev') ? { conn: false, msg: q.get('dev') } : { conn: true, msg: 'ok', mini: !q.get('full'), serial: 'S000000000000', made: '2020-07-23', model: 'GoXLRMini', fw: '1.2.1.49', drv: '5.12.0', anim: true, mix2: false });
      if (q.get('page')) setTimeout(() => go(q.get('page')), 50);
      if (q.get('upd')) setTimeout(() => UPD({ version: '1.8.0', log: [{ v: '1.8.0', ar: ['ثيمات جديدة للمكسر الكبير', 'الساوند بورد يشتغل أسرع'], en: ['New themes for the full-size GoXLR', 'The soundboard starts faster'] }, { v: '1.7.1', ar: ['إصلاح مغيّر الصوت مع بعض التعريفات'], en: ['Voice changer fixed with some drivers'] }] }), 100);
      if (q.get('ask')) setTimeout(() => { S.pend = { file: 'rec-x.wav', secs: 3.4 }; S.ask = true; ST(S); }, 200);
      if (q.get('rec')) setTimeout(() => { S.rec_on = true; S.rec_ms = 7400; ST(S); }, 200);
      let ph = 0; setInterval(() => { ph += .15; const v = -38 + Math.sin(ph) * 14 + Math.random() * 6; LV(v, S.fx_live ? v + 8 : -72); }, 33);
    }, 30);
  } else if (m.t === 'upd') { if (!m.go) return UPD_NONE(); let p = 0; const i = setInterval(() => { UPD_AT({ p: p += 10 }); if (p >= 100) clearInterval(i); }, 120); }
  else if (m.t === 'cfg') { C[m.k] = m.v; }
  else if (m.t === 'skin') { C.skin = m.v; }
  else if (m.t === 'assign') { S.faders[m.f].ch = m.ch; ST(S); }
  else if (m.t === 'solo') { setTimeout(() => { S.solo_live = m.v.on; ST(S); }, 600); }
  else if (m.t === 'fx') { setTimeout(() => { S.fx_live = m.on; ST(S); }, 600); }
  else if (m.t === 'rec') { if (S.rec_on) { S.rec_on = false; S.pend = { file: 'rec-x.wav', secs: 3.4 }; S.ask = true; } else { S.rec_on = true; S.rec_ms = 0; } ST(S); }
  else if (m.t === 'back') { S.sb.back = m.v; ST(S); }
  else if (m.t === 'backs') { S.sb.back_s = m.v; ST(S); }
  else if (m.t === 'backsave') { S.pend = { file: 'rec-y.wav', secs: S.sb.back_s }; S.ask = true; ST(S); }
  else if (m.t === 'recput') { S.sb.slots[m.i].file = S.pend.file; S.sb.slots[m.i].name = ''; S.pend = null; S.ask = false; ST(S); }
  else if (m.t === 'recask') { S.ask = false; ST(S); }
  else if (m.t === 'recdrop') { S.ask = false; S.pend = null; ST(S); }
  else if (m.t === 'sbplay') { const i = S.sb_play.indexOf(m.i); if (i >= 0) S.sb_play.splice(i, 1); else S.sb_play.push(m.i); ST(S); }
  else if (m.t === 'sbtrim') { const x = tracks(S.sb.slots[m.i])[m.k || 0]; x.a = m.a; x.b = m.b; ST(S); }
  else if (m.t === 'sbtry') { const on = trkOn(m.i, m.k); S.sb_trk = on ? [] : [[m.i, m.k, false, Date.now()]]; S.sb_play = on ? [] : [m.i]; ST(S); }
  else if (m.t === 'sbless') { const z = S.sb.slots[m.i], v = tracks(z).map(x => ({ name: x.name, file: x.file, a: x.a, b: x.b })); v.splice(m.k, 1); S.sb_lens[m.i].splice(m.k, 1); Object.assign(z, v[0], { more: v.slice(1) }); ST(S); }
  else if (m.t === 'sbclear') { Object.assign(S.sb.slots[m.i], { name: '', file: '', a: 0, b: 0, more: [] }); ST(S); }
  else if (m.t === 'sbadd') { S.sb.slots.push({ name: '', file: '', gain: 100 }); ST(S); }
  else if (m.t === 'sbdel') { S.sb.slots.pop(); ST(S); }
  else if (m.t === 'mute') { if (m.k === 'hold') { Object.assign(S.faders[m.f], { muted: true, all: true }); ST(S); } }
  else if (m.t === 'deckapps') { setTimeout(() => DKA(['Calculator', 'Discord', 'Google Chrome', 'Notepad', 'OBS Studio', 'Steam', 'برنامج عربي'].map(n => [n, n])), 60); }
  else if (m.t === 'sharelist') { setTimeout(() => DKS({ screens: [{ n: 1, w: 2560, h: 1440, main: true }, { n: 2, w: 1920, h: 1080 }], apps: [['Google Chrome', 'YouTube'], ['Notepad', 'notes.txt'], ['Rust', 'Rust']].map(([n, x]) => ({ v: 'C:\\' + n + '.exe', n, t: x })), game: 'Rust' }), 60); }
  else if (m.t === 'decklive') { const q = new URLSearchParams(location.hash.slice(1)), ok = q.get('obs') === 'ok'; DKO({ st: q.get('obs') || 'shut', cur: 'Game', scenes: ok ? [['Game', ['Game Capture', 'Camera', 'Alerts']], ['Just Chatting', ['Camera', 'Chat box']], ['نهاية البث', ['صورة']]].map(([n, l]) => ({ n, items: l.map((x, id) => ({ id, n: x, on: true, g: '' })) })) : [], inputs: ok ? [['Desktop Audio', false], ['Mic/Aux', true]] : [] }, { up: q.get('dc') === '1' }, q.get('via')); }
  else if (m.t === 'deckkey') { S.deck.keys[m.i] = { k: m.k, v: m.v, n: m.n }; S.deck_lit = S.deck.keys.map(z => z.k > 3 ? 1 : null); ST(S); }
  else if (m.t === 'deckpick') { S.deck.keys[m.i] = { k: 2, v: 'C:\\x', n: m.dir ? 'My folder' : 'My file' }; ST(S); }
}

if (MOCK) window.onerror = (m, u, l, c, e) => { document.title = 'ERR ' + m + ' @' + l; const d = document.createElement('pre'); d.style.cssText = 'position:fixed;bottom:0;left:0;z-index:999;color:#f55;background:#000;font:12px monospace;padding:6px'; d.textContent = m + ' line ' + l + ':' + c; document.body.appendChild(d); };
post({ t: 'ready' });
