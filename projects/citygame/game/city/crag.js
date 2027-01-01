// The plan of Warren, as if it had been cut out of a rock: first how far the rock reaches on every floor, then the few rooms the
// size of a square, the stairwells and the lanes that are carved out of it, and last the blocks, which take all that is left
// beside them. Everything is counted in window bays: bay (u, v) is the square round (u, v) * M, floor f lies between f and f + 1.
const CU = 29, CV = 22, CW2 = 2 * CU + 1, CN = CW2 * (2 * CV + 1), CTOP = 32, STREETS = [0, 3, 5, 8, 11, 15];
const bayAt = (u, v) => (v + CV) * CW2 + u + CU, bayU = i => i % CW2 - CU, bayV = i => (i / CW2 | 0) - CV, inRock = (u, v) => Math.abs(u) <= CU && Math.abs(v) <= CV;
const BESIDE = [[1, 0], [-1, 0], [0, 1], [0, -1]];
/** Smooth noise between 0 and 1. */
const wavy = seed => { const g = (i, j) => rng(seed + (i * 977 + j) * 31)(), e = t => t * t * (3 - 2 * t); return (x, y) => { const i = Math.floor(x), j = Math.floor(y), a = e(x - i), b = e(y - j); return lerp(lerp(g(i, j), g(i + 1, j), a), lerp(g(i, j + 1), g(i + 1, j + 1), a), b); }; };
/** The rooms that are carved whole: name, first floor, floor above the last one, and the bays u0, v0, u1, v1 they cover. */
const CAVES = [['tunnel', 2, 4, -CU, -1, CU, 1], ['station', 3, 4, -10, -2, 10, 2], ['well', 5, 9, -3, -2, 5, 2], ['village', 0, 2, -23, 5, -15, 9], ['garden', 11, 14, -21, -14, -13, -9], ['market', 5, 7, 12, -10, 20, -6], ['library', 0, 7, 8, 6, 10, 9]];
/** The Book Well (library.js) has walls of its own round its room: people get in only by its doors, w, e or s, on the floors where a street leads to them. */
const BOOKDOORS = ['we', '', '', 'es', '', 'ws', ''], BOOKROOM = CAVES.find(c => c[0] === 'library');
const bookDoors = f => [...BOOKDOORS[f] || ''].map(k => { const [, , , u0, v0, u1, v1] = BOOKROOM; return k === 'w' ? [u0 - 1, v0 + 2] : k === 'e' ? [u1 + 1, v0 + 2] : [u0 + 1, v1 + 1]; });
const inBooks = (f, u, v) => f < BOOKROOM[2] && u >= BOOKROOM[3] && u <= BOOKROOM[5] && v >= BOOKROOM[4] && v <= BOOKROOM[6];
/** From which street to which the open stairs go, and how many of them there are. */
const FLIGHTS = [[0, 3, 5], [3, 5, 4], [5, 8, 4], [8, 11, 3]];
/** The streets of some levels are two that do not meet: the line parts the third, and higher up there is open air between two peaks. */
const partOf = (f, u, v) => f === 3 ? Math.sign(v) : f > 5 ? u * .7 + v > 0 ? 1 : -1 : 0, PARTS = { 3: ['North', 'South'], 8: ['West', 'East'], 11: ['West', 'East'], 15: ['West', 'East'] };
/** Where a lane of the ground floor leads out through the hull into the dock (dock.js): the bay, and which of BESIDE lies outside. */
const DOCKWAY = { u: 10, v: -20, k: 3 };
let ROCK2 = null;
const crag = () => ROCK2 ??= carve(7);
function carve(seed) {
  const r = rng(seed), n1 = wavy(5), n2 = wavy(99), n3 = wavy(1234), blocks = [], wells = [], floors = [], hill = (u, v, a, b, h, s, t) => h * Math.exp(-((u - a) ** 2 / s + (v - b) ** 2 / t));
  const height = (u, v) => 6 + hill(u, v, -13, -8, 19, 95, 70) + hill(u, v, 14, 9, 13, 80, 60) + hill(u, v, -20, 13, 5, 40, 40) + 4 * (n1(u / 6 + 50, v / 6 + 50) - .5);
  const deep = (u, v) => 2.2 + hill(u, v, -12, 3, 6, 60, 60) + hill(u, v, 17, -6, 5, 50, 50) + hill(u, v, 4, 12, 4, 30, 20) + 3 * (n3(u / 4 + 40, v / 4 + 40) - .4);
  /** Below 1 inside the outline of floor f. The rock leans out over its foot. */
  const rim = (u, v, f) => { const e = Math.pow(Math.pow(Math.abs(u) / 27, 3.2) + Math.pow(Math.abs(v) / 20.5, 3.2), 1 / 3.2), a = Math.atan2(v, u); return e + .16 * (n2(Math.cos(a) * 3 + 20, Math.sin(a) * 3 + 20 + (f >> 2) * .7) - .5) - (f < 0 ? .09 * f : f < 2 ? 0 : f < 7 ? .055 * Math.min(1, (f - 1) / 3) : .05); };
  const inside = (u, v, f) => inRock(u, v) && rim(u, v, f) < 1 && height(u, v) + 5 > f, cave = (u, v, f) => CAVES.find(c => f >= c[1] && f < c[2] && u >= c[3] && u <= c[5] && v >= c[4] && v <= c[6]) || wells.find(c => f >= c[1] && f < c[2] && u >= c[3] && u <= c[5] && v >= c[4] && v <= c[6]), kept = (u, v, f) => cave(u, v, f) || bookDoors(f).some(q => q[0] === u && q[1] === v);
  // The stairs and the lift of a block take five bays by five on every floor. They come first.
  const fits = (a, b, hi) => { for (let y = b - 2; y <= b + 2; y++) for (let x = a - 2; x <= a + 2; x++) for (let f = 0; f < hi; f++) if (kept(x, y, f) || !inRock(x, y) || rim(x, y, f) >= 1) return false; return true; };
  const alone = (u, v) => !blocks.some(o => { const x = Math.abs(o.u - u), y = Math.abs(o.v - v); return x < 5 + (y < 5) && y < 5 + (x < 5); });
  const put = (u, v) => { let hi = Math.max(5, Math.round(height(u, v) + (r() - .5) * 5 + (r() < .2 ? 4 : 0))); while (hi > 5 && (STREETS.includes(hi) || !fits(u, v, hi))) hi--; if (STREETS.includes(hi)) hi++; if (!fits(u, v, hi)) return false; blocks.push({ id: blocks.length, u, v, hi, turn: r() < .35, wide: r() < .5, lo: r() < .6 ? -1 - Math.floor(Math.pow(r(), .8) * Math.max(1, deep(u, v) * 1.15)) : 0 }); return true; };
  for (const s of [-1, 1]) for (const [v0, j] of [[7, 0], [13, 1], [18, 0]]) for (let u = -25 + (r() * 3 | 0); u <= 25;) { const v = s * (v0 + (j ? (r() * 3 | 0) - 1 : 0)); if (alone(u, v) && put(u, v)) u += pickR(r, [6, 6, 7, 7, 8, 8, 9]); else u++; }
  for (let t = 0; t < 4000; t++) { const u = (r() * CW2 | 0) - CU, v = (r() * (2 * CV + 1) | 0) - CV; if (alone(u, v)) put(u, v); }
  const inCore = (u, v, f) => blocks.some(b => b.hi > f && Math.abs(b.u - u) < 3 && Math.abs(b.v - v) < 3);
  // stairwells: two bays by four, right through the floors between two streets. The first row of bays is where one steps in, above and below.
  for (const [f0, f1, want] of FLIGHTS) for (let t = 0, n = 0; t < 9000 && n < want; t++) {
    const k = r() * 4 | 0, u = (r() * CW2 | 0) - CU, v = (r() * (2 * CV + 1) | 0) - CV, [w, d] = k & 1 ? [4, 2] : [2, 4], q = [u, v, u + w - 1, v + d - 1]; if (f1 === 3 || f0 === 3 ? Math.sign(v) !== (n & 1 ? 1 : -1) || q[3] * v <= 0 : false) continue;
    let ok = true; for (let y = q[1] - 1; y <= q[3] + 1 && ok; y++) for (let x = q[0] - 1; x <= q[2] + 1 && ok; x++) for (let f = f0; f <= f1; f++) { const edge = x < q[0] || x > q[2] || y < q[1] || y > q[3]; if (!inside(x, y, f) || kept(x, y, f) || !edge && inCore(x, y, f)) { ok = false; break; } } if (!ok || wells.some(o => Math.hypot(o[3] - u, o[4] - v) < 9 && o[2] >= f0 && o[1] <= f1)) continue;
    // k: which way the steps go in, away from the first row; 0 = +v, 1 = +u, 2 = -v, 3 = -u
    const front = []; for (let y = q[1]; y <= q[3]; y++) for (let x = q[0]; x <= q[2]; x++) if ([y === q[1], x === q[0], y === q[3], x === q[2]][k]) front.push(bayAt(x, y)); const [dx, dy] = [[0, -1], [-1, 0], [0, 1], [1, 0]][k]; if (front.some(i => [f0, f1].some(f => { const x = bayU(i) + dx, y = bayV(i) + dy; return !inside(x, y, f) || cave(x, y, f) || inCore(x, y, f); }))) continue; wells.push(Object.assign(['stairs', f0, f1, ...q], { front, k })); n++;
  }
  const roofs = new Uint8Array(CN); let prev = null; // roofs: nothing is ever built on top of a block
  for (let f = 0; f < CTOP; f++) {
    const way = STREETS.includes(f) ? lanes(f) : new Uint8Array(CN), own = new Int16Array(CN).fill(-1), rock = new Uint8Array(CN); if (prev) for (const b of blocks) if (b.hi === f) for (let i = 0; i < CN; i++) if (prev.own[i] === b.id) roofs[i] = 1;
    grow(f, own, way); rest(f, own, way, rock); const at2 = floors[f] = { own, way, rock }; prev = { own, held: Uint8Array.from(own, (o, i) => o >= 0 || rock[i] || way[i] || cave(bayU(i), bayV(i), f) && inside(bayU(i), bayV(i), f) ? 1 : 0) }; at2.held = prev.held;
  }
  /** The lanes of one street level: from the big rooms and the stairs to a side of nearly every block. */
  function lanes(f) {
    const q = rng(700 + f), no = wavy(800 + f), cost = new Float32Array(CN).fill(1e9), way = new Uint8Array(CN), core = blocks.filter(b => b.hi > f), stair = wells.filter(s => s[1] === f || s[2] === f), shut = c => c[0] === 'library' || c[0] === 'tunnel' || c[0] === 'station' || c[0] === 'well' && f > c[1] || c[0] === 'stairs';
    for (let i = 0; i < CN; i++) { const u = bayU(i), v = bayV(i); if (!inside(u, v, f)) continue; const c = cave(u, v, f); if (c && shut(c) || roofs[i]) continue; const bare = f > 3 && !prev.held[i] && !c; if (bare && !BESIDE.some(([a, b]) => inRock(u + a, v + b) && prev.held[bayAt(u + a, v + b)])) continue; cost[i] = c ? .3 : 1 + 5 * no(u / 2.5 + 90, v / 2.5 + 90) * q() + (bare ? 4 : 0); }
    for (const b of core) for (let y = -2; y <= 2; y++) for (let x = -2; x <= 2; x++) cost[bayAt(b.u + x, b.v + y)] = 1e9;
    for (const s of stair) { for (let y = s[4]; y <= s[6]; y++) for (let x = s[3]; x <= s[5]; x++) cost[bayAt(x, y)] = 1e9; for (const i of s.front) cost[i] = 1; }
    const path = (from, to) => {
      const D = new Float32Array(CN).fill(1e9), back = new Int32Array(CN).fill(-1), done = new Uint8Array(CN), goal = new Set(to), Q = Array.from({ length: 1 }, () => []); const push = (k, i) => (Q[k * 4 | 0] ??= []).push(i); for (const i of from) { D[i] = 0; push(0, i); }
      for (let k = 0; k < Q.length; k++) for (let L = Q[k], j = 0; L && j < L.length; j++) { const i = L[j]; if (done[i]) continue; done[i] = 1; if (goal.has(i)) { const o = []; for (let a = i; a >= 0; a = back[a]) o.push(a); return o; } const u = bayU(i), v = bayV(i); for (const [a, b] of BESIDE) { if (!inRock(u + a, v + b)) continue; const n = bayAt(u + a, v + b); if (cost[n] > 1e8) continue; const e = D[i] + (way[n] ? .15 : cost[n]) + (back[i] >= 0 && i - back[i] !== n - i ? .4 : 0); if (e < D[n]) { D[n] = e; back[n] = i; push(e, n); } } } return null;
    };
    const round = b => { const o = []; for (let k = -2; k <= 2; k++) for (const [x, y] of [[k, -3], [k, 3], [-3, k], [3, k]]) if (inRock(b.u + x, b.v + y) && cost[bayAt(b.u + x, b.v + y)] < 1e8) o.push(bayAt(b.u + x, b.v + y)); return o; };
    for (const s of PARTS[f] ? [-1, 1] : [0]) {
      const T = core.filter(b => partOf(f, b.u, b.v) === s), here = i => partOf(f, bayU(i), bayV(i)) === s, net = new Set(), add = (p, k = 1) => p?.forEach(i => { net.add(i); way[i] ||= k; }), box = c => { const o = []; for (let v = c[4]; v <= c[6]; v++) for (let u = c[3]; u <= c[5]; u++) if (cost[bayAt(u, v)] < 1e8) o.push(bayAt(u, v)); return o; };
      if (!T.length) continue; if (f === 3) { add([bayAt(-6, 3 * s)]); add(path([...net], [bayAt(6, 3 * s)])); } else if (!f) { add([bayAt(-12, 0)]); add(path([...net], [bayAt(12, 0)])); } // past the doors of the station, and under the line
      if (!net.size) add([round([...T].sort((a, b) => b.hi - a.hi)[0])[0]]); for (const c of CAVES) if (c[1] === f && !shut(c) && here(bayAt(c[3], c[4]))) { const o = box(c), p = path([...net], o); if (p) { add(p); add(o, 2); } }
      for (const c of stair) if (here(c.front[0])) { const p = path([...net], c.front); if (p) { add(p); add(c.front); } else c.shut = f; }
      for (const q of bookDoors(f)) if (here(bayAt(...q))) add(path([...net], [bayAt(...q)]));
      for (const b of [...T].sort((a, b) => Math.hypot(a.u, a.v) - Math.hypot(b.u, b.v))) { if (f && q() < (f > 3 ? .22 : .08)) continue; const g = round(b); if (!g.some(i => way[i])) add(path([...net], g)); }
      for (let k = 0; k < (s ? 2 : 3); k++) { const a = [...net], i = a[q() * a.length | 0], b = T[q() * T.length | 0]; if (Math.hypot(bayU(i) - b.u, bayV(i) - b.v) < 12) continue; const old = [...net].filter(j => way[j] === 1); for (const j of old) { cost[j] += 2; way[j] = 0; } const p = path([i], round(b)); for (const j of old) { cost[j] -= 2; way[j] = 1; } add(p); } // a second way round
      const ends = []; for (let i = 0; i < CN; i++) if (cost[i] < 1e8 && here(i) && BESIDE.some(([a, b]) => !inside(bayU(i) + a, bayV(i) + b, f))) ends.push(i); for (let k = 0; k < (s ? 2 : 4) && ends.length; k++) add(path([...net], [ends[q() * ends.length | 0]])); // and some that end at a view
      let sq = 0; for (const i of [...net]) { if (sq > (s ? 2 : 5)) break; if (way[i] !== 1 || q() > .12) continue; const o = [0, 1].flatMap(x => [0, 1].map(y => [bayU(i) + x, bayV(i) + y])); if (o.every(([x, y]) => inRock(x, y) && cost[bayAt(x, y)] < 1e8)) { add(o.map(([x, y]) => bayAt(x, y))); sq++; } } // room to stand at a corner
    }
    for (const s of stair) if (s.shut !== f) for (let y = s[4]; y <= s[6]; y++) for (let x = s[3]; x <= s[5]; x++) way[bayAt(x, y)] = 3; return way;
  }
  /** Every block grows sideways, one row of bays at a time, over all that is not carved, as long as it stays a rectangle. */
  function grow(f, own, way) {
    const live = blocks.filter(b => b.hi > f), at3 = new Map(live.map(b => [b, [b.u - 2, b.v - 2, b.u + 2, b.v + 2]])), mark = (q, id) => { for (let v = q[1]; v <= q[3]; v++) for (let u = q[0]; u <= q[2]; u++) own[bayAt(u, v)] = id; }; for (const [b, q] of at3) mark(q, b.id);
    const free = (u, v, b) => { if (!inside(u, v, f) || cave(u, v, f)) return false; const i = bayAt(u, v); return !way[i] && own[i] < 0 && !roofs[i] && (f < 5 || prev.held[i] || b.wide && BESIDE.some(([x, y]) => inRock(u + x, v + y) && prev.own[bayAt(u + x, v + y)] === b.id)); };
    const far = (b, k) => Math.max(2, ((k & 1) === (b.turn ? 1 : 0) ? 7 : 5) - (f > 5 ? hsh(b.id, f >> 2, k) * 4 | 0 : 0));
    for (let go = true; go;) { go = false; for (const [b, q] of at3) for (let k = 0; k < 4; k++) { const c = k + b.id & 3, a = c & 1, lo = c < 2, e = lo ? q[a] - 1 : q[a + 2] + 1; if (Math.abs(e - (a ? b.v : b.u)) > far(b, c) || q[a + 2] - q[a] >= (a === (b.turn ? 1 : 0) ? 12 : 9)) continue; let ok = true; for (let j = q[1 - a]; j <= q[3 - a] && ok; j++) ok = a ? free(j, e, b) : free(e, j, b); if (!ok) continue; q[lo ? a : a + 2] = e; mark(q, b.id); go = true; } }
    for (const [b, q] of at3) (b.floors ??= []).push([...q]);
  }
  /** What neither a lane nor a block has taken is filled with machinery, but only deep down or in a cleft between two blocks. */
  function rest(f, own, way, rock) {
    for (let i = 0; i < CN; i++) { const u = bayU(i), v = bayV(i); if (inside(u, v, f) && !cave(u, v, f) && !way[i] && own[i] < 0 && !roofs[i]) rock[i] = 1; }
    for (let go = f > 1; go;) { go = false; for (let i = 0; i < CN; i++) if (rock[i]) { let n = 0; for (const [a, c] of BESIDE) if (inRock(bayU(i) + a, bayV(i) + c)) { const j = bayAt(bayU(i) + a, bayV(i) + c); if (own[j] >= 0 || rock[j] || way[j]) n++; } if (n < 3 || f > 5 && !prev.held[i]) { rock[i] = 0; go = true; } } }
    if (f > 6) for (let i = 0; i < CN; i++) if (rock[i] && ![[1, 0], [0, 1]].some(([a, c]) => [1, -1].every(s => [1, 2, 3].some(k => inRock(bayU(i) + a * k * s, bayV(i) + c * k * s) && own[bayAt(bayU(i) + a * k * s, bayV(i) + c * k * s)] >= 0)))) rock[i] = 0;
  }
  return { blocks, wells: wells.filter(w => w.shut === undefined), floors, inside, cave, rim, deep };
}
/** What fills bay (u, v) of floor f: 0 nothing, 1 a block, 2 machinery. */
const bayKind = (f, u, v) => { const F = crag().floors[f]; if (!F || !inRock(u, v)) return 0; const i = bayAt(u, v); return F.own[i] >= 0 ? 1 : F.rock[i] ? 2 : 0; };
/** Is there air to breathe in this bay of floor f, outside the blocks? Only the lanes, the stairwells and the carved rooms have any: around Warren is nothing. */
const airAt = (f, u, v) => { const C = crag(), F = C.floors[f]; if (!F || !inRock(u, v)) return false; const i = bayAt(u, v); if (F.own[i] >= 0 || F.rock[i]) return false; if (F.way[i]) return true; const c = C.cave(u, v, f); return !!c && !['tunnel', 'station', 'library'].includes(c[0]) && C.inside(u, v, f); };
/** Is this bay the top floor of a block, under its lid? */
const lidAt = (f, u, v) => { const C = crag(), o = f > 0 && f <= CTOP && inRock(u, v) ? C.floors[f - 1].own[bayAt(u, v)] : -1; return o >= 0 && C.blocks[o].hi === f; };
/** Is this bay part of the station or of the bore? */
const oldBore = (f, u, v) => /tunnel|station/.test(crag().cave(u, v, f)?.[0]);
/** Is this bay open space? A wall towards it is a pressure hull. */
const voidAt = (f, u, v) => !bayKind(f, u, v) && !airAt(f, u, v) && !lidAt(f, u, v) && !oldBore(f, u, v) && !inBooks(f, u, v);
/** Metres from a point to the nearest machinery on its floor, or to the nearest bay for which `is` holds; less than 0 inside. Looks no further than one bay. */
function rockD(f, x, z, is = (u, v) => bayKind(f, u, v) === 2) {
  const U = Math.round(x / M), V = Math.round(z / M); if (is(U, V)) return -.5; let d = 9; for (let v = V - 1; v <= V + 1; v++) for (let u = U - 1; u <= U + 1; u++) if (is(u, v)) d = Math.min(d, Math.hypot(Math.max(0, Math.abs(x - u * M) - M / 2), Math.max(0, Math.abs(z - v * M) - M / 2))); return d;
}
/** The first ceiling above a point, in metres. */
const rockTop = (x, z, y) => { const u = Math.round(x / M), v = Math.round(z / M); for (let f = Math.ceil(y / FH + .5); f < CTOP; f++) if (!airAt(f, u, v)) return f * FH - .3; return 1e9; };
/** Bays for which `is` holds, as few rectangles as easily found: [u0, v0, u1, v1], whole bays, the last ones included. */
function bayRects(is, tall = 99) {
  const K = new Uint8Array(CN), o = []; for (let i = 0; i < CN; i++) K[i] = is(bayU(i), bayV(i), i) ? 1 : 0;
  for (let v = -CV; v <= CV; v++) for (let u = -CU; u <= CU; u++) { if (!K[bayAt(u, v)]) continue; let a = u, b = v; while (a < CU && K[bayAt(a + 1, v)]) a++; next: for (; b < CV && b - v < tall - 1; b++) for (let x = u; x <= a; x++) if (!K[bayAt(x, b + 1)]) break next; for (let y = v; y <= b; y++) for (let x = u; x <= a; x++) K[bayAt(x, y)] = 0; o.push([u, v, a, b]); } return o;
}
/** The same bays in overlapping rectangles, every one as large as it can be, so that no seam runs across a lane. */
function bayRuns(is) {
  const K = (u, v) => inRock(u, v) && is(u, v, bayAt(u, v)), all = (a, b, v) => { for (let u = a; u <= b; u++) if (!K(u, v)) return false; return true; }, o = [];
  for (let v = -CV; v <= CV; v++) { let on = Array.from({ length: CW2 }, (_, i) => K(i - CU, v)); for (let b = v; b <= CV && on.some(Boolean); b++) { on = on.map((k, i) => k && K(i - CU, b)); for (let i = 0; i < CW2; i++) { if (!on[i]) continue; let j = i; while (on[j + 1]) j++; const q = [i - CU, v, j - CU, b]; if (!all(q[0], q[2], v - 1) && !all(q[0], q[2], b + 1)) o.push(q); i = j; } } } return o;
}
/** The outline of the ground floor, as corners in metres, in the same turning sense as the walls of a tower. */
function rockRim(f) {
  const { inside } = crag(), next = new Map(), key = (a, b) => a + ',' + b; for (let v = -CV; v <= CV; v++) for (let u = -CU; u <= CU; u++) if (inside(u, v, f)) for (const [a, b, p, q] of [[0, 1, [-.5, .5], [.5, .5]], [1, 0, [.5, .5], [.5, -.5]], [0, -1, [.5, -.5], [-.5, -.5]], [-1, 0, [-.5, -.5], [-.5, .5]]]) if (!inside(u + a, v + b, f)) { const k = key(u + p[0], v + p[1]); (next.get(k) || next.set(k, []).get(k)).push([u + q[0], v + q[1]]); }
  let best = []; while (next.size) { const P = []; let k = next.keys().next().value, was = null; while (next.has(k)) { const L = next.get(k), p = k.split(',').map(Number), i = L.length > 1 && was ? L.findIndex(q => (q[0] - p[0]) * (p[1] - was[1]) - (q[1] - p[1]) * (p[0] - was[0]) !== 0) : 0, q = L.splice(Math.max(0, i), 1)[0]; if (!L.length) next.delete(k); P.push(p); was = p; k = key(...q); } if (P.length > best.length) best = P; }
  return best.filter((p, i) => { const a = best[(i + best.length - 1) % best.length], b = best[(i + 1) % best.length]; return (p[0] - a[0]) * (b[1] - p[1]) !== (p[1] - a[1]) * (b[0] - p[0]); }).map(([u, v]) => [u * M, v * M]);
}
