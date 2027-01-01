// Turns shapes.bin (tools/shapes.mjs) back into vertices. As a worker of its own, so that the page can read the rest of the city meanwhile.
async function inflated(url, told) {
  const r = await fetch(url); if (!r.ok) throw Error(url + ' ' + r.status); let n = 0; const count = new TransformStream({ transform(c, to) { n += c.length; told?.(n); to.enqueue(c); } });
  return new Response(r.body.pipeThrough(count).pipeThrough(new DecompressionStream('deflate-raw'))).arrayBuffer();
}
function unpackShapes(buf) {
  const len = new DataView(buf).getUint32(0, true), head = JSON.parse(new TextDecoder().decode(new Uint8Array(buf, 4, len))), mk = new Int32Array(buf, 4 + len, head.marks); for (let i = 3; i < mk.length; i += 3) { mk[i] += mk[i - 3]; mk[i + 1] += mk[i - 2]; }
  let nv = 0, ni = 0; for (const g of head.geos) { nv += g[0]; ni += g[1]; } const at = 4 + len + mk.byteLength, col = i => new Uint8Array(buf, at + i * nv, nv), idx = i => new Uint8Array(buf, at + 19 * nv + i * ni, ni), afar = new Uint8Array(buf, at + 19 * nv + 3 * ni).slice() /* which triangles are seen from other platforms, a bit for each */;
  const p = new Float32Array(nv * 3), n = new Int8Array(nv * 4), c = new Uint8Array(nv * 4), r = new Float32Array(nv), k = 1 / head.step; let wide = 0, narrow = 0; for (const g of head.geos) g[2] ? wide += g[1] : narrow += g[1];
  const i2 = new Uint16Array(narrow), i4 = new Uint32Array(wide), un = z => z >>> 1 ^ -(z & 1), starts = []; { let v = 0; for (const g of head.geos) { starts.push(v); v += g[0]; } }
  for (let a = 0; a < 3; a++) { const x = col(a * 3), y = col(a * 3 + 1), w = col(a * 3 + 2); head.geos.forEach((g, j) => { let q = 0; for (let v = starts[j], e = v + g[0]; v < e; v++) { q += un(x[v] | y[v] << 8 | w[v] << 16); p[v * 3 + a] = q * k; } }); }
  for (let a = 0; a < 3; a++) { const x = col(9 + a); head.geos.forEach((g, j) => { let q = 0; for (let v = starts[j], e = v + g[0]; v < e; v++) n[v * 4 + a] = q += x[v]; }); }
  for (let a = 0; a < 4; a++) { const x = col(12 + a); head.geos.forEach((g, j) => { let q = 0; for (let v = starts[j], e = v + g[0]; v < e; v++) c[v * 4 + a] = q += x[v]; }); }
  { const x = col(18); for (let v = 0; v < nv; v++) n[v * 4 + 3] = x[v]; }
  { const x = col(16), y = col(17); head.geos.forEach((g, j) => { let q = 0; for (let v = starts[j], e = v + g[0]; v < e; v++) r[v] = q += un(x[v] | y[v] << 8); }); }
  { const x = idx(0), y = idx(1), w = idx(2); let i = 0, a = 0, b = 0; for (const g of head.geos) { const o = g[2] ? i4 : i2; let t = g[2] ? b : a, top = 0; for (const e = i + g[1]; i < e; i++) { const q = top - un(x[i] | y[i] << 8 | w[i] << 16); o[t++] = q; if (q >= top) top = q + 1; } g[2] ? b = t : a = t; } }
  return { head, marks: mk.slice(), starts, p, n, c, r, i2, i4, afar };
}
/** What is seen from other platforms of n triangles, from the t0-th on, a number each. */
const farOf = ([afar, t0], n) => { const far = new Uint8Array(n); for (let t = 0; t < n; t++, t0++) far[t] = afar[t0 >> 3] >> (t0 & 7) & 1; return far; };
/** The order in which all that is drawn: page/patch.js. Takes longer than everything above, so the page gets it later. */
function patchAll({ head, starts, p, i2, i4, afar }) {
  const d2 = new Uint16Array(i2.length), d4 = new Uint32Array(i4.length); const cells = [], more = []; let a = 0, b = 0, t0 = 0; const rows = head.geos.map(([n, ni, wide], j) => {
    if (!ni) { cells.push(null); more.push(null); return null; } const far = farOf([afar, t0], ni / 3); t0 += ni / 3; const q = patchUp(p.subarray(starts[j] * 3, (starts[j] + n) * 3), wide ? i4.subarray(b, b + ni) : i2.subarray(a, a + ni), far); if (wide) { d4.set(q.index, b); b += ni; } else { d2.set(q.index, a); a += ni; } cells.push(q.cells); more.push(q.more); return q.rows; }); return { d2, d4, rows, cells, more };
}
if (typeof document === 'undefined' && typeof postMessage === 'function') importScripts('patch.js');
if (typeof document === 'undefined' && typeof postMessage === 'function') onmessage = async e => { if (e.data.id) { const { id, P, I } = e.data; let q = null; try { q = patchUp(P, I); q.index = q.index.slice(); q.order = usedFirst(q, P.length / 3); } catch (err) { } return postMessage({ id, q }); } try { const o = unpackShapes(await inflated(new URL(e.data, location.href), n => postMessage({ n }))), keep = { head: o.head, starts: o.starts, p: o.p.slice(), i2: o.i2.slice(), i4: o.i4.slice(), afar: o.afar }; postMessage({ o }, [o.p.buffer, o.n.buffer, o.c.buffer, o.r.buffer, o.i2.buffer, o.i4.buffer, o.marks.buffer]); const d = patchAll(keep); postMessage({ d }, [d.d2.buffer, d.d4.buffer]); } catch (err) { postMessage({ error: String(err) }); } };
