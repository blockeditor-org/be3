// The core language: terms, values, evaluation, and deciding whether two values are the same.
//
// Terms (plain data, stored on disk; Var counts binders outwards from 0):
//   Var i | Glob g | Prim p | Meta m | Sort n | Pi ps r | Lam ns b | App f as | TupT fs | Tup xs | Proj e i
//   Data id as | DataF id | Con d c as | ConF d c | Match s arms | Let n v b | Int v | Str v | ListT xs
//   Emit op xs m | Key g | ReadKey g | With g v b | Absurd e
// A pattern binds the value it looks at, then whatever is inside it: { s?: con | lit | tup | or }
export type Term = any
export type Value = any
export type Env = { vs: Value[]; cx: Map<string, Value> | null }

export class RunProblem extends Error { at: any; constructor(m: string, at?: any) { super(m); this.at = at } }
export class Leave extends Error { token: object; value: Value; constructor(t: object, v: Value) { super('leave'); this.token = t; this.value = v } }

type World = { value(g: string): Value; unfold(g: string): Term | null; prim(p: string): { f: (as: Value[], cx: any) => Value; loose: number[]; eff: boolean; n: number } | null }
export let world: World
export const setWorld = (w: World) => { world = w }
export let running = false
export function inMode<T>(run: boolean, f: () => T): T { const old = running; running = run; try { return f() } finally { running = old } }

export const metas: { val: Value | null; len: number; at: number; what: string; never?: boolean }[] = []
let trail: number[] = []
/** Runs something with no unsolved unknowns of its own, then puts the current ones back. */
export function isolated<T>(f: () => T): T {
  const saved = metas.splice(0), t = trail; trail = []
  try { return f() } finally { metas.length = 0; for (const m of saved) metas.push(m); trail = t }
}

export const neu = (h: any, sp: any[] = []): Value => ({ v: 'Neu', h, sp })
export const vVar = (l: number) => neu({ k: 'var', l })
export const env0: Env = { vs: [], cx: null }
export const ext = (e: Env, ...xs: Value[]): Env => ({ vs: [...e.vs, ...xs], cx: e.cx })
export const BOOL = 'std/bool#Bool'
export const vBool = (b: boolean): Value => ({ v: 'Con', d: BOOL, c: b ? 'true' : 'false', as: [] })
export const vInt = (n: bigint | number): Value => ({ v: 'Int', n: BigInt(n) })
export const vStr = (s: string): Value => ({ v: 'Str', s })
export const vList = (xs: Value[]): Value => ({ v: 'List', xs })
export const unit: Value = { v: 'Tup', xs: [] }
const TYPES = new Set(['#Integer', '#Text', '#List', '#Mut', '#Context', '#Never', '#Compiled'])

