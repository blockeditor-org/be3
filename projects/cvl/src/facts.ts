// Every question the compiler asks, as a fact in the store. This file says how each one is answered.
import fs from 'node:fs'
import path from 'node:path'
import { apply, enter, env0, ev, ext, freeze, graph, inGraph, inMode, isolated, NotPlain, paramTy, quote, resultTy, RunProblem, settle, setWorld, short, tried, vVar, whnf, world, vList, vStr, type Call, type Term, type Value } from './core.ts'
import { bind, Elab, emptyCtx, Poison, Problem, type Ctx, type Facts } from './elab.ts'
import { prims, steps, typeNames } from './prims.ts'
import { jit, often } from './jit.ts'
import { draw, flaws, lay, type Layout, type Piece } from './link.ts'
import { drawBinary, flawsBinary, layBinary, type Section } from './binary.ts'
import { chunk, items, keyOf, reference, reflect, shape, type Item } from './reflect.ts'
import { hash, Loop, Store } from './store.ts'
import { parse, rebase, SyntaxProblem, type Node, type Span } from './syntax.ts'

export type Report = { g: string; id: number; message: string; notes: string[]; line?: number; col?: number }
const UNIT_T: Term = { t: 'TupT', fs: [] }

export class Compiler {
  store: Store; root: string; lib: string
  /** How many times a definition is interpreted before it is turned into JavaScript. */
  often = often
  values = new Map<string, { v: Value; deps: number[] }>()
  sigsOfPrims = new Map<string, any>()
  facts: Facts

  constructor(store: Store, root: string, lib: string) {
    this.store = store; this.root = root; this.lib = lib
    const s = store
    this.facts = {
      canon: (mod, name) => this.canon(mod, name), exists: (mod, name) => !!s.get('look', mod + '#' + name), broken: m => s.get('broken', m),
      suggest: name => { if (s.get('look', 'std#' + name)) return 'std'; for (const f of fs.readdirSync(path.join(lib, 'std')).sort()) { const m = 'std/' + f.replace(/\.cvl$/, ''); if (s.get('look', m + '#' + name)?.k === 'def') return m } return null },
      shape: g => s.get('shape', g), data: g => this.want('data', g), sig: g => this.sig(g), title: g => this.want('code', g).title,
      text: (mod, file) => s.get('text', path.resolve(path.dirname(this.file(mod)), file)),
    }
    const kinds: Record<string, (k: string) => any> = {
      file: p => { const st = fs.statSync(p, { throwIfNoEntry: false }); return st?.isFile() ? { size: st.size, mtime: st.mtimeMs, hash: hash(fs.readFileSync(p, 'utf8')) } : null },
      text: p => s.get('file', p) && fs.readFileSync(p, 'utf8'),
      parse: m => this.parse(m),
      broken: m => { const p = s.get('parse', m); return !!p.missing || p.errs.length > 0 },
      item: k => { const [m, n] = split(k); return s.get('parse', m)?.items?.[n] ?? null },
      look: k => { const it = s.get('item', k); return it && it.look },
      canon: k => this.canonical(k),
      code: g => this.code(g),
      shape: g => this.shape(g),
      sig: g => this.guard(g, () => this.sigOf(g)),
      body: g => this.guard(g, () => this.bodyOf(g)),
      data: g => this.guard(g, () => this.dataOf(g)),
      direct: g => this.direct(g),
      needs: g => this.needs(g),
      check: g => this.checkDef(g),
      faults: m => this.faults(m),
      folder: k => this.folder(k),
      unit: k => this.unit(k),
      call: h => this.call(h),
      image: h => this.image(h),
    }
    Object.assign(store.kinds, kinds)
    this.use()
  }
  /** Makes evaluation look things up in this compiler. */
  use() {
    const s = this.store
    setWorld({
      often: () => this.often, jit: f => jit({ t: 'Lam', ns: f.ns, b: f.b }),
      value: g => {
        let x = this.values.get(g)
        if (x) s.reread(x.deps)
        else {
          const [v, deps] = s.track(() => { const v = inGraph({}, () => inMode(true, () => tried({ g, as: null, cx: null }, () => ev(this.want('body', g).tm, env0)))); if (v.v === 'Lam') { v.top = true; v.g = g } return v })
          this.values.set(g, x = { v, deps })
        }
        if (graph.pure && x.v.v === 'Ref') throw new RunProblem(`this uses \`${short(g)}\`, a reference that everything shares, so it can't be worked out apart from the rest`)
        return x.v
      },
      unfold: g => {
        if (s.isRunning('body', g)) { try { s.get('body', g) } catch {} return null }
        try { if (this.sig(g).sort === 0 || 'program' in s.get('needs', g).need) return null; return this.want('body', g).tm } catch (e) { if (e instanceof Loop || e instanceof Poison) return null; throw e }
      },
      prim: p => prims[p] ?? null,
      defer: c => this.defer(c),
      force: l => l.k.startsWith('image ') ? vStr(this.text([{ t: l.k }])) : ev(this.answer(l.k).v, env0),
      compile: (op, parts) => this.compile(op, parts),
      shape: v => shape(this, v.ty ?? null),
      definitionOf: v => { v = settle(v); return v.value ? v.value : v.part ? reflect(this, v.part.T.id, v.target, v.part) : v.used ? settle(reflect(this, v.used, v.target)).as.at(-1) : null },
      referenceTo: f => { f = settle(f); if (f.v !== 'Lam' || !f.top) throw new RunProblem('only a function at the top of a file can be referred to'); return reference(this.facts, f.g) },
      uses: (ref, name) => { const [g] = keyOf(settle(ref.as[2]).s); return g !== '=' && this.needed(g, ref.op ?? '').some(k => name === 'context' ? isKey(k) : k.startsWith('word ') && k.endsWith('.' + name)) },
    })
  }

