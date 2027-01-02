// Turns code into typed core terms. One instance works on one definition.
import { apply, attempt, BOOL, env0, ev, ext, fieldTy, force, metas, paramTy, quote, resultTy, show, unify, vVar, whnf, within, zonk, type Env, type Term, type Value } from './core.ts'
import { methods, prims, special, typeNames } from './prims.ts'
import type { Node } from './syntax.ts'

export class Problem extends Error { id: number; notes: string[]; constructor(m: string, id: number, notes: string[] = []) { super(m); this.id = id; this.notes = notes } }
/** Something this depends on already has a mistake, which is reported there. */
export class Poison extends Error {}
class Unclear extends Error {}

export type Facts = {
  canon(mod: string, name: string): any                // '#prim', 'mod#name', { module } or null
  suggest(name: string): string | null
  exists(mod: string, name: string): boolean           // whether a file has this name. If it stands for nothing, that is reported where it is
  broken(mod: string): boolean                         // whether a file is missing or can't be read
  shape(g: string): { kind: string; params: number; cases: string[]; statics: string[] } | null
  data(g: string): any
  sig(g: string): { ty: Term; sort: number }
  title(g: string): string
  text(mod: string, file: string): string | null
}
export type Ctx = { L: number; names: { n: string; title?: string | null }[]; tys: Value[]; env: Env; goal: Value | null }
type Tm = { tm: Term; ty: Value; self?: { tm: Term; ty: Value } }
type Given = { ast?: Node; done?: { tm: Term; ty: Value }; id: number }

export const emptyCtx: Ctx = { L: 0, names: [], tys: [], env: env0, goal: null }
export const bind = (c: Ctx, n: string, ty: Value, val: Value = vVar(c.L), title?: string | null): Ctx => ({ L: c.L + 1, names: [...c.names, { n, title }], tys: [...c.tys, ty], env: ext(c.env, val), goal: c.goal })
const UNIT_T: Term = { t: 'TupT', fs: [] }, UNIT: Term = { t: 'Tup', xs: [] }
const unitTy: Value = { v: 'TupT', fs: [], env: env0 }
const INT: Value = { v: 'PT', p: '#Integer', as: [] }, TEXT: Value = { v: 'PT', p: '#Text', as: [] }, NEVER: Value = { v: 'PT', p: '#Never', as: [] }
const boolTy: Value = { v: 'Data', id: BOOL, as: [] }
const sort = (n: number): Value => ({ v: 'Sort', n })
const isPT = (v: Value, p: string) => v.v === 'PT' && v.p === p
const isMeta = (v: Value) => v.v === 'Neu' && v.h.k === 'meta'
const isVar = (v: Value) => v.v === 'Neu' && v.h.k === 'var' && !v.sp.length
const isUnit = (v: Value) => v.v === 'TupT' && !v.fs.length
const OPS: Record<string, string> = { '+': 'add', '-': 'subtract', '*': 'multiply', '/': 'divide', '%': 'remainder', '==': 'equal', '!=': 'notEqual', '<': 'less', '>': 'greater', '<=': 'atMost', '>=': 'atLeast', '&&': 'and', '||': 'or' }
const labelled = (i: Node) => i.k === 'def' && i.n.k === 'name'

export class Elab {
  f: Facts; mod: string; g: string
  constructor(f: Facts, mod: string, g: string) { this.f = f; this.mod = mod; this.g = g }

  fail(m: string, at: Node | number, notes: string[] = []): never { throw new Problem(m, typeof at === 'number' ? at : at.id, notes) }
  show(c: Ctx, v: Value) { return show(quote(c.L, v), c.names.map(n => n.n)) }
  meta(c: Ctx, at: number, what: string): { tm: Term; v: Value } { metas.push({ val: null, len: c.L, at, what }); const m = metas.length - 1; return { tm: { t: 'Meta', m }, v: { v: 'Neu', h: { k: 'meta', m }, sp: [] } } }
  finish(t: Term, L = 0): Term {
    return zonk(t, L, m => { if (metas[m].never) { metas[m].val = unitTy; return } this.fail(`I can't work out ${metas[m].what} here`, metas[m].at) })
  }
  done(t: Term, L = 0): Term { return this.finish(this.finish(t, L), L) }

  // ---- names
  local(c: Ctx, n: string): number { for (let i = c.L - 1; i >= 0; i--) if (c.names[i].n === n) return i; return -1 }
  canonOf(c: Ctx, e: Node): any { return e.k === 'name' && (e.v[0] === '#' || this.local(c, e.v) < 0) ? this.f.canon(this.mod, e.v) : null }
  ref(r: string, at: Node | number): Tm {
    if (r === '#Type') return { tm: { t: 'Sort', n: 1 }, ty: sort(2) }
    if (r === '#Prop') return { tm: { t: 'Sort', n: 0 }, ty: sort(1) }
    if (r === '#Bool') r = BOOL
    if (r[0] === '#') {
      if (r in typeNames) return { tm: { t: 'Prim', p: r }, ty: typeNames[r] ? { v: 'Pi', ps: [{ n: 'T', ty: { t: 'Sort', n: 1 }, imp: false }], r: { t: 'Sort', n: 1 }, env: env0 } : sort(1) }
      if (prims[r]) return { tm: { t: 'Prim', p: r }, ty: ev(this.f.sig(r).ty, env0) }
      if (special.has(r)) this.fail(`\`${r.slice(1)}\` has to be called`, at)
      this.fail(`the language has no ${r}`, at)
    }
    const s = this.f.shape(r), ty = ev(this.f.sig(r).ty, env0)
    if (s) return { tm: s.params ? { t: 'DataF', id: r } : { t: 'Data', id: r, as: [] }, ty }
    return { tm: { t: 'Glob', g: r }, ty }
  }

