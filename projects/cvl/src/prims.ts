// What the language itself can do while compiling. Everything here is reached through a #name.
import { apply, Leave, quote, rope, running, RunProblem, settle, settled, show, unit, vBool, vInt, vList, vStr, whnf, world, type Value } from './core.ts'

// `loose`: types and values that don't have to be known. `lazy`: the ones that are also passed on unfinished when run.
type Prim = { ty: string; f: (as: Value[], cx: any) => Value; loose: number[]; lazy: number[]; eff: boolean }
export const prims: Record<string, Prim> = {}
const def = (name: string, ty: string, f: Prim['f'], o: { loose?: number[]; lazy?: number[]; eff?: boolean } = {}) => { prims[name] = { ty, f, loose: o.loose ?? [], lazy: o.lazy ?? o.loose ?? [], eff: !!o.eff } }

const II = '(a: #Integer, b: #Integer) ', TT = '(a: #Text, b: #Text) '
def('#add', II + '#Integer', ([a, b]) => vInt(a.n + b.n))
def('#subtract', II + '#Integer', ([a, b]) => vInt(a.n - b.n))
def('#multiply', II + '#Integer', ([a, b]) => vInt(a.n * b.n))
def('#divide', II + '#Integer', ([a, b]) => { if (!b.n) throw new RunProblem('this divides by zero'); return vInt(a.n / b.n) }, { eff: true })
def('#remainder', II + '#Integer', ([a, b]) => { if (!b.n) throw new RunProblem('this divides by zero'); return vInt(a.n % b.n) }, { eff: true })
def('#negate', '(a: #Integer) #Integer', ([a]) => vInt(-a.n))
def('#less', II + '#Bool', ([a, b]) => vBool(a.n < b.n))
def('#digits', '(a: #Integer) #Text', ([a]) => vStr(a.n.toString()))
def('#wrap', '(a: #Integer, bits: #Integer) #Integer', ([a, b]) => vInt(BigInt.asIntN(Number(b.n), a.n)))

const same = (a: Value, b: Value): boolean => {
  if (a.v !== b.v) return false
  if (a.v === 'Int') return a.n === b.n
  if (a.v === 'Str') return a.s === b.s
  const all = (x: Value[], y: Value[]) => x.length === y.length && x.every((v, i) => same(v, y[i]))
  if (a.v === 'Con') return a.c === b.c && all(a.as, b.as)
  if (a.v === 'Tup' || a.v === 'List') return all(a.xs, b.xs)
  throw new RunProblem('functions and references can\'t be compared')
}
const deep = (v: Value): Value => { v = whnf(v); return v.v === 'Con' ? { ...v, as: v.as.map(deep) } : v.xs ? { ...v, xs: v.xs.map(deep) } : v }
const stuck = (v: Value): boolean => v.v === 'Neu' || (v.as ?? v.xs ?? []).some(stuck)
def('#equal', '(T: #Type = _, a: T, b: T) #Bool', ([, a, b]) => {
  const x = running ? settled(a) : deep(a), y = running ? settled(b) : deep(b)
  if (stuck(x) || stuck(y)) return { v: 'Neu', h: { k: 'prim', p: '#equal', as: [unit, a, b] }, sp: [] }
  return vBool(same(x, y))
}, { loose: [0] })