  // ---- files and names
  file(mod: string) { return mod === 'std' || mod.startsWith('std/') ? path.join(this.lib, mod + '.cvl') : path.join(this.root, mod + '.cvl') }
  want(kind: string, g: string): any { const v = this.store.get(kind, g); if (v === null || v?.err) throw new Poison(kind + ' ' + g); return v }
  parse(mod: string): any {
    const p = this.file(mod), f = this.store.get('file', p)
    if (!f) return { missing: true, items: {}, order: [], files: [], errs: [] }
    let r: ReturnType<typeof parse>
    try { r = parse(fs.readFileSync(p, 'utf8')) } catch (e) { if (e instanceof SyntaxProblem) return { items: {}, order: [], files: [], errs: [{ g: mod + '#', id: 0, message: e.message, notes: [], line: e.line, col: e.col }] }; throw e }
    const items: Record<string, any> = Object.create(null), order: string[] = [], files: { from: string; id: number }[] = [], errs: Report[] = []
    const add = (n: string, look: any, code: Node | null, id: number) => {
      if (items[n]) { errs.push({ g: mod + '#', id: 0, message: `\`${n}\` is defined twice`, notes: [], ...at(r.spans, id) }); return }
      items[n] = { look, code: code && rebase(code, code.id) }; if (code) order.push(n)
    }
    const target = (v: Node) => { const q = v.args?.items[0]; return v.k === 'call' && v.a.k === 'name' && v.a.v === '#import' && q?.k === 'str' ? q.parts[0] as string : null }
    // `(x) := file` takes `x` by its name, as from the `#import` that `file` is.
    const named = new Map<string, string>(); for (const d of r.items) if (d.k === 'def' && d.n.k === 'name' && d.v) { const t = target(d.v); if (t) named.set(d.n.v, t) }
    r.items.forEach((d, i) => {
      if (d.k !== 'def') { errs.push({ g: mod + '#', id: 0, message: 'only definitions can be here', notes: [], ...at(r.spans, d.id) }); return }
      const im = d.v && (target(d.v) ?? (d.n.k === 'list' && d.v.k === 'name' ? named.get(d.v.v) : null))
      if (im) {
        const m = im.startsWith('.') ? path.posix.normalize(path.posix.join(path.posix.dirname(mod), im)) : im
        files.push({ from: m, id: d.v!.id })
        if (d.n.k === 'name') add(d.n.v, { k: 'module', module: m }, null, d.id)
        else for (const x of d.n.items) if (x.k === 'name') add(x.v, { k: 'import', from: m, name: x.v, id: x.id }, null, x.id)
      } else if (d.n.k === 'name') add(d.n.v, { k: 'def' }, d, d.id)
      else { const h = '$' + i; add(h, { k: 'def' }, { ...d, n: { k: 'name', id: d.n.id, v: h } }, d.id); d.n.items.forEach((x: Node, k: number) => { if (x.k === 'name' && x.v !== '_') add(x.v, { k: 'def' }, { k: 'def', id: x.id, n: x, title: null, ty: null, v: { k: 'part', id: x.id, of: h, i: k, n: d.n.items.length } }, x.id) }) }
    })
    return { items, order, files, errs }
  }
  canon(mod: string, name: string): any { if (name[0] === '#') return name; const r = this.store.get('canon', mod + '#' + name); if (r?.loop) return null; return r }
  /** Follows imports and plain renames to the place where something is really defined. */
  canonical(k: string): any {
    const l = this.store.get('look', k), [mod] = split(k)
    if (!l) return null
    if (l.k === 'module') return { module: l.module }
    try {
      if (l.k === 'import') return this.canon(l.from, l.name)
      const c = this.store.get('item', k).code
      if (c.v?.k === 'name' && !c.ty && c.v.v !== '_') return this.canon(mod, c.v.v)
    } catch (e) { if (e instanceof Loop) return { loop: true }; throw e }
    return k
  }

  /** Whether following a name leads back to it, so that it stands for nothing. */
  leadsBack(mod: string, name: string): boolean {
    const first = mod + '#' + name
    for (const seen = new Set<string>();;) {
      const k = mod + '#' + name; if (seen.has(k)) return k === first
      seen.add(k); const l = this.store.get('look', k); if (!l) return false
      if (l.k === 'import') { mod = l.from; name = l.name; continue }
      const v = l.k === 'def' && this.store.get('item', k).code.v; if (v?.k !== 'name') return false
      name = v.v
    }
  }