  // ---- types
  type(c: Ctx, e: Node): { tm: Term; sort: number } {
    if (e.k === 'list' && !(e.items.length === 1 && !labelled(e.items[0]))) {
      const fs: any[] = []; let s = 1, d = c
      for (const i of e.items) {
        if (labelled(i) && !i.ty) this.fail('give this part a type', i)
        const t = this.type(d, labelled(i) ? i.ty : i); s = Math.max(s, t.sort)
        fs.push({ n: labelled(i) ? i.n.v : '', title: i.title ?? null, ty: t.tm }); d = bind(d, labelled(i) ? i.n.v : '_', ev(t.tm, d.env))
      }
      return { tm: { t: 'TupT', fs }, sort: s }
    }
    if (e.k === 'list') return this.type(c, e.items[0])
    if (e.k === 'fn') {
      if (e.body.k === 'op' && e.body.op === '::') this.fail('a type was expected here, but this is a function', e)
      const h = this.params(c, e.l.items, true), r = this.type(h.c, e.body)
      return { tm: { t: 'Pi', ps: h.ps, r: r.tm }, sort: r.sort === 0 ? 0 : Math.max(r.sort, ...h.sorts) }
    }
    const x = this.infer(c, e), T = whnf(x.ty)
    if (isMeta(T)) { unify(c.L, T, sort(1)); return { tm: x.tm, sort: 1 } }
    if (T.v !== 'Sort') this.fail(`a type was expected here, but this is a value of type ${this.show(c, T)}`, e)
    return { tm: x.tm, sort: T.n }
  }
  params(c: Ctx, items: Node[], unnamed: boolean): { c: Ctx; ps: any[]; sorts: number[] } {
    const ps: any[] = [], sorts: number[] = []
    for (const i of items) {
      let n = '_', title: string | null = null, tyAst: Node | null = i, def: Term | undefined, imp = false
      if (labelled(i)) {
        n = i.n.v; title = i.title; tyAst = i.ty
        if (!tyAst) this.fail(`\`${n}\` needs a type`, i)
        imp = i.v?.k === 'name' && i.v.v === '_'
      } else if (!unnamed) this.fail(i.k === 'name' ? `\`${i.v}\` needs a type here, because nothing says what it is` : 'this parameter needs a name and a type', i)
      const t = this.type(c, tyAst!), ty = ev(t.tm, c.env)
      if (labelled(i) && i.v && !imp) def = this.check(c, i.v, ty)
      ps.push({ n, ...(title ? { title } : {}), ty: t.tm, imp, ...(def ? { def } : {}) }); sorts.push(t.sort)
      c = bind(c, n, ty, undefined, title)
    }
    return { c, ps, sorts }
  }
  /** The type a function has judging only by its first line, or null if its body is needed. */
  header(c: Ctx, e: Node): { tm: Term; sort: number } | null {
    const b = e.body, ret = b.k === 'op' && b.op === '::' ? b.a : null
    if (!ret && b.k !== 'block') return null
    const h = this.params(c, e.l.items, false), r = ret ? this.type(h.c, this.promised(h.c, ret).type) : { tm: UNIT_T, sort: 1 }
    return { tm: { t: 'Pi', ps: h.ps, r: r.tm }, sort: r.sort === 0 ? 0 : Math.max(r.sort, ...h.sorts) }
  }
  /** Takes `needs((a, b), T)` apart. */
  promised(c: Ctx, ret: Node): { type: Node; keys: Node[] | null } {
    if (ret.k !== 'call' || this.canonOf(c, ret.a) !== '#needs') return { type: ret, keys: null }
    const [k, t] = ret.args?.items ?? []; if (!k || !t) this.fail('write this as needs((a, b), Type)', ret)
    return { type: t, keys: k.k === 'list' ? k.items : [k] }
  }

  // ---- checking against a known type
  check(c: Ctx, e: Node, T: Value): Term {
    T = whnf(T)
    switch (e.k) {
      case 'fn': if (T.v === 'Pi') return this.lambda(c, e, T); break
      case 'block':
        if (T.v === 'Pi' && T.ps.length === 0) return { t: 'Lam', ns: [], b: this.block(c, e.items, 0, resultTy(T, []), e).tm }
        return this.block(c, e.items, 0, T, e).tm
      case 'list': {
        if (T.v === 'Sort') return this.type(c, e).tm
        if (isPT(T, '#List')) return { t: 'ListT', xs: e.items.map((i: Node) => this.check(c, i, T.as[0])) }
        if (e.items.length === 1 && !labelled(e.items[0])) return this.check(c, e.items[0], T)
        if (T.v === 'TupT') return this.tuple(c, e, T)
        break
      }
      case 'dot': case 'num': case 'str': break
      case 'name': if (e.v === '_') return this.meta(c, e.id, 'what goes').tm
    }
    const x = this.infer(c, e, T)
    return this.coerce(c, x, T, e)
  }
  coerce(c: Ctx, x: { tm: Term; ty: Value }, T: Value, at: Node | number, why = ''): Term {
    const ty = whnf(x.ty); T = whnf(T)
    if (isPT(ty, '#Never') && !isPT(T, '#Never')) { if (isMeta(T)) metas[T.h.m].never = true; return { t: 'Absurd', e: x.tm } }
    if (ty.v === 'Sort' && T.v === 'Sort' && ty.n <= T.n) return x.tm
    if (attempt(() => unify(c.L, ty, T))) return x.tm
    if (why) this.fail(why.replace('%', this.show(c, ty)), at)
    this.fail(`expected ${this.show(c, T)}, but this is ${this.show(c, ty)}`, at)
  }
  tuple(c: Ctx, e: Node, T: Value): Term {
    if (e.items.length !== T.fs.length) this.fail(`expected ${T.fs.length} parts, but there are ${e.items.length}`, e)
    const by: Node[] = []; let pos = 0
    for (const i of e.items) {
      let k = pos++
      if (labelled(i)) { k = T.fs.findIndex((f: any) => f.n === i.n.v); if (k < 0) this.fail(`there is no part called \`${i.n.v}\` in ${this.show(c, T)}`, i) }
      if (by[k]) this.fail('this part is given twice', i)
      by[k] = labelled(i) ? i.v ?? i.ty : i
    }
    const xs: Term[] = [], vs: Value[] = []
    T.fs.forEach((_: any, i: number) => { const t = this.check(c, by[i], fieldTy(T, i, vs)); xs.push(t); vs.push(ev(t, c.env)) })
    return { t: 'Tup', xs }
  }
  lambda(c: Ctx, e: Node, T: Value): Term {
    const items: Node[] = e.l.items, all = items.length === T.ps.length, visible = T.ps.filter((p: any) => !p.imp).length
    if (!all && items.length !== visible) this.fail(`this function is given ${visible} value${visible === 1 ? '' : 's'}, but it names ${items.length}`, e, [`its type is ${this.show(c, T)}`])
    const ns: any[] = [], vs: Value[] = []; let k = 0, d = c
    T.ps.forEach((p: any, i: number) => {
      const it = all || !p.imp ? items[k++] : null, ty = paramTy(T, i, vs)
      let n = '_', title = null
      if (it?.k === 'name') n = it.v
      else if (it && labelled(it)) {
        n = it.n.v; title = it.title
        if (it.ty && !unify(d.L, ev(this.type(d, it.ty).tm, d.env), ty)) this.fail(`\`${n}\` has to be ${this.show(d, ty)}`, it)
      } else if (it) this.fail('use a name here, and `match` to take it apart', it)
      ns.push({ n, ...(title ? { title } : {}) }); vs.push(vVar(d.L)); d = bind(d, n, ty, undefined, title)
    })
    let body = e.body; const R = resultTy(T, vs)
    if (body.k === 'op' && body.op === '::') {
      const r = this.type(d, this.promised(d, body.a).type)
      if (!attempt(() => unify(d.L, ev(r.tm, d.env), R))) this.fail(`this has to give ${this.show(d, R)}`, body.a)
      body = body.b
    }
    return { t: 'Lam', ns, b: this.check({ ...d, goal: null }, body, R) }
  }
  block(c: Ctx, items: Node[], i: number, T: Value | null, at: Node): { tm: Term; ty: Value } {
    const give = (x: { tm: Term; ty: Value }): { tm: Term; ty: Value } => T ? { tm: this.coerce(c, x, T, at, 'this block has to end with a value of type ' + this.show(c, T)), ty: T } : x
    if (i === items.length) return give({ tm: UNIT, ty: unitTy })
    const e = items[i], last = i === items.length - 1
    if (e.k !== 'def') {
      if (last) return T ? { tm: this.check(c, e, T), ty: T } : this.infer(c, e)
      const x = this.infer(c, e, unitTy), tm = this.coerce(c, x, unitTy, e, 'this gives a value of type %, and nothing uses it. To ignore it, write _ := ...')
      const r = this.block(bind(c, '_', unitTy), items, i + 1, T, at)
      return { tm: { t: 'Let', n: '_', v: tm, b: r.tm }, ty: T ?? this.out(c, r.ty, 1, e) }
    }
    if (!e.v) this.fail('to make a name for a value, use :=', e)
    let x: { tm: Term; ty: Value }
    if (e.ty) { const ty = ev(this.type(c, e.ty).tm, c.env); x = { tm: this.check(c, e.v, ty), ty } } else x = this.infer(c, e.v)
    if (e.n.k === 'name') {
      const r = this.block(bind(c, e.n.v, x.ty, ev(x.tm, c.env), e.title), items, i + 1, T, at)
      return { tm: { t: 'Let', n: e.n.v, ...(e.title ? { title: e.title } : {}), ty: quote(c.L, x.ty), v: x.tm, b: r.tm }, ty: T ?? this.out(c, r.ty, 1, e) }
    }
    const val = ev(x.tm, c.env); let d = bind(c, '_', x.ty, val)
    const lets: { n: string; ty: Term; v: Term }[] = []
    e.n.items.forEach((p: Node, k: number) => {
      if (p.k !== 'name') this.fail('use a name here', p)
      if (p.v === '_') return
      const m = this.part(d, { t: 'Var', i: d.L - 1 - c.L }, whnf(d.tys[c.L]), k, p, e.n.items.length)
      lets.push({ n: p.v, ty: quote(d.L, m.ty), v: m.tm }); d = bind(d, p.v, m.ty, ev(m.tm, d.env))
    })
    const r = this.block(d, items, i + 1, T, at)
    return { tm: { t: 'Let', n: '_', ty: quote(c.L, x.ty), v: x.tm, b: lets.reduceRight((b, l) => ({ t: 'Let', ...l, b }), r.tm) }, ty: T ?? this.out(c, r.ty, d.L - c.L, e) }
  }
  /** A type found inside `n` more names, as seen from outside them. */
  out(c: Ctx, ty: Value, n: number, at: Node): Value {
    const t = quote(c.L + n, ty)
    if (!within(t, c.L + n, c.L)) this.fail('the type of this result depends on something named inside the block, so write the type down', at)
    return ev(t, ext(c.env, ...Array.from({ length: n }, () => vVar(1e9))))
  }
  part(c: Ctx, tm: Term, T: Value, i: number, at: Node, count: number): { tm: Term; ty: Value } {
    let tt = T
    if (T.v === 'Data') { const d = this.f.data(T.id); if (d.kind !== 'struct') this.fail(`${this.show(c, T)} has no parts`, at); tt = ev({ t: 'TupT', fs: d.fields }, ext(env0, ...T.as)) }
    if (tt.v !== 'TupT') this.fail(`${this.show(c, T)} has no parts`, at)
    if (tt.fs.length !== count) this.fail(`this has ${tt.fs.length} parts, but ${count} are named`, at)
    const v = ev(tm, c.env)
    return { tm: { t: 'Proj', e: tm, i, n: tt.fs[i].n }, ty: fieldTy(tt, i, Array.from({ length: i }, (_, k) => projV(v, k))) }
  }

