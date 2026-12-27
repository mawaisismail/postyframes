const cl = p => clamp(p, 0, 1), ease = p => { p = cl(p); return p * p * (3 - 2 * p); }, f = n => n.toFixed(1);
const swing = (q, a) => q <= 0 ? 0 : a * Math.exp(-2.6 * q) * Math.cos(9 * q);
const tone = (a, b, p) => { const A = [1, 3, 5].map(i => parseInt(a.slice(i, i + 2), 16)), B = [1, 3, 5].map(i => parseInt(b.slice(i, i + 2), 16)); return "#" + A.map((v, i) => Math.round(v + (B[i] - v) * p).toString(16).padStart(2, "0")).join(""); };
let cut = null;
const paint = c => cut ? `fill="${cut.c}" stroke="${cut.c}" stroke-width="${cut.w}" stroke-linejoin="round"` : `fill="${c}"`;
const rect = (x, y, w, h, c, r) => `<rect x="${f(x)}" y="${f(y)}" width="${f(w)}" height="${f(h)}" rx="${r || 0}" ${paint(c)}/>`;
const ball = (x, y, r, c) => `<circle cx="${f(x)}" cy="${f(y)}" r="${f(r)}" ${paint(c)}/>`;
const shape = (d, c) => `<path d="${d}" ${paint(c)}/>`;
const line = (d, c, w) => `<path d="${d}" fill="none" stroke="${cut ? cut.c : c}" stroke-width="${cut ? w + cut.w : w}" stroke-linecap="round" stroke-linejoin="round"/>`;
const word = (x, y, size, c, w) => `<text x="${f(x)}" y="${f(y)}" font-size="${f(size)}" font-weight="800" letter-spacing="${f(-0.03 * size)}" text-anchor="middle" fill="${c}">${w}</text>`;
const put = (x, y, turn, inside, k) => `<g transform="translate(${f(x)} ${f(y)}) rotate(${f(turn)}) scale(${(k || 1).toFixed(3)})">${inside}</g>`;
const ink = look.ink, steel = "#dfe6ea", dim = "#a9b6bf", low = tone(look.board, look.words, 0.2), hole = tone(look.board, look.words, 0.17);

const tools = {
  spanner: () => shape("M-26 70L-20 330H20L26 70Z", steel) + shape("M0 -34C46 -34 74 0 74 42C74 84 46 110 0 110C-46 110 -74 84 -74 42C-74 6 -50 -26 -24 -32V34L0 52L24 34V-32C16 -34 8 -34 0 -34Z", steel) + ball(0, 364, 56, steel) + (cut ? "" : ball(0, 364, 28, look.board) + line("M0 130V290", dim, 12)),
  screwdriver: () => rect(-13, 150, 26, 250, steel, 4) + shape("M-13 390L-22 430H22L13 390Z", dim) + rect(-46, -30, 92, 190, look.red, 34) + (cut ? "" : line("M-18 0V120M18 0V120", tone(look.red, ink, 0.3), 9)),
  hammer: () => rect(-20, 40, 40, 390, look.wood, 16) + shape("M-104 -20H50Q92 -20 104 30L70 22Q56 58 20 58H-104Z", dim) + rect(-122, -30, 40, 98, steel, 8),
  pump: () => line("M-82 -18H82", ink, 34) + rect(-9, -10, 18, 160, steel) + rect(-34, 110, 68, 280, look.yellow, 12) + rect(-86, 384, 172, 34, ink, 14) + line("M34 350C110 350 118 250 92 170", ink, 14),
  wheel: () => (cut ? ball(0, 170, 196, ink) : `<circle cx="0" cy="170" r="180" fill="none" stroke="${ink}" stroke-width="32"/><circle cx="0" cy="170" r="156" fill="none" stroke="${steel}" stroke-width="14"/>` + line(Array.from({ length: 12 }, (_, i) => { const a = i * Math.PI / 6 + 0.2, b = a + (i % 2 ? 0.5 : -0.5); return `M${f(18 * Math.cos(b))} ${f(170 + 18 * Math.sin(b))}L${f(150 * Math.cos(a))} ${f(170 + 150 * Math.sin(a))}`; }).join(""), steel, 5) + ball(0, 170, 26, look.red)),
  brush: () => rect(-24, -30, 48, 220, look.wood, 22) + rect(-72, 180, 144, 76, steel, 6) + shape("M-70 256H70L60 400Q30 380 8 420Q-20 384 -58 408Z", look.red),
  scissors: () => shape("M-20 160L-52 430Q-20 400 14 170Z", steel) + shape("M20 160L52 430Q20 400 -14 170Z", dim) + line("M0 160L-44 70M0 160L44 70", look.red, 30) + (cut ? ball(-52, 24, 62, "") + ball(52, 24, 62, "") : `<circle cx="-52" cy="24" r="46" fill="none" stroke="${look.red}" stroke-width="28"/><circle cx="52" cy="24" r="46" fill="none" stroke="${look.red}" stroke-width="28"/>` + ball(0, 166, 10, ink)),
  ladle: () => line("M0 -10V300", steel, 26) + shape("M-96 290H96Q92 410 0 410Q-92 410 -96 290Z", steel) + (cut ? "" : shape("M-96 290H96L92 314H-92Z", dim))
};

