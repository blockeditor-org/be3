// Formatting only changes indentation and blank space, and doing it twice changes nothing more.
import fs from 'node:fs'
import path from 'node:path'
import { format, parse } from '../src/syntax.ts'
const root = path.join(import.meta.dirname, '..'); let bad = 0, n = 0
const no = (what: string) => { bad++; console.log('WRONG: ' + what) }, tree = (s: string) => JSON.stringify(parse(s).items)
for (const d of ['lib', 'lib/std', 'examples', 'examples/cards', 'examples/cards/games', 'examples/table']) for (const f of fs.readdirSync(path.join(root, d))) if (f.endsWith('.cvl') && f !== '.cvl') {
  const s = fs.readFileSync(path.join(root, d, f), 'utf8'); n++
  if (format(s) !== s) no(`${d}/${f} isn't formatted`)
  for (const [what, m] of [['no indentation', s.replace(/^ +/gm, '')], ['twice the indentation', s.replace(/^ +/gm, x => x + x)]]) {
    if (format(m) !== s) no(`${d}/${f} with ${what} doesn't come back the same`)
    if (tree(m) !== tree(s)) no(`${d}/${f} with ${what} means something else`)
  }
}
console.log(`${n} files formatted, ${bad} wrong`); process.exitCode = bad ? 1 : 0
