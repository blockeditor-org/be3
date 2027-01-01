// Recorded runs, kept on disk. A fact is a question and its answer; the store knows what each one read.
//
// The file is a header, the keys and the answers, which are only ever added, and the index: for each fact, where its key and
// its answer are, when it was last checked and last came out different, and the numbers of the facts it read. Opening a
// store reads the index as it is, with nothing to take apart. An answer is read and decoded when something looks at it.
// A new index goes where the one before the last was, and then the header points at it.
import { createHash, hash as oneShot } from 'node:crypto'
import fs from 'node:fs'
import path from 'node:path'

export const hash = (s: string): string => oneShot ? oneShot('sha256', s, 'base64url').slice(0, 16) : createHash('sha256').update(s).digest('base64url').slice(0, 16)
type Frame = { deps: number[]; id: number }

// The columns of the index, one number each for every fact.
const KEY_AT = 0, KEY_LEN = 1, ANSWER_AT = 2, ANSWER_LEN = 3, HASH_A = 4, HASH_B = 5, CHECKED = 6, CHANGED = 7, READS_AT = 8, READS_LEN = 9, STATE = 10, WIDTH = 11
// The states of a fact: there is no answer, it is known to hold, or something that it might depend on has changed.
const NONE = 0, GOOD = 1, MAYBE = 2
const MAGIC = 'cvl store 2\n\n\n\n\n', HEADER = 64, PAGE = 1 << 16

/** Two numbers that stand for a key. 64 bits are enough to take them for the key itself. */
function keyHash(s: string): [number, number] {
  let a = 0x811c9dc5, b = 0x9747b28c
  for (let i = 0; i < s.length; i++) { const c = s.charCodeAt(i); a = Math.imul(a ^ c, 0x01000193); b = Math.imul(b + c, 0x5bd1e995); b ^= b >>> 15 }
  return [(a ^ a >>> 13) | 0, b | 0]
}

export class Store {
  kinds: Record<string, (key: string) => any> = {}
  ran: string[] = []                                    // what was recomputed by this command
  /** Goes up whenever a file turns out to have changed since the last command. */
  now = 1
  private fd: number | null = null
  private file: string | null; private version: string
  private end = HEADER                                  // where the next block goes
  private index = { at: 0, room: 0 }; private spare = { at: 0, room: 0 }   // the index in use, and where the next one can go
  private pages = new Map<number, Buffer>()
  private n = 0
  private rows = new Int32Array(WIDTH * 1024)
  private pool = new Int32Array(0)                      // the reads of every fact that was loaded
  private table = new Int32Array(0)                     // open addressing: 1 + the number of a fact
  private ids = new Map<string, number>()
  private keys: (string | undefined)[] = []
  private answers: any[] = []                           // decoded, or undefined
  private texts = new Map<number, string>()             // answers that aren't in the file yet
  private reads = new Map<number, number[]>()           // and what they read
  private running = new Set<number>()
  private frames: Frame[] = []
  private frame = 0
  private seen: number[] = []                           // the last frame that read each fact
  private touched = false
  private placed = 0                                    // how many facts the table has
  private live = 0                                      // bytes of keys and answers in use

  constructor(file: string, version: string) {
    this.file = file === ':memory:' ? null : file; this.version = version
    if (this.file) this.open(this.file)
    this.refresh()
  }

  // ---- the file
  private open(file: string) {
    fs.mkdirSync(path.dirname(file), { recursive: true })
    this.fd = fs.openSync(file, fs.existsSync(file) ? 'r+' : 'w+')
    const h = Buffer.alloc(HEADER); fs.readSync(this.fd, h, 0, HEADER, 0)
    if (h.toString('latin1', 0, 16) !== MAGIC || h.toString('latin1', 16, 32) !== this.version) return
    const [end, at, room, spareAt, spareRoom] = new Int32Array(h.buffer, h.byteOffset + 32, 5)
    this.end = end * 4; this.index = { at, room }; this.spare = { at: spareAt, room: spareRoom }
    const b = this.bytes(at * 4, room * 4), ints = (from: number, n: number) => new Int32Array(b.buffer, b.byteOffset + from * 4, n), [n, pool, table, now, live] = ints(0, 5); let p = 8
    this.n = this.placed = n; this.now = now; this.live = live
    this.rows = ints(p, n * WIDTH); p += n * WIDTH; this.pool = ints(p, pool); p += pool; this.table = ints(p, table)
  }
  private bytes(at: number, n: number): Buffer<ArrayBuffer> { const b = Buffer.allocUnsafeSlow(n); let got = 0; while (got < n) { const k = fs.readSync(this.fd!, b, got, n - got, at + got); if (!k) throw new Error('the store is cut short'); got += k } return b }
  // Places in the file are counted in units of 4 bytes, so that one number reaches 8 GB.
  private string(at: number, n: number): string {
    at *= 4; const page = Math.floor(at / PAGE), from = at - page * PAGE
    if (from + n > PAGE) return this.bytes(at, n).toString()
    let b = this.pages.get(page); if (!b) { b = Buffer.allocUnsafeSlow(PAGE); fs.readSync(this.fd!, b, 0, PAGE, page * PAGE); this.pages.set(page, b) }
    return b.toString('utf8', from, from + n)
  }

