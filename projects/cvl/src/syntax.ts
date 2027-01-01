// Lexer, parser and formatter. A newline, a comma and a semicolon all end an item.
export type Node = { k: string; id: number; [x: string]: any }
export type Span = { line: number; col: number; end: number }
type Tok = { k: 'nl' | 'str' | 'num' | 'name' | 'p' | 'end'; v: string; line: number; col: number; off: number; parts?: (string | Tok[])[] }

export class SyntaxProblem extends Error {
  line: number; col: number
  constructor(message: string, line: number, col: number) { super(message); this.line = line; this.col = col }
}

const LEVELS = [['=', '+=', '-=', '*=', '/='], ['::'], ['||'], ['&&'], ['|'], ['==', '!=', '<', '<=', '>', '>='], ['+', '-'], ['*', '/', '%']]
const SYMBOLS = ['.*', '::', '||', '&&', '==', '!=', '<=', '>=', '+=', '-=', '*=', '/=', ...'-+*/%<>=:.,;(){}!|']

function lex(s: string, start = 0, line = 1, lineStart = 0, inside = false): { toks: Tok[]; end: number; line: number; lineStart: number } {
  const toks: Tok[] = []
  const stack: { v: string; line: number; col: number; indent: number }[] = []
  let p = start, indent = 0
  const lineIndent = () => { let i = lineStart; while (s[i] === ' ') i++; return i - lineStart }
  const fail = (m: string, l = line, c = p - lineStart + 1): never => { throw new SyntaxProblem(m, l, c) }
  indent = lineIndent()
  while (p < s.length) {
    const c = s[p], col = p - lineStart + 1
    if (c === ' ' || c === '\t' || c === '\r') { p++; continue }
    if (c === '\n') { toks.push({ k: 'nl', v: '\n', line, col, off: p }); p++; line++; lineStart = p; indent = lineIndent(); continue }
    if (s.startsWith('//', p)) { while (p < s.length && s[p] !== '\n') p++; continue }
    if (c === '"') {
      const parts: (string | Tok[])[] = [], off = p, first = line; let cur = ''; p++
      for (;;) {
        if (p >= s.length || s[p] === '\n') fail('this text is never closed', first, col)
        if (s[p] === '"') { p++; break }
        if (s[p] === '\\') {
          const e = s[p + 1]
          if (e === '(') { parts.push(cur); cur = ''; const r = lex(s, p + 2, line, lineStart, true); parts.push(r.toks); p = r.end; line = r.line; lineStart = r.lineStart; indent = lineIndent(); continue }
          const code = e === 'u' ? /^\{([0-9a-f]{1,6})\}/i.exec(s.slice(p + 2, p + 10)) : null
          if (code && parseInt(code[1], 16) < 0x110000) { cur += String.fromCodePoint(parseInt(code[1], 16)); p += 2 + code[0].length; continue }
          const to = ({ n: '\n', t: '\t', '"': '"', '\\': '\\' } as Record<string, string>)[e]
          if (to === undefined) fail(`"\\${e}" isn't an escape. Use \\n, \\t, \\", \\\\, \\u{2660} or \\( )`)
          cur += to; p += 2; continue
        }
        cur += s[p++]
      }
      parts.push(cur)
      toks.push({ k: 'str', v: s.slice(off, p), line: first, col, off, parts }); continue
    }
    let m = /^(0x[0-9a-fA-F]+|\d+)/.exec(s.slice(p, p + 80))
    if (m) { toks.push({ k: 'num', v: m[0], line, col, off: p }); p += m[0].length; continue }
    m = /^#?[A-Za-z_]\w*/.exec(s.slice(p, p + 200))
    if (m) { toks.push({ k: 'name', v: m[0], line, col, off: p }); p += m[0].length; continue }
    const sym = SYMBOLS.find(x => s.startsWith(x, p)); if (!sym) fail(`"${c}" doesn't mean anything here`)
    if (sym === '(' || sym === '{') stack.push({ v: sym, line, col, indent })
    if (sym === ')' || sym === '}') {
      const o = stack.pop()
      if (!o) { if (inside && sym === ')') { toks.push({ k: 'end', v: ')', line, col, off: p }); return { toks, end: p + 1, line, lineStart } } fail(`this "${sym}" doesn't close anything`) }
      if ((o!.v === '(') !== (sym === ')')) fail(`"${o!.v}" is never closed`, o!.line, o!.col)
      if (o!.indent !== indent) fail(`this "${sym}" has to line up with the start of line ${o!.line}, where it was opened`)
    }
    toks.push({ k: 'p', v: sym!, line, col, off: p }); p += sym!.length
  }
  if (stack.length) { const o = stack.pop()!; fail(`"${o.v}" is never closed`, o.line, o.col) }
  toks.push({ k: 'end', v: 'the end of the file', line, col: p - lineStart + 1, off: p })
  return { toks, end: p, line, lineStart }
}

