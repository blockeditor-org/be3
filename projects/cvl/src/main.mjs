// Starts the compiler. This one file is JavaScript, so that Node can run the rest without first loading what takes the
// types out of TypeScript: that is done once after a source changes, and what it gives is kept, along with what V8 makes
// of it, in the user's cache folder.
import { spawnSync } from 'node:child_process'
import fs from 'node:fs'
import module from 'node:module'
import os from 'node:os'
import path from 'node:path'
import { pathToFileURL } from 'node:url'

const here = import.meta.dirname, cache = path.join(process.env.XDG_CACHE_HOME || path.join(os.homedir(), '.cache'), 'cvl')
const sources = fs.readdirSync(here).filter(f => f.endsWith('.ts')), stamp = JSON.stringify([process.version, here, ...sources.map(f => { const s = fs.statSync(path.join(here, f)); return [f, s.size, s.mtimeMs] })])
const kept = path.join(cache, here.replaceAll(path.sep, '-') + '.json')
let js = null
try { const k = JSON.parse(fs.readFileSync(kept, 'utf8')); if (k.stamp === stamp) js = k.js } catch {}
if (!js) {
  const warn = process.emitWarning; process.emitWarning = () => {}                       // that it is new
  js = Object.fromEntries(sources.map(f => [pathToFileURL(path.join(here, f)).href, module.stripTypeScriptTypes(fs.readFileSync(path.join(here, f), 'utf8'))]))
  process.emitWarning = warn
  try { fs.mkdirSync(cache, { recursive: true }); fs.writeFileSync(kept + process.pid, JSON.stringify({ stamp, js })); fs.renameSync(kept + process.pid, kept) } catch {}   // it only saves time
}
module.enableCompileCache(cache)
module.registerHooks({ load: (url, context, next) => url in js ? { format: 'module', source: js[url], shortCircuit: true } : next(url, context) })
const { command, TooDeep } = await import('./cli.ts')
try { process.exitCode = command(process.argv.slice(2)) } catch (e) {
  if (!(e instanceof TooDeep)) throw e
  // Deeply nested code needs a deeper stack than Node starts with. Nothing has been written or said yet.
  process.exitCode = spawnSync(process.execPath, ['--stack-size=3500', import.meta.filename, ...process.argv.slice(2)], { stdio: 'inherit' }).status ?? 1
}