export function ev(t: Term, e: Env): Value {
  switch (t.t) {
    case 'Var': return e.vs[e.vs.length - 1 - t.i]
    case 'Glob': return running ? world.value(t.g) : neu({ k: 'glob', g: t.g })
    case 'Prim': return TYPES.has(t.p) ? { v: 'PT', p: t.p, as: [] } : { v: 'Prim', p: t.p }
    case 'Meta': return metas[t.m].val ?? neu({ k: 'meta', m: t.m })
    case 'Sort': return { v: 'Sort', n: t.n }
    case 'Pi': return { v: 'Pi', ps: t.ps, r: t.r, env: e }
    case 'Lam': return { v: 'Lam', ns: t.ns, b: t.b, env: e }
    case 'App': { const f = ev(t.f, e), as = t.as.map((a: Term) => ev(a, e)); return apply(f, as, e.cx) }
    case 'TupT': return { v: 'TupT', fs: t.fs, env: e }
    case 'Tup': return { v: 'Tup', xs: t.xs.map((x: Term) => ev(x, e)) }
    case 'Proj': return proj(ev(t.e, e), t.i)
    case 'Data': return { v: 'Data', id: t.id, as: t.as.map((a: Term) => ev(a, e)) }
    case 'DataF': return { v: 'DataF', id: t.id }
    case 'Con': return { v: 'Con', d: t.d, c: t.c, as: t.as.map((a: Term) => ev(a, e)) }
    case 'ConF': return { v: 'ConF', d: t.d, c: t.c, n: t.n }
    case 'Match': return matchOn(ev(t.s, e), t.arms, e)
    case 'Let': return ev(t.b, ext(e, ev(t.v, e)))
    case 'Int': return { v: 'Int', n: BigInt(t.v) }
    case 'Str': return vStr(t.v)
    case 'ListT': return vList(t.xs.map((x: Term) => ev(x, e)))
    case 'Emit':
      if (t.m) return ev(t.m, e)
      if (running) throw new RunProblem('only a target knows what this instruction does, so it can\'t run while compiling', t.at)
      return neu({ k: 'emit', op: ev(t.op, e), xs: t.xs.map((x: Term) => ev(x, e)) })
    case 'Key': return { v: 'Key', g: t.g }
    case 'ReadKey':
      if (!running) return neu({ k: 'key', g: t.g })
      { const v = e.cx?.get(t.g); if (!v) throw new RunProblem(`nothing provides ${short(t.g)} here`); return v }
    case 'With': return ev(t.b, { vs: e.vs, cx: new Map([...(e.cx ?? []), [t.g, ev(t.v, e)]]) })
    case 'Absurd': return ev(t.e, e)
  }
  throw new Error('ev ' + t.t)
}
export const short = (g: string) => g.slice(g.indexOf('#') + 1)

export function apply(f: Value, as: Value[], cx: any = null): Value {
  switch (f.v) {
    case 'Lam': return ev(f.b, { vs: [...f.env.vs, ...as], cx: f.top ? cx : f.env.cx })
    case 'Fn': return f.f(as)
    case 'ConF': return { v: 'Con', d: f.d, c: f.c, as }
    case 'DataF': return { v: 'Data', id: f.id, as }
    case 'PT': return { v: 'PT', p: f.p, as }
    case 'Prim': return prim(f.p, as, cx)
    case 'Neu': return neu(f.h, [...f.sp, { f: 'app', as }])
  }
  throw new Error('apply ' + f.v)
}
function prim(p: string, as: Value[], cx: any): Value {
  const d = world.prim(p)!
  if (running) return d.f(as, cx)
  if (d.eff) return neu({ k: 'prim', p, as })
  const xs = as.map((a, i) => d.loose.includes(i) ? a : whnf(a))
  return xs.some((a, i) => !d.loose.includes(i) && (a.v === 'Neu' || a.v === 'List' && p === '#join' && a.xs.some((x: Value) => whnf(x).v !== 'Str'))) ? neu({ k: 'prim', p, as }) : d.f(xs, cx)
}
export function proj(v: Value, i: number): Value {
  const w = running ? v : whnf(v)
  if (w.v === 'Tup') return w.xs[i]
  if (w.v === 'Con') return w.as[i]
  return neu(w.h, [...w.sp, { f: 'proj', i }])
}
function matchOn(s: Value, arms: any[], e: Env): Value {
  for (const a of arms) {
    const binds: Value[] = [], r = fits(a.p, s, binds)
    if (r === null) return neu({ k: 'stuck', s, arms, env: e })
    if (r) return ev(a.b, ext(e, ...binds))
  }
  if (running) throw new RunProblem('no case fits this value')
  return neu({ k: 'stuck', s, arms, env: e })
}
/** Does a value fit a pattern? null means it can't be decided yet. All fields of a case are bound before anything inside them. */
export function fits(p: any, v: Value, binds: Value[]): boolean | null { binds.push(v); return inside(p, v, binds) }
function inside(p: any, v: Value, binds: Value[]): boolean | null {
  const s = p.s; if (!s) return true
  if (s.k === 'or') { let stuck = false; for (const q of s.ps) { const r = inside(q, v, []); if (r) return true; if (r === null) stuck = true } return stuck ? null : false }
  const w = running ? v : whnf(v)
  if (w.v === 'Neu') return null
  if (s.k === 'lit') return w.v === 'Int' ? w.n === BigInt(s.v) : w.s === s.v
  if (s.k === 'con' && w.c !== s.c) return false
  const xs = s.k === 'con' ? w.as : w.xs ?? w.as
  binds.push(...xs)
  for (let i = 0; i < s.ps.length; i++) { const r = inside(s.ps[i], xs[i], binds); if (r !== true) return r }
  return true
}

