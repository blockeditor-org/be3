// Gives a target the tree of one definition. Instructions the target knows, and functions that take blocks, are expanded;
// other calls stay. Everything that doesn't need the program to run is worked out here.
import { BOOL, env0, ev, ext, fieldTy, fits, ForTarget, freeze, inMode, paramTy, quote, resultTy, settle, RunProblem, short, show, unit, vBool, vInt, vList, vStr, vVar, whnf, type Term, type Value } from './core.ts'
import type { Facts } from './elab.ts'
import { isKey, type Compiler } from './facts.ts'
import { prims, steps } from './prims.ts'

const M = 'std/target#'
const con = (d: string, c: string, ...as: Value[]): Value => ({ v: 'Con', d: M + d, c, as })
type At = { g: string; id: number }
/**
 * What is known about a value of the program: all of it, only a node that gives it, its parts, or a place in something
 * that changes. `ty` is its type. `pre` has steps that come before it.
 */
type X = { ty: Value | null; pre?: Value[] } & ({ k: 'known'; v: Value } | { k: 'node'; v: Value } | { k: 'block'; t: Term; env: Env; at: At; g?: string; top?: boolean } | { k: 'leave'; label: Value } | { k: 'parts'; d: string; c: string; xs: X[] } | { k: 'place'; of: X; i: number; whole: Value })
/** `cx` is the local with the context that is provided here, or null for what the function was given. */
type Env = { xs: X[]; cx: Value | null }

const parameters = (f: Facts, g: string): string[] => { const o: string[] = []; let s = f.sig(g).ty; while (s.t === 'Pi') { o.push(...s.ps.filter((p: any) => !p.imp).map((p: any) => p.n)); s = s.r } return o }
/** A key is a definition, and for a generic one also its type arguments, by the hash of their list. */
export const keyOf = (key: string): [string, string | null] => { const i = key.indexOf('<'); return i < 0 ? [key, null] : [key.slice(0, i), key.slice(i + 1)] }
export const reference = (f: Facts, key: string): Value => { const [g] = keyOf(key); return g[0] === '=' ? con('Reference', '', vStr('equal'), vStr(''), vStr(key), vList([vStr('a'), vStr('b')])) : con('Reference', '', vStr(short(g)), vStr(f.title(g) ?? ''), vStr(key), vList(parameters(f, g).map(vStr))) }
/** What a piece of output is made of: text, a reference to a definition by its name, or the fact that the text comes from. */
export type Item = string | { r: string } | { t: string } | Mark
/** Only in binary files (src/binary.ts): a number that depends on the layout, the section for what follows, padding, and the end of a length. */
export type Mark = { n: string; r?: string; at?: number; add: number } | { s: number } | { p: 1 } | { e: 1 }
/** Text that was written down, as items. */
export const items = (t: Term): Item[] => t.t === 'Str' ? t.v ? [t.v] : [] : t.t === 'Later' ? [{ t: t.k }] : t.xs.flatMap(items)
export function chunk(v: Value): Item[] {
  const all = settle(settle(v).as[0]).xs.map(settle).flatMap((p: Value): Item[] => {
    const of = (i: number) => settle(p.as[i]), key = (r: Value) => settle(settle(r).as[2]).s
    switch (p.c) {
      case 'text': return items(freeze(p.as[0]))
      case 'reference': return [{ r: key(p.as[0]) }]
      case 'number': { const n = of(0), d = n.as.map(settle), add = Number(of(1).n); return [{ n: n.c, add, ...(n.c === 'index' || n.c === 'address' ? { r: key(d[0]) } : {}), ...(n.c === 'address' ? { at: Number(d[1].n) } : n.c === 'size' ? { at: Number(d[0].n) } : {}) }] }
      case 'section': return [{ s: Number(of(0).n) }]
      case 'padding': return [{ p: 1 }]
      default: return [{ e: 1 }]
    }
  })
  return all.reduce((o: Item[], p: Item) => { const l = o.at(-1); if (typeof p === 'string' && typeof l === 'string') o[o.length - 1] = l + p; else o.push(p); return o }, [])
}

const from = (d: string) => `${short(d)} in ${d.slice(0, d.indexOf('#'))}`
/** Needs that stop something from being worked out while compiling: every one but these. */
const harmless = (k: string, op: string) => k === 'program' || k.startsWith('word ') && !k.startsWith(`word ${op}.`)
const TRIVIAL = new Set(['local', 'integer', 'text', 'unit', 'use', 'context'])
const holdsPlaces = (v: Value): boolean => { const w = v.v === 'Later' || v.v === 'Rope' ? v : v; return w.v === 'Ref' || w.v === 'Fn' || (w.v === 'Con' || w.v === 'Data' ? w.as : w.v === 'Tup' || w.v === 'List' ? w.xs : w.v === 'Lam' && !w.top ? w.env.vs : []).some(holdsPlaces) }

/** What the target can do: the instructions of one type, and the operations of the language with these names. */
export type Target = { op: string; knows: string[] }

