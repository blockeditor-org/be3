// Gives a target the tree of one definition. Instructions and functions that take blocks are expanded; other calls stay.
import { env0, ev, fits, ForTarget, freeze, settle, RunProblem, short, unit, vBool, vInt, vList, vStr, whnf, inMode, type Env, type Term, type Value } from './core.ts'
import type { Facts } from './elab.ts'
import type { Compiler } from './facts.ts'
import { prims } from './prims.ts'

const M = 'std/target#'
const con = (d: string, c: string, ...as: Value[]): Value => ({ v: 'Con', d: M + d, c, as })
type At = { g: string; id: number }
type X = { k: 'known'; v: Value } | { k: 'node'; v: Value } | { k: 'block'; t: Term; env: X[]; at: At } | { k: 'leave'; label: Value } | { k: 'parts'; d: string; c: string; xs: X[] }

const parameters = (f: Facts, g: string): string[] => { const o: string[] = []; let s = f.sig(g).ty; while (s.t === 'Pi') { o.push(...s.ps.filter((p: any) => !p.imp).map((p: any) => p.n)); s = s.r } return o }
export const reference = (f: Facts, g: string): Value => con('Reference', '', vStr(short(g)), vStr(f.title(g) ?? ''), vStr(g), vList(parameters(f, g).map(vStr)))
/** What a piece of output is made of: text, a reference to a definition by its name, or the fact that the text comes from. */
export type Item = string | { r: string } | { t: string }
/** Text that was written down, as items. */
export const items = (t: Term): Item[] => t.t === 'Str' ? t.v ? [t.v] : [] : t.t === 'Later' ? [{ t: t.k }] : t.xs.flatMap(items)
export function chunk(v: Value): Item[] {
  const all = settle(settle(v).as[0]).xs.map(settle).flatMap((p: Value): Item[] => p.c === 'text' ? items(freeze(p.as[0])) : [{ r: settle(settle(p.as[0]).as[2]).s }])
  return all.reduce((o: Item[], p: Item) => { const l = o.at(-1); if (typeof p === 'string' && typeof l === 'string') o[o.length - 1] = l + p; else o.push(p); return o }, [])
}

const from = (d: string) => `${short(d)} in ${d.slice(0, d.indexOf('#'))}`