  // ---- finding a type
  infer(c: Ctx, e: Node, want: Value | null = null): { tm: Term; ty: Value } {
    switch (e.k) {
      case 'name': {
        if (e.v === '_') { const m = this.meta(c, e.id, 'what goes'); return { tm: m.tm, ty: this.meta(c, e.id, 'the type').v } }
        const l = e.v[0] === '#' ? -1 : this.local(c, e.v)
        if (l >= 0) return { tm: { t: 'Var', i: c.L - 1 - l }, ty: c.tys[l] }
        const r = this.f.canon(this.mod, e.v)
        if (r === null && this.f.exists(this.mod, e.v)) throw new Poison(e.v)
        if (r === null) { const s = this.f.suggest(e.v); this.fail(`\`${e.v}\` isn't defined here`, e, ['a name has to be a definition in this file, a parameter, or imported', ...(s ? [`"${s}" has one: (${e.v}) := #import("${s}")`] : [])]) }
        if (typeof r !== 'string') this.fail(`\`${e.v}\` is a file. Use ${e.v}.something`, e)
        return this.ref(r, e)
      }
      case 'num': {
        const T = want && whnf(want), lit = { tm: { t: 'Int', v: e.v }, ty: INT }
        return T && this.has(T, 'number') ? this.static(c, T, 'number', lit, e) : lit
      }
      case 'str': return this.text(c, e, want && whnf(want))
      case 'dot': return this.dot(c, e, want, null, [])
      case 'list': {
        if (e.items.length === 1 && !labelled(e.items[0])) return this.infer(c, e.items[0], want)
        const xs = e.items.map((i: Node) => ({ n: labelled(i) ? i.n.v : '', ...this.infer(c, labelled(i) ? i.v ?? i.ty : i) }))
        return { tm: { t: 'Tup', xs: xs.map((x: any) => x.tm) }, ty: { v: 'TupT', env: c.env, fs: xs.map((x: any, i: number) => ({ n: x.n, ty: shift(quote(c.L, x.ty), i) })) } }
      }
      case 'block': return this.block(c, e.items, 0, null, e)
      case 'fn': {
        const h = e.body.k === 'op' && e.body.op === '::' || e.body.k === 'block' ? this.header(c, e) : null
        if (h) { const ty = ev(h.tm, c.env); return { tm: this.lambda(c, e, ty), ty } }
        const p = this.params(c, e.l.items, true), r = this.infer(p.c, e.body)
        const R = whnf(r.ty)
        if (R.v === 'Sort') return { tm: { t: 'Pi', ps: p.ps, r: r.tm }, ty: sort(R.n === 0 ? 0 : Math.max(R.n, ...p.sorts)) }
        return { tm: { t: 'Lam', ns: p.ps.map(x => ({ n: x.n })), b: r.tm }, ty: ev({ t: 'Pi', ps: p.ps, r: quote(p.c.L, r.ty) }, c.env) }
      }
      case 'get': return this.plain(c, this.get(c, e), e)
      case 'read': {
        const a = this.infer(c, e.a), T = whnf(a.ty)
        if (isPT(T, '#Context')) { if (a.tm.t !== 'Glob') this.fail('name the context here directly', e.a); return { tm: { t: 'ReadKey', g: a.tm.g, at: e.id }, ty: T.as[0] } }
        const m = this.method(c, a, 'read'); if (!m) this.fail(`${this.show(c, T)} isn't a reference, so there is nothing to read with .*`, e)
        return this.call(c, m, [], want, e)
      }
      case 'un': {
        if (e.op === '-' && e.a.k === 'num') { const T = want && whnf(want), lit = { tm: { t: 'Int', v: (-BigInt(e.a.v)).toString() }, ty: INT }; return T && this.has(T, 'number') ? this.static(c, T, 'number', lit, e) : lit }
        const a = this.infer(c, e.a, want)
        return e.op === '!' ? this.not(c, a, e) : this.call(c, this.method(c, a, 'negate') ?? this.fail(`${this.show(c, a.ty)} can't be negated`, e), [], want, e)
      }
      case 'op': return this.op(c, e, want)
      case 'call': return this.anyCall(c, e, want)
      case 'def': this.fail('a name can\'t be defined here', e)
    }
    return this.fail(`I don't understand this (${e.k})`, e)
  }
  plain(c: Ctx, x: Tm, at: Node): { tm: Term; ty: Value } { if (x.self) this.fail(`\`${at.v}\` is a function. Call it with ()`, at); return x }
  /** Does a type have a function or a case with this name? */
  has(T: Value, n: string): boolean { const s = T.v === 'Data' ? this.f.shape(T.id) : null; return !!s && (s.statics.includes(n) || s.cases.includes(n)) }
  static(c: Ctx, T: Value, n: string, arg: { tm: Term; ty: Value }, at: Node) { return this.call(c, this.f.shape(T.id)!.cases.includes(n) ? this.con(c, T.id, n, at.id, T.as) : this.member(T, n, at), [{ done: arg, id: at.id }], null, at) }
  member(T: Value, n: string, at: Node | number): Tm { const m = this.ref(T.id + '.' + n, at); return T.as.length ? { tm: { t: 'App', f: m.tm, as: T.as.map((a: Value) => ({ q: a })) }, ty: resultTy(whnf(m.ty), T.as) } : m }
  /** x.name(...) where name belongs to the type of x. */
  method(c: Ctx, a: { tm: Term; ty: Value }, n: string): Tm | null {
    const T = whnf(a.ty)
    if (T.v === 'PT' && methods[T.p]?.[n]) return { ...this.ref(methods[T.p][n], 0), self: a }
    if (T.v === 'Data' && this.f.shape(T.id)!.statics.includes(n)) { const m = this.member(T, n, 0); return { tm: unq(m.tm, c.L), ty: m.ty, self: a } }
    if (n === 'equal' && T.v === 'Data' && this.f.data(T.id).kind !== 'opaque') return { ...this.ref('#equal', 0), self: a }
    return null
  }
  not(c: Ctx, a: { tm: Term; ty: Value }, at: Node): { tm: Term; ty: Value } {
    const T = whnf(a.ty)
    if (T.v === 'Data' && T.id === BOOL) return { tm: { t: 'Match', s: a.tm, arms: [['true', 'false'], ['false', 'true']].map(([p, r]) => ({ p: { s: { k: 'con', c: p, ps: [] } }, n: 1, b: { t: 'Con', d: BOOL, c: r, as: [] } })) }, ty: boolTy }
    return this.call(c, this.method(c, a, 'not') ?? this.fail(`${this.show(c, T)} can't be used with !`, at), [], null, at)
  }
  text(c: Ctx, e: Node, T: Value | null): { tm: Term; ty: Value } {
    const has = (n: string) => !!T && this.has(T, n), own = has('text')
    if (own && !has('joined') && e.parts.length > 1) return this.static(c, T, 'text', this.text(c, e, null), e)   // text first, then the type
    const lit = (s: string) => ({ tm: { t: 'Str', v: s }, ty: TEXT }), lift = (x: { tm: Term; ty: Value }) => own ? this.static(c, T, 'text', x, e) : x
    if (e.parts.length === 1) return lift(lit(e.parts[0]))
    const xs: Term[] = []
    for (const p of e.parts) {
      if (typeof p === 'string') { if (p) xs.push(lift(lit(p)).tm); continue }
      let x = this.infer(c, p, own ? T : null); const U = whnf(x.ty)
      if (own && U.v === 'Data' && U.id === T!.id) { xs.push(x.tm); continue }
      if (!isPT(U, '#Text')) x = this.call(c, this.method(c, x, 'text') ?? this.fail(`${this.show(c, U)} can't be put into text, because it has no \`text\``, p), [], null, p)
      xs.push(lift(x).tm)
    }
    const list = { tm: { t: 'ListT', xs }, ty: { v: 'PT', p: '#List', as: [own ? T : TEXT] } }
    return own ? this.static(c, T!, 'joined', list, e) : { tm: { t: 'App', f: { t: 'Prim', p: '#join' }, as: [list.tm, { t: 'Str', v: '' }] }, ty: TEXT }
  }