/** With `part`, what this field of a struct gets if nothing is given for it, or null. */
export function reflect(c: Compiler, key: string, target: Target, part?: { T: Value; i: number }): Value | null {
  const { op, knows } = target
  // A list that is known is gone through here, unless it is long and the target can go through one while the program runs.
  const unrolled = knows.includes('listGet') ? 3 : Infinity
  let next = 0, unknown = 1e6, depth = 0
  const [g, targs] = keyOf(key)
  const typed = <T>(f: () => T): T => inMode(false, f), norm = (v: Value | null): Value | null => v && typed(() => whnf(v))
  const INT: Value = { v: 'PT', p: '#Integer', as: [] }, TEXT: Value = { v: 'PT', p: '#Text', as: [] }, UNIT: Value = { v: 'TupT', fs: [], env: env0 }
  const listOf = (A: Value | null): Value | null => A && { v: 'PT', p: '#List', as: [A] }, elem = (T: Value | null): Value | null => { T = norm(T); return T?.v === 'PT' ? T.as[0] : null }
  const node = (at: At, ty: Value | null, k: string, ...as: Value[]): Value => ({ ...con('Node', k, ...as), at, ty })
  const mention = (at: At, ty: Value | null, g: string): Value => ({ ...node(at, ty, 'use', ref(g)), used: g, target })
  const local = (n: string, ty: Value | null, title?: string | null): Value => ({ ...con('Local', '', vStr(n), vStr(title ?? ''), vInt(++next)), ty })
  const known = (v: Value, ty: Value | null): X => ({ k: 'known', v, ty: ty ?? plainType(v) })
  /** The type of a value that says it itself. */
  const plainType = (v: Value): Value | null => v.v === 'Int' ? INT : v.v === 'Str' || v.text || v.v === 'Rope' ? TEXT : v.v === 'Con' && !c.want('data', v.d).params.length ? { v: 'Data', id: v.d, as: [] } : null
  const given = (v: Value, ty: Value | null, pre?: Value[]): X => ({ k: 'node', v, ty, ...(pre?.length ? { pre } : {}) })
  const use = (l: Value, at: At, value?: Value): X => given({ ...node(at, l.ty, 'local', l), ...(value ? { value } : {}) }, l.ty)
  const need = (g: string) => c.needed(g, op)
  const ref = (g: string): Value => ({ ...reference(c.facts, g), op })

  // ---- types
  const numbers = new WeakMap<X, Value>()
  /** What stands for a value inside a type. */
  const inType = (x: X): Value => { if (x.k === 'known') return x.v; let v = numbers.get(x); if (!v) numbers.set(x, v = vVar(unknown++)); return v }
  const type = (t: Term, env: Env): Value => typed(() => ev(t, { vs: env.xs.map(inType), cx: null }))
  /** The types of the parts of a struct, a case or a tuple. */
  const partTypes = (T: Value | null, kase: string, xs: X[]): (Value | null)[] => {
    T = norm(T); const vs: Value[] = []
    if (T?.v === 'TupT') return typed(() => T.fs.map((_: any, i: number) => { const r = fieldTy(T, i, vs); vs.push(xs[i] ? inType(xs[i]) : vVar(unknown++)); return r }))
    const d = T?.v === 'Data' ? c.want('data', T.id) : null; if (!d) return xs.map(() => null)
    if (d.kind === 'struct') return partTypes({ v: 'TupT', fs: d.fields, env: ext(env0, ...T!.as) }, '', xs)
    const P = typed(() => whnf(ev(d.cases.find((x: any) => x.n === kase).ty, ext(env0, ...T!.as)))); if (P.v !== 'Pi') return []
    return typed(() => P.ps.map((_: any, i: number) => { const r = paramTy(P, i, vs); vs.push(xs[i] ? inType(xs[i]) : vVar(unknown++)); return r }))
  }
  const isType = (T: Value | null) => T?.v === 'Sort' || T?.v === 'Pi' && typed(() => whnf(resultTy(T, T.ps.map(() => vVar(unknown++)))).v === 'Sort')
  const isFunction = (T: Value | null) => T?.v === 'Pi' && !isType(T)

  // ---- what can be worked out now
  /** Can this be worked out now, without the target? With `named`, a function may be mentioned that can't, as long as it isn't called here. */
  const fixed = (t: any, env: Env, d = 0, named = false): boolean => {
    if (Array.isArray(t)) { for (const x of t) if (!fixed(x, env, d, named)) return false; return true }
    if (!t || typeof t !== 'object') return true
    switch (t.t) {
      case 'Var': return t.i < d || env.xs[env.xs.length - 1 - (t.i - d)]?.k === 'known'
      case 'Glob': return settledNow(t.g) || named && (c.sig(t.g).ty.t === 'Pi' || !need(t.g).includes('outside') && fixed(c.want('body', t.g).tm, { xs: [], cx: null }, 0, true))
      case 'App': if (t.f.t === 'Glob' && !settledNow(t.f.g)) return false; break
      case 'Emit': if (!t.m || t.d === op) return false; break
      case 'ReadKey': return false
      case 'Prim': return t.p !== '#print'
      case 'Lam': return fixed(t.b, env, d + t.ns.length, named)
      case 'Let': return fixed(t.v, env, d, named) && fixed(t.b, env, d + 1, named)
      case 'Match': { if (!fixed(t.s, env, d, named)) return false; for (const a of t.arms) if (!fixed(a.b, env, d + a.n, named)) return false; return true }
      case 'Pi': case 'TupT': return true
    }
    for (const k of Object.keys(t)) if (typeof t[k] === 'object' && !fixed(t[k], env, d, named)) return false
    return true
  }
  const settledNow = (g: string) => need(g).every(k => harmless(k, op))
  const run = (t: Term, env: Env): Value => ev(t, { vs: env.xs.map(x => x.k === 'known' ? x.v : unit), cx: null })
  /** Works something out now, if it comes to a plain value. What fails is left to fail when the program gets there. */
  const now = (t: Term, env: Env, want: Value | null): X | null => {
    const was = steps.left; steps.left = Math.min(was, 10_000)                   // a loop that goes on for long is for the program to run
    try { const v = run(t, env); return holdsPlaces(v) ? null : known(v, want) } catch (e) { if (e instanceof RunProblem && !e.errs) return null; throw e } finally { steps.left = was }
  }

  // ---- nodes
  const simple = (n: Value): boolean => TRIVIAL.has(n.c) || n.c === 'field' && simple(n.as[0])
  /** Can this be written down again without doing something twice? */
  const light = (x: X): boolean => !x.pre && (x.k === 'known' || x.k === 'block' || x.k === 'leave' || (x.k === 'node' ? simple(x.v) : x.k === 'place' ? light(x.of) : x.xs.every(light)))
  /** Steps that end with a value, as one node. */
  const ending = (pre: Value[], last: Value, at: At): Value => {
    const flat = [...pre, ...(last.c === 'unit' && pre.length ? [] : [last])].flatMap(s => s.c === 'steps' ? s.as[0].xs : [s])
    return flat.length === 1 ? flat[0] : node(at, last.ty, 'steps', vList(flat))
  }
  const before = (pre: Value[], x: X): X => pre.length ? { ...x, pre: [...pre, ...(x.pre ?? [])] } : x
  /** Does everything that has to be done to get a value, once, and gives something that can be used any number of times. */
  const hold = (x: X, pre: Value[], at: At, n = '', title?: string | null): X => {
    if (x.pre) { pre.push(...x.pre); x = { ...x, pre: undefined } }
    if (light(x)) return x
    if (x.k === 'parts') return { ...x, xs: x.xs.map(y => hold(y, pre, at)) }
    if (x.k === 'place') return { ...x, of: hold(x.of, pre, at) }
    const v = toNode(x, at), flat = v.c === 'steps' ? v.as[0].xs : [v], l = local(n, x.ty, title)
    const value = flat.at(-1)!; pre.push(...flat.slice(0, -1), node(v.at, UNIT, 'let', l, value)); return use(l, at, value)
  }
  const data = (at: At, ty: Value | null, d: string, c: string, xs: X[]) => node(at, ty, 'data', vStr(d && short(d)), vStr(c), vList(xs.map(x => toNode(x, at))))
  const toNode = (x: X, at: At): Value => {
    if (x.pre) return ending(x.pre, toNode({ ...x, pre: undefined }, at), at)
    switch (x.k) {
      case 'node': return x.v
      case 'known': {
        if (x.v.text || x.v.v === 'Rope') return node(at, x.ty, 'text', x.v)
        const v = settle(x.v)
        if (v.v === 'Int') return node(at, x.ty, 'integer', v)
        if (v.v === 'Str') return node(at, x.ty, 'text', v)
        if (v.v === 'Tup' && !v.xs.length) return node(at, UNIT, 'unit')
        if (v.v === 'Lam') return v.top ? mention(at, x.ty, v.g) : toNode(opened(v, x.ty, at)!, at)
        if (v.v === 'Con' || v.v === 'Tup') { const xs: Value[] = v.as ?? v.xs, ts = partTypes(x.ty, v.c ?? '', xs.map(y => known(y, null))); return data(at, x.ty, v.d ?? '', v.c ?? '', xs.map((y, i) => known(y, ts[i]))) }
        if (v.v === 'List') return data(at, x.ty, '', 'list', v.xs.map((y: Value) => known(y, elem(x.ty))))
        if (['Key', 'PT', 'Data', 'DataF', 'Sort', 'Pi', 'TupT', 'Prim'].includes(v.v)) return node(at, UNIT, 'unit')             // a type, or the name of a context, is nothing when the program runs
        throw new RunProblem('this value only exists while compiling, so the target can\'t be given it', at)
      }
      case 'block': {
        if (x.g) return mention(at, x.ty, x.g)
        const T = norm(x.ty), vs: Value[] = [], ps: Value[] = x.t.ns.map((n: any, i: number) => { const ty = T?.v === 'Pi' ? typed(() => paramTy(T, i, vs)) : null; vs.push(vVar(unknown++)); return local(n.n, ty, n.title) })
        return node(at, x.ty, 'block', vList(ps), toNode(go(x.t.b, { xs: [...x.env.xs, ...ps.map(p => use(p, at))], cx: x.env.cx }, x.at, T?.v === 'Pi' ? typed(() => resultTy(T, vs)) : null), x.at))
      }
      case 'parts': return data(at, x.ty, x.d, x.c, x.xs)
      case 'place': throw new RunProblem('a target can\'t keep or hand on a reference to a part of something', at)
      case 'leave': throw new RunProblem('an exit can only be called', at)
    }
  }
  /** A function that is known, as something to expand. */
  const opened = (v: Value, ty: Value | null, at: At): X & { k: 'block' } | null => v.v === 'Lam' ? { k: 'block', t: v.top ? c.want('body', v.g).tm : v, env: { xs: v.top ? [] : v.env.vs.map((y: Value) => known(y, null)), cx: null }, at, ty, top: v.top } : null

  // ---- calls
  /** Every parameter that something is done to work out has to be worked out once, before anything else and in order. */
  const inOrder = (t: Term, as: X[]): boolean => {
    const heavy = as.flatMap((x, i) => light(x) ? [] : [i]); if (!heavy.length) return true
    const met: number[] = [], stop = {}, count = new Map<number, number>(), n = as.length
    const first = (t: any, d: number): void => {
      if (Array.isArray(t)) { for (const x of t) first(x, d); return }
      if (!t || typeof t !== 'object') return
      switch (t.t) {
        case 'Var': { const i = n - 1 - (t.i - d); if (t.i >= d && heavy.includes(i)) met.push(i); return }
        case 'Lam': case 'Pi': case 'TupT': return
        case 'App': first(t.f, d); first(t.as, d); throw stop
        case 'Emit': first(t.d === op || !t.m ? t.xs : t.m, d); throw stop          // which instruction it is was known before
        case 'Let': first(t.v, d); first(t.b, d + 1); return
        case 'Match': first(t.s, d); throw stop
        case 'With': case 'ReadKey': throw stop
      }
      for (const k of Object.keys(t)) if (typeof t[k] === 'object') first(t[k], d)
    }
    const all = (t: any, d: number): void => {
      if (Array.isArray(t)) { for (const x of t) all(x, d); return }
      if (!t || typeof t !== 'object') return
      if (t.t === 'Var') { const i = n - 1 - (t.i - d); if (t.i >= d) count.set(i, (count.get(i) ?? 0) + 1); return }
      if (t.t === 'Pi' || t.t === 'TupT') return
      if (t.t === 'Lam') return all(t.b, d + t.ns.length)
      if (t.t === 'Let') { all(t.v, d); return all(t.b, d + 1) }
      if (t.t === 'Match') { all(t.s, d); for (const a of t.arms) all(a.b, d + a.n); return }
      if (t.t === 'Emit') { all(t.op, d); return all(t.d === op || !t.m ? t.xs : t.m, d) }
      for (const k of Object.keys(t)) if (typeof t[k] === 'object') all(t[k], d)
    }
    try { first(t, 0) } catch (e) { if (e !== stop) throw e }
    all(t, 0); return met.length === heavy.length && met.every((x, i) => x === heavy[i]) && heavy.every(i => count.get(i) === 1)
  }
  /** What a function gives for some arguments, written out here. `cx` is the context of where it is called. */
  const expand = (t: Term, env: Env, as: X[], at: At, want: Value | null): X => {
    const pre: Value[] = []; if (++depth > 200) throw new RunProblem('this function is given a function and calls itself, so writing it out here never ends', at)
    if (!inOrder(t, as)) as = as.map(a => hold(a, pre, at))
    try { return before(pre, go(t, { xs: [...env.xs, ...as], cx: env.cx }, at, want)) } finally { depth-- }
  }
  /** Calls a block. It still sees what was provided where it was written, and a function of its own what is provided here. */
  const callBlock = (x: X & { k: 'block' }, as: X[], cx: Value | null, at: At, want: Value | null): X => {
    let t = x.t, n = t.ns.length; if (x.top) x = { ...x, env: { xs: x.env.xs, cx } }; const r = expand(t.b, x.env, as.slice(0, n), x.at, want)
    if (as.length > n) return callMore(r, as.slice(n), cx, at, want)
    return x.env.cx === cx ? r : given(node(at, r.ty, 'within', x.env.cx ?? OUTSIDE, toNode(r, at)), r.ty)
  }
  const OUTSIDE = { ...con('Local', '', vStr('context'), vStr(''), vInt(0)), ty: null }
  const callMore = (f: X, as: X[], cx: Value | null, at: At, want: Value | null): X => {
    if (f.k === 'leave') return given(node(at, { v: 'PT', p: '#Never', as: [] }, 'leave', f.label, toNode(as[0] ?? known(unit, UNIT), at)), { v: 'PT', p: '#Never', as: [] })
    const b = f.k === 'block' ? f : f.k === 'known' ? opened(settle(f.v), f.ty, at) : null
    if (b) return before(f.pre ?? [], callBlock({ ...b, pre: undefined }, as, cx, at, want))
    throw new RunProblem('a target can only call a function that is known while compiling', at)
  }
  /** Arguments in order, each for its parameter's type, and the type of the result. */
  const arguments_ = (T: Value | null, calls: Term[][], env: Env, at: At): { as: X[]; ts: (Value | null)[]; r: Value | null } => {
    const as: X[] = [], ts: (Value | null)[] = []
    for (const raw of calls) {
      const P = norm(T), vs: Value[] = []
      for (const a of raw) { const want: Value | null = P?.v === 'Pi' ? typed(() => paramTy(P, vs.length, vs)) : null, x = go(a, env, at, want); as.push(x); ts.push(want); vs.push(inType(x)) }
      T = P?.v === 'Pi' ? typed(() => resultTy(P, vs)) : null
    }
    return { as, ts, r: T }
  }
  const primitive = (at: At, ty: Value | null, name: string, as: X[]): X => given(node(at, ty, 'primitive', vStr(name), vList(as.map(a => toNode(a, at)))), ty)
  /** The items of a list, if it is written out here. */
  const written = (x: X): X[] | null => x.k === 'parts' && x.c === 'list' ? x.xs : x.k === 'known' ? (A => settle(x.v).xs.map((y: Value) => known(y, A)))(elem(x.ty)) : null
  /** A call of a definition that stays one. */
  const call = (g: string, as: X[], ts: (Value | null)[], imps: boolean[], r: Value | null, at: At): X => {
    const T: Value[] = [], rest: X[] = []                                                   // an implicit value that is known makes another piece too. `unit` stands for one that isn't
    as.forEach((a, i) => { if (isType(norm(ts[i]))) { if (a.k !== 'known') throw new RunProblem('this type has to be known while compiling', at); T.push(a.v) } else { if (imps[i]) T.push(a.k === 'known' ? a.v : unit); if (!imps[i] || a.k !== 'known') rest.push(a) } })
    return given(node(at, r, 'call', ref(generic(g, T, at)), vList(rest.map(a => toNode(a, at)))), r)
  }
  const generic = (g: string, T: Value[], at: At) => { if (!T.length) return g; try { return g + '<' + c.store.put({ t: 'ListT', xs: T.map(t => typed(() => quote(0, t))) }) } catch { throw new RunProblem('this type has to be known while compiling', at) } }
  /** A definition the library has for something the target can't do itself. */
  const fromLibrary = (name: string, as: X[], at: At, cx: Value | null, want: Value | null): X => { const g = 'std/lists#' + name.slice(1); return expandOrCall(g, as, at, cx, want, 1) }
  const expandOrCall = (g: string, as: X[], at: At, cx: Value | null, want: Value | null, calls: number): X => {
    let t = c.want('body', g).tm, n = 0, T: Value | null = typed(() => ev(c.sig(g).ty, env0)); const ts: (Value | null)[] = [], imps: boolean[] = []
    for (; calls && t.t === 'Lam'; calls--) {
      const P = norm(T), vs: Value[] = []
      for (const _ of t.ns) { imps.push(!!P?.ps?.[vs.length]?.imp); ts.push(P?.v === 'Pi' ? typed(() => paramTy(P, vs.length, vs)) : null); vs.push(inType(as[n++])) }
      T = P?.v === 'Pi' ? typed(() => resultTy(P, vs)) : null; t = t.b
    }
    const r = T ?? want
    if (t.t === 'Emit' && t.d !== op && !t.m) { const d = go(t.op, { xs: as, cx }, at, null); throw new RunProblem(`this uses an instruction from ${from(d.k === 'known' ? settle(d.v).d : t.d)}, but the target only knows ${from(op)}`, at) }
    if (t.t === 'Emit' && t.d === op || ts.some(T => isFunction(norm(T))) || as.some(a => holdsBlock(a) || a.k === 'leave' || a.k === 'place')) return expand(t, { xs: [], cx }, as, at, r)
    return call(g, as, ts, imps, r, at)
  }

  // ---- match
  /** Patterns for a value that is only known when the program runs. A target sees one level of them at a time. */
  const match = (s: X, t: Term, env: Env, at: At, here: At, want: Value | null): X => {
    const pre: Value[] = []; let ty = want
    // What is known now: a case that can't be it is left out, and the first that must be it ends the list.
    const may = (p: any, x: X): boolean | null => {
      if (!p.s) return true
      if (p.s.k === 'or') { let r: boolean | null = false; for (const q of p.s.ps) { const o = may(q, x); if (o) return true; if (o === null) r = null } return r }
      if (x.k === 'known') return fits(p, x.v, [])
      if (x.k !== 'parts' || p.s.k === 'lit') return null
      if (p.s.k === 'con' && p.s.c !== x.c) return false
      let r: boolean | null = true; for (let i = 0; i < p.s.ps.length; i++) { const o = may(p.s.ps[i], x.xs[i]); if (o === false) return false; if (o === null) r = null } return r
    }
    const arms: any[] = []; for (const a of t.arms) { const r = may(a.p, s); if (r === false) continue; arms.push(a); if (r) break }
    if (!arms.length) throw new RunProblem('no case fits this value', here)
    const certain = may(arms[0].p, s) === true
    if (!(s.k === 'node' && !s.pre && !arms.some(a => names(a) ))) s = hold(s, pre, at)
    const binds = (p: any, x: X, out: X[]): X[] => { out.push(x); inside(p, x, out); return out }
    const inside = (p: any, x: X, out: X[]) => { if (!p.s?.ps || p.s.k === 'or') return; const xs = parts(x, p.s.c ?? '', p.s.ps.length).map((y, i) => called(y, p.s, i)); out.push(...xs); p.s.ps.forEach((q: any, i: number) => inside(q, xs[i], out)) }
    /** What a case holds goes by the name that the pattern gives it. */
    const called = (y: X, s: any, i: number): X => { const { n, title } = s.ps[i]; return s.k === 'con' && n && y.k === 'node' && y.v.c === 'field' ? { ...y, v: { ...y.v, as: [y.v.as[0], y.v.as[1], vStr(n), vStr(title ?? '')] } } : y }
    const parts = (x: X, k: string, n: number): X[] => {
      if (x.k === 'parts') return x.xs
      if (x.k === 'known') { const v = settle(x.v), xs: Value[] = v.as ?? v.xs, ts = partTypes(x.ty, k, xs.map(y => known(y, null))); return xs.map((y, i) => known(y, ts[i])) }
      return Array.from({ length: n }, (_, i) => field(x, i, k, at))
    }
    if (certain) return before(pre, go(arms[0].b, { xs: [...env.xs, ...binds(arms[0].p, s, [])], cx: env.cx }, at, want))
    const body = (a: any, xs: X[]): Value => { const r = go(a.b, { xs: [...env.xs, ...xs], cx: env.cx }, at, want); if (!ty && norm(r.ty)?.p !== '#Never') ty = r.ty; return toNode(r, at) }
    const tests = (p: any): Value[] => !p.s ? [con('Test', 'any')] : p.s.k === 'or' ? p.s.ps.flatMap(tests) : p.s.k === 'lit' ? [norm(s.ty)?.p === '#Text' ? con('Test', 'text', vStr(p.s.v)) : con('Test', 'integer', vInt(BigInt(p.s.v)))] : [con('Test', 'case', vStr(p.s.c), vInt(c.want('data', norm(s.ty)!.id).cases.findIndex((x: any) => x.n === p.s.c)))]
    const flat = (p: any): boolean => !p.s || p.s.k === 'lit' || p.s.k === 'or' && p.s.ps.every((q: any) => q.s?.k !== 'or' && (!q.s?.ps || !q.s.ps.length || q.s.ps.every((r: any) => !r.s))) || p.s.k === 'con' && p.s.ps.every((q: any) => !q.s)
    if (s.k === 'node' && arms.every(a => flat(a.p))) {
      const S = s, all = arms.map(a => con('Case', '', vList(tests(a.p)), vList(a.p.s?.k === 'con' ? a.p.s.ps.map((q: any) => con('Local', '', vStr(q.n ?? ''), vStr(q.title ?? ''), vInt(0))) : []), body(a, names(a) ? binds(a.p, S, []) : Array(a.n).fill(S))))
      return given(node(here, ty, 'match', toNode(s, at), vList(all)), ty, pre)
    }
    // Patterns inside patterns: each case is tried in turn, and the one that fits leaves with its value.
    const l = local('', ty), tries: Value[] = []
    const attempt = (p: any, x: X, then: () => Value): Value => {
      if (!p.s || may(p, x) === true) return then()
      if (may(p, x) === false) return node(at, UNIT, 'unit')
      if (p.s.k === 'or') { const found = local('', UNIT); return node(at, UNIT, 'steps', vList([node(at, UNIT, 'exit', found, ending([], node(at, UNIT, 'steps', vList([...p.s.ps.map((q: any) => attempt(q, x, () => node(at, UNIT, 'leave', found, node(at, UNIT, 'unit')))), node(at, UNIT, 'leave', skip!, node(at, UNIT, 'unit'))])), at)), then()])) }
      const S = s; let inner: () => Value = then
      if (p.s.ps) { const xs = parts(x, p.s.c ?? '', p.s.ps.length); inner = p.s.ps.reduceRight((k: () => Value, q: any, i: number) => () => attempt(q, xs[i], k), then) }
      if (p.s.k === 'tup' || x.k === 'parts') return inner()
      s = x; const ts = tests(p), v = toNode(x, at); s = S
      return node(at, UNIT, 'match', v, vList([con('Case', '', vList(ts), vList([]), inner()), con('Case', '', vList([con('Test', 'any')]), vList([]), node(at, UNIT, 'unit'))]))
    }
    let skip: Value | null = null
    for (const a of arms) {
      skip = local('', UNIT); const S = s
      const tried = attempt(a.p, S, () => node(at, UNIT, 'leave', l, body(a, binds(a.p, S, []))))
      tries.push(hasOr(a.p) ? node(at, UNIT, 'exit', skip, tried) : tried)
    }
    l.ty = ty; if (may(arms.at(-1).p, s) !== true) tries.push(node(at, { v: 'PT', p: '#Never', as: [] }, 'primitive', vStr('fail'), vList([node(at, TEXT, 'text', vStr('no case fits this value'))])))
    return given(node(here, ty, 'exit', l, ending(tries.slice(0, -1), tries.at(-1)!, at)), ty, pre)
  }
  const hasOr = (p: any): boolean => p.s?.k === 'or' || !!p.s?.ps?.some(hasOr)
  /** Does a case use the value it looks at, or what is in it? */
  const names = (a: any): boolean => { const go = (t: any, d: number): boolean => Array.isArray(t) ? t.some(x => go(x, d)) : !!t && typeof t === 'object' && (t.t === 'Var' ? t.i >= d && t.i < d + a.n : t.t === 'Lam' ? go(t.b, d + t.ns.length) : t.t === 'Let' ? go(t.v, d) || go(t.b, d + 1) : t.t === 'Match' ? go(t.s, d) || t.arms.some((b: any) => go(b.b, d + b.n)) : t.t === 'Pi' || t.t === 'TupT' ? false : Object.keys(t).some(k => typeof t[k] === 'object' && go(t[k], d))); return go(a.b, 0) }
  const field = (x: X, i: number, kase: string, at: At): X => {
    if (x.k === 'parts') return before(x.pre ?? [], x.xs[i])
    if (x.k === 'known') { const v = settle(x.v), xs: Value[] = v.xs ?? v.as; return known(xs[i], partTypes(x.ty, v.c ?? '', xs.map(y => known(y, null)))[i]) }
    const T = norm(x.ty), ty = partTypes(T, kase, [])[i] ?? null, d = T?.v === 'Data' ? c.want('data', T.id) : null
    const n = d ? d.kind === 'struct' ? d.fields[i].n : (r => { while (r && r.t !== 'Pi') r = null; return r?.ps[i]?.n ?? '' })(d.cases.find((y: any) => y.n === kase)?.ty) : T?.fs?.[i]?.n ?? ''
    return given({ ...node(at, ty, 'field', toNode(x, at), vInt(i), vStr(n === '_' ? '' : n), vStr(d?.kind === 'struct' ? d.fields[i].title ?? '' : '')), ...(d?.kind === 'struct' ? { part: { T, i }, target } : {}) }, ty)
  }

  // ---- terms
  const go = (t: Term, env: Env, at: At, want: Value | null): X => {
    if (t.at !== undefined && at.id < 0) at = { g: at.g, id: t.at }
    const here = t.at !== undefined && at.g === g && at.id >= 0 && depth === 0 ? { g, id: t.at } : at
    if (t.t !== 'Lam' && t.t !== 'Var' && fixed(t, env)) { const r = now(t, env, want ?? typeOf(t, env)); if (r) return r }
    // A function that is only handed on, as to another compiler, doesn't stop this. Whoever gets it may still call it.
    else if (t.t === 'App' && fixed(t, env, 0, true)) try { const r = now(t, env, want); if (r) return r } catch (e) { if (!(e instanceof ForTarget)) throw e }
    switch (t.t) {
      case 'Var': return env.xs[env.xs.length - 1 - t.i]
      case 'Lam': return { k: 'block', t, env, at, ty: want }
      case 'Absurd': return go(t.e, env, at, null)
      case 'Let': {
        const pre: Value[] = []
        while (t.t === 'Let') {
          const ty = t.ty ? type(t.ty, env) : UNIT, x = go(t.v, env, at, ty)
          if (t.n === '_' && !t.ty) { const n = toNode(x, at); if (n.c !== 'unit') pre.push(n); env = { xs: [...env.xs, known(unit, UNIT)], cx: env.cx } }
          else if (x.k === 'parts' && x.c === 'list' && !x.xs.some(y => y.k === 'block')) { const l = local(t.n, ty, t.title), value = toNode({ ...x, pre: undefined }, at); pre.push(...(x.pre ?? []), node(at, UNIT, 'let', l, value)); env = { xs: [...env.xs, use(l, at, value)], cx: env.cx } }
          else env = { xs: [...env.xs, hold(x.ty ? x : { ...x, ty }, pre, at, t.n === '_' ? '' : t.n, t.title)], cx: env.cx }
          t = t.b
        }
        return before(pre, go(t, env, at, want))
      }
      case 'Glob': {
        const T = want ?? typed(() => ev(c.sig(t.g).ty, env0))
        if (isFunction(norm(T)) && c.sig(t.g).ty.t === 'Pi') return { k: 'block', t: c.want('body', t.g).tm, env: { xs: [], cx: null }, at, ty: T, g: t.g, top: true }
        return given(mention(here, T, t.g), T)
      }
      case 'Tup': case 'Con': case 'ListT': {
        const list = t.t === 'ListT', ts: Term[] = t.xs ?? t.as, xs: X[] = [], T = norm(want)
        const kase = t.c ?? ''; for (const [i, x] of ts.entries()) xs.push(go(x, env, at, list ? elem(T) : partTypes(T, kase, xs)[i] ?? null))
        if (xs.length && xs.every(x => x.k === 'known' && !x.pre)) { const vs = xs.map(x => (x as any).v); return known(list ? vList(vs) : t.t === 'Tup' ? { v: 'Tup', xs: vs } : { v: 'Con', d: t.d, c: t.c, as: vs }, want) }
        return { k: 'parts', d: t.d ?? '', c: list ? 'list' : t.c ?? '', xs, ty: want ?? (t.t === 'Tup' ? { v: 'TupT', fs: xs.map(x => ({ n: '', ty: { t: 'In', vs: [], cx: null, b: typed(() => quote(0, x.ty!)) } })), env: env0 } : null) }
      }
      case 'Proj': {
        const x = go(t.e, env, at, null)
        if (x.k === 'parts' && !x.xs.every(light)) { const pre: Value[] = []; const y = hold(x, pre, at); return before(pre, field(y, t.i, '', here)) }
        return field(x, t.i, '', here)
      }
      case 'ReadKey': { const T = norm(typed(() => ev(c.sig(t.g).ty, env0))), ty = T?.as[0] ?? null; return given(node(here, ty, 'context', ref(t.g)), ty) }
      case 'With': {
        const T = norm(typed(() => ev(c.sig(t.g).ty, env0))), pre: Value[] = [], v = hold(go(t.v, env, at, T?.as[0] ?? null), pre, at), l = local('context', null), b = go(t.b, { xs: env.xs, cx: l }, at, want)
        return given(node(here, b.ty, 'provide', ref(t.g), toNode(v, at), l, toNode(b, at)), b.ty, pre)
      }
      case 'Emit': {
        if (t.d !== op && t.m) return go(t.m, env, at, want)
        const o = go(t.op, env, at, null); if (o.k !== 'known') throw new RunProblem('an instruction has to be known while compiling', here)
        o.v = settle(o.v)
        if (o.v.d !== op) throw new RunProblem(`this uses an instruction from ${from(o.v.d)}, but the target only knows ${from(op)}`, here)
        return given(node(here, want, 'emit', o.v, vList(t.xs.map((x: Term) => toNode(go(x, env, here, typeOf(x, env)), here)))), want)
      }
      case 'Match': return match(go(t.s, env, at, null), t, env, at, here, want)
      case 'App': return app(t, env, at, here, want)
    }
    throw new RunProblem('the target can\'t be given this', here)
  }
  /** The type of something that only has a name or is a call, if nothing else says it. */
  const typeOf = (t: Term, env: Env): Value | null => {
    switch (t.t) {
      case 'Var': return env.xs[env.xs.length - 1 - t.i]?.ty ?? null
      case 'Int': return INT
      case 'Str': return TEXT
      case 'Glob': case 'Prim': return t.t === 'Prim' && !prims[t.p] ? null : typed(() => ev(c.sig(t.g ?? t.p).ty, env0))
      case 'App': { const F = norm(typeOf(t.f, env)); return F?.v === 'Pi' && F.ps.length === t.as.length ? resultTyped(F, t.as, env) : null }
      case 'Proj': return partTypes(typeOf(t.e, env), '', [])[t.i] ?? null
      case 'Let': { let e = env; while (t.t === 'Let') { e = { xs: [...e.xs, { k: 'node', v: unit, ty: t.ty ? type(t.ty, e) : UNIT }], cx: e.cx }; t = t.b } return typeOf(t, e) }
    }
    return null
  }
  const resultTyped = (F: Value, as: Term[], env: Env): Value => typed(() => resultTy(F, as.map(a => ev(a, { vs: env.xs.map(inType), cx: null }))))
  const app = (t: Term, env: Env, at: At, here: At, want: Value | null): X => {
    let f = t; const raw: Term[][] = []; while (f.t === 'App') { raw.unshift(f.as); f = f.f }
    if (f.t === 'Lam') { const as = raw.flat().map(a => go(a, env, here, null)); return expand(f.b, env, as, at, want) }
    if (f.t !== 'Glob' && f.t !== 'Prim') { const h = go(f, env, here, null), as = h.k === 'leave' ? raw.flat().map(a => go(a, env, here, h.label.ty)) : arguments_(h.ty, raw, env, here).as; return callMore(h, as, env.cx, here, want ?? typeOf(t, env)) }
    const T = typed(() => ev(c.sig(f.g ?? f.p).ty, env0)), a = arguments_(T, raw, env, here), as = a.as, r = want ?? a.r
    if (f.t === 'Glob') return expandOrCall(f.g, as, here, env.cx, r, raw.length)
    // Items of a list can need steps of their own, which come before whatever is done with the list.
    const pre: Value[] = [], ready = as.some(x => x.pre && written(x)) ? as.map(x => hold(x, pre, here)) : as
    return before(pre, operation(f.p, ready, a.ts, a.r, env, here, r))
  }
  /** What the language can do itself. `own` is the type it gives, and `r` the one that is wanted. */
  const operation = (p: string, as: X[], ts: (Value | null)[], own: Value | null, env: Env, here: At, r: Value | null): X => {
    const name = p.slice(1), last = as.at(-1)!
    switch (p) {
      case '#exit': {
        const b = last.k === 'block' ? last : last.k === 'known' ? opened(settle(last.v), last.ty, here) : null; if (!b) break
        const l = local(b.t.ns[0].n, r, b.t.ns[0].title), x = go(b.t.b, { xs: [...b.env.xs, { k: 'leave', label: l, ty: null }], cx: b.env.cx }, b.at, r)
        return given(node(here, r, 'exit', l, toNode(x, b.at)), r)
      }
      case '#place': { const i = as[3]; if (i.k === 'known') return { k: 'place', of: as[2], i: Number(settle(i.v).n), whole: as[0].k === 'known' ? as[0].v : null, ty: own }; break }
      case '#read': if (as[1].k === 'place') return read(as[1], here); break
      case '#assign': if (as[1].k === 'place') return assign(as[1], as[2], here); break
      case '#concat': return joined(as, here)
      case '#join': { const xs = written(as[0]), by = as[1]; if (xs && by.k === 'known' && settle(by.v).s === '') return joined(xs, here); break }
      case '#equal': {
        const E = norm(as[0].k === 'known' ? as[0].v : null)
        if (E?.v === 'Data' && c.want('data', E.id).cases.some((k: any) => k.ty.t === 'Pi') || E?.v === 'Data' && c.want('data', E.id).kind === 'struct' || E?.v === 'TupT' || E?.p === '#List') return given(node(here, r, 'call', ref('=<' + c.store.put(typed(() => quote(0, E!)))), vList([toNode(as[1], here), toNode(as[2], here)])), r)
        return primitive(here, r, 'equal', as.slice(1))
      }
      case '#listLength': { const xs = written(as[1]); if (xs && xs.every(light)) return known(vInt(xs.length), INT); break }
      case '#listGet': { const xs = written(as[1]), i = as[2]; if (xs && xs.every(light) && i.k === 'known') { const x = xs[Number(settle(i.v).n)]; if (x) return x } break }
      case '#listEach': case '#listMap': case '#listNumbered': case '#listFold': {
        const at2 = p === '#listEach' ? 1 : 2, xs = written(as[at2]), f = last; if (!xs || xs.length > unrolled && !xs.some(x => holdsBlock(x))) break
        const pre: Value[] = [], ys = xs.map(x => hold(x, pre, here)), R = as[1]?.k === 'known' ? as[1].v : null, out = (x: X) => p === '#listEach' ? UNIT : R
        if (p === '#listFold') { let x = as[3]; for (const y of ys) x = hold(callMore(f, [x, y], env.cx, here, R), pre, here); return before(pre, x) }
        const zs = ys.map((y, i) => { const z = callMore(f, p === '#listNumbered' ? [y, known(vInt(i), INT)] : [y], env.cx, here, out(y)); if (p !== '#listEach') return hold(z, pre, here); const n = toNode(z, here); if (n.c !== 'unit') pre.push(n); return z })
        return p === '#listEach' ? given(ending(pre, node(here, UNIT, 'unit'), here), UNIT) : before(pre, zs.every(z => z.k === 'known') ? known(vList(zs.map(z => (z as any).v)), listOf(R)) : { k: 'parts', d: '', c: 'list', xs: zs, ty: listOf(R) })
      }
      case '#listConcat': { const x = written(as[1]), y = written(as[2]); if (x && y && [...x, ...y].every(light)) return { k: 'parts', d: '', c: 'list', xs: [...x, ...y], ty: r }; break }
      case '#loop': if (knows.includes('loop')) { const b = callMore(last, [], env.cx, here, UNIT); return given(node(here, r, 'loop', toNode(b, here)), r) } break
    }
    const plain = as.filter((_, i) => !isType(norm(ts[i])))
    if (knows.includes(name)) return primitive(here, r, name, plain)
    if (c.store.get('look', 'std/lists#' + name)) return fromLibrary(p, as, here, env.cx, r)
    throw new RunProblem(`${name} only works while compiling`, here)
  }
  const holdsBlock = (x: X): boolean => x.k === 'block' || x.k === 'parts' && x.xs.some(holdsBlock) || x.k === 'known' && holdsLam(x.v)
  const holdsLam = (v: Value): boolean => v.v === 'Lam' || (v.as ?? v.xs ?? []).some(holdsLam)
  const joined = (xs: X[], at: At): X => {
    const flat = xs.flatMap((x): X[] => x.k === 'node' && !x.pre && x.v.c === 'primitive' && x.v.as[0].s === 'concat' ? x.v.as[1].xs.map((n: Value) => given(n, TEXT)) : [x])
    if (!knows.includes('concat')) throw new RunProblem('concat only works while compiling', at)
    return primitive(at, TEXT, 'concat', flat)
  }
  const read = (x: X, at: At): X => x.k !== 'place' ? primitive(at, elem(x.ty), 'read', [x]) : field(read(x.of, at), x.i, '', at)
  /** Changing a part of something puts a copy with the change in its place. */
  const assign = (x: X & { k: 'place' }, v: X, at: At): X => {
    const pre: Value[] = [], of = hold(x.of, pre, at), val = hold(v, pre, at), was = hold(read(of, at), pre, at), T = norm(x.whole)!, n = T.v === 'TupT' ? T.fs.length : c.want('data', T.id).fields.length
    const whole: X = { k: 'parts', d: T.id ?? '', c: '', ty: x.whole, xs: Array.from({ length: n }, (_, i) => i === x.i ? val : field(was, i, '', at)) }
    return before(pre, of.k === 'place' ? assign(of, whole, at) : primitive(at, UNIT, 'assign', [of, whole]))
  }

  // ---- the definition
  const start = { g, id: 0 }, fn = (ps: Value[], r: Value | null, b: X, isFn: boolean, self = key, context = false) => con('Function', '', ref(self), vBool(isFn), vList(ps), shape(c, r), vBool(context), toNode(b, start))
  if (g === '=') {
    const T = ev(c.store.term(targs!), env0), a = local('a', T), b = local('b', T), B: Value = { v: 'Data', id: BOOL, as: [] }
    return fn([a, b], B, go(equality(c, T, c.store.term(targs!)), { xs: [use(a, start), use(b, start)], cx: null }, start, B), true)
  }
  if (part) { const { T, i } = part, f = c.want('data', T.id).fields[i]; return f.def ? toNode(go(f.def, { xs: [...T.as.map((a: Value) => known(a, null)), ...Array.from({ length: i }, () => known(unit, UNIT))], cx: null }, start, partTypes(T, '', [])[i]), start) : null }
  let t = c.want('body', g).tm, S: Value = norm(ev(c.sig(g).ty, env0))!; const ps: Value[] = [], xs: X[] = [], types: Value[] = targs ? ev(c.store.term(targs), env0).xs : [], isFn = S.v === 'Pi'
  while (t.t === 'Lam' && S.v === 'Pi') {
    const vs: Value[] = []
    t.ns.forEach((n: any, i: number) => { const ty = typed(() => paramTy(S, i, vs)); let x: X; const imp = isType(norm(ty)) || S.ps[i].imp ? types.shift() : null; if (isType(norm(ty))) x = known(imp ?? vVar(unknown++), ty); else if (imp && !(imp.v === 'Tup' && !imp.xs.length)) x = known(imp, ty); else { const l = local(n.n, ty, n.title); ps.push(l); x = use(l, start) } xs.push(x); vs.push(inType(x)) })
    S = norm(typed(() => resultTy(S, vs)))!; t = t.b
  }
  return fn(ps, S, go(t, { xs, cx: null }, start, S), isFn, key, need(g).some(isKey))
}