  // ---- one definition
  /** The code of a definition. A part of a type, such as Point.add, counts as a definition of its own. */
  code(g: string): any {
    const [m, n] = split(g), dot = n.indexOf('.')
    if (dot < 0) { const it = this.store.get('item', g); return it?.code ? { ty: it.code.ty, v: it.code.v, title: it.code.title, outer: null } : null }
    const it = this.store.get('item', m + '#' + n.slice(0, dot)); if (!it?.code) return null
    const s = shapeOf(it.code), x = s?.items.find((i: Node) => i.k === 'def' && i.n.v === n.slice(dot + 1)); if (!x) return null
    const y = rebase(x, x.id)
    return { ty: y.v ? y.ty : null, v: y.v ?? y.ty, title: y.title, outer: s!.params }
  }
  special(mod: string, v: Node | null): string | null { return v?.k === 'call' && v.a.k === 'name' ? (r => typeof r === 'string' && ['#enum', '#struct', '#type'].includes(r) ? r.slice(1) : null)(this.canon(mod, v.a.v)) : null }
  shape(g: string): any {
    if (g[0] === '#' || short(g).includes('.')) return null
    const c = this.store.get('item', g)?.code, [mod] = split(g), s = c && shapeOf(c), kind = s && this.special(mod, s.call)
    if (!kind) return null
    let base = s!.call, k = kind; const inner = kind === 'type' ? s!.items.find((i: Node) => i.k !== 'def') : null
    if (inner) { k = this.special(mod, inner) ?? 'opaque'; base = inner } else if (kind === 'type') k = 'opaque'
    return { kind: k, params: s!.params?.length ?? 0, cases: k === 'enum' ? (base.args?.items ?? []).map((i: Node) => i.k === 'def' ? i.n.v : i.v) : [], statics: kind === 'type' ? s!.items.filter((i: Node) => i.k === 'def' && i.n.v !== 'meaning').map((i: Node) => i.n.v) : [] }
  }
  guard(g: string, f: () => any, loop = [`\`${short(g)}\` depends on its own type`, 'write its type down to break the circle']): any {
    try { return isolated(() => inMode(false, f)) } catch (e) {
      if (e instanceof Problem) return { err: { g, id: e.id, message: e.message, notes: e.notes } }
      if (e instanceof Poison) return { err: { poison: true } }
      if (e instanceof Loop) return { err: { g, id: 0, message: loop[0], notes: loop.slice(1) } }
      if (e instanceof RunProblem) return e.errs ? { err: e.errs[0], errs: e.errs } : { err: { g: e.at?.g ?? g, id: e.at?.id ?? 0, message: e.message, notes: e.notes } }
      if (tooDeep(e)) { if (!deep) throw e; return { err: { g, id: 0, message: 'working this out goes too deep', notes: [] } } }
      throw e
    }
  }
  elab(g: string) { return new Elab(this.facts, split(g)[0], g) }
  outer(el: Elab, outer: Node[] | null): { c: Ctx; ps: any[] } {
    if (!outer) return { c: emptyCtx, ps: [] }
    const h = el.params(emptyCtx, outer, false); return { c: h.c, ps: h.ps.map(p => ({ ...p, imp: true })) }
  }
  sig(g: string): any {
    if (g[0] !== '#') return this.want('sig', g)
    let s = this.sigsOfPrims.get(g)
    if (!s) {
      const ast = parse(`x: ${prims[g].ty}`).items[0].ty, el = new Elab(this.facts, 'std', g)
      s = isolated(() => inMode(false, () => { const t = el.type(emptyCtx, ast); return { ty: el.done(t.tm), sort: 1 } }))
      this.sigsOfPrims.set(g, s)
    }
    return s
  }
  sigOf(g: string): any {
    const c = this.want('code', g), el = this.elab(g), s = this.store.get('shape', g), o = this.outer(el, c.outer)
    let t: { tm: Term; sort: number } | null
    if (s) {
      const x = shapeOf({ ...c, k: 'def' })!, h = el.params(emptyCtx, x.params ?? [], false), r = x.ret ?? c.ty, k = r ? el.type(h.c, r) : { tm: { t: 'Sort', n: 1 }, sort: 2 }
      if (k.tm.t !== 'Sort') el.fail('a new type has to be a Type or a Prop', r!)
      t = x.params ? { tm: { t: 'Pi', ps: h.ps, r: k.tm }, sort: 2 } : k
    } else t = c.ty ? el.type(o.c, c.ty) : c.v?.k === 'fn' ? el.header(o.c, c.v) : null
    if (!t) { const b = this.want('body', g); return { ty: b.ty, sort: 1 } }
    const wrap = (x: Term) => o.ps.length ? { t: 'Pi', ps: o.ps, r: x } : x
    return { ty: el.done(wrap(t.tm)), sort: t.sort }
  }
  bodyOf(g: string): any {
    const c = this.want('code', g), el = this.elab(g), s = this.store.get('shape', g)
    if (s) return { tm: s.params ? { t: 'DataF', id: g } : { t: 'Data', id: g, as: [] } }
    if (!c.v) el.fail(`\`${short(g)}\` has a type but no value`, 0)
    const o = this.outer(el, c.outer); el.root = c.v
    const wrap = (x: Term) => o.ps.length ? { t: 'Lam', ns: o.ps.map(p => ({ n: p.n })), b: x } : x, wrapT = (x: Term) => o.ps.length ? { t: 'Pi', ps: o.ps, r: x } : x
    if (c.v.k === 'part') {
      const h = this.elabGlob(split(g)[0] + '#' + c.v.of), T = whnf(h.ty), p = el.part(emptyCtx, h.tm, T, c.v.i, c.v, c.v.n)
      return { tm: p.tm, ty: quote(0, p.ty) }
    }
    if (c.ty || c.v.k === 'fn' && el.header(o.c, c.v)) {
      let T = ev(this.sig(g).ty, env0); if (o.ps.length) T = resultTy(T, o.c.env.vs)
      return { tm: el.done(wrap(el.check(o.c, c.v, T))) }
    }
    const x = el.infer(o.c, c.v), tm = el.done(wrap(x.tm)); return { tm, ty: el.done(wrapT(quote(o.c.L, x.ty))) }
  }
  elabGlob(g: string) { return { tm: { t: 'Glob', g }, ty: ev(this.sig(g).ty, env0) } }
  dataOf(g: string): any {
    const c = this.want('code', g), el = this.elab(g), sh = this.want('shape', g), s = shapeOf({ ...c, k: 'def' })!, h = el.params(emptyCtx, s.params ?? [], false)
    let r = this.sig(g).ty; if (r.t === 'Pi') r = r.r
    const base = s.items.find((i: Node) => i.k !== 'def'), items: Node[] = sh!.kind === 'opaque' ? [] : (this.special(split(g)[0], s.call) === 'type' ? base : s.call)!.args?.items ?? []
    const out: any = { kind: sh.kind, params: h.ps, sort: r.n, cases: [], fields: [], meaning: null, positive: true, single: false }
    const L = h.c.L, self = quote(L, { v: 'Data', id: g, as: h.c.env.vs })
    const tooBig = (n: number, at: Node) => { if (r.n > 0 && n > r.n) el.fail(`this holds something too large for a type in ${r.n === 1 ? 'Type' : `Type(${r.n - 1})`}`, at) }
    if (sh.kind === 'struct') {
      let d = h.c; const seen = new Set()
      for (const i of items) {
        if (i.k !== 'def' || !i.ty) el.fail('a part of a struct is written name: Type', i)
        if (seen.has(i.n.v)) el.fail(`\`${i.n.v}\` is here twice`, i); seen.add(i.n.v)
        const t = el.type(d, i.ty), ty = ev(t.tm, d.env); tooBig(t.sort, i)
        out.fields.push({ n: i.n.v, title: i.title, ty: el.done(t.tm, d.L), ...(i.v ? { def: el.done(el.check(d, i.v, ty), d.L) } : {}) }); d = bind(d, i.n.v, ty)
      }
      out.positive = out.fields.every((f: any, i: number) => this.positive(g, f.ty))
      out.single = out.fields.length === 0
    } else if (sh.kind === 'enum') {
      const seen = new Set()
      let small = true
      for (const i of items) {
        const n = i.k === 'def' ? i.n.v : i.k === 'dot' ? i.v : el.fail('a case is written .name, or name: (values) Type', i)
        if (seen.has(n)) el.fail(`.${n} is here twice`, i); seen.add(n)
        const t = i.k === 'def' ? el.type(h.c, i.ty ?? el.fail('give this case a type', i)) : { tm: self, sort: r.n }, tm = el.done(t.tm, L)
        const res = whnf(ev(tm, h.c.env)), R = res.v === 'Pi' ? whnf(resultTy(res, res.ps.map((_: any, k: number) => vVar(L + k)))) : res
        if (R.v !== 'Data' || R.id !== g) el.fail(`this case has to give a ${short(g)}`, i, i.k === 'def' && tm.t !== 'Pi' ? [`to hold a value, write ${n}: (${el.show(h.c, res)}) ${short(g)}`] : [])
        if (tm.t === 'Pi') { let d = h.c; tm.ps.forEach((p: any, k: number) => { const so = el.sortOf(d, ev(p.ty, d.env)); tooBig(so, i); if (so !== 0) small = false; d = bind(d, p.n, ev(p.ty, d.env)) }) }
        const used = h.ps.map((_, k) => uses(tm, L - 1 - k))
        out.cases.push({ n, title: i.k === 'def' ? i.title : null, ty: tm, used })
        if (tm.t === 'Pi' && !tm.ps.every((p: any) => this.positive(g, p.ty))) out.positive = false
      }
      out.single = out.cases.length === 0 || out.cases.length === 1 && small
    } else {
      const m = s.items.find((i: Node) => i.k === 'def' && i.n.v === 'meaning')
      if (m) out.meaning = el.done(el.type(h.c, m.ty ?? m.v).tm, L)
    }
    return out
  }
  /** Can values of g only contain smaller values of g here? Otherwise a proof about g could go round in a circle. */
  positive(g: string, t: Term): boolean {
    if (!hasData(t, g)) return true
    if (t.t === 'Data') return t.id === g && !t.as.some((a: Term) => hasData(a, g))
    if (t.t === 'Pi') return !t.ps.some((p: any) => hasData(p.ty, g)) && this.positive(g, t.r)
    if (t.t === 'App' && t.f.t === 'Prim' && t.f.p === '#List') return this.positive(g, t.as[0])
    if (t.t === 'TupT') return t.fs.every((f: any) => this.positive(g, f.ty))
    return false
  }