export function reflect(c: Compiler, g: string, op: string): Value {
  let next = 0
  const node = (at: At, k: string, ...as: Value[]) => ({ ...con('Node', k, ...as), at })
  const local = (n: string, title?: string | null) => con('Local', '', vStr(n), vStr(title ?? ''), vInt(++next))
  const data = (at: At, d: string, c: string, xs: X[]) => node(at, 'data', vStr(d && short(d)), vStr(c), vList(xs.map(x => toNode(x, at))))
  const known = (v: Value): X => ({ k: 'known', v })
  const usesTarget = (g: string) => 'target' in c.store.get('needs', g).need

  /** Can this be worked out now, without the target? With `named`, a function may be mentioned that can't, as long as it isn't called here. */
  const fixed = (t: any, env: X[], d = 0, named = false): boolean => {
    if (Array.isArray(t)) return t.every(x => fixed(x, env, d, named))
    if (!t || typeof t !== 'object') return true
    switch (t.t) {
      case 'Var': return t.i < d || env[env.length - 1 - (t.i - d)]?.k === 'known'
      case 'Glob': return !usesTarget(t.g) || named && (c.sig(t.g).ty.t === 'Pi' || fixed(c.want('body', t.g).tm, [], 0, true))
      case 'App': if (t.f.t === 'Glob' && usesTarget(t.f.g)) return false; break
      case 'Emit': case 'ReadKey': return false
      case 'Lam': return fixed(t.b, env, d + t.ns.length, named)
      case 'Let': return fixed(t.v, env, d, named) && fixed(t.b, env, d + 1, named)
      case 'Match': return fixed(t.s, env, d, named) && t.arms.every((a: any) => fixed(a.b, env, d + a.n, named))
      case 'Pi': case 'TupT': return true
    }
    return Object.keys(t).every(k => typeof t[k] !== 'object' || fixed(t[k], env, d, named))
  }
  const run = (t: Term, env: X[]): Value => ev(t, { vs: env.map(x => x.k === 'known' ? x.v : unit), cx: null } as Env)

  const toNode = (x: X, at: At): Value => {
    switch (x.k) {
      case 'node': return x.v
      case 'known': {
        if (x.v.text || x.v.v === 'Rope') return node(at, 'text', x.v)
        const v = settle(x.v)
        if (v.v === 'Int') return node(at, 'integer', v)
        if (v.v === 'Str') return node(at, 'text', v)
        if (v.v === 'Tup' && !v.xs.length) return node(at, 'unit')
        if (v.v === 'Lam') return v.top ? node(at, 'use', reference(c.facts, v.g)) : toNode({ k: 'block', t: v, env: v.env.vs.map(known), at }, at)
        if (v.v === 'Con') return data(at, v.d, v.c, v.as.map(known))
        if (v.v === 'Tup' || v.v === 'List') return data(at, '', v.v === 'List' ? 'list' : '', v.xs.map(known))
        throw new RunProblem('this value only exists while compiling, so the target can\'t be given it', at)
      }
      case 'block': { const ps = x.t.ns.map((n: any) => local(n.n, n.title)); return node(at, 'block', vList(ps), body(x.t.b, [...x.env, ...ps.map((p: Value): X => ({ k: 'node', v: node(at, 'local', p) }))], x.at)) }
      case 'parts': return data(at, x.d, x.c, x.xs)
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
    // A function that is only handed on, as to another compiler, doesn't stop this. Whoever gets it may still call it.
    if (t.t === 'App' && fixed(t, env, 0, true)) try { return known(run(t, env)) } catch (e) { if (!(e instanceof ForTarget)) throw e }
    switch (t.t) {
      case 'Var': return env[env.length - 1 - t.i]
      case 'Lam': return { k: 'block', t, env, at }
      case 'Absurd': return go(t.e, env, at)
      case 'Let': return { k: 'node', v: body(t, env, at) }
      case 'Glob': return { k: 'node', v: node(here, 'use', reference(c.facts, t.g)) }
      case 'Tup': { const xs = t.xs.map((x: Term) => go(x, env, at)); return { k: 'parts', d: '', c: '', xs } }
      case 'ListT': { const xs = t.xs.map((x: Term) => go(x, env, at)); return { k: 'parts', d: '', c: 'list', xs } }
      case 'Con': { const xs = t.as.map((x: Term) => go(x, env, at)); return { k: 'parts', d: t.d, c: t.c, xs } }
      case 'Proj': { const x = go(t.e, env, at); if (x.k === 'parts') return x.xs[t.i]; if (x.k === 'known') { const v = settle(x.v); return known((v.xs ?? v.as)[t.i]) }; throw new RunProblem('a target can\'t take a value apart yet', here) }
      case 'Emit': {
        const o = go(t.op, env, at); if (o.k !== 'known') throw new RunProblem('an instruction has to be known while compiling', here)
        o.v = settle(o.v)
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
        if (f.t === 'Prim' && f.p === '#listEach' && as[1].k === 'known') { const l = settle(as[1].v), b = as[2]; if (b.k === 'block') return { k: 'node', v: node(here, 'steps', vList(l.xs.map((x: Value) => body(b.t.b, [...b.env, known(x)], b.at)))) } }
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
  return con('Function', '', reference(c.facts, g), vBool(fn), vList(ps), vStr(r.v === 'TupT' && !r.fs.length || r.v === 'PT' && r.p === '#Never' ? '' : r.v === 'Data' ? short(r.id) : r.v === 'PT' ? r.p.slice(1) : '_'), body(t, env, start))
}