  // ---- facts by number
  private find(key: string): number {
    let i = this.ids.get(key); if (i !== undefined) return i
    const [a, b] = keyHash(key), m = this.table.length - 1
    if (m > 0) for (let p = a & m; this.table[p]; p = p + 1 & m) { const k = this.table[p] - 1; if (this.rows[k * WIDTH + HASH_A] === a && this.rows[k * WIDTH + HASH_B] === b) { this.ids.set(key, k); this.keys[k] = key; return k } }
    i = this.n++
    if (this.n * WIDTH > this.rows.length) { const r = new Int32Array(this.rows.length * 2 + WIDTH * 1024); r.set(this.rows); this.rows = r }
    const o = i * WIDTH; this.rows.fill(0, o, o + WIDTH); this.rows[o + HASH_A] = a; this.rows[o + HASH_B] = b
    this.ids.set(key, i); this.keys[i] = key; return i
  }
  private key(i: number): string { return this.keys[i] ??= this.string(this.rows[i * WIDTH + KEY_AT], this.rows[i * WIDTH + KEY_LEN]) }
  private answer(i: number): any {
    const a = this.answers[i]; if (a !== undefined) return a
    return this.answers[i] = JSON.parse(this.textOf(i))
  }
  private textOf(i: number): string { return this.texts.get(i) ?? this.string(this.rows[i * WIDTH + ANSWER_AT], this.rows[i * WIDTH + ANSWER_LEN]) }
  private readsOf(i: number): ArrayLike<number> { return this.reads.get(i) ?? this.pool.subarray(this.rows[i * WIDTH + READS_AT], this.rows[i * WIDTH + READS_AT] + this.rows[i * WIDTH + READS_LEN]) }
  private put0(i: number, value: any, text: string) { this.answers[i] = value; this.texts.set(i, text); this.touched = true }

  // ---- things kept beside the facts, which nothing works out
  meta(k: string): any { const i = this.find('meta ' + k); return this.rows[i * WIDTH + STATE] === NONE ? null : this.answer(i) }
  set(k: string, v: any) { const i = this.find('meta ' + k); this.put0(i, v ?? null, JSON.stringify(v ?? null)); this.rows[i * WIDTH + STATE] = GOOD }
  /** Terms that are too long for a key. A key has the hash, so what it stands for can't change. */
  put(t: any): string {
    const s = JSON.stringify(t), h = hash(s), i = this.find('term ' + h)
    if (this.rows[i * WIDTH + STATE] === NONE) { this.put0(i, t, s); this.rows[i * WIDTH + STATE] = GOOD; this.rows[i * WIDTH + CHANGED] = this.now }
    return h
  }
  term(h: string): any { const i = this.find('term ' + h); if (this.rows[i * WIDTH + STATE] === NONE) throw new Error('no term ' + h); return this.answer(i) }

  /** Looks at the size and time of every file read before. A changed file marks everything that might depend on it. */
  private refresh() {
    const changed: number[] = []
    for (const p of (this.meta('files') ?? []) as string[]) {
      const i = this.find('file ' + p); if (this.rows[i * WIDTH + STATE] === NONE) continue
      const at = fs.statSync(p, { throwIfNoEntry: false }), st = at?.isFile() ? at : null, was = this.answer(i)
      if (st?.size !== was?.size || st?.mtimeMs !== was?.mtime) changed.push(i)
    }
    if (!changed.length) return
    this.now++; this.touched = true
    // Who reads what, turned around.
    const n = this.n, from = new Int32Array(n + 1), r = this.rows
    for (let i = 0; i < n; i++) { const a = r[i * WIDTH + READS_AT], b = a + r[i * WIDTH + READS_LEN]; for (let k = a; k < b; k++) from[Math.abs(this.pool[k])]++ }
    let sum = 0; for (let i = 0; i <= n; i++) { sum += from[i]; from[i] = sum }
    const readers = new Int32Array(sum)
    for (let i = 0; i < n; i++) { const a = r[i * WIDTH + READS_AT], b = a + r[i * WIDTH + READS_LEN]; for (let k = a; k < b; k++) readers[--from[Math.abs(this.pool[k])]] = i }
    for (const i of changed) r[i * WIDTH + STATE] = NONE
    const todo = [...changed]
    while (todo.length) { const i = todo.pop()! + 1; for (let k = from[i], e = i < n ? from[i + 1] : sum; k < e; k++) { const x = readers[k]; if (r[x * WIDTH + STATE] === GOOD) { r[x * WIDTH + STATE] = MAYBE; todo.push(x) } } }
  }

