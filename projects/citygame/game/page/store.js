// Puts the city together from what tools/bake.mjs wrote down, instead of building it. tables/world.js knows how each kind of thing is
// made; the columns with what is in them come from world.bin. If anything is missing, the page builds the city itself, which takes longer.
const VIEWS9 = { Int8Array, Uint8Array, Int16Array, Uint16Array, Int32Array, Uint32Array, Float32Array, Float64Array };
/** What unpackShapes gave, as meshes: `add(geometry, material, loose)` puts each where it is drawn. */
function meshesOf(o, add) {
  const A = THREE.BufferAttribute, { head } = o; let a = 0, b = 0, m = 0, t0 = 0; const geo = head.geos.map(([n, ni, wide, marks, x, y, z, r], j) => { const g = new THREE.BufferGeometry(), v = o.starts[j]; if (r < 0) return g;
    g.setAttribute('position', new A(o.p.subarray(v * 3, (v + n) * 3), 3)); g.setAttribute('anrm', new A(o.n.subarray(v * 4, (v + n) * 4), 4, true)); g.setAttribute('acol', new A(o.c.subarray(v * 4, (v + n) * 4), 4, true)); g.setAttribute('room', new A(o.r.subarray(v, v + n), 1));
    g.setIndex(new A(wide ? o.i4.subarray(b, b += ni) : o.i2.subarray(a, a += ni), 1)); g.boundingSphere = new THREE.Sphere(new THREE.Vector3(x, y, z), r); g.userData.afar = [o.afar, t0]; t0 += ni / 3; const M9 = g.userData.marks = new Array(marks * 3); for (let i = 0; i < marks * 3; i++, m++) M9[i] = i % 3 < 2 ? o.marks[m] : head.names[o.marks[m]]; return g; });
  o.patched?.then(d => { if (!d) return; let a = 0, b = 0; head.geos.forEach(([, ni, wide], j) => { if (ni) geo[j].patches = { index: wide ? d.d4.subarray(b, b += ni) : d.d2.subarray(a, a += ni), rows: d.rows[j], cells: d.cells[j], more: d.more[j] }; }); });
  return { geo, mesh: head.meshes.map(([g, material, loose, visible, x, y, z, turn]) => { const m = add(geo[g], material, !!loose); m.position.set(x, y, z); m.rotation.y = turn; m.updateMatrix(); m.visible = !!visible; return m; }) };
}
/** `mesh(i)` and `geo(i)` give what was drawn. */
function openWorld(buf, mesh, geo) {
  const len = new DataView(buf).getUint32(0, true), { count, strings, cols, kinds, late, setter, values } = JSON.parse(new TextDecoder().decode(new Uint8Array(buf, 4, len))), at = 4 + len, O = new Array(count).fill(null); O[1] = undefined;
  /** Numbers whose low bytes lie before the high ones. */
  const read = (T, o, n) => { const w = T.BYTES_PER_ELEMENT, s = new Uint8Array(buf, at + o, n * w); if (w === 1) return new T(s.slice().buffer); const d = new Uint8Array(n * w); for (let k = 0; k < w; k++) for (let i = 0, a = k * n, b = k; i < n; i++, b += w) d[b] = s[a + i]; return new T(d.buffer); };
  const I = [Int8Array, Int16Array, Int32Array], sums = a => { const o = new Int32Array(a.length); for (let i = 0, q = 0; i < a.length; i++) o[i] = q += a[i]; return o; };
  /** A column as it is written: words and things are still numbers. */
  const raw = i => { const [o, n, t, a, b, c] = cols[i]; switch (t) {
    case 0: return new Array(n).fill(a); case 1: case 5: return read(I[a], o, n); case 2: return sums(read(I[a], o, n)); case 3: return read(Float32Array, o, n); case 4: return read(Float64Array, o, n); case 6: return sums(read(Int32Array, o, n));
    case 8: { const s = read(Int32Array, o, n), d = new Float64Array(n); for (let k = 0; k < n; k++) d[k] = s[k] / 65536; return d; } } const k = read(Uint8Array, o, n), N = full(a), S9 = full(b), R9 = full(c), out = new Array(n); for (let q = 0, x = 0, y = 0, z = 0; q < n; q++) out[q] = k[q] === 0 ? N[x++] : k[q] === 1 ? S9[y++] : k[q] === 2 ? true : k[q] === 3 ? false : R9[z++]; return out; };
  /** A column as what it stands for. */
  const full = i => { const t = cols[i][2], a = raw(i); if (t !== 5 && t !== 6) return a; const from = t === 5 ? strings : O, o = new Array(a.length); for (let k = 0; k < a.length; k++) o[k] = from[a[k]]; return o; };
  const cut = (V, a, n) => { const o = new Array(n); for (let i = 0; i < n; i++) o[i] = V[a + i]; return o; }, ties = [];
  const way = w => { let v = WORLD.roots[w[0]](); for (const k of w.slice(1)) v = Array.isArray(k) ? v instanceof Map ? [...v][k[0]][k[1]] : [...v][k[0]] : v[k]; return v; };
  for (const [f, n, k, ...q] of kinds) {
    if (k === 'make') { const c = q[1], fns = WORLD.make[q[0]], tied = fns[1] !== null, C = tied ? null : c.map(i => cols[i][2] ? raw(i) : null); if (!tied) { fns[0](O, f, n, strings, C); continue; } const now = c.map(i => cols[i][2] === 7 || !cols[i][2] ? null : raw(i)); fns[0](O, f, n, strings, now); ties.push(() => fns[1](O, f, n, strings, now.map((v, i) => v ?? (cols[c[i]][2] ? raw(c[i]) : null)))); }
    else if (k === 'old') q[0].forEach((w, i) => { O[f + i] = way(w); }); else if (k === 'rng') { const s = raw(q[0]); for (let i = 0; i < n; i++) O[f + i] = rng(s[i]); } else if (k === 'named') q[0].forEach((w, i) => { O[f + i] = WORLD.named[w]; });
    else if (k === 'gone') q[0].forEach((w, i) => { O[f + i] = () => { throw Error('only there while the city is built: ' + w); }; }); else if (k === 'mesh') q[0].forEach((m, i) => { O[f + i] = mesh(m); }); else if (k === 'geo') q[0].forEach((m, i) => { O[f + i] = geo(m); });
    else if (k === 'view') { const L = raw(q[1]), V = read(VIEWS9[q[0]], q[3], q[2]); let a = 0; for (let i = 0; i < n; i++) { O[f + i] = V.slice(a, a + L[i]); a += L[i]; } }
    else if (k === 'map' || k === 'set') { for (let i = 0; i < n; i++) O[f + i] = k === 'map' ? new Map() : new Set(); ties.push(() => { const L = raw(q[0]), A = full(q[1]), V = k === 'map' && full(q[2]); let a = 0; for (let i = 0; i < n; i++) for (const o = O[f + i], e = a + L[i]; a < e; a++) V ? o.set(A[a], V[a]) : o.add(A[a]); }); }
    else if (k === 'list') { const L = raw(q[0]), t = cols[q[1]][2], easy = t !== 6 && t !== 7, V = easy ? full(q[1]) : null; if (easy) { let a = 0; for (let i = 0; i < n; i++) { O[f + i] = cut(V, a, L[i]); a += L[i]; } } else for (let i = 0; i < n; i++) O[f + i] = new Array(L[i]).fill(null);
      ties.push(() => { if (!easy) { const W = full(q[1]); let a = 0; for (let i = 0; i < n; i++) for (let k = 0, o = O[f + i]; k < L[i]; k++) o[k] = W[a++]; } q[2].forEach((p, j) => { const W = full(q[3][j]); for (let i = 0; i < n; i++) O[f + i][p] = W[i]; }); }); }
    else if (k === 'heir') { for (let i = 0; i < n; i++) O[f + i] = {}; ties.push(() => { const A = full(q[0]), C = q[2].map(full); for (let i = 0; i < n; i++) { const o = O[f + i]; Object.setPrototypeOf(o, A[i]); q[1].forEach((p, j) => Object.defineProperty(o, p, { value: C[j][i], writable: true, enumerable: true, configurable: true })); } }); }
    else if (k === 'odd') { const L = raw(q[0]); for (let i = 0; i < n; i++) { O[f + i] = []; O[f + i].length = L[i]; } }
  }
  for (const t of ties) t();
  // what was there before gets what it holds now
  for (const [i, t, a, b, n, less] of late) {
    const o = O[i]; if (t === 4) { o.set(read(VIEWS9[a], n, b)); continue; } if (t === 2) { const K = full(a), V = full(b); o.clear(); K.forEach((k, j) => o.set(k, V[j])); continue; } if (t === 3) { o.clear(); for (const v of full(a)) o.add(v); continue; }
    const V = full(b); if (t === 1) { o.length = n; } for (const k of less) delete o[k]; if (a < 0) for (let j = 0; j < n; j++) o[j] = V[j]; else full(a).forEach((k, j) => { o[k] = V[j]; });
  }
  const V = full(values); setter.forEach((k, i) => WORLD.set[k](V[i])); revive();
}
/** Functions cannot be written down: here they come back, with what is worked out only when it is needed. */
function revive() {
  for (const b of B) if (b.shape) { const { R, tw } = SHAPES[b.shape](rng(b.poly.from), b.hi); b.poly.R = R; b.poly.tw = tw; }
  for (const p of PS) NET[p].near = nearIn(NET[p].cell); if (HOME) HOME.U = units(HOME.b, HOME.f)[HOME.u]; for (const k in signs) drawSign(signs[k]);
}
/** What the worker still has to send: in what order to draw it all. */
const STORE9 = { patched: null, got: null };
/** The stored city, if it is there and fits; false if the page has to build it. */
async function fromStore(add, bar) {
  if (typeof WORLD === 'undefined' || !window.DecompressionStream || /[?&]build/.test(location.search)) return false; let meshes = null; const MB = 1048576, got = [0, 0], told = (i, n) => { got[i] = n; bar(Math.min(.7, (got[0] + got[1]) / (WORLD.bytes[0] + WORLD.bytes[1]) * .7)); };
  const drawn = new Promise((done, no) => { const w = new Worker('page/unpack.js'); w.onmessage = e => { const { n, o, d, error } = e.data; if (n) return told(1, n); if (o) { o.patched = STORE9.patched = new Promise(r => { STORE9.got = r; }); return done(o); } w.terminate(); STORE9.got?.(d); if (error) no(Error(error)); }; w.onerror = e => { w.terminate(); STORE9.got?.(null); no(Error(e.message || 'no worker')); }; w.postMessage(new URL('tables/shapes.bin', location.href).href); }).catch(async e => { console.warn('unpacking without a worker:', e.message); return unpackShapes(await inflated('tables/shapes.bin', n => told(1, n))); });
  try { const [world, parts] = await Promise.all([inflated('tables/world.bin', n => told(0, n)), drawn]); lap('fetching'); bar(.72); await tick(); meshes = meshesOf(parts, add); openWorld(world, i => meshes.mesh[i], i => meshes.geo[i]); lap('people and things'); bar(.86); return true; }
  catch (e) { if (meshes) throw e; console.warn('no stored city, building it:', e.message); LOAD.why = e.message; return false; }
}