  // ---- what a definition needs
  direct(g: string): any {
    const b = this.store.get('body', g), keys: Record<string, string> = {}, calls: Record<string, string[]> = {}
    if (!b || b.err) return { keys, calls }
    const data = (id: string) => { const d = this.store.get('data', id); if (d && !d.err && !d.positive) keys.program ??= `${short(id)} can contain itself in a way that proofs can't follow` }
    const used: (Set<number> | null)[] = []; let through: string | null = null     // the instructions whose meaning this is in
    const key = (k: string, why: string) => { keys[through === null || k === 'program' ? k : under(through, k)] ??= why }
    let L = 0, tm = b.tm; const info: ({ p: number; less: boolean } | null)[] = []
    while (tm.t === 'Lam') { for (const _ of tm.ns) info.push({ p: L++, less: false }); tm = tm.b }
    const walk = (t: any, inf: typeof info, given: string[]): void => {
      if (Array.isArray(t)) { t.forEach(x => walk(x, inf, given)); return }
      if (!t || typeof t !== 'object') return
      const v = (t: any) => t.t === 'Var' ? inf[inf.length - 1 - t.i] : null
      switch (t.t) {
        case 'ReadKey': if (!given.includes(t.g)) key(t.g, `it reads ${short(t.g)}.*`); return
        case 'With': walk(t.v, inf, given); walk(t.b, inf, [...given, t.g]); return
        case 'Emit': {
          const says = 'it leaves an instruction for a target'
          key(`word ${t.d}.${t.op.t === 'Con' ? t.op.c : ''}`, says); if (!t.m) { key('target', says); key('program', says) }
          walk(t.op, inf, given); walk(t.xs, inf, given); const was = through; through ??= t.d; walk(t.m, inf, given); through = was; return
        }
        case 'Prim': if (prims[t.p]?.eff) key('program', `it uses ${t.p}`); if (t.p === '#print') key('print', 'it prints'); return
        case 'Con': case 'Data': case 'ConF': case 'DataF': data(t.d ?? t.id); break
        case 'Glob': if (t.g === g) used.push(null); else { const h = through === null ? t.g : under(through, t.g), o = calls[h]; calls[h] = o ? o.filter(k => given.includes(k)) : given } return
        case 'App': {
          const as: any[] = []; let f = t; while (f.t === 'App') { as.unshift(...f.as); f = f.f }
          if (f.t === 'Glob' && f.g === g) {
            used.push(new Set(as.flatMap((a, i) => { while (a.t === 'App') a = a.f; const x = v(a); return x?.less && x.p === i ? [i] : [] })))
            as.forEach(a => walk(a, inf, given)); return
          }
          break
        }
        case 'Lam': walk(t.b, [...inf, ...t.ns.map(() => null)], given); return
        case 'Let': walk(t.v, inf, given); walk(t.b, [...inf, v(t.v)], given); return
        case 'Pi': case 'TupT': return
        case 'Match': {
          const s = v(t.s); walk(t.s, inf, given)
          for (const a of t.arms) walk(a.b, [...inf, ...Array.from({ length: a.n }, (_, i) => s && (i ? { p: s.p, less: true } : s))], given)
          return
        }
      }
      for (const k of Object.keys(t)) if (typeof t[k] === 'object') walk(t[k], inf, given)
    }
    walk(tm, info, [])
    const sig = this.store.get('sig', g)?.ty; if (sig && sig.t !== 'Pi' && this.holds(sig, new Set())) keys.outside ??= 'it is a reference that everything shares'
    if (used.length && !(used.every(x => x) && [...used[0]!].some(i => used.every(x => x!.has(i))))) keys.program ??= 'it calls itself, and not always on a smaller part'
    return { keys, calls }
  }
  /** Can a value of this type have a reference in it? */
  holds(t: Term, seen: Set<string>): boolean {
    return nodes(t).some(x => x.t === 'Prim' && x.p === '#Mut' || x.t === 'Data' && !seen.has(x.id) && this.held(x.id, seen))
  }
  private held(id: string, seen: Set<string>): boolean { seen.add(id); const d = this.store.get('data', id); return !!d && !d.err && [...d.fields, ...d.cases].some((f: any) => this.holds(f.ty, seen)) }
  /** Everything a definition needs from its context. Built from what the definitions it uses need. */
  needs(g: string): any {
    const { keys, calls } = this.store.get('direct', g), all = new Set(Object.keys(keys))
    try {
      for (const [c, given] of Object.entries(calls)) { const [by, h] = through(c); for (const k of Object.keys(this.store.get('needs', h).need)) if (!(given as string[]).includes(through(k)[1])) all.add(under(by, k)) }
    } catch (e) {
      if (!(e instanceof Loop)) throw e                                            // definitions that use each other: follow all of them
      all.clear(); this.follow(g, k => { all.add(k) })
    }
    return { need: Object.fromEntries([...all].sort().map(k => [k, true])) }
  }
  /** Goes through everything a definition uses. `found` gets each need with the way there. */
  follow(g: string, found: (key: string, path: string[]) => void) {
    const seen = new Set<string>(), todo: { h: string; by: string; given: string[]; path: string[] }[] = [{ h: g, by: '', given: [], path: [] }]
    for (const { h, by, given, path } of todo) {
      const k = by + '>' + h + '|' + given.join(); if (seen.has(k)) continue; seen.add(k)
      const d = this.store.get('direct', h)
      for (const [x, why] of Object.entries(d.keys)) if (!given.includes(through(x)[1])) found(under(by, x), [...path, why as string])
      for (const [c, gs] of Object.entries(d.calls)) {
        const [more, f] = through(c), p = [...path, `it uses ${short(f)}`]
        if (this.circle(f, h)) found('program', [...p, 'which goes round in a circle'])
        todo.push({ h: f, by: through(under(by, under(more, '')))[0], given: [...new Set([...given, ...gs as string[]])].sort(), path: p })
      }
    }
  }
  /** Can `from` get to `to` by using things? */
  circle(from: string, to: string): boolean {
    const seen = new Set<string>(), todo = [from]
    for (const h of todo) { if (h === to) return true; if (!seen.has(h)) { seen.add(h); todo.push(...Object.keys(this.store.get('direct', h).calls).map(c => through(c)[1])) } }
    return false
  }
  why(g: string, key: string): string[] { let way: string[] | null = null; this.follow(g, (k, path) => { if (through(k)[1] === key) way ??= path }); return way ?? [] }
  /** What a definition needs when the target knows the instructions of this type, and so nothing about what they mean. */
  needed(g: string, op: string): string[] { return [...new Set(Object.keys(this.store.get('needs', g).need).map(through).filter(([by]) => !op || !by.split('+').includes(op)).map(([, k]) => k))] }
  checkDef(g: string): Report[] {
    const to = this.canon(...split(g))
    if (to !== null && to !== g && !short(g).includes('.')) return []             // only another name for something
    const errs: Report[] = [], add = (x: any) => { if (x?.err && !x.err.poison && !errs.some(e => e.message === x.err.message && e.id === x.err.id)) errs.push(x.err) }
    const sig = this.store.get('sig', g), s = this.store.get('shape', g); add(sig); add(this.store.get('body', g)); if (s) add(this.store.get('data', g))
    if (errs.length || sig?.err) return errs
    if (s) return errs
    const n = this.store.get('needs', g).need, c = this.want('code', g)
    if (sig.sort === 0 && n.program) errs.push({ g, id: 0, message: `this is a proof, so it can't be a program that might not finish`, notes: this.why(g, 'program') })
    const ret = c.v?.k === 'fn' && c.v.body.k === 'op' && c.v.body.op === '::' ? c.v.body.a : null
    if (ret) {
      const [mod] = split(g), el = this.elab(g), p = el.promised(emptyCtx, ret)
      if (p.keys) { const ok = p.keys.map(k => this.canon(mod, k.v)); for (const k of new Set(Object.keys(n).map(k => through(k)[1]))) if (isKey(k) && !ok.includes(k)) errs.push({ g, id: ret.id, message: `this promises not to need \`${short(k)}\`, but it does`, notes: this.why(g, k) }) }
    }
    return errs
  }

