const cl = p => clamp(p, 0, 1), ease = p => { p = cl(p); return p * p * (3 - 2 * p); }, f = n => n.toFixed(1), bump = p => p <= 0 || p >= 1 ? 0 : Math.sin(Math.PI * p);
const rgb = c => [1, 3, 5].map(i => parseInt(c.slice(i, i + 2), 16)), tone = (a, b, p) => { const A = rgb(a), B = rgb(b); return "#" + A.map((v, i) => Math.round(v + (B[i] - v) * p).toString(16).padStart(2, "0")).join(""); };
const light = c => { const [r, g, b] = rgb(c).map(v => { v /= 255; return v <= 0.04045 ? v / 12.92 : Math.pow((v + 0.055) / 1.055, 2.4); }); return 0.2126 * r + 0.7152 * g + 0.0722 * b; };
const contrast = (a, b) => { const x = light(a) + 0.05, y = light(b) + 0.05; return x > y ? x / y : y / x; };
const apart = (a, b) => { const A = rgb(a), B = rgb(b), m = (A[0] + B[0]) / 2; return Math.sqrt((2 + m / 256) * (A[0] - B[0]) ** 2 + 4 * (A[1] - B[1]) ** 2 + (2 + (255 - m) / 256) * (A[2] - B[2]) ** 2); };
const best = (ground, ...inks) => inks.reduce((a, b) => contrast(ground, b) > contrast(ground, a) ? b : a);
const inkOn = ground => contrast(ground, look.paper) >= 2.9 ? look.paper : best(ground, look.paper, look.night);
const pair = (text, what) => { const m = String(text).trim().match(/^(\d{1,3})\s*[:\-–]\s*(\d{1,3})$/); if (!m) throw new Error(`${what} "${text}" is no score: write it like 3:2`); return [+m[1], +m[2]]; };

const alike = apart(look.home_color, look.away_color) < 190;
const kit = [
  { ground: look.home_color, ink: inkOn(look.home_color) },
  alike ? { ground: apart(look.home_color, look.paper) > 190 ? look.paper : look.night, ink: look.away_color } : { ground: look.away_color, ink: inkOn(look.away_color) }
];
const last = pair(look.score, "score"), first = pair(look.before, "before");
const star = look.best_by === "away" ? 1 : 0, win = last[0] === last[1] ? -1 : last[0] > last[1] ? 0 : 1;
const skins = ["#f3c9a5", "#d99a6c", "#a8673f", "#6f4229"], hairs = ["#2a1b16", "#6b3f22", "#c98b3f", "#1a1a22", "#a8432a", "#d8d2c8"];

const C = 27, COLS = 40, ROWS = 53, SEAM = 26.5, W = COLS * C, H = ROWS * C;
const NONE = 0, HOME = 1, AWAY = 2, HOMEINK = 3, AWAYINK = 4, DARK = 5, WHITE = 6, BALL = 7, SKIN = 8, HAIR = 9, HOMELOW = 10, AWAYLOW = 11, NET = 12, WOOD = 13, HOMEKIT = 14, AWAYKIT = 15;
const seen_on = c => { let k = 0; while (k < 0.9 && contrast(tone(c, look.paper, k), look.night) < 2.6) k += 0.05; return tone(c, look.paper, k > 0.3 ? 0.88 : k); };
const behind = (c => kit.some(k => contrast(k.ground, c) < 1.5) ? tone(look.night, look.paper, 0.45) : c)(tone(look.night, "#000000", 0.25));
const paints = [null, kit[0].ground, kit[1].ground, kit[0].ink, kit[1].ink, look.night, look.paper, look.ball, "#e2a274", "#3a221a", tone(seen_on(kit[0].ground), look.paper, 0.25), tone(seen_on(kit[1].ground), alike ? look.away_color : look.paper, 0.25), tone(look.night, look.paper, 0.42), tone(look.night, look.ground, 0.72), seen_on(kit[0].ground), seen_on(kit[1].ground)];
const shades = paints.map(c => c && [c, tone(c, "#ffffff", 0.1), tone(c, "#000000", 0.09)]);

