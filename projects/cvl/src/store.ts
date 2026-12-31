// Recorded runs, kept on disk. A fact is a query and its result; the store knows what each one read.
import { DatabaseSync } from 'node:sqlite'
import { createHash } from 'node:crypto'
import fs from 'node:fs'
import path from 'node:path'

export const hash = (s: string) => createHash('sha256').update(s).digest('base64url').slice(0, 16)
type Fact = { value: any; hash: string; maybe: boolean; deps: Map<string, string> | null }
type Frame = { key: string; deps: Map<string, string> }

export class Store {
  db: DatabaseSync
  facts = new Map<string, Fact | null>()
  dirty = new Set<string>()                             // recomputed, so everything about them is written
  sure = new Set<string>()                              // checked and still the same, so only the mark is cleared
  running = new Set<string>()
  frames: Frame[] = []
  kinds: Record<string, (key: string) => any> = {}
  ran: string[] = []                                    // what was recomputed by this command
  loaded = 0

  constructor(file: string, version: string) {
    if (file !== ':memory:') fs.mkdirSync(path.dirname(file), { recursive: true })
    this.db = new DatabaseSync(file)
    this.db.exec('PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL; CREATE TABLE IF NOT EXISTS meta(k TEXT PRIMARY KEY, v TEXT)')
    const old = this.db.prepare('SELECT v FROM meta WHERE k=?').get('version') as any
    if (old?.v !== version) this.db.exec('DROP TABLE IF EXISTS fact; DROP TABLE IF EXISTS dep; DROP TABLE IF EXISTS input')
    this.db.exec(`CREATE TABLE IF NOT EXISTS fact(key TEXT PRIMARY KEY, value TEXT, hash TEXT, maybe INT) WITHOUT ROWID;
      CREATE TABLE IF NOT EXISTS dep(reader TEXT, ord INT, read TEXT, hash TEXT, PRIMARY KEY(reader, ord)) WITHOUT ROWID;
      CREATE INDEX IF NOT EXISTS readers ON dep(read);
      CREATE TABLE IF NOT EXISTS input(path TEXT PRIMARY KEY, size INT, mtime REAL) WITHOUT ROWID`)
    this.set('version', version)
    this.refresh()
  }
  meta(k: string): any { const r = this.db.prepare('SELECT v FROM meta WHERE k=?').get(k) as any; return r ? JSON.parse(r.v.startsWith('{') || r.v.startsWith('[') ? r.v : JSON.stringify(r.v)) : null }
  set(k: string, v: any) { this.db.prepare('INSERT OR REPLACE INTO meta VALUES(?,?)').run(k, typeof v === 'string' ? v : JSON.stringify(v)) }

  /** Looks at the size and time of every file read before. A changed file marks everything that might depend on it. */
  refresh() {
    const changed: string[] = []
    for (const r of this.db.prepare('SELECT * FROM input').all() as any[]) {
      const at = fs.statSync(r.path, { throwIfNoEntry: false }), st = at?.isFile() ? at : null
      if ((st?.size ?? -1) === r.size && (st?.mtimeMs ?? 0) === r.mtime) continue
      changed.push('file ' + r.path)
    }
    const seen = new Set<string>(), todo = [...changed], q = this.db.prepare('SELECT reader FROM dep WHERE read=?')
    for (const k of changed) this.db.prepare('DELETE FROM fact WHERE key=?').run(k)
    while (todo.length) for (const r of q.all(todo.pop()!) as any[]) if (!seen.has(r.reader)) { seen.add(r.reader); todo.push(r.reader) }
    if (!seen.size && !changed.length) return
    this.db.exec('BEGIN'); const up = this.db.prepare('UPDATE fact SET maybe=1 WHERE key=?')
    for (const k of seen) up.run(k)
    this.db.exec('COMMIT')
  }
  private load(key: string): Fact | null {
    let f = this.facts.get(key)
    if (f === undefined) {
      const r = this.db.prepare('SELECT value,hash,maybe FROM fact WHERE key=?').get(key) as any
      this.loaded++
      f = r ? { value: JSON.parse(r.value), hash: r.hash, maybe: !!r.maybe, deps: null } : null
      this.facts.set(key, f)
    }
    return f
  }
  private deps(key: string, f: Fact): Map<string, string> {
    return f.deps ??= new Map((this.db.prepare('SELECT read,hash FROM dep WHERE reader=? ORDER BY ord').all(key) as any[]).map(r => [r.read, r.hash]))
  }
  isRunning(kind: string, key: string) { return this.running.has(kind + ' ' + key) }

  get(kind: string, arg: string): any {
    const key = kind + ' ' + arg
    if (this.running.has(key)) { this.frames.at(-1)?.deps.set(key, ''); throw new Loop(key) }
    let f: Fact
    try { f = this.fact(key) } catch (e) { this.frames.at(-1)?.deps.set(key, ''); throw e }
    this.frames.at(-1)?.deps.set(key, f.hash)
    return f.value
  }
  private fact(key: string): Fact {
    const f = this.load(key)
    if (f && !f.maybe) return f
    this.running.add(key)
    try {
      if (f) {
        let same = true
        for (const [k, h] of this.deps(key, f)) if (this.running.has(k) || this.fact(k).hash !== h) { same = false; break }
        if (same) { f.maybe = false; if (!this.dirty.has(key)) this.sure.add(key); return f }
      }
      const i = key.indexOf(' '), frame: Frame = { key, deps: new Map() }
      this.frames.push(frame)
      let value: any
      try { value = this.kinds[key.slice(0, i)](key.slice(i + 1)) } finally { this.frames.pop() }
      value ??= null
      this.ran.push(key)
      const n: Fact = { value, hash: hash(JSON.stringify(value)), maybe: false, deps: frame.deps }
      this.facts.set(key, n); this.dirty.add(key); this.sure.delete(key)
      return n
    } finally { this.running.delete(key) }
  }
  /** Runs something and also returns what it read, so that a result kept in memory can count as read again. */
  track<T>(f: () => T): [T, Map<string, string>] {
    const frame = { key: '', deps: new Map<string, string>() }; this.frames.push(frame)
    try { return [f(), frame.deps] } finally { this.frames.pop(); for (const [k, h] of frame.deps) this.frames.at(-1)?.deps.set(k, h) }
  }
  reread(deps: Map<string, string>) { const f = this.frames.at(-1); if (f) for (const [k, h] of deps) f.deps.set(k, h) }

  save(extra?: () => void) {
    const db = this.db; db.exec('BEGIN')
    const put = db.prepare('INSERT OR REPLACE INTO fact VALUES(?,?,?,0)'), clear = db.prepare('DELETE FROM dep WHERE reader=?'), dep = db.prepare('INSERT INTO dep VALUES(?,?,?,?)'), inp = db.prepare('INSERT OR REPLACE INTO input VALUES(?,?,?)')
    for (const k of this.dirty) {
      const f = this.facts.get(k)!; put.run(k, JSON.stringify(f.value), f.hash)
      if (f.deps) { clear.run(k); let i = 0; for (const [r, h] of f.deps) dep.run(k, i++, r, h) }
      if (k.startsWith('file ')) { const st = f.value; inp.run(k.slice(5), st?.size ?? -1, st?.mtime ?? 0) }
    }
    const same = db.prepare('UPDATE fact SET maybe=0 WHERE key=?'); for (const k of this.sure) same.run(k)
    extra?.()
    db.exec('COMMIT'); this.dirty.clear(); this.sure.clear()
  }
  close() { this.db.close() }
}
export class Loop extends Error { key: string; constructor(key: string) { super('loop'); this.key = key } }