  // ---- targets
  /** A build for release lays every compiled text out cleanly. It has to have a store of its own. */
  clean = false
  /** Takes the layouts of another build, so that everything that follows from them can be compared. */
  adopted: Compiler | null = null
  flaws: string[] = []
  private graph(g: string, c: Parameters<typeof inGraph>[0], f: () => any) { return this.guard(g, () => this.run(() => inGraph(c, f)), ['this text contains itself']) }
  /** The answer of a fact that stands for an unfinished value. */
  answer(k: string): any {
    const i = k.indexOf(' '), a = this.store.get(k.slice(0, i), k.slice(i + 1))
    if (a.err?.poison) throw new Poison(k)
    if (a.err) { const e = new RunProblem(a.err.message); e.errs = a.errs ?? [a.err]; throw e }
    return a
  }
  /**
   * Makes a call an unfinished value: a fact that is worked out only when something looks at it. null if it can't be one,
   * because it prints, or is given or returns something it would share with its caller.
   */
  defer(c: Call): Value | null {
    if (c.term === undefined) {
      c.term = null
      const sig = this.sig(c.g).ty; let r = sig; if (c.as && r.t === 'Pi') r = r.r
      try {
        const t = c.as ? { t: 'Call', g: c.g, as: c.as.map(freeze), cx: c.cx?.size ? [...c.cx].map(([g, v]) => [g, freeze(v)]) : null } : { t: 'Glob', g: c.g }
        if (!hasPrim(r, '#Mut') && !hasPrim(t, '#Mut') && !hasPrim(t, '#print') && !globs(t).some(g => Object.keys(this.store.get('needs', g).need).some(k => through(k)[1] === 'print'))) c.term = { v: 'Later', k: 'call ' + this.store.put(t), text: r.t === 'Prim' && r.p === '#Text' }
      } catch (e) { if (!(e instanceof NotPlain)) throw e }
    }
    return c.term
  }
  call(h: string): any {
    const t = this.store.term(h)
    return this.graph(t.g, { pure: true, args: new Set(laters(t)) }, () => {
      const v = t.t === 'Glob' ? ev(this.want('body', t.g).tm, env0) : enter(world.value(t.g), t.as.map((a: Term) => ev(a, env0)), t.cx && new Map(t.cx.map(([g, x]: any) => [g, ev(x, env0)])))
      try { return { v: freeze(v) } } catch (e) { if (e instanceof NotPlain) throw new RunProblem(`\`${short(t.g)}\` looks inside text that isn't finished yet, so it can't give back a reference`); throw e }
    })
  }
  /** Runs `build` with some arguments. The key is module|arguments. Text that isn't finished stays so. */
  folder(k: string): any {
    const i = k.indexOf('|'), g = k.slice(0, i) + '#build'
    return this.graph(g, {}, () => {
      const T = this.sig(g).ty
      if (T.t !== 'Pi' || T.ps.length !== 1 || T.r.id !== 'std/target#Folder' || T.ps[0].ty.f?.p !== '#List' || T.ps[0].ty.as[0].p !== '#Text') throw new RunProblem('`build` has to be `(arguments: List(Text)) Folder`')
      const folder = settle(enter(world.value(g), [vList(JSON.parse(k.slice(i + 1)).map(vStr))]))
      return { files: settle(folder.as[0]).xs.map(settle).map((f: Value) => ({ path: settle(f.as[0]).s, text: items(freeze(f.as[1])) })) }
    })
  }
  /** What #compile gives: text that is known by what goes into it. */
  compile(op: string, [main, unit, padding, order, layout, primitives, first, last, sections]: Value[]): Value {
    if (main.v !== 'Lam' || !main.top) throw new RunProblem('a compiler has to start from a function that is defined at the top of a file')
    return { v: 'Later', text: true, k: 'image ' + this.store.put({
      op: this.store.put({ op, knows: primitives.xs.map((x: Value) => settle(x).s) }), unit: unit.top ? unit.g : this.store.put(freeze(unit)), main: main.g, padding: padding.s, fixed: order.c === 'fixed', clean: layout.c === 'clean',
      first: chunk(first), last: chunk(apply(last, [{ ...reference(this.facts, main.g), op }])),
      ...(settle(sections).xs.length ? { sections: settle(sections).xs.map((s: Value) => { const [before, after, empty, byte, padded] = settle(s).as; return { before: chunk(before), after: chunk(after), empty: chunk(empty), byte: Number(settle(byte).n), padded: settle(padded).c === 'true' } }) } : {}),
    }) }
  }
  /** Compiles one definition. The key is the compiler's unit function|its instructions|definition. */
  unit(k: string): any {
    const [by, op, g] = k.split('|')
    return this.graph(keyOf(g)[0], {}, () => {
      const target = this.store.term(op), tree = reflect(this, g, target)!
      return { chunk: chunk(enter(by.includes('#') ? world.value(by) : ev(this.store.term(by), env0), [tree])), ...(!g.startsWith('=') && this.needed(keyOf(g)[0], target.op).some(isKey) ? { reads: reads(tree) } : {}) }
    })
  }
  /** Everything a compiled text is made of, one piece for each definition. */
  private pieces(d: any): Piece[] {
    const refs = (c: Item[]) => c.flatMap(x => typeof x !== 'string' && 'r' in x && x.r !== undefined ? [x.r] : []), roots = [...new Set([d.main, ...refs(d.first), ...refs(d.last), ...(d.sections ?? []).flatMap((s: Section) => refs([...s.before, ...s.after]))])], seen = new Set<string>(), lost = new Map<string, Reads>(), todo = [...roots], out: Piece[] = [], errs: Report[] = []
    for (const g of todo) {
      if (seen.has(g)) continue; seen.add(g)
      const u = this.store.get('unit', [d.unit, d.op, g].join('|'))
      if (!u.err) { out.push({ key: g, chunk: u.chunk }); todo.push(...refs(u.chunk)); if (u.reads) lost.set(g, u.reads) } else if (u.err.poison) throw new Poison(g); else errs.push(...u.errs ?? [u.err])
    }
    // Nothing is around the first function to provide what it needs.
    const met = new Set<string>(), from: { g: string; given: string[]; path: string[] }[] = errs.length ? [] : roots.map(g => ({ g, given: [], path: [] }))
    for (const { g, given, path } of from) {
      const all = (by: string[]) => [...new Set([...given, ...by])].sort(), id = g + '|' + given; if (met.has(id)) continue; met.add(id)
      for (const [key, by] of lost.get(g)?.context ?? []) if (!all(by).includes(key)) errs.push({ g: d.main, id: 0, message: `a program starts with this, so nothing provides \`${short(key)}\``, notes: [...path, `it reads ${short(key)}.*`] })
      for (const [f, by] of lost.get(g)?.uses ?? []) if (lost.has(f)) from.push({ g: f, given: all(by), path: [...path, `it uses ${short(keyOf(f)[0])}`] })
    }
    if (errs.length) { const e = new RunProblem(errs[0].message); e.errs = errs; throw e }
    return [{ key: '^first', chunk: d.first }, ...out, { key: '^last', chunk: d.last }].filter(p => p.chunk.length)
  }
  /**
   * The layout of a compiled text. It starts from the last one of the same definition by the same compiler, so a change moves
   * little. That makes it the one answer that depends on what was built before, unless the text was asked for clean.
   */
  image(h: string): any {
    const d = this.store.term(h)
    return this.graph(d.main, {}, () => {
      const f = this.linker(d, this.pieces(d)), clean = d.clean || this.clean; if (clean) return f.lay(null, true)
      const line = 'layout ' + hash([d.unit, d.op, d.main].join('|')), old = this.store.old('image ' + h)
      if (this.adopted) { const a = this.store.quiet(() => { this.adopted!.use(); try { return this.adopted!.store.get('image', h) } finally { this.use() } }); if (!a.err) { this.flaws.push(...f.flaws(a).map(f => `image ${h}: ${f}`)); return a } }
      const l = f.lay(old && !old.err ? old : this.store.meta(line), false); this.store.set(line, l); return l
    })
  }
  /** How a compiled text is laid out: as text, or as a binary file if it has sections. */
  private linker(d: any, pieces: Piece[]): { lay: (old: any, clean: boolean) => any; draw: (l: any) => string; flaws: (l: any) => string[] } {
    const text = (t: string) => this.text([{ t }]), S: Section[] = d.sections
    return S ? { lay: (old, clean) => layBinary(old, pieces, S, clean, text), draw: l => drawBinary(l, pieces, S, text).toString('latin1'), flaws: l => flawsBinary(l, pieces, S, text) }
      : { lay: (old, clean) => lay(old, pieces, clean ? '' : d.padding, d.fixed, text), draw: l => draw(l, pieces, text), flaws: l => flaws(l, pieces, text) }
  }
  private drawn = new Map<string, string>()
  /** Works out every call in some text. What is left is plain text and compiled texts, each with a hash of how it is laid out. */
  parts(xs: Item[]): (string | { image: string; hash: string })[] {
    return xs.flatMap((x: any) => typeof x === 'string' ? [x] : x.t.startsWith('call ') ? this.parts(items(this.answer(x.t).v)) : [{ image: x.t.slice(6), hash: (this.answer(x.t), this.store.hash('image', x.t.slice(6))) }])
  }
  /** The bytes of a file. A binary one has a character for each byte while it is text, and can only be a file as it is. */
  bytes(xs: Item[]): Buffer {
    const ps = this.parts(xs).filter(p => p !== ''), binary = (p: any) => typeof p !== 'string' && !!this.store.quiet(() => this.store.term(p.image)).sections
    if (ps.length === 1 && binary(ps[0])) return Buffer.from(this.text(xs), 'latin1')
    if (ps.some(binary)) throw new RunProblem('a binary file can only be put into text by its `base64`')
    return Buffer.from(this.text(xs))
  }
  text(xs: Item[]): string {
    return this.parts(xs).map(p => {
      if (typeof p === 'string') return p
      const k = p.image + p.hash; let s = this.drawn.get(k)
      // The layout has a hash of every piece, so reading it counts as reading them.
      if (s === undefined) this.drawn.set(k, s = this.store.quiet(() => { const d = this.store.term(p.image); return this.linker(d, this.pieces(d)).draw(this.store.get('image', p.image)) }))
      return s
    }).join('')
  }

