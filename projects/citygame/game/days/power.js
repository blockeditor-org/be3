// Where the light comes from. Three sails far out turn sunlight into current, a cable brings it in, batteries carry the city through
// the night. What a day uses is counted from what everybody does; the sails are as large as that day needs, so it ends as it began.
const POWER = { n: 96, use: null, sun: null, store: null, cap: 0, off: new Map() }; // off: floors whose switch the player has thrown, until when
/** Kilowatts for one person, by what they are doing. Growers stand under lamps, makers run machines. */
const DRAW9 = [[/asleep/, .06], [/packing|at the pictures/, 1.2], [/breakfast|lunch|supper|ordering/, 1.4], [/having treatment/, 2], [/arcade|swimming|bath/, 1.6]], TOOLS9 = [[/grower/, 9], [/oxygen|keeper/, 6], [/cook|baker|barista/, 4], [/smith|welder|machin|maker|tailor|weaver/, 5], [/nurse|doctor|lab|scient/, 3]];
const wattsOf = (c, q) => q.a ? .3 : q.act === 'at work' ? TOOLS9.find(r => r[0].test(c.job?.t || ''))?.[1] ?? .8 : DRAW9.find(r => r[0].test(q.act))?.[1] ?? .35;
const ALWAYS = 260; // trains, lifts, pumps and street lamps
function powerDay() {
  const N = POWER.n, w = DAYS / N, U9 = POWER.use = new Float32Array(N).fill(ALWAYS), G9 = POWER.sun = new Float32Array(N), E9 = POWER.store = new Float32Array(N + 1); for (const c of PEOPLE) for (const q of c.segs) { const k = wattsOf(c, q); for (let t = q.t0; t < q.t1;) { const i = Math.floor(mod(t) / w) % N, e = Math.min(q.t1, t + w - mod(t) % w); if (e <= t) break; U9[i] += k * (e - t) / w; t = e; } }
  let need = 0, sun = 0; for (let i = 0; i < N; i++) { need += U9[i]; sun += G9[i] = DAYLIGHT((i + .5) * w / HOUR); } for (let i = 0; i < N; i++) G9[i] *= need / sun; let e = 0, lo = 0, hi = 0; for (let i = 0; i < N; i++) { e += (G9[i] - U9[i]) * w / HOUR; E9[i + 1] = e; lo = Math.min(lo, e); hi = Math.max(hi, e); } const spare = (hi - lo) * .15; POWER.cap = hi - lo + 2 * spare; for (let i = 0; i <= N; i++) E9[i] += spare - lo;
}
/** What the sails give, what the city uses, both in kW, and how full the batteries are, 0 to 1. */
function powerAt(t = clk) { const x = mod(t) / DAYS * POWER.n, i = Math.floor(x) % POWER.n, k = x - Math.floor(x); return { sun: POWER.sun[i], use: Math.max(0, POWER.use[i] - POWER.off.size * 6), full: lerp(POWER.store[i], POWER.store[i + 1], k) / POWER.cap }; }
/** Is this floor without current? A switch that was thrown goes back by itself after a while: the switch room sees to it. */
function isOff(pl) { const t = POWER.off.get(pl); if (t === undefined) return false; if (game.time < t) return true; POWER.off.delete(pl); return false; }
