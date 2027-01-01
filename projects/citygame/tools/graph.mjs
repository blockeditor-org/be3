// Writes down everything that can be reached from the names the scripts declare, as columns: things of the same make lie one
// after the other, and each of their properties is one column. The script that goes with it makes and fills them again.
const PLAIN = new Set([Object.prototype, null]);
const isFn = (v) => typeof v === "function", isObj = (v) => v !== null && (typeof v === "object" || isFn(v));
// Where people stand and when is known to a hundredth of a millimetre and of a second's hundredth, which packs much better. All else
// stays as it is to the last bit: the rooms are furnished anew whenever somebody comes near, and a hair's breadth can move a chair there.
const FINE = 65536, ROUGH = new RegExp(process.env.ROUGH || "^({x y z yaw pose k room|{s t x z|{s t0 t1 act|list of numbers)");
const BIG = 8; // lists up to this long are made like things, with a column for each place

/** What there is before the city is built, each thing with the way to it and what it holds. */
function before(roots, run) {
    const at = new Map(), todo = []; at.first = new Map(roots.map((n) => [n, run(n)]));
    const see = (v, way) => { if (isObj(v) && !at.has(v)) { at.set(v, { way, was: null }); todo.push(v); } };
    for (const n of roots) see(run(n), [n]);
    for (let i = 0; i < todo.length; i++) {
        const v = todo[i], q = at.get(v);
        if (v === globalThis || v.isMesh || ArrayBuffer.isView(v)) { q.was = null; continue; }
        if (v instanceof Map) { q.was = [...v].flat(); let k = 0; for (const [a, b] of v) { see(a, [...q.way, [k, 0]]); see(b, [...q.way, [k++, 1]]); } } else if (v instanceof Set) { q.was = [...v]; q.was.forEach((a, k) => see(a, [...q.way, [k, 0]])); }
        else { const K = Object.keys(v); q.was = K.map((k) => v[k]); q.keys = K.join(); q.len = v.length; for (const k of K) see(v[k], [...q.way, k]); }
    }
    return at;
}
const same = (v, q) => {
    if (v instanceof Map || v instanceof Set) { const now = v instanceof Map ? [...v].flat() : [...v]; return now.length === q.was.length && now.every((x, i) => Object.is(x, q.was[i])); }
    const K = Object.keys(v); return K.length === q.was.length && K.join() === q.keys && (isFn(v) || v.length === q.len) && K.every((k, i) => Object.is(v[k], q.was[i]));
};