  // ---- asking
  isRunning(kind: string, key: string) { const i = this.ids.get(kind + ' ' + key); return i !== undefined && this.running.has(i) }
  /** Writes down that the fact being worked out read another. One that goes round in a circle has a number below 0. */
  private note(i: number, loop = false) { const f = this.frames.at(-1); if (f && (loop || this.seen[i] !== f.id)) { this.seen[i] = f.id; f.deps.push(loop ? -i - 1 : i + 1) } }
  private ask(key: string): number {
    const i = this.find(key)
    if (this.running.has(i)) { this.note(i, true); throw new Loop(key) }
    try { this.settle(i) } catch (e) { this.note(i, true); throw e }
    this.note(i); return i
  }
  get(kind: string, arg: string): any { return this.answer(this.ask(kind + ' ' + arg)) }
  /** A hash of an answer, without taking the answer apart. */
  hash(kind: string, arg: string): string { return hash(this.textOf(this.ask(kind + ' ' + arg))) }
  /** Has a fact come out the same since then? One that goes round in a circle here hasn't: whoever reads it knows what to do then. */
  private still(i: number, then: number): boolean {
    if (this.running.has(i)) return false
    try { this.settle(i) } catch (e) { if (e instanceof Loop) return false; throw e }
    return this.rows[i * WIDTH + CHANGED] <= then
  }
  private settle(i: number) {
    const o = i * WIDTH, was = this.rows[o + STATE]
    if (was === GOOD) return
    this.running.add(i)
    try {
      if (was === MAYBE) {
        let same = true; const then = this.rows[o + CHECKED], reads = this.readsOf(i)
        for (let k = 0; k < reads.length; k++) if (reads[k] < 0 || !this.still(reads[k] - 1, then)) { same = false; break }
        if (same) { this.rows[o + STATE] = GOOD; this.rows[o + CHECKED] = this.now; this.touched = true; return }
      }
      const key = this.key(i), at = key.indexOf(' '), frame: Frame = { deps: [], id: ++this.frame }
      this.frames.push(frame)
      let value: any
      try { value = this.kinds[key.slice(0, at)](key.slice(at + 1)) } finally { this.frames.pop() }
      value ??= null
      this.ran.push(key)
      const text = JSON.stringify(value), old = this.rows[o + CHANGED] > 0 ? this.textOf(i) : null
      if (text !== old) { this.put0(i, value, text); this.rows[o + CHANGED] = this.now }
      this.reads.set(i, frame.deps); this.touched = true
      this.rows[o + STATE] = GOOD; this.rows[o + CHECKED] = this.now
    } finally { this.running.delete(i) }
  }
  /** Runs something and also returns what it read, so that a result kept in memory can count as read again. */
  track<T>(f: () => T): [T, number[]] {
    const frame: Frame = { deps: [], id: ++this.frame }; this.frames.push(frame)
    try { return [f(), frame.deps] } finally { this.frames.pop(); this.reread(frame.deps) }
  }
  reread(deps: number[]) { if (this.frames.length) for (const d of deps) this.note(Math.abs(d) - 1, d < 0) }
  /** What a fact said before, even while it is redone. It doesn't count as read, so the new answer may not depend on it. */
  old(key: string): any { const i = this.find(key); return this.rows[i * WIDTH + CHANGED] > 0 ? this.answer(i) : null }
  /** Runs something without counting what it reads, for when something already read stands for all of it. */
  quiet<T>(f: () => T): T { this.frames.push({ deps: [], id: ++this.frame }); try { return f() } finally { this.frames.pop() } }
  /** Every fact that is known to hold, with its answer. */
  *all(): Generator<[string, any]> { for (let i = 0; i < this.n; i++) if (this.rows[i * WIDTH + STATE] === GOOD) { const k = this.key(i); if (!k.startsWith('meta ') && !k.startsWith('term ')) yield [k, this.answer(i)] } }