/** Parses a file into its items. `spans[id]` gives the place of each node; ids are preorder, so they don't depend on layout. */
export function parse(text: string): { items: Node[]; spans: Span[] } {
  const spans: Span[] = []
  const run = (toks: Tok[]): (() => Node)[] | any => {
    let p = 0
    const at = (v: string) => toks[p].k === 'p' && toks[p].v === v
    const fail = (want: string): never => { const t = toks[p]; throw new SyntaxProblem(`expected ${want}, but found ${t.k === 'nl' ? 'the end of the line' : t.k === 'end' ? t.v : `"${t.v}"`}`, t.line, t.col) }
    /** Is there a colon after the bracket that closes this one? */
    const after = (q: number) => { let d = 0; do { if (toks[q].k === 'p') d += '({'.includes(toks[q].v) ? 1 : ')}'.includes(toks[q].v) ? -1 : 0; q++ } while (d); return toks[q].k === 'p' && toks[q].v === ':' }
    const sep = () => toks[p].k === 'nl' || at(',') || at(';')
    const end = (c: string | null) => c ? at(c) : toks[p].k === 'end'
    const mk = (k: string, t: Tok, x: object = {}): Node => ({ k, id: 0, tok: t, ...x })
    const items = (c: string | null): Node[] => {
      const o: Node[] = []
      for (;;) {
        while (sep()) p++
        if (end(c)) { if (c) p++; return o }
        o.push(item())
        if (!sep() && !end(c)) fail('the end of this item')
      }
    }
    const list = () => { const t = toks[p]; if (!at('(')) fail('"("'); p++; return mk('list', t, { items: items(')') }) }
    const block = () => { const t = toks[p]; if (!at('{')) fail('"{"'); p++; return mk('block', t, { items: items('}') }) }
    const item = (): Node => {
      const t = toks[p]
      if (t.k === 'name') {
        let q = p + 1; const title = toks[q].k === 'str' ? toks[q].parts![0] : null; if (title !== null) q++
        if (toks[q].k === 'p' && toks[q].v === ':') { p = q + 1; return head(mk('name', t, { v: t.v }), title as string | null) }
      }
      if (at('(') && after(p)) { const l = list(); p++; return head(l, null) }
      return expr(0)
    }
    const head = (n: Node, title: string | null): Node => {
      let ty: Node | null = null, v: Node | null = null
      if (!at('=')) ty = expr(1)
      if (at('=')) { p++; v = expr(1) }
      return mk('def', n.tok, { n, title, ty, v })
    }
    const expr = (l: number): Node => {
      if (l === LEVELS.length) return value()
      let a = expr(l + 1)
      while (toks[p].k === 'p' && LEVELS[l].includes(toks[p].v)) { const t = toks[p++]; a = mk('op', t, { op: t.v, a, b: expr(l + 1) }) }
      return a
    }
    const value = (): Node => {
      if (at('!') || at('-')) { const t = toks[p++]; return mk('un', t, { op: t.v, a: value() }) }
      let a = atom()
      if (a.k === 'fn') return a
      for (;;) {
        const t = toks[p]
        if (at('.*')) { p++; a = mk('read', t, { a }) }
        else if (at('.')) { p++; if (toks[p].k !== 'name') fail('a name after "."'); a = mk('get', toks[p], { a, v: toks[p++].v }) }
        else if (at('(')) a = mk('call', a.tok, { a, args: list(), blocks: [] })
        else if (at('{')) { const b = block(); a = a.k === 'call' ? { ...a, blocks: [...a.blocks, { label: null, b }] } : mk('call', a.tok, { a, args: null, blocks: [{ label: null, b }] }) }
        else if (t.k === 'name' && toks[p + 1].k === 'p' && toks[p + 1].v === '{' && a.k === 'call') { p++; a = { ...a, blocks: [...a.blocks, { label: t.v, b: block() }] } }
        else return a
      }
    }
    const starts = () => ['name', 'num', 'str'].includes(toks[p].k) || ['(', '{', '.', '!'].some(at)
    const atom = (): Node => {
      const t = toks[p]
      if (t.k === 'name') { p++; return mk('name', t, { v: t.v }) }
      if (t.k === 'num') { p++; return mk('num', t, { v: BigInt(t.v).toString() }) }
      if (t.k === 'str') { p++; return mk('str', t, { parts: t.parts!.map(x => { if (typeof x === 'string') return x; const r = run(x); if (r.length !== 1) throw new SyntaxProblem('put exactly one value inside \\( )', t.line, t.col); return r[0] }) }) }
      if (at('.')) { p++; if (toks[p].k !== 'name') fail('a name after "."'); return mk('dot', t, { v: toks[p++].v }) }
      if (at('{')) return block()
      if (at('(')) { const l = list(), touching = toks[p].off === toks[p - 1].off + 1 && (at('.') || at('(')); return starts() && !touching ? mk('fn', t, { l, body: expr(1) }) : l }
      return fail('a value')
    }
    return items(null)
  }
  const items: Node[] = run(lex(text).toks)
  const number = (n: any): void => {                    // preorder ids, with positions moved out of the tree
    if (Array.isArray(n)) { n.forEach(number); return }
    if (!n || typeof n !== 'object') return
    if (n.k) { n.id = spans.length; const t = n.tok; spans.push({ line: t.line, col: t.col, end: t.col + (t.k === 'nl' ? 1 : t.v.length) }); delete n.tok }
    for (const x of Object.keys(n)) if (x !== 'id' && typeof n[x] === 'object') number(n[x])
  }
  items.forEach(number)
  return { items, spans }
}

