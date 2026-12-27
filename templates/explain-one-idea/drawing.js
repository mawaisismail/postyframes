const least = [2.8, 2.9, 2.5, 3.5, 3.9, 3.8];

const WIDE = 620, POUND = 580, STEP = WIDE + POUND, HIGH = 330, DOOR = 760, LOW = 850, DEEP = 130, QUAY = 50;
const count = clamp(Math.round(look.locks), 2, 6);
const cl = p => clamp(p, 0, 1), ease = p => { p = cl(p); return p * p * (3 - 2 * p); }, out = p => 1 - Math.pow(1 - cl(p), 3), fall = p => cl(p) * cl(p);
const f = n => n.toFixed(1);
const tone = (a, b, p) => { const A = [1, 3, 5].map(i => parseInt(a.slice(i, i + 2), 16)), B = [1, 3, 5].map(i => parseInt(b.slice(i, i + 2), 16)); return "#" + A.map((v, i) => Math.round(v + (B[i] - v) * p).toString(16).padStart(2, "0")).join(""); };
const deepWater = tone(look.water, look.earth, 0.28), foam = tone(look.water, "#ffffff", 0.72), wall = tone(look.brick, look.earth, 0.42), joint = tone(look.brick, look.earth, 0.62), hill = tone(look.sky, look.brick, 0.28), soil = tone(look.earth, look.brick, 0.14), wood = tone(look.earth, look.cabin, 0.24), plank = tone(look.earth, look.cabin, 0.42);
const door = i => DOOR + i * STEP, low = i => LOW - i * HIGH;
const box = (x, y, w, h, c, more) => `<rect x="${f(x)}" y="${f(y)}" width="${f(Math.max(0, w))}" height="${f(Math.max(0, h))}" fill="${c}" ${more || ""}/>`;

function climb(t, at) {
  const slot = (at[5] - at[4] - 0.7) / (count - 1), locks = [];
  let x = 505, level = 0;
  if (t < at[1]) x = 556 - (t < 0.45 ? 190 * (1 - t / 0.45) * (1 - t / 0.45 * 0.4) : 34 * Math.abs(Math.sin((t - 0.45) * 2.6)) * Math.exp(-(t - 0.45) * 0.35));
  else if (t < at[2]) x = mix(556 - 34 * Math.abs(Math.sin((at[1] - 0.45) * 2.6)) * Math.exp(-(at[1] - 0.45) * 0.35), 330, ease((t - at[1]) / 1.4));
  else x = mix(330, door(0) + WIDE / 2 - 6, ease((t - at[2] - 0.3) / 1.5));
  for (let i = 0; i < count; i++) {
    const a = i ? at[4] + 0.35 + (i - 1) * slot : at[2], fast = i ? slot : 0;
    const shut = i ? a + 0.42 * fast : at[2] + 1.8, from = i ? a + 0.44 * fast : at[3] + 0.75, till = i ? a + 0.92 * fast : at[4] - 0.25, open = i ? a + 0.9 * fast : at[4] - 0.1;
    const lift = i ? ease((t - from) / (till - from)) : cl((t - from) / (till - from)) * 0.5 + 0.5 * ease((t - from) / (till - from));
    const last = i === count - 1, next = last ? at[5] - 0.4 : at[4] + 0.35 + i * slot;
    if (i) x = mix(x, door(i) + WIDE / 2 - 6, ease((t - a + (i > 1 ? 0.1 * slot : 0.2)) / (0.52 * fast)));
    if (last) x = mix(x, door(i) + WIDE + 250, ease((t - open - 0.1) / 1.3));
    level += lift;
    locks.push({ lift, lower: ease((t - (i ? a - 0.2 * fast : a)) / (i ? 0.2 * fast : 0.4)) * (1 - ease((t - shut) / (i ? 0.1 * fast : 0.4))), upper: ease((t - open) / (i ? 0.12 * fast : 0.4)), rush: t > from && t < till ? Math.min(1, (t - from) * 5, (till - t) * 5) : 0 });
  }
  return { x, level, locks };
}

function view(t, at) {
  const p = ease((t - at[4] - 0.1) / Math.min(2.4, (at[5] - at[4]) * 0.6)), total = door(count - 1) + WIDE + 500;
  const s = Math.exp(mix(0, Math.log(1920 / total), p));
  return { p, s, y: mix(LOW, 905, p) };
}

