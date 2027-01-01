// What waits for what: each program reads a compiled text while building, and the facts that ran, or didn't, say whether only
// the calls that had to wait for it did.
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import { outputs, sweep, write } from '../src/build.ts'
import { audit, open } from '../src/cli.ts'
import { enter, RunProblem, world } from '../src/core.ts'
import { printed } from '../src/prims.ts'

// A language of one word, and a compiler that leaves gaps. `other` is the same program with another name.
const LANGUAGE = `(Bool, Integer, List, Text, Type, emit, enum, exit, fail, for, if, match, mut, print, range, struct) := #import("std")
(Chunk, File, Folder, Function, Layout, Node, compiled, error, ref) := #import("std/target")
Op := enum(.say)
say := (text: Text) () :: emit(Op.say, (text))
words := (node: Node(Op)) Chunk :: match(node
  (.steps(list)) Chunk.joined(list.map(words))
  (.emit(_, xs)) match(xs.get(0)
    (.text(text)) "\\(text);"
    (_) error(node, "only text can be said")
  )
  (.call(f, _)) "[\\(ref(f))]"
  (_) error(node, "this can't be said")
)
compile := (start: () (), layout: Layout = .patched) Text :: compiled(
  Op: Op
  start
  unit: (f) "<\\(words(f.body))>"
  padding: "_"
  order: .fixed
  layout: layout
)
main := () {
  say("one")
  more()
}
more := () {
  say("two")
}
other := () {
  say("three")
}
`
let bad = 0, n = 0
const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'cvl-')), file = path.join(dir, 'a.cvl')
const ok = (what: string, yes: boolean, got: unknown) => { n++; if (!yes) { bad++; console.log(`WRONG: ${what}\n  got ${JSON.stringify(got)}`) } }
/** Builds the program and gives the files, the mistakes and the calls that ran, by name. */
function go(what: string, program: string, fresh = true) {
  if (fresh) for (const d of ['out', '.cvl']) fs.rmSync(path.join(dir, d), { recursive: true, force: true })
  fs.writeFileSync(file, LANGUAGE + program); const { c, mod } = open(file), files: Record<string, string> = {}
  let errs = c.problems(mod).map(e => c.describe(e)), same = true
  if (!errs.length) try {
    const o = outputs(c, mod, []); errs = o.errs.map(e => c.describe(e))
    if (!errs.length) { write(c, o.outs); sweep(c, o.outs); const d = audit(file, c, o.outs, []); c.use(); same = !d.length; if (!same) errs = d }
  } catch (e) { if (!(e instanceof RunProblem)) throw e; errs = [e.message] }
  for (const f of fs.existsSync(path.join(dir, 'out')) ? fs.readdirSync(path.join(dir, 'out')) : []) files[f] = fs.readFileSync(path.join(dir, 'out', f), 'utf8')
  const ran = c.store.ran.filter(k => k.startsWith('call ')).map(k => c.store.term(k.slice(5)).g.slice(2)).sort(), images = c.store.ran.filter(k => k.startsWith('image ')).length, folder = c.store.ran.some(k => k.startsWith('folder ')) && JSON.stringify(c.store.old('folder a|[]'))
  const was = { files, errs, ran, images, folder }
  ok(what + ': same as a build from nothing', same, errs); c.store.save(); c.store.close(); return was
}
const count = 'count := (text: Text) Text :: {\n  n := mut(0)\n  for(text.characters()) { (c) if(c == "t") { n += 1 } }\n  "\\(n.*)"\n}\n'
const build = (body: string) => `build := (arguments: List(Text)) Folder :: ${body}\n`

let r = go('unused', count + build('{\n  a := compile(main)\n  b := count(a)\n  c := compile(other)\n  Folder((File("a", a), File("c", c)))\n}'))
ok('a call nobody looks at never runs', !r.errs.length && !r.ran.length && r.images === 2, r)
r = go('used', count + build('{\n  a := compile(main)\n  Folder((File("a", a), File("n", count(a)), File("c", compile(other))))\n}'))
ok('one that is used runs once', r.ran.join() === 'count' && r.files.n === '1', r)
r = go('changed', count + build('{\n  a := compile(main)\n  Folder((File("a", a), File("n", count(a)), File("c", compile(other))))\n}').replace('', '') , false)
ok('nothing runs again', !r.ran.length && !r.images, r)
fs.writeFileSync(file, ''); r = go('changed', (count + build('{\n  a := compile(main)\n  Folder((File("a", a), File("n", count(a)), File("c", compile(other))))\n}')).replace(/^/, 'spare := 1\n'), false)
ok('a change elsewhere runs nothing', !r.ran.length && !r.images, r)