const wear = {
  overalls: () => {
    const c = look.cloth, d = tone(c, ink, 0.32), l = tone(c, "#ffffff", 0.3);
    let s = line("M-104 200L-62 6M104 200L62 6", d, 50) + shape("M-140 176H140Q144 330 214 404L236 566L252 1010H34L0 690L-34 1010H-252L-236 566L-214 404Q-144 330 -140 176Z", c);
    if (cut) return s;
    s += rect(-258, 966, 232, 62, l, 8) + rect(26, 966, 232, 62, l, 8) + rect(-92, 250, 184, 150, d, 14) + line("M-126 192H126", l, 7) + line("M-206 424H206", d, 26) + line("M0 440V676", d, 8) + line("M-222 470Q-150 490 -128 570M222 470Q150 490 128 570", l, 7);
    s += rect(-196, 716, 126, 150, d, 12) + rect(70, 716, 126, 150, d, 12) + line("M-184 728H-82V854H-184ZM82 728H184V854H82Z", l, 5);
    return s + ball(-104, 206, 25, look.yellow) + ball(104, 206, 25, look.yellow);
  },
  apron: () => {
    const c = look.cloth, d = tone(c, ink, 0.32), l = tone(c, "#ffffff", 0.3);
    let s = line("M-108 200C-110 40 -60 6 0 6C60 6 110 40 108 200", d, 34) + line("M-214 440C-300 470 -286 560 -262 640M214 440C300 470 286 560 262 640", d, 24) + shape("M-140 176H140Q146 330 224 410L262 1000Q0 1050 -262 1000L-224 410Q-146 330 -140 176Z", c);
    if (cut) return s;
    return s + line("M-124 196H124", l, 8) + rect(-92, 250, 184, 150, d, 14) + shape("M-180 560H180V720Q180 780 120 780H-120Q-180 780 -180 720Z", d) + line("M0 566V776M-166 580H166", l, 7) + line("M-236 944Q0 990 236 944", l, 7);
  },
  coat: () => {
    const c = look.cloth, d = tone(c, ink, 0.22), l = tone(c, "#ffffff", 0.4);
    let s = shape("M-96 20L-196 70Q-236 100 -250 180L-300 640L-206 660L-176 420L-214 1010H214L176 420L206 660L300 640L250 180Q236 100 196 70L96 20Z", c);
    if (cut) return s;
    s += line("M-176 200L-178 430M176 200L178 430", d, 9) + line("M0 330V1000", d, 9) + shape("M-96 20L-130 90L-60 150L0 330L60 150L130 90L96 20L0 200Z", d) + rect(-172, 640, 136, 150, l, 10) + rect(36, 640, 136, 150, l, 10);
    return s + [440, 580, 860].map(y => ball(24, y, 13, look.yellow)).join("");
  }
};
const suit = wear[look.wear] || wear.overalls;
const painted = make => { cut = { c: look.paint, w: 34 }; let s = make(); cut = { c: low, w: 6 }; s += make(); cut = null; return s; };
const bench = y => rect(-40, y, 2240, 170, tone(look.wood, ink, 0.22)) + rect(-40, y, 2240, 44, look.wood) + line(`M60 ${y + 92}H500M640 ${y + 92}H1020M1140 ${y + 92}H1580M1720 ${y + 92}H2100`, tone(look.wood, ink, 0.36), 9);
const hook = c => line("M0 -46V-6Q0 14 18 10", c || look.words, 14);