function after(fresh, roots, run, shapes) {
    const kinds = new Map(), of = new Map(), order = [], strings = [], known = new Map(), functions = new Map(), gone = new Map(), paths = [], T3 = globalThis.THREE;
    const text = (s) => { let i = known.get(s); if (i === undefined) { known.set(s, i = strings.length); strings.push(s); } return i; };
    const global = new Set(Object.getOwnPropertyNames(globalThis));
    /** What a list has besides its places. */
    const more = (v) => { const K = Object.keys(v); return K.slice(K.length && K.length !== v.length ? K.findIndex((k, i) => k !== String(i)) : K.length); };
    const kindOf = (v, old) => {
        if (old) return "old";
        if (isFn(v)) { if (typeof v.get === "function" && typeof v.set === "function") return "rng"; if (v.name && global.has(v.name) && globalThis[v.name] === v) return "named"; return "gone"; }
        if (shapes.mesh.has(v)) return "mesh"; if (shapes.geo.has(v)) return "geo";
        if (v.isObject3D || v.isMaterial || v.isBufferGeometry || v.isTexture || v === globalThis) throw new Error(`cannot write ${v.type || v.constructor.name}`);
        if (ArrayBuffer.isView(v)) return "view"; if (v instanceof Map) return "map"; if (v instanceof Set) return "set";
        if (Array.isArray(v)) { if (Object.keys(v).length - more(v).length !== v.length) return "odd"; return v.length <= BIG ? "tuple" : "list"; }
        const p = Object.getPrototypeOf(v); if (!PLAIN.has(p)) { if (!Object.hasOwn(p, "constructor") || run(p.constructor.name).prototype !== p) return "heir"; }
        return "thing";
    };
    const todo = [], from = new Map();
    const see = (v, by) => {
        if (!isObj(v) || of.has(v)) return; const old = fresh.get(v), kind = kindOf(v, old);
        let make = kind; if (kind === "thing") make = `thing ${PLAIN.has(Object.getPrototypeOf(v)) ? "" : v.constructor.name} ${JSON.stringify(Object.keys(v))}`; else if (kind === "heir") make = `heir ${JSON.stringify(Object.keys(v))}`; else if (kind === "tuple") make = `tuple ${v.length} ${v.map((x) => (typeof x === "number" ? (Number.isInteger(x) ? "i" : "n") : typeof x === "string" ? "s" : isObj(x) || x === null ? "r" : "o")).join("").replace(/i/g, "n")} ${more(v).join()}`; else if (kind === "list") make = `list ${v.every((x) => typeof x === "number") ? (v.every(Number.isInteger) ? "of counts" : "of numbers") : v.every((x) => typeof x === "string") ? "of words" : v.every((x) => isObj(x) || x == null) ? "of things" : "of all sorts"} ${more(v).join()}`; else if (kind === "view") make = `view ${v.constructor.name}`;
        let K = kinds.get(make); if (!K) kinds.set(make, K = { make, kind, all: [] }); of.set(v, { K, i: K.all.length }); K.all.push(v); from.set(v, by); todo.push(v);
    };
    const trace = (v) => { const o = []; for (let q = v, n = 0; q !== undefined && n < 9; n++) { const b = from.get(q); if (!b) break; o.unshift(b[1]); q = b[0]; } return o.join("."); };
    const consts = new Set(roots.filter((n) => { try { run(`${n} = ${n}`); return false; } catch { return true; } }));
    for (const n of roots) see(run(n), [undefined, n]);
    // what the scripts themselves put there is written only if the city changed it
    const changed = [];
    for (let i = 0; i < todo.length; i++) {
        const v = todo[i], { K } = of.get(v), go = (x, k) => see(x, [v, k]);
        if (K.kind === "old") { const q = fresh.get(v); if (v === globalThis || v.isMesh) continue; if (ArrayBuffer.isView(v)) { changed.push(v); continue; } if (!q.was) continue; if (!same(v, q)) changed.push(v); }
        if (["rng", "named", "gone", "mesh", "geo", "view"].includes(K.kind)) continue;
        if (v instanceof Map) for (const [a, b] of v) { go(a, "key"); go(b, String(a?.id ?? a).slice(0, 20)); } else if (v instanceof Set) for (const a of v) go(a, "*"); else { if (K.kind === "heir") go(Object.getPrototypeOf(v), "after"); for (const k of Object.keys(v)) go(v[k], k); }
    }
    // of what was there before only what something written here speaks of
    const spoken = new Set(changed), say = (x) => isObj(x) && spoken.add(x), was = kinds.get("old");
    for (const [v, { K }] of of) if (K.kind !== "old" || spoken.has(v)) { if (["rng", "named", "gone", "mesh", "geo", "view"].includes(K.kind) || ArrayBuffer.isView(v)) continue; if (v instanceof Map) for (const q of v) q.forEach(say); else if (v instanceof Set) v.forEach(say); else for (const k of Object.keys(v)) say(v[k]); }
    for (const n of roots) if (!consts.has(n)) say(run(n));
    was.all = was.all.filter((v) => spoken.has(v)); was.all.forEach((v, i) => { of.get(v).i = i; });
    // numbers: 0 is null, 1 undefined, then kind by kind
    let next = 2; const LIST = [...kinds.values()].sort((a, b) => (a.make < b.make ? -1 : 1)); for (const K of LIST) { K.from = next; next += K.all.length; }
    const id = (v) => (v === null ? 0 : v === undefined ? 1 : ((q) => q.K.from + q.i)(of.get(v)));
    // ---- columns
    const cols = [], chunks = []; let size = 0; const cost = {};
    const put = (bytes) => { chunks.push(bytes); size += bytes.length; };
    /** Low bytes first, then the next, and so on: numbers of one kind pack better so. */
    const shuffle = (a) => { const w = a.BYTES_PER_ELEMENT, b = new Uint8Array(a.buffer, a.byteOffset, a.byteLength); if (w === 1) return b; const n = a.length, o = new Uint8Array(b.length); for (let k = 0; k < w; k++) for (let i = 0; i < n; i++) o[k * n + i] = b[i * w + k]; return o; };
    const TYPES = [[Int8Array, -128, 127], [Int16Array, -32768, 32767], [Int32Array, -2147483648, 2147483647]];
    const ints = (a) => { let lo = 0, hi = 0; for (const x of a) { if (x < lo) lo = x; if (x > hi) hi = x; } return TYPES.findIndex(([, l, h]) => lo >= l && hi <= h); };
    /** One column: how it is written, as a small number and what belongs to it. */
    const column = (a, what) => {
        const n = a.length, s0 = size; let q; const round = ROUGH.test(what); if (round && a.every((x) => typeof x === "number" && x > -32767 && x < 32767)) a = a.map((x) => (Number.isInteger(x) ? x : Math.round(x * FINE) / FINE));
        if (!n) q = [0, 0];
        else if (a.every((x) => !isObj(x) && Object.is(x, a[0]) && x !== undefined && !(typeof x === "number" && (!Number.isFinite(x) || Object.is(x, -0))))) q = [0, a[0]];
        else if (a.every((x) => typeof x === "number")) {
            if (a.every((x) => Number.isInteger(x) && !Object.is(x, -0)) && ints(a) >= 0) { const d = a.map((x, i) => (i ? x - a[i - 1] : x)), t = ints(a), u = ints(d); if (u >= 0 && (u < t || (u === t && t > 0))) { put(shuffle(TYPES[u][0].from(d))); q = [2, u]; } else { put(shuffle(TYPES[t][0].from(a))); q = [1, t]; } }
            else if (round && a.every((x) => x > -32767 && x < 32767)) { const s = Int32Array.from(a, (x) => Math.round(x * FINE)); put(shuffle(s)); q = [8]; }
            else if (a.every((x) => Object.is(Math.fround(x), x))) { put(shuffle(Float32Array.from(a))); q = [3]; } else { put(shuffle(Float64Array.from(a))); q = [4]; }
        } else if (a.every((x) => typeof x === "string")) { const s = a.map(text), t = ints(s); put(shuffle(TYPES[t][0].from(s))); q = [5, t]; }
        else if (a.every((x) => isObj(x) || x === null || x === undefined)) { const s = a.map(id), d = Int32Array.from(s, (x, i) => (i ? x - s[i - 1] : x)); put(shuffle(d)); q = [6]; }
        else { // of all sorts: which sort each is, and a column for each sort
            const sort = (x) => (typeof x === "number" ? 0 : typeof x === "string" ? 1 : x === true ? 2 : x === false ? 3 : 4), t = Uint8Array.from(a, sort); put(t); q = [7, column(a.filter((x) => sort(x) === 0), what && `${what} `).id, column(a.filter((x) => sort(x) === 1), "").id, column(a.filter((x) => sort(x) === 4), "").id];
        }
        cols.push([s0, n, ...q]); if (what) { const c = (cost[what] ??= [0, 0]); c[0] += size - s0; c[1] += n; } return { id: cols.length - 1, kind: q[0] };
    };
    // ---- the script
    const J = JSON.stringify, js = [], make = [], access = (o, k) => (/^[A-Za-z_$][\w$]*$/.test(k) ? `${o}.${k}` : `${o}[${J(k)}]`), prop = (k) => (/^[A-Za-z_$][\w$]*$/.test(k) ? k : J(k)), needRoot = new Set();
    const wayTo = (way) => { needRoot.add(way[0]); return way; };
    const late0 = [];
    for (const K of LIST) {
        const { all, kind } = K, n = all.length; let m;
        if (kind === "old") m = ["old", all.map((v) => wayTo(fresh.get(v).way))];
        else if (kind === "rng") m = ["rng", column(all.map((v) => v.get()), "rng").id];
        else if (kind === "named") { for (const v of all) functions.set(v.name, 1); m = ["named", all.map((v) => v.name)]; }
        else if (kind === "gone") { m = ["gone", all.map((v) => { const t = trace(v).replace(/\d+/g, "#"); gone.set(`${t}  ${v.toString().replace(/\s+/g, " ").slice(0, 90)}`, (gone.get(`${t}  ${v.toString().replace(/\s+/g, " ").slice(0, 90)}`) || 0) + 1); return t.slice(-50); })]; }
        else if (kind === "mesh") m = ["mesh", all.map((v) => shapes.mesh.get(v))]; else if (kind === "geo") m = ["geo", all.map((v) => shapes.geo.get(v))];
        else if (kind === "view") { const L = all.map((v) => v.length), t = all[0].constructor, flat = new t(L.reduce((a, b) => a + b, 0)); let o = 0; for (const v of all) { flat.set(v, o); o += v.length; } const c = column(L, "view lengths").id; const s0 = size; put(shuffle(flat)); (cost[K.make] ??= [0, 0])[0] += size - s0; m = ["view", t.name, c, flat.length, s0]; }
        else if (kind === "map") m = ["map", column(all.map((v) => v.size), "maps").id, column(all.flatMap((v) => [...v.keys()]), "map keys").id, column(all.flatMap((v) => [...v.values()]), "map values").id];
        else if (kind === "set") m = ["set", column(all.map((v) => v.size), "sets").id, column(all.flatMap((v) => [...v]), "set values").id];
        else if (kind === "list") { const f = []; for (const v of all) for (const x of v) f.push(x); m = ["list", column(all.map((v) => v.length), "list lengths").id, column(f, K.make).id, more(all[0]), more(all[0]).map((k) => column(all.map((v) => v[k]), `${K.make} ${k}`).id)]; }
        else if (kind === "heir") { const keys = Object.keys(all[0]); m = ["heir", column(all.map((v) => Object.getPrototypeOf(v)), "heirs").id, keys, keys.map((k) => column(all.map((v) => v[k]), `heir ${k}`).id)]; } // things that stand for another, but for a few properties of their own
        else if (kind === "odd") { m = ["odd", column(all.map((v) => v.length), "odd lengths").id]; late0.push(...all); }
        else { // things and short lists: a function that makes them all at once, and one that then ties them together
            const keys = kind === "tuple" ? [...Array.from({ length: all[0].length }, (_, i) => i), ...more(all[0])] : Object.keys(all[0]), cls = kind === "thing" && !PLAIN.has(Object.getPrototypeOf(all[0])) ? all[0].constructor.name : null, label = kind === "tuple" ? K.make : `{${keys.slice(0, 7).join(" ")}}`;
            const C = keys.map((k) => column(all.map((v) => v[k]), `${label}.${k}`)), arg = C.map((_, i) => `a${i}`), now = C.map((c, i) => (c.kind === 0 ? J(cols[c.id][3]) : c.kind === 6 ? "null" : c.kind === 7 ? "null" : c.kind === 5 ? `s[a${i}[i]]` : `a${i}[i]`)), ties = C.flatMap((c, i) => (c.kind === 6 || c.kind === 7 ? [[i, keys[i], c.kind]] : []));
            const len = kind === "tuple" ? all[0].length : 0, lit = kind === "tuple" ? `[${now.slice(0, len).join(", ")}]` : cls ? `Object.assign(Object.create(${cls}.prototype), { ${keys.map((k, i) => `${prop(k)}: ${now[i]}`).join(", ")} })` : `{ ${keys.map((k, i) => `${prop(k)}: ${now[i]}`).join(", ")} }`;
            const src = `(O, f, n, s, [${arg.join(", ")}]) => { for (let i = 0; i < n; i++) ${keys.length > len && kind === "tuple" ? `{ const o = O[f + i] = ${lit}; ${keys.slice(len).map((k, i) => `${access("o", k)} = ${now[len + i]};`).join(" ")} }` : `O[f + i] = ${lit};`} }`, tie = ties.length ? `(O, f, n, s, [${arg.join(", ")}]) => { for (let i = 0; i < n; i++) { const o = O[f + i]; ${ties.map(([i, k, t]) => `${typeof k === "number" ? `o[${k}]` : access("o", k)} = ${t === 6 ? `O[a${i}[i]]` : `a${i}[i]`};`).join(" ")} } }` : "null";
            m = ["make", make.length, C.map((c) => c.id)]; make.push(`[${src}, ${tie}]`);
        }
        js.push([K.from, n, ...m]);
    }
    // what was there before and is different now
    const late = [], entries = (v) => (v instanceof Map ? [2, [...v].flat()] : v instanceof Set ? [3, [...v]] : Array.isArray(v) ? [1, null] : [0, null]);
    for (const v of [...late0, ...changed]) {
        if (ArrayBuffer.isView(v)) { const s0 = size; put(shuffle(v)); late.push([id(v), 4, v.constructor.name, v.length, s0]); (cost["changed views"] ??= [0, 0])[0] += size - s0; continue; }
        const [t, flat] = entries(v), way = fresh.get(v)?.way.join(".") || ""; if (t === 2) { late.push([id(v), 2, column([...v.keys()], `changed ${way} keys`).id, column([...v.values()], `changed ${way}`).id]); continue; } if (flat) { late.push([id(v), t, column(flat, `changed ${way}`).id]); continue; }
        const K = Object.keys(v), old = fresh.get(v)?.keys?.split(",") || []; late.push([id(v), t, Array.isArray(v) && K.length === v.length ? -1 : column(K, `changed ${way} names`).id, column(K.map((k) => v[k]), `changed ${way}`).id, Array.isArray(v) ? v.length : 0, old.filter((k) => k && !K.includes(k))]);
    }
    const lets = roots.filter((n) => !consts.has(n) && !Object.is(run(n), fresh.first.get(n))).map((n) => [n, run(n)]), setter = lets.map(([n]) => n), values = column(lets.map((q) => q[1]), "names").id;
    const head = Buffer.from(JSON.stringify({ count: next, strings, cols, kinds: js, late, setter, values })), pad = Buffer.alloc((8 - ((head.length + 4) % 8)) % 8, 32), len = Buffer.alloc(4); len.writeUInt32LE(head.length + pad.length);
    const script = `// Made by tools/bake.mjs: how to put together again what world.bin holds.\nconst WORLD = {\n    roots: { ${[...needRoot].map((n) => `${n}: () => ${n}`).join(", ")} },\n    set: { ${setter.map((n) => `${n}: (v) => { ${n} = v; }`).join(", ")} },\n    named: { ${[...functions.keys()].join(", ")} },\n    make: [\n        ${make.join(",\n        ")},\n    ],\n};\n`;
    const report = [`${next} things of ${LIST.length} makes, ${strings.length} words, head ${(head.length / 1024) | 0} KB, columns ${(size / 1048576).toFixed(1)} MB`, ...Object.entries(cost).sort((a, b) => b[1][0] - a[1][0]).slice(0, 60).map(([k, [b, n]]) => `${(b / 1048576).toFixed(2).padStart(7)} MB ${String(n).padStart(9)}  ${k}`), `functions that are lost: ${[...gone].length}`, ...[...gone].sort((a, b) => b[1] - a[1]).slice(0, 80).map(([k, n]) => `${String(n).padStart(6)}  ${k.slice(-230)}`)].join("\n");
    return { data: Buffer.concat([len, head, pad, ...chunks]), script, report };
}
export const packWorld = { before, after };