/** Copies a tree so that its root has id 0. The same code then gives the same tree wherever it sits in a file. */
export function rebase(n: any, base: number): any {
  if (Array.isArray(n)) return n.map(x => rebase(x, base))
  if (!n || typeof n !== 'object') return n
  const o: any = {}
  for (const x of Object.keys(n)) o[x] = x === 'id' ? n.id - base : rebase(n[x], base)
  return o
}

/** Keeps the line breaks and sets the indentation. A line adds one level however many brackets it opens. */
export function format(text: string): string {
  const open: number[] = []; let blank = 0; const out: string[] = []
  for (const raw of text.split('\n')) {
    const x = raw.trim()
    if (!x) { blank++; continue }
    if (blank && out.length) out.push('')
    blank = 0
    const code = x.replace(/"(?:[^"\\]|\\.)*"/g, '""').replace(/\/\/.*/, '')
    let here = open.length ? open[open.length - 1] + 1 : 0
    const lead = /^[)}]*/.exec(code)![0].length
    if (lead && open.length >= lead) here = open[open.length - lead]
    for (const c of code) { if (c === '(' || c === '{') open.push(here); else if (c === ')' || c === '}') open.pop() }
    out.push('  '.repeat(here) + x)
  }
  return out.join('\n') + '\n'
}
