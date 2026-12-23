function solidLogo(svg, look) {
  const holder = document.createElement("div");
  holder.innerHTML = svg.slice(svg.indexOf("<svg"));
  const root = holder.querySelector("svg");
  const parts = [];
  const mul = (m, n) => [m[0] * n[0] + m[2] * n[1], m[1] * n[0] + m[3] * n[1], m[0] * n[2] + m[2] * n[3], m[1] * n[2] + m[3] * n[3], m[0] * n[4] + m[2] * n[5] + m[4], m[1] * n[4] + m[3] * n[5] + m[5]];
  const turned = (m, text) => {
    for (const [, kind, inside] of (text || "").matchAll(/(\w+)\s*\(([^)]*)\)/g)) {
      const v = inside.split(/[\s,]+/).filter(Boolean).map(Number), r = (v[0] || 0) * Math.PI / 180;
      if (kind === "translate") m = mul(m, [1, 0, 0, 1, v[0], v[1] || 0]);
      if (kind === "scale") m = mul(m, [v[0], 0, 0, v[1] === undefined ? v[0] : v[1], 0, 0]);
      if (kind === "matrix") m = mul(m, v);
      if (kind === "skewX") m = mul(m, [1, 0, Math.tan(r), 1, 0, 0]);
      if (kind === "skewY") m = mul(m, [1, Math.tan(r), 0, 1, 0, 0]);
      if (kind === "rotate") {
        const [x, y] = [v[1] || 0, v[2] || 0];
        m = mul(mul(mul(m, [1, 0, 0, 1, x, y]), [Math.cos(r), Math.sin(r), -Math.sin(r), Math.cos(r), 0, 0]), [1, 0, 0, 1, -x, -y]);
      }
    }
    return m;
  };
  const arc = (x0, y0, rx, ry, tilt, large, sweep, x, y) => {
    if (!rx || !ry) return [[x, y]];
    const f = tilt * Math.PI / 180, c = Math.cos(f), s = Math.sin(f);
    const dx = (x0 - x) / 2, dy = (y0 - y) / 2, u = c * dx + s * dy, v = -s * dx + c * dy;
    rx = Math.abs(rx); ry = Math.abs(ry);
    const grow = Math.sqrt(Math.max(1, u * u / rx / rx + v * v / ry / ry));
    rx *= grow; ry *= grow;
    const k = (large === sweep ? -1 : 1) * Math.sqrt(Math.max(0, (rx * rx * ry * ry - rx * rx * v * v - ry * ry * u * u) / (rx * rx * v * v + ry * ry * u * u || 1)));
    const cu = k * rx * v / ry, cv = -k * ry * u / rx;
    const a = Math.atan2((v - cv) / ry, (u - cu) / rx);
    let d = Math.atan2((-v - cv) / ry, (-u - cu) / rx) - a;
    if (sweep && d < 0) d += 2 * Math.PI;
    if (!sweep && d > 0) d -= 2 * Math.PI;
    const n = Math.max(4, Math.ceil(Math.abs(d) / 0.07));
    return Array.from({ length: n }, (_, i) => {
      const w = a + d * (i + 1) / n, p = rx * Math.cos(w) + cu, q = ry * Math.sin(w) + cv;
      return [c * p - s * q + (x0 + x) / 2, s * p + c * q + (y0 + y) / 2];
    });
  };
  const lines = (d) => {
    const out = [], need = { m: 2, l: 2, h: 1, v: 1, c: 6, s: 4, q: 4, t: 2, a: 7, z: 0 };
    let x = 0, y = 0, sx = 0, sy = 0, bx = 0, by = 0, last = "", now = null;
    for (const [, letter, rest] of d.matchAll(/([a-zA-Z])([^a-zA-Z]*(?:[eE][-+]?\d+[^a-zA-Z]*)*)/g)) {
      let k = letter.toLowerCase();
      const rel = letter === k, v = [];
      const reader = /[-+]?(?:\d+\.?\d*|\.\d+)(?:[eE][-+]?\d+)?/y;
      let i = 0;
      while (i < rest.length) {
        if (k === "a" && [3, 4].includes(v.length % 7) && /[01]/.test(rest[i])) { v.push(+rest[i++]); continue; }
        reader.lastIndex = i;
        const hit = reader.exec(rest);
        if (hit) { v.push(+hit[0]); i = reader.lastIndex; } else i++;
      }
      if (k === "z") { if (now) now.closed = true; x = sx; y = sy; last = k; now = null; continue; }
      for (let j = 0; j + need[k] <= v.length; j += need[k]) {
        const w = v.slice(j, j + need[k]), ox = rel ? x : 0, oy = rel ? y : 0;
        if (k === "m") { x = w[0] + ox; y = w[1] + oy; sx = x; sy = y; now = { points: [[x, y]], closed: false }; out.push(now); k = "l"; last = "m"; continue; }
        if (!now) { now = { points: [[x, y]], closed: false }; out.push(now); }
        const put = (px, py) => now.points.push([px, py]);
        if (k === "l") { x = w[0] + ox; y = w[1] + oy; put(x, y); }
        if (k === "h") { x = w[0] + ox; put(x, y); }
        if (k === "v") { y = w[0] + oy; put(x, y); }
        if (k === "a") { const to = [w[5] + ox, w[6] + oy]; arc(x, y, w[0], w[1], w[2], w[3], w[4], to[0], to[1]).forEach((p) => put(p[0], p[1])); [x, y] = to; }
        if ("csqt".includes(k)) {
          let p1, p2, p3;
          if (k === "c") { p1 = [w[0] + ox, w[1] + oy]; p2 = [w[2] + ox, w[3] + oy]; p3 = [w[4] + ox, w[5] + oy]; }
          if (k === "s") { p1 = "cs".includes(last) && last ? [2 * x - bx, 2 * y - by] : [x, y]; p2 = [w[0] + ox, w[1] + oy]; p3 = [w[2] + ox, w[3] + oy]; }
          if (k === "q" || k === "t") {
            const q = k === "q" ? [w[0] + ox, w[1] + oy] : "qt".includes(last) && last ? [2 * x - bx, 2 * y - by] : [x, y];
            p3 = k === "q" ? [w[2] + ox, w[3] + oy] : [w[0] + ox, w[1] + oy];
            p1 = [x + (q[0] - x) * 2 / 3, y + (q[1] - y) * 2 / 3]; p2 = [p3[0] + (q[0] - p3[0]) * 2 / 3, p3[1] + (q[1] - p3[1]) * 2 / 3];
            [bx, by] = q;
          } else [bx, by] = p2;
          for (let i = 1; i <= 18; i++) { const a = i / 18, b = 1 - a; put(b * b * b * x + 3 * b * b * a * p1[0] + 3 * b * a * a * p2[0] + a * a * a * p3[0], b * b * b * y + 3 * b * b * a * p1[1] + 3 * b * a * a * p2[1] + a * a * a * p3[1]); }
          [x, y] = p3;
        }
        last = k;
      }
    }
    return out;
  };
  const outline = (e, kind) => {
    const g = (k) => parseFloat(e.getAttribute(k)) || 0;
    if (kind === "path") return e.getAttribute("d") || "";
    if (kind === "circle" || kind === "ellipse") { const x = g("cx"), y = g("cy"), a = g("r") || g("rx"), b = g("r") || g("ry"); return `M${x - a} ${y}A${a} ${b} 0 1 1 ${x + a} ${y}A${a} ${b} 0 1 1 ${x - a} ${y}Z`; }
    if (kind === "line") return `M${g("x1")} ${g("y1")}L${g("x2")} ${g("y2")}`;
    if (kind === "polyline" || kind === "polygon") return `M${e.getAttribute("points")}${kind === "polygon" ? "Z" : ""}`;
    if (kind === "rect") {
      const x = g("x"), y = g("y"), w = g("width"), h = g("height"), a = Math.min(g("rx") || g("ry"), w / 2), b = Math.min(g("ry") || g("rx"), h / 2);
      return a ? `M${x + a} ${y}H${x + w - a}A${a} ${b} 0 0 1 ${x + w} ${y + b}V${y + h - b}A${a} ${b} 0 0 1 ${x + w - a} ${y + h}H${x + a}A${a} ${b} 0 0 1 ${x} ${y + h - b}V${y + b}A${a} ${b} 0 0 1 ${x + a} ${y}Z` : `M${x} ${y}h${w}v${h}h${-w}Z`;
    }
    return "";
  };
  const walk = (e, m, style) => {
    const kind = e.tagName.toLowerCase();
    if (["defs", "clippath", "mask", "title", "desc", "style", "metadata", "symbol"].includes(kind)) return;
    const own = { ...style };
    for (const k of ["fill", "stroke", "stroke-width"]) { const v = e.getAttribute(k); if (v !== null && v !== "") own[k] = v; }
    for (const pair of (e.getAttribute("style") || "").split(";")) { const [k, v] = pair.split(":").map((q) => q && q.trim()); if (v && ["fill", "stroke", "stroke-width"].includes(k)) own[k] = v; }
    m = kind === "svg" ? m : turned(m, e.getAttribute("transform"));
    const d = outline(e, kind);
    if (d) {
      const scale = Math.sqrt(Math.abs(m[0] * m[3] - m[1] * m[2]));
      const loops = lines(d).map((l) => ({ closed: l.closed, points: l.points.map(([x, y]) => [m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5]]) })).filter((l) => l.points.length > 1);
      if (own.fill !== "none") parts.push({ fill: own.fill, loops });
      if (own.stroke && own.stroke !== "none") parts.push({ stroke: own.stroke, wide: (parseFloat(own["stroke-width"]) || 1) * scale, loops });
    }
    for (const c of [...e.children]) walk(c, m, own);
  };
  walk(root, [1, 0, 0, 1, 0, 0], { fill: "#ffffff", stroke: "none", "stroke-width": "1" });
  const every = parts.flatMap((p) => p.loops.flatMap((l) => l.points.map(([x, y]) => [x, y, (p.wide || 0) / 2])));
  const low = [0, 1].map((i) => Math.min(...every.map((p) => p[i] - p[2]))), high = [0, 1].map((i) => Math.max(...every.map((p) => p[i] + p[2])));
  const size = Math.min(look.wide / (high[0] - low[0]), look.high / (high[1] - low[1]));
  const at = ([x, y]) => [(x - (low[0] + high[0]) / 2) * size, (high[1] - y) * size * (look.mirrored ? -1 : 1)];
  const n = (v) => +v.toFixed(4);
  const colour = (c) => look.colour === "own" ? (/^#|^rgb/.test(c) ? c : "#ffffff") : look.colour;
  const surface = `metal="${look.metal}" shine="${look.shine}"`;
  const tidy = (points, closed, least) => {
    const out = [];
    for (const p of points) { const q = out[out.length - 1]; if (!q || Math.hypot(p[0] - q[0], p[1] - q[1]) > least) out.push(p); }
    if (closed && out.length > 2 && Math.hypot(out[0][0] - out[out.length - 1][0], out[0][1] - out[out.length - 1][1]) <= least) out.pop();
    return out;
  };
  const tube = (points, closed, r, z, c) => {
    const all = tidy(points, closed, r * 0.25);
    if (all.length < 2) return "";
    const corner = (i) => { const [a, b, d] = [all[(i + all.length - 1) % all.length], all[i], all[(i + 1) % all.length]]; const t = Math.atan2(d[1] - b[1], d[0] - b[0]) - Math.atan2(b[1] - a[1], b[0] - a[0]); return Math.abs(Math.atan2(Math.sin(t), Math.cos(t))) > 0.45; };
    const runs = [], cuts = all.map((_, i) => i).filter((i) => (closed || (i > 0 && i < all.length - 1)) && corner(i));
    if (closed) {
      if (!cuts.length) runs.push([...all, all[0], all[1]]);
      cuts.forEach((from, k) => { const to = cuts[(k + 1) % cuts.length] + (k + 1 >= cuts.length ? all.length : 0); runs.push(Array.from({ length: to - from + 1 }, (_, i) => all[(from + i) % all.length])); });
    } else [0, ...cuts].forEach((from, k, l) => runs.push(all.slice(from, (l[k + 1] === undefined ? all.length - 1 : l[k + 1]) + 1)));
    const ends = [...cuts.map((i) => all[i]), ...(closed ? [] : [all[0], all[all.length - 1]])];
    const dense = (run) => run.flatMap((p, i) => { if (!i) return [p]; const q = run[i - 1], k = Math.max(1, Math.min(60, Math.ceil(Math.hypot(p[0] - q[0], p[1] - q[1]) / Math.max(0.05, r * 1.5)))); return Array.from({ length: k }, (_, j) => [q[0] + (p[0] - q[0]) * (j + 1) / k, q[1] + (p[1] - q[1]) * (j + 1) / k]); });
    return runs.map(dense).map((run) => `<mesh shape="pipe" path="${run.map((p) => `${n(p[0])} ${n(p[1])} ${n(z)}`).join(", ")}" tube="${n(r)}" color="${c}" ${surface}/>`).join("") + ends.map((p) => `<mesh shape="sphere" size="${n(r * 2)}" pos="${n(p[0])} ${n(p[1])} ${n(z)}" detail="24" color="${c}" ${surface}/>`).join("");
  };
  return {
    high: (high[1] - low[1]) * size, wide: (high[0] - low[0]) * size,
    solid: parts.map((p, k) => {
      const loops = p.loops.map((l) => ({ closed: l.closed || !p.stroke, points: l.points.map(at) })), c = colour(p.fill || p.stroke), z = k * 0.004;
      if (p.stroke) return loops.map((l) => tube(l.points, l.closed, p.wide * size / 2, z, c)).join("");
      const r = look.edge, d = look.deep / 2;
      const x = loops.flatMap((l) => l.points.map((q) => q[0])), y = loops.flatMap((l) => l.points.map((q) => q[1]));
      const [x0, x1, y0, y1] = [Math.min(...x), Math.max(...x), Math.min(...y), Math.max(...y)];
      const path = loops.map((l) => "M" + l.points.map((q) => `${n(q[0] * 100)} ${n(-q[1] * 100)}`).join("L") + "Z").join("");
      return `<mesh shape="cut" size="${n(x1 - x0)} ${n(y1 - y0)} ${n(look.deep)}" pos="${n((x0 + x1) / 2)} ${n(y0)} ${n(z)}" d="${path}" color="${c}" ${surface}/>` + loops.map((l) => tube(l.points, true, r, z + d - r * 0.35, c)).join("");
    }).join("\n"),
  };
}