r = go('in parts', 'size := (text: Text, i: Integer, most: Integer) Integer :: if(i < most && letter(text, i) != "") { size(text, i + 1, most) } else { i }\nletter := (text: Text, i: Integer) Text :: text.characters().get(i)\n' + build('Folder((File("n", "\\(size(compile(main), 0, 20))")))'))
ok('a loop through smaller functions is one call, or a few', r.files.n === '20' && r.ran.length <= 3, r)
r = go('choice', count + build('{\n  a := compile(main)\n  Folder((if(a.length() > 5) { File("long", a) } else { File("short", a) }))\n}'))
ok('a choice waits, in build itself', 'long' in r.files && !r.ran.length, r)
r = go('choice by a call', count + build('{\n  a := compile(main)\n  Folder((File("t\\(count(a))", a)))\n}'))
ok('a path can depend on a text', 't1' in r.files && r.ran.join() === 'count' && !(r.folder as string).includes('two'), r)
r = go('joined', build('Folder((File("x", "head \\(compile(main))\\(compile(other)) tail")))'))
ok('texts are joined without looking', !r.ran.length && /^head <one;\[2\]>_+<two;>_+<three;>_+ tail$/.test(r.files.x), r)
const before = r.files.x
r = go('joined and changed', build('Folder((File("x", "head \\(compile(main))\\(compile(other)) tail")))').replace(/$/, '\n'), false)
ok('and stay where they are', r.files.x === before, r)
r = go('chained', count + 'double := (text: Text) Text :: text.replace("<", "<<")\n' + build('Folder((File("n", count(double(double(compile(main)))))))'))
ok('a call can wait for a call', r.files.n === '1' && r.ran.join() === 'count,double,double', r)
r = go('a folder that waits', 'pages := (text: Text) Folder :: if(text.length() > 3) { Folder((File("a", text), File("b", "b"))) } else { Folder(()) }\n' + build('pages(compile(main)) + Folder((File("c", "c")))'))
ok('a call can give back more than text', Object.keys(r.files).join() === 'a,b,c', r)
r = go('a value at the top', 'text := compile(main)\nlength := text.length()\n' + build('Folder((File("n", "\\(length)"), File("t", text)))'))
ok('a value at the top level can wait too', Number(r.files.n) === r.files.t.length, r)
r = go('a function as a value', 'each := (text: Text, f: (Text) Text) Text :: f(text)\n' + build('{\n  end := "!"\n  Folder((File("n", each(compile(main), (t) "\\(t.length())\\(end)"))))\n}'))
ok('a function that is passed on comes along', /^\d+!$/.test(r.files.n) && r.ran.join() === 'each', r)
r = go('a reference', 'add := (total: #Mut(Integer), text: Text) () :: { total += text.length() }\nsum := (text: Text) Text :: {\n  total := mut(0)\n  add(total, text)\n  add(total, text)\n  "\\(total.*)"\n}\n' + build('{\n  a := compile(main)\n  Folder((File("n", sum(a)), File("a", a)))\n}'))
ok('a call that changes its caller\'s reference runs inside it', r.ran.join() === 'sum' && Number(r.files.n) === 2 * r.files.a.length, r)
r = go('references in build', 'add := (total: #Mut(Integer), text: Text) () :: { total += text.length() }\n' + build('{\n  total := mut(0)\n  add(total, compile(main))\n  add(total, compile(other))\n  Folder((File("n", "\\(total.*)")))\n}'))
ok('or in build itself', !r.ran.length && Number(r.files.n) > 20, r)
r = go('a shared reference', 'total := mut(0)\nbump := (text: Text) Text :: {\n  total += text.length()\n  "x"\n}\n' + build('Folder((File("n", bump(compile(main)))))'))
ok('a reference that everything shares is refused', /a reference that everything shares/.test(r.errs.join()), r)
r = go('a mistake', 'check := (text: Text) Text :: if(text.length() > 3) { fail("too long") } else { text }\n' + build('{\n  a := compile(main)\n  Folder((File("n", check(a)), File("a", a)))\n}'))
ok('a mistake in a call is shown', r.errs.length === 1 && /too long[^]*found while building n/.test(r.errs[0]), r)
r = go('a mistake nobody looks at', 'check := (text: Text) Text :: if(text.length() > 3) { fail("too long") } else { text }\n' + build('{\n  a := compile(main)\n  b := check(a)\n  Folder((File("a", a)))\n}'))
ok('unless nobody looks at it', !r.errs.length, r)
r = go('itself', 'loop := () {\n  say(compile(loop))\n}\n' + build('Folder((File("n", compile(loop))))'))
ok('a text can\'t contain itself', /contains itself/.test(r.errs.join()), r)
r = go('inside', count + 'outer := () {\n  say(compile(main))\n  say(count(compile(main)))\n}\n' + build('Folder((File("x", compile(outer))))'))
ok('a text goes inside a piece of another', /^<<one;\[2\]>_+<two;>_+;1;>_+$/.test(r.files.x) && r.ran.join() === 'count', r)
r = go('clean', count + build('Folder((File("x", compile(main, layout: .clean)), File("y", count(compile(main, layout: .clean)))))'))
ok('a clean text has no padding', r.files.x === '<one;[2]><two;>' && r.files.y === '1', r)
r = go('clean again', LANGUAGE && count + 'extra := () {\n  say("four")\n}\n' + build('Folder((File("x", compile(main, layout: .clean))))'), false)
ok('whatever was built before', r.files.x === '<one;[2]><two;>', r)

