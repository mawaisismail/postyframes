const things = look.ingredients.split(";").map(s => s.trim()).filter(Boolean).map((s, i) => {
  const hint = /\(([^()]*)\)\s*$/.exec(s), said = hint ? hint[1].trim().split(/\s+/) : [], named = said.find(w => KINDS[w.toLowerCase()]), paint = said.find(w => /^#[0-9a-f]{6}$/i.test(w));
  const text = named || paint ? s.slice(0, hint.index).trim() : s, cut = text.indexOf(":"), amount = cut < 0 ? "" : text.slice(0, cut).trim(), name = text.slice(cut + 1).trim();
  const kind = named ? named.toLowerCase() : known(name), many = parseInt(amount, 10);
  return { amount, name, kind, c: (paint || KINDS[kind].c).toLowerCase(), wet: KINDS[kind].wet && paint ? paint : KINDS[kind].wet, seed: i * 5 + 3, n: many > 0 && many < 9 ? many : 4, step: -1, i };
});
if (things.length < 3 || things.length > 6) throw new Error(`ingredients names ${things.length}. Give 3 to 6, with ; between them`);
const cells = s => s.split(",").map(w => w.trim()), minutes = cells(look.minutes).map(w => parseFloat(w) || 0), hows = cells(look.how), adds = cells(look.adds);
const WAYS = ["fry", "boil", "stir", "bake", "cover", "top"];
hows.forEach(h => { if (!WAYS.includes(h)) throw new Error(`how names "${h}". Use ${WAYS.join(", ")}`); });
for (const v of [look.cooked_in, look.served_in]) if (!["pan", "pot", "bowl", "tin", "plate"].includes(v)) throw new Error(`"${v}" is not one of pan, pot, bowl, tin, plate`);
adds.slice(0, 4).forEach((l, s) => l.split(/\s+/).forEach(w => { const g = things[parseInt(w, 10) - 1]; if (g) g.step = s; }));
things.filter(g => g.step < 0).forEach(g => { g.step = 0; });

const said = [look.step1, look.step2, look.step3, look.step4], read = w => 0.9 + 0.27 * w.split(/\s+/).length;
const A = 2.3, B = A + 1.75 + 0.34 * things.length, at = [B];
said.forEach((w, i) => at.push(at[i] + Math.max(things.some(g => g.step === i) ? 2.5 : 2.1, read(w))));
const C = at[4], whole = C + Math.max(3, 0.8 + read(look.close));
const total = minutes.reduce((a, b) => a + b, 0), upto = minutes.map((_, i) => minutes.slice(0, i).reduce((a, b) => a + b, 0));
const BIG = 1.16, HIGH = 1250, LOW = 1190;
const land = g => { const same = things.filter(o => o.step === g.step), j = same.indexOf(g), n = same.length; return { t: at[g.step] + 0.5 + 0.3 * j, a: n === 1 ? -0.9 : -0.6 - 1.94 * j / (n - 1) }; };
things.forEach(g => Object.assign(g, land(g)));

function rests(n) {
  if (n <= 3) return Array.from({ length: n }, (_, i) => [i % 2 ? 750 : 330, 470 + i * 375, 1.08]);
  if (n === 4) return [0, 1, 2, 3].map(i => [i % 2 ? 790 : 290, (i % 2 ? 560 : 480) + (i >> 1) * 560, 1.1]);
  return Array.from({ length: n }, (_, i) => [i === 4 && n === 5 ? 540 : i % 2 ? 790 : 290, (i % 2 ? 480 : 420) + (i >> 1) * 415, 0.78]);
}
const places = rests(things.length);

const hot = i => ["fry", "boil", "bake", "cover"].includes(hows[i]);
const heated = t => { let q = 0, all = 0; for (let i = 0; i < 4; i++) if (hot(i)) { all++; q += cl((t - at[i] - 0.5) / (at[i + 1] - at[i] - 0.5)); } return all ? q / all : 0; };
const turned = t => { let q = 0; for (let i = 0; i < 4; i++) if (hows[i] === "stir") q += ease((t - at[i] - 0.9) / (at[i + 1] - at[i] - 1)); return q * 4.4; };
const soaked = t => {
  let c = null, p = 0;
  for (const g of [...things].sort((a, b) => a.t - b.t)) if (g.wet) { const q = Math.round(ease((t - g.t - 0.25) / 0.9) * 20) / 20; if (q > 0) { c = c ? tone(c, g.wet, q * 0.6) : g.wet; p = Math.max(p, q); } }
  if (look.sauce) { const q = Math.round(ease((t - at[0] - 0.8) / (at[3] - at[0])) * 12) / 12; if (p > 0 || q > 0) { c = c ? tone(c, look.sauce, q) : look.sauce; p = Math.max(p, q); } }
  return [c, p];
};

function food(t) {
  const p = Math.round(heated(t) * 6) / 6, [c, full] = soaked(t), spin = turned(t);
  const calm = things.every(g => t < g.t || t > g.t + 1.05 + (KINDS[g.kind].melts ? 2.1 : 0));
  return calm ? keep(`food ${p} ${c} ${full} ${spin} ${things.filter(g => t >= g.t).length}`, () => cooked(t, p, c, full, spin)) : cooked(t, p, c, full, spin);
}
function cooked(t, p, c, full, spin) {
  let s = "";
  if (c && full > 0) {
    s += shape(blob(R * (0.3 + 0.7 * full), 8, 14, 0.05 * (1 - full)), dark(c, 0.14)) + shape(blob(R * (0.27 + 0.68 * full), 9, 14, 0.04), c) + [0, 1, 2, 3, 4, 5, 6].map(i => { const a = i * 2.4 + spin * 0.5, q = R * full * (0.2 + 0.1 * i); return shape(blob(46 + 12 * (i % 3), i + 3, 7, 0.22), light(c, 0.12), `transform="translate(${f(q * Math.cos(a))} ${f(q * Math.sin(a))})"`); }).join("") + line(arc(R * 0.86 * full, 3.5, 4.3), "#ffffff", 14, `opacity="0.28"`);
  }
  const order = [...things].sort((a, b) => (KINDS[a.kind].top ? 1 : 0) - (KINDS[b.kind].top ? 1 : 0) || a.t - b.t);
  for (const g of order) {
    const d = KINDS[g.kind], n = d.counted ? clamp(g.n, 1, 8) : d.n, from = [R * 1.12 * Math.cos(g.a), R * 1.12 * Math.sin(g.a)], since = t - g.t;
    if (since <= 0) continue;
    if (d.thread) { const q = cl(since / 0.9), pts = Array.from({ length: Math.ceil(60 * q) + 1 }, (_, i) => `${f(-270 + 9 * i)} ${f(230 * Math.sin(i * 0.72) * Math.cos((i - 30) / 24))}`); s += line("M" + pts.join("L"), dark(g.c, 0.3), 17) + line("M" + pts.join("L"), g.c, 12) + line("M" + pts.join("L"), light(g.c, 0.6), 3); continue; }
    const crowd = d.counted ? Math.min(1.3, 1.9 / Math.sqrt(n) + 0.24) : 1, gone = d.melts ? 1 - ease((t - g.t - 1) / 2) : 1;
    let above = "";
    for (let i = 0; i < n; i++) {
      const q = cl((since - 0.4 * i / n) / 0.42);
      if (q <= 0) continue;
      const [w, a0, turn] = d.counted ? ring(i, n, g.seed) : spot(i, n, g.seed, d.swirl), a = a0 + (spin - turned(g.t)) * (1 - 0.45 * w / R), e = out(q), x = mix(from[0], w * Math.cos(a), e), y = mix(from[1], w * Math.sin(a), e), up = Math.sin(Math.PI * q);
      const one = put(x, y - 60 * up, turn + (spin - turned(g.t)) * 40 + 160 * (1 - e), gone * crowd * (1 + 0.55 * up) * (q < 1 ? 1 : 1 + 0.12 * Math.sin(Math.min(1, (since - 0.4 * i / n - 0.42) / 0.16) * Math.PI)), piece(g, g.seed + i, d.r, p));
      if (q < 1) above += one; else s += one;
    }
    s += above;
  }
  return s;
}

const during = (way, t) => { let k = 0; hows.forEach((h, i) => { if (h === way) k = Math.max(k, cl((t - at[i] - 0.5) / 0.35) * cl((at[i + 1] - t) / 0.25)); }); return k; };
const wetter = t => { const c = soaked(t)[0]; return c ? light(c, 0.35) : "#ffe3a0"; };
function action(t) {
  const fry = during("fry", t), boil = Math.max(during("boil", t), 0.7 * during("cover", t)), bake = during("bake", t), c = wetter(t);
  let s = "";
  if (during("boil", t) > 0 && !soaked(t)[0]) s += ball(0, 0, R, "#c4e6ee", `opacity="${(0.42 * during("boil", t)).toFixed(2)}"`) + line(arc(R * 0.86, 3.5, 4.3), "#ffffff", 12, `opacity="${(0.5 * during("boil", t)).toFixed(2)}"`);
  if (fry > 0) for (let i = 0; i < 46; i++) { const q = (t * (2.4 + random(i)) + random(i + 9)) % 1, a = random(i + Math.floor(t * 2.6 + random(i)) * 50) * TAU, w = R * Math.sqrt(random(i + 77)) * 0.97; s += ball(w * Math.cos(a), w * Math.sin(a), 5 + 12 * q, "#fff4cf", `opacity="${(fry * (1 - q) * 0.75).toFixed(2)}"`); }
  if (boil > 0) for (let i = 0; i < 30; i++) { const q = (t * (0.9 + 0.7 * random(i)) + random(i + 9)) % 1, a = i * 2.4, w = R * 0.92 * Math.sqrt(random(i + 40)), r = (12 + 26 * random(i + 3)) * Math.min(1, q * 1.6), o = boil * (q > 0.86 ? (1 - q) / 0.14 : 1); s += ball(w * Math.cos(a), w * Math.sin(a), r, c, `opacity="${(o * 0.55).toFixed(2)}"`) + line(arc(r * 0.72, 3.4, 4.6), "#ffffff", 4, `opacity="${(o * 0.8).toFixed(2)}"`); }
  if (bake > 0) s += ball(0, 0, R, "#ff7a18", `opacity="${(bake * (0.2 + 0.07 * Math.sin(t * 5))).toFixed(3)}"`);
  return s;
}
function tools(t) {
  let s = "";
  hows.forEach((h, i) => {
    const a = at[i], b = at[i + 1];
    if (h === "stir" && t > a + 0.55 && t < b + 0.1) { const q = ease((t - a - 0.55) / 0.4) * (1 - ease((t - b + 0.3) / 0.35)), w = -1.2 + 4.4 * ease((t - a - 0.9) / (b - a - 1)) * 2.2; s += spoon(210 * Math.cos(w) - 900 * (1 - q), 210 * Math.sin(w) + 1300 * (1 - q), 24 + 14 * Math.sin(w)); }
    if (h === "cover" && t > a + 1.15 && t < b + 0.35) { const q = out((t - a - 1.15) / 0.35), g = ease((t - b) / 0.35); s += lid([1050 * (1 - q) + 1150 * g, 60 * g], 1 + 0.5 * (1 - q)); }
  });
  return s;
}

function clock(t) {
  const k = ease((t - B) / 0.5) * (1 - ease((t - C) / 0.3));
  if (k <= 0 || !total) return "";
  let gone = 0;
  for (let i = 0; i < 4; i++) if (t >= at[i]) gone = upto[i] + minutes[i] * ease((t - at[i] - 0.5) / (at[i + 1] - at[i] - 0.8));
  let past = "", rest = "";
  for (let i = 0; i < 72; i++) { const a = i / 72 * TAU - Math.PI / 2, big = i % 6 === 0, r1 = 452, r2 = big ? 494 : 480, d = `M${f(r1 * Math.cos(a))} ${f(r1 * Math.sin(a))}L${f(r2 * Math.cos(a))} ${f(r2 * Math.sin(a))}`; if (i / 72 <= gone / total - 0.0001) past += d; else rest += d; }
  const a = gone / total * TAU - Math.PI / 2;
  return `<g opacity="${k.toFixed(2)}">${rest && line(rest, tone(look.table, look.words, 0.3), 9)}${past && line(past, look.accent, 13)}${ball(473 * Math.cos(a), 473 * Math.sin(a), 23, look.accent)}${ball(473 * Math.cos(a), 473 * Math.sin(a), 10, look.table)}</g>`;
}

const served = t => {
  if (t < A + 0.5) { const q = cl((t - A) / 0.42); return { x: 540, y: HIGH, k: BIG * (1 + 0.05 * Math.sin(Math.min(1, q * 3) * Math.PI)) * (1 - ease((q - 0.2) / 0.5)), turn: -10 * (1 - spring(t * 1.3 + 0.25)) - 140 * ease((q - 0.2) / 0.8) }; }
  if (t >= C) { const same = look.served_in === look.cooked_in && !look.photo, q = same ? spring((t - C) * 1.3) : ease((t - C) / 0.65); return same ? { x: 540, y: mix(LOW, HIGH, q), k: mix(1, BIG, q), turn: 20 * ease((t - C) / 1.1) } : { x: 540 + 1250 * (1 - q), y: HIGH, k: BIG, turn: 50 * (1 - out((t - C) / 1)) }; }
  return null;
};
const plated = k => look.served_in === "plate" ? k * 0.95 : k;
const garnish = things.filter(g => KINDS[g.kind].top).pop() || things[things.length - 1];
function falling(t) {
  const d = KINDS[garnish.kind];
  if (look.photo || !d.draw || d.counted) return "";
  let s = "";
  const many = Math.min(16, d.n), big = clamp(80 / d.r, 1.25, 2.7);
  for (let i = 0; i < many; i++) { const q = (t - 0.05 - i * 0.055) / 0.4; if (q <= 0) continue; const [w, a, turn] = spot(i, many, garnish.seed + 40), e = cl(q); s += put(w * Math.cos(a) * mix(1.9, 1, e) + 26 * (1 - e), Math.max(w * Math.sin(a) * mix(1.6, 1, e), -300 - 40 * e), turn + 200 * (1 - e), mix(big, 1, ease(e)), piece(garnish, garnish.seed + i + 60, Math.min(60, d.r), 1)); }
  return s;
}
const same = look.served_in === look.cooked_in && !look.photo;
const resting = keep("dish", () => vessel(look.served_in) + (look.photo ? "" : put(0, 0, 0, plated(1), food(1000))));
function set_out(t) {
  if (t < A || t > B + 0.4) return "";
  return things.map((g, i) => {
    const q = (t - A - 0.06 - 0.3125 * i) / 0.32, [x, y, k] = places[i], hit = Math.sin(cl(q - 1) * Math.PI), go = ease((t - B + 0.1 - 0.03 * i) / 0.4);
    return q <= 0 || go >= 1 ? "" : put(x + (x < 540 ? -760 : 760) * (go + 1 - out(q)), y, (x < 540 ? -150 : 150) * (1 - out(q)), k * (1 + 0.06 * hit), mise(g, 1));
  }).join("");
}
function panned(t) {
  const q = (t - B + 0.2) / 0.45;
  return q <= 0 || t > C + 0.6 || same && t >= C ? null : { x: 540 - (t > C ? 1500 * ease((t - C) / 0.6) : 0), y: LOW + (q < 1 ? 1300 * (1 - ease(q)) : 0), k: q < 1 ? 1 : 1 - 0.025 * Math.sin(Math.min(1, (q - 1) * 2.4) * Math.PI) };
}
const crumbs = [[850, 1790], [872, 1806], [905, 1784], [888, 1828], [930, 1812]].map(([x, y], i) => ball(x + 3, y + 4, 6 + i % 3, dark(look.table, 0.5)) + ball(x, y, 6 + i % 3, look.china)).join("");
function base(t) {
  const p = panned(t);
  return crumbs + (p ? put(p.x, p.y, 0, p.k, vessel(look.cooked_in) + food(t)) : "");
}
function busy(t) {
  const p = panned(t);
  return p && t < C ? put(p.x, p.y, 0, p.k, action(t)) : "";
}
function herbs(t) {
  const p = t < A + 0.4 && served(t);
  return p ? put(p.x, p.y, p.turn, p.k, falling(t)) : "";
}
const waves = [[0.35, HIGH], [B + 0.25, LOW], ...Array.from({ length: 9 }, (_, i) => [C + 0.45 + 1.05 * i, HIGH])];
function ripple(t) {
  let s = "";
  for (const [from, y] of waves) {
    const q = (t - from) / 1.25;
    if (q <= 0 || q >= 1) continue;
    for (let i = 0; i < 144; i++) { const cx = i % 9 * 120 + 60, cy = Math.floor(i / 9) * 120 + 60, far = Math.hypot(cx - 540, cy - y), lit = (1 - Math.abs(far - 380 - 900 * q) / 170) * (1 - q) * 0.2; if (lit > 0.01) s += `<path d="M${cx - 58} ${cy - 58}h116v116h-116Z" fill="${look.words}" opacity="${lit.toFixed(2)}"/>`; }
  }
  return s;
}
function dial(t) {
  const s = clock(t);
  return s && put(540, LOW, 0, 1, s);
}
function hands(t) {
  let s = "";
  for (const g of things) {
    const a = t - g.t + 0.45, b = t - g.t - 0.95;
    if (a <= 0 || b > 0.4) continue;
    const e = out(a / 0.4), away = ease(b / 0.4), side = Math.cos(g.a) >= 0 ? 1 : -1, x = 540 + 432 * Math.cos(g.a) + side * 700 * (1 - e + away), y = LOW + 432 * Math.sin(g.a) - 90 * (1 - e);
    s += put(x, y, side * -16 * cl((t - g.t) / 0.3), 0.74, mise(g, 1 - cl((t - g.t) / 0.62)));
  }
  const used = tools(t);
  return s + (used && put(540, LOW, 0, 1, used));
}
const sun = t => [[-140, 250], [170, 90], [420, 330]].map(([x, w]) => { const a = x + 14 * t; return shape(`M${f(a + 520)} -10h${w}L${f(a + w - 300)} 1930h${-w}Z`, "#ffffff", `opacity="0.045"`); }).join("");
function vapour(t) {
  const p = served(t), glow = during("bake", t);
  return sun(t) + (glow > 0 ? `<rect x="0" y="0" width="1080" height="1920" fill="#ff5a00" opacity="${(0.16 * glow).toFixed(3)}"/>` : "") + (p && [0, 1, 2, 3].some(hot) ? put(p.x, p.y, 0, p.k, steam(t, t < A ? 1 : t > C ? cl((t - C) / 0.8) : 0)) : "") + put(540, LOW, 0, 1, steam(t, 0.85 * Math.max(during("boil", t), 0.7 * during("fry", t), glow, during("cover", t))));
}

const tiles = Array.from({ length: 9 * 16 }, (_, i) => { const x = i % 9 * 120, y = Math.floor(i / 9) * 120, c = tone(look.table, random(i * 3 + 1) > 0.5 ? "#ffffff" : "#000000", 0.1 * random(i + 5)); return `<rect x="${x + 2}" y="${y + 2}" width="116" height="116" rx="5" fill="${c}"/><path d="M${x + 8} ${y + 112}V${y + 8}H${x + 112}" fill="none" stroke="#ffffff" stroke-width="3" opacity="0.09"/>`; }).join("");
const say = (text, top, high, from, to, more, css) => `<h1 class="say" fit="3" ${from ? `split="words" stagger="0.06s" at="${from.toFixed(2)}s"` : ""} ${to ? `until="${to.toFixed(2)}s"` : ""} ${more || ""} style="top: ${top}px; height: ${high}px; ${from ? "animation: rise 0.35s both;" : ""} ${css || ""}">${text}</h1>`;
emit(`<style>film { background: ${look.table}; color: ${look.words}; font-family: "Bricolage Grotesque" } .all { position: absolute; left: 0px; top: 0px; width: 1080px; height: 1920px } .say { position: absolute; left: 72px; width: 936px; margin: 0px; font-weight: 800; letter-spacing: -0.04em; line-height: 0.94 } .bit { position: absolute; margin: 0px; font-weight: 700; line-height: 1; letter-spacing: -0.02em } @keyframes shake { 0% { transform: translate(0px, 0px) rotate(0deg) } 25% { transform: translate(9px, -4px) rotate(0.5deg) } 60% { transform: translate(-8px, 4px) rotate(-0.5deg) } 100% { transform: translate(0px, 0px) rotate(0deg) } } .gold { color: ${look.accent} }</style>`);
let words = say(look.dish, 120, 440, 0, A + 0.1);
words += `<p class="bit gold" until="${(A + 0.1).toFixed(2)}s" style="left: 76px; top: 590px; font-size: 72px">${[total ? `${total} ${look.unit}` : "", look.serves].filter(Boolean).join(", ")}</p>`;
words += say(look.need, 84, 120, A + 0.12, B - 0.1);
things.forEach((g, i) => {
  const [x, y, k] = places[i], t = A + 0.32 + 0.3125 * i, wide = 470, low = y + 178 * k + 9, left = clamp(x - wide / 2, 24, 1056 - wide);
  words += `<p class="bit gold" fit="1" at="${t.toFixed(2)}s" until="${(B - 0.15).toFixed(2)}s" style="left: ${f(left)}px; top: ${f(low)}px; width: ${wide}px; height: 60px; text-align: center; animation: pop 0.35s both">${g.amount || "&#160;"}</p><p class="bit" fit="2" at="${(t + 0.06).toFixed(2)}s" until="${(B - 0.15).toFixed(2)}s" style="left: ${f(left)}px; top: ${f(low + (g.amount ? 56 : 0))}px; width: ${wide}px; height: 56px; text-align: center; animation: pop 0.35s both">${g.name}</p>`;
});
said.forEach((w, i) => {
  words += `<p class="bit gold" at="${(at[i] + 0.05).toFixed(2)}s" until="${at[i + 1].toFixed(2)}s" style="left: 68px; top: 96px; font-size: 230px; font-weight: 800; letter-spacing: -0.06em; animation: slam 0.3s both">${i + 1}</p>`;
  if (minutes[i]) words += `<p class="bit" at="${(at[i] + 0.25).toFixed(2)}s" until="${at[i + 1].toFixed(2)}s" ${minutes[i] > 2 ? `count-from="0" count-duration="${(at[i + 1] - at[i] - 0.9).toFixed(2)}s"` : ""} style="left: 480px; width: 528px; top: 186px; text-align: right; font-size: 104px; font-weight: 800; animation: fade 0.2s both">${minutes[i]} ${look.unit}</p>`;
  words += say(w, 340, 290, at[i] + 0.12, at[i + 1]);
});
words += say(look.close, 120, 330, C + 0.35, 0) + `<p class="bit gold" fit="1" at="${(C + 1).toFixed(2)}s" style="left: 74px; top: 490px; width: 932px; height: 110px; font-weight: 800; animation: rise 0.4s both">${look.name}</p>`;

const carried = (id, from, to) => {
  const n = Math.round((to - from) * 30), rows = Array.from({ length: n + 1 }, (_, i) => { const p = served(from + (to - from) * i / n) || { x: 540, y: HIGH, k: 0, turn: 0 }; return `translate(${f(p.x - 540)}px, ${f(p.y - HIGH)}px) rotate(${f(p.turn)}deg) scale(${p.k.toFixed(3)})`; });
  const size = look.served_in === "plate" ? 780 : 752, move = `animation: ${id} ${(to - from).toFixed(2)}s linear both`, when = from ? `at="${from.toFixed(2)}s"` : `until="${to.toFixed(2)}s"`;
  return `<style>@keyframes ${id} { ${from ? "0% { transform: scale(0) } " : ""}${rows.map((r, i) => r === rows[i - 1] && r === rows[i + 1] ? "" : `${i || !from ? (i / n * 100).toFixed(3) : 0.01}% { transform: ${r} }`).join(" ")} }</style><svg ${when} viewBox="-900 -900 1800 1800" style="position: absolute; left: -360px; top: ${HIGH - 900}px; width: 1800px; height: 1800px; ${move}">${resting}</svg>` + (look.photo ? `<img ${when} src="${look.photo}" style="position: absolute; left: ${540 - size / 2}px; top: ${HIGH - size / 2}px; width: ${size}px; height: ${size}px; object-fit: cover; border-radius: 50%; ${move}"/>` : "");
};
const shaken = hows.map((h, i) => h === "fry" ? `shake 0.42s ${(at[i] + 1).toFixed(2)}s ${Math.max(1, Math.floor((at[i + 1] - at[i] - 1.2) / 0.42))} linear` : "").filter(Boolean).join(", ");
const heard = [`<sound make="heavy iron pan on a wooden table, close" at="${(B + 0.2).toFixed(2)}s" volume="0.5"/>`, `<sound make="soft whoosh" at="${(A - 0.02).toFixed(2)}s" volume="0.5"/>`, `<sound make="soft whoosh" at="${(C + 0.05).toFixed(2)}s" volume="0.4"/>`, `<sound name="ding" start="${(C + 0.4).toFixed(2)}s" volume="0.7"/>`];
things.forEach((g, i) => { heard.push(`<sound name="pop" start="${(A + 0.38 + 0.3125 * i).toFixed(2)}s" volume="0.22"/>`, `<sound name="pop" start="${(g.t + 0.35).toFixed(2)}s" volume="0.38"/>`); });
hows.forEach((h, i) => { const long = (at[i + 1] - at[i] - 0.9).toFixed(1), from = (at[i] + 0.8).toFixed(2), make = { fry: `rain on steel, ${long} s`, boil: `bubbles in water, ${long} s`, stir: "soft whoosh", bake: `quiet fire, ${long} s`, cover: "glass lid on a pan, light, close" }[h]; if (make) heard.push(`<sound make="${make}" at="${h === "cover" ? (at[i] + 1.48).toFixed(2) : from}s" volume="${h === "cover" ? 0.4 : 0.3}"/>`); });
emit(`<audio src="funshine-cut.mp3" volume="0.4" fade-out="1.6s"/><scene id="recipe" duration="${whole.toFixed(2)}s"><svg class="all" viewBox="0 0 1080 1920">${tiles}<draw js="ripple"/>${cloth()}<draw js="dial"/><draw js="set_out"/></svg><svg class="all" viewBox="0 0 1080 1920" ${shaken ? `style="animation: ${shaken}"` : ""}><draw js="base"/><draw js="busy"/></svg>${carried("open", 0, A + 0.4)}${carried("close", C, whole)}<svg class="all" viewBox="0 0 1080 1920"><draw js="herbs"/><draw js="hands"/><draw js="vapour"/></svg>${words}${heard.join("")}</scene>`);
