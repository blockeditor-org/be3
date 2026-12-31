import { spawnSync } from 'node:child_process'
import { command } from './cli.ts'
// Deeply nested code needs a deeper stack than Node starts with.
if (!process.execArgv.some(a => a.startsWith('--stack-size'))) {
  const r = spawnSync(process.execPath, ['--stack-size=3500', '--disable-warning=ExperimentalWarning', import.meta.filename, ...process.argv.slice(2)], { stdio: 'inherit' })
  process.exit(r.status ?? 1)
}
process.exitCode = command(process.argv.slice(2))