const frames = (v: Value, sp: any[]): Value => sp.reduce((a, f) => f.f === 'app' ? apply(a, f.as) : proj(a, f.i), v)
export function force(v: Value): Value {
  while (v.v === 'Neu' && v.h.k === 'meta' && metas[v.h.m].val) v = frames(metas[v.h.m].val, v.sp)
  return v
}
/** Computes until the outermost shape is known. A recursive function stuck on its own match stays folded. */
export function whnf(v: Value): Value {
  for (;;) {
    v = force(v)
    if (v.v !== 'Neu') return v
    const h = v.h; let w: Value | null = null
    if (h.k === 'glob') {
      const b = world.unfold(h.g); if (!b) return v
      let f = ev(b, env0), sp = v.sp
      if (f.v === 'Lam' || f.v === 'Prim') { if (!sp.length) return v; f = apply(f, sp[0].as); sp = sp.slice(1) }
      f = whnf(f); if (f.v === 'Neu' && f.h.k === 'stuck') return v
      w = frames(f, sp)
    } else if (h.k === 'prim') { const r = prim(h.p, h.as, null); if (r.v === 'Neu' && r.h.k === 'prim' && r.h.p === h.p) return v; w = frames(r, v.sp) }
    else if (h.k === 'stuck') { const r = matchOn(h.s, h.arms, h.env); if (r.v === 'Neu' && r.h.k === 'stuck' && r.h.s === h.s) return v; w = frames(r, v.sp) }
    else return v
    v = w
  }
}

/** Every use of a parameter list goes through these two: the type of parameter i, and the result. */
export const paramTy = (pi: Value, i: number, args: Value[]): Value => ev(pi.ps[i].ty, ext(pi.env, ...args.slice(0, i)))
export const resultTy = (pi: Value, args: Value[]): Value => ev(pi.r, ext(pi.env, ...args))
export const fieldTy = (tt: Value, i: number, xs: Value[]): Value => ev(tt.fs[i].ty, ext(tt.env, ...xs.slice(0, i)))

export function attempt(f: () => boolean): boolean {
  const n = trail.length
  if (f()) return true
  while (trail.length > n) metas[trail.pop()!].val = null
  return false
}
function solve(L: number, m: number, v: Value): boolean {
  const t = quote(L, v), len = metas[m].len
  if (!within(t, L, len, m)) return false
  metas[m].val = v; trail.push(m); return true
}
/** Does a term at depth L only use the outermost `len` variables, and not meta m? */
export function within(t: Term, L: number, len: number, m = -1): boolean {
  const go = (t: any, d: number): boolean => {
    if (Array.isArray(t)) return t.every(x => go(x, d))
    if (!t || typeof t !== 'object') return true
    switch (t.t) {
      case 'Var': return t.i < d || L - 1 - (t.i - d) < len
      case 'Meta': return t.m !== m
      case 'Pi': return t.ps.every((p: any, i: number) => go(p.ty, d + i) && go(p.def, d + i)) && go(t.r, d + t.ps.length)
      case 'TupT': return t.fs.every((p: any, i: number) => go(p.ty, d + i))
      case 'Lam': return go(t.b, d + t.ns.length)
      case 'Match': return go(t.s, d) && t.arms.every((a: any) => go(a.b, d + a.n))
      case 'Let': return go(t.v, d) && go(t.b, d + 1)
    }
    return Object.keys(t).every(k => typeof t[k] !== 'object' || go(t[k], d))
  }
  return go(t, 0)
}