def('#concat', TT + '#Text', ([a, b]) => rope([a, b]), { lazy: [0, 1] })
def('#join', '(parts: #List(#Text), between: #Text) #Text', ([a, b]) => rope(a.xs.flatMap((x: Value, i: number) => i ? [b, whnf(x)] : [whnf(x)])), { lazy: [1] })
def('#character', '(code: #Integer) #Text', ([n]) => { if (n.n < 0n || n.n > 0x10ffffn) throw new RunProblem(`${n.n} isn't the number of a character`); return vStr(String.fromCodePoint(Number(n.n))) })
def('#code', '(text: #Text) #Integer', ([a]) => { if (!a.s) throw new RunProblem('empty text has no first character'); return vInt(a.s.codePointAt(0)) })
def('#utf8', '(text: #Text) #Text', ([a]) => vStr(Buffer.from(a.s).toString('latin1')))
def('#base64', '(bytes: #Text) #Text', ([a]) => vStr(Buffer.from(a.s, 'latin1').toString('base64')))
def('#characters', '(text: #Text) #List(#Text)', ([a]) => vList([...a.s].map(vStr)))
def('#length', '(text: #Text) #Integer', ([a]) => vInt([...a.s].length))
def('#replace', '(text: #Text, old: #Text, new: #Text) #Text', ([a, b, c]) => vStr(a.s.split(b.s).join(c.s)))
def('#split', '(text: #Text, at: #Text) #List(#Text)', ([a, b]) => vList(a.s.split(b.s).map(vStr)))
def('#repeat', '(text: #Text, times: #Integer) #Text', ([a, b]) => vStr(a.s.repeat(Math.max(0, Number(b.n)))))
def('#capitalize', '(text: #Text) #Text', ([a]) => vStr(a.s.slice(0, 1).toUpperCase() + a.s.slice(1)))
def('#lower', '(text: #Text) #Text', ([a]) => vStr(a.s.toLowerCase()))
def('#words', '(name: #Text) #Text', ([a]) => vStr(a.s.replace(/([a-z0-9])([A-Z])/g, (_: string, x: string, y: string) => x + ' ' + y.toLowerCase())))
def('#quoted', '(text: #Text) #Text', ([a]) => vStr(JSON.stringify(a.s)))

def('#listLength', '(A: #Type = _, list: #List(A)) #Integer', ([, l]) => vInt(l.xs.length), { loose: [0] })
def('#listGet', '(A: #Type = _, list: #List(A), index: #Integer) A', ([, l, i]) => l.xs[Number(i.n)] ?? (() => { throw new RunProblem(`there is no item ${i.n} in a list of ${l.xs.length}`) })(), { loose: [0], eff: true })
def('#listConcat', '(A: #Type = _, a: #List(A), b: #List(A)) #List(A)', ([, a, b]) => vList([...a.xs, ...b.xs]), { loose: [0] })
def('#listMap', '(A: #Type = _, B: #Type = _, list: #List(A), each: (A) B) #List(B)', ([, , l, f], cx) => vList(l.xs.map((x: Value) => apply(f, [x], cx))), { loose: [0, 1, 3] })
def('#listNumbered', '(A: #Type = _, B: #Type = _, list: #List(A), each: (A, #Integer) B) #List(B)', ([, , l, f], cx) => vList(l.xs.map((x: Value, i: number) => apply(f, [x, vInt(i)], cx))), { loose: [0, 1, 3] })
def('#listFold', '(A: #Type = _, B: #Type = _, list: #List(A), start: B, step: (B, A) B) B', ([, , l, s, f], cx) => l.xs.reduce((a: Value, x: Value) => apply(f, [a, x], cx), s), { loose: [0, 1, 3, 4] })
def('#listEach', '(A: #Type = _, list: #List(A), each: (A) ()) ()', ([, l, f], cx) => { for (const x of l.xs) apply(f, [x], cx); return unit }, { loose: [0, 2] })
def('#listMake', '(A: #Type = _, length: #Integer, item: (#Integer) A) #List(A)', ([, n, f], cx) => { const o: Value[] = []; for (let i = 0n; i < n.n; i++) o.push(apply(f, [vInt(i)], cx)); return vList(o) }, { loose: [0, 2] })
def('#range', '(from: #Integer, to: #Integer) #List(#Integer)', ([a, b]) => { const o: Value[] = []; for (let i = a.n; i < b.n; i++) o.push(vInt(i)); return vList(o) })

