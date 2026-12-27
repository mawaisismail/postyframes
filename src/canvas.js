globalThis.__canvas = ({ HTMLElement, call, no, short, quoted, mark, wide, inked, matrix }) => {
  const names = new Map(), defs = new Map();
  const named = (make) => { const body = make("%"); let id = names.get(body); if (!id) { id = `pf-c${names.size + 1}`; names.set(body, id); defs.set(id, make(id)); } return id; };
  const mul = (a, b) => [a[0] * b[0] + a[2] * b[1], a[1] * b[0] + a[3] * b[1], a[0] * b[2] + a[2] * b[3], a[1] * b[2] + a[3] * b[3], a[0] * b[4] + a[2] * b[5] + a[4], a[1] * b[4] + a[3] * b[5] + a[5]];
  class Trace {
    constructor() { this.d = ""; this.start = this.at = null; this.box = null; }
    get m() { return [1, 0, 0, 1, 0, 0]; }
    _p(x, y) { const m = this.m, p = [m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5]], b = this.box; this.box = b ? [Math.min(b[0], p[0]), Math.min(b[1], p[1]), Math.max(b[2], p[0]), Math.max(b[3], p[1])] : [p[0], p[1], p[0], p[1]]; return `${short(p[0])} ${short(p[1])}`; }
    _ok(...n) { return n.every(Number.isFinite); }
    moveTo(x, y) { if (!this._ok(x, y)) return; this.d += `M${this._p(x, y)}`; this.start = this.at = [x, y]; }
    lineTo(x, y) { if (!this._ok(x, y)) return; if (!this.at) return this.moveTo(x, y); this.d += `L${this._p(x, y)}`; this.at = [x, y]; }
    quadraticCurveTo(a, b, x, y) { if (!this._ok(a, b, x, y)) return; if (!this.at) this.moveTo(a, b); this.d += `Q${this._p(a, b)} ${this._p(x, y)}`; this.at = [x, y]; }
    bezierCurveTo(a, b, c, d, x, y) { if (!this._ok(a, b, c, d, x, y)) return; if (!this.at) this.moveTo(a, b); this.d += `C${this._p(a, b)} ${this._p(c, d)} ${this._p(x, y)}`; this.at = [x, y]; }
    closePath() { if (this.at) { this.d += "Z"; this.at = this.start; } }
    rect(x, y, w, h) { this.moveTo(x, y); this.lineTo(x + w, y); this.lineTo(x + w, y + h); this.lineTo(x, y + h); this.closePath(); }
    roundRect(x, y, w, h, r = 0) {
      let a = (Array.isArray(r) ? r : [r]).map((v) => typeof v === "object" ? v.x : +v);
      a = a.length === 1 ? [a[0], a[0], a[0], a[0]] : a.length === 2 ? [a[0], a[1], a[0], a[1]] : a.length === 3 ? [a[0], a[1], a[2], a[1]] : a;
      const most = Math.min(Math.abs(w), Math.abs(h)) / 2, [p, q, s, t] = a.map((v) => Math.min(v || 0, most));
      this.moveTo(x + p, y); this.lineTo(x + w - q, y); if (q) this._arc(x + w - q, y + q, q, q, 0, -Math.PI / 2, 0); this.lineTo(x + w, y + h - s); if (s) this._arc(x + w - s, y + h - s, s, s, 0, 0, Math.PI / 2); this.lineTo(x + t, y + h); if (t) this._arc(x + t, y + h - t, t, t, 0, Math.PI / 2, Math.PI); this.lineTo(x, y + p); if (p) this._arc(x + p, y + p, p, p, 0, Math.PI, Math.PI * 1.5); this.closePath();
    }
    arc(x, y, r, a, b, back) { this.ellipse(x, y, r, r, 0, a, b, back); }
    ellipse(x, y, rx, ry, turn, a, b, back) {
      if (!this._ok(x, y, rx, ry, a, b)) return;
      if (rx < 0 || ry < 0) throw new RangeError("the radius of an arc can't be negative");
      const full = Math.PI * 2;
      if (!back) { if (b - a >= full) b = a + full; else { b = a + (((b - a) % full) + full) % full; } } else { if (a - b >= full) b = a - full; else b = a - (((a - b) % full) + full) % full; }
      this._arc(x, y, rx, ry, turn, a, b);
    }
    _arc(x, y, rx, ry, turn, a, b) {
      const c = Math.cos(turn), s = Math.sin(turn), at = (u, v) => [x + rx * u * c - ry * v * s, y + rx * u * s + ry * v * c];
      const n = Math.max(1, Math.ceil(Math.abs(b - a) / (Math.PI / 2) - 1e-9)), g = (b - a) / n, k = 4 / 3 * Math.tan(g / 4);
      this.lineTo(...at(Math.cos(a), Math.sin(a)));
      for (let i = 0; i < n; i++) { const p = a + g * i, q = p + g, [cp, sp, cq, sq] = [Math.cos(p), Math.sin(p), Math.cos(q), Math.sin(q)]; if (g) this.bezierCurveTo(...at(cp - k * sp, sp + k * cp), ...at(cq + k * sq, sq - k * cq), ...at(cq, sq)); }
    }
    arcTo(x1, y1, x2, y2, r) {
      if (!this.at) return this.moveTo(x1, y1);
      const [x0, y0] = this.at, a = [x0 - x1, y0 - y1], b = [x2 - x1, y2 - y1], la = Math.hypot(...a), lb = Math.hypot(...b), cross = a[0] * b[1] - a[1] * b[0];
      if (!la || !lb || !r || Math.abs(cross) < 1e-9) return this.lineTo(x1, y1);
      const half = Math.acos(Math.max(-1, Math.min(1, (a[0] * b[0] + a[1] * b[1]) / la / lb))) / 2, t = r / Math.tan(half), h = r / Math.sin(half);
      const p = [x1 + a[0] / la * t, y1 + a[1] / la * t], q = [x1 + b[0] / lb * t, y1 + b[1] / lb * t], mid = [a[0] / la + b[0] / lb, a[1] / la + b[1] / lb], lm = Math.hypot(...mid), o = [x1 + mid[0] / lm * h, y1 + mid[1] / lm * h];
      let s = Math.atan2(p[1] - o[1], p[0] - o[0]), e = Math.atan2(q[1] - o[1], q[0] - o[0]);
      while (e - s > Math.PI) e -= Math.PI * 2; while (e - s < -Math.PI) e += Math.PI * 2;
      this._arc(o[0], o[1], r, r, 0, s, e);
    }
  }
  globalThis.Path2D = class Path2D extends Trace {
    constructor(v) { super(); if (typeof v === "string") { this.d = v; this.at = this.start = [0, 0]; } else if (v) { this.d = v.d; this.at = v.at; this.start = v.start; this.box = v.box; } }
    addPath(p, m) { if (m) no("Path2D.addPath() with a matrix", "Draw the second path by itself after ctx.transform()"); this.d += p.d; this.at = p.at; this.start = p.start; }
  };
  class Shade {
    constructor(kind, n) { this.kind = kind; this.n = n; this.stops = []; }
    addColorStop(o, c) { this.stops.push([+o, c]); }
    svg(id, m) {
      let [a, b, c, d, e, f] = this.n, stops = this.stops.slice().sort((x, y) => x[0] - y[0]);
      if (this.kind === "radial") {
        if (Math.hypot(a - d, b - e) > 1e-6) no("a radial gradient with two different centres", "Give both circles of createRadialGradient the same centre");
        stops = stops.map(([o, v]) => [(c + (f - c) * o) / (f || 1), v]);
        return `<radialGradient id="${id}" gradientUnits="userSpaceOnUse" cx="${short(a)}" cy="${short(b)}" r="${short(f)}" gradientTransform="matrix(${m.map(short).join(" ")})">${stops.map(([o, v]) => `<stop offset="${short(o)}" stop-color="${quoted(v)}"/>`).join("")}</radialGradient>`;
      }
      return `<linearGradient id="${id}" gradientUnits="userSpaceOnUse" x1="${short(a)}" y1="${short(b)}" x2="${short(c)}" y2="${short(d)}" gradientTransform="matrix(${m.map(short).join(" ")})">${stops.map(([o, v]) => `<stop offset="${short(o)}" stop-color="${quoted(v)}"/>`).join("")}</linearGradient>`;
    }
  }
  const START = { fillStyle: "#000000", strokeStyle: "#000000", lineWidth: 1, lineCap: "butt", lineJoin: "miter", miterLimit: 10, lineDashOffset: 0, globalAlpha: 1, globalCompositeOperation: "source-over", font: "10px sans-serif", lang: "inherit", textAlign: "start", textBaseline: "alphabetic", direction: "ltr", shadowBlur: 0, shadowColor: "rgba(0, 0, 0, 0)", shadowOffsetX: 0, shadowOffsetY: 0, filter: "none", imageSmoothingEnabled: true, imageSmoothingQuality: "low", letterSpacing: "0px", fontKerning: "auto" };
  const fonts = new Map();
  const fontOf = (v) => {
    let f = fonts.get(v);
    if (f) return f;
    const m = /^\s*((?:[a-z0-9-]+\s+)*?)([\d.]+)(px|pt|em|rem)(?:\s*\/\s*[\d.a-z%]+)?\s+(.+)$/i.exec(v);
    if (!m) return null;
    const w = /\b(bold|bolder|[1-9]00)\b/.exec(m[1]);
    f = { size: +m[2] * (m[3] === "pt" ? 4 / 3 : m[3] === "px" ? 1 : 16), family: m[4].replace(/"/g, "'"), weight: w ? (w[1].startsWith("bold") ? "700" : w[1]) : "400", italic: /italic|oblique/.test(m[1]) };
    fonts.set(v, f);
    return f;
  };
  class CanvasRenderingContext2D extends Trace {
    constructor(canvas) { super(); this.canvas = canvas; this.items = []; this.states = []; this.reset(true); }
    get m() { return this._m; }
    reset(soft) { Object.assign(this, START); this._m = [1, 0, 0, 1, 0, 0]; this._dash = []; this.clips = []; this.states = []; this.beginPath(); this.items = []; if (!soft) mark(this.canvas); }
    get font() { return this._font; }
    set font(v) { if (fontOf(String(v))) this._font = String(v); }
    getContextAttributes() { return { alpha: true }; }
    save() { const s = { _m: this._m, _dash: this._dash, clips: this.clips }; for (const k in START) s[k] = this[k]; this.states.push(s); }
    restore() { const s = this.states.pop(); if (s) Object.assign(this, s); }
    beginPath() { this.d = ""; this.start = this.at = this.box = null; }
    transform(a, b, c, d, e, f) { this._m = mul(this._m, [a, b, c, d, e, f]); }
    setTransform(a, b, c, d, e, f) { this._m = typeof a === "object" ? [a.a, a.b, a.c, a.d, a.e, a.f] : a === undefined ? [1, 0, 0, 1, 0, 0] : [a, b, c, d, e, f]; }
    resetTransform() { this._m = [1, 0, 0, 1, 0, 0]; }
    getTransform() { return matrix(this._m); }
    translate(x, y) { this.transform(1, 0, 0, 1, x, y); }
    scale(x, y) { this.transform(x, 0, 0, y, 0, 0); }
    rotate(a) { this.transform(Math.cos(a), Math.sin(a), -Math.sin(a), Math.cos(a), 0, 0); }
    setLineDash(a) { this._dash = a.length % 2 ? [...a, ...a] : [...a]; }
    getLineDash() { return this._dash; }
    createLinearGradient(...n) { return new Shade("linear", n); }
    createRadialGradient(...n) { return new Shade("radial", n); }
    createConicGradient() { no("createConicGradient()", "Use a linear or radial gradient"); }
    createPattern() { no("createPattern()", "Draw the marks one by one, inside a clip()"); }
    getImageData() { no("getImageData()", "Keep the values you need in variables: a film's canvas stores shapes, not pixels"); }
    putImageData() { no("putImageData()", "Draw the picture with fillRect, or save it as a file and show it with <img>"); }
    createImageData() { no("createImageData()", "Draw the picture with fillRect, or save it as a file and show it with <img>"); }
    isPointInPath() { return false; } isPointInStroke() { return false; }
    drawFocusIfNeeded() {}
    _zoom() { return Math.sqrt(Math.abs(this._m[0] * this._m[3] - this._m[1] * this._m[2])); }
    _add(svg, box) {
      if (this.shadowColor && (this.shadowBlur || this.shadowOffsetX || this.shadowOffsetY) && !/^transparent$|,\s*0(\.0*)?\s*\)$/.test(this.shadowColor)) no("a canvas shadow", "Draw a second, darker shape behind the first");
      if (this.filter !== "none" && this.filter) no("ctx.filter", "Put css filter: blur(4px) on the <canvas>");
      const over = this.globalCompositeOperation;
      if (over !== "source-over" && over !== "destination-over") no(`globalCompositeOperation "${over}"`, "Use clip(), or draw the shapes in another order");
      const item = { svg, box, clips: this.clips };
      if (over === "source-over") this.items.push(item); else this.items.unshift(item);
      if (this.items.length > 200000) no("a canvas with more than 200000 shapes", "Clear it with clearRect(0, 0, width, height) before you draw a new frame");
      mark(this.canvas);
    }
    _ink(name, v) {
      if (v instanceof Shade) { return `${name}="url(#${named((id) => v.svg(id, this._m))})"`; }
      return `${name}="${quoted(v)}"`;
    }
    _alpha(name) { return this.globalAlpha < 1 ? ` ${name}-opacity="${short(this.globalAlpha)}"` : ""; }
    _own(p) { return p instanceof globalThis.Path2D ? [p.d, ` transform="matrix(${this._m.map(short).join(" ")})"`] : [this.d, ""]; }
    fill(p, rule) {
      if (typeof p === "string") { rule = p; p = null; }
      const [d, tf] = this._own(p);
      if (!d || this.fillStyle === "transparent" || !this.globalAlpha) return;
      const ink = this._ink("fill", this.fillStyle);
      this._add(`<path d="${d}" ${ink}${this._alpha("fill")}${rule === "evenodd" ? ' data-pf-rule="evenodd"' : ""}${tf}/>`, tf ? null : this.box);
    }
    stroke(p) {
      const [d, tf] = this._own(p);
      if (!d || !this.lineWidth || this.strokeStyle === "transparent" || !this.globalAlpha) return;
      const z = tf ? 1 : this._zoom(), ink = this._ink("stroke", this.strokeStyle), w = this.lineWidth * z;
      const dash = this._dash.length ? ` data-pf-dash="${this._dash.map((v) => short(v * z)).join(" ")}" data-pf-slide="${short(this.lineDashOffset * z)}"` : "";
      this._add(`<path d="${d}" fill="none" ${ink} stroke-width="${short(w)}"${this.lineCap === "round" || this.lineJoin === "round" && this.lineCap !== "square" ? ' stroke-linecap="round"' : ""}${this._alpha("stroke")}${dash}${tf}/>`, tf || !this.box ? null : [this.box[0] - w / 2, this.box[1] - w / 2, this.box[2] + w / 2, this.box[3] + w / 2]);
    }
    _with(f, use) { const o = [this.d, this.start, this.at, this.box]; this.beginPath(); f(); const b = this.box; use(b); [this.d, this.start, this.at, this.box] = o; }
    fillRect(x, y, w, h) { this._with(() => this.rect(x, y, w, h), (b) => { if (b && this._all(b) && !this.clips.length && typeof this.fillStyle === "string" && this.globalAlpha === 1 && this.globalCompositeOperation === "source-over" && /^(#(\w{3}|\w{6})|[a-z]+|rgb\([^\/,]+,[^\/,]+,[^\/,]+\)|rgba\([^,]+,[^,]+,[^,]+,\s*1(\.0*)?\))$/i.test(this.fillStyle) && this.fillStyle !== "transparent") this.items = []; this.fill(); }); }
    strokeRect(x, y, w, h) { this._with(() => this.rect(x, y, w, h), () => this.stroke()); }
    _all(b) { return b[0] <= 0.5 && b[1] <= 0.5 && b[2] >= this.canvas.width - 0.5 && b[3] >= this.canvas.height - 0.5; }
    clearRect(x, y, w, h) {
      this._with(() => this.rect(x, y, w, h), (b) => {
        if (!b || !this.items.length) return;
        if (this._all(b)) { this.items = []; mark(this.canvas); return; }
        const out = this.items.filter((i) => !i.box || i.box[0] < b[2] && i.box[2] > b[0] && i.box[1] < b[3] && i.box[3] > b[1]);
        if (out.some((i) => !i.box || i.box[0] < b[0] - 1 || i.box[1] < b[1] - 1 || i.box[2] > b[2] + 1 || i.box[3] > b[3] + 1)) no("clearRect() that cuts through a shape", "Clear the whole canvas with clearRect(0, 0, width, height) and draw it again, or use a second <canvas>");
        if (out.length) { this.items = this.items.filter((i) => !out.includes(i)); mark(this.canvas); }
      });
    }
    clip(p, rule) {
      if (typeof p === "string") p = null;
      const [d, tf] = this._own(p);
      if (!tf && this.box && this._all(this.box) && /^M[^MLCQ]*L[^L]*L[^L]*L[^L]*Z$/.test(d)) return;
      this.clips = [...this.clips, named((id) => `<clipPath id="${id}"><path d="${d || "M0 0"}"${tf}/></clipPath>`)];
    }
    _word(v, x, y, most, kind) {
      v = String(v).replace(/\s+/g, " ");
      if (!v.trim() || !Number.isFinite(x + y)) return;
      const f = this._face(), w = wide(v.trim(), f), a = { center: "middle", right: "end", end: "end" }[this.textAlign] || "start";
      const down = { top: 0.73, hanging: 0.73, bottom: -0.2, ideographic: -0.2 }[this.textBaseline] || 0, k = most && w > most ? most / w : 1;
      let m = mul(this._m, [k, 0, 0, 1, x, y + down * f.size]);
      const ink = this._ink(kind, kind === "fill" ? this.fillStyle : this.strokeStyle);
      const at = m[1] === 0 && m[2] === 0 && m[0] === 1 && m[3] === 1 ? `x="${short(m[4])}" y="${short(m[5])}"` : `x="0" y="0" transform="matrix(${m.map(short).join(" ")})"`;
      const left = a === "middle" ? -w / 2 : a === "end" ? -w : 0, box = m[1] || m[2] ? null : [m[4] + left * m[0], m[5] - f.size * m[3], m[4] + (left + w) * m[0], m[5] + f.size * 0.3 * m[3]];
      this._add(`<text ${at} font-size="${short(f.size)}" font-family="${quoted(f.family)}" font-weight="${f.weight}" text-anchor="${a}"${this.textBaseline === "middle" ? ' dominant-baseline="middle"' : ""}${f.italic ? ' style="font-style: italic"' : ""} ${kind === "stroke" ? `fill="none" stroke-width="${short(this.lineWidth)}" ` : ""}${ink}${this._alpha(kind)}>${v.replace(/&/g, "&amp;").replace(/</g, "&lt;")}</text>`, box);
    }
    fillText(v, x, y, most) { this._word(v, x, y, most, "fill"); }
    strokeText(v, x, y, most) { this._word(v, x, y, most, "stroke"); }
    _face() { return { ...fontOf(this.font), lang: this.lang === "inherit" ? "" : String(this.lang) }; }
    measureText(v) { const f = this._face(), w = wide(String(v), f), up = { top: 0, hanging: 0, middle: 0.5, bottom: 0.93 }[this.textBaseline] ?? 0.73, a = { center: 0.5, right: 1, end: 1 }[this.textAlign] ?? 0; return { get ink() { return inked(String(v), f); }, width: w, actualBoundingBoxLeft: w * a, actualBoundingBoxRight: w * (1 - a), actualBoundingBoxAscent: f.size * up, actualBoundingBoxDescent: f.size * (0.93 - up), fontBoundingBoxAscent: f.size * 0.93, fontBoundingBoxDescent: f.size * 0.24, emHeightAscent: f.size * 0.8, emHeightDescent: f.size * 0.2 }; }
    drawImage(src, ...n) {
      const from = src?.getContext && src._2d;
      if (!from || n.length === 8) no("drawImage()", "Put an <img> beside the canvas and move it with a transform. drawImage works with another canvas, whole");
      const [x, y, w = src.width, h = src.height] = n;
      const m = mul(this._m, [w / src.width, 0, 0, h / src.height, x, y]);
      if (from.items.length) this._add(`<g transform="matrix(${m.map(short).join(" ")})">${from.list().join("")}</g>`, null);
    }
    list() { return this.items.map((i) => i.clips.map((c) => `<g clip-path="url(#${c})">`).join("") + i.svg + "</g>".repeat(i.clips.length)); }
  }
  globalThis.CanvasRenderingContext2D = CanvasRenderingContext2D;
  globalThis.CanvasGradient = Shade;
  globalThis.CanvasPattern = class {};
  return class HTMLCanvasElement extends HTMLElement {
    getContext(kind) {
      if (kind !== "2d") no(`canvas.getContext("${kind}")`, "Only \"2d\" works here. For 3D write a <world> in the film");
      return this._2d ||= new CanvasRenderingContext2D(this);
    }
    get width() { return Math.floor(+(this.getAttribute("width") ?? 300)) || 0; } set width(v) { this.setAttribute("width", Math.floor(+v) || 0); this._2d?.reset(); }
    get height() { return Math.floor(+(this.getAttribute("height") ?? 150)) || 0; } set height(v) { this.setAttribute("height", Math.floor(+v) || 0); this._2d?.reset(); }
    toDataURL() { no("canvas.toDataURL()", "Show the <canvas> itself"); }
    toBlob() { no("canvas.toBlob()", "Show the <canvas> itself"); }
    paint() { return this._2d ? this._2d.list() : []; }
    defs() { return [...defs.values()].join(""); }
  };
};