const fresh = (L: number, n: number) => Array.from({ length: n }, (_, i) => vVar(L + i))
export function unify(L: number, a: Value, b: Value): boolean {
  a = force(a); b = force(b)
  if (a === b) return true
  const quick = metaCase(L, a, b); if (quick !== null) return quick
  if (a.v === 'Neu' && b.v === 'Neu' && a.h.k === 'glob' && b.h.k === 'glob' && a.h.g === b.h.g && attempt(() => spines(L, a.sp, b.sp))) return true
  a = whnf(a); b = whnf(b)
  const again = metaCase(L, a, b); if (again !== null) return again
  const all = (xs: Value[], ys: Value[]) => xs.length === ys.length && xs.every((x, i) => unify(L, x, ys[i]))
  const isF = (v: Value) => ['Lam', 'ConF', 'Fn', 'Prim'].includes(v.v)
  if (isF(a) || isF(b)) {
    const f = a.v === 'Lam' ? a : b.v === 'Lam' ? b : a.v === 'ConF' ? a : b
    if (a.v === b.v && a.v === 'Prim') return a.p === b.p
    if (a.v === b.v && a.v === 'ConF') return a.d === b.d && a.c === b.c
    const n = f.v === 'Lam' ? f.ns.length : f.n
    if (n === undefined || a.v === 'Fn' || b.v === 'Fn') return false
    const xs = fresh(L, n); return unify(L + n, apply(a, xs), apply(b, xs))
  }
  if (a.v === 'Tup' || b.v === 'Tup') { const n = (a.v === 'Tup' ? a : b).xs.length; return Array.from({ length: n }).every((_, i) => unify(L, proj(a, i), proj(b, i))) }
  if (a.v !== b.v) return false
  switch (a.v) {
    case 'Sort': return a.n === b.n
    case 'PT': return a.p === b.p && all(a.as, b.as)
    case 'Data': return a.id === b.id && all(a.as, b.as)
    case 'DataF': return a.id === b.id
    case 'Con': return a.d === b.d && a.c === b.c && all(a.as, b.as)
    case 'Int': return a.n === b.n
    case 'Str': return a.s === b.s
    case 'List': return all(a.xs, b.xs)
    case 'Key': return a.g === b.g
    case 'Pi': {
      if (a.ps.length !== b.ps.length) return false
      const xs = fresh(L, a.ps.length)
      return a.ps.every((p: any, i: number) => p.imp === b.ps[i].imp && unify(L + i, paramTy(a, i, xs), paramTy(b, i, xs))) && unify(L + xs.length, resultTy(a, xs), resultTy(b, xs))
    }
    case 'TupT': {
      if (a.fs.length !== b.fs.length) return false
      const xs = fresh(L, a.fs.length)
      return a.fs.every((_: any, i: number) => unify(L + i, fieldTy(a, i, xs), fieldTy(b, i, xs)))
    }
    case 'Neu': {
      const h = a.h, g = b.h
      if (h.k !== g.k) return false
      const same = h.k === 'var' ? h.l === g.l : h.k === 'glob' ? h.g === g.g : h.k === 'key' ? h.g === g.g
        : h.k === 'prim' ? h.p === g.p && all(h.as, g.as)
        : h.k === 'stuck' ? h.arms.length === g.arms.length && unify(L, h.s, g.s) && h.arms.every((x: any, i: number) => {
            const y = g.arms[i]; if (JSON.stringify(x.p) !== JSON.stringify(y.p)) return false
            const vs = fresh(L, x.n); return unify(L + x.n, ev(x.b, ext(h.env, ...vs)), ev(y.b, ext(g.env, ...vs)))
          }) : false
      return same && spines(L, a.sp, b.sp)
    }
  }
  return false
}
function metaCase(L: number, a: Value, b: Value): boolean | null {
  const ma = a.v === 'Neu' && a.h.k === 'meta' && !a.sp.length, mb = b.v === 'Neu' && b.h.k === 'meta' && !b.sp.length
  if (ma && mb) return a.h.m === b.h.m || (metas[a.h.m].len >= metas[b.h.m].len ? solve(L, a.h.m, b) : solve(L, b.h.m, a))
  return ma ? solve(L, a.h.m, b) : mb ? solve(L, b.h.m, a) : null
}
const spines = (L: number, x: any[], y: any[]): boolean => x.length === y.length && x.every((f, i) => f.f === y[i].f && (f.f === 'proj' ? f.i === y[i].i : f.as.length === y[i].as.length && f.as.every((v: Value, j: number) => unify(L, v, y[i].as[j]))))