const grid = fill => new Uint8Array(COLS * ROWS).fill(fill);
const dot = (g, x, y, c) => { if (x >= 0 && y >= 0 && x < COLS && y < ROWS) g[y * COLS + x] = c; };
function cap(g, x1, y1, x2, y2, r, c, r2) {
  const e = r2 === undefined ? r : r2, m = Math.max(r, e), dx = x2 - x1, dy = y2 - y1, n = dx * dx + dy * dy || 1;
  for (let y = Math.max(0, Math.floor(Math.min(y1, y2) - m)); y <= Math.min(ROWS - 1, Math.ceil(Math.max(y1, y2) + m)); y++)
    for (let x = Math.max(0, Math.floor(Math.min(x1, x2) - m)); x <= Math.min(COLS - 1, Math.ceil(Math.max(x1, x2) + m)); x++) {
      const px = x + 0.5, py = y + 0.5, u = cl(((px - x1) * dx + (py - y1) * dy) / n), k = r + (e - r) * u, qx = px - x1 - dx * u, qy = py - y1 - dy * u;
      if (qx * qx + qy * qy <= k * k) g[y * COLS + x] = c;
    }
}
const box = (g, x, y, w, h, c) => { for (let b = Math.max(0, Math.round(y)); b < Math.min(ROWS, Math.round(y + h)); b++) for (let a = Math.max(0, Math.round(x)); a < Math.min(COLS, Math.round(x + w)); a++) g[b * COLS + a] = c; };

const arc = (cx, cy, rx, ry, a, b) => Array.from({ length: 13 }, (_, i) => { const v = (a + (b - a) * i / 12) * Math.PI / 180; return [cx + rx * Math.cos(v), cy + ry * Math.sin(v)]; });
const strokes = {
  0: [[...arc(0.5, 0.3, 0.5, 0.3, 180, 360), ...arc(0.5, 0.7, 0.5, 0.3, 0, 180), [0, 0.3]]],
  1: [[[0.08, 0.24], [0.56, 0], [0.56, 1]]],
  2: [[...arc(0.5, 0.29, 0.5, 0.29, 190, 375), [0, 1], [1, 1]]],
  3: [[...arc(0.47, 0.25, 0.47, 0.25, 200, 435), [0.34, 0.48]], [[0.34, 0.48], ...arc(0.47, 0.735, 0.53, 0.265, 290, 520)]],
  4: [[[0.74, 1], [0.74, 0], [0, 0.7], [1, 0.7]]],
  5: [[[0.94, 0], [0.1, 0], [0.04, 0.46], ...arc(0.48, 0.69, 0.52, 0.31, 235, 510)]],
  6: [[[0.8, 0], [0.12, 0.5], ...arc(0.5, 0.69, 0.5, 0.31, 200, 560)]],
  7: [[[0, 0], [1, 0], [0.36, 1]]],
  8: [[...arc(0.5, 0.25, 0.43, 0.25, 0, 360)], [...arc(0.5, 0.74, 0.5, 0.26, 0, 360)]],
  9: [[[0.2, 1], [0.88, 0.5], ...arc(0.5, 0.31, 0.5, 0.31, 20, 380)]]
};
function number(g, n, y, h, c) {
  const s = String(n).split(""), k = s.length, r = k > 2 ? 1.75 : k > 1 ? 2 : 2.25, w = k > 2 ? 10.6 : k > 1 ? 13.6 : 15.6, gap = k > 2 ? 1.6 : 2.6, one = d => d === "1" ? 0.62 : 1;
  let x = 20 - (s.reduce((a, d) => a + w * one(d), 0) + gap * (k - 1)) / 2;
  s.forEach(d => { const own = w * one(d); strokes[d].forEach(l => { for (let i = 1; i < l.length; i++) cap(g, x + r + l[i - 1][0] * (own - 2 * r), y + r + l[i - 1][1] * (h - 2 * r), x + r + l[i][0] * (own - 2 * r), y + r + l[i][1] * (h - 2 * r), r, c); }); x += own + gap; });
}
function board(a, b) {
  const g = grid(HOME);
  box(g, 0, SEAM, COLS, ROWS, AWAY);
  number(g, a, 3, 17.4, HOMEINK);
  number(g, b, 33, 17.4, AWAYINK);
  return g;
}

