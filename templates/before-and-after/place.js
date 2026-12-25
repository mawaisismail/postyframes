const TOP = 480, FLOOR = 1470;
const cl = p => clamp(p, 0, 1), ease = p => { p = cl(p); return p * p * (3 - 2 * p); }, out = p => 1 - Math.pow(1 - cl(p), 3);
const spring = q => q <= 0 ? 0 : 1 - Math.exp(-4.6 * q) * Math.cos(8.5 * q);
const f = n => n.toFixed(1);
const tone = (a, b, p) => { const A = [1, 3, 5].map(i => parseInt(a.slice(i, i + 2), 16)), B = [1, 3, 5].map(i => parseInt(b.slice(i, i + 2), 16)); return "#" + A.map((v, i) => Math.round(v + (B[i] - v) * p).toString(16).padStart(2, "0")).join(""); };
const rect = (x, y, w, h, c, r, more) => `<rect x="${f(x)}" y="${f(y)}" width="${f(w)}" height="${f(h)}" fill="${c}" ${r ? `rx="${r}"` : ""} ${more || ""}/>`;
const ball = (x, y, r, c, more) => `<circle cx="${f(x)}" cy="${f(y)}" r="${f(Math.max(0, r))}" fill="${c}" ${more || ""}/>`;
const line = (d, c, w, more) => `<path d="${d}" fill="none" stroke="${c}" stroke-width="${w}" stroke-linecap="round" stroke-linejoin="round" ${more || ""}/>`;
const shape = (d, c, more) => `<path d="${d}" fill="${c}" ${more || ""}/>`;
const grow = (x, y, p, inside, turn) => p <= 0.001 ? "" : `<g transform="translate(${f(x)} ${f(y)}) rotate(${f(turn || 0)}) scale(${p.toFixed(3)})">${inside}</g>`;
const ink = look.words, windows = [120, 640];
const bay = c => line(`M96 ${FLOOR + 34}L20 1920M984 ${FLOOR + 34}L1060 1920`, c, 22) + line(`M96 ${FLOOR + 34}H984`, c, 14);

