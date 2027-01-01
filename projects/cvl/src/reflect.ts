// Gives a target the tree of one definition. Instructions and functions that take blocks are expanded; other calls stay.
import { env0, ev, fits, RunProblem, short, unit, vBool, vInt, vList, vStr, whnf, inMode, type Env, type Term, type Value } from './core.ts'
import type { Facts } from './elab.ts'
import type { Compiler } from './facts.ts'
import { prims } from './prims.ts'

const M = 'std/target#'
const con = (d: string, c: string, ...as: Value[]): Value => ({ v: 'Con', d: M + d, c, as })
type At = { g: string; id: number }
type X = { k: 'known'; v: Value } | { k: 'node'; v: Value } | { k: 'block'; t: Term; env: X[]; at: At } | { k: 'leave'; label: Value } | { k: 'parts'; xs: X[]; make: (xs: Value[]) => Value }

export const reference = (f: Facts, g: string): Value => con('Reference', '', vStr(short(g)), vStr(f.title(g) ?? ''), vStr(g))
export function chunk(v: Value): any[] { return v.as[0].xs.map((p: Value) => p.c === 'text' ? p.as[0].s : { r: p.as[0].as[2].s }).reduce((o: any[], p: any) => { if (typeof p === 'string' && typeof o.at(-1) === 'string') o[o.length - 1] += p; else o.push(p); return o }, []) }

const from = (d: string) => `${short(d)} in ${d.slice(0, d.indexOf('#'))}`

