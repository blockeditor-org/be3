// Small programs with the mistake each one should give, or null if it should be accepted.
import { Compiler } from '../src/facts.ts'
import { lib } from '../src/cli.ts'
import { Store } from '../src/store.ts'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'

const head = `(Prop, Type, enum, match, Integer, Text, List, exit, mut, if, for, struct, type, Mut, loop, context, with, needs, print, Never, Bool, Option) := #import("std")
Nat: Type = enum(zero: Nat, succ: (Nat) Nat)
Equal := (A: Type = _, a: A, b: A) Prop :: enum(refl: Equal(a, a))
Vector := (A: Type, n: Nat) Type :: enum(
  nil: Vector(A, .zero)
  cons: (n: Nat = _, first: A, rest: Vector(A, n)) Vector(A, .succ(n))
)
False: Prop = enum()
add := (a: Nat, b: Nat) Nat :: match(a, (.zero) b, (.succ(n)) .succ(add(n, b)))
`
const cases: [string, string, RegExp | null][] = [
  ['a wrong proof', 'p := (n: Nat) Equal(add(n, .zero), Nat.zero) :: .refl', /expected Equal/],
  ['a proof that uses itself', 'p := () False :: p()', /can't be a program/],
  ['a proof that uses itself on something bigger', 'p := (n: Nat) False :: p(.succ(n))', /can't be a program/],
  ['proofs that go round in a circle', 'p := () False :: q()\nq := () False :: p()', /can't be a program/],
  ['a proof by looping forever', 'p := () False :: loop { }', /can't be a program/],
  ['a proof from a type that contains itself', 'Bad: Type = enum(make: ((Bad) False) Bad)\napp := (b: Bad) False :: match(b, (.make(f)) f(b))\np := () False :: app(.make(app))', /can't be a program/],
  ['a type that holds all types', 'Box: Type = enum(make: (Type) Box)', /too large/],
  ['Type inside itself', 'x: Type = Type', /expected Type/],
  ['a case that is missing', 'f := (n: Nat) Nat :: match(n, (.zero) n)', /doesn't handle \.succ/],
  ['a nested case that is missing', 'f := (a: Nat, b: Nat) Nat :: match((a, b), (.zero, _) a, (.succ(.zero), .zero) b)', /doesn't handle/],
  ['the first of a list that may be empty', 'f := (A: Type = _, n: Nat = _, list: Vector(A, n)) A :: match(list, (.cons(x, _)) x)', /doesn't handle \.nil/],
  ['a case that can never happen', 'f := (A: Type = _, n: Nat = _, list: Vector(A, .succ(n)), d: A) A :: match(list, (.cons(x, _)) x, (.nil) d)', /never happen/],
  ['using a contradiction', 'absurd := (P: Prop = _, f: False) P :: match(f)\nnotOne := (h: Equal(Nat.zero, Nat.succ(.zero))) False :: match(h)', null],
  ['using something that is no contradiction', 'f := (h: Equal(Nat.zero, Nat.zero)) False :: match(h)', /doesn't handle \.refl/],
  ['addition works in either order', `trans := (A: Type = _, a: A = _, b: A = _, c: A = _, p: Equal(a, b), q: Equal(b, c)) Equal(a, c) :: match(p, (.refl) q)
symm := (A: Type = _, a: A = _, b: A = _, p: Equal(a, b)) Equal(b, a) :: match(p, (.refl) .refl)
cong := (f: (Nat) Nat, a: Nat = _, b: Nat = _, h: Equal(a, b)) Equal(f(a), f(b)) :: match(h, (.refl) .refl)
addSucc := (a: Nat, b: Nat) Equal(add(a, .succ(b)), Nat.succ(add(a, b))) :: match(a
  (.zero) .refl
  (.succ(k)) cong(Nat.succ, addSucc(k, b))
)
addZero := (n: Nat) Equal(add(n, .zero), n) :: match(n, (.zero) .refl, (.succ(k)) cong(Nat.succ, addZero(k)))
comm := (a: Nat, b: Nat) Equal(add(a, b), add(b, a)) :: match(a
  (.zero) symm(addZero(b))
  (.succ(k)) trans(cong(Nat.succ, comm(k, b)), symm(addSucc(b, k)))
)`, null],
  ['computing with how something was proved', 'Or := (P: Prop, Q: Prop) Prop :: enum(left: (P) Or(P, Q), right: (Q) Or(P, Q))\nwhich := (P: Prop, Q: Prop, o: Or(P, Q)) Bool :: match(o, (.left(_)) .true, (.right(_)) .false)', /how it was proved/],
  ['arithmetic by computing', 'p: Equal(2 + 2, 4) = .refl', null],
  ['wrong arithmetic', 'p: Equal(2 + 2, 5) = .refl', /expected Equal/],
  ['a name that was never defined', 'f := (n: Integer) Integer :: return(n)', /`return` isn't defined here/],
  ['a name that std has', 'f := () { until({ .true }) { } }', /isn't defined here[^]*import\("std"\)/],
  ['changing something that is no reference', 'f := () {\n  n := 1\n  n = 2\n}', /isn't a reference/],
  ['a result nobody uses', 'f := () {\n  1 + 2\n  print("x")\n}', /nothing uses it/],
  ['context that is needed further down', 'log := context(Text)\nf := () needs((), Text) :: g()\ng := () Text :: log.*', /promises not to need `log`[^]*it uses g/],
  ['context that is provided', 'log := context(Text)\nf := () needs((), Text) :: with(log, "a") { g() }\ng := () Text :: log.*', null],
  ['two definitions with one name', 'f := 1\nf := 2', /defined twice/],
  ['a circle of types', 'f := g\ng := f\nh := (x: Integer) Integer :: f', /only stands for itself/],
  ['a bracket that doesn\'t line up', 'f := (\n  1\n  )', /line up/],
  ['an operator at the start of a line', 'f := 1\n  + 2', /expected a value/],
  ['a field that is missing', 'P := struct(x: Integer, y: Integer)\np := P(x: 1)', /`y` is missing/],
  ['taking apart something with no parts', 'f := (n: Nat) Nat :: match(n, ((a, b)) a)', /has no parts/],
  ['text for a type that has no `joined`', 'T := type(struct(n: Text), text: (t: Text) T :: T(t))\nx: T = "a\\(1 + 1)"', null],
  ['importing a folder', '(x) := #import("./")\ny := x', /no file/],
  ['a number where a type with a case for it is expected', 'Rank := enum(number: (Integer) Rank, .ace)\nis := (a: Rank, b: Rank) Integer :: 1\nx := is(8, .ace)', null],
  ['another name for nothing', 'a := nowhere', /`nowhere` isn't defined/],
  ['another name for itself', 'a := b\nb := a', /./],
  ['the line of a mistake after text that goes over several lines', 'a := "\\(match(1\n  (1) "x"\n  (_) "y"\n))"\nc := nowhere', new RegExp(`:${head.split('\n').length + 4}:\\d+: .nowhere. isn't`)],
  ['a function that returns two things', 'pair := (n: Integer) (Integer, Text) :: (n, "a")\n(a, b) := pair(3)\nc: Integer = a\nd: Text = b', null],
]
const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'cvl-')); let bad = 0
cases.forEach(([what, code, want], i) => {
  fs.writeFileSync(path.join(dir, `t${i}.cvl`), head + code + '\n')
  const c = new Compiler(new Store(':memory:', ''), dir, lib), r = c.problems('t' + i), got = r.map(x => c.describe(x)).join('\n')
  const ok = want ? want.test(got) : !got
  if (!ok) { bad++; console.log(`WRONG: ${what}\n  wanted ${want}\n  got ${got || 'no mistakes'}\n`) }
})

// A mistake is reported once, where it is, and not by what only depends on it. Each has its files and the places and words of every report.
const groups: [string, Record<string, string>, string[]][] = [
  ['a missing file', { a: 'm := #import("./gone")\n(x) := m\n(y) := #import("./gone")\nz := (m.x, x, y)' }, ['a.cvl:1:6: there is no file for "gone"']],
  ['a file that can\'t be read', { a: '(x) := #import("./b")\nm := #import("./b")\nz := (x, m.x)', b: 'x := ) 1' }, ['b.cvl:1:6: this ")" doesn\'t close anything']],
  ['a name that a file doesn\'t have', { a: '(x) := #import("./b")\n(y, one) := m\nm := #import("./b")\nz := (x, y, one, one)', b: 'one := 1' }, ['a.cvl:1:2: "b" has no `x`', 'a.cvl:2:2: "b" has no `y`']],
  ['a name passed on by a file that doesn\'t have it', { a: '(x) := #import("./b")\nz := x', b: '(x) := #import("./c")', c: 'one := 1' }, ['b.cvl:1:2: "c" has no `x`']],
  ['another name for what isn\'t there', { a: 'x := gone\ny := x\nz := (x, y)' }, ['a.cvl:1:6: `gone` isn\'t defined here']],
  ['names that stand for each other', { a: 'x := y\ny := x\nz := (x, y)\nw := x' }, ['a.cvl:1:6: `x` only stands for itself', 'a.cvl:2:6: `y` only stands for itself']],
  ['files that take a name from each other', { a: '(x) := #import("./b")\nz := x', b: '(x) := #import("./a")' }, ['a.cvl:1:2: `x` only stands for itself', 'b.cvl:1:2: `x` only stands for itself']],
  ['a wrong type in another file', { a: '(f) := #import("./b")\nz := (f(1), f("x"))\nw := z', b: '(Integer) := #import("std")\nf := (a: Integr) Integer :: a' }, ['b.cvl:2:10: `Integr` isn\'t defined here']],
]
for (const [what, files, want] of groups) {
  const at = fs.mkdtempSync(path.join(dir, 'g')); for (const [f, code] of Object.entries(files)) fs.writeFileSync(path.join(at, f + '.cvl'), code + '\n')
  const c = new Compiler(new Store(':memory:', ''), at, lib), got = c.problems('a').map(x => c.describe(x).split('\n')[0].replace(/^.*\/(?=\w+\.cvl:)/, ''))
  if (got.join('\n') !== want.join('\n')) { bad++; console.log(`WRONG: ${what}\n  wanted ${want.join('\n         ')}\n  got ${got.join('\n      ')}\n`) }
}
console.log(`${cases.length + groups.length - bad} of ${cases.length + groups.length} as expected`); process.exitCode = bad ? 1 : 0