function before(t) {
  const wall = look.old_wall, dark = tone(wall, ink, 0.28), pale = tone(wall, "#ffffff", 0.35), street = tone(look.old_ground, ink, 0.1), car = look.old_car, shade = tone(car, ink, 0.3);
  let s = rect(0, TOP, 1080, FLOOR - TOP, wall);
  s += shape(`M0 ${TOP}H1080V560Q1010 640 960 580Q900 540 860 610Q800 700 720 590Q600 520 520 600Q440 680 400 570Q300 530 210 610Q120 690 80 600Q30 560 0 640Z`, tone(wall, ink, 0.1));
  for (const [x, y, k] of [[470, 1010, 1], [900, 1130, 0.8]]) {
    s += `<g transform="translate(${x} ${y}) scale(${k})">${shape("M-90 -70L-20 -92L60 -64L104 -10L76 66L6 88L-70 60L-108 0Z", look.old_brick)}${line("M-86 -26H88M-104 20H96M-60 62H70M-30 -88V-26M50 -64V-26M-60 -26V20M20 -26V20M-20 20V62M56 20V62", wall, 7)}</g>`;
  }
  s += line("M640 760L600 830L626 880L590 960M120 1190L170 1130L160 1070", dark, 7);
  windows.forEach((x, i) => {
    s += rect(x - 16, 640, 352, 390, dark) + rect(x, 656, 320, 358, tone(ink, wall, 0.18));
    for (const half of [0, 1]) s += `<g transform="translate(${x + 80 + 160 * half} 835) rotate(${i && half ? 5 + 1.3 * Math.sin(t * 3.1) : 0} 0 -179)">${rect(-78, -177, 156, 354, tone(look.old_ground, wall, 0.4))}${shape([0, 1, 2, 3, 4, 5, 6].filter(k => !(i === 0 && half === 1 && k === 3)).map(k => `M-60 ${-156 + k * 47}h120v30h-120Z`).join(""), dark)}</g>`;
    s += rect(x - 34, 1022, 388, 26, pale);
  });
  s += rect(0, FLOOR, 1080, 1920 - FLOOR, look.old_ground) + rect(0, FLOOR, 1080, 26, pale) + bay(tone(look.old_ground, "#ffffff", 0.6));
  s += line("M700 1920L740 1840L700 1790L760 1740M150 1660L230 1690L260 1760", street, 8) + `<ellipse cx="800" cy="1846" rx="190" ry="34" fill="${tone(look.old_ground, wall, 0.55)}"/>`;
  for (let k = 0; k < 3; k++) { const q = (t * 1.3 + k / 3) % 1; s += `<ellipse cx="${740 + 70 * k}" cy="${1840 + 6 * (k % 2)}" rx="${f(46 * q)}" ry="${f(10 * q)}" fill="none" stroke="${pale}" stroke-width="4" opacity="${f(1 - q)}"/>`; }
  s += `<ellipse cx="540" cy="1762" rx="430" ry="30" fill="${street}"/><g transform="translate(0 ${f(1.2 * Math.sin(t * 9))})">`
    + shape("M150 1600Q150 1520 226 1508L300 1500L372 1386Q386 1364 416 1364H690Q722 1364 740 1386L818 1500L894 1514Q936 1524 936 1580V1700H150Z", car)
    + shape("M334 1500L396 1404Q402 1394 416 1394H540V1500ZM566 1394H684Q700 1394 708 1404L776 1500H566Z", tone(ink, wall, 0.3)) + shape("M430 1394H480L420 1500H370Z", tone(ink, wall, 0.55))
    + line("M552 1394V1690M334 1512H820", shade, 8) + rect(590, 1540, 60, 14, shade, 7) + rect(150, 1626, 786, 26, shade) + shape("M150 1700V1652H220L250 1700ZM820 1652H936V1700H800Z", tone(car, look.old_brick, 0.45))
    + rect(888, 1540, 48, 40, pale, 8) + rect(150, 1548, 34, 46, look.old_brick, 6) + shape("M640 1420L706 1412L712 1462L646 1470Z", "#ffffff") + rect(654, 1428, 40, 8, look.old_brick) + `</g>`;
  s += [[320, 1700, 72], [772, 1716, 60]].map(([x, y, r]) => `<ellipse cx="${x}" cy="${y}" rx="72" ry="${r}" fill="${ink}"/>` + ball(x, y - 4, 32, pale) + ball(x, y - 4, 12, shade)).join("");
  s += shape("M30 1800Q20 1690 88 1662L76 1636H128L116 1662Q186 1690 176 1800Z", tone(ink, look.old_ground, 0.3)) + shape("M62 1780Q58 1710 92 1690", tone(ink, look.old_ground, 0.5));
  let rain = "";
  for (let k = 0; k < 44; k++) rain += `M${f(random(k) * 1160)} ${f(TOP + (random(k + 50) * 1500 + t * 1500) % 1500)}l-12 62`;
  return s + line(rain, pale, 5, `opacity="0.75"`);
}

function leafy(x, y, r, c, t, k) {
  let s = "";
  for (let i = 0; i < 9; i++) { const a = i * 0.698, w = i ? r * 0.55 : 0; s += ball(x + w * Math.cos(a) + 5 * Math.sin(t * 1.6 + i + k), y + w * 0.86 * Math.sin(a) + 3 * Math.cos(t * 1.9 + i), r * (0.52 + 0.1 * random(i + k)), tone(c, i % 3 ? "#ffffff" : ink, i % 3 ? 0.05 * (i % 4) : 0.16)); }
  return s;
}