  /** A case of an enum, with the enum's own parameters still to be worked out. */
  con(c: Ctx, id: string, n: string, at: number, as?: Value[]): Tm {
    const d = this.f.data(id), k = d.cases.find((x: any) => x.n === n)
    const ps = d.params.map((p: any, i: number) => as ? as[i] : k.used[i] ? this.meta(c, at, `\`${p.n}\``).v : unitTy)
    const ty = whnf(ev(k.ty, ext(env0, ...ps)))
    return { tm: ty.v === 'Pi' ? { t: 'ConF', d: id, c: n, n: ty.ps.length } : { t: 'Con', d: id, c: n, as: [] }, ty }
  }
  dot(c: Ctx, e: Node, want: Value | null, args: Node | null, blocks: any[]): { tm: Term; ty: Value } {
    let T = want && whnf(want)
    if (!T || isMeta(T)) this.fail(`I can't tell which type .${e.v} belongs to`, e, ['write the type in front of it'])
    if (T!.v === 'Pi') T = whnf(resultTy(T, T!.ps.map((_: any, i: number) => vVar(c.L + i))))
    const s = T!.v === 'Data' ? this.f.shape(T!.id) : null
    // A value or a function of a type's own, such as Suit.hearts, is found in the same way.
    if (!s?.cases.includes(e.v) && s?.statics.includes(e.v)) { const m = this.member(whnf(T!) as any, e.v, e); return args || blocks.length ? this.call(c, m, this.given(args, blocks), want, e) : m }
    if (!s?.cases.includes(e.v)) this.fail(`${this.show(c, T!)} has no .${e.v}`, e, s?.cases.length ? [`it has ${s.cases.map(x => '.' + x).join(', ')}`] : [])
    const x = this.con(c, T!.id, e.v, e.id)
    return args || blocks.length ? this.call(c, x, this.given(args, blocks), want, e) : x
  }
  get(c: Ctx, e: Node): Tm {
    if (e.a.k === 'name') { const r = this.canonOf(c, e.a); if (r && typeof r === 'object') { const g = this.f.canon(r.module, e.v); if (typeof g !== 'string' && (this.f.broken(r.module) || this.f.exists(r.module, e.v))) throw new Poison(e.v); if (typeof g !== 'string') this.fail(`"${r.module}" has no \`${e.v}\``, e); return this.ref(g, e) } }
    const a = this.infer(c, e.a), T = whnf(a.ty)
    let R = T; if (R.v === 'Pi') R = whnf(resultTy(R, R.ps.map((_: any, i: number) => vVar(c.L + i))))
    if (R.v === 'Sort') {
      const v = whnf(ev(a.tm, c.env)), s = v.id && this.f.shape(v.id)
      if (s?.cases.includes(e.v)) return this.con(c, v.id, e.v, e.id)
      if (s?.statics.includes(e.v)) { const m = v.v === 'Data' ? this.member(v, e.v, e) : this.ref(v.id + '.' + e.v, e); return { ...m, tm: unq(m.tm, c.L) } }
      const p = v.p && methods[v.p]?.[e.v]; if (p) return this.ref(p, e)
      this.fail(`${this.show(c, v)} has no \`${e.v}\``, e)
    }
    if (T.v === 'Data') {
      const d = this.f.data(T.id)
      if (e.v === 'meaning' && d.meaning) return { tm: a.tm, ty: ev(d.meaning, ext(env0, ...T.as)) }
      const i = d.kind === 'struct' ? d.fields.findIndex((f: any) => f.n === e.v) : -1
      if (i >= 0) return this.part(c, a.tm, T, i, e, d.fields.length)
    }
    if (T.v === 'TupT') { const i = T.fs.findIndex((f: any) => f.n === e.v); if (i >= 0) return this.part(c, a.tm, T, i, e, T.fs.length) }
    if (isPT(T, '#Mut')) {
      const U = whnf(T.as[0])
      if (U.v === 'Data' && this.f.data(U.id).kind === 'struct' || U.v === 'TupT') {
        const fs = U.v === 'TupT' ? U.fs : this.f.data(U.id).fields, i = fs.findIndex((f: any) => f.n === e.v)
        if (i >= 0) { const F = fieldTy(U.v === 'TupT' ? U : ev({ t: 'TupT', fs }, ext(env0, ...U.as)), i, []); return { tm: { t: 'App', f: { t: 'Prim', p: '#place' }, as: [quote(c.L, U), quote(c.L, F), a.tm, { t: 'Int', v: String(i) }] }, ty: { v: 'PT', p: '#Mut', as: [F] } } }
      }
    }
    const m = this.method(c, a, e.v); if (m) return m
    const s = T.v === 'Data' ? this.f.data(T.id) : null, have = [...(s?.kind === 'struct' ? s.fields.map((f: any) => f.n) : []), ...(T.v === 'Data' ? this.f.shape(T.id)!.statics : Object.keys(methods[T.p] ?? {}))]
    return this.fail(`${this.show(c, T)} has no \`${e.v}\``, e, have.length ? [`it has ${have.join(', ')}`] : [])
  }