function surface(a, b, y, t, k) {
  let d = "";
  for (let x = a; x < b; x += 40) d += `L${f(x)} ${f(y + (5 * Math.sin(x * 0.013 + t * 2.3) + 3 * Math.sin(x * 0.034 - t * 3.2)) * k)}`;
  return d + `L${f(b)} ${f(y + (5 * Math.sin(b * 0.013 + t * 2.3) + 3 * Math.sin(b * 0.034 - t * 3.2)) * k)}`;
}
function water(a, b, y, bed, t, front) {
  if (bed - y < 3) return "";
  const line = surface(a, b, y + (front ? 12 : 0), t + (front ? 1.4 : 0), front ? 1.3 : 1);
  return front ? `<path d="M${f(a)} ${f(bed)}${line}L${f(b)} ${f(bed)}Z" fill="${look.water}" opacity="0.8"/>` : `<path d="M${f(a)} ${f(bed)}${line}L${f(b)} ${f(bed)}Z" fill="${deepWater}"/><path d="M${line.slice(1)}" fill="none" stroke="${foam}" stroke-width="9"/>`;
}

function bricks(a, b, top, bed, from, t) {
  const rows = Math.round((bed - top) / 48), high = (bed - top) / rows, each = 104;
  if (t > from + 1.3) {
    let lines = "";
    for (let r = 0; r < rows; r++) {
      const y = bed - r * high;
      lines += `M${f(a)} ${f(y)}H${f(b)}`;
      for (let x = a + (r % 2 ? each / 2 : each); x < b - 6; x += each) lines += `M${f(x)} ${f(y)}V${f(y - high)}`;
    }
    return box(a, top, b - a, bed - top, wall) + `<path d="${lines}" stroke="${joint}" stroke-width="5" fill="none"/>` + box(a - 14, top - 22, b - a + 28, 26, look.brick, `rx="6"`);
  }
  let s = "";
  for (let r = 0; r < rows; r++) for (let x = a - (r % 2 ? each / 2 : 0), i = 0; x < b; x += each, i++) {
    const p = (t - from - r * 0.075 - i * 0.03) / 0.24;
    if (p <= 0) continue;
    const l = Math.max(a, x), w = Math.min(b, x + each) - l;
    s += box(l + 2, bed - (r + 1) * high + 2 - 90 * (1 - fall(p)), w - 4, high - 4, p < 1 ? look.brick : wall);
  }
  const cap = ease((t - from - 1.0) / 0.28);
  return s + (cap ? box(a - 14, top - 22, (b - a + 28) * cap, 26, look.brick, `rx="6"`) : "");
}

function gate(x, top, bed, open, missing) {
  if (missing >= 1) return "";
  const w = mix(34, 176, open), y = (bed - top) * missing;
  let s = box(x - 17, top, w, bed - top, wood, `rx="6"`);
  for (let k = 1; k < 4; k++) s += box(x - 17 + w * k / 4 - 2, top + 10, 4, bed - top - 20, look.earth, `opacity="${f(open * 0.9)}"`);
  for (const q of [0.14, 0.5, 0.86]) s += box(x - 17, top + (bed - top) * q - 12, w, 24, plank);
  return `<g transform="translate(0 ${f(y)})" ${missing > 0 ? `clip-path="url(#floor${Math.round(x)}_${Math.round(y)})"` : ""}>${missing > 0 ? `<clipPath id="floor${Math.round(x)}_${Math.round(y)}"><rect x="${f(x - 60)}" y="${f(top - 40)}" width="330" height="${f(bed - top - y + 40)}"/></clipPath>` : ""}${s}${box(x - 34, top - 26, mix(150, 230, open), 26, look.cabin, `rx="8"`)}</g>`;
}

