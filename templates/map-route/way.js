function findWay(map, from, to) {
  const W = map.across, D = map.down, n = W * D, high = (i) => map.heights[i] / 1000;
  const cell = (p) => Math.round(p[0] / 100 * (W - 1)) + W * Math.round(p[1] / 100 * (D - 1));
  const step = map.wide / (W - 1), cost = new Float64Array(n).fill(1e9), back = new Int32Array(n).fill(-1);
  const a = cell(from), b = cell(to), heap = [[0, a]];
  cost[a] = 0;
  const put = (v) => { let i = heap.push(v) - 1; while (i && heap[(i - 1) >> 1][0] > v[0]) { heap[i] = heap[(i - 1) >> 1]; i = (i - 1) >> 1; } heap[i] = v; };
  const take = () => { const top = heap[0], v = heap.pop(); if (heap.length) { let i = 0; for (;;) { let c = 2 * i + 1; if (c >= heap.length) break; if (c + 1 < heap.length && heap[c + 1][0] < heap[c][0]) c++; if (heap[c][0] >= v[0]) break; heap[i] = heap[c]; i = c; } heap[i] = v; } return top; };
  const near = [[1, 0], [-1, 0], [0, 1], [0, -1], [1, 1], [1, -1], [-1, 1], [-1, -1], [2, 1], [2, -1], [-2, 1], [-2, -1], [1, 2], [-1, 2], [1, -2], [-1, -2]];
  while (heap.length) {
    const [c, i] = take();
    if (i === b) break;
    if (c > cost[i]) continue;
    const x = i % W, z = (i - x) / W;
    for (const [dx, dz] of near) {
      const u = x + dx, v = z + dz;
      if (u < 0 || v < 0 || u >= W || v >= D) continue;
      const j = u + W * v, long = Math.hypot(dx, dz) * step, climb = Math.abs(high(j) - high(i)) / long;
      const next = c + long * (1 + 5 * climb * climb + 2 * climb + (high(j) < 0.03 ? 2.5 : 0));
      if (next < cost[j]) { cost[j] = next; back[j] = i; put([next, j]); }
    }
  }
  let line = [];
  for (let i = b; i >= 0; i = back[i]) line.unshift([i % W, Math.floor(i / W)]);
  for (let k = 0; k < 4; k++) line = line.map((p, i) => i && i < line.length - 1 ? [0, 1].map((c) => (line[i - 1][c] + 2 * p[c] + line[i + 1][c]) / 4) : p);
  const ground = (x, z) => { const i = Math.min(W - 2, Math.floor(x)), j = Math.min(D - 2, Math.floor(z)), u = x - i, v = z - j, h = (a, b) => high(a + W * b); return Math.max(0, (h(i, j) * (1 - u) + h(i + 1, j) * u) * (1 - v) + (h(i, j + 1) * (1 - u) + h(i + 1, j + 1) * u) * v); };
  const fine = [];
  line.forEach((p, i) => { if (!i) { fine.push(p); return; } const q = line[i - 1], m = Math.max(1, Math.ceil(Math.hypot(p[0] - q[0], p[1] - q[1]) / 0.6)); for (let k = 1; k <= m; k++) fine.push([q[0] + (p[0] - q[0]) * k / m, q[1] + (p[1] - q[1]) * k / m]); });
  return fine.map(([x, z]) => [(x / (W - 1) - 0.5) * map.wide, ground(x, z), (z / (D - 1) - 0.5) * map.deep]);
}