fs.writeFileSync(file, LANGUAGE + 'tell := (text: Text) () :: {\n  print("before")\n  print(if(text.length() > 3) { "long" } else { "short" })\n}\nstart := () {\n  tell(compile(main))\n  print("after")\n}\n')
{ const { c, mod } = open(file), e = c.problems(mod); if (!e.length) c.run(() => enter(world.value(mod + '#start'), [])); ok('a call that prints isn\'t put off', printed.join() === 'before,long,after', [printed, e]); c.store.close() }
// What a target is given: values with parts, what a function gives, and the names of its parameters.
fs.writeFileSync(file, `(Integer, List, Text, emit, enum, match, struct, type) := #import("std")
(Chunk, File, Folder, Function, Node, compiled) := #import("std/target")
Op := enum(.use, .make)
Color := enum(.red, mixed: (Integer) Color)
Box := struct(name: Text, colors: List(Color))
Thing := type()
use := (T: #Type = _, value: T) () :: emit(Op.use, (value))
make := (box: Box, color: Color) Thing :: {
  use(color)
  emit(Op.make)
}
main := () {
  thing := make(Box("a", (.red, .mixed(3))), .red)
  use(thing)
}
told := (node: Node(Op)) Text :: match(node
  (.data(type, kind, parts)) "\\(type).\\(kind)(\\(parts.map(told).join(",")))"
  (.integer(n)) n.text()
  (.text(text)) text.lower()
  (.call(f, xs)) "\\(f.name)[\\(f.parameters.join("-"))](\\(xs.map(told).join(",")))"
  (.emit(_, xs)) "{\\(xs.map(told).join(","))}"
  (.let(local, it)) "\\(local.name)=\\(told(it))"
  (.steps(list)) list.map(told).join(";")
  (.local(local)) local.name
  (_) "?"
)
unit := (f: Function(Op)) Chunk :: Chunk.text("<\\(match(f.returns, (.other(name)) name, (_) "")):\\(told(f.body))>")
build := (arguments: List(Text)) Folder :: Folder((File("x", compiled(Op: Op, main, unit: unit, padding: "", order: .fixed)), File("y", compiled(Op: Op, make, unit: unit, padding: "", order: .fixed))))
`)
{ const { c, mod } = open(file), e = c.problems(mod), o = e.length ? null : outputs(c, mod, []); ok('a target is given values with parts', o?.outs.map(x => x.bytes().toString()).join('') === '<:thing=make[box-color](Box.(a,.list(Color.red(),Color.mixed(3))),Color.red());{thing}><Thing:{color};{}>', [e, o?.errs, o?.outs.map(x => x.bytes().toString())]); c.store.close() }
console.log(`${n - bad} of ${n} as expected`); process.exitCode = bad ? 1 : 0
