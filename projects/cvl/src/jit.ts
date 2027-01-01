// Turns a definition that runs often while compiling into JavaScript. It does what `ev` (src/core.ts) does when it runs
// code, step for step, and gives the same values: a function still knows its term and what it was made with.
import { apply, ev, Fun, nothingFits, proj, providedBy, settle, targetOnly, world, type Term, type Value } from './core.ts'

type Js = (as: Value[], cx: any) => Value
const rt = { apply, ev, Fun, nothingFits, proj, providedBy, settle, targetOnly, world: { get value() { return world.value } } }
/** How often a definition runs before it is worth turning into JavaScript. */
export const often = 8

export function jit(t: Term): Js {
  const kept: any[] = [], code: string[] = []; let n = 0
  const name = () => 't' + n++, keep = (x: any) => `K[${kept.push(x) - 1}]`, str = (s: string) => JSON.stringify(s), line = (s: string) => { code.push(s) }
  /** Gives a name to what some code does, so that everything happens in the order it is written. */
  const put = (js: string): string => { const x = name(); line(`const ${x}=${js};`); return x }
  const env = (vs: string[], cx: string) => `{vs:[${vs}],cx:${cx}}`
  const list = (ts: Term[], vs: string[], cx: string) => `[${ts.map(t => go(t, vs, cx))}]`
  const fun = (t: Term, vs: string[], cx: string): string => {
    const from = code.length, as = t.ns.map(name); line(`(as,cx2)=>{${as.map((a: string, i: number) => `const ${a}=as[${i}];`).join('')}`)
    tail(t.b, [...vs, ...as], cx); line('}'); return code.splice(from).join('\n')
  }
  /** Code whose value the function returns. */
  const tail = (t: Term, vs: string[], cx: string): void => {
    if (t.t === 'Let') return tail(t.b, [...vs, go(t.v, vs, cx)], cx)
    if (t.t === 'Match') return match(t, vs, cx, (b, vs) => tail(b, vs, cx))
    if (t.t === 'Absurd') return tail(t.e, vs, cx)
    if (t.t === 'With') return tail(t.b, vs, within(t, vs, cx))
    line(`return ${go(t, vs, cx)};`)
  }
  const within = (t: Term, vs: string[], cx: string) => put(`new Map([...(${cx}??[]),[${str(t.g)},${go(t.v, vs, cx)}]])`)
  const match = (t: Term, vs: string[], cx: string, then: (b: Term, vs: string[]) => void) => {
    const s = go(t.s, vs, cx), whole = name(); let seen = false
    for (const a of t.arms) {
      if (a.p.s && !seen) { seen = true; line(`const ${whole}=S(${s});`) }
      const arm = name(), binds = [s]; line(`${arm}:{`); fits(a.p, a.p.s ? whole : s, binds, `break ${arm};`, true); then(a.b, [...vs, ...binds]); line('}')
      if (!a.p.s) return
    }
    line('R.nothingFits();')
  }
  /** Leaves with `no` if the value doesn't fit. Every part of a case gets a name before anything inside them is looked at. */
  const fits = (p: any, v: string, binds: string[], no: string, settled = false): void => {
    const s = p.s; if (!s) return
    if (s.k === 'or') {
      const ok = name(); line(`${ok}:{`)
      for (const q of s.ps) { if (!q.s) { line(`break ${ok};`); break } const next = name(); line(`${next}:{`); fits(q, v, [], `break ${next};`, settled); line(`break ${ok};}`) }
      line(`${no}}`); return
    }
    const w = settled ? v : put(`S(${v})`)
    if (s.k === 'lit') { line(`if(${/^-?\d+$/.test(s.v) ? `${w}.v==='Int'?${w}.n!==${s.v}n:` : ''}${w}.s!==${str(s.v)})${no}`); return }
    if (s.k === 'con') line(`if(${w}.c!==${str(s.c)})${no}`)
    const xs = s.ps.map((_: any, i: number) => put(s.k === 'con' ? `${w}.as[${i}]` : `(${w}.xs??${w}.as)[${i}]`)); binds.push(...xs)
    s.ps.forEach((q: any, i: number) => fits(q, xs[i], binds, no))
  }
  /** Code for a value: a name, or something that can be written anywhere. */
  const go = (t: Term, vs: string[], cx: string): string => {
    switch (t.t) {
      case 'Var': return vs[vs.length - 1 - t.i]
      case 'Glob': return put(`R.world.value(${str(t.g)})`)
      case 'Prim': case 'Sort': case 'Int': case 'Str': case 'DataF': case 'ConF': case 'Key': return keep(ev(t, { vs: [], cx: null }))
      case 'Lam': { const f = fun(t, vs, cx); return put(`new R.Fun(${keep(t.ns)},${keep(t.b)},${f},()=>(${env(vs, cx)}))`) }
      case 'App': {
        if (t.f.t === 'Prim') {
          const d = world.prim(t.f.p)
          if (d) { const as = t.as.map((a: Term, i: number) => { const x = go(a, vs, cx); return d.lazy.includes(i) ? x : put(x) }); return put(`${keep(d)}.f([${as.map((x: string, i: number) => d.lazy.includes(i) ? x : `S(${x})`)}],${cx})`) }
        }
        const f = go(t.f, vs, cx); return put(`R.apply(${f},${list(t.as, vs, cx)},${cx})`)
      }
      case 'Tup': case 'ListT': return put(`{v:'${t.t === 'Tup' ? 'Tup' : 'List'}',xs:${list(t.xs, vs, cx)}}`)
      case 'Data': return put(`{v:'Data',id:${str(t.id)},as:${list(t.as, vs, cx)}}`)
      case 'Con': { const c = `{v:'Con',d:${str(t.d)},c:${str(t.c)},as:${list(t.as, vs, cx)}${t.src ? `,at:${keep(t.src)}` : ''}}`; return put(c) }
      case 'Proj': return put(`R.proj(${go(t.e, vs, cx)},${t.i})`)
      case 'Let': return go(t.b, [...vs, go(t.v, vs, cx)], cx)
      case 'Match': {
        const x = name(), end = name(); line(`let ${x};${end}:{`)
        match(t, vs, cx, (b, vs) => { line(`${x}=${go(b, vs, cx)};break ${end};`) }); line('}'); return x
      }
      case 'With': return go(t.b, vs, within(t, vs, cx))
      case 'ReadKey': return put(`R.providedBy(${cx},${str(t.g)})`)
      case 'Absurd': return go(t.e, vs, cx)
      case 'Emit': return t.m ? go(t.m, vs, cx) : put(`R.targetOnly(${t.at})`)
    }
    return put(`R.ev(${keep(t)},${env(vs, cx)})`)
  }
  const f = fun(t, [], 'cx2')
  return new Function('K', 'R', 'S', `"use strict";return ${f}`)(kept, rt, settle)
}