  // ---- calls
  given(args: Node | null, blocks: { label: string | null; b: Node }[]): (Given & { label?: string })[] {
    return [...(args?.items ?? []).map((i: Node) => labelled(i) ? { label: i.n.v, ast: i.v ?? i.ty, id: i.id } : { ast: i, id: i.id }), ...blocks.map(b => ({ label: b.label ?? undefined, ast: b.b, id: b.b.id }))]
  }
  anyCall(c: Ctx, e: Node, want: Value | null): { tm: Term; ty: Value } {
    const r = this.canonOf(c, e.a), gs = this.given(e.args, e.blocks)
    if (typeof r === 'string' && special.has(r)) return this.special(c, r, e, gs, want)
    if (r === '#Type' && gs.length === 1 && gs[0].ast?.k === 'num') { const n = Number(gs[0].ast.v) + 1; return { tm: { t: 'Sort', n }, ty: sort(n + 1) } }
    if (e.a.k === 'dot') return this.dot(c, e.a, want, e.args, e.blocks)
    return this.call(c, e.a.k === 'get' ? this.get(c, e.a) : this.infer(c, e.a), gs, want, e)
  }
  call(c: Ctx, f: Tm, given: (Given & { label?: string })[], want: Value | null, at: Node): { tm: Term; ty: Value } {
    if (f.self) given = [{ done: f.self, id: at.id }, ...given]
    let T = whnf(f.ty), tm = f.tm
    for (;;) {
      if (T.v === 'Sort') {
        const v = whnf(ev(unq(tm, c.L), c.env)), d = v.v === 'Data' ? this.f.data(v.id) : null
        if (d?.kind !== 'struct') this.fail(`${this.show(c, v)} is a type, and it can't be made by calling it`, at)
        tm = { t: 'ConF', d: v.id, c: '', n: d.fields.length }
        T = { v: 'Pi', ps: d.fields.map((x: any) => ({ ...x, imp: false })), r: { t: 'Data', id: v.id, as: d.params.map((_: any, i: number) => ({ t: 'Var', i: d.params.length - 1 - i + d.fields.length })) }, env: ext(env0, ...v.as) }
        break
      }
      if (T.v !== 'Pi') this.fail(`this is a value of type ${this.show(c, T)}, so it can't be called`, at)
      if (!T.ps.length || !T.ps.every((p: any) => p.imp) || given.some(g => g.label && T.ps.some((p: any) => p.n === g.label))) break
      const ms: { tm: Term; v: Value }[] = T.ps.map((p: any) => this.meta(c, at.id, `\`${p.n}\``))
      tm = { t: 'App', f: tm, as: ms.map(m => m.tm) }; T = whnf(resultTy(T, ms.map(m => m.v)))
    }
    const ps = T.ps, slots: (Given | undefined)[] = ps.map(() => undefined); let next = 0
    for (const g of given) {
      let i: number
      if (g.label) { i = ps.findIndex((p: any) => p.n === g.label); if (i < 0) this.fail(`there is no parameter called \`${g.label}\``, g.id, [`the parameters are ${ps.filter((p: any) => p.n !== '_').map((p: any) => p.n).join(', ')}`]); if (slots[i]) this.fail(`\`${g.label}\` is given twice`, g.id) }
      else { while (next < ps.length && (ps[next].imp || slots[next])) next++; i = next; if (i >= ps.length) this.fail(`too many values: this takes ${ps.filter((p: any) => !p.imp).length}`, g.id) }
      slots[i] = g
    }
    const ms = ps.map((p: any) => this.meta(c, at.id, p.n === '_' ? 'a value' : `\`${p.n}\``)), vs = ms.map((m: any) => m.v), R = resultTy(T, vs)
    const as: Term[] = ms.map((m: any) => m.tm)
    const settle = (i: number, t: Term) => {
      as[i] = t; const m = metas[ms[i].tm.m], v = ev(t, c.env)
      if (!m.val) m.val = v; else if (!unify(c.L, v, m.val)) this.fail(`this has to be ${this.show(c, m.val)}`, slots[i]?.id ?? at)
    }
    ps.forEach((_: any, i: number) => { const g = slots[i]; if (g?.done) settle(i, this.coerce(c, g.done, paramTy(T, i, vs), g.id)) })
    if (want && !isPT(whnf(R), '#Never')) attempt(() => unify(c.L, R, want))
    const later = (g: Given, T: Value) => g.ast && (['fn', 'block', 'dot'].includes(g.ast.k) || g.ast.k === 'call' && g.ast.a.k === 'dot' || ['num', 'str'].includes(g.ast.k) && isMeta(force(T)))
    for (const pass of [0, 1, 2]) ps.forEach((p: any, i: number) => {
      const g = slots[i]; if (!g || g.done) return
      const pt = paramTy(T, i, vs), l = later(g, pt)
      if (pass === 0 ? l : pass === 1 ? as[i] !== ms[i].tm || ['fn', 'block'].includes(g.ast!.k) : as[i] !== ms[i].tm) return
      if (pass > 0 && as[i] !== ms[i].tm) return
      settle(i, this.check(c, g.ast!, pt))
    })
    ps.forEach((p: any, i: number) => {
      if (slots[i] || p.imp) return
      const pt = whnf(paramTy(T, i, vs))
      if (p.def) return settle(i, quote(c.L, ev(p.def, ext(T.env, ...vs.slice(0, i)))))
      if (isUnit(pt)) return settle(i, UNIT)
      if (pt.v === 'Pi' && !pt.ps.length) { const r = whnf(resultTy(pt, [])); if (isUnit(r) || isMeta(r) && unify(c.L, r, unitTy)) return settle(i, { t: 'Lam', ns: [], b: UNIT }) }
      if (isMeta(pt) && unify(c.L, pt, unitTy)) return settle(i, UNIT)
      this.fail(p.n === '_' ? 'a value is missing here' : `\`${p.n}\` is missing`, at)
    })
    const f2 = unq(tm, c.L)
    return { tm: f2.t === 'ConF' ? { t: 'Con', d: f2.d, c: f2.c, as, at: at.id } : { t: 'App', f: f2, as, at: at.id }, ty: R }
  }
  op(c: Ctx, e: Node, want: Value | null): { tm: Term; ty: Value } {
    if (e.op === '::') { const T = ev(this.type(c, e.a).tm, c.env); return { tm: this.check(c, e.b, T), ty: T } }
    if (e.op === '|') this.fail('`|` only works inside a pattern', e)
    if (e.op === '=') {
      const a = this.infer(c, e.a), m = this.method(c, a, 'assign')
      if (!m) this.fail(`${this.show(c, a.ty)} isn't a reference, so = can't change it`, e, ['to make a new name, use :='])
      return this.call(c, m!, [{ ast: e.b, id: e.b.id }], null, e)
    }
    if (e.op.length === 2 && e.op[1] === '=' && '+-*/'.includes(e.op[0])) {
      const a = this.infer(c, e.a), simple = a.tm.t === 'Var' || a.tm.t === 'Glob'
      const d = simple ? c : bind(c, '_', a.ty, ev(a.tm, c.env)), s = simple ? a : { tm: { t: 'Var', i: 0 }, ty: a.ty }
      const r = this.method(d, s, 'read'), w = this.method(d, s, 'assign'); if (!r || !w) this.fail(`${this.show(c, a.ty)} isn't a reference, so ${e.op} can't change it`, e)
      const v = this.binary(d, e.op[0], this.call(d, r!, [], null, e), e.b, null, e)
      const o = this.call(d, w!, [{ done: v, id: e.b.id }], null, e)
      return simple ? o : { tm: { t: 'Let', n: '', ty: quote(c.L, a.ty), v: a.tm, b: o.tm }, ty: unitTy }
    }
    const lit = (x: Node) => x.k === 'num' || x.k === 'dot' || x.k === 'un' && x.a.k === 'num'
    let hint = lit(e.a) && ['+', '-', '*', '/', '%'].includes(e.op) ? want : null
    if (lit(e.a) && !lit(e.b)) hint = this.infer(c, e.b).ty
    return this.binary(c, e.op, this.infer(c, e.a, hint), e.b, want, e)
  }
  binary(c: Ctx, op: string, a: { tm: Term; ty: Value }, b: Node, want: Value | null, at: Node): { tm: Term; ty: Value } {
    const T = whnf(a.ty)
    if ((op === '&&' || op === '||') && T.v === 'Data' && T.id === BOOL) {
      const r = this.check(bind(c, '_', boolTy), b, boolTy), k = (n: string, x: Term) => ({ p: { s: { k: 'con', c: n, ps: [] } }, n: 1, b: x }), v = (n: string) => ({ t: 'Con', d: BOOL, c: n, as: [] })
      return { tm: { t: 'Match', s: a.tm, arms: op === '&&' ? [k('true', r), k('false', v('false'))] : [k('true', v('true')), k('false', r)] }, ty: boolTy }
    }
    const m = this.method(c, a, OPS[op]); if (m) return this.call(c, m, [{ ast: b, id: b.id }], want, at)
    const via = (n: string) => this.method(c, a, n)
    if (op === '!=' && via('equal')) return this.not(c, this.call(c, via('equal')!, [{ ast: b, id: b.id }], null, at), at)
    if (op === '>=' && via('less')) return this.not(c, this.call(c, via('less')!, [{ ast: b, id: b.id }], null, at), at)
    if ((op === '>' || op === '<=') && via('less')) {
      const y = { tm: this.check(c, b, T), ty: T }, r = this.call(c, this.method(c, y, 'less')!, [{ done: a, id: at.id }], null, at)
      return op === '>' ? r : this.not(c, r, at)
    }
    return this.fail(`${this.show(c, T)} has no ${op}`, at, T.v === 'Data' ? [`it would come from a \`${OPS[op]}\` in ${T.id.split('#')[1]}`] : [])
  }

