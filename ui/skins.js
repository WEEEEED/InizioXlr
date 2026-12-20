// ثيمات الشكل: كل خلفية مرسومة بالكود هنا، بمقاس النافذة وحول مكان الجهاز. ما فيه ولا صورة جاهزة.
'use strict';
(() => {
  // ---------- أدوات ----------
  const TAU = Math.PI * 2;
  const rng = s => () => { s |= 0; s = s + 0x6D2B79F5 | 0; let t = Math.imul(s ^ s >>> 15, 1 | s); t = t + Math.imul(t ^ t >>> 7, 61 | t) ^ t; return ((t ^ t >>> 14) >>> 0) / 4294967296; };
  const rgb = h => [parseInt(h.slice(1, 3), 16), parseInt(h.slice(3, 5), 16), parseInt(h.slice(5, 7), 16)];
  const A = (h, a) => { const c = rgb(h); return `rgba(${c[0]},${c[1]},${c[2]},${a})`; };
  const M = (a, b, k) => { const x = rgb(a), y = rgb(b); return '#' + x.map((v, i) => Math.round(v + (y[i] - v) * k).toString(16).padStart(2, '0')).join(''); };
  const lin = (g, x0, y0, x1, y1, st) => { const r = g.createLinearGradient(x0, y0, x1, y1); st.forEach(([p, c]) => r.addColorStop(p, c)); return r; };
  const add = (g, f) => { g.save(); g.globalCompositeOperation = 'lighter'; f(); g.restore(); };
  function fill(g, W, H, st) { g.fillStyle = lin(g, 0, 0, 0, H, st); g.fillRect(0, 0, W, H); }
  function glow(g, x, y, r, c, a, sx = 1) {
    g.save(); g.translate(x, y); g.scale(sx, 1);
    const q = g.createRadialGradient(0, 0, 0, 0, 0, r);
    q.addColorStop(0, A(c, a)); q.addColorStop(.35, A(c, a * .45)); q.addColorStop(.7, A(c, a * .11)); q.addColorStop(1, A(c, 0));
    g.fillStyle = q; g.beginPath(); g.arc(0, 0, r, 0, TAU); g.fill(); g.restore();
  }
  function stars(g, W, H, n, seed, c = '#ffffff', a = .8) {
    const r = rng(seed);
    for (let i = 0; i < n; i++) {
      const x = r() * W, y = r() * H, s = .4 + r() ** 4 * 1.5, o = a * (.2 + .8 * r());
      g.fillStyle = A(c, o); g.beginPath(); g.arc(x, y, s, 0, TAU); g.fill();
      if (s > 1.35) { g.strokeStyle = A(c, o * .5); g.lineWidth = .6; g.beginPath(); g.moveTo(x - 5, y); g.lineTo(x + 5, y); g.moveTo(x, y - 5); g.lineTo(x, y + 5); g.stroke(); }
    }
  }
  // قماش من خيوط ضوء
  function silk(g, o) {
    const { x, y, len, rot = 0, n = 90, amp = 40, f1 = 2.2, f2 = 3.1, ph = 0, spread = 70, c, c2 = '#ffffff', a = .1, lw = 1, twist = 1.4 } = o;
    g.save(); g.globalCompositeOperation = 'lighter'; g.translate(x, y); g.rotate(rot); g.lineWidth = lw; g.lineCap = 'round';
    for (let i = 0; i < n; i++) {
      const k = i / (n - 1), e = Math.abs(k - .5) * 2, edge = k < .035 || k > .965;
      const al = a * (edge ? 4.6 : 1.2 + 2.3 * e ** 3), cc = edge ? M(c, c2, .45) : M(c, c2, .12 * e);
      g.strokeStyle = lin(g, -len / 2, 0, len / 2, 0, [[0, A(cc, 0)], [.25, A(cc, al * .7)], [.55, A(cc, al)], [.82, A(cc, al * .8)], [1, A(cc, 0)]]);
      g.beginPath();
      for (let j = 0; j <= 56; j++) {
        const t = j / 56, yy = amp * Math.sin(t * f1 * Math.PI + ph + k * .55) + (k - .5) * spread * Math.sin(t * f2 * Math.PI * .5 + ph * twist + k * .7) + amp * .35 * Math.sin(t * 7 + ph * 2 + k);
        j ? g.lineTo((t - .5) * len, yy) : g.moveTo((t - .5) * len, yy);
      }
      g.stroke();
    }
    g.restore();
  }
  // شرائح زجاج مايلة
  function shards(g, o) {
    const { x, y, n = 9, len = 420, gap = 34, w = 26, rot = -.9, c, c2 = '#ffffff', seed = 1, a = .5 } = o, r = rng(seed);
    g.save(); g.translate(x, y); g.rotate(rot);
    for (let i = 0; i < n; i++) {
      const yy = (i - n / 2) * gap + (r() - .5) * gap * .9, ww = w * (.35 + r() * 1.1), l = len * (.55 + r() * .6), s = -len * .5 + r() * len * .25, al = a * (.35 + .65 * r());
      const p = [[s, yy], [s + l * .62, yy - ww * .55], [s + l, yy + ww * .1], [s + l * .5, yy + ww * .62]];
      const pa = q => { g.beginPath(); q.forEach(([a1, b1], k) => k ? g.lineTo(a1, b1) : g.moveTo(a1, b1)); g.closePath(); };
      pa(p); g.fillStyle = lin(g, s, 0, s + l, 0, [[0, A(c, 0)], [.45, A(M(c, '#000000', .45), al * .9)], [.8, A(c, al * .75)], [1, A(M(c, c2, .35), al)]]); g.fill();
      pa([p[0], p[1], p[2]]); g.fillStyle = lin(g, s, 0, s + l, 0, [[0, A(c, 0)], [.7, A(c, al * .35)], [1, A(c2, al * .5)]]); g.fill();
      g.save(); g.globalCompositeOperation = 'lighter';
      g.strokeStyle = lin(g, s, 0, s + l, 0, [[0, A(c, 0)], [.6, A(c, al)], [1, A(M(c, c2, .7), Math.min(1, al * 1.7))]]); g.lineWidth = 1.2;
      g.beginPath(); g.moveTo(...p[0]); g.lineTo(...p[1]); g.lineTo(...p[2]); g.stroke(); g.restore();
    }
    g.restore();
  }
  // خطوط سهم مزخرفة
  function chevrons(g, x, y, s, c, a, n = 5) {
    add(g, () => {
      for (let i = 0; i < n; i++) {
        const q = s * (1 - i * .16), xx = x - i * s * .28, al = a * (1 - i / n * .75);
        g.lineWidth = i ? 1.2 : 2.4; g.strokeStyle = lin(g, xx - q, y - q, xx, y, [[0, A(c, 0)], [1, A(M(c, '#ffffff', i ? .15 : .5), al)]]);
        g.beginPath(); g.moveTo(xx - q, y - q); g.lineTo(xx, y); g.stroke();
        g.strokeStyle = lin(g, xx - q, y + q, xx, y, [[0, A(c, 0)], [1, A(M(c, '#ffffff', i ? .15 : .5), al)]]);
        g.beginPath(); g.moveTo(xx - q, y + q); g.lineTo(xx, y); g.stroke();
      }
    });
  }
  function dust(g, W, H, n, seed, c, a, band) {
    const r = rng(seed);
    add(g, () => { for (let i = 0; i < n; i++) { const t = r(), x = t * W, y = band ? band(t) + (r() + r() + r() - 1.5) * H * .22 : r() * H, s = .4 + r() ** 5 * 2.4; g.fillStyle = A(M(c, '#ffffff', r() * .6), a * (.15 + .85 * r())); g.beginPath(); g.arc(x, y, s, 0, TAU); g.fill(); if (s > 1.7) glow(g, x, y, s * 6, c, a * .5); } });
  }
  function moon(g, x, y, r, c, o = {}) {
    const { halo = 1, cr = .16, dark = M(c, '#000000', .35) } = o;
    if (halo) add(g, () => { glow(g, x, y, r * 4.2, c, .26 * halo); glow(g, x, y, r * 2, c, .34 * halo); });
    g.save(); g.beginPath(); g.arc(x, y, r, 0, TAU); g.clip();
    const q = g.createRadialGradient(x - r * .3, y - r * .35, r * .1, x, y, r * 1.05); q.addColorStop(0, M(c, '#ffffff', .72)); q.addColorStop(.6, M(c, '#ffffff', .3)); q.addColorStop(1, c);
    g.fillStyle = q; g.fillRect(x - r, y - r, r * 2, r * 2);
    const R = rng(7);
    for (let i = 0; i < 26; i++) { const a = R() * TAU, d = Math.sqrt(R()) * r * .95, s = r * (.07 + R() ** 2 * .34), cx = x + Math.cos(a) * d, cy = y + Math.sin(a) * d, k = g.createRadialGradient(cx, cy, 0, cx, cy, s); k.addColorStop(0, A(dark, cr * 1.5)); k.addColorStop(.75, A(dark, cr)); k.addColorStop(1, A(dark, 0)); g.fillStyle = k; g.fillRect(cx - s, cy - s, s * 2, s * 2); }
    g.restore();
  }
  // غيمة أنمي بتظليل طبقات
  function cloud(g, x, y, w, h, tones, seed, a = 1, flip = false) {
    const r = rng(seed), sc = Math.min(2, Math.abs(g.getTransform().d) || 1), pad = h * .6, cw = w + pad * 2, ch = h * 1.35 + pad, cv = document.createElement('canvas');
    cv.width = Math.max(2, cw * sc); cv.height = Math.max(2, ch * sc);
    const q = cv.getContext('2d'); q.scale(sc, sc); q.translate(cw / 2, h + pad * .7); if (flip) q.scale(-1, 1);
    const pf = [], n = Math.max(6, Math.round(w / h * 5)), pk = .3 + r() * .4;
    for (let i = 0; i < n; i++) {
      const t = i / (n - 1), u = t < pk ? t / pk : (1 - t) / (1 - pk), env = h * Math.pow(Math.max(0, u), .8) * (.62 + .38 * r());
      for (let yy = 0; yy <= env; yy += h * .17) { const rr = h * (.12 + .17 * r()) * (1 - yy / h * .3); pf.push([(t - .5) * w + (r() - .5) * h * .2, -yy + rr * .4, rr]); }
    }
    const un = (dx, dy, k, c) => { q.fillStyle = c; q.beginPath(); pf.forEach(([px, py, pr]) => { q.moveTo(px + dx + pr * k, py + dy); q.arc(px + dx, py + dy, pr * k, 0, TAU); }); q.fill(); };
    un(0, 0, 1, tones[0]); q.globalCompositeOperation = 'source-atop';
    un(h * .02, h * .035, .98, tones[1]); un(h * .05, h * .13, .95, tones[2]); un(h * .09, h * .3, .95, tones[3] || tones[2]);
    q.globalCompositeOperation = 'destination-out'; q.fillStyle = lin(q, 0, -h * .5, 0, h * .34, [[0, 'rgba(0,0,0,0)'], [.45, 'rgba(0,0,0,.35)'], [1, 'rgba(0,0,0,1)']]); q.fillRect(-cw, -h * .5, cw * 2, h * 2);
    g.save(); g.globalAlpha = a; g.drawImage(cv, x - cw / 2, y - h - pad * .7, cw, ch); g.restore(); cv.width = cv.height = 1;
  }
  function ridge(g, W, yb, amp, seed, c, H, rough = 1) {
    const r = rng(seed), p = [...Array(6)].map(() => [r() * TAU, r()]);
    g.fillStyle = c; g.beginPath(); g.moveTo(0, H);
    for (let x = 0; x <= W + 6; x += 6) { const t = x / 420; let v = 0; for (let o = 0; o < 6; o++) v += (1 - Math.abs(Math.sin(t * (1 << o) * .9 + p[o][0]))) * Math.pow(.5, o) * (o > 2 ? rough : 1); g.lineTo(x, yb - amp * (v - .6)); }
    g.lineTo(W, H); g.closePath(); g.fill();
  }
  function smooth(g, p) { g.beginPath(); g.moveTo(p[0][0], p[0][1]); for (let i = 0; i < p.length - 1; i++) { const a = p[Math.max(0, i - 1)], b = p[i], c = p[i + 1], d = p[Math.min(p.length - 1, i + 2)]; g.bezierCurveTo(b[0] + (c[0] - a[0]) / 6, b[1] + (c[1] - a[1]) / 6, c[0] - (d[0] - b[0]) / 6, c[1] - (d[1] - b[1]) / 6, c[0], c[1]); } }

  // ---------- ساكورا ----------
  function flower(g, x, y, s, rot, c, deep) {
    g.save(); g.translate(x, y); g.rotate(rot); g.scale(s, s * (.62 + .38 * Math.abs(Math.cos(rot * 3))));
    for (let i = 0; i < 5; i++) { g.rotate(TAU / 5); g.fillStyle = c; g.beginPath(); g.moveTo(0, 0); g.bezierCurveTo(-.62, -.35, -.5, -1.02, -.14, -1.02); g.lineTo(0, -.84); g.lineTo(.14, -1.02); g.bezierCurveTo(.5, -1.02, .62, -.35, 0, 0); g.fill(); }
    g.fillStyle = deep; g.beginPath(); g.arc(0, 0, .22, 0, TAU); g.fill(); g.restore();
  }
  function branch(g, x, y, ang, len, w, d, r, o) {
    const n = 5; let cx = x, cy = y, a = ang; const pts = [[x, y]];
    for (let i = 0; i < n; i++) { a += (r() - .5) * .42 + (o.bend || 0); cx += Math.cos(a) * len / n; cy += Math.sin(a) * len / n; pts.push([cx, cy]); }
    g.strokeStyle = o.bark; g.lineWidth = w; g.lineCap = 'round'; smooth(g, pts); g.stroke();
    if (d > 0) for (let i = 1; i < pts.length; i++) if (r() < .86) branch(g, pts[i][0], pts[i][1], a + (r() < .5 ? -1 : 1) * (.45 + r() * .6), len * (.38 + r() * .22), w * .55, d - 1, r, o);
    if (d < 2) for (let i = 1; i < pts.length; i++) { const k = d ? 2 : 4; for (let j = 0; j < k; j++) if (r() < o.den) o.fl.push([pts[i][0] + (r() - .5) * 20, pts[i][1] + (r() - .5) * 17, o.s * (.55 + r() * .75), r() * TAU, r()]); }
  }
  function sakura(g, x, y, ang, len, seed, o) {
    const r = rng(seed), q = { bark: o.bark, den: o.den ?? .75, s: o.s ?? 6.5, bend: o.bend, fl: [] };
    branch(g, x, y, ang, len, o.w ?? 7, 2, r, q);
    q.fl.sort((a, b) => a[4] - b[4]).forEach(([fx, fy, s, rot, k]) => flower(g, fx, fy, s, rot, M(o.dk, o.lt, k), M(o.dk, '#000000', .25)));
  }
  function pagoda(g, x, yb, s, c, rim, tiers = 4) {
    g.save(); g.translate(x, yb); g.scale(s, s);
    let y = 0, w = 58;
    const roof = (yy, rw, rh, bw) => {
      g.fillStyle = c; g.beginPath(); g.moveTo(-rw, yy - 5); g.quadraticCurveTo(-rw * .72, yy + 1, -rw * .5, yy + 1); g.lineTo(rw * .5, yy + 1); g.quadraticCurveTo(rw * .72, yy + 1, rw, yy - 5); g.quadraticCurveTo(rw * .55, yy - rh * .45, bw, yy - rh); g.lineTo(-bw, yy - rh); g.quadraticCurveTo(-rw * .55, yy - rh * .45, -rw, yy - 5); g.fill();
      g.strokeStyle = rim; g.lineWidth = 1.1; g.beginPath(); g.moveTo(-rw, yy - 5); g.quadraticCurveTo(-rw * .55, yy - rh * .45, -bw, yy - rh); g.lineTo(bw, yy - rh); g.stroke();
    };
    g.fillStyle = c; g.fillRect(-w * .9, -7, w * 1.8, 8); y = -7;
    for (let i = 0; i < tiers; i++) {
      const bh = 19 - i * 1.6, bw = w * .56; g.fillStyle = c; g.fillRect(-bw, y - bh, bw * 2, bh + 2);
      g.fillStyle = rim; g.globalAlpha = .5; for (let k = -2; k <= 2; k++) g.fillRect(k * bw * .36 - bw * .09, y - bh + 6, bw * .18, bh - 8); g.globalAlpha = 1;
      y -= bh; roof(y, w * 1.06, 17 - i, w * .44); y -= 15 - i; w *= .83;
    }
    g.strokeStyle = c; g.lineWidth = 3; g.beginPath(); g.moveTo(0, y + 4); g.lineTo(0, y - 30); g.stroke(); g.lineWidth = 1.6; for (let k = 0; k < 4; k++) { g.beginPath(); g.ellipse(0, y - 4 - k * 5, 5 - k * .9, 1.5, 0, 0, TAU); g.stroke(); }
    g.restore();
  }
  function torii(g, x, yb, s, c, rim) {
    g.save(); g.translate(x, yb); g.scale(s, s); g.fillStyle = c;
    const post = k => { g.beginPath(); g.moveTo(k * 40 - 5, 0); g.lineTo(k * 36 - 4, -96); g.lineTo(k * 36 + 4, -96); g.lineTo(k * 40 + 5, 0); g.fill(); g.fillRect(k * 40 - 8, -6, 16, 7); };
    post(-1); post(1); g.fillRect(-48, -78, 96, 7); g.fillRect(-4, -94, 8, 18);
    g.beginPath(); g.moveTo(-64, -108); g.quadraticCurveTo(0, -96, 64, -108); g.lineTo(60, -95); g.quadraticCurveTo(0, -87, -60, -95); g.fill();
    g.strokeStyle = rim; g.lineWidth = 1.4; g.beginPath(); g.moveTo(-64, -108); g.quadraticCurveTo(0, -96, 64, -108); g.moveTo(-48, -78); g.lineTo(48, -78); g.stroke(); g.restore();
  }
  // ---------- شخصيات ظل من رسمنا ----------
  function sitter(g, x, y, s, c, rim) {
    g.save(); g.translate(x, y); g.scale(s, s); g.lineCap = g.lineJoin = 'round';
    const limb = (w, p) => { g.lineWidth = w; smooth(g, p); g.stroke(); };
    const body = () => {
      g.lineWidth = 2.6; g.beginPath(); g.moveTo(-22, -82); g.lineTo(13, -33); g.stroke(); g.lineWidth = 5; g.beginPath(); g.moveTo(-22, -82); g.lineTo(-16, -74); g.stroke();
      limb(2.6, [[-5, -71], [-17, -74], [-27, -69], [-39, -73]]); limb(2.2, [[-5, -70], [-16, -68], [-25, -62], [-36, -63]]);
      g.beginPath(); g.moveTo(-8, -58); g.quadraticCurveTo(-14, -34, -15, -12); g.quadraticCurveTo(-14, 1, 4, 1); g.lineTo(16, -2); g.quadraticCurveTo(12, -30, 12, -54); g.quadraticCurveTo(2, -62, -8, -58); g.fill();
      limb(12, [[2, -7], [18, -19], [29, -27]]); limb(9.5, [[29, -27], [31, -12], [30, 3]]); limb(6, [[30, 3], [38, 4]]);
      limb(11.5, [[0, -4], [14, -4], [25, 1]]); limb(9, [[25, 1], [24, 15], [20, 29]]); limb(5.5, [[20, 29], [27, 33]]);
      limb(7.5, [[8, -50], [17, -38], [29, -31]]);
      limb(6.5, [[1, -62], [1, -56]]); g.beginPath(); g.ellipse(2, -72, 8.6, 9.6, 0, 0, TAU); g.fill();
      g.beginPath(); [[10, -73], [14, -80], [9, -80], [12, -89], [5, -84], [3, -94], [-2, -85], [-9, -92], [-8, -82], [-17, -83], [-10, -76], [-16, -71], [-8, -70], [-9, -64], [-3, -66]].forEach(([a, b], i) => i ? g.lineTo(a, b) : g.moveTo(a, b)); g.closePath(); g.fill();
    };
    if (rim) { g.save(); g.translate(1.5, -1.1); g.fillStyle = g.strokeStyle = rim; body(); g.restore(); }
    g.fillStyle = g.strokeStyle = c; body(); g.restore();
  }
  function wanderer(g, x, y, s, c, rim) {
    g.save(); g.translate(x, y); g.scale(s, s); g.lineCap = g.lineJoin = 'round';
    const body = () => {
      g.beginPath(); g.moveTo(-9, -117); g.bezierCurveTo(-27, -113, -31, -97, -34, -78); g.bezierCurveTo(-38, -48, -42, -24, -50, 2); g.lineTo(-40, -3); g.lineTo(-33, 4); g.lineTo(-20, -1); g.lineTo(-8, 5); g.lineTo(5, 0); g.lineTo(20, 5); g.lineTo(31, -1); g.lineTo(52, 3); g.bezierCurveTo(66, -6, 72, -18, 84, -22); g.bezierCurveTo(62, -34, 42, -48, 36, -78); g.bezierCurveTo(32, -97, 27, -113, 9, -117); g.closePath(); g.fill();
      g.beginPath(); g.moveTo(-19, -113); g.lineTo(-14, -133); g.lineTo(15, -132); g.lineTo(20, -113); g.closePath(); g.fill();
      g.beginPath(); g.ellipse(0, -136, 9, 11, 0, 0, TAU); g.fill();
      g.beginPath(); g.moveTo(-34, -134); g.quadraticCurveTo(-13, -146, 1, -161); g.quadraticCurveTo(14, -146, 35, -133); g.quadraticCurveTo(0, -126, -34, -134); g.fill();
      g.lineWidth = 2; g.beginPath(); g.moveTo(-30, -133); g.lineTo(-33, -113); g.moveTo(-27, -132); g.lineTo(-28, -117); g.moveTo(31, -132); g.lineTo(35, -115); g.stroke();
      g.lineWidth = 3; g.beginPath(); g.moveTo(-28, -52); g.lineTo(-74, -22); g.stroke(); g.lineWidth = 6; g.beginPath(); g.moveTo(-28, -52); g.lineTo(-19, -58); g.stroke();
    };
    if (rim) { g.save(); g.translate(-1.5, -1.2); g.fillStyle = g.strokeStyle = rim; body(); g.restore(); }
    g.fillStyle = g.strokeStyle = c; body();
    if (rim) { g.globalAlpha = .55; g.strokeStyle = rim; g.lineWidth = 1.1; g.beginPath(); g.moveTo(-4, -114); g.bezierCurveTo(-2, -80, -10, -40, -8, 3); g.moveTo(8, -112); g.bezierCurveTo(16, -80, 18, -40, 30, -2); g.moveTo(-19, -100); g.bezierCurveTo(-22, -70, -28, -36, -33, 2); g.stroke(); }
    g.restore();
  }
  // غيوم ملتفة
  function curl(g, x, y, s, c1, c2, ln, flip) {
    g.save(); g.translate(x, y); g.scale(flip ? -s : s, s);
    const p = () => { g.beginPath(); g.moveTo(-62, 18); g.bezierCurveTo(-82, 15, -78, -9, -58, -7); g.bezierCurveTo(-60, -33, -27, -40, -19, -22); g.bezierCurveTo(-10, -45, 27, -42, 28, -16); g.bezierCurveTo(46, -28, 65, -10, 54, 3); g.bezierCurveTo(74, 2, 88, 10, 96, 18); g.bezierCurveTo(70, 15, 50, 25, 26, 20); g.bezierCurveTo(8, 28, -18, 27, -30, 19); g.bezierCurveTo(-42, 24, -54, 23, -62, 18); g.closePath(); };
    p(); g.fillStyle = lin(g, 0, -40, 0, 26, [[0, c1], [1, c2]]); g.fill(); g.strokeStyle = ln; g.lineWidth = 2.1; g.lineJoin = 'round'; g.stroke();
    g.lineWidth = 1.6; g.lineCap = 'round';
    const sp = (cx, cy, r, d, a0) => { g.beginPath(); for (let i = 0; i <= 34; i++) { const t = i / 34, a = a0 + d * t * 8.4, q = r * (1 - t * .86), px = cx + Math.cos(a) * q, py = cy + Math.sin(a) * q * .88; i ? g.lineTo(px, py) : g.moveTo(px, py); } g.stroke(); };
    sp(5, -16, 16, 1, 2.7); sp(-42, -7, 12, 1, 2.6); sp(42, -2, 9.5, -1, .5);
    g.restore();
  }
  function bolt(g, x, y, len, ang, r, c, w, d = 0) {
    const p = [[x, y]]; let a = ang; const n = Math.round(len / 13);
    for (let i = 0; i < n; i++) { a = ang + (r() - .5) * 1.5; x += Math.cos(a) * 13; y += Math.sin(a) * 13; p.push([x, y]); if (d < 2 && r() < .16) bolt(g, x, y, len * (.2 + r() * .25), ang + (r() - .5) * 1.7, r, c, w * .5, d + 1); }
    g.lineJoin = 'round'; [[w * 7, .05], [w * 3.4, .13], [w * 1.5, .45]].forEach(([lw, al]) => { g.strokeStyle = A(c, al); g.lineWidth = lw; g.beginPath(); p.forEach(([q, z], i) => i ? g.lineTo(q, z) : g.moveTo(q, z)); g.stroke(); });
    g.strokeStyle = A('#ffffff', .95); g.lineWidth = Math.max(.6, w * .6); g.beginPath(); p.forEach(([q, z], i) => i ? g.lineTo(q, z) : g.moveTo(q, z)); g.stroke();
  }
  function aurora(g, W, yb, hh, seed, cs, a) {
    const r = rng(seed), p = [r() * 6, r() * 6, r() * 6];
    add(g, () => { for (let x = 0; x < W; x += 3) { const t = x / W, y = yb + Math.sin(t * 5 + p[0]) * hh * .22 + Math.sin(t * 11 + p[1]) * hh * .09, h = hh * (.55 + .3 * Math.sin(t * 17 + p[2]) + .15 * Math.sin(t * 61 + p[0])), al = a * (.35 + .65 * Math.abs(Math.sin(t * 7 + p[1]))) * (.75 + .25 * Math.sin(t * 190)), c = M(cs[0], cs[1], .5 + .5 * Math.sin(t * 4 + p[2])); g.fillStyle = lin(g, 0, y - h, 0, y + 14, [[0, A(cs[2] || c, 0)], [.45, A(M(c, cs[2] || c, .4), al * .35)], [.88, A(c, al)], [1, A(c, 0)]]); g.fillRect(x, y - h, 3.4, h + 14); } });
  }
  function city(g, W, yb, seed, o) {
    const r = rng(seed);
    for (let x = -10; x < W;) {
      const w = o.w * (.5 + r()), h = o.h * (.25 + r() ** 1.5 * .9) * (o.env ? o.env(x / W) : 1);
      g.fillStyle = lin(g, 0, yb - h, 0, yb, [[0, o.c], [1, o.c2 || o.c]]); g.fillRect(x, yb - h, w, h + 2);
      if (r() < .4) { g.fillRect(x + w * .25, yb - h - 8, w * .5, 9); if (r() < .6) g.fillRect(x + w * .49, yb - h - 26, 1.6, 20); }
      g.fillStyle = o.edge; g.fillRect(x, yb - h, w, 1);
      for (let wy = yb - h + 7; wy < yb - 4; wy += 7) for (let wx = x + 4; wx < x + w - 5; wx += 6) if (r() < o.lit) { g.fillStyle = A(o.win[Math.floor(r() * o.win.length)], .3 + .7 * r()); g.fillRect(wx, wy, 2.6, 3.2); }
      x += w + (r() < .2 ? 5 : 1);
    }
  }

  // ---------- الثيمات ----------
  // deck(g,W,H,P) الجزء العلوي، P: R وسط الفراغ يمين الجهاز، L الفراغ يساره، D الجهاز. page(g,W,H,T) باقي النافذة ويبدا من T
  const LIST = [
    { id: 'obsidian', ar: 'أزرق ليلي', en: 'Obsidian Blue', acc: '#2f9bff', on: '#021324', lt: ['2f9bff', '0a3a9a'], bg: ['#04101f', '#020812'], fx: 'dust',
      deck(g, W, H, P) { glow(g, P.R + 40, H * .9, 330, '#0b63d8', .5); shards(g, { x: P.R + 30, y: H * .62, n: 11, len: 520, gap: 30, w: 34, c: '#1577f0', c2: '#9fd4ff', seed: 4, a: .62 }); shards(g, { x: P.L - 40, y: H * .7, n: 6, len: 420, gap: 46, w: 14, c: '#0f4fae', c2: '#5fb2ff', seed: 12, a: .3 }); silk(g, { x: P.L - 170, y: H * .66, len: 760, rot: -.22, n: 46, amp: 26, spread: 60, c: '#1566d8', a: .035, ph: 1 }); },
      page(g, W, H, T) { glow(g, W, T + 60, 420, '#0b55c0', .34); glow(g, 0, H, 420, '#0a3f96', .3); shards(g, { x: W - 60, y: T + 210, n: 10, len: 620, gap: 44, w: 30, c: '#0d59c4', c2: '#6fbcff', seed: 9, a: .3 }); shards(g, { x: 50, y: H - 160, n: 8, len: 560, gap: 44, w: 24, c: '#0b479c', c2: '#5aa9ff', seed: 21, a: .24 }); } },
    { id: 'phantom', ar: 'بنفسجي الشبح', en: 'Phantom Purple', acc: '#b152ff', on: '#16032b', lt: ['b152ff', '4a10a8'], bg: ['#10041f', '#07020f'], fx: 'dust',
      deck(g, W, H, P) { glow(g, P.R, H * .55, 300, '#7a1fe0', .42); silk(g, { x: P.R - 30, y: H * .45, len: 720, rot: -.42, n: 130, amp: 46, spread: 120, c: '#9a35ff', c2: '#f0c8ff', a: .075, ph: 2.1 }); silk(g, { x: P.L - 60, y: H * .72, len: 900, rot: -.16, n: 80, amp: 34, spread: 80, c: '#6a1fd0', c2: '#c890ff', a: .045, ph: .4 }); },
      page(g, W, H, T) { glow(g, W * .96, H * .7, 460, '#6a18cc', .3); glow(g, 0, T + 120, 380, '#5412ad', .28); silk(g, { x: W * .84, y: H * .62, len: 900, rot: -.85, n: 100, amp: 60, spread: 170, c: '#8a2be8', c2: '#e0a8ff', a: .045, ph: 1.2 }); silk(g, { x: W * .12, y: H * .55, len: 900, rot: -.7, n: 90, amp: 50, spread: 150, c: '#7420d0', c2: '#cf93ff', a: .04, ph: 3.3 }); } },
    { id: 'emerald', ar: 'زمردي', en: 'Emerald', acc: '#35e07f', on: '#03190c', lt: ['35e07f', '05612c'], bg: ['#02140b', '#010a05'], fx: 'dust',
      deck(g, W, H, P) { glow(g, P.R, H * .5, 310, '#0c9a4a', .42); chevrons(g, W - 14, H * .5, H * .62, '#2fe07c', .95, 7); chevrons(g, P.R + 8, H * .5, H * .3, '#8affbd', .5, 3); silk(g, { x: P.L - 20, y: H * .6, len: 760, rot: -.36, n: 90, amp: 34, spread: 90, c: '#12a552', c2: '#a8ffd0', a: .05, ph: 4 }); shards(g, { x: P.L - 90, y: H * .5, n: 4, len: 420, gap: 60, w: 12, c: '#0c7a3c', c2: '#66f0a4', seed: 3, a: .26 }); },
      page(g, W, H, T) { glow(g, W, T + 200, 420, '#0b7f3d', .3); glow(g, 0, H, 380, '#08662f', .3); chevrons(g, W + 30, (T + H) / 2, (H - T) * .55, '#1fbf63', .42, 8); shards(g, { x: 70, y: T + 190, n: 8, len: 620, gap: 50, w: 18, c: '#0b7438', c2: '#55e898', seed: 8, a: .22 }); } },
    { id: 'gold', ar: 'ذهبي ملكي', en: 'Midnight Gold', acc: '#f3bd4e', on: '#1d1201', lt: ['ffb52e', '8a4b00'], bg: ['#130c02', '#090601'], fx: 'embers',
      deck(g, W, H, P) { glow(g, P.R + 40, H * .4, 320, '#b87410', .42); silk(g, { x: P.R - 10, y: H * .5, len: 700, rot: -.5, n: 130, amp: 42, spread: 110, c: '#e09a24', c2: '#fff0c0', a: .075, ph: 1.7 }); silk(g, { x: P.L - 120, y: H * .6, len: 820, rot: -.3, n: 60, amp: 30, spread: 80, c: '#9a6210', c2: '#ffd37a', a: .04, ph: 5 }); dust(g, W, H, 320, 5, '#ffc95a', .85, t => H * (.95 - .75 * t)); },
      page(g, W, H, T) { glow(g, W, T + 150, 430, '#96600c', .28); glow(g, 0, H * .9, 420, '#7c4c08', .28); silk(g, { x: W * .88, y: H * .66, len: 900, rot: -.95, n: 90, amp: 54, spread: 150, c: '#c2841c', c2: '#ffe3a0', a: .042, ph: .7 }); silk(g, { x: W * .08, y: H * .62, len: 900, rot: -.8, n: 70, amp: 46, spread: 130, c: '#a36d14', c2: '#ffd98a', a: .036, ph: 2.6 }); dust(g, W, H, 190, 15, '#ffc95a', .5); } },
    { id: 'crimson', ar: 'أحمر قرمزي', en: 'Crimson Red', acc: '#ff3b47', on: '#1f0003', lt: ['ff2433', '7a000c'], bg: ['#170305', '#0a0102'], fx: 'embers',
      deck(g, W, H, P) { glow(g, P.R + 20, H * .5, 320, '#b30b18', .46); shards(g, { x: P.R + 26, y: H * .55, n: 12, len: 520, gap: 27, w: 38, rot: -.98, c: '#e01525', c2: '#ffb3a8', seed: 31, a: .66 }); silk(g, { x: P.L - 60, y: H * .62, len: 800, rot: -.34, n: 70, amp: 34, spread: 90, c: '#a50f1b', c2: '#ff8f8f', a: .046, ph: 2.8 }); },
      page(g, W, H, T) { glow(g, W, H * .55, 430, '#930a15', .34); glow(g, 0, H, 400, '#780811', .3); shards(g, { x: W - 70, y: T + 240, n: 11, len: 640, gap: 42, w: 32, rot: -1, c: '#b81220', c2: '#ff8a80', seed: 17, a: .32 }); shards(g, { x: 50, y: H - 170, n: 8, len: 560, gap: 44, w: 22, rot: -1, c: '#8e0d18', c2: '#ff7070', seed: 6, a: .24 }); } },
    { id: 'steel', ar: 'فولاذي', en: 'Steel Gray', acc: '#c9d0d8', on: '#101418', lt: ['ffffff', '5a6470'], bg: ['#111315', '#08090a'], fx: 'dust',
      deck(g, W, H, P) { glow(g, P.R, H * .45, 310, '#7d858e', .3); silk(g, { x: P.R - 20, y: H * .52, len: 720, rot: -.62, n: 130, amp: 48, spread: 120, c: '#aeb6bf', c2: '#ffffff', a: .06, ph: .9 }); silk(g, { x: P.L - 60, y: H * .58, len: 860, rot: -.3, n: 80, amp: 36, spread: 90, c: '#7c848d', c2: '#e8edf2', a: .04, ph: 3.6 }); },
      page(g, W, H, T) { glow(g, W, H * .6, 430, '#5d646c', .26); glow(g, 0, T + 100, 380, '#4d545b', .24); silk(g, { x: W * .87, y: H * .64, len: 920, rot: -.9, n: 90, amp: 58, spread: 160, c: '#8f979f', a: .035, ph: 1.9 }); silk(g, { x: W * .1, y: H * .6, len: 900, rot: -.75, n: 80, amp: 48, spread: 140, c: '#7b838c', a: .032, ph: 4.4 }); } },
    { id: 'sakura', ar: 'أحلام الساكورا', en: 'Sakura Dreams', acc: '#ff86d0', on: '#2a0420', lt: ['ff6cc4', '8a1fb0'], bg: ['#1b0a2e', '#0c0418'], fx: 'petals',
      deck(g, W, H, P) {
        fill(g, W, H, [[0, '#1a0b36'], [.55, '#4a1a6c'], [1, '#8c2f86']]); stars(g, W, H * .7, 110, 3, '#ffd9f4', .7); moon(g, P.L + 18, H * .56, H * .235, '#f3a6df', { cr: .13, dark: '#8a3fa0' });
        const T1 = ['#ffd3f2', '#e58bd2', '#a9509f', '#6c2f7c'], T2 = ['#d07cc8', '#a453a6', '#6f3483', '#4a2266'];
        cloud(g, P.R + 60, H * .62, 330, 92, T2, 4, .75); cloud(g, P.L - 190, H * .98, 420, 100, T2, 8, .8); cloud(g, W * .12, H * .9, 360, 90, T2, 19, .65); cloud(g, P.D, H * 1.05, 420, 96, T1, 12, .75);
        pagoda(g, P.R + 26, H * .99, H / 190, '#220a35', '#ff9fe0'); ridge(g, W, H * 1.02, 22, 5, '#1b082c', H); cloud(g, W - 20, H * 1.1, 330, 84, T1, 23, .9);
        sakura(g, -12, H * .2, .28, 300, 11, { bark: '#1c0727', dk: '#c14fa6', lt: '#ffc4ea', s: 6.6, w: 8 }); },
      page(g, W, H, T) {
        fill(g, W, H, [[0, '#1c0b33'], [.5, '#210c3a'], [1, '#12061f']]); glow(g, W, H, 520, '#a5399a', .4); glow(g, 0, T, 420, '#7a2a96', .35);
        const T2 = ['#b867b5', '#7d3d8c', '#552a6e', '#3a1c54']; cloud(g, W - 90, H * .88, 460, 130, T2, 33, .6); cloud(g, 60, H * .97, 480, 120, T2, 37, .5); cloud(g, W * .5, H * 1.02, 620, 100, T2, 39, .32);
        sakura(g, -14, T + 60, .55, 330, 7, { bark: '#1d0728', dk: '#a84396', lt: '#f7a9dc', s: 7.5, w: 9 }); sakura(g, W + 14, T + 130, 2.75, 270, 25, { bark: '#1d0728', dk: '#a84396', lt: '#f7a9dc', s: 7, w: 7 }); } },
    { id: 'night', ar: 'ليل الأنمي', en: 'Anime Night', acc: '#7c8dff', on: '#060a2c', lt: ['6f86ff', '1b2fb0'], bg: ['#070d2c', '#040719'], fx: 'stars',
      deck(g, W, H, P) {
        fill(g, W, H, [[0, '#070e36'], [.6, '#16307c'], [1, '#3157b4']]); stars(g, W, H * .8, 190, 9, '#dfe8ff', .9);
        const T1 = ['#c9dcff', '#7fa2ef', '#4468c4', '#274494'], T2 = ['#7f9fe6', '#4769c0', '#2c4a9c', '#1c3478'];
        moon(g, P.R + 34, H * .4, H * .25, '#cfdcff', { cr: .13, dark: '#5f78c8' });
        cloud(g, W * .1, H * .92, 400, 110, T2, 2, .85); cloud(g, P.L + 10, H * .82, 340, 105, T2, 14, .85); cloud(g, P.L - 190, H * 1.06, 380, 96, T1, 5, .8); cloud(g, P.R + 90, H * .84, 300, 80, T1, 27, .75); cloud(g, P.D, H * 1.12, 420, 100, T1, 18, .8);
        g.fillStyle = '#050a22'; g.beginPath(); g.moveTo(P.R - 104, H + 2); g.lineTo(P.R - 74, H * .9); g.lineTo(P.R - 44, H * .87); g.lineTo(P.R - 20, H * .79); g.lineTo(P.R + 34, H * .775); g.lineTo(P.R + 62, H * .85); g.lineTo(P.R + 100, H * .89); g.lineTo(W + 2, H * .84); g.lineTo(W + 2, H + 2); g.fill();
        sitter(g, P.R + 2, H * .785, H / 262, '#050a22', '#a9bfff'); },
      page(g, W, H, T) {
        fill(g, W, H, [[0, '#081036'], [.45, '#0b1641'], [1, '#12245c']]); stars(g, W, H * .8, 150, 77, '#cfdcff', .55); glow(g, W * .9, T, 480, '#3a5bd0', .3);
        const T1 = ['#8fb0f5', '#4f74cc', '#2f4fa4', '#1d3680'], T2 = ['#5f80cf', '#3653a4', '#233c84', '#182c66'];
        cloud(g, W - 110, H * .9, 520, 190, T2, 41, .75); cloud(g, 80, H * .94, 520, 180, T2, 44, .7); cloud(g, W * .5, H * 1.03, 700, 130, T2, 49, .5); cloud(g, W - 20, H * 1.02, 420, 130, T1, 52, .6); cloud(g, 10, H * 1.04, 420, 120, T1, 55, .55); } },
    { id: 'akatsuki', ar: 'أكاتسكي', en: 'Akatsuki', acc: '#f2303a', on: '#1f0003', lt: ['ff1f2e', '6a0008'], bg: ['#150203', '#080101'], fx: 'embers',
      deck(g, W, H, P) {
        fill(g, W, H, [[0, '#140203'], [.6, '#2c0506'], [1, '#540a0b']]); glow(g, P.R, H * .5, 380, '#c4121b', .5); moon(g, P.R + 22, H * .5, H * .4, '#e0202a', { cr: .22, dark: '#5c0307', halo: .8 });
        const T = ['#8a1a1c', '#5d1012', '#3a090b', '#220506']; cloud(g, P.L - 30, H * 1.05, 460, 120, T, 6, .8); cloud(g, W * .14, H * 1.04, 420, 110, T, 13, .75); cloud(g, P.R + 60, H * 1.12, 340, 92, T, 29, .9);
        curl(g, 92, H * .4, 1.02, '#a3141c', '#4d070b', '#ff6a66'); curl(g, 250, H * .8, .66, '#7e1016', '#37060a', '#e04a4c', true); curl(g, P.L + 6, H * .3, .72, '#8e1219', '#40070b', '#ee5654', true);
        wanderer(g, P.R + 22, H * 1.02, H / 208, '#0c0102', '#ff5a52'); },
      page(g, W, H, T) {
        fill(g, W, H, [[0, '#150203'], [.5, '#170304'], [1, '#2a0506']]); glow(g, W, H * .8, 480, '#a30f16', .4); glow(g, 0, T + 160, 400, '#7a0b11', .36);
        const t = ['#6a1416', '#470d0f', '#2c080a', '#1b0506']; cloud(g, W - 90, H * 1.02, 520, 160, t, 61, .7); cloud(g, 60, H * 1.04, 520, 150, t, 66, .65);
        curl(g, 104, T + 130, 1.12, '#7e1016', '#36060a', '#d8403f'); curl(g, 36, T + 290, .8, '#6a0d12', '#2e0508', '#b83234', true); curl(g, W - 84, T + 190, 1.05, '#7e1016', '#36060a', '#d8403f', true); curl(g, W - 30, T + 340, .8, '#6a0d12', '#2e0508', '#b83234'); } },
    { id: 'torii', ar: 'غروب اليابان', en: 'Torii Sunset', acc: '#ff8a3d', on: '#240a00', lt: ['ff7a1f', 'a01232'], bg: ['#1c0912', '#0d0409'], fx: 'embers',
      deck(g, W, H, P) {
        fill(g, W, H, [[0, '#2a0d33'], [.42, '#7a1f3f'], [.76, '#d8512f'], [1, '#ffa24a']]); stars(g, W, H * .36, 60, 8, '#ffd9c0', .5); moon(g, P.R + 14, H * .66, H * .3, '#ffd07a', { cr: 0 });
        const t = ['#ffd9a0', '#f0925c', '#b4503f', '#76283c']; cloud(g, W * .16, H * .66, 400, 60, t, 3, .55); cloud(g, P.L, H * .5, 320, 46, t, 9, .5); cloud(g, W - 30, H * .5, 240, 44, t, 16, .5);
        ridge(g, W, H * .88, 44, 12, '#6a1f38', H, .5); ridge(g, W, H * .99, 36, 22, '#3c1028', H, .7); torii(g, P.R + 14, H * 1.0, H / 172, '#1a0611', '#ffb06a');
        g.strokeStyle = '#2a0a18'; g.lineWidth = 1.7; [[-70, -62], [-52, -72], [-84, -80], [-30, -58]].forEach(([a, b]) => { g.beginPath(); g.moveTo(P.L + a - 7, H * .5 + b - 3); g.quadraticCurveTo(P.L + a - 3, H * .5 + b - 5, P.L + a, H * .5 + b); g.quadraticCurveTo(P.L + a + 3, H * .5 + b - 5, P.L + a + 7, H * .5 + b - 3); g.stroke(); }); },
      page(g, W, H, T) { fill(g, W, H, [[0, '#2a0d24'], [.5, '#260a1e'], [1, '#451324']]); glow(g, W * .9, H, 560, '#d8502a', .42); glow(g, 0, H, 420, '#a02a3a', .36); ridge(g, W, H * .84, 90, 31, '#3b1026', H, .6); ridge(g, W, H * .93, 74, 36, '#260a1a', H, .8); ridge(g, W, H * 1.01, 60, 44, '#150510', H); } },
    { id: 'desert', ar: 'ليل الصحراء', en: 'Desert Night', acc: '#e8b06a', on: '#1d1002', lt: ['ffb054', '3a2a9a'], bg: ['#0d0d22', '#070714'], fx: 'stars',
      deck(g, W, H, P) {
        fill(g, W, H, [[0, '#070a26'], [.5, '#1f2152'], [.85, '#6a4560'], [1, '#b37658']]); stars(g, W, H * .8, 260, 31, '#fff3dc', .95); add(g, () => { for (let i = 0; i < 9; i++) glow(g, W * (.05 + i * .07), H * (.62 - i * .055), 70, '#6f78d8', .07); });
        const mx = P.R + 34, my = H * .3, r = H * .15; add(g, () => glow(g, mx, my, r * 4.4, '#ffe6b8', .3)); g.save(); g.beginPath(); g.rect(0, 0, W, H); g.arc(mx + r * .44, my - r * .2, r * .86, 0, TAU, true); g.clip(); g.fillStyle = lin(g, mx - r, my - r, mx + r, my + r, [[0, '#fff6df'], [1, '#f0c88a']]); g.beginPath(); g.arc(mx, my, r, 0, TAU); g.fill(); g.restore();
        const dune = (y, a, f, p, c1, c2) => { g.beginPath(); g.moveTo(0, H); const q = []; for (let x = 0; x <= W; x += 10) { const yy = y - a * Math.pow(.5 + .5 * Math.sin(x / f + p), 1.6) - a * .25 * Math.sin(x / f * 2.3 + p); g.lineTo(x, yy); q.push([x, yy]); } g.lineTo(W, H); g.closePath(); g.fillStyle = lin(g, 0, y - a, 0, H, [[0, c1], [1, c2]]); g.fill(); g.strokeStyle = A('#ffd9a0', .42); g.lineWidth = 1.1; g.beginPath(); q.forEach(([a1, b1], i) => i ? g.lineTo(a1, b1) : g.moveTo(a1, b1)); g.stroke(); return x => y - a * Math.pow(.5 + .5 * Math.sin(x / f + p), 1.6) - a * .25 * Math.sin(x / f * 2.3 + p); };
        dune(H * .86, 42, 190, 1, '#6a4150', '#2c1b34'); const f = dune(H * .97, 46, 240, 3.6, '#8a5a44', '#24152a');
        // قافلة
        const camel = (x, s) => { const y = f(x) + 1; g.save(); g.translate(x, y); g.scale(s, s); g.fillStyle = g.strokeStyle = '#170c1c'; g.lineCap = 'round'; g.beginPath(); g.moveTo(-13, -15); g.quadraticCurveTo(-9, -20, -5, -20); g.quadraticCurveTo(0, -31, 5, -20); g.quadraticCurveTo(11, -20, 13, -15); g.quadraticCurveTo(10, -10, 0, -10); g.quadraticCurveTo(-10, -10, -13, -15); g.fill(); g.lineWidth = 3.2; g.beginPath(); g.moveTo(11, -16); g.quadraticCurveTo(19, -14, 19, -26); g.stroke(); g.lineWidth = 3.4; g.beginPath(); g.moveTo(19, -27); g.lineTo(25, -26); g.stroke(); g.lineWidth = 1.9; [[-10, -12], [-7, -5], [8, 6], [10, 12]].forEach(([a1, b1], i) => { g.beginPath(); g.moveTo(a1, -12); g.lineTo(b1, 1); g.stroke(); }); g.lineWidth = 1; g.beginPath(); g.moveTo(-13, -15); g.lineTo(-16, -8); g.stroke(); g.lineWidth = 4.4; g.beginPath(); g.moveTo(0, -27); g.lineTo(0, -34); g.stroke(); g.beginPath(); g.arc(0, -38, 2.7, 0, TAU); g.fill(); g.restore(); };
        [[-62, .9], [-12, .96], [40, 1]].forEach(([a, s]) => camel(P.R + a, s)); },
      page(g, W, H, T) {
        fill(g, W, H, [[0, '#0b0d2a'], [.5, '#12112e'], [1, '#24172f']]); stars(g, W, H * .8, 170, 71, '#fff0d4', .6); glow(g, W * .85, H, 520, '#9a5a3c', .36);
        const d = (y, a, f, p, c1, c2) => { g.beginPath(); g.moveTo(0, H); const q = []; for (let x = 0; x <= W; x += 12) { const yy = y - a * Math.pow(.5 + .5 * Math.sin(x / f + p), 1.6); g.lineTo(x, yy); q.push([x, yy]); } g.lineTo(W, H); g.closePath(); g.fillStyle = lin(g, 0, y - a, 0, H, [[0, c1], [1, c2]]); g.fill(); g.strokeStyle = A('#ffd09a', .22); g.lineWidth = 1.1; g.beginPath(); q.forEach(([a1, b1], i) => i ? g.lineTo(a1, b1) : g.moveTo(a1, b1)); g.stroke(); };
        d(H * .8, 110, 250, 2, '#3b2638', '#160e20'); d(H * .93, 100, 310, 4.4, '#4d3138', '#170e1e'); d(H * 1.02, 80, 260, .6, '#5e3d3a', '#1a1020'); } },
    { id: 'neon', ar: 'مدينة النيون', en: 'Neon City', acc: '#ff3fb4', on: '#2a0019', lt: ['ff2fb0', '00c8ff'], bg: ['#0c0420', '#060212'], fx: 'rain',
      deck(g, W, H, P) {
        fill(g, W, H, [[0, '#0a0424'], [.55, '#33105c'], [.88, '#b3267e'], [1, '#ff6a8a']]); stars(g, W, H * .5, 80, 5, '#ffffff', .6);
        const sx = P.R + 10, sy = H * .5, r = H * .34; add(g, () => glow(g, sx, sy, r * 2.9, '#ff3fa0', .42)); g.save(); g.beginPath(); for (let y = -r, i = 0; y < r; i++) { const h = y < -r * .1 ? r * .9 : Math.max(2, r * .16 - (y / r) * r * .09); g.rect(sx - r, sy + y, r * 2, h); y += h + Math.max(0, (y / r + .2)) * 5 + 2; } g.clip(); g.fillStyle = lin(g, 0, sy - r, 0, sy + r, [[0, '#ffe45e'], [.5, '#ff6a7a'], [1, '#ff2fb0']]); g.beginPath(); g.arc(sx, sy, r, 0, TAU); g.fill(); g.restore();
        city(g, W, H * .93, 8, { w: 30, h: H * .62, c: '#3a1468', c2: '#57196f', edge: A('#ff7ad0', .3), win: ['#ff7ad0', '#6adfff'], lit: .12 }); city(g, W, H * 1.01, 14, { w: 38, h: H * .5, c: '#12062c', c2: '#1d0a3c', edge: A('#35e0ff', .55), win: ['#35e0ff', '#ff4fc0', '#ffe27a'], lit: .3 }); },
      page(g, W, H, T) {
        fill(g, W, H, [[0, '#0d0424'], [.6, '#150732'], [1, '#2c0b4a']]); glow(g, W * .5, H, 620, '#c0268c', .34, 1.5); glow(g, W, T + 80, 360, '#0e7fb8', .24);
        const hy = H * .72; add(g, () => { for (let i = -26; i <= 26; i++) { g.strokeStyle = lin(g, 0, hy, 0, H, [[0, A('#ff3fb4', 0)], [1, A('#ff3fb4', .5)]]); g.lineWidth = 1; g.beginPath(); g.moveTo(W / 2 + i * 34, hy); g.lineTo(W / 2 + i * 190, H); g.stroke(); } for (let k = 0; k < 13; k++) { const t = k / 12, y = hy + (H - hy) * t * t; g.strokeStyle = A('#35d8ff', .05 + .34 * t); g.beginPath(); g.moveTo(0, y); g.lineTo(W, y); g.stroke(); } });
        city(g, W, hy + 2, 28, { w: 46, h: 210, c: '#1c0a3e', c2: '#2a0d4e', edge: A('#ff5cc4', .25), win: ['#ff5cc4', '#35d8ff'], lit: .13, env: t => .35 + 1.1 * Math.pow(Math.abs(t - .5) * 2, 1.6) }); } },
    { id: 'galaxy', ar: 'المجرة', en: 'Galaxy', acc: '#9d7bff', on: '#0e0430', lt: ['8a5cff', 'ff3fa8'], bg: ['#090620', '#04030f'], fx: 'stars',
      deck(g, W, H, P) {
        fill(g, W, H, [[0, '#06051c'], [1, '#150a3a']]); const r = rng(42);
        add(g, () => { for (let i = 0; i < 70; i++) { const t = r(), x = t * W, y = H * (.95 - .8 * t) + (r() + r() - 1) * H * .42; glow(g, x, y, 40 + r() * 100, ['#6a35ff', '#c03cf0', '#ff4fa0', '#2f6bff'][i % 4], .04 + r() * .09, 1.5); } }); dust(g, W, H, 520, 12, '#d8c8ff', .8, t => H * (.95 - .8 * t)); stars(g, W, H, 150, 6, '#ffffff', .9);
        const x = P.R + 14, y = H * .46, R = H * .235, ring = (a0, a1) => { g.save(); g.translate(x, y); g.rotate(-.38); g.scale(1, .27); for (let i = 0; i < 17; i++) { const q = R * (1.32 + i * .042); g.strokeStyle = A(M('#ffb0f0', '#8f7bff', i / 16), (i === 8 ? .12 : .34 + .4 * Math.abs(Math.sin(i * 1.9)))); g.lineWidth = R * .043; g.beginPath(); g.arc(0, 0, q, a0, a1); g.stroke(); } g.restore(); };
        add(g, () => glow(g, x, y, R * 3, '#b06bff', .34)); ring(Math.PI, TAU); g.save(); g.beginPath(); g.arc(x, y, R, 0, TAU); g.clip(); g.translate(x, y); g.rotate(-.38); for (let i = -12; i <= 12; i++) { g.fillStyle = M(['#ff9ad8', '#c07bff', '#7f5cf0'][(i + 12) % 3], '#3a1c8a', .18 + .2 * Math.abs(Math.sin(i * 2.1))); g.fillRect(-R, i * R / 12, R * 2, R / 12 + 1); } g.rotate(.38); const sh = g.createRadialGradient(-R * .42, -R * .42, R * .1, 0, 0, R * 1.12); sh.addColorStop(0, 'rgba(255,240,255,.42)'); sh.addColorStop(.45, 'rgba(60,10,110,.1)'); sh.addColorStop(1, 'rgba(6,2,28,.94)'); g.fillStyle = sh; g.fillRect(-R, -R, R * 2, R * 2); g.restore(); ring(0, Math.PI); },
      page(g, W, H, T) { fill(g, W, H, [[0, '#080620'], [1, '#0d0728']]); const r = rng(17); add(g, () => { for (let i = 0; i < 60; i++) { const s = r() < .5 ? r() * .3 : .7 + r() * .3; glow(g, s * W, T + r() * (H - T), 70 + r() * 170, ['#5a2be0', '#a032d8', '#e03c94', '#2a5ae0'][i % 4], .03 + r() * .075, 1.3); } }); stars(g, W, H, 280, 18, '#ffffff', .75); } },
    { id: 'aurora', ar: 'الشفق القطبي', en: 'Aurora', acc: '#4ff0c8', on: '#01201a', lt: ['39f0b8', '6a3cff'], bg: ['#03121c', '#020a11'], fx: 'snow',
      deck(g, W, H, P) { fill(g, W, H, [[0, '#030c1e'], [.7, '#0a2f42'], [1, '#17586a']]); stars(g, W, H * .75, 190, 4, '#eafffb', .85); aurora(g, W, H * .7, H * .85, 5, ['#2ff5b0', '#35d8ff', '#a05cff'], .34); aurora(g, W, H * .5, H * .6, 11, ['#48ffc0', '#59b8ff', '#c060ff'], .2); ridge(g, W, H * .93, 84, 9, '#0d3446', H, .9); ridge(g, W, H * 1.0, 62, 15, '#061a27', H); const r = rng(3); for (let x = 0; x < W; x += 7 + r() * 11) { const h = 13 + r() * 27, y = H + 2; g.fillStyle = '#020c13'; g.beginPath(); g.moveTo(x, y - h); g.lineTo(x + h * .24, y); g.lineTo(x - h * .24, y); g.fill(); } },
      page(g, W, H, T) { fill(g, W, H, [[0, '#04121f'], [.6, '#062030'], [1, '#0a2f3e']]); stars(g, W, H * .7, 130, 14, '#eafffb', .5); aurora(g, W, H * .72, (H - T) * .85, 23, ['#25c890', '#2aa8d0', '#7a42d8'], .15); ridge(g, W, H * .88, 130, 19, '#08293a', H, .9); ridge(g, W, H * .99, 100, 27, '#041722', H); const r = rng(9); for (let x = 0; x < W; x += 12 + r() * 20) { const h = 26 + r() * 58, y = H + 4; g.fillStyle = '#020c13'; g.beginPath(); g.moveTo(x, y - h); g.lineTo(x + h * .24, y); g.lineTo(x - h * .24, y); g.fill(); } } },
    { id: 'storm', ar: 'العاصفة', en: 'Thunder', acc: '#5cc8ff', on: '#021522', lt: ['5cc8ff', '5a3cff'], bg: ['#070b18', '#04060d'], fx: 'rain',
      deck(g, W, H, P) {
        fill(g, W, H, [[0, '#060914'], [.7, '#131d38'], [1, '#26385f']]); const t = ['#6f8fc8', '#3a5288', '#22335c', '#141e3a'], t2 = ['#9ec4f5', '#5479b8', '#2f4878', '#1a2746'];
        add(g, () => { glow(g, P.R, H * .3, 300, '#3f7cf0', .5); glow(g, P.L, H * .3, 180, '#5a4cf0', .26); }); add(g, () => { const r = rng(88); bolt(g, P.R + 22, H * .2, H * .86, 1.72, r, '#69c4ff', 2.5); bolt(g, P.R + 70, H * .16, H * .5, 1.3, rng(5), '#8a7cff', 1.2); bolt(g, P.L + 14, H * .2, H * .6, 1.5, rng(23), '#8a9cff', 1.2); }); g.save(); g.translate(0, H * .34); g.scale(1, -1); cloud(g, W * .12, H * .1, 460, 100, t, 3, .75); cloud(g, P.L + 10, H * .06, 420, 92, t, 7, .85); cloud(g, P.R + 20, H * .02, 360, 92, t2, 11, .95); g.restore();
        cloud(g, P.R + 30, H * 1.12, 420, 76, t, 31, .9); cloud(g, P.L - 180, H * 1.12, 520, 76, t, 35, .8); },
      page(g, W, H, T) { fill(g, W, H, [[0, '#070b18'], [1, '#101a34']]); glow(g, W, T + 130, 460, '#2f62cc', .36); glow(g, 0, H, 420, '#3a34b4', .32); const t = ['#4a68a4', '#2b4072', '#1b2a4e', '#111a34']; cloud(g, W - 90, H * 1.02, 560, 170, t, 41, .7); cloud(g, 60, H * 1.04, 560, 160, t, 47, .65); add(g, () => { g.globalAlpha = .6; bolt(g, W - 70, T + 20, (H - T) * .62, 1.82, rng(61), '#5fb4ff', 1.8); bolt(g, 46, T + 60, (H - T) * .5, 1.3, rng(71), '#7f80ff', 1.2); }); } },
  ];
  const BY = Object.fromEntries(LIST.map(s => [s.id, s]));

  // ---------- الرسم على النافذة ----------
  // لوحة خلف الجهاز بزوايا مقصوصة
  function plate(g, x, y, w, h, c) {
    const k = 13, p = () => { g.beginPath(); g.moveTo(x - w / 2 + k, y); g.lineTo(x + w / 2 - k, y); g.lineTo(x + w / 2, y + k); g.lineTo(x + w / 2, y + h - k); g.lineTo(x + w / 2 - k, y + h); g.lineTo(x - w / 2 + k, y + h); g.lineTo(x - w / 2, y + h - k); g.lineTo(x - w / 2, y + k); g.closePath(); };
    p(); g.fillStyle = 'rgba(4,5,9,.66)'; g.fill();
    [[7, .07], [3.6, .14], [1.2, .85]].forEach(([lw, a]) => { p(); g.lineWidth = lw; g.strokeStyle = A(c, a); g.stroke(); });
  }
  const pts = (W, pw) => { const D = W * 8 / 11, e = Math.min(D - W * 5 / 11, Math.max(pw / 2, 60)); return { D, L: (W * 5 / 11 + D - e) / 2, R: (D + e + W) / 2 }; };
  function deck(g, s, W, H, o) {
    fill(g, W, H, [[0, s.bg[0]], [1, M(s.bg[0], s.bg[1], .5)]]);
    const P = pts(W, o.pw); s.deck(g, W, H, P);
    g.fillStyle = lin(g, 0, 0, W, 0, [[0, A(s.bg[1], .5)], [.4, A(s.bg[1], .34)], [.52, A(s.bg[1], 0)], [1, A(s.bg[1], 0)]]); g.fillRect(0, 0, W, H);
    g.fillStyle = lin(g, 0, 0, 0, 60, [[0, A(s.bg[1], .72)], [1, A(s.bg[1], 0)]]); g.fillRect(0, 0, W, 60);
    if (o.pw) plate(g, P.D, 42, o.pw, H - 49, s.acc);
  }
  function page(g, s, W, H, T) {
    fill(g, W, H, [[0, s.bg[0]], [1, s.bg[1]]]); s.page(g, W, H, T);
    const q = g.createRadialGradient(W / 2, (T + H) / 2, 60, W / 2, (T + H) / 2, W * .58); q.addColorStop(0, A(s.bg[1], .62)); q.addColorStop(.5, A(s.bg[1], .34)); q.addColorStop(.9, A(s.bg[1], 0)); g.fillStyle = q; g.fillRect(0, 0, W, H);
  }
  const size = (cv, w, h) => { const d = Math.min(2, window.devicePixelRatio || 1); cv.width = Math.max(2, Math.round(w * d)); cv.height = Math.max(2, Math.round(h * d)); cv.style.height = h + 'px'; const g = cv.getContext('2d'); g.setTransform(d, 0, 0, d, 0, 0); return g; };
  // rtl: الواجهة معكوسة فنعكس الرسم معها
  function paint(id, bgp, bgd, o) {
    const s = BY[id]; if (!s) return;
    const W = innerWidth, H = innerHeight; let g = size(bgp, W, H); if (o.rtl) { g.translate(W, 0); g.scale(-1, 1); } page(g, s, W, H, o.deck);
    g = size(bgd, W, o.deck); if (o.rtl) { g.translate(W, 0); g.scale(-1, 1); } deck(g, s, W, o.deck, o);
  }
  const memo = new Map();
  function thumb(id, w, h, rtl) {
    const key = id + w + (rtl ? 'r' : 'l'); if (memo.has(key)) return memo.get(key);
    const s = BY[id], VW = 1120, k = w / VW, VH = h / k, d = Math.min(2, window.devicePixelRatio || 1), T = VH * .42, cv = document.createElement('canvas'); cv.width = w * d; cv.height = h * d;
    const g = cv.getContext('2d'); g.scale(d * k, d * k); if (rtl) { g.translate(VW, 0); g.scale(-1, 1); }
    g.save(); page(g, s, VW, VH, T); g.restore(); g.save(); g.beginPath(); g.rect(0, 0, VW, T); g.clip(); deck(g, s, VW, T, { pw: T * .66 }); g.restore();
    const D = VW * 8 / 11, c = s.acc, box = (x, y, bw, bh, a, f) => { g.fillStyle = f || 'rgba(4,5,9,.55)'; g.fillRect(x, y, bw, bh); g.strokeStyle = A(c, a); g.lineWidth = 3; g.strokeRect(x, y, bw, bh); };
    for (let i = 0; i < 4; i++) { const x = D - 57 + i * 38; g.fillStyle = A(c, .9); for (let j = 0; j < 9; j++) if (j > [1, 3, 4, 5][i]) { g.fillRect(x - 11, 66 + j * 15, 5, 9); g.fillRect(x + 6, 66 + j * 15, 5, 9); } g.fillStyle = '#c9ced4'; g.fillRect(x - 9, 66 + [1, 3, 4, 5][i] * 15 - 13, 18, 26); g.strokeStyle = c; g.lineWidth = 3; g.strokeRect(x - 13, T - 62, 26, 17); }
    const y0 = T + 62, bh = VH - y0 - 50; g.strokeStyle = c; g.lineWidth = 4; g.strokeRect(14, T + 34, VW - 28, VH - T - 60); [[70, 270], [370, 380], [780, 270]].forEach(([x, bw], i) => { box(x, y0, bw, bh, .4); g.fillStyle = A(c, i ? .3 : .95); g.fillRect(x + 24, y0 + 26, bw - 48, 26); g.fillStyle = A(c, .22); for (let j = 1; j < 5; j++) g.fillRect(x + 24, y0 + 26 + j * 42, bw - 48, 26); });
    const u = cv.toDataURL('image/webp', .9); cv.width = cv.height = 1; memo.set(key, u); return u;
  }

  // ---------- حركة خفيفة: بتلات، شرار، ثلج، مطر، نجوم ----------
  let raf = 0, ps = [], last = 0, live = null;
  function seed(s, W, H) {
    const n = { petals: 26, embers: 34, snow: 46, rain: 54, stars: 26, dust: 22 }[s.fx] || 0, r = Math.random;
    ps = [...Array(n)].map(() => ({ x: r() * W, y: r() * H, z: .4 + r() * .6, a: r() * TAU, s: r(), v: .5 + r() }));
  }
  function tick(t) {
    raf = requestAnimationFrame(tick); if (t - last < 32) return; const dt = Math.min(.06, (t - last) / 1000); last = t;
    const { s, cv } = live, g = cv.getContext('2d'), d = Math.min(2, devicePixelRatio || 1), W = cv.width / d, H = cv.height / d; g.setTransform(d, 0, 0, d, 0, 0); g.clearRect(0, 0, W, H);
    for (const p of ps) {
      p.a += dt * p.v;
      if (s.fx === 'petals') { p.x -= dt * 26 * p.z; p.y += dt * 30 * p.z; p.x += Math.sin(p.a) * .5; g.save(); g.translate(p.x, p.y); g.rotate(p.a); g.scale(1, .35 + .6 * Math.abs(Math.sin(p.a * 1.3))); g.fillStyle = A(M('#ff9ada', '#ffe0f4', p.s), .78 * p.z); g.beginPath(); const q = 6.2 * p.z; g.moveTo(0, -q); g.bezierCurveTo(q * .9, -q * .7, q * .7, q * .7, 0, q); g.bezierCurveTo(-q * .7, q * .7, -q * .9, -q * .7, 0, -q); g.fill(); g.restore(); }
      else if (s.fx === 'embers' || s.fx === 'dust') { const k = s.fx === 'embers' ? 1 : .35; p.y -= dt * 24 * p.z * k; p.x += Math.sin(p.a * .9) * .35; const o = (.35 + .65 * Math.abs(Math.sin(p.a * 1.7))) * p.z; g.fillStyle = A(M(s.acc, '#ffffff', .35), .8 * o); g.beginPath(); g.arc(p.x, p.y, .7 + p.s * 1.1, 0, TAU); g.fill(); g.fillStyle = A(s.acc, .13 * o); g.beginPath(); g.arc(p.x, p.y, 3 + p.s * 4, 0, TAU); g.fill(); }
      else if (s.fx === 'snow') { p.y += dt * 24 * p.z; p.x += Math.sin(p.a) * .3; g.fillStyle = A('#eafffb', .62 * p.z); g.beginPath(); g.arc(p.x, p.y, .6 + p.z * 1.2, 0, TAU); g.fill(); }
      else if (s.fx === 'rain') { p.y += dt * 520 * p.z; p.x -= dt * 60 * p.z; g.strokeStyle = A(M(s.acc, '#ffffff', .5), .17 * p.z); g.lineWidth = 1; g.beginPath(); g.moveTo(p.x, p.y); g.lineTo(p.x + 2.4, p.y - 19 * p.z); g.stroke(); }
      else { const o = Math.max(0, Math.sin(p.a * 1.4)) ** 3; g.fillStyle = A('#ffffff', .85 * o); g.beginPath(); g.arc(p.x, p.y, 1.1, 0, TAU); g.fill(); g.fillRect(p.x - 5 * o, p.y - .35, 10 * o, .7); g.fillRect(p.x - .35, p.y - 5 * o, .7, 10 * o); }
      if (p.y > H + 20) { p.y = -16; p.x = Math.random() * W * 1.1; } else if (p.y < -20) { p.y = H + 12; p.x = Math.random() * W; }
      if (p.x < -20) p.x = W + 14;
    }
  }
  function motion(id, cv, on) {
    cancelAnimationFrame(raf); raf = 0; const s = BY[id];
    cv.style.display = s && on ? '' : 'none'; if (!s || !on) { cv.width = cv.height = 1; live = null; ps = []; return; }
    const fresh = !live || live.s !== s || Math.abs(live.W - innerWidth) > 60; size(cv, innerWidth, innerHeight); if (fresh) seed(s, innerWidth, innerHeight);
    live = { s, cv, W: innerWidth }; last = performance.now(); raf = requestAnimationFrame(tick);
  }
  window.SKINS = { list: LIST, by: BY, paint, thumb, motion };
})();
