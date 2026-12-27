const rect = (x, y, w, h, c, r) => `<rect x="${f(x)}" y="${f(y)}" width="${f(w)}" height="${f(h)}" rx="${r || 0}" fill="${c}"/>`;
const ball = (x, y, r, c) => `<circle cx="${f(x)}" cy="${f(y)}" r="${f(r)}" fill="${c}"/>`;
const shape = (d, c) => `<path d="${d}" fill="${c}"/>`;
const line = (d, c, w) => `<path d="${d}" fill="none" stroke="${c}" stroke-width="${w}" stroke-linecap="round" stroke-linejoin="round"/>`;

function fan(i, team, mood, eyes, t, up, card) {
  const r = k => random(i * 7 + k), skin = skins[Math.floor(r(1) * 4)], hair = hairs[Math.floor(r(2) * 6)], style = Math.floor(r(3) * 6), main = kit[team].ground, ink = kit[team].ink, dark = tone(skin, "#3a1420", 0.28), wob = Math.sin(t * (2 + r(4)) + 6 * r(5));
  const wild = mood === "joy", sad = mood === "sad", dx = eyes[0] * 1.5, dy = eyes[1] * 0.9, tilt = wild ? 9 * Math.sin(t * 9 + 6 * r(6)) : sad ? 5 * wob : 1.5 * wob;
  let s = shape("M0.6 34V24Q1.6 17.6 8 17H19Q25.4 17.6 26.4 24V34Z", main);
  if (r(7) < 0.5) s += line("M6.6 17.4Q13.5 23.4 20.4 17.4", ink, 3.6) + line("M8.6 19.6L8 22M13.5 20.6V23.4M18.4 19.6L19 22", main, 1) + shape("M16.4 19.6L20.6 18.4L21.8 30H17.4Z", ink);
  else s += line("M9.6 17.2Q13.5 21 17.4 17.2", ink, 1.6) + (r(8) < 0.5 ? line("M4.4 27H22.6", ink, 3) : "");
  s += rect(10.9, 13, 5.2, 6, dark, 2);
  let h = "";
  if (style === 1) h += shape("M5.6 9Q5.4 0.6 13.5 0.6Q21.6 0.6 21.4 9L22.6 19.4H4.4Z", hair);
  if (style === 3) h += ball(13.5, 0.8, 3.4, hair);
  h += line(`M${f(6.6 - dx * 0.4)} 9.8H${f(20.4 - dx * 0.4)}`, dark, 3) + `<ellipse cx="13.5" cy="9.4" rx="6.9" ry="7.7" fill="${skin}"/>`;
  if (style === 2) h += shape(`M6.7 10.4Q7.4 18.4 13.5 18.2Q19.6 18.4 20.3 10.4Q${f(17 + dx)} 13 ${f(13.5 + dx)} 12.6Q${f(10 + dx)} 13 6.7 10.4Z`, hair);
  else if (style === 4) h += shape("M6.4 6.8Q6.4 0.8 13.5 0.8Q20.6 0.8 20.6 6.8Z", main) + shape(`M${f(7.4 + dx * 1.6)} 6Q${f(13.5 + dx * 2)} 3.8 ${f(19.6 + dx * 1.6)} 6L${f(20.4 + dx * 2)} 8.1Q${f(13.5 + dx * 2)} 6 ${f(6.6 + dx * 2)} 8.1Z`, tone(main, ink, 0.35));
  else if (style === 5) h += shape("M6.2 7.4Q5.8 0.2 13.5 0.2Q21.2 0.2 20.8 7.4Z", ink) + rect(5.6, 4.9, 15.8, 3.1, main, 1.4) + ball(13.5, 0.2, 2, main);
  else h += shape(`M6.4 9.4Q5.2 0.9 13.5 0.9Q21.8 0.9 20.6 9.4Q${f(19.4 + dx)} 5.6 ${f(15 + dx)} 5.2Q${f(9 + dx)} 5.4 6.4 9.4Z`, hair);
  const ex = 13.5 + dx, ey = 9.7 + dy, blink = Math.sin(t * 1.4 + 6.28 * r(9)) > 0.985;
  const both = make => make(ex - 2.75, -1) + make(ex + 2.75, 1), look_x = eyes[0] * 0.75, look_y = eyes[1] * 0.75, b = ey - (wild ? 3.1 : 2.7), droop = sad ? -0.55 : 0;
  if (wild && r(10) < 0.45) h += line(both(x => `M${f(x - 1.2)} ${f(ey + 0.3)}Q${f(x)} ${f(ey - 1.3)} ${f(x + 1.2)} ${f(ey + 0.3)}`), "#2a1420", 0.75);
  else if (blink) h += line(both(x => `M${f(x - 1.1)} ${f(ey)}h2.2`), "#2a1420", 0.6);
  else h += line(both(x => `M${f(x)} ${f(ey)}h0.01`), "#ffffff", 3.1) + line(both(x => `M${f(x + look_x)} ${f(ey + look_y)}h0.01`), "#2a1420", 1.75);
  h += line(both((x, k) => `M${f(x - 1.3)} ${f(b + 0.2 + droop * k)}L${f(x + 1.3)} ${f(b + 0.2 - droop * k)}`), hair, 0.7);
  if (r(11) < 0.3) h += line(`M${f(ex - 4.6)} ${f(ey + 3)}h2M${f(ex + 2.6)} ${f(ey + 3)}h2`, main, 1) + line(`M${f(ex - 4.6)} ${f(ey + 4)}h2M${f(ex + 2.6)} ${f(ey + 4)}h2`, ink, 1);
  const my = 13.6 + dy * 0.6;
  if (wild) h += shape(`M${f(ex - 2.9)} ${f(my - 1)}H${f(ex + 2.9)}Q${f(ex + 2.6)} ${f(my + 2.9)} ${f(ex)} ${f(my + 2.9)}Q${f(ex - 2.6)} ${f(my + 2.9)} ${f(ex - 2.9)} ${f(my - 1)}Z`, "#5a1322") + rect(ex - 2.3, my - 1, 4.6, 1, "#ffffff", 0.3) + `<ellipse cx="${f(ex)}" cy="${f(my + 2.1)}" rx="1.4" ry="0.7" fill="#e8596b"/>`;
  else if (sad) h += line(`M${f(ex - 1.8)} ${f(my + 1.2)}Q${f(ex)} ${f(my - 0.7)} ${f(ex + 1.8)} ${f(my + 1.2)}`, "#5a1322", 0.8);
  else if (r(12) < 0.55) h += `<ellipse cx="${f(ex)}" cy="${f(my)}" rx="1.1" ry="${f(0.9 + 0.5 * r(13))}" fill="#5a1322"/>`;
  else h += line(`M${f(ex - 1.4)} ${f(my)}H${f(ex + 1.4)}`, "#5a1322", 0.7);
  s += `<g transform="rotate(${f(tilt)} 13.5 17)">${h}</g>`;
  if (up > 0.02) {
    const y = 34 - 23.2 * up;
    s += rect(1.8, y, 23.4, 17, card, 1.4) + ball(4.4, y + 14.6, 1.9, skin) + ball(22.6, y + 14.6, 1.9, skin);
  } else if (wild) {
    const a = 2.4 * Math.sin(t * 11 + 6 * r(14));
    s += line(`M4 21L${f(1.6 + a * 0.3)} 11L${f(2.6 + a)} 1.4`, main, 4) + line(`M23 21L${f(25.4 + a * 0.3)} 11L${f(24.4 + a)} 1.4`, main, 4) + line(`M${f(2 + a * 0.7)} 4L${f(2.6 + a)} 0.4`, skin, 3) + line(`M${f(24.9 + a * 0.7)} 4L${f(24.4 + a)} 0.4`, skin, 3) + ball(2.6 + a, -1, 2.2, skin) + ball(24.4 + a, -1, 2.2, skin);
  } else if (sad) s += line("M3.6 23L0.8 13L6.4 5.4", main, 3.8) + line("M23.4 23L26.2 13L20.6 5.4", main, 3.8) + ball(7.2, 4.6, 2.1, skin) + ball(19.8, 4.6, 2.1, skin);
  return s;
}