  // ---- mistakes
  /** Where a node of a definition is in its file. Positions are looked up only when something is shown. */
  place(g: string, id: number): { file: string; line: number; col: number; end: number; text: string } {
    const [m, n] = split(g), file = this.file(m), text = fs.existsSync(file) ? fs.readFileSync(file, 'utf8') : ''; let sp: Span = { line: 1, col: 1, end: 2 }
    try {
      const r = parse(text), [top, part] = n.split('.')
      let d: any = r.items.find((x, i) => x.k === 'def' && (x.n.v === top || '$' + i === top)); let base = d?.id
      if (!d) for (const x of r.items) if (x.k === 'def' && x.n.k === 'list') { const y = x.n.items.find((y: Node) => y.v === top); if (y) base = y.id }
      if (part && d) base = shapeOf(d)!.items.find((i: Node) => i.k === 'def' && i.n.v === part)!.id
      sp = r.spans[(base ?? 0) + id] ?? sp
    } catch {}
    return { file, ...sp, text: text.split('\n')[sp.line - 1] ?? '' }
  }
  describe(r: Report): string {
    const p = r.line ? { file: this.file(split(r.g)[0]), line: r.line, col: r.col!, end: r.col! + 1, text: fs.readFileSync(this.file(split(r.g)[0]), 'utf8').split('\n')[r.line - 1] ?? '' } : this.place(r.g, r.id)
    return `${path.relative(process.cwd(), p.file)}:${p.line}:${p.col}: ${r.message}\n    ${p.text}\n    ${' '.repeat(p.col - 1)}${'^'.repeat(Math.max(1, p.end - p.col))}${r.notes.map(n => '\n  - ' + n).join('')}`
  }
  /** What is wrong in one file, what depends on a mistake somewhere else, and the files it imports. */
  faults(m: string): { errs: Report[]; quiet: string[]; from: string[] } {
    const p = this.store.get('parse', m), errs: Report[] = [...p.errs], quiet: string[] = [], files = new Set<string>()
    for (const { from, id } of p.files) { if (!files.has(from) && !this.store.get('file', this.file(from))) errs.push({ g: m + '#', id, message: `there is no file for "${from}"`, notes: [] }); files.add(from) }
    for (const [n, it] of Object.entries(p.items) as any[]) {
      const l = it.look, v = it.code?.v, wrong = (g: string, id: number, message: string) => errs.push({ g, id, message, notes: [] })
      if (l.k !== 'import' && (v?.k !== 'name' || it.code.ty) || this.canon(m, n) !== null) continue
      if (l.k === 'import' && !this.store.get('broken', l.from) && !this.store.get('look', l.from + '#' + l.name)) wrong(m + '#', l.id, `"${l.from}" has no \`${n}\``)
      else if (this.leadsBack(m, n)) wrong(l.k === 'import' ? m + '#' : m + '#' + n, l.k === 'import' ? l.id : v.id, `\`${n}\` only stands for itself`)
    }
    for (const n of p.order) {
      const g = m + '#' + n; errs.push(...this.store.get('check', g)); if (this.store.get('body', g)?.err?.poison) quiet.push(g)
      for (const x of this.store.get('shape', g)?.statics ?? []) errs.push(...this.store.get('check', g + '.' + x))
    }
    return { errs, quiet, from: [...files] }
  }
  /** Checks a file and every file it imports. */
  problems(mod: string): Report[] {
    const seen = new Set([mod]), all: ReturnType<Compiler['faults']>[] = []
    for (const m of seen) { const f = this.store.get('faults', m); all.push(f); for (const x of f.from) seen.add(x) }
    const out = all.flatMap(f => f.errs)
    // Something depends on a mistake, so one has to be reported.
    return out.length ? out : all.flatMap(f => f.quiet).map(g => ({ g, id: 0, message: 'this depends on something with a mistake', notes: [] }))
  }
  run<T>(f: () => T): T { const old = steps.left; steps.left = 50_000_000; try { return inMode(true, f) } finally { steps.left = old } }
}