/** A term with two variables, the values to compare, for types that have parts. */
function equality(c: Compiler, T: Value, ty: Term): Term {
  const B = (v: string): Term => ({ t: 'Con', d: BOOL, c: v, as: [] }), same = (E: Term, a: Term, b: Term): Term => ({ t: 'App', f: { t: 'Prim', p: '#equal' }, as: [E, a, b] }), V = (i: number): Term => ({ t: 'Var', i })
  const all = (xs: Term[]): Term => xs.length ? xs.reduceRight((r, x) => ({ t: 'Match', s: x, arms: [{ p: { s: { k: 'con', c: 'true', ps: [] } }, n: 1, b: lift(r) }, { p: { s: { k: 'con', c: 'false', ps: [] } }, n: 1, b: B('false') }] })) : B('true')
  const lift = (t: any, d = 0): any => Array.isArray(t) ? t.map(x => lift(x, d)) : !t || typeof t !== 'object' ? t : t.t === 'Var' ? t.i >= d ? { t: 'Var', i: t.i + 1 } : t : t.t === 'Match' ? { ...t, s: lift(t.s, d), arms: t.arms.map((a: any) => ({ ...a, b: lift(a.b, d + a.n) })) } : Object.fromEntries(Object.entries(t).map(([k, v]) => [k, lift(v, d)]))
  return inMode(false, () => {
    if (T.v === 'PT') return { t: 'App', f: { t: 'Glob', g: 'std/lists#sameLists' }, as: [ty.as[0], V(1), V(0)] }
    const d = T.v === 'Data' ? c.want('data', T.id) : null, part = (F: Value, i: number, vs: Value[]) => quote(0, F.v === 'Pi' ? paramTy(F, i, vs) : fieldTy(F, i, vs)), plain = (n: number) => Array.from({ length: n }, () => unit)
    if (!d || d.kind === 'struct') { const F = d ? { v: 'TupT', fs: d.fields, env: ext(env0, ...T.as) } : T; return all(F.fs.map((_: any, i: number) => same(part(F, i, plain(i)), { t: 'Proj', e: V(1), i }, { t: 'Proj', e: V(0), i }))) }
    const pat = (k: any, n: number) => ({ s: { k: 'con', c: k.n, ps: Array.from({ length: n }, () => ({})) } })
    return { t: 'Match', s: V(1), arms: d.cases.map((k: any) => {
      const F = whnf(ev(k.ty, ext(env0, ...T.as))), n = F.v === 'Pi' ? F.ps.length : 0                // a binds 1 + n, then b binds 1 + n
      return { p: pat(k, n), n: n + 1, b: { t: 'Match', s: V(n + 1), arms: [{ p: pat(k, n), n: n + 1, b: all(Array.from({ length: n }, (_, i) => same(part(F, i, plain(i)), V(n - 1 - i + n + 1), V(n - 1 - i)))) }, { p: {}, n: 1, b: B('false') }] } }
    }) }
  })
}