function boat(x, y, t, paint, tilt) {
  let smoke = "";
  for (let k = 0; k < 4; k++) { const p = (t * 0.55 + k / 4) % 1; smoke += `<circle cx="${f(62 - 90 * p)}" cy="${f(-150 - 74 * p)}" r="${f(9 + 17 * p)}" fill="${look.cabin}" opacity="${f(0.85 * (1 - p))}"/>`; }
  const dots = [-92, -28, 36].map(c => `<circle cx="${c}" cy="-70" r="17" fill="${look.earth}"/><circle cx="${c - 4}" cy="-74" r="8" fill="${look.water}"/>`).join("");
  return `<g transform="translate(${f(x)} ${f(y + 3 * Math.sin(t * 2.3))}) rotate(${f(tilt)})">${smoke}`
    + `<rect x="52" y="-142" width="20" height="46" fill="${look.earth}"/><rect x="47" y="-146" width="30" height="11" rx="4" fill="${look.cabin}"/>`
    + `<path d="M-168 -34V-96Q-168 -112 -152 -112Q-136 -112 -136 -96V-34Z" fill="${look.earth}"/><circle cx="-152" cy="-130" r="19" fill="${tone(look.cabin, look.brick, 0.3)}"/><path d="M-176 -134H-126V-141H-134Q-136 -160 -152 -160Q-168 -160 -170 -141H-176Z" fill="${look.earth}"/>`
    + `<path d="M-206 -62L-150 -80" stroke="${look.cabin}" stroke-width="9" stroke-linecap="round"/>`
    + `<rect x="-124" y="-104" width="214" height="76" fill="${look.cabin}"/><rect x="-132" y="-114" width="230" height="16" rx="7" fill="${paint}"/>${dots}<rect x="62" y="-90" width="22" height="58" rx="4" fill="${paint}"/>`
    + `<path d="M-108 -114H-68L-73 -132H-103Z" fill="${look.brick}"/><circle cx="-98" cy="-139" r="10" fill="${look.water}"/><circle cx="-80" cy="-141" r="11" fill="${look.sky}"/>`
    + `<path d="M-206 -38L-192 32H146Q188 14 206 -56Q176 -34 140 -34Z" fill="${paint}"/><path d="M-204 -26L-201 -12H190L197 -26Q170 -20 140 -20Z" fill="${look.cabin}"/></g>`;
}

function duck(x, y, t, k) {
  const nod = 7 * Math.sin(t * 5) * (Math.sin(t * 1.7) > 0 ? 1 : 0);
  return `<g transform="translate(${f(x)} ${f(y + 3 * Math.sin(t * 2.6))}) scale(${k} ${Math.abs(k)})"><path d="M-52 -34Q-40 -18 -14 -24Q22 -32 40 -8Q44 16 10 20H-26Q-54 16 -52 -34Z" fill="${look.cabin}"/><path d="M-30 -8Q-8 -18 14 -4Q0 12 -20 6Z" fill="${tone(look.cabin, look.earth, 0.22)}"/><g transform="rotate(${f(nod)} 28 -20)"><path d="M14 -10V-46H42V-6Z" fill="${look.cabin}"/><circle cx="30" cy="-50" r="21" fill="${look.earth}"/><path d="M46 -56L74 -46L46 -38Z" fill="${look.brick}"/><circle cx="37" cy="-55" r="4" fill="${look.cabin}"/></g></g>`;
}

function pipe(i, p, open, rush, t) {
  if (p <= 0) return "";
  const x = door(i) + WIDE, y = low(i) - HIGH + DEEP, d = `M${x + 190} ${y - 6}V${y + 170}Q${x + 190} ${y + 230} ${x + 130} ${y + 230}H${x - 8}`, long = 520, dash = long * ease(p);
  let s = `<path d="${d}" fill="none" stroke="${look.brick}" stroke-width="86" stroke-dasharray="${f(dash)} 2000"/><path d="${d}" fill="none" stroke="${look.earth}" stroke-width="58" stroke-dasharray="${f(dash)} 2000"/>`;
  if (open > 0) s += `<path d="${d}" fill="none" stroke="${look.water}" stroke-width="58" stroke-dasharray="${f(long * cl(open))} 2000"/>`;
  if (rush > 0) s += `<path d="${d}" fill="none" stroke="${foam}" stroke-width="10" stroke-dasharray="46 60" stroke-dashoffset="${f(-t * 620)}" stroke-linecap="round" opacity="${f(rush)}"/>`;
  const wheel = out((p - 0.7) / 0.3), turn = 300 * ease(open * 1.2);
  if (wheel > 0) s += `<g transform="translate(${x + 190} ${y + 92}) rotate(${f(turn)}) scale(${f(wheel)})"><circle r="50" fill="none" stroke="${look.cabin}" stroke-width="15"/><path d="M-46 0H46M0 -46V46" stroke="${look.cabin}" stroke-width="13"/><circle r="15" fill="${look.sky}"/></g>`;
  return s;
}