const corners = (() => { const g = (1 + Math.sqrt(5)) / 2, n = Math.hypot(1, g), v = []; for (const a of [-1, 1]) for (const b of [-g, g]) v.push([0, a, b], [a, b, 0], [b, 0, a]); return v.map(p => p.map(q => q / n)); })();
function realBall(x, y, r, turn, blur) {
  const spin = ([a, b, c]) => { const p = a * Math.cos(turn) - b * Math.sin(turn), q = a * Math.sin(turn) + b * Math.cos(turn), z = q * Math.sin(0.5) + c * Math.cos(0.5); return [p, q * Math.cos(0.5) - c * Math.sin(0.5), z]; };
  const own = look.ball, dark = best(own, look.night, look.paper);
  let s = ball(x, y, r, own) + shape(`M${f(x - r)} ${f(y)}A${f(r)} ${f(r)} 0 0 0 ${f(x + r)} ${f(y)}A${f(r)} ${f(r * 0.72)} 0 0 1 ${f(x - r)} ${f(y)}Z`, tone(own, look.night, 0.2));
  const P = v => `${f(x + r * v[0])} ${f(y + r * v[1])}`;
  if (kind === "basket") {
    for (const ring of [0, 1, 2]) { let d = "", on = false; for (let i = 0; i <= 48; i++) { const a = i * Math.PI / 24, v = spin(ring === 0 ? [Math.cos(a), Math.sin(a), 0] : ring === 1 ? [0, Math.cos(a), Math.sin(a)] : [Math.cos(a), 0, Math.sin(a)]); if (v[2] >= -0.02) { d += (on ? "L" : "M") + P(v); on = true; } else on = false; } s += line(d, dark, r * 0.07); }
    return s + `<circle cx="${f(x)}" cy="${f(y)}" r="${f(r)}" fill="none" stroke="${dark}" stroke-width="${f(r * 0.07)}"/>`;
  }
  corners.forEach(c => {
    const near = corners.filter(o => o !== c && o[0] * c[0] + o[1] * c[1] + o[2] * c[2] > 0.3), m = spin(c);
    if (m[2] < -0.25) return;
    const ends = near.map(o => { const v = c.map((q, k) => q + (o[k] - q) * 0.33), n = Math.hypot(...v); return spin(v.map(q => q / n)); });
    const lim = v => { if (v[2] >= 0) return v; const n = Math.hypot(v[0], v[1]) || 1; return [v[0] / n, v[1] / n, 0]; };
    const order = ends.map(v => [Math.atan2(v[1] - m[1], v[0] - m[0]), lim(v)]).sort((a, b) => a[0] - b[0]);
    if (m[2] > 0.02 || ends.some(v => v[2] > 0)) s += shape("M" + order.map(o => P(o[1])).join("L") + "Z", dark);
    near.forEach((o, k) => { const v = c.map((q, j) => (q + o[j]) / 2), n = Math.hypot(...v), mid = spin(v.map(q => q / n)); if (mid[2] > 0.2 && ends[k][2] > 0.2) s += line(`M${P(ends[k])}L${P(mid)}`, dark, r * 0.05); });
  });
  return s;
}