const body = "hip neck head knee1 foot1 knee2 foot2 elbow1 hand1 elbow2 hand2".split(" ");
const pose = {
  run1:   [0, -15, 2.5, -24, 5, -30, 5.5, -10.5, 3, -3.5, -4, -8.5, -10, -9.5, -4, -21, -3, -15.5, 6, -19, 10, -21.5],
  run2:   [0, -15.5, 2.5, -24.5, 5, -30.5, -3.5, -9, -9, -8.5, 5.5, -11, 5, -4, 6, -19.5, 10, -21.5, -3.5, -21, -3, -16],
  plant:  [-1, -14.5, -2, -24, 0.5, -30, 1.5, -8, 2.5, -1.5, -6, -10.5, -12, -14.5, -8, -23, -12.5, -26, 4.5, -23, 9, -26],
  strike: [0, -14.5, -2.5, -23.5, -0.5, -29.5, 1.5, -8, 2, -1.5, 4.5, -9.5, 9.5, -4.5, -8, -25.5, -13, -27, 3, -19, 7, -17],
  follow: [1, -15.5, -2.5, -24, -1, -30, 1.5, -8.5, 1.5, -2.5, 8, -14.5, 14.5, -18.5, -8, -23, -13, -21, 3, -20, 8, -23],
  cock:   [0, -17, -2, -26, 0.5, -32, 4, -13, 3, -7, -4, -11, -9, -7, 4, -28, 9, -29, -7.5, -28, -8, -34],
  hurl:   [1, -17, 3.5, -26, 6, -32, 3, -11, 1, -5, -5, -12, -10, -10, -1, -22, -4, -18, 8, -29, 13, -30],
  dip:    [-1, -12, 1, -21, 3.5, -26.5, 5, -8, 1.5, -1.5, 4, -7.5, -1, -1.5, 5, -17, 9, -21, 5, -16.5, 9, -20],
  rise:   [0, -17, 0.5, -26.5, 2, -32.5, 2, -10, 0, -4, 1, -10.5, -2, -5, 5, -29.5, 4.5, -35, 6, -30, 6.5, -36],
  shoot:  [0, -19, 0, -28.5, 1.5, -34.5, 1, -12, -0.5, -6, 0, -12, -2.5, -6.5, 4, -33, 8, -38, 5, -33, 9.5, -39],
  block:  [0, -18, -1, -27.5, -2.5, -33.5, -1, -11, 1, -5.5, 1, -11, 3.5, -6, -4, -33, -7, -39, 3, -23, 7, -20]
};
const blend = (a, b, p) => a.map((v, i) => v + (b[i] - v) * p);
function player(g, x, y, p, k, team, flip) {
  const at = i => [x + p[i * 2] * k * (flip ? -1 : 1), y + p[i * 2 + 1] * k], limb = (a, b, r, c, r2) => cap(g, ...at(a), ...at(b), r * k, c, (r2 || r) * k), shirt = team ? AWAYKIT : HOMEKIT, low = team ? AWAYLOW : HOMELOW;
  limb(1, 9, 1.5, low); limb(9, 10, 1.2, SKIN);
  limb(0, 3, 2.1, SKIN, 1.6); limb(3, 4, 1.5, low, 1.2); limb(4, 4, 1.7, WHITE);
  limb(0, 5, 2.4, WHITE, 1.8); limb(5, 6, 1.6, shirt, 1.3); limb(6, 6, 1.8, WHITE);
  limb(0, 3, 2.3, WHITE, 0.6);
  limb(0, 1, 2.8, shirt, 3.3);
  limb(1, 7, 1.7, shirt); limb(7, 8, 1.3, SKIN); limb(8, 8, 1.6, SKIN);
  const [hx, hy] = at(2); cap(g, hx, hy, hx, hy, 3 * k, HAIR); cap(g, hx + (flip ? -1 : 1) * k, hy + 0.8 * k, hx + (flip ? -1 : 1) * k, hy + 1.2 * k, 2.3 * k, SKIN);
}
function glide(list, t) { let i = 0; while (i < list.length - 2 && t > list[i + 1][0]) i++; const [a, p] = list[i], [b, q] = list[i + 1]; return blend(pose[p], pose[q], ease((t - a) / (b - a))); }

const STRIKE = 0.85, HIT = 2.75;
const slow = t => t < 1.55 ? t : t < 2.35 ? 1.55 + (t - 1.55) * 0.42 : 1.886 + (t - 2.35) * 1.4;
const kind = { kick: 1, throw: 1, save: 1, basket: 1 }[look.best] ? look.best : (() => { throw new Error(`best "${look.best}" is unknown: kick, throw, save or basket`); })();
const shooter = kind === "save" ? 1 - star : star;

