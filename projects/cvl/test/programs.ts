// programs.cvl prints the same in the interpreter and in every target.
import { spawnSync } from 'node:child_process'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'

const root = path.join(import.meta.dirname, '..'), dir = fs.mkdtempSync(path.join(os.tmpdir(), 'cvl-')), file = path.join(dir, 'programs.cvl')
fs.copyFileSync(path.join(root, 'test/programs.cvl'), file)
const node = (...args: string[]) => { const r = spawnSync(process.execPath, args, { encoding: 'utf8' }); return r.status ? `failed: ${r.stdout}${r.stderr}` : r.stdout }
const cvl = (...args: string[]) => node(path.join(root, 'src/main.mjs'), ...args)
const want = cvl('run', file).split('\n'), built = cvl('build', file); let bad = 0
if (want.length < 50) { bad++; console.log(want.join('\n')) }
for (const f of ['programs.js']) {
  const got = (fs.existsSync(path.join(dir, 'out', f)) ? node(path.join(dir, 'out', f)) : built).split('\n'), i = want.findIndex((l, i) => l !== got[i])
  if (i >= 0 || got.length !== want.length) { bad++; console.log(`${f} differs at line ${i + 1}:\n  wanted ${want[i]}\n  got    ${got.slice(Math.max(i, 0), i + 20).join('\n')}`) }
}
console.log(bad ? `${bad} wrong` : `${want.length - 1} lines, all the same`); process.exitCode = bad ? 1 : 0
