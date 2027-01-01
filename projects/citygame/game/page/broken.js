// What is out of order looks it: a lamp that fails takes its light with it, a sign goes dark, and the plate beside it says since when
// and until when. Only the few numbers that change are sent to the graphics card.
const OUTOF9 = { lamps: new Map(), signs: new Map(), tags: [] };
/** The light that hangs at a place, by its number in the list the shaders read. */
const lampNo = f => f.lamp9 ??= (() => { let b = -1, bd = 1.6; LAMPS.forEach((l, i) => { const d = Math.hypot(l.x - f.head[0], l.y - f.head[1], l.z - f.head[2]); if (d < bd) { bd = d; b = i; } }); return b; })();
function lampLight(f, k) {
  const i = lampNo(f), t = U.uLD?.value; if (i < 0 || !t) return; const l = LAMPS[i], o = (i + 1) * 8 + 4, a = t.image.data; for (let j = 0; j < 3; j++) a[o + j] = l.c[j] * l.i * k; const w = renderer.properties.get(t).__webglTexture; if (!w) { t.needsUpdate = true; return; }
  const g = renderer.getContext(); renderer.state.activeTexture(g.TEXTURE0); renderer.state.bindTexture(g.TEXTURE_2D, w); g.pixelStorei(g.UNPACK_FLIP_Y_WEBGL, false); g.pixelStorei(g.UNPACK_PREMULTIPLY_ALPHA_WEBGL, false); g.pixelStorei(g.UNPACK_ALIGNMENT, 4); g.texSubImage2D(g.TEXTURE_2D, 0, 0, i + 1, 2, 1, g.RGBA, g.FLOAT, a.subarray(o - 4, o + 4));
}
/** Where in the shared buffer the corners of a sign lie. */
const signAt = f => f.sign9 ??= (() => { const b = batches.find(b => b.name === 'sign'), o = []; if (!b) return null; for (const m of b.sides.flatMap(s => s.L)) { const A = m.geometry.attributes, P9 = A.position.array; if (!m.lies || m.ball && Math.hypot(m.ball.center.x - f.head[0], m.ball.center.y - f.head[1], m.ball.center.z - f.head[2]) > m.ball.radius + 1) continue; for (let i = 0; i < A.position.count; i += 6) { let x = 0, y = 0, z = 0; for (let j = 0; j < 6; j++) { x += P9[(i + j) * 3] / 6; y += P9[(i + j) * 3 + 1] / 6; z += P9[(i + j) * 3 + 2] / 6; } if (Math.hypot(x - f.head[0], z - f.head[2]) < .12 && Math.abs(y - f.head[1]) < .1) o.push([b, m.lies.v0 + i, A.em.array.slice(i, i + 6)]); } } return o; })();
function signLight(f, k) { for (const [b, v, em] of signAt(f) || []) { const gl = b.gl, d = em.map(e => e * k); gl.bindBuffer(gl.COPY_WRITE_BUFFER, b.g.attributes.em.buffer); gl.bufferSubData(gl.COPY_WRITE_BUFFER, v * 4, d); gl.bindBuffer(gl.COPY_WRITE_BUFFER, null); } }
/** Every picture: lamps and signs that are out or flicker; the covers over the lamps are drawn with the goods. */
function darken(tm) {
  if (!started && !game.eager && !U.uLD?.value) return; const now = new Set(); for (const { c, f, bad, near } of MEND9.on) {
    if (f.k !== 'lamp' && f.k !== 'sign') continue; const u = mendAt(c), M9 = MEND_T(c.D), s = u - c.since + c.t0, held = u > 0 && u < M9.done, lit = u >= M9.done || !held && near < 130 && flickers(s, tm) || u > M9.done - 1.5 && Math.sin(tm * 31) > .2 ? 1 : 0; if (u >= M9.done) continue; now.add(f); const D = f.k === 'lamp' ? OUTOF9.lamps : OUTOF9.signs; if (D.get(f) !== lit) { D.set(f, lit); f.k === 'lamp' ? lampLight(f, lit) : signLight(f, lit ? .9 : .05); }
    if (!lit && f.k === 'lamp' && near < 160) { const [x, , z] = f.head, gone = u > M9.out && u < M9.in; if (f.st === 'lampFar') brick(x, f.y + 4.445, z, f.a + HPI, .99, .062, .124, gone ? 0x23282e : 0x6a7378, 0, 0); else brick(x, f.y + 3.194, z, f.a, .312, .41, .312, gone ? 0x2a2420 : 0x5a4a3a, 5, 0); }
  } for (const [D, set] of [[OUTOF9.lamps, lampLight], [OUTOF9.signs, signLight]]) for (const f of D.keys()) if (!now.has(f)) { set(f, 1); D.delete(f); }
  notices();
}
/** The plates beside what is broken. */
function notices() {
  let n = 0; for (const e of MEND9.on) { if (!e.bad || e.near > 26 || n > 2) continue; const { c, f } = e; let t = OUTOF9.tags[n]; if (!t) { const d = new Display(480, 304, .8), m = d.mesh(TAG9.w, TAG9.h); scene.add(m); t = OUTOF9.tags[n] = { d, m }; } n++; t.m.visible = true; t.m.position.set(f.tag[0] + Math.sin(f.a) * .016, f.tag[1], f.tag[2] + Math.cos(f.a) * .016); t.m.rotation.y = f.a; t.m.updateMatrixWorld();
    t.d.draw(`${f.id} ${c.since | 0} ${c.by} ${e.there}`, (x, w, h) => { x.fillStyle = '#ffc23a'; x.fillRect(0, 0, w, h); x.fillStyle = INK; x.fillRect(0, 0, w, 74); x.textAlign = 'center'; x.fillStyle = '#ffc23a'; x.font = '700 44px sans-serif'; x.fillText(e.there ? 'Being mended' : 'Out of order', w / 2, 53); x.fillStyle = INK; x.font = '500 40px sans-serif'; x.fillText('Broken since', w * .27, 138); x.fillText('Mended by', w * .75, 138); x.font = '700 70px sans-serif'; x.fillText(clockText(c.since), w * .27, 222); x.fillText(clockText(c.by), w * .75, 222); x.font = '400 28px sans-serif'; x.fillText(`${c.two[c.fit].name} and ${c.two[1 - c.fit].name}`, w / 2, 280, w - 30); }); }
  for (let i = n; i < OUTOF9.tags.length; i++) OUTOF9.tags[i].m.visible = false;
}
