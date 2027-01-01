'use strict'
// Draws any card game and lets one person play it against the computer.
const Table = (() => {
  const NAMES = ['You', 'Ada', 'Bruno', 'Cleo', 'Dev', 'Esme', 'Finn', 'Gus', 'Hana', 'Ivo', 'Juno', 'Kai', 'Lena', 'Milo', 'Nora', 'Otto', 'Pia', 'Quinn', 'Rosa', 'Sam', 'Tess', 'Uma', 'Viktor', 'Wren', 'Xavi', 'Yara', 'Zeno']
  const INK = { red: '#d3202f', yellow: '#f5c518', green: '#1d8a4a', blue: '#1c62c9', orange: '#e0701a', purple: '#7a3fb0', black: '#23252b', white: '#f4f4f0' }
  const LIGHT = ['yellow', 'white'], RED = ['hearts', 'diamonds']
  const still = matchMedia('(prefers-reduced-motion:reduce)').matches
  const esc = s => String(s).replace(/[&<>"']/g, c => `&#${c.charCodeAt(0)};`), cap = s => s.charAt(0).toUpperCase() + s.slice(1)
  const sleep = ms => new Promise(r => setTimeout(r, ms))

  // The rules are Markdown with headings, paragraphs and lists. "see 6" becomes a link to section 6.
  function rulesHtml(text) {
    const inline = s => esc(s).replace(/\*\*(.+?)\*\*/g, '<b>$1</b>').replace(/see (\d+)\)/g, '<a href="#rules-$1">see $1</a>)')
    let html = '', depth = -1
    const to = d => { while (depth > d) { html += '</li></ul>'; depth-- } if (d < 0) return; if (depth === d) html += '</li>'; while (depth < d) { html += '<ul>'; depth++ } html += '<li>' }
    for (const line of text.split('\n')) {
      const item = /^( *)- (?:([\d.]+) )?(.*)$/.exec(line), head = /^(#+) (?:(\d+)\. )?(.*)$/.exec(line)
      if (item) { to(item[1].length / 2); html += `${item[2] ? `<span>${item[2]}</span> ` : ''}${inline(item[3])}` }
      else if (head) { to(-1); html += head[1] === '#' ? `<h2>${inline(head[3])}</h2>` : `<h3${head[2] ? ` id="rules-${head[2]}" tabindex="-1"` : ''}>${head[2] ? `${head[2]}. ` : ''}${inline(head[3])}</h3>` }
      else if (line.trim()) { to(-1); html += `<p>${inline(line)}</p>` }
    }
    to(-1); return html
  }

  function mount(root, rules) {
    const game = Cards.rules, table = game.table, [least, limit, best] = table.players, most = limit ?? 12
    let players = best, run = 0, G, ask = null, chosen = [], tip = null, reply = null, busy = '', at = null
    const counts = Array.from({ length: most - least + 1 }, (_, i) => `<option${least + i === players ? ' selected' : ''}>${least + i}</option>`).join('')
    root.innerHTML = `<header><a href="../index.html">All games</a><h1>${esc(table.title)}</h1>${most > least ? `<label>Players <select id="players">${counts}</select></label>` : ''}<button class="quiet" id="hint">Hint</button><button class="quiet" id="rules">Rules</button><button class="quiet" id="new">New game</button></header>
      <div class="columns"><div class="felt"><div class="seats"></div><div class="middle"></div><div class="ask" aria-live="polite"></div><div class="mine"></div></div><aside><h2>What happened</h2><ol></ol></aside></div>
      <dialog><button id="close">Close</button>${rulesHtml(rules)}</dialog>`
    const $ = s => root.querySelector(s), dialog = $('dialog')
    if ($('#players')) $('#players').onchange = e => { players = +e.target.value; start() }
    $('#new').onclick = start; $('#rules').onclick = () => dialog.showModal(); $('#close').onclick = () => dialog.close()
    $('#hint').onclick = () => { if (ask) { tip = Cards.think(G, ask, 500); at = null; draw() } }

    // ---- drawing
    const single = c => c.type === 'cards' && c.one
    const can = c => !!ask && ask.choices.some(x => x.type === 'cards' && x.cards.includes(c))
    const shows = c => G.visible(c, 0)
    function face(c, classes, tag) {
      const symbol = Cards.SYMBOLS[c.suit], short = Cards.SHORT[c.rank] ?? c.rank, picture = ['jack', 'queen', 'king'].includes(c.rank)
      const all = [classes, symbol ? RED.includes(c.suit) ? 'red' : '' : 'ink', picture ? 'picture' : '', LIGHT.includes(c.suit) ? 'light' : ''].filter(Boolean).join(' ')
      const inner = symbol ? `<b>${short}<u>${symbol}</u></b><em>${picture ? short : symbol}</em>` : `<b>${esc(cap(c.rank))}</b>${/^\d+$/.test(c.rank) ? `<em>${c.rank}</em>` : ''}`
      return `<${tag} class="card ${all}" data-card="${c.id}" aria-label="${esc(c.rank + (c.suit ? ' of ' + c.suit : ''))}"${symbol ? '' : ` style="background:${INK[c.suit] ?? '#23252b'}"`}>${inner}</${tag}>`
    }
    function card(c) {
      const classes = [can(c) && 'can', chosen.includes(c) && 'chosen', tip?.cards?.includes(c) && 'tip'].filter(Boolean).join(' ')
      if (shows(c)) return face(c, classes, can(c) ? 'button' : 'div')
      return can(c) ? `<button class="card back ${classes}" data-card="${c.id}" aria-label="face-down card"></button>` : '<div class="card back"></div>'
    }
    const bySuit = cs => cs.slice().sort((a, b) => G.suits_.indexOf(a.suit) - G.suits_.indexOf(b.suit) || G.value(a) - G.value(b))
    // The choice that taking from a pile, or picking the pile itself, would be.
    const choiceOf = p => ask ? ask.choices.findIndex(c => c.type === 'act' && c.pile === p || c.type === 'value' && c.kind === 'pile' && c.values.includes(p)) : -1
    function pile(p, mine, label) {
      let cards = G.state.piles[p.index]; const n = cards.length, choice = choiceOf(p), narrow = root.clientWidth < 520
      const cell = c => `<i>${card(c)}</i>`, caption = `${label ? esc(cap(label)) : ''}${n > 1 ? ` (${n})` : ''}`.trim()
      let html
      if (!n) html = '<div class="slot"></div>'
      else if (p.facing === 'private' && !mine && !cards.some(c => shows(c) || can(c))) html = `<div class="row">${cards.slice(0, narrow ? 8 : 13).map(() => '<i><div class="card back"></div></i>').join('')}</div>`
      else if (p.spread || p.facing === 'private' || cards.some(can) && !(cards.length > 1 && cards.every(c => c === cards[n - 1] || !can(c)))) {
        if (mine && p.facing === 'private') cards = bySuit(cards)
        if (p.number && p.spread) html = `<div class="cascade">${cards.map(cell).join('')}</div>`
        else { const rows = Math.ceil(n / (narrow ? 9 : 24)), size = Math.ceil(n / rows); html = Array.from({ length: rows }, (_, i) => `<div class="row">${cards.slice(i * size, (i + 1) * size).map(cell).join('')}</div>`).join('') }
      } else html = card(cards[n - 1])
      if (choice >= 0) html = `<button class="take${tip && tip.choice === choice && (tip.value === undefined || tip.value === p) ? ' tip' : ''}" data-pile="${p.index}" aria-label="${esc(G.show(p).replace(/ null$/, ''))}">${html.replace(/<(\/?)button/g, '<$1div')}</button>`
      return `<div class="pile" data-place="${p.index}">${html}${caption ? `<small>${caption}</small>` : ''}</div>`
    }
    const shown = v => v === null ? '\u2013' : Cards.SYMBOLS[v] ? `<span class="${RED.includes(v) ? 'red' : ''}">${Cards.SYMBOLS[v]}</span> ${v}` : INK[v] ? `<span style="color:${INK[v]}">\u25cf</span> ${v}` : typeof v === 'boolean' ? v ? 'yes' : 'no' : esc(G.show(v))
    const stats = p => table.places.filter(x => x.type && x.each).map(x => {
      const v = G.read(G.places[x.name][p.index]); return v === false ? '' : `<span>${esc(cap(x.name))}${v === true ? '' : ` ${shown(v)}`}</span>`
    }).join('')
    const own = (p, mine) => table.places.filter(x => !x.type && x.each).map(x => {
      const it = G.places[x.name][p.index]
      if (Array.isArray(it)) return `<div class="family">${it.map(q => pile(q, mine, '')).join('')}</div>`
      return G.state.piles[it.index].length || mine && !it.slot ? pile(it, mine, mine && x.name === 'hand' ? '' : x.name) : ''
    }).join('')
    const shared = () => table.places.filter(x => !x.each).map(x => {
      const it = G.places[x.name]
      if (x.type) return `<div class="chip"><small>${esc(cap(x.name))}</small>${shown(G.read(it))}</div>`
      if (!Array.isArray(it)) return pile(it, false, x.name)
      const some = it.length > 8 ? it.filter(p => G.state.piles[p.index].length || choiceOf(p) >= 0) : it
      return some.length ? `<div class="family${it.length > 8 ? '' : ' tall'}">${some.map(p => pile(p, false, '')).join('')}</div>` : ''
    }).join('')
    function draw() {
      const s = G.state, turn = ask ? 0 : s.turn, from = {}, places = {}
      root.querySelectorAll('[data-card]').forEach(e => { from[e.dataset.card] = e.getBoundingClientRect() })
      root.querySelectorAll('[data-place]').forEach(e => { places[e.dataset.place] = e.getBoundingClientRect() })
      $('.seats').innerHTML = G.players_.slice(1).map(p => `<div class="seat${turn === p.index ? ' on' : ''}"><div class="who">${esc(p.name)}${stats(p)}</div><div class="piles">${own(p, false)}</div></div>`).join('')
      $('.middle').innerHTML = shared()
      $('.mine').className = `mine${turn === 0 && !s.over ? ' on' : ''}`; $('.mine').hidden = !table.places.some(x => x.each)
      $('.mine').innerHTML = `<div class="who">You${stats(G.players_[0])}</div><div class="piles">${own(G.players_[0], true)}</div>`
      prompt()
      $('aside ol').innerHTML = G.log.slice(-80).reverse().map(e => `<li${e.type === 'round' ? ' class="round"' : ''}>${esc(G.text(e))}</li>`).join('')
      if (!still && at) root.querySelectorAll('[data-card]').forEach(e => { // let moved cards slide to their new place
        const id = e.dataset.card; if (at[id] === s.at[id]) return
        const a = from[id] ?? places[at[id]], b = e.getBoundingClientRect(); if (!a?.width || !b.width) return
        e.animate([{ transform: `translate(${a.left - b.left}px,${a.top - b.top}px)`, zIndex: 9 }, { transform: 'none', zIndex: 9 }], { duration: 300, easing: 'cubic-bezier(.2,.8,.3,1)' })
      })
      at = s.at.slice()
    }
    function prompt() {
      const el = $('.ask'), s = G.state; el.className = 'ask'; $('#hint').disabled = !ask
      if (s.over) {
        const w = s.winners, names = w.map(i => esc(G.players_[i].name)).join(' and ')
        el.classList.add('over'); el.innerHTML = `<p>${!w.length ? G.players_.length === 1 ? 'No moves left. Try another deal!' : 'Nobody wins.' : w.includes(0) ? w.length > 1 ? 'You share the win!' : 'You win!' : `${names} ${w.length > 1 ? 'win' : 'wins'}.`}</p><button class="main" data-again>Play again</button>`
        return
      }
      if (busy === 'round') { el.innerHTML = '<p>That round is over.</p><button class="main" data-go>Next round</button>'; return }
      if (!ask) { el.innerHTML = `<p>${esc(busy)}</p>`; return }
      const say = [], buttons = [], all = ask.choices
      all.forEach((c, i) => {
        const hint = tip?.choice === i && !tip.cards ? ' tip' : ''
        if (c.type === 'act') { buttons.push(`<button class="${hint}" data-choice="${i}">${esc(cap(c.label))}</button>`); return }
        say.push(c.label)
        if (c.type === 'value') { c.values.forEach((v, k) => buttons.push(`<button class="${hint && tip.value === v ? hint : ''}" data-choice="${i}" data-value="${k}">${shown(v)}</button>`)); return }
        if (single(c)) { if (chosen.length && Cards.valid(c, chosen) && !all.every(single)) buttons.push(`<button class="main" data-cards="${i}">${esc(cap(c.label))}</button>`); return }
        buttons.push(`<button class="main" data-cards="${i}"${Cards.valid(c, chosen) ? '' : ' disabled'}>${c.least === 0 && !chosen.length ? 'Choose none' : all.length === 1 ? `Choose ${chosen.length || ''}` : esc(cap(c.label))}</button>`)
      })
      el.innerHTML = `<p>${esc(say.length ? cap([...new Set(say)].join(', or ')) : 'Your move')}</p>${buttons.join('')}`
    }

    // ---- choosing
    function send(a) { const f = reply; ask = null; chosen = []; tip = null; reply = null; busy = ''; f(a) }
    root.onclick = e => {
      const see = e.target.closest('dialog a[href^="#"]')
      if (see) { e.preventDefault(); const h = $(see.getAttribute('href')); h.focus({ preventScroll: true }); h.scrollIntoView({ behavior: still ? 'auto' : 'smooth' }); return }
      const b = e.target.closest('[data-pile],[data-card],[data-choice],[data-cards],[data-again],[data-go]'), d = b?.dataset; if (!d) return
      if ('again' in d) return start()
      if ('go' in d) return send()
      if (!ask) return
      if (d.pile) { const p = G.piles[d.pile], choice = choiceOf(p); return send(ask.choices[choice].type === 'act' ? { choice } : { choice, value: p }) }
      if (d.choice) { const c = ask.choices[d.choice]; return send(c.type === 'act' ? { choice: +d.choice } : { choice: +d.choice, value: c.values[d.value] }) }
      if (d.cards) return Cards.valid(ask.choices[d.cards], chosen) ? send({ choice: +d.cards, cards: chosen }) : null
      const c = G.cards_[d.card]; if (!can(c)) return
      const fit = ask.choices.map((x, i) => i).filter(i => ask.choices[i].type === 'cards' && ask.choices[i].cards.includes(c))
      if (fit.length === 1 && single(ask.choices[fit[0]])) return send({ choice: fit[0], cards: [c] })
      const room = Math.max(...fit.map(i => ask.choices[i].most))
      chosen = chosen.includes(c) ? chosen.filter(x => x !== c) : [...chosen.slice(Math.max(0, chosen.length + 1 - room)), c]; at = null; draw()
      $(`[data-card="${c.id}"]`)?.focus({ preventScroll: true })
    }

    // ---- playing
    async function start() {
      const me = ++run, fast = location.hash === '#fast', brisk = ms => fast ? 0 : ms * Math.min(1, 6 / players), answered = () => new Promise(f => { reply = f })
      ask = null; chosen = []; tip = null; busy = ''; at = null
      G = new Cards.Game(game, { players, names: NAMES, viewer: 0 }); api.game = G
      const steps = G.play(); let r = steps.next(), logged = 0
      while (me === run) {
        const e = r.value; let back
        if (r.done || e.type === 'over') { draw(); return }
        if (e.type === 'ask' && e.player.index === 0) { ask = e; busy = ''; draw(); back = await answered() }
        else if (e.type === 'ask') { busy = `${e.player.name} is thinking\u2026`; draw(); await sleep(brisk(420)); if (me !== run) return; back = Cards.think(G, e, fast ? 5 : brisk(130)) }
        else if (e.type === 'pause' && e.why === 'round') { busy = 'round'; draw(); await answered(); busy = '' }
        else if (e.type === 'pause') { busy = ''; draw(); await sleep(brisk(1100)) }
        else if (G.log.length !== logged) { busy = ''; draw(); await sleep(brisk(260)); logged = G.log.length }
        if (me === run) r = steps.next(back)
      }
    }
    const api = { game: null, get ask() { return ask } }
    let width = root.clientWidth; new ResizeObserver(() => { if (Math.abs(root.clientWidth - width) > 40) { width = root.clientWidth; at = null; draw() } }).observe(root)
    start(); return api
  }
  return { mount }
})()
