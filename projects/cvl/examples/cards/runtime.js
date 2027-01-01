'use strict'
// Plays a card game that cards-js.cvl compiled: the cards on the table, a small machine that runs the steps of the rules,
// and computer players for any game.
//
// Everything that has happened is plain data, so the whole game can be copied at any moment. That is how the computer
// players try out what they could do, and how several players can choose at once.
//
// A step can ask a player something while it works out its values. It is then stopped, and started again with the answers
// so far. That is safe because a step works out all of its values before it changes anything.
const Cards = (() => {
  const SYMBOLS = { clubs: '\u2663', diamonds: '\u2666', hearts: '\u2665', spades: '\u2660' }
  const SHORT = { ace: 'A', king: 'K', queen: 'Q', jack: 'J' }
  const plural = (n, word) => n === 1 ? word : word + 's'
  const they = text => { // draw a card -> draws a card
    const [verb, ...rest] = text.split(' ')
    return [/(s|sh|ch|x)$/.test(verb) ? verb + 'es' : /[^aeiou]y$/.test(verb) ? verb.slice(0, -1) + 'ies' : verb + 's', ...rest].join(' ')
  }
  const cardName = c => c.suit === null ? c.rank : SYMBOLS[c.suit] ? (SHORT[c.rank] ?? c.rank) + SYMBOLS[c.suit] : `${c.suit} ${c.rank}`
  const last = list => list.length ? list[list.length - 1] : null
  const copyOf = list => list.slice()

  // Who has seen a card: everyone, or a list of player numbers.
  const ALL = 'all', NOBODY = Object.freeze([])
  const together = (a, b) => a === ALL || b === ALL ? ALL : [...new Set([...a, ...b])]

  class Broken extends Error {} // the rules say something is always there, but it wasn't
  class Asking { constructor(player, choice) { this.player = player; this.choice = choice } }
  class Pausing { constructor(why) { this.why = why } }

  // ---- the deck
  const RANKS = ['ace', '2', '3', '4', '5', '6', '7', '8', '9', '10', 'jack', 'queen', 'king']
  const suited = (ranks, suits) => suits.flatMap(suit => ranks.map(rank => ({ rank, suit })))
  function makeDeck([kind, a, b, c], players) {
    switch (kind) {
      case 'standard': return suited(RANKS, Object.keys(SYMBOLS))
      case 'suited': return suited(a, b)
      case 'plain': return a.map(rank => ({ rank, suit: null }))
      case 'both': return [...makeDeck(a, players), ...makeDeck(b, players)]
      case 'copies': return Array.from({ length: b }, () => makeDeck(a, players)).flat()
      case 'forEvery': return makeDeck(['copies', a, Math.ceil(players / b)], players)
      case 'without': { const cards = makeDeck(a, players), i = cards.findIndex(x => x.rank === b && x.suit === c); return cards.filter((_, k) => k !== i) }
    }
    throw new Error(`there is no deck called ${kind}`)
  }

  class Game {
    constructor(rules, options = {}) {
      this.rules = rules; this.table = rules.table; this.strict = !!options.strict; this.viewer = options.viewer ?? -1
      this.log = []; this.paused = false; this.trying = !!options.like
      if (options.like) {
        for (const k of ['players_', 'piles', 'places', 'cards_', 'values', 'box', 'suits_', 'ranks_']) this[k] = options.like[k]
        this.state = Game.copy(options.like.state)
        return
      }
      const n = options.players ?? this.table.players[2]
      this.players_ = Array.from({ length: n }, (_, i) => Object.freeze({ index: i, name: options.names?.[i] ?? `Player ${i + 1}`, isPlayer: true }))
      this.cards_ = makeDeck(this.table.deck, n).map((c, id) => Object.freeze({ id, ...c }))
      this.suits_ = [...new Set(this.cards_.map(c => c.suit))].filter(s => s !== null)
      this.values = { jack: 11, queen: 12, king: 13, ace: this.table.acesHigh ? 14 : 1 }
      let next = 20
      for (const c of this.cards_) this.values[c.rank] ??= /^\d+$/.test(c.rank) ? +c.rank : next++
      this.ranks_ = Object.keys(this.values).sort((a, b) => this.values[a] - this.values[b])
      this.piles = []; this.places = {}
      const pile = (place, owner, number) => {
        const p = Object.freeze({ name: place.name, facing: place.facing, spread: !!place.spread, slot: !!place.slot, number, owner, index: this.piles.length, isPile: true })
        this.piles.push(p); return p
      }
      const make = (place, owner) => place.type ? Object.freeze({ isState: true, name: place.name, owner })
        : place.count ? Array.from({ length: place.count }, (_, i) => pile(place, owner, i + 1)) : pile(place, owner, null)
      for (const p of this.table.places) this.places[p.name] = p.each ? this.players_.map(x => make(p, x)) : make(p, null)
      this.box = pile({ name: 'box', facing: 'faceDown' }, null, null) // where the cards are until the rules put them somewhere
      const seed = options.seed ?? Math.random() * 2 ** 32
      this.state = {
        random: seed >>> 0, piles: this.piles.map(() => []), at: this.cards_.map(() => this.box.index), shown: this.cards_.map(() => false), known: this.cards_.map(() => NOBODY),
        values: {}, over: false, winners: [], stuck: false, long: false, rounds: 1, turn: -1, work: 0, quiet: 0, asked: 0,
        thread: thread([{ L: {}, to: null, lists: [{ steps: rules.play.steps, at: 0 }] }]),
      }
      this.state.piles[this.box.index] = copyOf(this.cards_)
      for (const p of this.table.places) if (p.type) this.state.values[p.name] = p.each ? this.players_.map(() => p.start) : p.start
    }
    static copy(s) {
      const copyThread = t => ({ ...t, frames: t.frames.map(f => ({ ...f, L: { ...f.L }, lists: f.lists.map(l => ({ ...l })) })), branches: t.branches && t.branches.map(copyThread) })
      const values = {}
      for (const k in s.values) values[k] = Array.isArray(s.values[k]) ? copyOf(s.values[k]) : s.values[k]
      return { ...s, piles: s.piles.map(copyOf), at: copyOf(s.at), shown: copyOf(s.shown), known: copyOf(s.known), winners: copyOf(s.winners), values, thread: copyThread(s.thread) }
    }
    chance() {
      let t = (this.state.random = (this.state.random + 0x6D2B79F5) >>> 0)
      t = Math.imul(t ^ (t >>> 15), t | 1); t ^= t + Math.imul(t ^ (t >>> 7), t | 61)
      return ((t ^ (t >>> 14)) >>> 0) / 4294967296
    }

    // ---- running the rules
    // next() works up to the next thing worth showing, or the next question, which answer() replies to. When several
    // players choose at once, nothing happens until all of them have answered.
    next() {
      const s = this.state, size = Math.max(1, this.players_.length / 10)
      for (;;) {
        if (s.over) return { type: 'over' }
        const leaves = []; const walk = t => { if (t.branches) t.branches.forEach(walk); else if (t.frames.length) leaves.push(t) }
        walk(s.thread)
        if (!leaves.length) { if (!this.join(s.thread)) this.finish([]); continue }
        const ready = leaves.find(t => !t.question)
        if (ready) {
          if (++s.work > 20000 * size) { this.stop(); continue }
          const logged = this.log.length, pause = this.attempt(ready)
          if (pause) return pause
          if (this.log.length > logged) return { type: 'step' }
          continue
        }
        const open = leaves.find(t => !t.answer)
        if (open) {
          this.asking = open; s.turn = open.question.player.index; s.work = 0
          if (++s.quiet > 80 * this.players_.length) { this.stop(); continue }
          if (++s.asked > 12000 * size) { this.stop(true); continue }
          return { type: 'ask', ...open.question }
        }
        for (const t of leaves) this.settle(t)
      }
    }
    answer(a) { this.asking.answer = a }
    *play() { for (;;) { const e = this.next(), a = yield e; if (e.type === 'ask') this.answer(a); if (e.type === 'over') return } }
    attempt(t) { // a broken promise is a mistake in the rules. Tests report it; a real game says so and stops
      const random = this.state.random
      this.answers = t.answers; this.used = 0
      try { this.step(t); return null } catch (e) {
        if (e instanceof Asking) { this.state.random = random; t.question = { player: e.player, choices: [e.choice], options: null }; return null }
        if (e instanceof Pausing) { this.state.random = random; return { type: 'pause', why: e.why } }
        if (!(e instanceof Broken) || this.strict) throw e
        this.note({ type: 'say', text: `Play stops here: ${e.message}.` }); this.state.stuck = true; this.finish([]); return null
      }
    }
    join(t) { // all the branches are done: go on after them
      let did = false
      const walk = t => { if (!t.branches) return !t.frames.length; if (t.branches.map(walk).every(Boolean)) { t.branches = null; did = true } return false }
      walk(t); return did
    }
    step(t) {
      const f = last(t.frames), list = last(f.lists)
      if (!list) { t.frames.pop(); return }
      if (list.at >= list.steps.length) { if (!this.again(list, f.L)) f.lists.pop(); return }
      const s = list.steps[list.at], L = f.L, kind = this.label = s
      const then = steps => { done(); f.lists.push({ steps, at: 0 }) }, done = () => { list.at++; t.answers = [] }
      if (s.let) { const v = s.let(this, L); done(); L[s.to] = v }
      else if (s.do && !s.exit && !s.until && !s.times && !s.each && !s.around && !s.atOnce) { s.do(this, L); done(); this.paused = false }
      else if (s.call) {
        const d = s.call(), xs = s.with(this, L), v = d.value ? this.call(d, xs) : undefined
        done()
        if (d.value) { if (s.to) L[s.to] = v } else {
          if (t.frames.length > 300) throw new Error(`${d.name} keeps calling itself`)
          t.frames.push({ L: named(d, xs), to: s.to ?? null, lists: [{ steps: d.steps, at: 0 }] })
        }
      }
      else if (s.give) { const v = s.give(this, L); t.answers = []; t.frames.pop(); if (f.to) last(t.frames).L[f.to] = v }
      else if (s.exit) { done(); f.lists.push({ steps: s.do, at: 0, label: s.exit }) }
      else if (s.leave) { while (f.lists.length && last(f.lists).label !== s.leave) f.lists.pop(); if (!f.lists.length) throw new Error('this leaves something that it is not in'); f.lists.pop(); t.answers = [] }
      else if (s.cases) { const c = s.cases.find(c => c[0](this, L)); then(c ? c[1] : s.else) }
      else if (s.given) { const v = s.given(this, L); if (v === null) then(s.else); else { then(s.then); L[s.to] = v } }
      else if (s.each || s.around) {
        const items = this.list((s.each ?? s.around)(this, L)); done()
        if (items.length) { L[s.to] = items[0]; f.lists.push({ steps: s.do, at: 0, items, i: 0, to: s.to, around: !!s.around }) }
      }
      else if (s.atOnce) {
        const all = this.list(s.atOnce(this, L)); done()
        if (all.length) t.branches = all.map(p => thread([{ L: { ...L, [s.to]: p }, to: null, lists: [{ steps: s.do, at: 0 }] }]))
      }
      else if (s.repeat) { done(); f.lists.push({ steps: s.repeat, at: 0, around: true }) }
      else if (s.until) { done(); f.lists.push({ steps: s.do, at: s.do.length, until: s.until }) }
      else if (s.times) { const left = s.times(this, L); done(); f.lists.push({ steps: s.do, at: s.do.length, left }) }
      else if (s.choose) {
        const player = s.choose(this, L), choices = s.options.map((o, i) => this.offer(o, i, L)).filter(Boolean)
        if (choices.length) t.question = { player, choices, options: s.options }; else then(s.or)
      }
      else if (s.win) this.finish(this.list(s.win(this, L)))
      else throw new Error(`there is no step like ${Object.keys(kind)}`)
    }
    again(list, L) { // is there another time around?
      if (list.until) { if (list.until(this, L)) return false }
      else if (list.left !== undefined) { if (list.left-- <= 0) return false }
      else if (list.items) { if (++list.i >= list.items.length) { if (!list.around) return false; list.i = 0 } L[list.to] = list.items[list.i] }
      else if (!list.around) return false
      list.at = 0; return true
    }
    // What a player is offered for an option, or null if they can't do it. If its first step is to pick something, that
    // is offered right away, so that a card can be played by choosing it.
    offer(o, i, L) {
      if (o.when) return o.when(this, L) ? { type: 'act', label: o.label, option: i } : null
      const random = this.state.random, answers = this.answers
      this.answers = []; this.used = 0; this.label = {}
      try { const v = o.thing(this, L); return v === null ? null : { type: 'act', label: o.label, option: i, pile: v.rank !== undefined ? this.pileOf(v) : null } }
      catch (e) { if (!(e instanceof Asking)) throw e; return { ...e.choice, label: o.label, option: i } }
      finally { this.state.random = random; this.answers = answers; this.used = 0 }
    }
    settle(t) { // put an answer where the rules expect it
      const { player, choices, options } = t.question, a = t.answer, choice = choices[a.choice], f = last(t.frames), list = last(f.lists)
      const value = a.cards ? choice.one ? a.cards[0] : a.cards : a.value
      t.question = t.answer = null
      if (!options) { t.answers = [...t.answers, value]; this.told(player, choice, value); return }
      const o = options[choice.option]; list.at++
      if (o.when) f.lists.push({ steps: o.then, at: 0 }); else f.lists.push({ steps: [{ given: o.thing, to: o.to, then: o.then, else: [] }], at: 0 })
      if (choice.type === 'act') this.note({ type: 'does', player: player.index, text: o.label, unlessMoved: true })
      else { t.answers = [value]; this.told(player, choice, value) }
    }
    told(player, choice, value) { if (choice.type === 'value' && choice.kind !== 'pile' && !choice.kept) this.note({ type: 'does', player: player.index, text: `choose ${this.show(value)}` }) }
    finish(winners) { this.state.over = true; this.state.winners = winners.map(p => p.index) }
    stop(long = false) {
      this.state.stuck = true; this.state.long = long
      this.note({ type: 'say', text: long ? 'This game has gone on for thousands of choices, so play stops here.' : 'Nobody can move, so play stops here.' }); this.finish([])
    }
    // Calls a function that only works something out.
    call(d, xs) { if (!d.value) throw new Error(`${d.name} does things, so it has to be a step of its own`); return d.value(this, named(d, xs)) }

    // ---- asking
    ask(player, choice) {
      if (choice === null) return null
      if (this.used < this.answers.length) return this.answers[this.used++]
      if (choice.type === 'value' && choice.values.length === 1) return choice.values[0]
      const place = this.label.place && this.table.places.find(p => p.name === this.label.place), thing = place && `${place.each ? 'your' : 'the'} ${place.name}`
      const what = choice.type === 'value' ? `a ${choice.kind}` : choice.one ? 'a card' : choice.least === choice.most ? `${choice.least} ${plural(choice.least, 'card')}` : choice.least ? `${choice.least} or more cards` : `up to ${choice.most} cards`
      const label = this.label.title ? `choose ${this.label.title}` : !place ? `choose ${what}` : place.type || place.slot ? `choose ${thing}` : `choose ${what} to put into ${thing}`
      throw new Asking(player, { ...choice, label, kept: !!place?.type && place.each })
    }
    pick(player, group) {
      const values = this.list(group); if (!values.length) return null
      const x = values[0]
      if (x.rank !== undefined) return this.ask(player, { type: 'cards', cards: values, least: 1, most: 1, one: true, test: null })
      return this.ask(player, { type: 'value', values, kind: x.isPlayer ? 'player' : x.isPile ? 'pile' : typeof x === 'number' ? 'number' : this.suits_.includes(x) ? 'suit' : 'rank' })
    }
    pickSome(player, group, least, most, test) {
      const choice = { type: 'cards', cards: this.list(group), least, most: Math.min(most, this.count(group)), one: false, test }
      if (!possible(choice)) return null
      return choice.cards.length ? this.ask(player, choice) : []
    }

    // ---- groups
    list(x) { return Array.isArray(x) ? x : x.isPile ? copyOf(this.state.piles[x.index]) : [x] }
    count(x) { return x.isPile ? this.state.piles[x.index].length : x.length }
    where(x, test) { return this.list(x).filter(a => test(a)) }
    any(x, test) { return this.list(x).some(a => test(a)) }
    every(x, test) { return this.list(x).every(a => test(a)) }
    sum(x, of) { return this.list(x).reduce((n, a) => n + of(a), 0) }
    extreme(x, of) { const all = this.list(x), v = all.map(a => of(a)), best = Math.max(...v); return all.filter((_, i) => v[i] === best) }
    withMost(x, of) { return this.extreme(x, of) }
    withLeast(x, of) { return this.extreme(x, a => -of(a)) }
    only(x) { const all = this.list(x); return all.length === 1 ? all[0] : null }
    first(x) { return this.list(x)[0] ?? null }
    random(x) { const all = this.list(x); return all.length ? all[Math.floor(this.chance() * all.length)] : null }
    numbers(a, b) { return Array.from({ length: Math.max(0, b - a + 1) }, (_, i) => a + i) }
    surely(x) { if (x === null) throw new Broken('something that is always there was missing'); return x }

    // ---- cards
    rank(c) { return c.rank }
    suit(c) { return c.suit }
    value(c) { return this.values[c.rank] }
    is(c, rank, suit) { return c.rank === rank && c.suit === suit }
    isFace(c) { return c.rank === 'jack' || c.rank === 'queen' || c.rank === 'king' }
    top(x) { return last(this.list(x)) }
    card(x) { const c = this.top(x); if (!c) throw new Broken(`there was no card in ${x.isPile ? this.pileName(x, null) : 'a group of cards'}`); return c }
    except(x, c) { return this.list(x).filter(a => a !== c) }
    with(x, c) { return [...this.list(x), c] }
    take(x, n) { return n > 0 ? this.list(x).slice(-n) : [] }
    sameRank(x) { const cs = this.list(x); return cs.every(c => c.rank === cs[0].rank) }
    sameSuit(x) { const cs = this.list(x); return cs.every(c => c.suit === cs[0].suit) }
    inOrder(x) { const v = this.list(x).map(c => this.value(c)).sort((a, b) => a - b); return v.every((n, i) => !i || n === v[i - 1] + 1) }
    ranks(x) { return [...new Set(this.list(x).map(c => c.rank))].sort((a, b) => this.values[a] - this.values[b]) }
    pokerValue(x) { return poker(this.list(x).map(c => [this.value(c) === 1 ? 14 : this.value(c), c.suit])) }
    cards(piles) { return this.list(piles).flatMap(p => this.list(p)) }
    tops(piles) { return this.list(piles).map(p => this.top(p)).filter(Boolean) }
    deck() { return this.list(this.box) }
    suits() { return this.suits_ }

    // ---- players and places
    players() { return this.players_ }
    next_(p, by) { const n = this.players_.length; return this.players_[(p.index + by + n) % n] }
    nextPlayer(p) { return this.next_(p, 1) }
    previousPlayer(p) { return this.next_(p, -1) }
    from(x, starter) { const n = this.players_.length, far = p => (p.index - starter.index + n) % n; return copyOf(this.list(x)).sort((a, b) => far(a) - far(b)) }
    place(name) { return this.places[name] }
    of(each, p) { return each[p.index] }
    all(each, owners) { return this.list(owners).flatMap(p => each[p.index]) }
    read(s) { const v = this.state.values[s.name]; return s.owner ? v[s.owner.index] : v }
    assign(s, v) {
      const was = this.read(s); this.state.quiet = 0
      if (!s.owner) { this.state.values[s.name] = v; return }
      this.state.values[s.name][s.owner.index] = v
      if (typeof v === 'boolean') return
      const by = v - was, one = s.name.replace(/s$/, '')
      if (s.name === 'score') { if (by) this.note({ type: 'does', player: s.owner.index, text: by > 0 ? `score ${by} ${plural(by, 'point')}` : `lose ${-by} ${plural(-by, 'point')}` }) }
      else if (one !== s.name) { if (by && v !== this.startOf(s)) this.note({ type: 'does', player: s.owner.index, text: `${by > 0 ? 'get' : 'lose'} ${Math.abs(by)} ${Math.abs(by) === 1 ? one : s.name}` }) }
      else if (v !== this.startOf(s) || this.label.place === s.name && this.answers.length) this.note({ type: 'owns', player: s.owner.index, text: `${s.name}: ${v}` })
    }
    startOf(s) { return this.table.places.find(p => p.name === s.name).start }

    // ---- moving cards
    pileOf(c) { return this.piles[this.state.at[c.id]] }
    visible(c, i) { const p = this.pileOf(c); return this.state.shown[c.id] || p.facing === 'faceUp' || p.facing === 'private' && p.owner.index === i }
    knows(c, i) { const k = this.state.known[c.id]; return k === ALL || k.includes(i) }
    seenBy(c) { const p = this.pileOf(c); return this.state.shown[c.id] || p.facing === 'faceUp' ? ALL : p.facing === 'private' ? [p.owner.index] : NOBODY }
    put(c, to) {
      const s = this.state, before = this.seenBy(c), from = s.piles[s.at[c.id]]
      from.splice(from.lastIndexOf(c), 1); s.piles[to.index].push(c); s.at[c.id] = to.index; s.shown[c.id] = false
      s.known[c.id] = together(together(s.known[c.id], before), this.seenBy(c))
    }
    move(what, to) {
      const cards = this.list(what); if (!cards.length) return
      if (!this.trying && !this.paused && cards.length > 1 && cards.every(c => this.pileOf(c).facing === 'faceUp')) { this.paused = true; throw new Pausing('look') } // let people see them before they are cleared away
      const from = this.pileOf(cards[0]), same = cards.every(c => this.pileOf(c) === from), seen = cards.map(c => this.visible(c, this.viewer))
      for (const c of cards) this.put(c, to)
      this.state.quiet = 0
      if (!this.trying) this.note({ type: 'move', count: cards.length, cards: cards.every((c, i) => seen[i] || this.visible(c, this.viewer)) ? cards : null, from: same ? from : null, to, by: this.state.turn })
    }
    shuffle(pile) {
      const a = this.state.piles[pile.index]
      for (let i = a.length - 1; i > 0; i--) { const j = Math.floor(this.chance() * (i + 1)); [a[i], a[j]] = [a[j], a[i]] }
      for (const c of a) this.state.known[c.id] = this.seenBy(c)
    }
    gather(to) {
      const s = this.state
      if (this.cards_.some(c => this.pileOf(c) !== to && this.pileOf(c) !== this.box)) {
        if (!this.paused) { this.paused = true; s.rounds++; throw new Pausing('round') }
        this.note({ type: 'round' })
      }
      s.piles = s.piles.map(() => []); s.piles[to.index] = copyOf(this.cards_); s.at = this.cards_.map(() => to.index)
      s.shown = this.cards_.map(() => false); s.known = this.cards_.map(c => this.seenBy(c))
    }
    deal(from, to, n) { // one card at a time for each pile in turn
      const cards = this.list(from), piles = this.list(to)
      if (n !== Infinity && cards.length < n * piles.length) throw new Broken(`dealing takes ${n * piles.length} cards, and there were only ${cards.length}`)
      const most = Math.min(cards.length, n * piles.length)
      for (let i = 0; piles.length && i < most; i++) this.put(cards.pop(), piles[i % piles.length])
      this.state.quiet = 0
      if (most && piles.length) this.note({ type: 'dealt', count: Math.ceil(most / piles.length), to: piles[0].number ? 'pile' : 'player' })
    }
    dealOut(from, to) { this.deal(from, to, Infinity) }
    reveal(what) { const cards = this.list(what); for (const c of cards) { this.state.shown[c.id] = true; this.state.known[c.id] = ALL } if (cards.length) this.note({ type: 'reveal', cards }) }
    say(p, text) { this.note({ type: 'speech', player: p.index, text }) }

    // ---- what happened, in words
    note(e) {
      if (this.trying) return
      const before = last(this.log)
      if (before?.unlessMoved && e.type === 'move') this.log.pop() // the move says it already
      this.log.push(e)
    }
    show(v) { return v === null ? 'none' : v.isPlayer ? v.index === this.viewer ? 'you' : v.name : v.isPile ? `${v.name} ${v.number}` : v.rank !== undefined ? cardName(v) : SYMBOLS[v] ? `${SYMBOLS[v]} ${v}` : String(v) }
    pileName(p, by) {
      const name = p.number ? `${p.name} ${p.number}` : p.name
      return !p.owner ? `the ${name}` : p.owner.index === this.viewer ? `your ${name}` : p.owner.index === by ? `their ${name}` : `${p.owner.name}'s ${name}`
    }
    text(e) {
      const does = (i, what) => i === this.viewer ? `You ${what}` : `${this.players_[i].name} ${they(what)}`, whose = i => i === this.viewer ? 'Your' : `${this.players_[i].name}'s`
      switch (e.type) {
        case 'round': return 'New round'
        case 'say': return e.text
        case 'speech': return `${e.player === this.viewer ? 'You' : this.players_[e.player].name}: \u201c${e.text}\u201d`
        case 'does': return does(e.player, e.text)
        case 'owns': return `${whose(e.player)} ${e.text}`
        case 'dealt': return `${e.count} ${plural(e.count, 'card')} dealt to each ${e.to}`
        case 'reveal': return `Revealed: ${e.cards.map(cardName).join(' ')}`
        case 'move': {
          const what = e.cards && e.count <= 6 ? e.cards.map(cardName).join(' ') : `${e.count === 1 ? 'a' : e.count} ${plural(e.count, 'card')}`, a = e.from?.owner, b = e.to.owner, me = p => p.index === this.viewer ? 'you' : p.name
          if (a && a === b) return does(a.index, e.to.slot ? `play ${what}` : `put ${what} into ${this.pileName(e.to, a.index)}`)
          if (a && b) return b.index === e.by ? does(b.index, `take ${what} from ${me(a)}`) : does(a.index, `give ${what} to ${me(b)}`)
          if (a) return does(a.index, e.to.facing === 'faceUp' ? `play ${what}` : `put ${what} onto ${this.pileName(e.to, null)}`)
          if (b) return does(b.index, e.from?.facing === 'faceDown' && b.index === e.by ? `draw ${what}` : `get ${what}`)
          return `${what[0].toUpperCase() + what.slice(1)} ${e.count === 1 ? 'goes' : 'go'} onto ${this.pileName(e.to, null)}`
        }
      }
      return ''
    }
  }
  const thread = frames => ({ frames, branches: null, question: null, answer: null, answers: [] })
  const named = (d, xs) => Object.fromEntries(d.parameters.map((p, i) => [p, xs[i]]))

  // How good the best five of these cards are, as one number.
  function poker(cards) {
    if (cards.length > 5) return Math.max(...cards.map((_, i) => poker(cards.filter((_, k) => k !== i))))
    const v = cards.map(c => c[0]).sort((a, b) => b - a), n = {}; for (const x of v) n[x] = (n[x] ?? 0) + 1
    const kinds = Object.keys(n).map(Number).sort((a, b) => n[b] - n[a] || b - a), c = kinds.map(x => n[x]), five = cards.length === 5
    const flush = five && cards.every(x => x[1] === cards[0][1]), low = five && v.join() === '14,5,4,3,2', straight = low || five && kinds.length === 5 && v[0] - v[4] === 4
    const hand = straight && flush ? 8 : c[0] === 4 ? 7 : c[0] === 3 && c[1] === 2 ? 6 : flush ? 5 : straight ? 4 : c[0] === 3 ? 3 : c[0] === 2 && c[1] === 2 ? 2 : c[0] === 2 ? 1 : 0
    return (straight ? [low ? 5 : v[0], 0, 0, 0, 0] : [0, 1, 2, 3, 4].map(i => kinds[i] ?? 0)).reduce((a, x) => a * 15 + x, hand)
  }

  // ---- what can be chosen
  function* combinations(cards, k, from = 0, got = []) {
    if (got.length === k) { yield copyOf(got); return }
    for (let i = from; i <= cards.length - (k - got.length); i++) { got.push(cards[i]); yield* combinations(cards, k, i + 1, got); got.pop() }
  }
  // Every selection that is allowed: the smallest and largest first, because that is where a test usually passes. At most
  // 40,000 selections are tried.
  function* selections(c, cards = c.cards) {
    let left = 40000
    for (let least = c.least, most = Math.min(c.most, cards.length), low = true; least <= most; low = !low) for (const s of combinations(cards, low ? least++ : most--)) {
      if (c.test && s.length) { if (left-- <= 0) return; if (!c.test(s)) continue }
      yield s
    }
  }
  const possible = c => c.type === 'act' || (c.type === 'value' ? c.values.length > 0 : c.least === 0 || c.most >= c.least && c.cards.length >= c.least && (!c.test || !selections(c).next().done))
  const valid = (c, cards) => c.type === 'cards' && cards.length >= c.least && cards.length <= c.most && cards.every(x => c.cards.includes(x)) && (!c.test || !cards.length || c.test(cards))
  function moves(choices, most = 400) {
    const all = []
    choices.forEach((c, choice) => {
      if (c.type === 'act') all.push({ choice }); else if (c.type === 'value') for (const value of c.values) all.push({ choice, value })
      else { let n = 0; for (const cards of selections(c)) { all.push({ choice, cards }); if (++n >= most) break } }
    })
    return all
  }
  function mixed(list, chance) { const a = copyOf(list); for (let i = a.length - 1; i > 0; i--) { const j = Math.floor(chance() * (i + 1)); [a[i], a[j]] = [a[j], a[i]] } return a }
  function randomMove(choices, chance) {
    const weights = choices.map(c => c.type === 'cards' ? Math.min(c.cards.length, 4) : 1), one = list => list[Math.floor(chance() * list.length)] // lean towards playing cards
    let t = chance() * weights.reduce((a, b) => a + b, 0), choice = 0
    for (; choice < weights.length - 1 && t >= weights[choice]; choice++) t -= weights[choice]
    const c = choices[choice]
    if (c.type === 'act') return { choice }
    if (c.type === 'value') return { choice, value: one(c.values) }
    if (c.one) return { choice, cards: [one(c.cards)] }
    const cards = mixed(c.cards, chance)
    if (!c.test) return { choice, cards: cards.slice(0, c.least + Math.floor(chance() * (Math.min(c.most, cards.length) - c.least + 1))) }
    const some = []; for (const s of selections(c, cards)) { some.push(s); if (some.length > 30) break }
    return { choice, cards: one(some) }
  }

  // ---- the computer player: guess the hidden cards, play the rest at random many times, and keep the best move
  function worth(g, i) {
    const s = g.state, n = g.players_.length, measure = g.rules.measure
    if (s.over && s.winners.length && !s.stuck) { if (s.winners.includes(i)) return 1 / Math.sqrt(s.winners.length); if (!measure) return 0 }
    if (!measure) return s.over ? 0 : .5
    const v = g.players_.map(p => measure(g, p)), others = n > 1 ? (v.reduce((a, b) => a + b, 0) - v[i]) / (n - 1) : 0
    return Math.max(0, Math.min(.98, .5 + .45 * Math.tanh((v[i] - others) / 25)))
  }
  function guess(g, i) { // deal out again everything this player can't know
    const s = g.state, spots = [], cards = []
    s.piles.forEach((pile, p) => pile.forEach((c, k) => { if (!g.knows(c, i) && !g.visible(c, i)) { spots.push([p, k]); cards.push(c) } }))
    const dealt = mixed(cards, Math.random), now = new Map()
    spots.forEach(([p, k], n) => { now.set(cards[n], dealt[n]); s.piles[p][k] = dealt[n]; s.at[dealt[n].id] = p })
    const fix = x => Array.isArray(x) ? x.map(fix) : now.get(x) ?? x
    const walk = t => {
      t.answers = fix(t.answers)
      for (const f of t.frames) { for (const k in f.L) f.L[k] = fix(f.L[k]); for (const l of f.lists) if (l.items) l.items = fix(l.items) }
      if (t.answer !== 'mine') t.question = t.answer = null // forget what the others have chosen in secret, and ask them again
      t.branches?.forEach(walk)
    }
    walk(s.thread)
  }
  function playOut(live, i, move, end) { // at random. When time runs short, judge it by how it stands
    const g = new Game(live.rules, { like: live })
    let mine; const find = (a, b) => { if (a === live.asking) mine = b; a.branches?.forEach((x, n) => find(x, b.branches[n])) }
    find(live.state.thread, g.state.thread)
    const spots = move.cards?.map(c => g.visible(c, i) ? null : [g.state.at[c.id], g.state.piles[g.state.at[c.id]].indexOf(c)]) // a hidden card is chosen by where it is, never by what it is
    mine.answer = 'mine'; guess(g, i)
    mine.answer = spots ? { ...move, cards: move.cards.map((c, k) => spots[k] ? g.state.piles[spots[k][0]][spots[k][1]] : c) } : move
    g.state.random = Math.floor(Math.random() * 2 ** 32); g.state.quiet = 0
    const rounds = g.state.rounds
    for (let n = 0; n < 700;) {
      const e = g.next()
      if (e.type === 'over' || g.state.rounds !== rounds) break
      if (e.type === 'ask') { if (Date.now() > end) break; n++; g.answer(randomMove(e.choices, Math.random)) }
    }
    return worth(g, i)
  }
  function think(live, ask, ms = 120) {
    const i = ask.player.index, tried = {}
    let all = moves(ask.choices); if (all.length === 1) return all[0]
    if (all.length > 40) all = mixed(all, Math.random).slice(0, 40)
    all = all.filter(m => { // face-down cards all look alike, so try one from each pile
      if (m.cards?.length !== 1 || live.visible(m.cards[0], i) || live.knows(m.cards[0], i)) return true
      const k = `${m.choice}:${live.state.at[m.cards[0].id]}`; return tried[k] ? false : (tried[k] = true)
    })
    const options = all.map(move => ({ move, n: 0, sum: 0 })), start = Date.now(); let n = 0
    const attempt = (o, end) => { o.sum += playOut(live, i, o.move, end); o.n++; n++ }
    for (const o of options) attempt(o, Date.now() + Math.max(4, 3 * ms / options.length))
    while (Date.now() - start < ms && n < 3000) {
      const hope = o => o.sum / o.n + .5 * Math.sqrt(Math.log(n) / o.n)
      attempt(options.reduce((a, b) => hope(b) > hope(a) ? b : a), start + 3 * ms)
    }
    return options.reduce((a, b) => b.sum / b.n > a.sum / a.n ? b : a).move
  }

  // What the players compare in the end, if the game says so: the computer players go by it before the game is over.
  function findMeasure(steps) {
    for (const s of steps) {
      if (s.most) { const f = s.most; return (g, p) => f(g, {})(p) }
      if (s.least) { const f = s.least; return (g, p) => -f(g, {})(p) }
    }
    return null
  }
  const Cards = { Game, Broken, think, moves, randomMove, valid, poker, cardName, SYMBOLS, SHORT, rules: null, define(table, play) { Cards.rules = { table, play, measure: findMeasure(play.steps) } } }
  return Cards
})()