function flower(h, c, kind, t, k) {
  const lean = 9 * Math.sin(t * 1.7 + k), top = `translate(${f(lean)} ${-h})`, leaf = look.leaf;
  let s = line(`M0 0Q${f(-lean)} ${-h / 2} ${f(lean)} ${-h}`, leaf, 11) + shape(`M0 ${-h * 0.25}Q-46 ${-h * 0.35} -56 ${-h * 0.62}Q-8 ${-h * 0.55} 0 ${-h * 0.25}ZM0 ${-h * 0.4}Q44 ${-h * 0.46} 52 ${-h * 0.74}Q8 ${-h * 0.7} 0 ${-h * 0.4}Z`, leaf);
  if (kind === 0) s += `<g transform="${top}">${[0, 1, 2, 3, 4, 5, 6].map(i => `<ellipse cx="0" cy="-34" rx="17" ry="32" fill="${c}" transform="rotate(${f(i * 51.4)})"/>`).join("")}${ball(0, 0, 20, look.sun)}</g>`;
  if (kind === 1) s += `<g transform="${top}">${shape("M-40 -52L-20 -26L0 -62L20 -26L40 -52Q52 24 0 26Q-52 24 -40 -52Z", c)}</g>`;
  if (kind === 2) s += `<g transform="${top}">${[0, 1, 2, 3, 4, 5].map(i => ball((i % 2 ? 13 : -13) * (1 - i / 9), 46 - i * 24, 17 - i * 1.6, c)).join("")}</g>`;
  return s;
}

function person(skin, hair, top, legs, t, k, cup) {
  const nod = 4 * Math.sin(t * 1.9 + k), sip = cup ? ease(Math.sin(t * 1.5 + k) * 2 - 0.6) : 0;
  return shape("M-52 0H52V52Q52 66 40 66H-40Q-52 66 -52 52Z", legs) + rect(-50, 40, 42, 122, legs, 14) + rect(8, 40, 42, 122, legs, 14) + shape("M-58 176Q-58 150 -30 150H-6V176ZM8 176V150H30Q58 150 58 176Z", ink)
    + shape("M-62 30V-92Q-62 -146 0 -146Q62 -146 62 -92V30Z", top) + rect(-14, -172, 28, 40, tone(skin, ink, 0.12), 10)
    + `<g transform="rotate(${f(nod)} 0 -150)">${cup ? shape("M-56 -206Q-62 -276 0 -278Q62 -276 56 -206Q74 -120 44 -118H-44Q-74 -120 -56 -206Z", hair) : ""}${ball(0, -210, 47, skin)}${shape("M-50 -212Q-54 -272 4 -270Q56 -268 50 -212Q30 -240 -4 -238Q-34 -236 -50 -212Z", hair)}${ball(-16, -206, 5, ink)}${ball(18, -206, 5, ink)}${line("M-12 -186Q2 -174 16 -186", ink, 5)}</g>`
    + (cup ? line(`M56 -92Q92 -40 ${f(mix(46, 40, sip))} ${f(mix(-46, -128, sip))}`, tone(top, ink, 0.14), 30) + `<g transform="translate(${f(mix(34, 26, sip))} ${f(mix(-62, -160, sip))}) rotate(${f(-22 * sip)})">${rect(-20, -24, 40, 44, "#ffffff", 8)}${line("M20 -12Q38 -8 20 8", "#ffffff", 7)}</g>`
      : line("M-54 -92Q-86 -30 -30 -22M54 -92Q86 -30 30 -22", tone(top, ink, 0.14), 28) + shape("M-52 -62L0 -50L52 -62V8L0 20L-52 8Z", look.sun) + line("M0 -50V20", ink, 5));
}

