// The meshes of the city as bytes that pack well: every column of numbers on its own, as differences from one vertex to the
// next, low bytes apart from high ones. Places are kept to a millimetre. page/store.js puts them together again.
export const STEP = 1024;
export const shapesOf = (meshes, more) => [...new Set([...meshes.map((m) => m.geometry), ...more])];
/** `afar`: a bit for each triangle, see afar.mjs. */
export function packShapes(meshes, more, afar) {
    const geos = shapesOf(meshes, more), of = new Map(geos.map((g, i) => [g, i])), L = [], names = [], known = new Map(), marks = [];
    let nv = 0, ni = 0;
    for (const g of geos) { const P = g.attributes.position; L.push([P?.count || 0, g.index?.count || 0, g.index?.array.BYTES_PER_ELEMENT === 4 ? 1 : 0, g.userData.marks?.length / 3 || 0, ...(({ center: c, radius }) => [c.x, c.y, c.z, radius].map((v) => +v.toFixed(3)))(P ? g.boundingSphere : { center: { x: 0, y: 0, z: 0 }, radius: -1 })]); if (P && !g.boundingSphere) throw new Error("no bounding sphere"); nv += L.at(-1)[0]; ni += L.at(-1)[1]; }
    // columns: x y z in three bytes each, normal, colour and matter, room in two bytes, sway, index in three
    const V = Array.from({ length: 9 + 3 + 4 + 2 + 1 }, () => new Uint8Array(nv)), I = Array.from({ length: 3 }, () => new Uint8Array(ni));
    let v0 = 0, i0 = 0;
    const word = (cols, at, d, bytes) => { const z = (d << 1) ^ (d >> 31); for (let b = 0; b < bytes; b++) cols[b][at] = z >>> (8 * b); if (z >>> (8 * bytes)) throw new Error(`a step of ${d} does not fit ${bytes} bytes`); };
    for (const g of geos) {
        const { position, anrm, acol, room, ...rest } = g.attributes; if (Object.keys(rest).length) throw new Error(`what is ${Object.keys(rest)}?`);
        const n = position?.count || 0, last = new Int32Array(11);
        for (let v = 0; v < n; v++) {
            for (let k = 0; k < 3; k++) { const q = Math.round(position.array[v * 3 + k] * STEP); word(V.slice(k * 3, k * 3 + 3), v0 + v, q - last[k], 3); last[k] = q; }
            for (let k = 0; k < 3; k++) { const q = anrm.array[v * 4 + k]; V[9 + k][v0 + v] = q - last[3 + k]; last[3 + k] = q; }
            V[18][v0 + v] = anrm.array[v * 4 + 3]; // how far the wind moves it
            for (let k = 0; k < 4; k++) { const q = acol.array[v * 4 + k]; V[12 + k][v0 + v] = q - last[6 + k]; last[6 + k] = q; }
            const r = room.array[v]; if (r !== Math.round(r)) throw new Error(`room ${r}`); word(V.slice(16, 18), v0 + v, r - last[10], 2); last[10] = r;
        }
        const J = g.index?.array || [];
        for (let i = 0, top = 0; i < J.length; i++) { const z = top - J[i]; word(I, i0 + i, z, 3); if (J[i] >= top) top = J[i] + 1; }
        for (const [k, q] of (g.userData.marks || []).entries()) { if (k % 3 < 2) { marks.push(q); continue; } if (!known.has(q)) { known.set(q, names.length); names.push(q); } marks.push(known.get(q)); }
        v0 += n; i0 += J.length;
    }
    // the first number of each group of marks rises steadily, so its steps are kept
    const mk = new Int32Array(marks.length); let a = 0, b = 0; for (let i = 0; i < marks.length; i += 3) { mk[i] = marks[i] - a; mk[i + 1] = marks[i + 1] - b; mk[i + 2] = marks[i + 2]; a = marks[i]; b = marks[i + 1]; }
    const list = meshes.map((m) => [of.get(m.geometry), m.userData.material, m.userData.loose ? 1 : 0, m.visible ? 1 : 0, ...[m.position.x, m.position.y, m.position.z, m.rotation.y]]);
    for (const m of meshes) if (m.rotation.x || m.rotation.z || m.children.length || m.scale.x !== 1) throw new Error("a mesh that cannot be written down");
    const head = Buffer.from(JSON.stringify({ step: STEP, geos: L, meshes: list, names, marks: mk.length })), pad = (n) => Buffer.alloc((4 - (n % 4)) % 4, 32), len = Buffer.alloc(4); len.writeUInt32LE(head.length + pad(head.length).length);
    return { data: Buffer.concat([len, head, pad(head.length), Buffer.from(mk.buffer), ...V, ...I, afar]), geo: of, mesh: new Map(meshes.map((m, i) => [m, i])) };
}