export function reflect(c: Compiler, g: string, op: string): Value {
  let next = 0
  const node = (at: At, k: string, ...as: Value[]) => ({ ...con('Node', k, ...as), at })
  const local = (n: string, title?: string | null) => con('Local', '', vStr(n), vStr(title ?? ''), vInt(++next))
  const known = (v: Value): X => ({ k: 'known', v })
  const usesTarget = (g: string) => 'target' in c.store.get('needs', g).need

  /** Can this be worked out now, without the target? */
  const fixed = (t: any, env: X[], d = 0): boolean => {
    if (Array.isArray(t)) return t.every(x => fixed(x, env, d))
    if (!t || typeof t !== 'object') return true
    switch (t.t) {
      case 'Var': return t.i < d || env[env.length - 1 - (t.i - d)]?.k === 'known'
      case 'Glob': return !usesTarget(t.g)
      case 'Emit': case 'ReadKey': return false
      case 'Lam': return fixed(t.b, env, d + t.ns.length)
      case 'Let': return fixed(t.v, env, d) && fixed(t.b, env, d + 1)
      case 'Match': return fixed(t.s, env, d) && t.arms.every((a: any) => fixed(a.b, env, d + a.n))
      case 'Pi': case 'TupT': return true
    }
    return Object.keys(t).every(k => typeof t[k] !== 'object' || fixed(t[k], env, d))
  }
  const run = (t: Term, env: X[]): Value => ev(t, { vs: env.map(x => x.k === 'known' ? x.v : unit), cx: null } as Env)

  const toNode = (x: X, at: At): Value => {
    switch (x.k) {
      case 'node': return x.v
      case 'known': {
        const v = x.v
        if (v.v === 'Int') return node(at, 'integer', v)
        if (v.v === 'Str') return node(at, 'text', v)
        if (v.v === 'Tup' && !v.xs.length) return node(at, 'unit')
        if (v.v === 'Lam' && v.top) return node(at, 'use', reference(c.facts, v.g))
        throw new RunProblem('this value only exists while compiling, so the target can\'t be given it', at)
      }
      case 'block': { const ps = x.t.ns.map((n: any) => local(n.n, n.title)); return node(at, 'block', vList(ps), body(x.t.b, [...x.env, ...ps.map((p: Value): X => ({ k: 'node', v: node(at, 'local', p) }))], x.at)) }
      case 'parts': throw new RunProblem('a target can\'t be given a value with parts yet', at)
      case 'leave': throw new RunProblem('an exit can only be called', at)
    }
  }
  /** A run of steps, ending with the value of the last one. */
  const body = (t: Term, env: X[], at: At): Value => {
    const steps: Value[] = []
    for (;;) {
      while (t.t === 'Absurd') t = t.e
      if (t.t !== 'Let') break
      const x = go(t.v, env, at)
      if (t.n === '_' ) { if (x.k === 'node') steps.push(x.v); env = [...env, x] }
      else if (x.k === 'node') { const l = local(t.n, t.title); steps.push(node(x.v.at, 'let', l, x.v)); env = [...env, { k: 'node', v: node(at, 'local', l) }] }
      else env = [...env, x]
      t = t.b
    }
    const last = go(t, env, at), l = toNode(last, at)
    const flat = [...steps, ...(l.c === 'unit' && steps.length ? [] : [l])].flatMap(s => s.c === 'steps' ? s.as[0].xs : [s])
    return flat.length === 1 ? flat[0] : node(at, 'steps', vList(flat))
  }
  const enter = (t: Term, env: X[], as: X[], at: At): X => ({ k: 'node', v: body(t, [...env, ...as], at) })
  const callee = (t: Term, as: X[], at: At): X | null => {                  // t is a closed function; null means "leave the call"
    let env: X[] = [], n = 0; const all = as
    while (t.t === 'Lam') { env = [...env, ...all.slice(n, n + t.ns.length)]; n += t.ns.length; t = t.b }
    return t.t === 'Emit' || all.some(x => x.k === 'block' || x.k === 'leave') ? simple(t) ? go(t, env, at) : enter(t, env, [], at) : null
  }
  const simple = (t: Term) => t.t !== 'Let'
  const go = (t: Term, env: X[], at: At): X => {
    if (t.at !== undefined && at.id < 0) at = { g: at.g, id: t.at }
    const here = t.at !== undefined && at.g === g && at.id >= 0 && depth === 0 ? { g, id: t.at } : at
    if (t.t !== 'Lam' && t.t !== 'Var' && fixed(t, env)) return known(run(t, env))
    switch (t.t) {
      case 'Var': return env[env.length - 1 - t.i]
      case 'Lam': return { k: 'block', t, env, at }
      case 'Absurd': return go(t.e, env, at)
      case 'Let': return { k: 'node', v: body(t, env, at) }
      case 'Glob': return { k: 'node', v: node(here, 'use', reference(c.facts, t.g)) }
      case 'Tup': { const xs = t.xs.map((x: Term) => go(x, env, at)); return { k: 'parts', xs, make: xs => ({ v: 'Tup', xs }) } }
      case 'Con': { const xs = t.as.map((x: Term) => go(x, env, at)); return { k: 'parts', xs, make: as => ({ v: 'Con', d: t.d, c: t.c, as }) } }
      case 'Proj': { const x = go(t.e, env, at); if (x.k === 'parts') return x.xs[t.i]; if (x.k === 'known') return known((x.v.xs ?? x.v.as)[t.i]); throw new RunProblem('a target can\'t take a value apart yet', here) }
      case 'Emit': {
        const o = go(t.op, env, at); if (o.k !== 'known') throw new RunProblem('an instruction has to be known while compiling', here)
        if (o.v.d !== op) throw new RunProblem(`this uses an instruction from ${from(o.v.d)}, but the target only knows ${from(op)}`, here)
        return { k: 'node', v: node(here, 'emit', o.v, vList(t.xs.map((x: Term) => toNode(go(x, env, here), here)))) }
      }
      case 'Match': {
        const s = go(t.s, env, at); if (s.k !== 'known') throw new RunProblem('only a value that is known while compiling can be matched here', here)
        for (const a of t.arms) { const b: Value[] = []; if (fits(a.p, s.v, b)) return go(a.b, [...env, ...b.map(known)], at) }
        throw new RunProblem('no case fits this value', here)
      }
      case 'App': {
        let f = t, raw: Term[] = []; while (f.t === 'App') { raw = [...f.as, ...raw]; f = f.f }
        const as = raw.map(a => go(a, env, here))
        if (f.t === 'Var') {
          const x = env[env.length - 1 - f.i]
          if (x.k === 'leave') return { k: 'node', v: node(here, 'leave', x.label, toNode(as[0], here)) }
          if (x.k === 'block') return enter(x.t.b, x.env, as, x.at)
        }
        if (f.t === 'Lam') return enter(f.b, env, as, at)
        if (f.t === 'Prim' && f.p === '#exit' && as[1].k === 'block') { const b = as[1], l = local(b.t.ns[0].n, b.t.ns[0].title); return { k: 'node', v: node(here, 'exit', l, body(b.t.b, [...b.env, { k: 'leave', label: l }], b.at)) } }
        if (f.t === 'Prim' && f.p === '#listEach' && as[1].k === 'known') { const l = as[1].v, b = as[2]; if (b.k === 'block') return { k: 'node', v: node(here, 'steps', vList(l.xs.map((x: Value) => body(b.t.b, [...b.env, known(x)], b.at)))) } }
        if (f.t === 'Glob') {
          depth++; let r: X | null; try { r = callee(c.want('body', f.g).tm, as, here) } finally { depth-- }
          if (r) return r
          const sig = c.sig(f.g).ty, imp: boolean[] = []; let s = sig; while (s.t === 'Pi') { imp.push(...s.ps.map((p: any) => p.imp)); s = s.r }
          return { k: 'node', v: node(here, 'call', reference(c.facts, f.g), vList(as.filter((_, i) => !imp[i]).map(a => toNode(a, here)))) }
        }
        throw new RunProblem(f.t === 'Prim' && prims[f.p] ? `${f.p.slice(1)} only works while compiling` : 'the target can\'t call this', here)
      }
    }
    throw new RunProblem('the target can\'t be given this', here)
  }
  let depth = 0
  let t = c.want('body', g).tm; const ps: Value[] = [], env: X[] = [], start = { g, id: 0 }
  while (t.t === 'Lam') { for (const n of t.ns) { const l = local(n.n, n.title); ps.push(l); env.push({ k: 'node', v: node(start, 'local', l) }) } t = t.b }
  let s = c.sig(g).ty; const fn = s.t === 'Pi'; while (s.t === 'Pi') s = s.r
  const r = inMode(false, () => whnf(ev(s, env0)))
  return con('Function', '', reference(c.facts, g), vBool(fn), vList(ps), vBool(!(r.v === 'TupT' && !r.fs.length || r.v === 'PT' && r.p === '#Never')), body(t, env, start))
}