/** Turns a value back into a term at depth L. */
export function quote(L: number, v: Value): Term {
  v = force(v)
  const q = (x: Value) => quote(L, x), qs = (xs: Value[]) => xs.map(q)
  switch (v.v) {
    case 'Sort': return { t: 'Sort', n: v.n }
    case 'PT': return v.as.length ? { t: 'App', f: { t: 'Prim', p: v.p }, as: qs(v.as) } : { t: 'Prim', p: v.p }
    case 'Prim': return { t: 'Prim', p: v.p }
    case 'Data': return { t: 'Data', id: v.id, as: qs(v.as) }
    case 'DataF': return { t: 'DataF', id: v.id }
    case 'Con': return { t: 'Con', d: v.d, c: v.c, as: qs(v.as) }
    case 'ConF': return { t: 'ConF', d: v.d, c: v.c, n: v.n }
    case 'Int': return { t: 'Int', v: v.n.toString() }
    case 'Str': return { t: 'Str', v: v.s }
    case 'List': return { t: 'ListT', xs: qs(v.xs) }
    case 'Tup': return { t: 'Tup', xs: qs(v.xs) }
    case 'Key': return { t: 'Key', g: v.g }
    case 'Lam': { if (v.top) return { t: 'Glob', g: v.g }; const xs = fresh(L, v.ns.length); return { t: 'Lam', ns: v.ns, b: quote(L + xs.length, apply(v, xs)) } }
    case 'Pi': { const xs = fresh(L, v.ps.length); return { t: 'Pi', ps: v.ps.map((p: any, i: number) => ({ ...p, ty: quote(L + i, paramTy(v, i, xs)), ...(p.def ? { def: quote(L + i, ev(p.def, ext(v.env, ...xs.slice(0, i)))) } : {}) })), r: quote(L + xs.length, resultTy(v, xs)) } }
    case 'TupT': { const xs = fresh(L, v.fs.length); return { t: 'TupT', fs: v.fs.map((p: any, i: number) => ({ ...p, ty: quote(L + i, fieldTy(v, i, xs)) })) } }
    case 'Neu': {
      const h = v.h
      const t: Term = h.k === 'var' ? { t: 'Var', i: L - 1 - h.l } : h.k === 'meta' ? { t: 'Meta', m: h.m } : h.k === 'glob' ? { t: 'Glob', g: h.g } : h.k === 'key' ? { t: 'ReadKey', g: h.g }
        : h.k === 'prim' ? { t: 'App', f: { t: 'Prim', p: h.p }, as: qs(h.as) } : h.k === 'emit' ? { t: 'Emit', op: q(h.op), xs: qs(h.xs), m: null }
        : { t: 'Match', s: q(h.s), arms: h.arms.map((a: any) => ({ ...a, b: quote(L + a.n, ev(a.b, ext(h.env, ...fresh(L, a.n)))) })) }
      return v.sp.reduce((a: Term, f: any) => f.f === 'app' ? { t: 'App', f: a, as: qs(f.as) } : { t: 'Proj', e: a, i: f.i }, t)
    }
  }
  throw new RunProblem('this value can\'t be written down')
}