function hung(name, x, y, k, q, side, turn) {
  const make = tools[name];
  if (!make) throw new Error(`"${name}" is no tool of board.js: ${Object.keys(tools).join(", ")}`);
  const p = q === undefined ? 1 : cl(q / 0.22), far = (1 - p) * (1 - p) * 760 * (side || 1);
  return put(x, y, 0, painted(make), k) + put(x + far, y - far * 0.3, q === undefined ? turn || 0 : swing(q - 0.22, 13) + far * 0.05, make() + hook(), k);
}

function days(t, x, y, n) {
  const names = look.day_letters.split(" "), W = 216, H = 510, at = i => [x + 175 + (i < 4 ? i : i - 3.5) * 243, y + 640 + (i < 4 ? 0 : 1) * 560];
  let s = "", loose = "";
  const side = n === 4 ? -1 : 1;
  for (let i = 0; i < 7; i++) {
    const [cx, cy] = at(i), free = i >= n, q = t - 0.95, r = 74 + 5 * Math.sin(t * 3 + i);
    const card = rect(-W / 2, 0, W, H, look.paint, 26) + word(0, 340, 214, ink, names[i]) + ball(0, 38, 13, low);
    if (free) {
      const spin = t * 26 + i * 20, open = i === n ? cl((q - 0.25) / 0.3) : 1;
      s += rect(cx - W / 2, cy, W, H, look.yellow, 26) + put(cx, cy + 255, spin, line(Array.from({ length: 8 }, (_, k) => { const a = k * Math.PI / 4; return `M${f(66 * Math.cos(a))} ${f(66 * Math.sin(a))}L${f(88 * Math.cos(a))} ${f(88 * Math.sin(a))}`; }).join(""), look.red, 14) + ball(0, 0, 48, look.red), 0.55 + 0.45 * open);
    }
    if (!free) s += put(cx, cy + 6, swing(t - 0.12 - i * 0.07, 5), card);
    if (i === n) loose = q < 0 ? put(cx, cy, 0, card) : q < 0.42 ? put(cx + side * (W / 2 - 26), cy + 26, -side * 34 * ease(q / 0.32), `<g transform="translate(${-side * (W / 2 - 26)} -26)">${card}</g>`) : put(cx + side * (30 + 90 * (q - 0.42)), cy + 40 + 2600 * (q - 0.42) * (q - 0.42), -side * (34 + 150 * (q - 0.42)), card);
  }
  return s + loose;
}

function clock(t, x, y, from, to) {
  const cx = x + 540, cy = y + 1192, R = 456, p = ease((t - 0.45) / 1.15), h = mix(from, to, p), a = v => (v / 12) * 2 * Math.PI - Math.PI / 2, sweep = h - from, ring = t > 1.6 ? 5 * Math.exp(-5 * (t - 1.6)) * Math.sin(70 * t) : 0;
  const P = (r, v) => `${f(r * Math.cos(a(v)))} ${f(r * Math.sin(a(v)))}`;
  let s = ball(0, 0, R + 34, ink) + ball(0, 0, R, look.paint);
  if (sweep > 0.05) s += shape(`M0 0L${P(R - 24, from)}A${R - 24} ${R - 24} 0 ${sweep > 6 ? 1 : 0} 1 ${P(R - 24, h)}Z`, look.yellow);
  for (let i = 0; i < 12; i++) if (i % 3) s += line(`M${P(R - 60, i)}L${P(R - 36, i)}`, ink, 14);
  [[12, 0], [3, 3], [6, 6], [9, 9]].forEach(([w, v]) => { s += word(330 * Math.cos(a(v)), 330 * Math.sin(a(v)) + 40, 116, ink, w); });
  const minute = (h % 1) * 12;
  s += line(`M0 0L${P(200, h)}`, look.red, 42) + line(`M0 0L${P(262, minute)}`, ink, 24) + ball(0, 0, 36, ink);
  return line(`M${cx} ${cy - R - 60}V${cy - R - 20}`, look.words, 26) + put(cx, cy, ring, s);
}