/** Whether this was started with a deep stack. With a shallow one, whatever is too deep is tried again with a deep one (src/main.mjs). */
export const deep = process.execArgv.some(a => a.startsWith('--stack-size'))
export const tooDeep = (e: unknown) => e instanceof RangeError && /stack/.test(e.message)
/** A need, or a definition that is used, which only comes from what instructions of some types mean is written `TYPE+TYPE>NEED`. */
const through = (k: string): [string, string] => { const i = k.indexOf('>'); return i < 0 ? ['', k] : [k.slice(0, i), k.slice(i + 1)] }
const under = (by: string, k: string): string => { const [b, n] = through(k), all = [...new Set([...b.split('+'), ...by.split('+')])].filter(x => x).sort().join('+'); return !all || n === 'program' ? n : `${all}>${n}` }
/** What a tree reads from its context and what it uses, each with what the tree itself provides there. */
type Reads = { context: [string, string[]][]; uses: [string, string[]][] }
const reads = (tree: Value): Reads => {
  const o: Reads = { context: [], uses: [] }, at = new Map<bigint, string[]>([[0n, []]]), name = (r: Value) => settle(r.as[2]).s, met = new Set<string>()
  const add = (to: [string, string[]][], r: Value, by: string[]) => { const id = (to === o.uses) + name(r) + '|' + by; if (!met.has(id)) { met.add(id); to.push([name(r), by]) } }
  const go = (v: Value, by: string[]): void => {
    if (v.v === 'List' || v.v === 'Tup') { for (const x of v.xs) go(x, by); return }
    if (v.v !== 'Con') return
    const k = v.d === 'std/target#Node' ? v.c : ''
    if (k === 'context') return add(o.context, v.as[0], by)
    if (k === 'use' || k === 'call') add(o.uses, v.as[0], by)
    if (k === 'within') return go(v.as[1], at.get(v.as[0].as[2].n) ?? [])
    if (k === 'provide') { go(v.as[1], by); const more = [...new Set([...by, name(v.as[0])])].sort(); at.set(v.as[2].as[2].n, more); return go(v.as[3], more) }
    for (const x of v.as) go(x, by)
  }
  go(tree, []); return o
}
/** Is this need a context, and not something of the language? */
export const isKey = (need: string) => need.includes('#') && !need.startsWith('word ')
export const split = (g: string): [string, string] => { const i = g.indexOf('#'); return [g.slice(0, i), g.slice(i + 1)] }
const at = (s: Span[], id: number) => ({ line: s[id].line, col: s[id].col })
/** Takes `(params) Type :: call(...)` or `call(...)` apart. Whether the call makes a type is decided by its name. */
function shapeOf(c: any): { params: Node[] | null; ret: Node | null; call: Node; items: Node[] } | null {
  let v = c.v, params: Node[] | null = null, ret: Node | null = null
  if (v?.k === 'fn' && v.body.k === 'op' && v.body.op === '::') { params = v.l.items; ret = v.body.a; v = v.body.b }
  return v?.k === 'call' ? { params, ret, call: v, items: v.args?.items ?? [] } : null
}
const nodes = (t: any): any[] => Array.isArray(t) ? t.flatMap(nodes) : t && typeof t === 'object' ? [t, ...Object.values(t).flatMap(nodes)] : []
const hasPrim = (t: Term, p: string) => nodes(t).some(x => x.t === 'Prim' && x.p === p)
const globs = (t: Term): string[] => [...new Set(nodes(t).filter(x => x.t === 'Glob' || x.t === 'Call').map(x => x.g))]
const laters = (t: Term): string[] => nodes(t).filter(x => x.t === 'Later').map(x => x.k)
const hasData = (t: any, g: string): boolean => Array.isArray(t) ? t.some(x => hasData(x, g)) : !!t && typeof t === 'object' && ((t.t === 'Data' || t.t === 'DataF') && t.id === g || Object.keys(t).some(k => typeof t[k] === 'object' && hasData(t[k], g)))
function uses(t: any, i: number): boolean {
  if (Array.isArray(t)) return t.some(x => uses(x, i))
  if (!t || typeof t !== 'object') return false
  if (t.t === 'Var') return t.i === i
  if (t.t === 'Pi') return t.ps.some((p: any, k: number) => uses(p.ty, i + k)) || uses(t.r, i + t.ps.length)
  if (t.t === 'TupT') return t.fs.some((p: any, k: number) => uses(p.ty, i + k))
  if (t.t === 'Lam') return uses(t.b, i + t.ns.length)
  if (t.t === 'Match') return uses(t.s, i) || t.arms.some((a: any) => uses(a.b, i + a.n))
  if (t.t === 'Let') return uses(t.v, i) || uses(t.b, i + 1)
  return Object.keys(t).some(k => typeof t[k] === 'object' && uses(t[k], i))
}
void apply; void ext; void paramTy; void typeNames