  special(c: Ctx, r: string, e: Node, gs: (Given & { label?: string })[], want: Value | null): { tm: Term; ty: Value } {
    const pos = gs.filter(g => !g.label)
    switch (r) {
      case '#match': return this.match(c, e, pos.map(g => g.ast!), want)
      case '#context': {
        if (c.L || !this.root || this.root.id !== e.id) this.fail('a context has to be a definition of its own', e)
        const T = this.type(c, pos[0]?.ast ?? this.fail('say what type this context holds', e))
        return { tm: { t: 'Key', g: this.g }, ty: { v: 'PT', p: '#Context', as: [ev(T.tm, c.env)] } }
      }
      case '#with': {
        if (pos.length !== 3) this.fail('write this as with(context, value) { ... }', e)
        const k = this.infer(c, pos[0].ast!), T = whnf(k.ty)
        if (!isPT(T, '#Context') || k.tm.t !== 'Glob') this.fail('this has to be the name of a context', pos[0].id)
        const v = this.check(c, pos[1].ast!, T.as[0]), b = pos[2].ast!
        const x = want ? { tm: this.check(c, b, want), ty: want } : this.infer(c, b)
        return { tm: { t: 'With', g: k.tm.g, v, b: x.tm }, ty: x.ty }
      }
      case '#emit': {
        const T = want && whnf(want); if (!T || isMeta(T)) this.fail('say what type this instruction gives', e)
        const op = this.infer(c, pos[0]?.ast ?? this.fail('an instruction is missing', e)), rest = e.args?.items[1]
        const xs = !rest ? [] : (rest.k === 'list' ? rest.items : [rest]).map((x: Node) => this.infer(c, x).tm)
        const m = e.blocks[0]?.b, O = whnf(op.ty), d = T!.v === 'Data' ? this.f.data(T!.id) : null
        if (O.v !== 'Data') this.fail('an instruction has to be a value of an enum', pos[0].id)
        return { tm: { t: 'Emit', d: O.id, op: op.tm, xs, m: m ? this.check(c, m, d?.meaning ? ev(d.meaning, ext(env0, ...T!.as)) : T!) : null, at: e.id }, ty: T! }
      }
      case '#file': {
        const p = pos[0]?.ast, name = p?.k === 'str' && p.parts.length === 1 ? p.parts[0] : this.fail('write the name of a file here', e), s = this.f.text(this.mod, name)
        const x = { tm: { t: 'Str', v: s ?? this.fail(`there is no file ${name}`, p!) }, ty: TEXT }, T = want && whnf(want)
        return T && this.has(T, 'text') ? this.static(c, T, 'text', x, e) : x
      }
      case '#enum': case '#struct': case '#type': this.fail(`\`${r.slice(1)}\` has to be a definition of its own, at the top level`, e)
      case '#import': this.fail('an import has to be a definition of its own, at the top level', e)
    }
    return this.fail(`\`${r.slice(1)}\` can't be used here`, e)
  }
  root: Node | null = null

