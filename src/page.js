(() => {
const SVG = "http://www.w3.org/2000/svg", HTML = "http://www.w3.org/1999/xhtml", XLINK = "http://www.w3.org/1999/xlink";
const VOID = new Set(["img", "br", "hr", "input", "meta", "link", "source", "col", "wbr"]);
const INLINE = new Set(["s", "del", "span", "b", "strong", "em", "i", "a", "br", "u", "mark", "small", "code", "kbd", "q", "time", "cite", "abbr", "sub", "sup"]);
const QUIET = new Set(["script", "style", "title", "desc", "defs", "metadata", "head", "meta", "link", "template"]);
const SHAPE = new Set(["cx", "cy", "r", "rx", "ry", "x", "y", "width", "height", "x1", "y1", "x2", "y2", "d", "points", "transform", "opacity", "stroke-width", "fill-opacity", "stroke-opacity", "fill", "stroke", "stroke-dasharray", "stroke-dashoffset"]);
const PAINT = ["fill", "stroke", "opacity", "stroke-width", "fill-opacity", "stroke-opacity", "stroke-dasharray", "stroke-dashoffset", "fill-rule", "stroke-linecap", "stroke-linejoin"];
const PLAIN = new Set(["opacity", "z-index", "font-weight", "line-height", "flex", "flex-grow", "flex-shrink", "order", "zoom", "stroke-width", "fill-opacity", "stroke-opacity", "stroke-dashoffset", "stroke-dasharray", "scale", "rotate", "draw", "orphans"]);
const PASS = new Set(["color", "font", "font-size", "font-family", "font-weight", "font-style", "font-variant-numeric", "letter-spacing", "line-height", "text-align", "text-transform", "white-space", "text-wrap", "visibility"]);
const DROP = new Set(["touch-callout", "tap-highlight-color", "will-change", "backface-visibility", "pointer-events", "user-select", "cursor", "touch-action", "outline", "outline-offset", "perspective", "perspective-origin", "transform-style", "transform-box", "content-visibility", "contain", "scrollbar-width", "text-rendering", "shape-rendering", "vector-effect", "overflow-wrap", "word-break", "hyphens", "font-kerning", "tab-size", "direction", "unicode-bidi", "list-style", "text-indent", "font-synthesis", "image-rendering", "isolation", "overflow-x", "overflow-y", "caret-color", "appearance", "resize", "transition", "transition-property", "transition-duration", "transition-delay", "transition-timing-function", "font-variant", "font-stretch", "font-feature-settings", "vertical-align", "text-size-adjust", "tap-highlight-color"]);
const G = globalThis, call = G.__native;
const Real = Object.getPrototypeOf(Date);
let clock = 0, owner = null, current = null, film = null, version = 1, uids = 0, body = null, head = null, holder = null, paused = null;
let size = [1080, 1920], fps = 30, total = 0, scenes = [], frame = 0, inlineRules = null, sheetSeen = -1;
const heads = { title: "" };
const misses = [];
const kebab = (k) => k.startsWith("--") ? k : k === "cssFloat" ? "float" : k.replace(/^(webkit|moz|ms)(?=[A-Z])/, "-$1").replace(/[A-Z]/g, (c) => "-" + c.toLowerCase()).replace(/^-(webkit|moz|ms|o)-(?!background-clip|text-fill-color|text-stroke)/, "");
const num = (v) => { const n = parseFloat(v); return Number.isFinite(n) ? n : 0; };
const short = (n) => { const s = String(Math.round(n * 1e4) / 1e4); return s === "-0" ? "0" : s; };
class PageError extends Error { constructor(m) { super(m); this.name = "PageError"; } }
const no = (what, way) => { throw new PageError(`${what} is not in the film's page. ${way}`); };
const live = (n) => { for (; n; n = n.parentNode) if (n === holder) return true; return false; };

const ghost = new Proxy(Object.create(Object.prototype), {
  get(t, k, r) {
    if (typeof k === "string" && !(k in Object.prototype) && !k.startsWith("_") && k !== "then" && k !== "toJSON") { misses.push([k, r]); if (misses.length > 60) misses.splice(0, 40); }
    return Reflect.get(Object.prototype, k, r);
  },
  has: (t, k) => k in Object.prototype,
});

class EventTarget {
  addEventListener(kind, f, o) {
    if (!f) return;
    const all = (this._on ||= {})[kind] ||= [];
    if (!all.some((x) => x.f === f)) all.push({ f, once: !!(o && o.once) });
    if ((kind === "load" || kind === "DOMContentLoaded") && (this === G || this === document)) wait(() => { this.removeEventListener(kind, f); run(f, this, new Event(kind)); }, 0.001);
  }
  removeEventListener(kind, f) { if (this._on?.[kind]) this._on[kind] = this._on[kind].filter((x) => x.f !== f); }
  dispatchEvent(e) {
    e.target ||= this;
    for (let n = this; n; n = e.bubbles ? n.parentNode : null) {
      e.currentTarget = n;
      const own = n["on" + e.type];
      if (typeof own === "function") own.call(n, e);
      for (const x of [...(n._on?.[e.type] || [])]) { if (x.once) n.removeEventListener(e.type, x.f); run(x.f, n, e); if (e._halt) return !e.defaultPrevented; }
      if (e._stop) break;
    }
    return !e.defaultPrevented;
  }
}
Object.setPrototypeOf(EventTarget.prototype, ghost);
const run = (f, on, e) => typeof f === "function" ? f.call(on, e) : f.handleEvent(e);
class Event {
  constructor(type, o = {}) { this.type = type; this.bubbles = !!o.bubbles; this.cancelable = !!o.cancelable; this.defaultPrevented = false; this.target = null; this.timeStamp = clock; this.detail = o.detail; }
  preventDefault() { this.defaultPrevented = true; }
  stopPropagation() { this._stop = true; }
  stopImmediatePropagation() { this._stop = this._halt = true; }
}

const NAMED = { amp: "&", lt: "<", gt: ">", quot: '"', apos: "'", nbsp: "\u00a0", copy: "©", reg: "®", trade: "™", hellip: "…", mdash: "—", ndash: "–", lsquo: "‘", rsquo: "’", ldquo: "“", rdquo: "”", bull: "•", middot: "·", times: "×", divide: "÷", deg: "°", plusmn: "±", larr: "←", rarr: "→", uarr: "↑", darr: "↓", euro: "€", pound: "£", yen: "¥", cent: "¢", sect: "§", laquo: "«", raquo: "»", frac12: "½", infin: "∞", minus: "−", check: "✓", star: "☆", hearts: "♥" };
const decode = (s) => s.includes("&") ? s.replace(/&(#x?[0-9a-f]+|[a-z0-9]+);/gi, (all, n) => n[0] === "#" ? String.fromCodePoint(/^#x/i.test(n) ? parseInt(n.slice(2), 16) : +n.slice(1)) : NAMED[n] ?? all) : s;
const words = (s) => s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
const quoted = (s) => String(s).replace(/&/g, "&amp;").replace(/"/g, "&quot;").replace(/</g, "&lt;");

const mark = (n) => { version++; n.self = true; for (let p = n.parentNode; p && !p.below; p = p.parentNode) p.below = true; };
const settled = Promise.resolve(), later = settled.then, soon = (f) => { later.call(settled, f); };
const watchers = [];
const told = (kind, target, more) => {
  for (const w of watchers) for (const [on, o] of w._on) {
    if (!(kind === "childList" ? o.childList : kind === "attributes" ? o.attributes || o.attributeFilter : o.characterData)) continue;
    if (o.attributeFilter && kind === "attributes" && !o.attributeFilter.includes(more.attributeName)) continue;
    let n = target; while (n && n !== on && o.subtree) n = n.parentNode;
    if (n !== on) continue;
    if (!w._got.length) { const who = owner; soon(() => { const all = w.takeRecords(); if (!all.length) return; const was = owner; owner = who; try { w._f.call(w, all, w); } finally { owner = was; } }); }
    w._got.push({ type: kind, target, addedNodes: [], removedNodes: [], attributeName: null, ...more });
  }
};
class MutationObserver {
  constructor(f) { this._f = f; this._on = []; this._got = []; }
  observe(n, o = {}) { this._on = this._on.filter((x) => x[0] !== n); this._on.push([n, o]); if (!watchers.includes(this)) watchers.push(this); }
  disconnect() { this._on = []; this._got = []; const i = watchers.indexOf(this); if (i >= 0) watchers.splice(i, 1); }
  takeRecords() { return this._got.splice(0); }
}
const marks = (n) => { version++; n.list = true; mark(n); };
class Node extends EventTarget {
  constructor() { super(); this.parentNode = null; this.childNodes = []; this.self = true; this.list = true; this.below = false; this.rec = null; }
  get ownerDocument() { return document; }
  get parentElement() { return this.parentNode?.nodeType === 1 ? this.parentNode : null; }
  get firstChild() { return this.childNodes[0] ?? null; }
  get lastChild() { return this.childNodes[this.childNodes.length - 1] ?? null; }
  get nextSibling() { const k = this.parentNode?.childNodes; return k ? k[k.indexOf(this) + 1] ?? null : null; }
  get previousSibling() { const k = this.parentNode?.childNodes; return k ? k[k.indexOf(this) - 1] ?? null : null; }
  get isConnected() { return live(this); }
  hasChildNodes() { return this.childNodes.length > 0; }
  getRootNode() { let n = this; while (n.parentNode) n = n.parentNode; return n === holder ? document : n; }
  contains(x) { for (; x; x = x.parentNode) if (x === this || this === document && x === holder) return true; return false; }
  compareDocumentPosition(x) {
    if (x === this) return 0;
    if (this.contains(x)) return 20;
    if (x.contains(this)) return 10;
    const way = (n) => { const w = []; for (; n; n = n.parentNode) w.unshift(n); return w; };
    const a = way(this), b = way(x);
    if (a[0] !== b[0]) return 1;
    let i = 0;
    while (a[i] === b[i]) i++;
    const k = a[i - 1].childNodes;
    return k.indexOf(a[i]) < k.indexOf(b[i]) ? 4 : 2;
  }
  insertBefore(n, at) {
    if (!(n instanceof Node)) throw new TypeError(`insertBefore needs a node, not ${n}`);
    if (n.nodeType === 11) { for (const c of [...n.childNodes]) this.insertBefore(c, at); return n; }
    if (n === at) return n;
    if (n.contains(this)) throw new Error("a node can't be put inside itself");
    n.remove();
    if (at) { const i = this.childNodes.indexOf(at); if (i < 0) throw new Error("insertBefore: the second node is not a child of this one"); this.childNodes.splice(i, 0, n); }
    else this.childNodes.push(n);
    n.parentNode = this;
    marks(this);
    if (watchers.length) told("childList", this, { addedNodes: [n] });
    return n;
  }
  appendChild(n) { return this.insertBefore(n, null); }
  removeChild(n) { if (n?.parentNode !== this) throw new Error("removeChild: that node is not a child of this one"); n.remove(); return n; }
  replaceChild(n, old) { this.insertBefore(n, old); return this.removeChild(old); }
  remove() { const p = this.parentNode; if (!p) return; const i = p.childNodes.indexOf(this); if (i >= 0) p.childNodes.splice(i, 1); marks(p); this.parentNode = null; if (watchers.length) told("childList", p, { removedNodes: [this] }); }
  append(...all) { for (const x of all) this.appendChild(x instanceof Node ? x : new Text(x)); }
  prepend(...all) { const at = this.firstChild; for (const x of all) this.insertBefore(x instanceof Node ? x : new Text(x), at); }
  before(...all) { for (const x of all) this.parentNode.insertBefore(x instanceof Node ? x : new Text(x), this); }
  after(...all) { const at = this.nextSibling; for (const x of all) this.parentNode.insertBefore(x instanceof Node ? x : new Text(x), at); }
  replaceWith(...all) { const p = this.parentNode, at = this.nextSibling; this.remove(); for (const x of all) p?.insertBefore(x instanceof Node ? x : new Text(x), at); }
  replaceChildren(...all) { this.textContent = ""; this.append(...all); }
  get textContent() { return this.childNodes.map((c) => c.nodeType === 8 ? "" : c.textContent).join(""); }
  set textContent(v) { for (const c of this.childNodes) c.parentNode = null; this.childNodes = []; marks(this); if (v != null && v !== "") this.appendChild(new Text(v)); }
  get nodeValue() { return null; }
  normalize() { for (let i = 0; i < this.childNodes.length; i++) { const c = this.childNodes[i], n = this.childNodes[i + 1]; if (c.nodeType === 3 && n?.nodeType === 3) { c.data += n.data; n.remove(); i--; } else c.normalize?.(); } }
  cloneNode(deep) {
    const c = this.copy();
    if (deep) for (const k of this.childNodes) c.appendChild(k.cloneNode(true));
    return c;
  }
}
Object.assign(Node, { ELEMENT_NODE: 1, TEXT_NODE: 3, COMMENT_NODE: 8, DOCUMENT_NODE: 9, DOCUMENT_FRAGMENT_NODE: 11 });
Object.assign(Node.prototype, { ELEMENT_NODE: 1, TEXT_NODE: 3, COMMENT_NODE: 8, DOCUMENT_NODE: 9, DOCUMENT_FRAGMENT_NODE: 11 });
class CharacterData extends Node {
  constructor(v = "", raw) { super(); this._data = String(v); this.raw = raw; }
  get data() { return this._data; }
  set data(v) { v = String(v ?? ""); if (v === this._data) return; this._data = v; this.raw = undefined; if (this.parentNode) marks(this.parentNode); mark(this); if (watchers.length) told("characterData", this, {}); }
  get nodeValue() { return this._data; } set nodeValue(v) { this.data = v; }
  get textContent() { return this._data; } set textContent(v) { this.data = v; }
  get length() { return this._data.length; }
  appendData(v) { this.data += v; }
  splitText(i) { const t = new Text(this._data.slice(i)); this.data = this._data.slice(0, i); this.parentNode?.insertBefore(t, this.nextSibling); return t; }
}
class Text extends CharacterData { get nodeType() { return 3; } get nodeName() { return "#text"; } get wholeText() { return this._data; } copy() { return new Text(this._data); } }
class Comment extends CharacterData { get nodeType() { return 8; } get nodeName() { return "#comment"; } copy() { return new Comment(this._data); } }
class DocumentFragment extends Node { get nodeType() { return 11; } get nodeName() { return "#document-fragment"; } querySelector(s) { return find(this, s, true)[0] ?? null; } querySelectorAll(s) { return list(find(this, s)); } get children() { return list(this.childNodes.filter((c) => c.nodeType === 1)); } get firstElementChild() { return this.children[0] ?? null; } get lastElementChild() { return this.children.at(-1) ?? null; } getElementById(id) { return find(this, `#${id}`, true)[0] ?? null; } copy() { return new DocumentFragment(); } }

const splitCss = (s, by) => { const out = []; let deep = 0, q = "", from = 0; for (let i = 0; i < s.length; i++) { const c = s[i]; if (q) { if (c === q) q = ""; } else if (c === '"' || c === "'") q = c; else if (c === "(") deep++; else if (c === ")") deep--; else if (c === by && !deep) { out.push(s.slice(from, i)); from = i + 1; } } out.push(s.slice(from)); return out; };
const readCss = (s) => { const m = new Map(); for (const d of splitCss(s.replace(/\/\*[\s\S]*?\*\//g, ""), ";")) { const i = d.indexOf(":"); if (i > 0) { const k = kebab(d.slice(0, i).trim()); m.delete(k); m.set(k, d.slice(i + 1).trim()); } } return m; };
const LONG = /^(width|height|left|top|right|bottom|margin|padding|font-size|min-|max-|border-(radius|width)|gap|letter-spacing)/;
class Decl {
  constructor(el) { Object.defineProperty(this, "_el", { value: el }); Object.defineProperty(this, "_map", { value: new Map(), writable: true }); }
  _put(k, v) {
    v = v == null ? "" : String(v).trim();
    if (v !== "" && LONG.test(k) && /^-?[\d.]+(e-?\d+)?$/.test(v) && +v !== 0) return;
    if (/NaN|undefined|Infinity/.test(v)) return;
    const had = this._map.get(k);
    if (v === "") { if (had === undefined) return; this._map.delete(k); } else { if (had === v) return; this._map.set(k, v); }
    this._el.attrs.set("style", null);
    this._el.restyled = true;
    mark(this._el);
  }
  getPropertyValue(k) { return this._map.get(kebab(k)) ?? ""; }
  getPropertyPriority() { return ""; }
  setProperty(k, v) { this._put(kebab(k), v == null ? "" : String(v).replace(/\s*!important$/, "")); }
  removeProperty(k) { const v = this.getPropertyValue(k); this._put(kebab(k), ""); return v; }
  item(i) { return [...this._map.keys()][i] ?? ""; }
  get length() { return this._map.size; }
  get cssText() { return [...this._map].map(([k, v]) => `${k}: ${v};`).join(" "); }
  set cssText(v) { this._map = readCss(String(v ?? "")); this._el.attrs.set("style", null); this._el.restyled = true; mark(this._el); }
}
const styled = {
  get(t, k) { if (typeof k === "symbol" || k in t) return Reflect.get(t, k, t); if (/^\d+$/.test(k)) return t.item(+k); return t._map.get(kebab(k)) ?? ""; },
  set(t, k, v) { if (k === "cssText" || k === "_map") t[k] = v; else t._put(kebab(k), v); return true; },
  has(t, k) { return typeof k === "string" && (k in t || !/^(webkit|moz|ms|o)[A-Z]|^(Webkit|Moz|Ms|O)[A-Z]/.test(k)); },
};

class Names {
  constructor(el) { this._el = el; }
  _all() { return (this._el.getAttribute("class") || "").split(/\s+/).filter(Boolean); }
  _set(a) { this._el.setAttribute("class", a.join(" ")); }
  contains(c) { return this._all().includes(c); }
  add(...c) { const a = this._all(), b = c.filter((x) => x && !a.includes(x)); if (b.length) this._set([...a, ...b]); }
  remove(...c) { const a = this._all(), b = a.filter((x) => !c.includes(x)); if (b.length !== a.length) this._set(b); }
  toggle(c, on) { const has = this.contains(c), want = on === undefined ? !has : !!on; if (want !== has) want ? this.add(c) : this.remove(c); return want; }
  replace(a, b) { if (!this.contains(a)) return false; this._set(this._all().map((x) => x === a ? b : x)); return true; }
  item(i) { return this._all()[i] ?? null; }
  get length() { return this._all().length; }
  get value() { return this._el.getAttribute("class") || ""; } set value(v) { this._el.setAttribute("class", v); }
  forEach(f) { this._all().forEach(f); }
  [Symbol.iterator]() { return this._all()[Symbol.iterator](); }
  toString() { return this.value; }
}

const list = (a) => { a.item = (i) => a[i] ?? null; a.namedItem = (n) => a.find((x) => x.id === n) ?? null; return a; };
class Element extends Node {
  constructor(tag, ns) { super(); this.localName = tag; this.namespaceURI = ns; this.attrs = new Map(); this.restyled = false; this._style = null; }
  get nodeType() { return 1; }
  get tagName() { return this.namespaceURI === HTML ? this.localName.toUpperCase() : this.localName; }
  get nodeName() { return this.tagName; }
  get prefix() { return null; }
  copy() { const c = make(this.localName, this.namespaceURI); for (const k of this.attrs.keys()) c.setAttribute(k, this.getAttribute(k)); return c; }
  get style() { if (!this._style) { const d = new Decl(this); d._map = readCss(this.attrs.get("style") || ""); this._style = new Proxy(d, styled); this._decl = d; } return this._style; }
  set style(v) { this.style.cssText = v; }
  _key(k) { k = String(k); if (this.attrs.has(k)) return k; const low = k.toLowerCase(); if (this.namespaceURI === HTML) { if (this.attrs.has(low)) return low; } for (const x of this.attrs.keys()) if (x.toLowerCase() === low) return x; return this.namespaceURI === HTML && !/[A-Z]/.test(this.localName) && low !== "viewbox" ? low : k; }
  getAttribute(k) { k = this._key(k); if (k === "style") { if (!this.attrs.has(k)) return null; const v = this.attrs.get(k); if (v !== null) return v; const s = this._decl.cssText; this.attrs.set(k, s); return s; } return this.attrs.get(k) ?? null; }
  setAttribute(k, v) {
    k = this._key(k); v = String(v);
    if (/^on[a-z]/.test(k) && !/^(return;?)?$/.test(v)) no(`the attribute ${k}`, "Nobody clicks in a film: start it by time, with a timer or a scene script");
    if (this.attrs.get(k) === v) return;
    this.attrs.set(k, v);
    this.touched = true;
    if (k === "style") { if (this._decl) this._decl._map = readCss(v); this.restyled = true; }
    if (k === "id" || k === "class") version++;
    mark(this);
    if (watchers.length) told("attributes", this, { attributeName: k });
    if (k === "src") this.fetched?.();
  }
  removeAttribute(k) { k = this._key(k); if (!this.attrs.has(k)) return; this.attrs.delete(k); if (k === "style") { if (this._decl) this._decl._map = new Map(); this.restyled = true; } mark(this); }
  hasAttribute(k) { return this.attrs.has(this._key(k)); }
  hasAttributes() { return this.attrs.size > 0; }
  toggleAttribute(k, on) { const want = on === undefined ? !this.hasAttribute(k) : on; want ? this.setAttribute(k, "") : this.removeAttribute(k); return want; }
  getAttributeNames() { return [...this.attrs.keys()]; }
  setAttributeNS(ns, k, v) { this.setAttribute(ns === XLINK && !k.includes(":") ? "xlink:" + k : k, v); }
  getAttributeNS(ns, k) { return this.getAttribute(k) ?? (ns === XLINK ? this.getAttribute("xlink:" + k) : null); }
  removeAttributeNS(ns, k) { this.removeAttribute(k); }
  hasAttributeNS(ns, k) { return this.hasAttribute(k); }
  get attributes() { return list([...this.attrs.keys()].map((k) => ({ name: k, localName: k, nodeName: k, value: this.getAttribute(k), nodeValue: this.getAttribute(k), specified: true }))); }
  get id() { return this.getAttribute("id") || ""; } set id(v) { this.setAttribute("id", v); }
  get className() { return this.namespaceURI === SVG ? { baseVal: this.getAttribute("class") || "", toString: () => this.getAttribute("class") || "" } : this.getAttribute("class") || ""; }
  set className(v) { this.setAttribute("class", v); }
  get classList() { return this._names ||= new Names(this); }
  get dataset() { return this._data ||= new Proxy({}, { get: (t, k) => typeof k === "string" ? this.getAttribute("data-" + kebab(k)) ?? undefined : undefined, set: (t, k, v) => (this.setAttribute("data-" + kebab(k), v), true), has: (t, k) => this.hasAttribute("data-" + kebab(k)), deleteProperty: (t, k) => (this.removeAttribute("data-" + kebab(k)), true), ownKeys: () => [...this.attrs.keys()].filter((k) => k.startsWith("data-")).map((k) => k.slice(5).replace(/-(.)/g, (a, c) => c.toUpperCase())), getOwnPropertyDescriptor: (t, k) => ({ value: this.getAttribute("data-" + kebab(k)), enumerable: true, configurable: true }) }); }
  get children() { return list(this.childNodes.filter((c) => c.nodeType === 1)); }
  get childElementCount() { return this.children.length; }
  get firstElementChild() { return this.children[0] ?? null; }
  get lastElementChild() { return this.children[this.children.length - 1] ?? null; }
  get nextElementSibling() { let n = this.nextSibling; while (n && n.nodeType !== 1) n = n.nextSibling; return n; }
  get previousElementSibling() { let n = this.previousSibling; while (n && n.nodeType !== 1) n = n.previousSibling; return n; }
  get innerHTML() { return this.childNodes.map(write).join(""); }
  set innerHTML(v) { this.textContent = ""; for (const n of parse(String(v), this.namespaceURI, this)) this.appendChild(n); }
  get outerHTML() { return write(this); }
  set outerHTML(v) { this.replaceWith(...parse(String(v), this.parentNode.namespaceURI, this.parentNode)); }
  get innerText() { return this.textContent; } set innerText(v) { this.textContent = v; }
  insertAdjacentHTML(where, v) { this._beside(where, parse(String(v), this.namespaceURI, this)); }
  insertAdjacentElement(where, n) { this._beside(where, [n]); return n; }
  insertAdjacentText(where, v) { this._beside(where, [new Text(v)]); }
  _beside(where, all) { where = where.toLowerCase(); if (where === "beforebegin") this.before(...all); else if (where === "afterbegin") this.prepend(...all); else if (where === "beforeend") this.append(...all); else this.after(...all); }
  querySelector(s) { return find(this, s, true)[0] ?? null; }
  querySelectorAll(s) { return list(find(this, s)); }
  getElementsByTagName(s) { return list(find(this, s)); }
  getElementsByClassName(s) { return list(find(this, s.trim().split(/\s+/).map((c) => "." + G.CSS.escape(c)).join(""))); }
  matches(s) { return select(s).some((c) => fits(this, c)); }
  webkitMatchesSelector(s) { return this.matches(s); }
  closest(s) { const all = select(s); for (let n = this; n && n.nodeType === 1; n = n.parentNode) if (all.some((c) => fits(n, c))) return n; return null; }
  getBoundingClientRect() { const [x, y, w, h] = seen(this); return { x, y, width: w, height: h, left: x, top: y, right: x + w, bottom: y + h, toJSON() { return { x, y, width: w, height: h }; } }; }
  getClientRects() { return list([this.getBoundingClientRect()]); }
  get offsetWidth() { return Math.round(box(this)[2]); }
  get offsetHeight() { return Math.round(box(this)[3]); }
  get offsetLeft() { return Math.round(box(this)[0] - (this.offsetParent ? box(this.offsetParent)[0] : 0)); }
  get offsetTop() { return Math.round(box(this)[1] - (this.offsetParent ? box(this.offsetParent)[1] : 0)); }
  get offsetParent() { let p = this.parentElement; while (p && p.localName !== "scene" && p !== film && !/relative|absolute/.test(value(p, "position") || "")) p = p.parentElement; return p; }
  get clientWidth() { return this === film ? size[0] : this.offsetWidth; } get clientHeight() { return this === film ? size[1] : this.offsetHeight; }
  get clientLeft() { return 0; } get clientTop() { return 0; }
  get scrollWidth() { return this.offsetWidth; } get scrollHeight() { return this.offsetHeight; }
  get scrollTop() { return 0; } set scrollTop(v) {} get scrollLeft() { return 0; } set scrollLeft(v) {}
  scrollTo() { no("scrollTo()", "Move the content instead: a transform, or <camera>"); }
  scrollIntoView() { no("scrollIntoView()", "Move the content instead: a transform, or <camera>"); }
  focus() {} blur() {} setPointerCapture() {} releasePointerCapture() {}
  click() { this.dispatchEvent(new Event("click", { bubbles: true })); }
  animate() { no("element.animate()", "Use CSS @keyframes in the style, or a timeline library that sets styles itself (gsap, anime.js)"); }
  getAnimations() { return []; }
  attachShadow() { no("attachShadow()", "Build normal elements instead of a web component"); }
}
class HTMLElement extends Element {}
class SVGElement extends Element {
  get ownerSVGElement() { let n = this.parentNode; while (n && n.localName !== "svg") n = n.parentNode; return n ?? null; }
  get viewportElement() { return this.ownerSVGElement; }
  get href() { return { baseVal: this.getAttribute("href") ?? this.getAttribute("xlink:href") ?? "" }; }
}
class SVGGraphicsElement extends SVGElement {
  getBBox() { const [x0, y0, x1, y1] = bounds(this) || [0, 0, 0, 0]; return { x: x0, y: y0, width: x1 - x0, height: y1 - y0 }; }
  getCTM() { let m = [1, 0, 0, 1, 0, 0]; for (let n = this; n && n.localName !== "svg"; n = n.parentNode) m = mul(turn(n), m); const s = this.localName === "svg" ? this : this.ownerSVGElement; return matrix(s ? mul(into(s, false), m) : m); }
  getScreenCTM() { let m = [1, 0, 0, 1, 0, 0]; for (let n = this; n && n.localName !== "svg"; n = n.parentNode) m = mul(turn(n), m); const s = this.localName === "svg" ? this : this.ownerSVGElement; return matrix(s ? mul(into(s, true), m) : m); }
  get transform() { const el = this; return { baseVal: { get numberOfItems() { return el.getAttribute("transform") ? 1 : 0; }, get length() { return this.numberOfItems; }, getItem: () => ({ matrix: matrix(turn(el)), type: 1 }), consolidate: () => el.getAttribute("transform") ? { matrix: matrix(turn(el)), type: 1 } : null, clear: () => el.removeAttribute("transform"), appendItem: (i) => { const m = i.matrix; el.setAttribute("transform", `${el.getAttribute("transform") || ""} matrix(${m.a},${m.b},${m.c},${m.d},${m.e},${m.f})`.trim()); return i; } } }; }
}
class SVGGeometryElement extends SVGGraphicsElement {
  getTotalLength() { return +call("length", outline(this), "0"); }
  getPointAtLength(at) { const [x, y] = call("point", outline(this), String(at)).split(" ").map(Number); return { x, y }; }
}
class SVGPathElement extends SVGGeometryElement {}
class SVGTextElement extends SVGGraphicsElement {
  getComputedTextLength() { return wide(this.textContent.replace(/\s+/g, " ").trim(), face(this)); }
  getSubStringLength(a, n) { return wide(this.textContent.slice(a, a + n), face(this)); }
  getNumberOfChars() { return this.textContent.length; }
}
class SVGSVGElement extends SVGGraphicsElement {
  createSVGPoint() { return { x: 0, y: 0, matrixTransform(m) { return { x: this.x * m.a + this.y * m.c + m.e, y: this.x * m.b + this.y * m.d + m.f }; } }; }
  createSVGMatrix() { return matrix([1, 0, 0, 1, 0, 0]); }
  createSVGTransform() { return { matrix: matrix([1, 0, 0, 1, 0, 0]), type: 1, setMatrix(m) { this.matrix = m; }, setTranslate(x, y) { this.matrix = matrix([1, 0, 0, 1, x, y]); } }; }
  createSVGTransformFromMatrix(m) { return { matrix: m, type: 1 }; }
  get viewBox() { const v = view(this); return { baseVal: { x: v[0], y: v[1], width: v[2], height: v[3] } }; }
  suspendRedraw() {} unsuspendRedraw() {} pauseAnimations() {}
}
class HTMLImageElement extends HTMLElement {
  fetched() { this._size = null; const src = this.getAttribute("src"); if (!src) return; if (src.startsWith("data:")) no("an image from a data: address", "Save the picture as a file next to the film"); try { this._size = call("image", src, "").split(" ").map(Number); } catch (e) { wait(() => this.onerror ? this.onerror(new Event("error")) : fail(e), 0); return; } wait(() => this.dispatchEvent(new Event("load")), 0); }
  get src() { return this.getAttribute("src") || ""; } set src(v) { this.setAttribute("src", v); }
  get naturalWidth() { return this._size?.[0] ?? 0; } get naturalHeight() { return this._size?.[1] ?? 0; }
  get width() { return num(this.getAttribute("width")) || this.naturalWidth; } set width(v) { this.setAttribute("width", v); }
  get height() { return num(this.getAttribute("height")) || this.naturalHeight; } set height(v) { this.setAttribute("height", v); }
  get complete() { return !!this._size; }
  decode() { return this._size ? Promise.resolve() : Promise.reject(new Error("the picture has no src")); }
}
class HTMLTemplateElement extends HTMLElement {
  get content() { return this._content ||= new DocumentFragment(); }
  get innerHTML() { return this.content.childNodes.map(write).join(""); }
  set innerHTML(v) { this._content = new DocumentFragment(); for (const n of parse(String(v), HTML, this)) this._content.appendChild(n); }
}
class HTMLStyleElement extends HTMLElement { get sheet() { return this._sheet ||= new Sheet(this); } }
class Sheet {
  constructor(el) { this.ownerNode = el; this.disabled = false; }
  get cssRules() { return blocks(this.ownerNode.textContent).map(([sel, css]) => ({ selectorText: sel, cssText: `${sel} { ${css} }`, style: readCss(css) })); }
  get rules() { return this.cssRules; }
  insertRule(r, i = 0) { const all = this.cssRules.map((x) => x.cssText); all.splice(i, 0, r); this.ownerNode.textContent = all.join("\n"); return i; }
  deleteRule(i) { const all = this.cssRules.map((x) => x.cssText); all.splice(i, 1); this.ownerNode.textContent = all.join("\n"); }
}
class Document extends Node {
  get nodeType() { return 9; } get nodeName() { return "#document"; }
  get documentElement() { return film; }
  get body() { return owner?.node ?? body ?? film; }
  get head() { return head; }
  get currentScript() { return current; }
  get readyState() { return clock > 0 ? "complete" : "loading"; }
  get hidden() { return false; } get visibilityState() { return "visible"; }
  get compatMode() { return "CSS1Compat"; } get contentType() { return "text/html"; } get characterSet() { return "UTF-8"; }
  get defaultView() { return G; } get activeElement() { return this.body; } get scrollingElement() { return film; }
  get title() { return heads.title; } set title(v) { heads.title = String(v); }
  get cookie() { return ""; } set cookie(v) {}
  get fonts() { return { ready: Promise.resolve(), load: () => Promise.resolve([]), check: () => true, addEventListener() {}, removeEventListener() {} }; }
  get styleSheets() { return list(find(holder, "style").map((s) => s.sheet)); }
  get implementation() { return { hasFeature: () => true, createHTMLDocument: () => { const root = make("html", HTML), h = make("head", HTML), b = make("body", HTML); root.append(h, b); return { nodeType: 9, documentElement: root, head: h, body: b, createElement: (t) => document.createElement(t), createTextNode: (t) => new Text(t), createDocumentFragment: () => new DocumentFragment() }; } }; }
  get childNodes() { return holder ? holder.childNodes : []; } set childNodes(v) {}
  get children() { return holder.childNodes.filter((c) => c.nodeType === 1); }
  createElement(tag) { return make(String(tag).toLowerCase(), HTML); }
  createElementNS(ns, tag) { return make(String(tag).replace(/^svg:/, ""), ns || HTML); }
  createTextNode(v) { return new Text(v); }
  createComment(v) { return new Comment(v); }
  createDocumentFragment() { return new DocumentFragment(); }
  createEvent() { const e = new Event(""); e.initEvent = (t, b) => { e.type = t; e.bubbles = b; }; e.initCustomEvent = (t, b, c, d) => { e.type = t; e.bubbles = b; e.detail = d; }; return e; }
  createRange() { return { setStart() {}, setEnd() {}, selectNode() {}, selectNodeContents() {}, collapse() {}, commonAncestorContainer: this.body, createContextualFragment: (v) => { const f = new DocumentFragment(); for (const n of parse(v, HTML, null)) f.appendChild(n); return f; }, getBoundingClientRect: () => no("Range.getBoundingClientRect()", "Measure an element: put the words in a <span style=\"display: inline-block\">") }; }
  createTreeWalker(root, what = -1) { const all = []; (function walk(n) { for (const c of n.childNodes) { if (what === -1 || what & (1 << (c.nodeType - 1))) all.push(c); walk(c); } })(root); let i = -1; return { root, currentNode: root, nextNode() { return i + 1 < all.length ? (this.currentNode = all[++i]) : null; } }; }
  importNode(n, deep) { return n.cloneNode(deep); }
  adoptNode(n) { n.remove(); return n; }
  getElementById(id) { return first(holder, (e) => e.attrs.get("id") === String(id)); }
  getElementsByTagName(s) { return list(find(holder, s)); }
  getElementsByClassName(s) { return list(find(holder, s.trim().split(/\s+/).map((c) => "." + G.CSS.escape(c)).join(""))); }
  getElementsByName(s) { return list(find(holder, `[name="${s}"]`)); }
  querySelector(s) { return find(holder, s, true)[0] ?? null; }
  querySelectorAll(s) { return list(find(holder, s)); }
  hasFocus() { return true; }
  write(v) { G.emit(v); }
  execCommand() { return false; }
  elementFromPoint() { return null; }
}
const first = (n, ok) => { for (const c of n.childNodes) if (c.nodeType === 1) { if (ok(c)) return c; const d = first(c, ok); if (d) return d; } return null; };
const GEOM = new Set(["circle", "ellipse", "rect", "line", "polyline", "polygon"]);
const NOT = { video: "Write <video src> in the film's markup, or give it to emit(`<video src=...>`) while the script runs", iframe: "Put the content in the film itself", audio: "Write <audio src> in the film's markup, or give it to emit(`<audio src=...>`) while the script runs", foreignobject: "Put the HTML beside the <svg>, not inside it" };
let given = false;
const make = (tag, ns) => {
  const low = tag.toLowerCase();
  if (NOT[low] && film?.ready && !(given && (low === "video" || low === "audio"))) no(`<${tag}> made by a script`, NOT[low]);
  if (low === "script" && film?.ready) no("a <script> made by a script", "Save the file next to the film and load it with <script src> in the film");
  if (low === "canvas") return new (HTMLCanvasElement())(tag, HTML);
  if (ns === SVG) return new (low === "path" ? SVGPathElement : GEOM.has(low) ? SVGGeometryElement : low === "svg" ? SVGSVGElement : low === "text" || low === "tspan" ? SVGTextElement : SVGGraphicsElement)(tag, ns);
  return new (low === "img" ? HTMLImageElement : low === "style" ? HTMLStyleElement : low === "template" ? HTMLTemplateElement : HTMLElement)(tag, ns);
};
let canvasClass = null;
const HTMLCanvasElement = () => canvasClass ||= G.__canvas ? G.__canvas({ HTMLElement, call, no, short, quoted, mark, wide, inked, matrix, image: HTMLImageElement, clock: () => frame }) : class extends HTMLElement { getContext() { no("canvas", "Draw with svg"); } };

function parse(s, ns, parent) {
  const top = new DocumentFragment(), open = [];
  let at = top, i = 0, space = ns || HTML;
  const spaceOf = () => at === top ? ns || HTML : at.namespaceURI === SVG && at.localName.toLowerCase() !== "foreignobject" ? SVG : HTML;
  const add = (n) => { n.parentNode = at; at.childNodes.push(n); };
  while (i < s.length) {
    const a = s.indexOf("<", i);
    if (a < 0 || a > i) { const raw = s.slice(i, a < 0 ? s.length : a); add(new Text(decode(raw), raw)); if (a < 0) break; i = a; }
    if (s.startsWith("<!--", i)) { const e = s.indexOf("-->", i); const raw = s.slice(i, e < 0 ? s.length : e + 3); add(new Comment(raw.slice(4, -3), raw)); i += raw.length; continue; }
    if (s[i + 1] === "!" || s[i + 1] === "?") { const e = s.indexOf(">", i); const raw = s.slice(i, e < 0 ? s.length : e + 1); add(new Comment("", raw)); i += raw.length; continue; }
    const shut = /^<\/([a-zA-Z][\w:-]*)\s*>/.exec(s.slice(i, i + 80));
    if (shut) {
      i += shut[0].length;
      const k = open.findLastIndex((n) => n.localName.toLowerCase() === shut[1].toLowerCase());
      if (k >= 0) { open.length = k; at = open[k - 1] ?? top; }
      continue;
    }
    if (!/[a-zA-Z]/.test(s[i + 1] || "")) { add(new Text("<", "&lt;")); i++; continue; }
    let e = i + 1, q = "";
    for (; e < s.length; e++) { const c = s[e]; if (q) { if (c === q) q = ""; } else if (c === '"' || c === "'") q = c; else if (c === ">") break; }
    const raw = s.slice(i, e + 1), body = raw.slice(1, -1), self = /\/\s*$/.test(body);
    const tag = /^[\w:-]+/.exec(body)[0], low = tag.toLowerCase();
    if (at !== top && ((low === "li" && at.localName === "li") || (at.localName === "p" && /^(p|div|h[1-6]|ul|ol|section|svg|scene)$/.test(low)))) { open.pop(); at = open[open.length - 1] ?? top; }
    const svg = low === "svg" || spaceOf() === SVG;
    const el = make(svg || /[A-Z]/.test(tag) && ns === SVG ? tag : low, svg ? SVG : HTML);
    const re = /([^\s=\/"'<>]+)(?:\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s"'>]+)))?/g;
    re.lastIndex = tag.length;
    for (let m; (m = re.exec(body));) if (!el.attrs.has(m[1])) el.attrs.set(m[1], decode(m[2] ?? m[3] ?? (m[4] === undefined ? "" : m[4].replace(/\/$/, ""))));
    el.raw = raw;
    if (parent && film?.ready && el.fetched && el.attrs.has("src")) el.fetched();
    add(el);
    i = e + 1;
    if (self || VOID.has(low)) { el.shut = self; continue; }
    if (low === "script" && !film) el.line = s.slice(0, i).split("\n").length;
    if (low === "script" || low === "style") { const z = s.toLowerCase().indexOf("</" + low, i), t = s.slice(i, z < 0 ? s.length : z); if (t) { const n = new Text(t, t); n.parentNode = el; el.childNodes.push(n); } i = z < 0 ? s.length : s.indexOf(">", z) + 1; continue; }
    open.push(el); at = el;
  }
  const out = top.childNodes;
  for (const n of out) n.parentNode = null;
  return out;
}
const filled = (el, inside) => VOID.has(el.localName) || el.shut && !inside ? el.raw : `${el.shut ? el.raw.replace(/\/\s*>$/, ">") : el.raw}${inside}</${el.localName}>`;
const write = (n) => {
  if (n.nodeType === 3) return n.raw ?? words(n._data);
  if (n.nodeType === 8) return "";
  if (n.nodeType === 11) return n.childNodes.map(write).join("");
  const a = [...n.attrs.keys()].map((k) => ` ${k}="${quoted(n.getAttribute(k))}"`).join("");
  return VOID.has(n.localName) ? `<${n.localName}${a}>` : `<${n.localName}${a}>${n.childNodes.map(write).join("")}</${n.localName}>`;
};

const cached = new Map();
const select = (text) => {
  text = String(text);
  let all = cached.get(text);
  if (all) return all;
  all = splitCss(text, ",").map((one) => {
    const parts = []; let rest = one.trim(), join = "";
    if (!rest) throw new PageError(`"${text}" is not a selector`);
    if (/^[>+~]/.test(rest)) { join = rest[0]; rest = rest.slice(1).trim(); parts.push({ join: "", test: [(e, s) => e === s] }); }
    while (rest) {
      const test = [];
      for (let m; rest && !/^[\s>+~]/.test(rest);) {
        if ((m = /^\*/.exec(rest))) {}
        else if ((m = /^#((?:\\.|[\w\u00a0-\uffff-])+)/.exec(rest))) { const v = m[1].replace(/\\(.)/g, "$1"); test.push((e) => e.attrs.get("id") === v); }
        else if ((m = /^\.((?:\\.|[\w\u00a0-\uffff-])+)/.exec(rest))) { const v = m[1].replace(/\\(.)/g, "$1"); test.push((e) => (e.attrs.get("class") || "").split(/\s+/).includes(v)); }
        else if ((m = /^\[\s*([\w:-]+)\s*(?:([~|^$*]?=)\s*(?:"([^"]*)"|'([^']*)'|([^\]\s]+))\s*[is]?)?\s*\]/.exec(rest))) { const [, k, o] = m, v = m[3] ?? m[4] ?? m[5]; test.push((e) => { const x = e.getAttribute(k); return x !== null && (!o || (o === "=" ? x === v : o === "^=" ? x.startsWith(v) : o === "$=" ? x.endsWith(v) : o === "*=" ? x.includes(v) : o === "~=" ? x.split(/\s+/).includes(v) : x === v || x.startsWith(v + "-"))); }); }
        else if ((m = /^:(not|is|where|has)\(((?:[^()]|\([^()]*\))*)\)/.exec(rest))) { const inner = select(m[2]), kind = m[1]; test.push(kind === "has" ? (e) => find(e, m2(inner)).length > 0 : (e) => inner.some((c) => fits(e, c)) !== (kind === "not")); if (kind === "has") throw new PageError(`:has() in "${text}" is not in the film's page. Give the element a class`); }
        else if ((m = /^:(nth-child|nth-last-child|nth-of-type)\(\s*([^)]+)\)/.exec(rest))) { const f = nth(m[2]), kind = m[1]; test.push((e) => { let k = e.parentNode.childNodes.filter((c) => c.nodeType === 1 && (kind !== "nth-of-type" || c.localName === e.localName)); if (kind === "nth-last-child") k = k.slice().reverse(); return f(k.indexOf(e) + 1); }); }
        else if ((m = /^:(first-child|last-child|only-child|empty|root|scope|first-of-type|last-of-type|visible|hidden|first|checked|disabled|selected)(?![\w-])/.exec(rest))) { const kind = m[1]; const kids = (e) => e.parentNode.childNodes.filter((c) => c.nodeType === 1), same = (e) => kids(e).filter((c) => c.localName === e.localName); test.push({ "first-child": (e) => kids(e)[0] === e, "last-child": (e) => kids(e).at(-1) === e, "only-child": (e) => kids(e).length === 1, empty: (e) => !e.childNodes.length, root: (e) => e === film, scope: (e, s) => e === s, "first-of-type": (e) => same(e)[0] === e, "last-of-type": (e) => same(e).at(-1) === e }[kind] || (() => { throw new PageError(`:${kind} is not a CSS selector`); })); }
        else if ((m = /^::?[\w-]+(\([^)]*\))?/.exec(rest))) { if (!/^:(hover|focus|active|focus-visible|focus-within|visited|link|target)$/.test(m[0])) throw new PageError(`${m[0]} in the selector "${text}" is not in the film's page. Use a tag, #id, .class, [attribute], :not(), :nth-child()`); test.push(() => false); }
        else if ((m = /^[a-zA-Z][\w:-]*/.exec(rest))) { const v = m[0].toLowerCase(); test.push((e) => e.localName.toLowerCase() === v); }
        else throw new PageError(`"${text}" is not a selector`);
        rest = rest.slice(m[0].length);
      }
      parts.push({ join, test });
      const m = /^\s*([>+~])?\s*/.exec(rest);
      join = m[1] || " "; rest = rest.slice(m[0].length);
    }
    return parts;
  });
  if (cached.size > 500) cached.clear();
  cached.set(text, all);
  return all;
};
const m2 = (x) => x;
const nth = (v) => { v = v.trim().replace("odd", "2n+1").replace("even", "2n"); const m = /^([+-]?\d*)n\s*([+-]\s*\d+)?$/.exec(v); if (!m) return (i) => i === +v; const a = m[1] === "" || m[1] === "+" ? 1 : m[1] === "-" ? -1 : +m[1], b = +(m[2] || "0").replace(/\s/g, ""); return (i) => a ? (i - b) / a >= 0 && (i - b) % a === 0 : i === b; };
const fits = (e, parts, scope, k = parts.length - 1) => {
  if (!e || e.nodeType !== 1 || !parts[k].test.every((f) => f(e, scope))) return false;
  if (k === 0) return true;
  const j = parts[k].join;
  if (j === ">") return fits(e.parentNode, parts, scope, k - 1);
  if (j === "+") return fits(e.previousElementSibling, parts, scope, k - 1);
  if (j === "~") { for (let p = e.previousElementSibling; p; p = p.previousElementSibling) if (fits(p, parts, scope, k - 1)) return true; return false; }
  for (let p = e.parentNode; p; p = p.parentNode) if (fits(p, parts, scope, k - 1)) return true;
  return false;
};
const find = (root, s, one) => {
  const all = select(s), out = [];
  const m = one && /^#([\w-]+)$/.exec(s);
  if (m) { const e = first(root, (e) => e.attrs.get("id") === m[1]); return e ? [e] : []; }
  (function walk(n) { for (const c of n.childNodes) { if (c.nodeType !== 1) continue; if (all.some((p) => fits(c, p, root))) { out.push(c); if (one) return true; } if (walk(c)) return true; } })(root);
  return out;
};

const blocks = (css) => { const out = []; let i = 0; css = css.replace(/\/\*[\s\S]*?\*\//g, ""); while (true) { const a = css.indexOf("{", i); if (a < 0) break; let deep = 1, e = a + 1; for (; e < css.length && deep; e++) deep += css[e] === "{" ? 1 : css[e] === "}" ? -1 : 0; out.push([css.slice(i, a).trim(), css.slice(a + 1, e - 1).trim()]); i = e; } return out; };
const rules = () => {
  if (sheetSeen === version && inlineRules) return inlineRules;
  const key = find(holder, "style").map((s) => s.textContent).join("\n") + head.childNodes.map((s) => s.textContent).join("\n");
  sheetSeen = version;
  if (inlineRules?.key === key) return inlineRules;
  inlineRules = [];
  for (const [sel, css] of blocks(key)) if (!sel.startsWith("@")) for (const one of splitCss(sel, ",")) { let p; try { p = select(one); } catch { continue; } const w = (one.match(/#/g) || []).length * 100 + (one.match(/[.:\[]/g) || []).length * 10 + (one.match(/(^|[\s>+~])[a-z]/gi) || []).length; inlineRules.push([p, w, readCss(css), one]); }
  inlineRules = inlineRules.map((r, i) => [...r, i]).sort((a, b) => a[1] - b[1] || a[4] - b[4]);
  inlineRules.key = key;
  return inlineRules;
};
const value = (el, k) => {
  if (el.attrs.has("style")) { const v = el.style.getPropertyValue(k); if (v) return v; }
  let v = "";
  if (el.isConnected) for (const [p, , css] of rules()) if (css.has(k) && fits(el, p[0])) v = css.get(k);
  if (!v && k === "background-color") { const b = value(el, "background"); if (b && !/gradient|url|none/.test(b)) v = b; }
  const edge = !v && /^border(?:-(?:top|right|bottom|left))?-(color|width|style)$/.exec(k);
  if (edge) { const b = value(el, k.replace(/-(color|width|style)$/, "")) || (k.split("-").length === 3 ? value(el, "border") : ""); v = splitCss(b, " ").find((x) => x && (/^[\d.]/.test(x) ? "width" : /^(solid|dashed|dotted|none|double)$/.test(x) ? "style" : "color") === edge[1]) || ""; }
  if (!v && el.namespaceURI === SVG && (PAINT.includes(k) || /^(font-|text-anchor|color|letter)/.test(k))) v = el.getAttribute(k) ?? "";
  return v;
};
const HEAD = { h1: { "font-weight": "800", "letter-spacing": "-0.025em" }, h2: { "font-weight": "700", "letter-spacing": "-0.02em" }, h3: { "font-weight": "700", "letter-spacing": "-0.01em" }, b: { "font-weight": "700" }, strong: { "font-weight": "700" }, em: { "font-style": "italic" }, i: { "font-style": "italic" } };
const down = (el, k) => { for (let n = el; n?.nodeType === 1; n = n.parentNode) { const v = value(n, k); if (v && v !== "inherit") return v; if (HEAD[n.localName]?.[k]) return HEAD[n.localName][k]; } return ""; };
const colour = (v) => { try { return call("color", v, ""); } catch { return v; } };

const mul = (a, b) => [a[0] * b[0] + a[2] * b[1], a[1] * b[0] + a[3] * b[1], a[0] * b[2] + a[2] * b[3], a[1] * b[2] + a[3] * b[3], a[0] * b[4] + a[2] * b[5] + a[4], a[1] * b[4] + a[3] * b[5] + a[5]];
const matrix = (m) => ({ a: m[0], b: m[1], c: m[2], d: m[3], e: m[4], f: m[5], is2D: true, isIdentity: m.join() === "1,0,0,1,0,0", multiply(o) { return matrix(mul(m, [o.a, o.b, o.c, o.d, o.e, o.f])); }, inverse() { const [a, b, c, d, e, f] = m, k = a * d - b * c; return matrix([d / k, -b / k, -c / k, a / k, (c * f - d * e) / k, (b * e - a * f) / k]); }, translate(x, y = 0) { return matrix(mul(m, [1, 0, 0, 1, x, y])); }, scale(x, y = x) { return matrix(mul(m, [x, 0, 0, y, 0, 0])); }, rotate(g) { const r = g * Math.PI / 180; return matrix(mul(m, [Math.cos(r), Math.sin(r), -Math.sin(r), Math.cos(r), 0, 0])); }, transformPoint(p) { return { x: p.x * m[0] + p.y * m[2] + m[4], y: p.x * m[1] + p.y * m[3] + m[5] }; } });
const angle = (v) => /rad$/.test(v) ? parseFloat(v) * 180 / Math.PI : /turn$/.test(v) ? parseFloat(v) * 360 : num(v);
const steps = (v) => [...String(v || "").matchAll(/([a-zA-Z0-9]+)\(([^)]*)\)/g)].map((m) => [m[1], m[2].split(/[\s,]+/).filter(Boolean)]);
const read = (v, dim, em = 16) => {
  let m = [1, 0, 0, 1, 0, 0];
  const len = (x, i) => /%$/.test(x) ? num(x) / 100 * dim()[i] : /r?em$/.test(x) ? num(x) * em : /vw$/.test(x) ? num(x) * size[0] / 100 : /vh$/.test(x) ? num(x) * size[1] / 100 : num(x);
  const spin = (g) => { const r = g * Math.PI / 180; return [Math.cos(r), Math.sin(r), -Math.sin(r), Math.cos(r), 0, 0]; };
  for (const [f, a] of steps(v)) {
    const n = a.map(num);
    const t = { translate: () => [1, 0, 0, 1, len(a[0], 0), len(a[1] ?? "0", 1)], translateX: () => [1, 0, 0, 1, len(a[0], 0), 0], translateY: () => [1, 0, 0, 1, 0, len(a[0], 1)], translate3d: () => [1, 0, 0, 1, len(a[0], 0), len(a[1], 1)], translateZ: () => [1, 0, 0, 1, 0, 0], scale: () => [n[0], 0, 0, n[1] ?? n[0], 0, 0], scale3d: () => [n[0], 0, 0, n[1], 0, 0], scaleX: () => [n[0], 0, 0, 1, 0, 0], scaleY: () => [1, 0, 0, n[0], 0, 0], rotate: () => a.length === 3 ? mul(mul([1, 0, 0, 1, n[1], n[2]], spin(angle(a[0]))), [1, 0, 0, 1, -n[1], -n[2]]) : spin(angle(a[0])), rotateZ: () => spin(angle(a[0])), matrix: () => n, matrix3d: () => [n[0], n[1], n[4], n[5], n[12], n[13]], skewX: () => [1, 0, Math.tan(angle(a[0]) * Math.PI / 180), 1, 0, 0], skewY: () => [1, Math.tan(angle(a[0]) * Math.PI / 180), 0, 1, 0, 0], skew: () => [1, Math.tan(angle(a[1] || "0") * Math.PI / 180), Math.tan(angle(a[0]) * Math.PI / 180), 1, 0, 0] }[f];
    if (t) m = mul(m, t());
    else if (!/^(rotateX|rotateY|perspective|rotate3d)$/.test(f)) throw new PageError(`transform ${f}() is not known`);
  }
  return m;
};
const cssTurn = (el) => {
  const one = (k) => { const v = value(el, k); return !v || v === "none" ? "" : k === "rotate" ? `rotate(${v})` : k === "scale" ? `scale(${v.split(/\s+/).slice(0, 2).join(",")})` : `translate(${v.split(/\s+/).slice(0, 2).join(",")})`; };
  const t = value(el, "transform");
  return [one("translate"), one("rotate"), one("scale"), t === "none" ? "" : t].filter(Boolean).join(" ");
};
const origin = (el, dim) => { const o = (value(el, "transform-origin") || "").split(/\s+/).filter(Boolean); const at = (v, i, d) => v === undefined ? d : v === "center" ? dim()[i] / 2 : v === "left" || v === "top" ? 0 : v === "right" || v === "bottom" ? dim()[i] : /%$/.test(v) ? num(v) / 100 * dim()[i] : num(v); const flip = /top|bottom/.test(o[0] || "") || /left|right/.test(o[1] || ""); return flip ? [at(o[1], 0, dim()[0] / 2), at(o[0], 1, 0)] : [at(o[0], 0, null), at(o[1], 1, null)]; };
const turn = (el) => {
  if (el.namespaceURI !== SVG || el.localName === "svg") { const css = cssTurn(el); if (!css) return [1, 0, 0, 1, 0, 0]; const b = box(el), dim = () => [b[2], b[3]], o = origin(el, dim), x = b[0] + (o[0] ?? b[2] / 2), y = b[1] + (o[1] ?? b[3] / 2); return mul(mul([1, 0, 0, 1, x, y], read(css, dim, num(down(el, "font-size")) || 16)), [1, 0, 0, 1, -x, -y]); }
  const css = cssTurn(el);
  if (!css) return read(el.getAttribute("transform"), () => [0, 0]);
  let fill = value(el, "transform-box") === "fill-box", b = fill ? bounds(el, true) : null, v = view(el.ownerSVGElement || el);
  const dim = () => b ? [b[2] - b[0], b[3] - b[1]] : [v[2], v[3]], o = origin(el, dim), x = (b ? b[0] : 0) + (o[0] ?? 0), y = (b ? b[1] : 0) + (o[1] ?? 0);
  return mul(mul([1, 0, 0, 1, x, y], read(css, dim)), [1, 0, 0, 1, -x, -y]);
};
const view = (s) => { const v = (s.getAttribute("viewBox") || "").split(/[\s,]+/).map(Number); return v.length === 4 && v[2] > 0 ? v : [0, 0, num(s.getAttribute("width")) || 300, num(s.getAttribute("height")) || 150]; };
const into = (s, screen) => { const v = view(s), b = box(s), k = Math.min(b[2] / v[2], b[3] / v[3]) || 1; return [k, 0, 0, k, (screen ? b[0] : 0) + (b[2] - v[2] * k) / 2 - v[0] * k, (screen ? b[1] : 0) + (b[3] - v[3] * k) / 2 - v[1] * k]; };
const outline = (el) => {
  const n = (k) => num(el.getAttribute(k));
  switch (el.localName) {
    case "path": return el.getAttribute("d") || "";
    case "line": return `M${n("x1")},${n("y1")}L${n("x2")},${n("y2")}`;
    case "polyline": case "polygon": { const p = (el.getAttribute("points") || "").trim().split(/[\s,]+/); return p.length < 2 ? "" : "M" + p.reduce((s, v, i) => s + (i ? i % 2 ? "," : "L" : "") + v, "") + (el.localName === "polygon" ? "Z" : ""); }
    case "circle": case "ellipse": { const x = n("cx"), y = n("cy"), a = n(el.localName === "circle" ? "r" : "rx"), b = n(el.localName === "circle" ? "r" : "ry"); return `M${x + a},${y}A${a},${b} 0 0 1 ${x},${y + b}A${a},${b} 0 0 1 ${x - a},${y}A${a},${b} 0 0 1 ${x},${y - b}A${a},${b} 0 0 1 ${x + a},${y}Z`; }
    case "rect": return `M${n("x")},${n("y")}h${n("width")}v${n("height")}h${-n("width")}Z`;
  }
  return "";
};
const face = (el) => ({ size: num(px(down(el, "font-size"), 16)) || 16, family: down(el, "font-family") || "Inter", weight: down(el, "font-weight") || "400", italic: down(el, "font-style") === "italic", space: 0 });
const spaced = (el, f) => { const v = down(el, "letter-spacing"); return !v || v === "normal" ? 0 : /em$/.test(v) ? num(v) * f.size : num(v); };
const px = (v, em) => /em$/.test(v) ? num(v) * em : v;
const inked = (text, f) => call("ink", text, JSON.stringify([f.size, f.family, String(f.weight), f.italic, f.lang || ""])).split(" ").filter(Boolean).map((v) => v * f.size);
const wide = (text, f) => text ? (f.space ? f.space * [...text].length : 0) + +call("text", text, JSON.stringify([f.size, f.family, String(f.weight), f.italic, f.lang || ""])) : 0;
const bounds = (el, own) => {
  let r = null;
  const add = (b, m) => { if (!b) return; for (const [x, y] of [[b[0], b[1]], [b[2], b[1]], [b[0], b[3]], [b[2], b[3]]]) { const p = m ? [x * m[0] + y * m[2] + m[4], x * m[1] + y * m[3] + m[5]] : [x, y]; r = r ? [Math.min(r[0], p[0]), Math.min(r[1], p[1]), Math.max(r[2], p[0]), Math.max(r[3], p[1])] : [p[0], p[1], p[0], p[1]]; } };
  if (el.localName === "text") { const f = face(el), w = wide(el.textContent.replace(/\s+/g, " ").trim(), f), a = down(el, "text-anchor"), x = num(el.getAttribute("x")) - (a === "middle" ? w / 2 : a === "end" ? w : 0), y = num(el.getAttribute("y")) + num(px(el.getAttribute("dy") || "0", f.size)); if (w) add([x, y - f.size * 0.93, x + w, y + f.size * 0.24]); return r; }
  if (["g", "svg", "a"].includes(el.localName)) { for (const c of el.childNodes) if (c.nodeType === 1 && !QUIET.has(c.localName)) add(bounds(c), turn(c)); return r; }
  if (el.localName === "use") { const t = document.querySelector(el.getAttribute("href") || el.getAttribute("xlink:href")); if (t) add(bounds(t), [1, 0, 0, 1, num(el.getAttribute("x")), num(el.getAttribute("y"))]); return r; }
  const d = outline(el);
  if (d) add(call("box", d, "").split(" ").map(Number));
  return r;
};

let layoutAt = -1, laid = null, layoutScene = null;
const box = (el) => {
  if (el === film || el.localName === "scene" || !el.isConnected) return [0, 0, el.isConnected ? size[0] : 0, el.isConnected ? size[1] : 0, 16];
  let s = el; while (s && s.localName !== "scene") s = s.parentNode;
  if (!s) return [0, 0, 0, 0, 16];
  if (el.namespaceURI === SVG && el.localName !== "svg") { const [x, y, w, h] = seen(el); return [x, y, w, h, 16]; }
  if (layoutAt !== version || layoutScene !== s) {
    const css = [...find(holder, "style"), ...head.childNodes].map((n) => n.textContent).join("\n");
    const ids = new Map();
    const html = snap(s, ids);
    laid = new Map();
    for (const l of call("layout", `<film width="${size[0]}" height="${size[1]}" fps="30"${film.getAttribute("style") ? ` style="${quoted(film.getAttribute("style"))}"` : ""}><style>${css}</style>${html}</film>`, "").split("\n")) { const [i, ...r] = l.split(" ").map(Number); if (ids.has(i)) laid.set(ids.get(i), r); }
    layoutAt = version; layoutScene = s;
  }
  return laid.get(el) ?? [0, 0, 0, 0, 16];
};
const snap = (el, ids) => {
  if (el.nodeType === 3) return el.raw ?? words(el._data);
  if (el.nodeType !== 1 || el.localName === "script" || el.localName === "draw" || el.localName === "style") return "";
  const i = ids.size + 1; ids.set(i, el);
  const out = shape(el);
  if (!out) return "";
  const tag = ["world", "video", "lottie", "captions", "canvas"].includes(el.localName) ? "div" : el.localName;
  const a = [...out].filter(([k]) => !/^data-pf/.test(k) && k !== "src" || tag === "img").map(([k, v]) => ` ${k}="${quoted(v)}"`).join("") + ` data-pf-id="${i}"`;
  if (el.localName === "canvas") { const w = num(el.getAttribute("width")) || 300, h = num(el.getAttribute("height")) || 150; return `<svg viewBox="0 0 ${w} ${h}"${a}></svg>`; }
  return `<${tag}${a}>${el.localName === "svg" || tag !== el.localName ? "" : el.childNodes.map((c) => snap(c, ids)).join("")}</${tag}>`;
};
const seen = (el) => {
  if (!el.isConnected) return [0, 0, 0, 0];
  let b, m = [1, 0, 0, 1, 0, 0], n = el;
  if (el.namespaceURI === SVG && el.localName !== "svg") { b = bounds(el) || [0, 0, 0, 0]; for (; n && n.localName !== "svg"; n = n.parentNode) m = mul(turn(n), m); m = mul(into(n, true), m); }
  else { const r = box(el); b = [r[0], r[1], r[0] + r[2], r[1] + r[3]]; }
  for (; n && n.localName !== "scene" && n.nodeType === 1; n = n.parentNode) m = mul(turn(n), m);
  const p = [[b[0], b[1]], [b[2], b[1]], [b[0], b[3]], [b[2], b[3]]].map(([x, y]) => [x * m[0] + y * m[2] + m[4], x * m[1] + y * m[3] + m[5]]);
  const x0 = Math.min(...p.map((q) => q[0])), y0 = Math.min(...p.map((q) => q[1]));
  return [x0, y0, Math.max(...p.map((q) => q[0])) - x0, Math.max(...p.map((q) => q[1])) - y0];
};
const FIXED = { opacity: "1", visibility: "visible", position: "static", "z-index": "auto", overflow: "visible", "box-sizing": "border-box", float: "none", "font-style": "normal", "font-weight": "400", "text-align": "start", "white-space": "normal", filter: "none", "clip-path": "none", "transform-style": "flat", perspective: "none", "background-image": "none", "border-style": "none", "stroke-dasharray": "none", "stroke-dashoffset": "0px", "fill-opacity": "1", "stroke-opacity": "1", "stroke-width": "1px", "transform-box": "view-box", cursor: "auto", direction: "ltr", "letter-spacing": "normal", "line-height": "normal", translate: "none", rotate: "none", scale: "none" };
const BIG = { h1: 2.5, h2: 1.7, h3: 1.25, small: 0.75, figcaption: 0.75 };
const fontOf = (el) => { if (!el || el.nodeType !== 1) return Math.round(size[0] * 0.04); const v = value(el, "font-size"), up = () => fontOf(el.parentNode); return !v || v === "inherit" ? up() * (BIG[el.localName] || 1) : /em$/.test(v) ? num(v) * up() : /%$/.test(v) ? num(v) / 100 * up() : /vw$/.test(v) ? num(v) * size[0] / 100 : /vh$/.test(v) ? num(v) * size[1] / 100 : num(v); };
const computed = (el, k) => {
  k = kebab(k);
  if (k === "transform") { const css = cssTurn(el); if (!css) return "none"; const m = read(css, () => box(el).slice(2, 4), fontOf(el)); return `matrix(${m.map((n) => +n.toFixed(6)).join(", ")})`; }
  if (k === "transform-origin") { const b = el.namespaceURI === SVG && el.localName !== "svg" ? [0, 0, 0, 0] : box(el), o = origin(el, () => [b[2], b[3]]); return `${short(o[0] ?? b[2] / 2)}px ${short(o[1] ?? b[3] / 2)}px`; }
  if (k === "width" || k === "height") return `${short(box(el)[k === "width" ? 2 : 3])}px`;
  if (k === "font-size") return `${short(fontOf(el))}px`;
  if (k === "display") return value(el, k) || (QUIET.has(el.localName) ? "none" : INLINE.has(el.localName) || el.namespaceURI === SVG && el.localName !== "svg" ? "inline" : "block");
  let v = PASS.has(k) || k === "fill" || k === "stroke" ? down(el, k) : value(el, k);
  if (k.startsWith("--")) return v || down(el, k);
  if (k === "fill" && !v) v = "#000";
  if (k === "stroke" && !v) v = "none";
  if (k === "color" && !v) v = "#111418";
  if (/color$/.test(k) || k === "fill" || k === "stroke") return v === "none" ? v : v ? colour(v === "currentColor" ? down(el, "color") || "#111418" : v) : "rgba(0, 0, 0, 0)";
  if (/^(left|top|right|bottom)$/.test(k)) { if (/px$/.test(v)) return v; const b = box(el), p = el.offsetParent, q = p ? box(p) : [0, 0, ...size]; return v || value(el, "position") === "absolute" ? `${short(k === "left" ? b[0] - q[0] : k === "top" ? b[1] - q[1] : k === "right" ? q[0] + q[2] - b[0] - b[2] : q[1] + q[3] - b[1] - b[3])}px` : "auto"; }
  if (/^(margin|padding|border|gap|row-gap|column-gap)/.test(k) && !/color|style|image/.test(k)) { if (!v) { const m = /^(margin|padding)-(top|right|bottom|left)$/.exec(k); if (m) { const p = (value(el, m[1]) || "0px").split(/\s+/); v = p[{ top: 0, right: 1, bottom: 2, left: 3 }[m[2]]] ?? p[{ left: 1, bottom: 0, right: 0 }[m[2]]] ?? p[0]; } } return !v || v === "0" ? "0px" : /em$/.test(v) ? `${short(num(v) * fontOf(el))}px` : v; }
  if (k === "font-family") return v || "Inter";
  return v || FIXED[k] || "";
};
G.getComputedStyle = (el) => new Proxy({}, { get: (t, k) => k === "getPropertyValue" ? (n) => computed(el, n) : typeof k === "symbol" ? undefined : k === "length" ? 0 : k === "cssText" ? "" : computed(el, k), has: (t, k) => typeof k === "string" && !/^(webkit|moz|ms|o)[A-Z]|^(Webkit|Moz|Ms|O)[A-Z]/.test(k) });

let timers = [], frames = [], ids = 0;
const wait = (f, ms, again, args = []) => { ms = Math.max(again ? 1 : 0, num(ms)); timers.push({ id: ++ids, f, at: clock + ms, again: again ? ms : 0, args, owner }); return ids; };
const fail = (e) => { throw e; };
const text = (f, name) => { if (typeof f !== "function") throw new TypeError(`${name} needs a function`); return f; };
Object.assign(G, {
  setTimeout: (f, ms, ...a) => wait(text(f, "setTimeout"), ms, false, a),
  setInterval: (f, ms, ...a) => wait(text(f, "setInterval"), ms, true, a),
  setImmediate: (f, ...a) => wait(text(f, "setImmediate"), 0, false, a),
  clearTimeout: (id) => { timers = timers.filter((t) => t.id !== id); },
  requestAnimationFrame: (f) => { frames.push({ id: ++ids, f: text(f, "requestAnimationFrame"), owner }); return ids; },
  cancelAnimationFrame: (id) => { frames = frames.filter((t) => t.id !== id); },
  requestIdleCallback: (f) => wait(() => f({ didTimeout: false, timeRemaining: () => 50 }), 1),
  queueMicrotask: (f) => soon(f),
  eachFrame: (f) => { const o = owner; (scenes[o?.i]?.each || heads.each).push({ f: text(f, "eachFrame"), owner: o }); },
});
heads.each = [];
G.clearInterval = G.clearImmediate = G.clearTimeout;
G.cancelIdleCallback = G.clearTimeout;
G.performance = { now: () => Math.max(clock, 0.001), timeOrigin: 0, mark() {}, measure() {}, getEntriesByName: () => [], getEntriesByType: () => [], clearMarks() {}, clearMeasures() {} };
G.Date = class Date extends Real { constructor(...a) { if (a.length) super(...a); else super(clock); } static now() { return Math.round(clock); } };

const document = new Document();
const outside = (name, way) => { G[name] = function () { no(name, way); }; };
Object.assign(G, { window: G, self: G, top: G, parent: G, frames: G, document, Node, Element, HTMLElement, SVGElement, SVGGraphicsElement, SVGGeometryElement, SVGPathElement, SVGSVGElement, SVGTextElement, SVGTextContentElement: SVGTextElement, HTMLImageElement, HTMLStyleElement, HTMLTemplateElement, MutationObserver, HTMLDivElement: HTMLElement, HTMLSpanElement: HTMLElement, HTMLInputElement: class {}, HTMLIFrameElement: class {}, HTMLTextAreaElement: class {}, HTMLSelectElement: class {}, HTMLAnchorElement: class {}, HTMLVideoElement: class {}, HTMLMediaElement: class {}, Document, DocumentFragment, Text, Comment, CharacterData, EventTarget, Event, CustomEvent: Event, MouseEvent: Event, KeyboardEvent: Event, PointerEvent: Event, TouchEvent: Event, NodeList: Array, HTMLCollection: Array, CSSStyleDeclaration: Decl, CSSStyleSheet: Sheet, NodeFilter: { SHOW_ALL: -1, SHOW_ELEMENT: 1, SHOW_TEXT: 4, FILTER_ACCEPT: 1, FILTER_REJECT: 2 }, Image: function (w, h) { const i = make("img", HTML); if (w) i.width = w; if (h) i.height = h; return i; } });
Object.defineProperty(G, "HTMLCanvasElement", { get: HTMLCanvasElement, configurable: true });
Object.assign(G, { devicePixelRatio: 1, pageXOffset: 0, pageYOffset: 0, scrollX: 0, scrollY: 0, screenX: 0, screenY: 0, navigator: { userAgent: "PostyFrames", platform: "PostyFrames", vendor: "", language: "en-US", languages: ["en-US"], maxTouchPoints: 0, onLine: false, hardwareConcurrency: 1 }, location: { href: "film.html", protocol: "file:", host: "", hostname: "", pathname: "/film.html", search: "", hash: "", origin: "null", reload() {} }, history: { pushState() {}, replaceState() {} }, matchMedia: (q) => ({ matches: false, media: q, addListener() {}, removeListener() {}, addEventListener() {}, removeEventListener() {} }), scrollTo() {}, getSelection: () => null, CSS: { supports: () => true, escape: (s) => String(s).replace(/[^\w\u00a0-\uffff-]/g, "\\$&").replace(/^(\d)/, "\\3$1 ") } });
Object.defineProperties(G, { innerWidth: { get: () => size[0], configurable: true }, innerHeight: { get: () => size[1], configurable: true }, outerWidth: { get: () => size[0], configurable: true }, outerHeight: { get: () => size[1], configurable: true }, screen: { get: () => ({ width: size[0], height: size[1], availWidth: size[0], availHeight: size[1] }), configurable: true } });
for (const k of ["addEventListener", "removeEventListener", "dispatchEvent"]) G[k] = EventTarget.prototype[k];
G.ResizeObserver = class { constructor(f) { this.f = f; } observe(el) { wait(() => { const r = el.getBoundingClientRect(), one = [{ inlineSize: r.width, blockSize: r.height }]; this.f([{ target: el, contentRect: { ...r, x: 0, y: 0, left: 0, top: 0 }, borderBoxSize: one, contentBoxSize: one }], this); }, 0); } unobserve() {} disconnect() {} };
G.IntersectionObserver = class { constructor(f) { this.f = f; } observe(el) { wait(() => { const r = el.getBoundingClientRect(); this.f([{ target: el, isIntersecting: true, intersectionRatio: 1, boundingClientRect: r, intersectionRect: r, time: clock }], this); }, 0); } unobserve() {} disconnect() {} takeRecords() { return []; } };
G.DOMParser = class { parseFromString(s) { const root = make("div", HTML); for (const n of parse(s.replace(/^\s*<\?xml[^>]*>/, ""), HTML, null)) root.appendChild(n); return Object.assign(Object.create(Document.prototype), { querySelector: (q) => root.querySelector(q), querySelectorAll: (q) => root.querySelectorAll(q), getElementsByTagName: (q) => root.querySelectorAll(q), documentElement: root.firstElementChild, body: root }); } };
Object.defineProperty(G.DOMParser.prototype, "x", { value: 0 });
G.XMLSerializer = class { serializeToString(n) { return write(n); } };
G.DOMMatrix = function (v) { return matrix(Array.isArray(v) ? v : v ? read(v, () => [0, 0]) : [1, 0, 0, 1, 0, 0]); };
G.WebKitCSSMatrix = G.DOMMatrix;
G.DOMPoint = function (x = 0, y = 0) { return { x, y, z: 0, w: 1, matrixTransform: (m) => m.transformPoint({ x, y }) }; };
G.fetch = (file) => { try { file = String(file?.url ?? file); if (/^[a-z]+:|^\/\//i.test(file)) throw new PageError(`fetch("${file}"): a film has no network. Save the file next to the film and fetch("name.json")`); const body = call("file", file, ""); return Promise.resolve({ ok: true, status: 200, statusText: "OK", url: file, headers: { get: () => null }, text: async () => body, json: async () => JSON.parse(body), clone() { return this; } }); } catch (e) { return Promise.reject(e); } };
G.structuredClone ||= (v) => { const seen = new Map(), copy = (x) => { if (typeof x !== "object" || !x) return x; if (seen.has(x)) return seen.get(x); if (x instanceof Real) return new G.Date(+x); if (ArrayBuffer.isView(x)) return x.slice(); const o = x instanceof Map ? new Map() : x instanceof Set ? new Set() : Array.isArray(x) ? [] : {}; seen.set(x, o); if (x instanceof Map) x.forEach((b, a) => o.set(copy(a), copy(b))); else if (x instanceof Set) x.forEach((a) => o.add(copy(a))); else for (const k of Object.keys(x)) o[k] = copy(x[k]); return o; }; return copy(v); };
const say = (level) => (...a) => { call("say", level, a.map((x) => typeof x === "string" ? x : x instanceof Error ? x.message : x?.nodeType === 1 ? `<${x.localName}>` : (() => { try { return JSON.stringify(x) ?? String(x); } catch { return String(x); } })()).join(" ")); };
G.console = { log: say("log"), info: say("log"), debug: () => {}, warn: say("warning"), error: say("error"), table: say("log"), group: () => {}, groupCollapsed: () => {}, groupEnd: () => {}, time: () => {}, timeEnd: () => {}, trace: () => {}, assert: (ok, ...a) => { if (!ok) G.console.error(...a); }, count: () => {}, dir: say("log") };
for (const [k, way] of [["XMLHttpRequest", "Use fetch(\"file.json\") for a file next to the film"], ["Worker", "Run the code in the film's own script"], ["WebSocket", "A film has no network. Save the data next to the film"], ["EventSource", "A film has no network. Save the data next to the film"], ["AudioContext", "Write <audio> or sound=\"...\" in the film's markup"], ["Audio", "Write <audio src> in the film's markup"], ["OffscreenCanvas", "Use document.createElement(\"canvas\")"], ["FileReader", "Use fetch(\"file.txt\") for a file next to the film"], ["Blob", "Save the file next to the film"], ["alert", "Use console.log"], ["prompt", "Write the value in the film"], ["confirm", "Write the value in the film"], ["open", "A film has one page"], ["importScripts", "Use <script src>"]]) outside(k, way);
delete G.Worker; delete G.OffscreenCanvas; delete G.Blob; delete G.FileReader; delete G.AudioContext;
const gone = { Worker: "Run the code in the film's own script", OffscreenCanvas: "Use document.createElement(\"canvas\")", Blob: "Save the file next to the film", FileReader: "Use fetch(\"file.txt\")", AudioContext: "Write <audio> or sound=\"...\" in the film's markup", localStorage: "Keep the value in a variable", sessionStorage: "Keep the value in a variable", indexedDB: "Keep the value in a variable", WebAssembly: "Use the plain JavaScript build of the library (often called asm or js)", process: "Load the browser build of the library (often in dist/, .umd or .min.js), not the Node one", require: "Load the browser build of the library (often in dist/, .umd or .min.js), not the Node one", module: "Load the browser build of the library (often in dist/, .umd or .min.js), not the Node one", exports: "Load the browser build of the library (often in dist/, .umd or .min.js), not the Node one", crypto: "Use Math.random, which gives the same numbers in every render", URL: "Write file names as plain text", TextEncoder: "Use strings", customElements: "Build normal elements instead of a web component" };
if (typeof G.Intl === "undefined") {
  const form = (o = {}) => (v) => {
    v = +v;
    if (!Number.isFinite(v)) return String(v).replace("Infinity", "∞");
    let tail = "", cut = 0;
    if (o.style === "percent") { v *= 100; tail = "%"; }
    if (o.notation === "compact") for (const [k, s] of [[1e12, "T"], [1e9, "B"], [1e6, "M"], [1e3, "K"]]) if (Math.abs(v) >= k) { v /= k; tail = s; cut = Math.abs(v) < 100 ? 1 : 0; break; }
    const money = o.style === "currency", low = o.minimumFractionDigits ?? (money && o.maximumFractionDigits !== 0 ? 2 : 0), high = Math.max(low, o.maximumFractionDigits ?? (money ? 2 : o.style === "percent" ? 0 : o.notation === "compact" ? cut : 3));
    let s = o.maximumSignificantDigits ? String(+Math.abs(v).toPrecision(o.maximumSignificantDigits)) : Math.abs(v).toFixed(high);
    if (s.includes(".")) { let [a, b] = s.split("."); while (b.length > low && b.endsWith("0")) b = b.slice(0, -1); s = b ? `${a}.${b}` : a; }
    if (o.useGrouping !== false) s = s.replace(/\B(?<!\.\d*)(?=(\d{3})+(?!\d))/g, ",");
    const sign = v < 0 && +s.replace(/,/g, "") !== 0 ? "-" : o.signDisplay === "always" ? "+" : "";
    return sign + (money ? { USD: "$", EUR: "€", GBP: "£", JPY: "¥", INR: "₹" }[o.currency] ?? o.currency + " " : "") + s + tail;
  };
  const english = (l) => { l = Array.isArray(l) ? l[0] : l; if (l && !/^en/i.test(l)) no(`number format for "${l}"`, "Only English formats are here. Write the format yourself"); };
  const pieces = /\p{RI}\p{RI}|\p{Emoji_Presentation}(\p{EMod}|\ufe0f)?(\u200d\p{Emoji}(\p{EMod}|\ufe0f)?)*|\P{M}\p{M}*/gsu;
  G.Intl = { Segmenter: class { constructor(l, o = {}) { this.kind = o.granularity || "grapheme"; } segment(v) { return [...v.matchAll(this.kind === "word" ? /[\p{L}\p{N}\p{M}'’]+|[^\p{L}\p{N}\p{M}'’]/gu : this.kind === "sentence" ? /[^.!?]+[.!?]*\s*/g : pieces)].map((m) => ({ segment: m[0], index: m.index, isWordLike: /[\p{L}\p{N}]/u.test(m[0]) })); } }, NumberFormat: function (l, o) { english(l); return { format: form(o), resolvedOptions: () => ({ locale: "en-US", ...o }) }; }, DateTimeFormat: function (l, o = {}) { return { format: (d) => new G.Date(d).toLocaleDateString(), resolvedOptions: () => ({ locale: "en-US", timeZone: "UTC", ...o }) }; } };
  Number.prototype.toLocaleString = function (l, o) { english(l); return form(o)(this); };
}

const vary = (el) => [...el.attrs.keys()].map((k) => [k, el.getAttribute(k)]);
const css2svg = (el, css) => {
  const v = view(el.ownerSVGElement || el), fill = value(el, "transform-box") === "fill-box", b = fill ? bounds(el, true) : null;
  const dim = () => b ? [b[2] - b[0], b[3] - b[1]] : [v[2], v[3]], o = origin(el, dim), x = (b ? b[0] : 0) + (o[0] ?? (b ? dim()[0] / 2 : 0)), y = (b ? b[1] : 0) + (o[1] ?? (b ? dim()[1] / 2 : 0));
  const m = mul(mul([1, 0, 0, 1, x, y], read(css, dim)), [1, 0, 0, 1, -x, -y]);
  return `matrix(${m.map(short).join(" ")})`;
};
const inlineBlock = (e) => e.nodeType === 1 && e.restyled && /^inline-(block|flex)$/.test(e.style.getPropertyValue("display"));
const unseen = (e) => { if (!e.restyled || e.namespaceURI === SVG) return false; const m = e.style && e._decl._map; return /^rect\(\s*0/.test(m.get("clip") || "") || m.get("width") === "1px" && m.get("height") === "1px" && m.get("overflow") === "hidden"; };
const line = (el) => { const k = el.childNodes.filter((c) => c.nodeType === 1 && !unseen(c)); return k.length > 0 && k.every(inlineBlock) && el.childNodes.every((c) => c.nodeType !== 3 || !c._data.trim()); };
const flat = (el, m) => {
  const out = [];
  let tf = "", dim = false;
  for (let [k, v] of m) {
    if (DROP.has(k) || k.startsWith("-moz") || k.startsWith("-ms")) continue;
    if (k === "visibility") { dim = v === "hidden" || v === "collapse"; continue; }
    if (k === "transform") { tf = v; continue; }
    if (k === "translate" || k === "rotate" || k === "scale") continue;
    if (k === "display" && v === "inline-block") continue;
    if (k === "border-width" && num(v) === 0) continue;
    if (k === "position" && v === "fixed") v = "absolute";
    if (k === "filter" && /^(blur\(0(px)?\)|none|)$/.test(v)) v = "blur(0px)";
    if (k === "transform-origin") v = v.split(/\s+/).slice(0, 2).join(" ");
    if (k === "font") no("the css shorthand font", "Set font-size, font-family and font-weight");
    out.push([k, v]);
  }
  const one = (k) => { const v = m.get(k); return !v || v === "none" ? "" : k === "rotate" ? `rotate(${v})` : `${k}(${v.split(/\s+/).slice(0, 2).join(", ")})`; };
  tf = [one("translate"), one("rotate"), one("scale"), tf === "none" ? "" : tf].filter(Boolean).join(" ");
  if (tf) {
    tf = steps(tf).map(([f, a]) => {
      if (f === "translate3d") return `translate(${a[0]}, ${a[1]})`;
      if (f === "translate" && a.length === 1) return `translate(${a[0]}, 0px)`;
      if (f === "scale3d") return `scale(${a[0]}, ${a[1]})`;
      if (f === "rotateZ") return `rotate(${a[0]})`;
      if (f === "translateZ" || f === "perspective") return "";
      if (f === "matrix" || f === "matrix3d") {
        const [p, q, r, s, x, y] = f === "matrix" ? a.map(num) : [0, 1, 4, 5, 12, 13].map((i) => num(a[i]));
        const sx = Math.hypot(p, q), sy = (p * s - q * r) / (sx || 1), g = Math.atan2(q, p) * 180 / Math.PI;
        if (Math.abs(p * r + q * s) > 1e-4 * Math.max(1, sx * Math.abs(sy))) no("a skewed css matrix() on an HTML element", "Skew a shape inside <svg>, or use rotate and scale");
        return `translate(${short(x)}px, ${short(y)}px) rotate(${short(g)}deg) scale(${short(sx)}, ${short(sy)})`;
      }
      return `${f}(${a.map((v) => /^(translate)/.test(f) && /^-?[\d.e-]+$/.test(v) ? v + "px" : /^rotate/.test(f) && /^-?[\d.e-]+$/.test(v) ? v + "deg" : v).join(", ")})`;
    }).filter(Boolean).join(" ");
    if (tf) out.push(["transform", tf]);
  }
  if (dim) { const i = out.findIndex((x) => x[0] === "opacity"); if (i >= 0) out.splice(i, 1); out.push(["opacity", "0"]); }
  if (el && line(el)) {
    const al = down(el, "text-align"), chars = el.childNodes.some((c) => c.nodeType === 3);
    const f = face(el); f.size = fontOf(el); f.space = spaced(el, f);
    out.push(["display", "flex"], ["flex-wrap", inlineBlock(el) ? "nowrap" : "wrap"], ["column-gap", chars ? `${short(wide("n n", f) - wide("nn", f))}px` : "0px"], ["justify-content", al === "center" ? "center" : al === "right" || al === "end" ? "flex-end" : "flex-start"]);
  }
  if (el && inlineBlock(el) && line(el.parentNode) && !m.has("width") && el.childNodes.length && el.childNodes.every((c) => c.nodeType === 3) && !/\s/.test(el.textContent.trim())) {
    const f = face(el); f.size = fontOf(el); f.space = spaced(el, f);
    let before = "";
    for (let n = el.previousSibling; n && !(n.nodeType === 3 && /\s/.test(n._data)); n = n.previousSibling) before = n.textContent + before;
    if (down(el, "text-transform") !== "uppercase") out.push(["width", `${short(wide(before + el.textContent.trim(), f) - wide(before, f))}px`], ["white-space", "nowrap"]);
  }
  return out;
};
const CANT = { "marker-end": "Draw the arrow head as its own path", "marker-start": "Draw the arrow head as its own path", "marker-mid": "Draw the marks as their own shapes", filter: "Put the effect in css on the whole <svg>: filter: blur(4px)", mask: "Use a clipPath with shapes" };
const shape = (el) => {
  const svg = el.namespaceURI === SVG && el.localName !== "svg";
  const css = el.restyled ? el.style && el._decl._map : null;
  if (css ? css.get("display") === "none" : /(^|;)\s*display\s*:\s*none/i.test(el.getAttribute("style") || "")) return null;
  if (svg && el.getAttribute("display") === "none" && !css?.get("display")) return null;
  if (unseen(el)) return null;
  const out = new Map();
  if (!svg) {
    for (const [k, v] of vary(el)) if (k !== "style" || !css) out.set(k, v);
    if (el.localName === "svg" && el.raw === undefined) {
      const w = el.getAttribute("width"), h = el.getAttribute("height"), s = [];
      if (!el.hasAttribute("viewBox")) out.set("viewBox", `0 0 ${num(w) || 300} ${num(h) || 150}`);
      for (const [k, v] of [["width", w], ["height", h]]) if (v && !(css?.has(k)) && !value(el, k)) s.push([k, /[a-z%]$/i.test(v) ? v : `${v}px`]);
      if (css || s.length || el.attrs.has("style")) { const m = css || readCss(el.getAttribute("style") || ""); out.set("style", [...s, ...flat(el, m)].map(([k, v]) => `${k}: ${v}`).join("; ")); }
      return out;
    }
    if (css || line(el)) { const s = flat(el, css || readCss(el.getAttribute("style") || "")).map(([k, v]) => `${k}: ${v}`).join("; "); if (s) out.set("style", s); else out.delete("style"); }
    return out;
  }
  const rest = new Map(css || (el.attrs.has("style") ? readCss(el.getAttribute("style")) : [])), strong = [];
  for (const [k, v] of vary(el)) if (k !== "style") out.set(k, v);
  if (el.raw !== undefined && !css && !el.touched) { if (el.attrs.has("style")) out.set("style", el.getAttribute("style")); return out; }
  for (const k of [...rest.keys()]) if (PAINT.includes(k)) { out.set(k, rest.get(k).replace(/px$/, "")); strong.push(k); rest.delete(k); }
  if (rest.get("visibility") === "hidden" || out.get("visibility") === "hidden") out.set("opacity", "0");
  if (out.get("display") === "none") return null;
  const tf = cssTurn(el);
  if (css && (rest.has("transform") || rest.has("translate") || rest.has("rotate") || rest.has("scale"))) {
    if (tf) out.set("transform", css2svg(el, tf));
    for (const k of ["transform", "translate", "rotate", "scale", "transform-origin"]) rest.delete(k);
  }
  for (const k of [...rest.keys()]) if (DROP.has(k) || k === "visibility" || k === "display") rest.delete(k);
  if (el.localName === "text" || el.localName === "tspan") {
    const f = fontSvg(el);
    for (const [k, v] of f) { out.set(k, v); rest.delete(k); }
    const s = num(out.get("font-size")) || 16;
    for (const k of ["dx", "dy", "x", "y"]) if (/em$/.test(out.get(k) || "") && el.localName === "text") out.set(k, short(num(out.get(k)) * s));
    const b = out.get("alignment-baseline") || rest.get("dominant-baseline") || rest.get("alignment-baseline");
    if (b && !out.has("dominant-baseline")) out.set("dominant-baseline", b);
    const base = out.get("dominant-baseline");
    if (base === "hanging" || base === "text-before-edge") { out.set("dy", short(num(out.get("dy")) + s * 0.73)); out.delete("dominant-baseline"); }
    if (/^stroke/.test(rest.get("paint-order") || out.get("paint-order") || "")) out.set("data-pf-under", "1");
    out.delete("paint-order");
    for (const k of ["dominant-baseline", "alignment-baseline", "white-space", "text-shadow", "paint-order"]) rest.delete(k);
  }
  const dash = out.get("stroke-dasharray"), off = out.get("stroke-dashoffset");
  if (dash !== undefined || off !== undefined) {
    const long = out.has("pathLength") ? call("length", outline(el), "0") / (num(out.get("pathLength")) || 1) : 1;
    const d = (dash || "none").split(/[\s,]+/).filter(Boolean).map((v) => num(v) * long);
    out.set("stroke-dasharray", dash === "none" || !dash || d.every((v) => v === 0) ? "none" : (d.length % 2 ? [...d, ...d] : d).map(short).join(" "));
    out.set("stroke-dashoffset", short(num(off || "0") * long));
  }
  for (const k of Object.keys(CANT)) { const v = out.get(k) ?? rest.get(k); if (v && v !== "none") no(`${k} on <${el.localName}>`, CANT[k]); }
  if (/^url/.test(out.get("fill") || "")) { const g = document.querySelector((/#[^"')]+/.exec(out.get("fill")) || ["#-"])[0]); if (g && !/gradient$/i.test(g.localName)) no(`a <${g.localName}> as fill`, "Use a colour or a gradient"); }
  if (strong.length) out.set("data-pf-css", strong.join(" "));
  const s = [...rest].filter(([, v]) => v !== "").map(([k, v]) => `${k}: ${v}`).join("; ");
  if (s) out.set("style", s);
  return out;
};
const fontSvg = (el) => {
  const out = [];
  for (const k of ["font-size", "font-family", "font-weight", "text-anchor"]) {
    let v = "";
    for (let n = el; n?.nodeType === 1 && !v; n = n.parentNode) { v = value(n, k); if (n.localName === "svg" && (k !== "font-size" || v)) { if (!v && k === "text-anchor") break; if (v) break; } if (n.localName === "scene") break; }
    if (v && v !== "inherit") out.push([k, k === "font-size" ? short(/em$|%$/.test(v) ? fontOf(el) : num(v)) : v]);
  }
  if (!out.some((x) => x[0] === "font-size")) out.push(["font-size", short(fontOf(el))]);
  return out;
};

const inText = (el) => el.namespaceURI !== SVG && INLINE.has(el.localName) && el.parentNode && el.parentNode.localName !== "scene" && !line(el.parentNode) && !/flex|grid/.test(value(el.parentNode, "display") || "");
const kids = (el) => el.childNodes.filter((c) => c.nodeType === 3 ? c._data !== "" : c.nodeType === 1 && c.localName !== "script" && shape(c) !== null);
const enter = (el, f) => {
  const r = { id: ++uids, el, born: f, gone: null, was: null, steps: new Map(), kids: [], text: null, words: null };
  if (el.nodeType === 3) { r.text = el.raw ?? words(el._data); r.blank = !el._data.trim(); el.rec = r; el.self = el.list = el.below = false; return r; }
  r.now = shape(el) || new Map();
  const k = el.localName === "canvas" ? [] : kids(el);
  if (k.length && k.every((c) => c.nodeType === 3)) r.words = k.map((c) => c.raw ?? words(c._data)).join("");
  else r.kids = k.map((c) => enter(c, f));
  for (const c of el.childNodes) { c.self = c.list = c.below = false; if (c.localName === "script") c.rec = null; }
  if (el.localName === "canvas") r.draws = [[f, el.paint()]];
  r.first = new Map(r.now);
  r.untouched = el.raw !== undefined && !el.restyled && !el.touched && !line(el);
  el.rec = r; el.self = el.list = el.below = false;
  return r;
};
const leaveRec = (r, f) => { r.gone = f; };
const push = (r, k, f, v) => { let s = r.steps.get(k); if (!s) r.steps.set(k, s = [[r.born, r.first.get(k) ?? null]]); if (s[s.length - 1][0] === f) s[s.length - 1][1] = v; else s.push([f, v]); weight += (v?.length ?? 1) + 8; };
let weight = 0;
const IGNORE = /^(data-(?!pf)|aria-|title$|role$|tabindex$|id$|alt$|pathLength$|cursor$|pointer-events$|xmlns|version$|focusable$|lang$|name$|vector-effect$|shape-rendering$)/;
const DEFS = /^(defs|clippath|lineargradient|radialgradient|pattern|symbol|mask)$/;
const stuck = (el) => { for (let n = el; n?.nodeType === 1; n = n.parentNode) if (DEFS.test(n.localName.toLowerCase())) no(`changing <${el.localName}> inside <${n.localName}> over time`, "Change the shape that uses it: its fill, opacity or transform. In a <clipPath> the numbers of a shape (x, width, r, d) can change"); };
const same = (el, r, f) => {
  const now = shape(el), svg = el.namespaceURI === SVG && el.localName !== "svg";
  for (const k of new Set([...r.now.keys(), ...now.keys()])) {
    const a = r.now.get(k) ?? null, b = now.get(k) ?? null;
    if (a === b || IGNORE.test(k)) continue;
    if (svg && SHAPE.has(k)) {
      if (k === "transform" && el.parentNode?.localName.toLowerCase() === "clippath") stuck(el);
      if (el.localName === "g" && k !== "transform" && k !== "opacity") return false;
      if (el.localName === "text" && !["x", "y", "transform", "opacity", "fill", "stroke", "stroke-width", "fill-opacity", "stroke-opacity"].includes(k)) return false;
      if ((k === "fill" || k === "stroke") && /url\(/.test(a + b)) return false;
      push(r, k, f, b);
      continue;
    }
    if (svg && k === "data-pf-css") { if (a === null || b === null) { r.first.set(k, [a, b].filter(Boolean).join(" ")); } continue; }
    if (k === "style" && el.localName !== "canvas") {
      const x = readCss(a || ""), y = readCss(b || "");
      for (const p of new Set([...x.keys(), ...y.keys()])) if (x.get(p) !== y.get(p)) {
        if (p.startsWith("animation") || p === "z-index" || p === "position" || p.startsWith("--")) return false;
        if (PASS.has(p) && el.childNodes.some((c) => c.nodeType === 1)) return false;
        if (inText(el) && !/^(opacity|transform|filter|color|background|background-color)$/.test(p)) return false;
      }
      push(r, k, f, b);
      continue;
    }
    if (k === "style") { push(r, k, f, b); continue; }
    return stuck(el), false;
  }
  r.now = now;
  return true;
};
const twins = (n, old) => { if (n.kids.length !== old.kids.length) return; n.kids.forEach((k, i) => { const o = old.kids[i]; if (k.text === null && o.text === null && k.was === null && k.el !== o.el && k.el.localName === o.el.localName && !value(k.el, "animation")) { k.was = o.id; twins(k, o); } }); };
const note = (el, f) => {
  const r = el.rec;
  if (el.localName === "canvas") { if (el.self && !same(el, r, f)) return false; const p = el.paint(), last = r.draws[r.draws.length - 1]; if (p.length !== last[1].length || p.some((x, i) => x !== last[1][i])) { r.draws.push([f, p]); weight += p.reduce((a, x, i) => a + (x === last[1][i] ? 8 : x.length), 0); } el.self = el.list = el.below = false; return true; }
  if (el.self) { if (!same(el, r, f)) return false; }
  if (el.below && !el.list) el.list = el.childNodes.some((c) => c.nodeType === 1 && c.self && c.localName !== "script" && (shape(c) === null) !== (!c.rec || c.rec.gone !== null));
  if (el.list) {
    if (el.localName.toLowerCase() === "clippath") stuck(el);
    const want = kids(el), inside = inText(el);
    const txt = want.length > 0 && want.every((c) => c.nodeType === 3);
    const had = r.words !== null || r.kids.length === 0;
    if (txt && had) {
      const w = want.map((c) => c.raw ?? words(c._data)).join("");
      if (w !== (r.words ?? "")) return false;
    } else if (!want.length && r.words !== null) return false;
    else if (r.words !== null) return false;
    else {
      const old = r.kids.filter((k) => k.gone === null), index = new Map(old.map((k, i) => [k.el, i]));
      if (want.some((c) => c.nodeType === 3 && c._data.trim()) || old.some((k) => k.text !== null && !k.blank) || inside || want.some((c) => c.nodeType === 1 && inText(c)) || old.some((k) => k.text === null && inText(k.el))) {
        if (want.length !== old.length || want.some((c, i) => old[i].el !== c || c.nodeType === 3 && (c.raw ?? words(c._data)) !== old[i].text)) return false;
      } else {
        const elems = want.filter((c) => c.nodeType === 1);
        let last = -1; const keep = new Set();
        for (const c of elems) { const i = index.get(c); if (i !== undefined && i > last) { keep.add(c); last = i; } }
        const past = old.filter((k) => k.text === null);
        for (const k of past) if (!keep.has(k.el)) leaveRec(k, f);
        let at = 0;
        for (const [j, c] of elems.entries()) {
          if (keep.has(c)) { at = r.kids.indexOf(c.rec) + 1; continue; }
          const was = index.has(c) ? c.rec : null, n = enter(c, f);
          const like = was ?? (past[j] && !keep.has(past[j].el) && !want.includes(past[j].el) && past[j].el.localName === c.localName && past[j].el.id === c.id && !value(c, "animation") && !value(c, "animation-name") ? past[j] : null);
          if (like) {
            n.was = like.id; twins(n, like);
            const next = r.kids.indexOf(like) + 1;
            if (next > at && !r.kids.slice(at, next).some((k) => keep.has(k.el) && k.gone === null)) at = next;
          }
          r.kids.splice(at++, 0, n);
        }
      }
    }
  }
  if (el.below) for (const c of el.childNodes) {
    if (c.nodeType !== 1 || !c.rec || c.rec.gone !== null || !(c.self || c.list || c.below) || c.rec.born === f) continue;
    if (!note(c, f)) {
      if (inText(c)) return false;
      const was = c.rec, i = r.kids.indexOf(was);
      leaveRec(was, f);
      const n = enter(c, f);
      n.was = was.id;
      r.kids.splice(i + 1, 0, n);
      weight += 200;
    }
  }
  el.self = el.list = el.below = false;
  return true;
};
const code = (steps, bar) => steps.map(([f, v]) => `${f} ${v === null ? "~" : bar ? v.replace(/\\/g, "\\\\").replace(/\|/g, "\\p") : v}`).join("|");
const known = (css) => css.replace(/[\w-]+\s*:\s*intrinsic\s*;?/g, "");
const put = (r, up) => {
  if (r.el?.localName === "style" && r.el.raw === undefined) return `<style>${known(r.el.textContent)}</style>`;
  if (r.text !== null) return r.text;
  const el = r.el, part = r.gone !== null || r.born > up.born || r.was !== null;
  const inner = () => r.words !== null ? r.words : r.kids.map((k) => put(k, r)).join("");
  let tag = el.localName;
  if (r.untouched && !r.steps.size && !part && tag !== "canvas" && !r.fixed) { if (el.raw === undefined) return ""; return filled(el, inner()); }
  const a = new Map(r.first);
  for (const [k, s] of r.steps) if (k === "style") a.set("data-pf-style", code(s, true)); else a.set(k, `{@${code(s)}}`);
  if (r.steps.size || part || r.live) a.set("data-pf", [r.id, r.born > up.born || r.was !== null ? r.born : "-", r.gone ?? "-", r.was ?? "-"].join(" "));
  if (el.namespaceURI === SVG) for (const [k, to] of [["stroke-dashoffset", "data-pf-slide"], ["stroke-dasharray", "data-pf-dash"], ["fill-rule", "data-pf-rule"]]) if (a.has(k)) { if (a.get(k) !== "none" && !(k === "fill-rule" && a.get(k) !== "evenodd") && !(k === "stroke-dashoffset" && a.get(k) === "0")) a.set(to, a.get(k)); a.delete(k); }
  let more = "";
  if (tag === "canvas") {
    const w = num(el.getAttribute("width")) || 300, h = num(el.getAttribute("height")) || 150;
    tag = "svg"; a.set("viewBox", `0 0 ${w} ${h}`); a.delete("width"); a.delete("height");
    const css = readCss(r.first.get("style") || ""), size = [];
    if (!css.has("width") && !value(el, "width")) size.push(`width: ${w}px`);
    if (!css.has("height") && !value(el, "height")) size.push(`height: ${h}px`);
    if (size.length) a.set("style", [r.first.get("style"), ...size].filter(Boolean).join("; "));
    const defs = el.defs(), most = Math.max(...r.draws.map((d) => d[1].length)), whole = most > 600;
    const runs = Array.from({ length: whole ? 1 : most }, () => []);
    for (const [f, items] of r.draws) runs.forEach((run, j) => {
      const now = whole ? items.join("") : items[j] ?? "", last = run[run.length - 1];
      if (last && last.svg === now) return;
      if (last) last.gone = f;
      run.push({ svg: now, born: f, gone: "-" });
    });
    more = defs + runs.map((run) => { let was = null; return run.map((x) => { if (!x.svg) { was = null; return ""; } const clips = whole ? [] : /^(?:<g clip-path="[^"]*">)*/.exec(x.svg)[0].split(/(?=<g )/).filter(Boolean), body = x.svg.slice(clips.join("").length, clips.length ? -4 * clips.length : undefined), kind = /^<(\w+)/.exec(body)?.[1], id = ++uids, clip = clips.pop() ?? "<g>", out = `${clips.join("")}${clip.slice(0, -1)} class="canvas" data-pf="${id} ${x.born} ${x.gone} ${was && was[1] === kind ? was[0] : "-"}">${body}</g>${"</g>".repeat(clips.length)}`; was = [id, kind]; return out; }).join(""); }).join("");
  }
  const open = `<${tag}${[...a].filter(([, v]) => v !== null).map(([k, v]) => ` ${k}="${quoted(v)}"`).join("")}>`;
  return VOID.has(tag) ? open : `${open}${more || inner()}</${tag}>`;
};

const seconds = (v) => { v = String(v ?? "").trim(); return /ms$/.test(v) ? num(v) / 1000 : /^[\d.]+s?$/.test(v) ? num(v) : null; };
const items = (el) => { const out = []; (function walk(n) { for (const c of n.childNodes) if (c.nodeType === 1) { if (c.localName === "script" || c.localName === "draw") out.push(c); else walk(c); } })(el); return out; };
const jobs = [];
const job = (el) => { jobs.push(el); const s = /^(module|importmap)$/.test(el.getAttribute("type") || "") ? el.getAttribute("type") : el.localName === "draw" ? "draw" : /json|text\/(?!javascript)/.test(el.getAttribute("type") || "") ? "data" : "script"; return { n: jobs.length - 1, kind: s, src: el.getAttribute("src"), line: el.line || 1, text: el.localName === "draw" || s === "data" ? "" : el.textContent }; };
const setOwner = (i) => { owner = i >= 0 ? scenes[i] : null; };
G.__page = {
  open(src) {
    holder = new DocumentFragment();
    head = make("head", HTML); head.parentNode = holder;
    for (const n of parse(src, HTML, null)) { n.parentNode = holder; holder.childNodes.push(n); }
    film = first(holder, (e) => e.localName === "film");
    if (!film) throw new PageError("there is no <film> element");
    size = [num(film.getAttribute("width")) || 1080, num(film.getAttribute("height")) || 1920]; fps = num(film.getAttribute("fps")) || 30;
    film.ready = true;
    body = first(film, (e) => e.localName === "scene");
    return JSON.stringify(items(film).filter((e) => !e.closest("scene")).map(job));
  },
  scenes() {
    let at = 0, before = 0;
    scenes = film.childNodes.filter((c) => c.localName === "scene").map((node, i) => {
      const d = seconds(node.getAttribute("duration"));
      if (!d) throw new PageError(`<scene${node.id ? ` id="${node.id}"` : ""}> needs a duration in seconds, like duration="4s", when a film has scripts that use the page. A scene that lasts as long as its voice or its story does not work with them: write the number that "facts" shows`);
      const e = (node.getAttribute("enter") || "").trim().split(/\s+/);
      let over = i && e[0] && e[0] !== "cut" ? e.slice(1).map(seconds).find((x) => x !== null) ?? 0.5 : 0;
      over = Math.min(over, Math.min(d, before) / 2);
      const s = { i, node, start: at - over, dur: d, each: [], root: null };
      at = s.start + d; before = d;
      return s;
    });
    total = at;
    if (!scenes.length) throw new PageError("the film has no <scene>");
    return JSON.stringify({ fps, total, scenes: scenes.map((s) => ({ start: s.start, dur: s.dur, jobs: items(s.node).map(job) })) });
  },
  begin(i, n) { setOwner(i); current = jobs[n]; misses.length = 0; },
  end() { current = null; owner = null; },
  draw(n) {
    const el = jobs[n], name = el.getAttribute("js") || "", s = owner, long = seconds(el.getAttribute("for")) ?? s?.dur;
    if (!name) throw new PageError('<draw> needs js="name": the name of a function(t, frame) that returns svg shapes as a string');
    const f = G[name] ?? (0, eval)(`typeof ${name} === "function" ? ${name} : undefined`);
    if (typeof f !== "function") throw new PageError(`<draw js="${name}"> is not a function. Define it in a <script> before`);
    const count = Math.max(1, Math.round(long * fps)), all = [];
    for (let k = 0; k < count; k++) { const v = f(k / fps, k); if (v != null && typeof v !== "string") throw new PageError(`${name}(t) must return the shapes as a string, like \`<circle .../>\``); all.push(v ?? ""); }
    const kept = ["id", "class", "style", "opacity", "transform"].filter((k) => el.hasAttribute(k)).map((k) => ` ${k}="${quoted(el.getAttribute(k))}"`).join("");
    let was = "-", out = `<g data-draw="${name}"${kept}>`;
    for (let k = 0; k < count;) { let j = k + 1; while (j < count && all[j] === all[k]) j++; if (all[k].trim()) { const id = ++uids; out += `<g data-pf="${id} +${k} ${j < count ? "+" + j : "-"} ${was}">${all[k]}</g>`; was = id; } k = j; }
    const t = new Text("", out + "</g>"); t._data = "drawing";
    el.replaceWith(t);
  },
  emit(html) {
    if (!current) no("emit() after the script has run", "Make elements with document.createElement, or call emit() directly in the <script>");
    given = true;
    let made;
    try { made = parse(String(html), current.namespaceURI === SVG ? SVG : current.parentNode.namespaceURI, null); } finally { given = false; }
    for (const n of made) current.parentNode.insertBefore(n, current);
    if (owner) for (const n of made) for (const d of n.localName === "draw" ? [n] : n.nodeType === 1 ? items(n).filter((e) => e.localName === "draw") : []) G.__page.draw(jobs.push(d) - 1);
  },
  time(s) { clock = s * 1000; },
  next(until) {
    let best = null;
    for (const t of timers) if (t.at <= until * 1000 + 1e-6 && (!best || t.at < best.at || t.at === best.at && t.id < best.id)) best = t;
    if (!best) { clock = Math.max(clock, until * 1000); return 0; }
    clock = Math.max(clock, best.at);
    if (best.again) best.at = clock + best.again; else timers = timers.filter((t) => t !== best);
    owner = best.owner;
    misses.length = 0;
    try { best.f.apply(G, best.args); } finally { owner = null; }
    return 1;
  },
  frame(f) {
    frame = f;
    const t = f / fps;
    paused = [];
    for (const e of heads.each) paused.push({ owner: null, f: () => e.f(t, f) });
    for (const s of scenes) if (t >= s.start - 1e-9 && t < s.start + s.dur - 1e-9) for (const e of s.each) paused.push({ owner: s, f: () => e.f(Math.max(0, t - s.start), Math.round((t - s.start) * fps)) });
    paused = [...frames, ...paused]; frames = [];
    return paused.length;
  },
  turn() { const x = paused.shift(); if (!x) return 0; owner = x.owner; misses.length = 0; try { x.f.call(G, Math.max(clock, 0.001)); } finally { owner = null; } return paused.length + 1; },
  idle() { return !frames.length && !timers.length && !heads.each.length && !scenes.some((s) => s.each.length); },
  record(f) {
    const t = f / fps;
    for (const s of scenes) {
      if (t < s.start - 1e-9 || t >= s.start + s.dur - 1e-9) continue;
      owner = s;
      if (!s.root) { s.root = enter(s.node, f); s.root.born = f; continue; }
      if (s.node.self || s.node.list || s.node.below) if (!note(s.node, f)) no(`changing <scene> itself over time`, "Put a full-size <div> in the scene and change that");
    }
    owner = null;
    if (weight > 3e8) throw new PageError("the scripts change more than 300 MB of drawing in this film. Draw fewer shapes per frame, or shorten the film");
  },
  close() {
    const fine = /:(first|last|only|nth)|[+~]/;
    const odd = rules().filter((r) => fine.test(r[3]));
    if (odd.length) for (const s of scenes) (function walk(r) { const some = r.kids.some((k) => k.text === null && (k.gone !== null || k.born > r.born)); for (const k of r.kids) if (k.text === null) { if (some) for (const o of odd) if (fits(k.el, o[0][0])) no(`the css selector "${o[3]}" on elements that a script adds or removes over time`, "Give the element its own class"); walk(k); } })(s.root);
    const out = (n) => {
      if (n.nodeType !== 1) return n.nodeType === 3 ? n.raw ?? words(n._data) : n.raw ?? "";
      if (n === film) return `${n.raw && !n.touched && !n.restyled ? n.raw : `<film${vary(n).map(([k, v]) => ` ${k}="${quoted(v)}"`).join("")}>`}${head.childNodes.filter((c) => c.localName === "style").map((c) => `<style>${known(c.textContent)}</style>`).join("")}${n.childNodes.map((c) => { if (c.localName === "script") return ""; const s = scenes.find((s) => s.node === c); if (s) return `${s.root ? put(s.root, s.root) : ""}`; if (c.nodeType === 1 && !["style", "audio", "sound", "camera", "voice"].includes(c.localName)) no(`<${c.localName}> put straight into <film>`, "Append it to an element inside a <scene>"); return out(c); }).join("")}</film>`;
      if (n.localName === "script") return "";
      if (n.raw !== undefined) return filled(n, n.childNodes.map(out).join(""));
      return `<${n.localName}${vary(n).map(([k, v]) => ` ${k}="${quoted(v)}"`).join("")}>${VOID.has(n.localName) ? "" : `${n.childNodes.map(out).join("")}</${n.localName}>`}`;
    };
    return holder.childNodes.map(out).join("");
  },
  hint(m) {
    const w = /['"]?([\w$]+)['"]? is not defined/.exec(m);
    if (w && gone[w[1]]) return `${w[1]} is not in the film's page. ${gone[w[1]]}`;
    if (/not a function|cannot read|not an object|not a constructor|undefined|null/i.test(m) && misses.length) { const [k, on] = misses[misses.length - 1]; const name = on === document ? "document" : on?.nodeType === 1 ? `<${on.localName}>` : on?.nodeType === 3 ? "a text node" : "an event target"; return `${m}. The last thing asked of the film's page that it does not have: ${name}.${String(k)}. Use another function of the library, or set the element's attributes and styles yourself`; }
    return "";
  },
  size: () => weight,
};
G.emit = (h) => G.__page.emit(h);
})();