/** What a target needs to know about a type: a value of `Shape` (projects/cvl/lib/std/target.cvl). */
export function shape(c: Compiler, ty: Value | null): Value {
  return inMode(false, () => {
    const T = ty && whnf(ty), s = (k: string, ...as: Value[]) => con('Shape', k, ...as)
    if (!T) return s('other', vStr('_'))
    if (T.v === 'TupT') return T.fs.length ? s('tuple', vInt(T.fs.length)) : s('unit')
    if (T.v === 'PT') return T.p === '#Integer' ? s('integer') : T.p === '#Text' ? s('text') : T.p === '#Never' ? s('never') : T.p === '#Context' ? s('unit') : T.p === '#List' ? s('list', shape(c, T.as[0])) : T.p === '#Mut' ? s('mut', shape(c, T.as[0])) : s('other', vStr(show(quote(0, T))))
    if (T.v === 'Pi') return s('function')
    if (T.v === 'Sort') return s('unit')
    if (T.v !== 'Data') return s('other', vStr('_'))
    const d = c.want('data', T.id)
    if (d.sort === 0) return s('unit')
    return d.kind === 'struct' ? s('struct', vStr(short(T.id))) : d.kind === 'enum' ? s('cases', vStr(short(T.id)), vList(d.cases.map((k: any) => vStr(k.n))), vBool(d.cases.every((k: any) => k.ty.t !== 'Pi'))) : s('other', vStr(short(T.id)))
  })
}