def('#mut', '(T: #Type = _, value: T) #Mut(T)', ([, v]) => { let x = v; return { v: 'Ref', get: () => x, set: (y: Value) => { x = y } } }, { loose: [0, 1], eff: true })
def('#read', '(T: #Type = _, place: #Mut(T)) T', ([, r]) => r.get(), { loose: [0], eff: true })
def('#assign', '(T: #Type = _, place: #Mut(T), value: T) ()', ([, r, v]) => { r.set(v); return unit }, { loose: [0, 2], eff: true })
def('#place', '(T: #Type = _, F: #Type = _, place: #Mut(T), index: #Integer) #Mut(F)', ([, , r, i]) => {
  const n = Number(i.n)
  return { v: 'Ref', get: () => { const c = settle(r.get()); return (c.as ?? c.xs)[n] }, set: (y: Value) => { const c = settle(r.get()), k = c.as ? 'as' : 'xs'; r.set({ ...c, [k]: c[k].with(n, y) }) } }
}, { loose: [0, 1], eff: true })
def('#exit', '(T: #Type = _, body: ((value: T) #Never) T) T', ([, f], cx) => {
  const token = {}; let open = true
  try { return apply(f, [{ v: 'Fn', f: ([v]: Value[]) => { if (!open) throw new RunProblem('this exit was used after its block had ended'); throw new Leave(token, v) } }], cx) }
  catch (e) { if (e instanceof Leave && e.token === token) return e.value; throw e } finally { open = false }
}, { loose: [0], eff: true })
export let steps = { left: 5_000_000 }
def('#loop', '(body: () ()) #Never', ([f], cx) => { for (;;) { if (!steps.left--) throw new RunProblem('this ran for too long. Is a loop missing its exit?'); apply(f, [], cx) } }, { eff: true })
def('#fail', '(message: #Text) #Never', ([m]) => { throw new RunProblem(m.s) }, { eff: true })
def('#failAt', '(A: #Type = _, at: A, message: #Text) #Never', ([, a, m]) => { throw new RunProblem(m.s, a.at) }, { loose: [0, 1], eff: true })
export const printed: string[] = []
def('#print', '(text: #Text) ()', ([m]) => { printed.push(m.s); return unit }, { eff: true })
// Text that a compiler makes, unfinished. It names what to compile (Compiler.compile); the pieces are facts of their own.
def('#compile', '(Op: #Type, Start: #Type = _, Unit: #Type = _, Order: #Type = _, Layout: #Type = _, Chunk: #Type = _, Last: #Type = _, Sections: #Type = _, start: Start, unit: Unit, padding: #Text, order: Order, layout: Layout, primitives: #List(#Text), first: Chunk, last: Last, sections: Sections) #Text', ([Op, , , , , , , , ...parts]) => world.compile(Op.id, parts), { loose: [0, 1, 2, 3, 4, 5, 6, 7, 15], eff: true })
// What a target can ask about the nodes and the references it is given.
def('#shapeOf', '(A: #Type = _, Shape: #Type = _, value: A) Shape', ([, , v]) => world.shape(v), { loose: [0, 1, 2], eff: true })
def('#definitionOf', '(Node: #Type = _, node: Node) #List(Node)', ([, v]) => vList([world.definitionOf(v)].filter(x => x) as Value[]), { loose: [0, 1], eff: true })
def('#referenceTo', '(A: #Type = _, Reference: #Type = _, function: A) Reference', ([, , f]) => world.referenceTo(f), { loose: [0, 1, 2], eff: true })
def('#uses', '(A: #Type = _, reference: A, name: #Text) #Bool', ([, r, n]) => vBool(world.uses(r, n.s)), { eff: true })
def('#show', '(A: #Type = _, value: A) #Text', ([, v]) => vStr(show(quote(0, settled(v)))), { loose: [0, 1], eff: true })

/** Names that work on built-in types: x.map(f), a + b. */
export const methods: Record<string, Record<string, string>> = {
  '#Integer': { add: '#add', subtract: '#subtract', multiply: '#multiply', divide: '#divide', remainder: '#remainder', negate: '#negate', less: '#less', equal: '#equal', text: '#digits', wrap: '#wrap' },
  '#Text': { add: '#concat', equal: '#equal', length: '#length', characters: '#characters', replace: '#replace', split: '#split', repeat: '#repeat', capitalize: '#capitalize', lower: '#lower', words: '#words', quoted: '#quoted', code: '#code', utf8: '#utf8', base64: '#base64' },
  '#List': { add: '#listConcat', equal: '#equal', length: '#listLength', get: '#listGet', map: '#listMap', numbered: '#listNumbered', fold: '#listFold', each: '#listEach', join: '#join' },
  '#Mut': { read: '#read', assign: '#assign' },
}
/** Parts of the language that look like calls but decide for themselves how to read their arguments. */
export const special = new Set(['#import', '#enum', '#struct', '#type', '#match', '#emit', '#context', '#with', '#needs', '#file'])
export const typeNames: Record<string, string> = { '#Integer': '', '#Text': '', '#Never': '', '#List': '(A: #Type) #Type', '#Mut': '(T: #Type) #Type', '#Context': '(T: #Type) #Type' }