  // ---- saving
  /** Writes what is new, then points the header at it. Stopping anywhere before that leaves the store as it was. */
  save() {
    if (!this.touched || this.fd === null) return
    const files: string[] = this.meta('files') ?? [], had = new Set(files), more = [...this.reads.keys()].map(i => this.keys[i]!).filter(k => k.startsWith('file ') && !had.has(k.slice(5)))
    if (more.length) this.set('files', [...files, ...more.map(k => k.slice(5))].sort())
    const r = this.rows, blocks: Buffer[] = [], start = this.end; let at = start
    const add = (i: number, column: number, b: Buffer) => { const o = i * WIDTH + column, pad = -b.length & 3; this.live += b.length - r[o + 1]; r[o] = at / 4; r[o + 1] = b.length; blocks.push(b); if (pad) blocks.push(ZERO.subarray(0, pad)); at += b.length + pad }
    for (let i = this.n - 1; i >= 0 && !r[i * WIDTH + KEY_LEN]; i--) add(i, KEY_AT, Buffer.from(this.keys[i]!))
    for (const [i, s] of this.texts) add(i, ANSWER_AT, Buffer.from(s))
    let size = 0; for (let i = 0; i < this.n; i++) size += this.reads.get(i)?.length ?? r[i * WIDTH + READS_LEN]
    const pool = new Int32Array(size); let p = 0
    for (let i = 0; i < this.n; i++) { const d = this.readsOf(i); pool.set(d, p); r[i * WIDTH + READS_AT] = p; r[i * WIDTH + READS_LEN] = d.length; p += d.length }
    if (this.table.length < this.n * 2) {
      let n = 1024; while (n < this.n * 3) n *= 2
      this.table = new Int32Array(n); this.placed = 0
    }
    for (const t = this.table, m = t.length - 1; this.placed < this.n; this.placed++) { let q = r[this.placed * WIDTH + HASH_A] & m; while (t[q]) q = q + 1 & m; t[q] = this.placed + 1 }
    const head = new Int32Array(8); head.set([this.n, pool.length, this.table.length, this.now, this.live])
    const index = [head, r.subarray(0, this.n * WIDTH), pool, this.table].map(a => Buffer.from(a.buffer, a.byteOffset, a.byteLength)), need = index.reduce((n, b) => n + b.length, 0) / 4
    this.pool = pool; this.reads.clear(); this.texts.clear(); this.touched = false
    let to = this.spare
    if (to.room < need) { to = { at: at / 4, room: need + (need >> 2) }; blocks.push(...index); at += to.room * 4 } else writeAll(this.fd, index, to.at * 4)
    if (blocks.length) { writeAll(this.fd, blocks, start); fs.ftruncateSync(this.fd, at) }
    for (let q = Math.floor(start / PAGE); q * PAGE < at && this.pages.size; q++) this.pages.delete(q)
    this.spare = this.index; this.index = to; this.end = at
    const h = Buffer.alloc(HEADER); h.write(MAGIC, 0, 'latin1'); h.write(this.version, 16, 'latin1'); [this.end / 4, to.at, to.room, this.spare.at, this.spare.room].forEach((x, i) => h.writeInt32LE(x, 32 + i * 4))
    fs.writeSync(this.fd, h, 0, HEADER, 0)
    if (this.end > 4 * this.live + (1 << 25)) this.tidy()
  }
  /** Leaves out the answers that were replaced, by writing everything to another file, which then takes this one's place. */
  private tidy() {
    const fd = fs.openSync(this.file + '.new', 'w+')
    for (let i = 0; i < this.n; i++) { this.key(i); this.texts.set(i, this.textOf(i)) }
    for (let i = 0; i < this.n; i++) this.rows[i * WIDTH + KEY_LEN] = this.rows[i * WIDTH + ANSWER_LEN] = 0
    fs.closeSync(this.fd!); this.fd = fd; this.pages.clear(); this.end = HEADER; this.live = 0; this.index = { at: 0, room: 0 }; this.spare = { at: 0, room: 0 }; this.touched = true
    this.save(); fs.renameSync(this.file + '.new', this.file!)
  }
  close() { if (this.fd !== null) fs.closeSync(this.fd); this.fd = null }
}
const ZERO = Buffer.alloc(4)
function writeAll(fd: number, blocks: Buffer[], at: number) { const b = Buffer.concat(blocks); let done = 0; while (done < b.length) done += fs.writeSync(fd, b, done, b.length - done, at + done) }
export class Loop extends Error { key: string; constructor(key: string) { super('loop'); this.key = key } }