function after(t, since, late) {
  const wall = look.new_wall, leaf = look.leaf, deep = tone(leaf, ink, 0.35), wood = tone(look.wood, ink, 0.24), cream = "#fff6e6";
  let s = rect(0, TOP, 1080, FLOOR - TOP, wall) + shape(`M0 ${TOP}H620L1080 1180V${FLOOR}H760L0 700Z`, tone(wall, "#ffffff", 0.14));
  windows.forEach((x, i) => {
    const o = spring((since(x + 160) - 0.05) * 1.1), w = 96 * mix(0.4, 1, Math.min(1.04, o));
    s += rect(x - 16, 640, 352, 390, cream) + rect(x, 656, 320, 358, tone(look.sun, wall, 0.25)) + shape(`M${x + 20} 1014V850Q${x + 20} 820 ${x + 50} 820H${x + 90}V1014Z`, tone(look.sun, wall, 0.55)) + line(`M${x + 160} 656V1014M${x} 800H${x + 320}`, cream, 13);
    for (const side of [-1, 1]) { s += `<g>${rect(side < 0 ? x - w : x + 320, 650, w, 370, leaf, 4)}${shape([0, 1, 2, 3, 4, 5, 6, 7].map(k => `M${f((side < 0 ? x - w : x + 320) + w * 0.14)} ${672 + k * 42}h${f(w * 0.72)}v22h${f(-w * 0.72)}Z`).join(""), deep)}</g>`; }
    for (let k = 0; k < 7; k++) { const fx = x + 10 + k * 50, p = spring(since(fx + 20) - 0.12 - 0.05 * k); s += grow(fx, 1010, p, line("M0 0V-34", leaf, 10) + ball(0, -48, 25 - 4 * (k % 2), [look.bloom, cream, look.bloom2][(k + i) % 3]) + ball(0, -48, 8, look.sun) + shape("M0 0Q-34 -8 -34 -34Q-6 -28 0 0ZM0 0Q34 -8 34 -34Q6 -28 0 0Z", leaf)); }
    s += rect(x - 30, 1006, 380, 58, look.wood, 8) + rect(x - 30, 1040, 380, 24, wood, 8);
  });
  const leap = cl((late - 0.35) / 0.55), sat = ease(leap), swish = 26 * Math.sin(t * 2.6);
  if (leap > 0) s += `<g transform="translate(${f(mix(1190, 806, sat))} ${f(1010 - 210 * Math.sin(sat * Math.PI))}) rotate(${f(-26 * Math.sin(sat * Math.PI))})">` + line(`M34 -14Q86 10 70 70Q58 116 ${f(70 + swish)} 142`, ink, 24) + shape("M-62 0Q-74 -120 0 -132Q74 -120 62 0Z", ink) + ball(0, -152, 54, ink) + shape("M-53 -160L-54 -228L-12 -200ZM53 -160L54 -228L12 -200Z", ink)
    + [-22, 22].map(x => `<ellipse cx="${x}" cy="-156" rx="11" ry="${f(Math.sin(t * 1.9) > 0.96 ? 2 : 13)}" fill="${look.sun}"/>` + `<ellipse cx="${x}" cy="-156" rx="4" ry="${f(Math.sin(t * 1.9) > 0.96 ? 0.1 : 10)}" fill="${ink}"/>`).join("") + shape("M-8 -138H8L0 -129Z", look.bloom) + `</g>`;
  const string = u => { const k = u * 2, i = Math.min(1, Math.floor(k)), v = k - i; return [1080 * u, 548 + 74 * 4 * v * (1 - v) + 4 * Math.sin(t * 1.3 + u * 6)]; };
  let rope = "";
  for (let k = 0; k <= 40; k++) rope += `${k ? "L" : "M"}${string(k / 40).map(f).join(" ")}`;
  s += line(rope, ink, 6);
  for (let k = 0; k < 14; k++) { const [x, y] = string((k + 0.5) / 14), on = spring(since(x) - 0.1); if (on > 0) s += ball(x, y + 24, 44 * on, look.sun, `opacity="${f(0.22 + 0.1 * Math.sin(t * 3 + k * 2))}"`) + rect(x - 8, y, 16, 14, ink, 3) + ball(x, y + 28, 18 * on, tone(look.sun, "#ffffff", 0.35)); }
  s += rect(0, FLOOR, 1080, 1920 - FLOOR, look.new_ground) + rect(0, FLOOR, 1080, 26, tone(look.new_ground, ink, 0.3));
  s += line([0, 1, 2, 3, 4, 5].map(k => `M0 ${f(FLOOR + 40 + 11 * k * (k + 2.2))}H1080`).join(""), tone(look.new_ground, ink, 0.13), 6);
  s += bay(tone(look.new_ground, "#ffffff", 0.75));
  const tree = spring((since(900) - 0.05) * 0.85), sway = 1.4 * Math.sin(t * 1.2);
  s += grow(902, 1650, tree, line("M0 0Q-14 -160 4 -330M-2 -190Q-60 -240 -84 -300M0 -220Q50 -270 80 -330", wood, 30) + leafy(0, -440, 170, leaf, t, 3), sway) + grow(902, 1700, Math.min(1.05, tree + 0.2 * (tree > 0)), shape("M-104 -92H104L84 58H-84Z", look.pot) + rect(-116, -112, 232, 44, tone(look.pot, "#ffffff", 0.16), 8));
  const ivy = spring((since(60) - 0.1) * 0.7), climb = Math.min(1, ivy);
  if (climb > 0) { s += line("M40 1640Q90 1400 44 1200Q10 1040 66 900Q100 760 50 600", deep, 15, `stroke-dasharray="${f(1080 * climb)} 2000"`); for (let k = 0; k < 24; k++) { const u = (k + 0.5) / 24, x = 52 + 26 * Math.sin(u * 9) + (k % 2 ? 40 : -36), y = 1610 - 1010 * u; s += grow(x, y, spring((since(60) - 0.1) * 0.9 - u * 0.75), ball(0, 0, 32, k % 3 ? leaf : deep) + (k % 4 === 1 ? ball(4, -4, 21, look.bloom) + ball(4, -4, 8, look.sun) : ""), 5 * Math.sin(t * 1.8 + k)); } }
  s += grow(60, 1690, spring(since(60)), shape("M-78 -72H78L62 60H-62Z", look.pot) + rect(-88, -90, 176, 38, tone(look.pot, "#ffffff", 0.16), 8));
  const bench = spring((since(470) - 0.02) * 1.1);
  s += grow(470, 1730, bench, rect(-290, -290, 580, 44, look.wood, 8) + rect(-290, -226, 580, 44, look.wood, 8) + rect(-262, -290, 26, 280, wood) + rect(236, -290, 26, 280, wood));
  const sit = (x, late, who) => { const q = spring(since(560) - late), p = q > 1 ? 1 + (q - 1) * 0.25 : q; return p <= 0 ? "" : `<g transform="translate(${x} ${f(1580 + 60 * (1 - p))}) scale(1 ${f(Math.max(0.05, p))})">${who}</g>`; };
  s += sit(356, 0.2, person("#a8643f", "#2b1a22", look.bloom2, tone(ink, look.leaf, 0.3), t, 0, true)) + sit(590, 0.45, person("#f1bf9a", "#b4532a", look.leaf, tone(ink, wall, 0.25), t, 2, false));
  s += grow(470, 1730, bench, rect(-304, -140, 608, 40, look.wood, 8) + rect(-304, -112, 608, 14, wood, 6));
  const petals = [look.bloom, look.bloom2, cream, look.sun];
  for (let k = 0; k < 13; k++) { const x = 60 + k * 80, h = 120 + 70 * random(k + 11) - (k > 2 && k < 9 ? 46 : 0); s += grow(x, 1838, spring((since(x) - 0.06 - 0.1 * random(k)) * 0.95), flower(h, petals[(k * 3 + 1) % 4], k % 3, t, k)); }
  s += rect(24, 1810, 1032, 110, look.wood, 10) + rect(24, 1810, 1032, 24, tone(look.wood, "#ffffff", 0.2), 10) + line("M24 1880H1056", wood, 7);
  for (const k of [0, 1]) { const q = t * 0.5 + k * 2.4, x = 540 + 380 * Math.sin(q * 1.3 + k), y = 1240 + 130 * Math.sin(q * 2.1) - 120 * k, w = Math.abs(Math.sin(t * 13 + k)); if (since(x) > 0.5) s += `<g transform="translate(${f(x)} ${f(y)}) rotate(${f(20 * Math.cos(q * 1.3))})"><ellipse cx="${f(-19 * w)}" cy="-6" rx="${f(20 * w + 2)}" ry="26" fill="${k ? cream : look.bloom2}"/><ellipse cx="${f(19 * w)}" cy="-6" rx="${f(20 * w + 2)}" ry="26" fill="${k ? cream : look.bloom2}"/>${rect(-4, -24, 8, 46, ink, 4)}</g>`; }
  return s;
}