function drawing(t, at) {
  const c = climb(t, at), v = view(t, at), far = v.s < 0.999, shown = far ? count : 1, end = door(count - 1) + WIDE + 2600;
  const dig = ease((t - at[1] - 0.15) / 0.75), plug = 1 - ease((t - at[1] - 2.0) / 0.2), built = at[1] + 0.6;
  const second = t > at[5] ? { x: mix(-300, door(0) + WIDE / 2 - 6, ease((t - at[5] - 0.2) / 1.5)), lift: ease((t - at[5] - 2) / 1.6), lower: ease((t - at[5]) / 0.4) * (1 - ease((t - at[5] - 1.6) / 0.35)) } : null;
  const lift = i => i ? c.locks[i].lift : second ? second.lift : c.locks[0].lift * (1 - ease((t - at[4] - 1.9) / 1.4));
  let s = "";
  const top = LOW - HIGH - QUAY;
  let slope = `M-900 1400V${LOW - 120}Q-200 ${LOW - 330} 500 ${LOW - 300}`;
  for (let i = 0; i <= count; i++) slope += `Q${door(i) + 250} ${low(i) - 620} ${door(i) + 760} ${low(i) - 560}`;
  const sun = out((t - at[5] - 0.1) / 1.1);
  if (sun > 0) s += `<circle cx="${f(1500 / v.s)}" cy="${f(LOW + mix(-100, -430, sun) / v.s)}" r="${f(195 / v.s)}" fill="${tone(look.sky, look.cabin, 0.6)}"/>`;
  s += `<path d="${slope}L${end} ${low(count) - 600}V1400Z" fill="${hill}"/>`;
  let ground = `M-900 5200V${LOW + DEEP}H${DOOR}`, hole = mix(top, LOW + DEEP, dig);
  const chips = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10];
  chips.forEach(k => { ground += `L${f(DOOR + WIDE * k / 10)} ${f(hole + (k % 2 ? 46 : -10) * Math.sin(dig * Math.PI))}`; });
  ground += `V${f(mix(LOW - HIGH + DEEP, top, plug))}H${f(DOOR + WIDE + 44 * plug)}V${LOW - HIGH + DEEP}`;
  for (let i = 1; i < count; i++) ground += `H${door(i)}V${low(i) + DEEP}H${door(i) + WIDE}V${low(i) - HIGH + DEEP}`;
  ground += `H${end}V5200Z`;
  if (dig < 0.02) s += `<path d="M${DOOR - 12} ${top + 34}Q${DOOR - 12} ${top - 20} ${DOOR + 40} ${top - 20}H${DOOR + WIDE + 44}V${top + 20}Z" fill="${look.brick}"/>`;
  for (let i = 0; i < shown; i++) s += t > built || i ? bricks(door(i) - 30, door(i) + WIDE + 24, low(i) - HIGH - QUAY, low(i) + DEEP, i ? -9 : built, t) : "";
  const pounds = [[-900, door(0), LOW, LOW + DEEP]];
  for (let i = 0; i < shown; i++) {
    const y = low(i) - HIGH * lift(i), flood = i ? 1 : ease((t - at[1] - 1.1) / 0.6);
    pounds.push([door(i) + WIDE + (i ? 0 : 44 * plug), i === count - 1 ? end : door(i + 1), low(i) - HIGH, low(i) - HIGH + DEEP]);
    if (flood > 0) pounds.push([door(i), door(i) + WIDE, mix(low(i) + DEEP, y, flood), low(i) + DEEP]);
  }
  pounds.forEach(p => { s += water(...p, t, false); });
  const settle = i => i ? 0 : 1;
  for (let i = 0; i < shown; i++) {
    const first = settle(i), a = first ? 1 - fall((t - at[1] - 1.35) / 0.4) : 0, b = first ? 1 - fall((t - at[1] - 1.75) / 0.4) : 0, lower = first && second ? second.lower : c.locks[i].lower, upper = c.locks[i].upper * (first ? 1 - ease((t - at[4] - 1.4) / 0.4) : 1);
    s += gate(door(i), low(i) - HIGH - QUAY + 8, low(i) + DEEP, lower, a) + gate(door(i) + WIDE, low(i) - HIGH - QUAY + 8, low(i) - HIGH + DEEP, upper, b);
  }
  const knock = t < 0.45 ? 0 : 5 * Math.exp(-(t - 0.45) * 3) * Math.cos((t - 0.45) * 13);
  s += boat(c.x, LOW - c.level * HIGH, t, look.boat, knock);
  const hop = ease((c.x - 1400) / 230), perch = LOW - c.level * HIGH - 138;
  s += duck(mix(1690, c.x + 4, hop), mix(LOW - HIGH, perch, hop) - 190 * Math.sin(hop * Math.PI), t, (hop > 0.4 ? 1 : -1) * mix(1, 0.8, hop));
  if (second) s += boat(second.x, LOW - second.lift * HIGH, t + 2, look.water2, 0);
  pounds.forEach(p => { s += water(...p, t, true); });
  s += `<path d="${ground}" fill="${look.earth}"/>`;
  for (let k = 0; k < 26 * (far ? count : 1); k++) {
    const x = -200 + random(k + 40) * (far ? end : 2300), i = clamp(Math.floor((x - DOOR) / STEP), -1, count - 1), inside = i >= 0 && x < door(i) + WIDE + 60, bed = inside ? low(i) + DEEP : i < 0 ? LOW + DEEP : low(i) - HIGH + DEEP;
    s += `<ellipse cx="${f(x)}" cy="${f(bed + 60 + random(k + 90) * 420)}" rx="${f(16 + 26 * random(k + 7))}" ry="${f(9 + 8 * random(k + 3))}" fill="${soil}"/>`;
  }
  if (dig > 0 && dig < 1) for (let k = 0; k < 16; k++) { const q = t - at[1] - 0.15 - random(k) * 0.35, x = DOOR + WIDE * (0.1 + 0.8 * random(k + 20)); if (q > 0) s += `<rect x="-20" y="-16" width="${f(26 + 30 * random(k + 4))}" height="32" rx="8" fill="${look.earth}" transform="translate(${f(x + (random(k + 60) - 0.5) * 620 * q)} ${f(top + 20 - 760 * q + 1500 * q * q)}) rotate(${f(400 * q)})"/>`; }
  for (let i = 0; i < shown; i++) {
    const p = i ? 1 : (t - at[3] + 0.05) / 0.6, open = i ? (c.locks[i].lift > 0 ? 1 : 0) : (t - at[3] - 0.5) / 0.35, l = c.locks[i], y = low(i) - HIGH + DEEP + 230;
    s += pipe(i, p, open, i ? l.rush : l.rush, t);
    if (l.rush > 0) for (let k = 0; k < 14; k++) { const q = (t * 1.7 + k / 14) % 1; s += `<circle cx="${f(door(i) + WIDE - 20 - 460 * q)}" cy="${f(y + (random(k) - 0.5) * 50 - 120 * q * q * random(k + 9))}" r="${f(7 + 13 * random(k + 5))}" fill="${foam}" opacity="${f(l.rush * (1 - q) * 0.9)}"/>`; }
  }
  if (t > at[3] + 0.5 && !far) {
    const y = LOW - HIGH * c.locks[0].lift, x = DOOR - 76, a = cl((t - at[3] - 0.5) / 0.2);
    s += `<g opacity="${f(a)}"><path d="M${x - 26} ${LOW}H${x + 26}M${x} ${LOW}V${f(y)}M${x - 26} ${f(y)}H${x + 26}" stroke="${look.words}" stroke-width="12" stroke-linecap="round" fill="none"/></g>`;
  }
  return `<g transform="translate(0 ${f(v.y)}) scale(${v.s.toFixed(4)}) translate(0 ${-LOW})">${s}</g>`;
}

const metres = (t, at) => climb(t, at).level * look.rise;

const noises = at => [
  [0.4, "wood hits stone, soft", 0.45],
  [at[1] + 0.15, "gravel slides", 0.4], [at[1] + 0.95, "brick hits brick", 0.35], [at[1] + 1.2, "brick hits brick", 0.35], [at[1] + 1.45, "brick hits brick", 0.35],
  [at[1] + 1.75, "heavy wooden door hits stone", 0.45], [at[1] + 2.15, "heavy wooden door hits stone", 0.4],
  [at[2] + 2.15, "heavy wooden door hits stone", 0.45],
  [at[3] + 0.6, "stream, close, 2.5 s", 0.5],
  [at[5] + 2, "stream, far, 1.6 s", 0.4]
];