/** Replaces every solved meta in a term. Calls `unsolved` for the others. */
export function zonk(t: Term, L: number, unsolved: (m: number) => void): Term {
  const go = (t: any, L: number): any => {
    if (Array.isArray(t)) return t.map(x => go(x, L))
    if (!t || typeof t !== 'object') return t
    switch (t.t) {
      case 'Meta': if (!metas[t.m].val) { unsolved(t.m); return t } return go(quote(L, metas[t.m].val), L)
      case 'Pi': return { ...t, ps: t.ps.map((p: any, i: number) => ({ ...p, ty: go(p.ty, L + i), ...(p.def ? { def: go(p.def, L + i) } : {}) })), r: go(t.r, L + t.ps.length) }
      case 'TupT': return { ...t, fs: t.fs.map((p: any, i: number) => ({ ...p, ty: go(p.ty, L + i) })) }
      case 'Lam': return { ...t, b: go(t.b, L + t.ns.length) }
      case 'Match': return { ...t, s: go(t.s, L), arms: t.arms.map((a: any) => ({ ...a, b: go(a.b, L + a.n) })) }
      case 'Let': return { ...t, v: go(t.v, L), b: go(t.b, L + 1) }
    }
    const o: any = {}; for (const k of Object.keys(t)) o[k] = typeof t[k] === 'object' ? go(t[k], L) : t[k]
    return o
  }
  return go(t, L)
}

/** Shows a term the way it would be written. */
export function show(t: Term, names: string[] = []): string {
  const s = (x: Term) => show(x, names), args = (xs: Term[]) => xs.length ? `(${xs.map(s).join(', ')})` : ''
  switch (t.t) {
    case 'Var': return names[names.length - 1 - t.i] ?? '_'
    case 'Glob': case 'Key': case 'ReadKey': return short(t.g) + (t.t === 'ReadKey' ? '.*' : '')
    case 'Prim': return t.p.slice(1)
    case 'Meta': return metas[t.m]?.val ? s(quote(names.length, metas[t.m].val)) : '_'
    case 'Sort': return t.n === 0 ? 'Prop' : t.n === 1 ? 'Type' : `Type(${t.n - 1})`
    case 'Pi': { const ns = [...names]; const ps = t.ps.map((p: any) => { const r = (p.n && p.n !== '_' ? p.n + ': ' : '') + show(p.ty, ns) + (p.imp ? ' = _' : ''); ns.push(p.n || '_'); return r }); return `(${ps.join(', ')}) ${show(t.r, ns)}` }
    case 'TupT': { const ns = [...names]; return `(${t.fs.map((p: any) => { const r = (p.n ? p.n + ': ' : '') + show(p.ty, ns); ns.push(p.n || '_'); return r }).join(', ')})` }
    case 'Lam': return `(${t.ns.map((n: any) => n.n).join(', ')}) ${show(t.b, [...names, ...t.ns.map((n: any) => n.n)])}`
    case 'App': return s(t.f) + `(${t.as.map(s).join(', ')})`
    case 'Tup': case 'ListT': return `(${t.xs.map(s).join(', ')})`
    case 'Proj': return s(t.e) + '.' + (t.n ?? t.i)
    case 'Data': return short(t.id) + args(t.as)
    case 'DataF': return short(t.id)
    case 'Con': return (t.c ? '.' + t.c : short(t.d)) + args(t.as)
    case 'ConF': return `${short(t.d)}.${t.c}`
    case 'Match': return `match(${s(t.s)}, ...)`
    case 'Int': return t.v
    case 'Str': return JSON.stringify(t.v)
    case 'Absurd': return s(t.e)
    case 'Let': return show(t.b, [...names, t.n])
  }
  return t.t
}