  // ---- match
  match(c: Ctx, e: Node, xs: Node[], want: Value | null): { tm: Term; ty: Value } {
    if (!xs.length) this.fail('say what to match', e)
    const s = this.infer(c, xs[0]), sv = whnf(ev(s.tm, c.env)); let goal = want
    const start = (): Ctx => ({ ...bind(c, '_', s.ty, isVar(sv) ? sv : vVar(c.L)), goal })
    const arms: any[] = [], rows: any[][] = []; const wait: (() => void)[] = []
    xs.slice(1).forEach((a, k) => {
      if (a.k !== 'fn') this.fail('a case is written (pattern) result', a)
      const pat = a.l.items.length === 1 && !labelled(a.l.items[0]) ? a.l.items[0] : a.l
      const p = this.pat(start(), pat, c.L)
      if (!p) this.fail('this case can never happen', pat)
      rows.push([p.p]); const n = p.c.L - c.L
      if (p.c.goal) { arms[k] = { p: p.p, n, b: this.check(p.c, a.body, p.c.goal) }; return }
      const r = this.infer(p.c, a.body), T = whnf(r.ty)
      arms[k] = { p: p.p, n, b: r.tm }
      if (isPT(T, '#Never')) wait.push(() => { if (goal) arms[k].b = { t: 'Absurd', e: arms[k].b } })
      else goal = this.out(c, r.ty, n, a)
    })
    wait.forEach(f => f())
    const T = whnf(s.ty)
    let miss: string | null
    try { miss = this.cover(start(), rows, [c.L]) } catch (x) { if (x instanceof Unclear) this.fail(x.message, e); throw x }
    if (miss) this.fail(`this match doesn't handle ${miss}`, e)
    if (T.v === 'Data' && this.f.data(T.id).sort === 0 && !this.f.data(T.id).single && this.sortOf(c, goal ?? NEVER) !== 0) this.fail(`${this.show(c, T)} is a statement, so what you compute can't depend on how it was proved`, e)
    return { tm: { t: 'Match', s: s.tm, arms }, ty: goal ?? NEVER }
  }
  /** Reads a pattern for the value at level l. Gives null if nothing can fit it. */
  pat(c: Ctx, e: Node, l: number): { c: Ctx; p: any } | null {
    const T = whnf(c.tys[l])
    if (e.k === 'name') { if (e.v === '_') return { c, p: {} }; const names = [...c.names]; names[l] = { n: e.v }; return { c: { ...c, names }, p: { n: e.v } } }
    if (e.k === 'def' && e.ty?.k === 'name' && e.ty.v === '_' && !e.v) { const names = [...c.names]; names[l] = { n: e.n.v, title: e.title }; return { c: { ...c, names }, p: { n: e.n.v, ...(e.title ? { title: e.title } : {}) } } }
    if (e.k === 'list' && e.items.length === 1 && !labelled(e.items[0])) return this.pat(c, e.items[0], l)
    if (e.k === 'op' && e.op === '|') {
      const alts: Node[] = [], go = (x: Node) => { if (x.k === 'op' && x.op === '|') { go(x.a); go(x.b) } else alts.push(x) }; go(e)
      const ps = alts.map(a => { const r = this.pat(c, a, l); if (!r) this.fail('this case can never happen', a); if (r!.c.names.some((n, i) => n.n !== '_' && n.n !== c.names[i]?.n)) this.fail('a case with | can\'t name anything inside it', a); return r!.p })
      return { c, p: { s: { k: 'or', ps } } }
    }
    if (e.k === 'num' || e.k === 'str' || e.k === 'un') {
      const n = e.k === 'un' ? '-' + e.a.v : e.k === 'num' ? e.v : e.parts[0]
      if (!isPT(T, e.k === 'str' ? '#Text' : '#Integer')) this.fail(`this is ${this.show(c, T)}, so it can't be matched with ${e.k === 'str' ? 'text' : 'a number'}`, e)
      return { c, p: { s: { k: 'lit', v: n } } }
    }
    const d = e.k === 'dot' ? e : e.k === 'call' && e.a.k === 'dot' ? e.a : null
    let subs: (Node | null)[], o: { c: Ctx; first: number; n: number; imp: boolean[]; names: string[] } | null, k: any
    const opened = (k: string | null) => { try { return this.open(c, l, k) } catch (x) { if (x instanceof Unclear) this.fail(x.message, d ?? e); throw x } }
    if (d) {
      const s = T.v === 'Data' ? this.f.shape(T.id) : null
      if (!s?.cases.includes(d.v)) this.fail(`${this.show(c, T)} has no .${d.v}`, d, s?.cases.length ? [`it has ${s.cases.map(x => '.' + x).join(', ')}`] : [])
      o = opened(d.v); if (!o) return null
      k = { k: 'con', c: d.v }
    } else if (e.k === 'list') { o = opened(null); if (!o) return null; k = { k: 'tup' } } else return this.fail('this isn\'t a pattern', e)
    const items: Node[] = d ? (e.k === 'call' ? e.args?.items ?? [] : []) : e.items, visible = o.imp.filter(x => !x).length
    if (d && e.k === 'dot' && visible) this.fail(`.${d.v} holds ${visible} value${visible === 1 ? '' : 's'}. Write .${d.v}(${Array(visible).fill('_').join(', ')}) to ignore them`, d)
    if (items.length !== visible && items.length !== o.n) this.fail(`there ${visible === 1 ? 'is 1 value' : `are ${visible} values`} here, but ${items.length} are named`, e)
    subs = []; let i = 0; for (let j = 0; j < o.n; j++) subs.push(o.imp[j] && items.length !== o.n ? null : items[i++])
    let cur = o.c; const ps: any[] = []
    for (let j = 0; j < o.n; j++) {
      if (!subs[j]) { ps.push({}); continue }
      const r = this.pat(cur, subs[j]!, o.first + j); if (!r) return null
      cur = r.c; ps.push(r.p)
    }
    return { c: cur, p: { s: { ...k, ps } } }
  }
  /** Assumes that the value at level l is a certain case, and works out what that says about everything else. */
  open(c: Ctx, l: number, k: string | null): { c: Ctx; first: number; n: number; imp: boolean[]; names: string[] } | null {
    const T = whnf(c.tys[l]), first = c.L; let fs: Value, R: Value | null = null
    if (k === null) {
      fs = T.v === 'Data' && this.f.data(T.id).kind === 'struct' ? ev({ t: 'TupT', fs: this.f.data(T.id).fields }, ext(env0, ...T.as)) : T
      if (fs.v !== 'TupT') throw new Unclear(`${this.show(c, T)} has no parts`)
    } else { const x = this.con(c, T.id, k, 0); fs = x.ty.v === 'Pi' ? x.ty : { ps: [] }; R = x.ty }
    const ps = fs.ps ?? fs.fs, vals: Value[] = []
    ps.forEach((p: any, i: number) => { const ty = fs.ps ? paramTy(fs, i, vals) : fieldTy(fs, i, vals); vals.push(vVar(c.L)); c = bind(c, '_', ty) })
    if (R) {
      if (R.v === 'Pi') R = whnf(resultTy(R, vals))
      const d = this.f.data(T.id), kase = d.cases.find((x: any) => x.n === k)
      const r = this.same(c, R!.as.map((a: Value, i: number) => [a, T.as[i]]).filter((_: any, i: number) => true), kase)
      if (!r) return null
      c = r
    }
    const now = c.env.vs.slice(first, first + ps.length), v = k === null ? T.v === 'Data' ? { v: 'Con', d: T.id, c: '', as: now } : { v: 'Tup', xs: now } : { v: 'Con', d: T.id, c: k, as: now }
    const at = whnf(c.env.vs[l])
    if (isVar(at)) c = this.refine(c, at.h.l, v)[0]
    else if (at.v === 'Con' && k !== null && at.c !== k) return null
    return { c, first, n: ps.length, imp: ps.map((p: any) => !!p.imp), names: ps.map((p: any) => p.n) }
  }
  /** Replaces a variable by a value everywhere. */
  refine(c: Ctx, l: number, v: Value, more: Value[] = []): [Ctx, Value[]] {
    const L = c.L, base = Array.from({ length: L }, (_, i) => i === l ? v : vVar(i)), sub = (x: Value) => ev(quote(L, x), { vs: base, cx: null })
    return [{ ...c, tys: c.tys.map(sub), env: { vs: c.env.vs.map(sub), cx: c.env.cx }, goal: c.goal && sub(c.goal) }, more.map(sub)]
  }
  same(c: Ctx, pairs: Value[][], _k: any): Ctx | null {
    while (pairs.length) {
      const [a, b] = pairs.shift()!.map(whnf)
      if (isMeta(a) || isMeta(b)) { if (!unify(c.L, a, b)) throw new Unclear('I can\'t tell whether this case is possible'); continue }
      if (isVar(a) || isVar(b)) {
        if (isVar(a) && isVar(b) && a.h.l === b.h.l) continue
        const [x, y] = !isVar(b) || isVar(a) && a.h.l > b.h.l ? [a, b] : [b, a], l = x.h.l
        if (mentions(quote(c.L, y), c.L, l)) throw new Unclear('I can\'t tell whether this case is possible')
        const [d, more] = this.refine(c, l, y, pairs.flat()); c = d; pairs = pairs.map((_, i) => [more[2 * i], more[2 * i + 1]]); continue
      }
      if (a.v === 'Con' && b.v === 'Con') { if (a.c !== b.c) return null; pairs.unshift(...a.as.map((x: Value, i: number) => [x, b.as[i]])); continue }
      if (a.v === 'Data' && b.v === 'Data' && a.id === b.id) { pairs.unshift(...a.as.map((x: Value, i: number) => [x, b.as[i]])); continue }
      if (a.v === 'Int' && b.v === 'Int' && a.n !== b.n || a.v === 'Str' && b.v === 'Str' && a.s !== b.s) return null
      if (!attempt(() => unify(c.L, a, b))) throw new Unclear(`I can't tell whether ${this.show(c, a)} and ${this.show(c, b)} can be the same here`)
    }
    return c
  }
  /** Finds something that no row handles, or null if there is nothing. */
  cover(c: Ctx, rows: any[][], cols: number[]): string | null {
    if (!cols.length) return rows.length ? null : ''
    rows = rows.flatMap(r => r[0].s?.k === 'or' ? r[0].s.ps.map((p: any) => [p, ...r.slice(1)]) : [r])
    const [l, ...rest] = cols, T = whnf(c.tys[l]), d = T.v === 'Data' ? this.f.data(T.id) : null, wild = rows.filter(r => !r[0].s).map(r => r.slice(1))
    const say = (a: string, b: string) => b ? a + ', ' + b : a
    if (d?.kind === 'enum' && (rows.some(r => r[0].s) || !rows.length)) {
      for (const k of d.cases) {
        const o = this.open(c, l, k.n); if (!o) continue
        if (!rows.length) return '.' + k.n
        const fields = Array.from({ length: o.n }, (_, i) => o.first + i)
        const w = this.cover(o.c, rows.filter(r => !r[0].s || r[0].s.c === k.n).map(r => [...(r[0].s?.ps ?? fields.map(() => ({}))), ...r.slice(1)]), [...fields, ...rest])
        if (w !== null) return say('.' + k.n + (o.n && w.split(', ').slice(0, o.n).some(x => x !== '_') ? `(${w.split(', ').slice(0, o.n).join(', ')})` : ''), w.split(', ').slice(o.n).join(', '))
      }
      return null
    }
    if (!rows.length) return '_'
    if (rows.some(r => r[0].s?.k === 'tup')) {
      const o = this.open(c, l, null)!, fields = Array.from({ length: o.n }, (_, i) => o.first + i)
      const w = this.cover(o.c, rows.map(r => [...(r[0].s?.ps ?? fields.map(() => ({}))), ...r.slice(1)]), [...fields, ...rest])
      return w === null ? null : `(${w})`
    }
    const w = this.cover(c, wild, rest)
    return w === null ? null : say(rows.some(r => r[0].s?.k === 'lit') ? 'every other value' : '_', w)
  }
  sortOf(c: Ctx, v: Value): number {
    v = whnf(v)
    if (v.v === 'Sort') return v.n + 1
    if (v.v === 'Data') { let r = this.f.sig(v.id).ty; if (r.t === 'Pi') r = r.r; return r.n }
    if (v.v === 'Pi') { let d = c; const vs: Value[] = []; v.ps.forEach((p: any, i: number) => { d = bind(d, '_', paramTy(v, i, vs)); vs.push(vVar(d.L - 1)) }); return this.sortOf(d, resultTy(v, vs)) === 0 ? 0 : 1 }
    if (v.v === 'Neu' && (v.h.k === 'var' && c.tys[v.h.l] || v.h.k === 'glob')) {
      let T = whnf(v.h.k === 'var' ? c.tys[v.h.l] : ev(this.f.sig(v.h.g).ty, env0))
      for (const f of v.sp) { if (f.f !== 'app' || T.v !== 'Pi') return 1; T = whnf(resultTy(T, f.as)) }
      return T.v === 'Sort' ? T.n : 1
    }
    return 1
  }
}
const projV = (v: Value, i: number): Value => { const w = whnf(v); return w.v === 'Tup' ? w.xs[i] : w.v === 'Con' ? w.as[i] : w.v === 'Neu' ? { ...w, sp: [...w.sp, { f: 'proj', i }] } : (() => { throw new Error('proj') })() }
/** Type arguments found as values wait as { q } until the depth is known. */
const unq = (t: any, L: number): any => t?.q ? quote(L, t.q) : t?.t === 'App' ? { ...t, f: unq(t.f, L), as: t.as.map((a: any) => unq(a, L)) } : t
const mentions = (t: Term, L: number, l: number): boolean => {
  const go = (t: any, d: number): boolean => {
    if (Array.isArray(t)) return t.some(x => go(x, d))
    if (!t || typeof t !== 'object') return false
    if (t.t === 'Var') return t.i === L - 1 - l + d
    if (t.t === 'Pi') return t.ps.some((p: any, i: number) => go(p.ty, d + i)) || go(t.r, d + t.ps.length)
    if (t.t === 'TupT') return t.fs.some((p: any, i: number) => go(p.ty, d + i))
    if (t.t === 'Lam') return go(t.b, d + t.ns.length)
    if (t.t === 'Match') return go(t.s, d) || t.arms.some((a: any) => go(a.b, d + a.n))
    if (t.t === 'Let') return go(t.v, d) || go(t.b, d + 1)
    return Object.keys(t).some(k => typeof t[k] === 'object' && go(t[k], d))
  }
  return go(t, 0)
}
/** Moves a term under n more binders. */
export function shift(t: Term, n: number): Term {
  if (!n) return t
  const go = (t: any, d: number): any => {
    if (Array.isArray(t)) return t.map(x => go(x, d))
    if (!t || typeof t !== 'object') return t
    if (t.t === 'Var') return t.i >= d ? { ...t, i: t.i + n } : t
    if (t.t === 'Pi') return { ...t, ps: t.ps.map((p: any, i: number) => ({ ...p, ty: go(p.ty, d + i), ...(p.def ? { def: go(p.def, d + i) } : {}) })), r: go(t.r, d + t.ps.length) }
    if (t.t === 'TupT') return { ...t, fs: t.fs.map((p: any, i: number) => ({ ...p, ty: go(p.ty, d + i) })) }
    if (t.t === 'Lam') return { ...t, b: go(t.b, d + t.ns.length) }
    if (t.t === 'Match') return { ...t, s: go(t.s, d), arms: t.arms.map((a: any) => ({ ...a, b: go(a.b, d + a.n) })) }
    if (t.t === 'Let') return { ...t, ...(t.ty ? { ty: go(t.ty, d) } : {}), v: go(t.v, d), b: go(t.b, d + 1) }
    const o: any = {}; for (const k of Object.keys(t)) o[k] = typeof t[k] === 'object' ? go(t[k], d) : t[k]
    return o
  }
  return go(t, 0)
}