function net(g, x0, y0, x1, y1, px, py, power) {
  for (let y = y0; y < y1; y++) for (let x = x0; x < x1; x++) {
    const dx = x + 0.5 - px, dy = y + 0.5 - py, pull = power * Math.exp(-(dx * dx + dy * dy) / 60), u = x - dx * pull * 0.7, v = y - dy * pull * 0.7;
    if (Math.floor(u + 400) % 4 === 0 || Math.floor(v + 400) % 4 === 0) dot(g, x, y, NET);
  }
}
function goal(g, t, ox) {
  const u = (slow(t) - slow(1.45)) / (slow(HIT) - slow(1.45)), p = cl(u), after = t - HIT, save = kind === "save", ground = 44, lift = 4;
  const bx = mix(31, 31.5, p) + 2 * bump(p), by = mix(51, 21.5, Math.pow(p, 0.8)) - lift * bump(p), br = mix(5, 2.3, p), shake = after > 0 ? Math.exp(-4 * after) * Math.cos(16 * after) : 0;
  box(g, 0, ground, COLS, ROWS, WOOD);
  net(g, Math.round(ox + 3), 15, Math.round(ox + 37), ground, ox + 31.5, 21.5, save ? 0 : after > 0 ? 0.75 + 0.3 * shake : 0);
  box(g, ox + 1, 13, 2, ground - 13, WHITE); box(g, ox + 37, 13, 2, ground - 13, WHITE); box(g, ox + 1, 13, 38, 2, WHITE);
  const j = ease((p - (save ? 0.22 : 0.34)) / (save ? 0.78 : 0.66)), team = 1 - shooter, low = team ? AWAYLOW : HOMELOW, shirt = team ? AWAYKIT : HOMEKIT, fall = after > 0 ? Math.min(9, 60 * after * after) : 0;
  const hx = ox + mix(19, save ? 21.5 : 18.5, j), hy = mix(33, 32, j) - 3 * bump(j) + fall, lean = mix(0, save ? 1.02 : 0.98, j), ax = Math.sin(lean), ay = -Math.cos(lean), at = (l, s) => [hx + ax * l - ay * s, hy + ay * l + ax * s], limb = (a, b, r, c, r2) => cap(g, ...a, ...b, r, c, r2);
  const arms = ease((p - 0.15) / 0.55), reach = save ? 15.6 : 12.2;
  limb(at(0, 1.6), at(mix(-5, -5.5, j), mix(3.6, 1.8, j)), 1.8, WHITE); limb(at(-5, mix(3.6, 1.8, j)), at(-10.5, mix(3.4, 4.2, j)), 1.4, low);
  limb(at(0, -1.6), at(mix(-5, -4.5, j), mix(-3.6, -3.4, j)), 1.8, WHITE); limb(at(mix(-5, -4.5, j), mix(-3.6, -3.4, j)), at(mix(-10.5, -9, j), mix(-3.4, -1.4, j)), 1.4, low);
  limb(at(0, 0), at(7.5, 0), 2.7, shirt, 3.1);
  for (const s of [-1, 1]) { const el = at(mix(4, 11, arms), s * mix(5.5, 2.2, arms)), hand = at(mix(3, reach, arms), s * mix(8.5, 1.1, arms)); limb(at(7.5, s * 2.4), el, 1.6, shirt); limb(el, hand, 1.3, low); limb(hand, hand, 1.9, WHITE); }
  const head = at(12, 0); cap(g, ...head, ...head, 2.8, HAIR); limb(at(11.4, 0.4), at(11.2, 0.4), 2.1, SKIN);
  if (u > 0) {
    if (p < 1) for (let i = 1; i < 6; i++) { const q = cl(p - i * 0.05), tx = mix(31, 31.5, q) + 2 * bump(q), ty = mix(51, 21.5, Math.pow(q, 0.8)) - lift * bump(q); cap(g, ox + tx, ty, ox + tx, ty, mix(5, 2.3, q) * (0.75 - i * 0.12), NET); }
    const drop = save ? fall : after > 0 ? Math.min(20, 34 * after * after) : 0;
    cap(g, ox + bx, by + drop, ox + bx, by + drop, br, BALL);
  }
}
function shot(g, t, ox) {
  const ground = 46, near = STRIKE;
  box(g, 0, ground, COLS, ROWS, WOOD);
  const x = ox + mix(2, 14, ease(t / near)), p = kind === "throw" ? glide([[0, "run1"], [0.2, "run2"], [0.42, "run1"], [0.68, "cock"], [near, "hurl"], [1.5, "run1"]], t) : glide([[0, "run1"], [0.2, "run2"], [0.4, "run1"], [0.66, "plant"], [near, "strike"], [near + 0.18, "follow"], [1.6, "follow"]], t);
  player(g, x, ground, p, 1.12, shooter);
  const go = Math.max(0, t - near);
  let bx = ox + mix(37, 26.5, cl(t / near)), by = ground - 3.4;
  if (kind === "throw") { bx = x + p[20] * 1.12 + 1.5; by = ground + p[21] * 1.12 - 2; }
  if (go) { bx += 62 * go; by -= 44 * go - 10 * go * go; for (let i = 1; i < 7; i++) if (go - i * 0.02 > 0) cap(g, bx - i * 1.9, by + i * 1.3, bx - i * 1.9, by + i * 1.3, 3.2 - i * 0.4, NET); }
  cap(g, bx, by, bx, by, 3.4, BALL);
}
function basket(g, t) {
  const leave = 0.95, rise = ease((t - 1.15) / 0.75), oy = rise * 54, ground = 47 + oy, after = t - HIT;
  box(g, 0, ground, COLS, ROWS, WOOD);
  const p = glide([[0, "run1"], [0.35, "dip"], [0.72, "rise"], [leave, "shoot"], [1.5, "shoot"]], t), hop = -5 * bump(cl((t - 0.5) / 0.9)), x = 11;
  if (rise < 1) { player(g, 32, ground + hop * 0.8, glide([[0, "run2"], [0.45, "dip"], [leave + 0.05, "block"], [2, "block"]], t), 0.96, 1 - star, true); player(g, x, ground + hop, p, 0.98, star); }
  const ry = 24 - 54 + oy, rx = 20;
  if (rise > 0) {
    const sway = after > 0 ? 1.6 * Math.exp(-3 * after) * Math.sin(14 * after) : 0;
    box(g, rx - 15, ry - 20, 30, 21, WHITE); box(g, rx - 13.4, ry - 18.4, 26.8, 17.8, DARK); box(g, rx - 5.5, ry - 11, 11, 10, WHITE); box(g, rx - 4, ry - 9.4, 8, 8.4, DARK);
    for (let y = 0; y < 16; y++) { const w = 8.6 - 0.32 * y + (after > 0 ? 2.2 * Math.exp(-3 * after) * bump((y / 16 - after * 2.2 + 0.5)) : 0); for (let x = -9; x <= 9; x++) if (Math.abs(x) <= w && ((x + y + 60) % 4 === 0 || (x - y + 60) % 4 === 0 || Math.abs(Math.abs(x) - w) < 0.6)) dot(g, Math.round(rx + x + sway * y / 16), Math.round(ry + 1 + y), NET); }
  }
  let bx, by;
  if (t < leave) { bx = x + (p[16] + p[20]) / 2 * 0.98 + 0.5; by = ground + hop + (p[17] + p[21]) / 2 * 0.98 - 3.4; if (t < 0.35) { bx = x + 9; by = ground - 3.5 - 14 * Math.abs(Math.cos(t / 0.35 * Math.PI)); } }
  else { const q = cl((slow(t) - leave) / (slow(HIT) - leave)), sx = x + 9, sy = 47 - 5 - 41; bx = mix(sx, rx, q); by = mix(sy + oy, ry, q) - 0 + (q < 1 ? -34 * bump(q) * (0.5 + 0.5 * (1 - rise)) - 10 * bump(q) * rise : 0); if (after > 0) by = ry + 22 * after + 30 * after * after; }
  cap(g, bx, by, bx, by, 4, BALL);
  if (rise > 0) box(g, rx - 9.5, ry, 19, 2, star ? AWAYKIT : HOMEKIT);
}
const source = kind === "basket" ? [20, 24] : [31.5, 21.5];
function moment(t) {
  const g = grid(DARK);
  if (kind === "basket") basket(g, t);
  else { const pan = -46 * ease((t - 1.02) / 0.5); if (pan > -45) shot(g, t, pan); if (pan < -1) goal(g, t, pan + 46); }
  return g;
}