function plates(t, x, y, what) {
  const all = what.split(""), wide = c => /[.,:\/ ]/.test(c) ? 0.42 : 1, sum = all.reduce((n, c) => n + wide(c), 0), W = Math.min(330, (1000 - 18 * (all.length - 1)) / sum), H = Math.min(960, W * 2.9), place = all.reduce((p, c) => [...p, p[p.length - 1] + W * wide(c) + 18], [x + 540 - (sum * W + 18 * (all.length - 1)) / 2]), top = y + 1190 - H / 2;
  let s = "", digit = 0;
  all.forEach((c, i) => {
    const num = /\d/.test(c), stop = 0.75 + 0.28 * digit, q = t - stop, own = W * wide(c), px = place[i] + own / 2;
    let show = c, turn = 0;
    if (num) { digit++; if (q < 0) { const k = Math.max(0, Math.floor(t / 0.075)); show = (Number(c) + 20 - (Math.round(stop / 0.075) - k) % 10) % 10; turn = 1 - (t / 0.075) % 1; } }
    const k = q < 0 && num ? 1 : 1 + 0.07 * Math.exp(-7 * Math.max(0, q)) * (num ? 1 : 0), ground = num ? look.paint : look.red, on = num ? ink : look.paint;
    s += line(`M${f(px - own * 0.28)} ${f(top - 40)}V${f(top + 30)}M${f(px + own * 0.28)} ${f(top - 40)}V${f(top + 30)}`, look.words, 14);
    s += put(px, top + H / 2, (num ? swing(q, 3) : 0) + 0.7 * Math.sin(t * 2.4 + i), rect(-own / 2, -H / 2, own, H, ground, 28) + word(0, W * 0.47, W * 1.32, on, show) + (turn > 0 ? rect(-W / 2, -H / 2 + (H / 2) * (1 - turn), W, (H / 2) * turn, tone(look.paint, ink, 0.12), 28) : "") + rect(-own / 2, -5, own, 10, tone(ground, ink, 0.25)) + ball(-own * 0.28, -H / 2 + 34, 11, ink) + ball(own * 0.28, -H / 2 + 34, 11, ink), k);
  });
  return s;
}

function picture(what, t, x, y) {
  const [kind, ...rest] = what.trim().split(/\s+/);
  if (kind === "days") return days(t, x, y, +rest[0]);
  if (kind === "clock") return clock(t, x, y, +rest[0], +rest[1]);
  if (kind === "plates") return plates(t, x, y, rest.join(" "));
  if (kind === "tool") return hung(rest[0], x + 540, y + 720, 2.2, t - 0.5, 1);
  throw new Error(`"${what}" is no picture: write "days 4", "clock 8 16", "plates €24" or "tool hammer"`);
}
const noise = (what, s) => {
  const kind = what.trim().split(/\s+/)[0];
  if (kind === "days") return [[s + 0.95, "cardboard tears, close", 0.36], [s + 1.75, "cardboard box drops on wood", 0.38]];
  if (kind === "clock") return [...[0, 1, 2, 3, 4, 5, 6, 7].map(i => [s + 0.55 + 0.13 * i, "tick", 0.75]), [s + 1.6, "small brass bell, close", 0.34]];
  if (kind === "plates") return [[s + 0.75, "steel plate hits steel, close", 0.32], [s + 1.03, "steel plate hits steel, close", 0.32]];
  return [[s + 0.72, "steel hammer on wood, close", 0.5]];
};
