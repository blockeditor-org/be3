# The games

projects/cvl/examples/table is a language for games that people play at a table, with cards, boards and tokens, and a compiler
that makes a rulebook. projects/cvl/examples/games has 17 games in it. Building `hoyle.cvl` gives each game a WebAssembly module
with its rulebook in it (`game.wasm`), a page for everyone at one screen (`index.html`) and its rules in English (`rules.md`).

| File | What it is |
|---|---|
| `games/` | The games, one file each, which export a `Game` |
| `games/hoyle.cvl` | `build`: all games and a page that links to them |
| `table/game.cvl` | The words that any game can use: players, places, groups, steps and choices |
| `table/cards.cvl` | The words for cards: decks, piles, ranks, suits, dealing |
| `table/boards.cvl` | The words for boards and the tokens on them: squares, supplies, lines |
| `table/words.cvl` | What a word is: an instruction that says how it reads in the rulebook |
| `table/rulebook.cvl`, `trees.cvl` | Compiles a game to a rulebook. They know no word of any game |
| `table/table.cvl` | What a game does at the lowest level: waiting for players, asking one of them, and what each of them sees. Compiles a game to a module |
| `table/host.js` | The program around a module, for a page and for Node: starting, choosing, looking, copying |
| `table/page.cvl`, `page.js`, `page.css` | The page, which only knows what `host.js` says that someone sees |

## Adding a game

Write `games/NAME.cvl` and add it to `games` in `hoyle.cvl`. `top-card.cvl` is the smallest with cards, `tic-tac-toe.cvl` the
smallest with a board, and `homeward.cvl` has both. No rule is written twice: the rulebook says what the code does, so what reads badly there is named badly in the game.

- **Players:** `seats(least, most, best) { Player() }`, once and directly in `play`, waits for them and gives each what every player
  has. `Player` is a struct of places with defaults, and `p.state.hand` is one. What everyone shares is an ordinary variable or struct.
  Most games provide both as context (`players := context(Seats(Player))`).
- **Places** are on the table from when they are made: `pile("draw pile", .faceDown)`, `slot`, `piles`, `number`, `flag`, `suit`,
  `player`, `board`, `road` and `tokens`. The name is what the rulebook and the page call them. Cards come from `fill(pile, deck)`, and
  tokens from a player's `supply`, which has a kind of token for each player.
- **Groups:** cards, squares, players and numbers all come in groups with the same words: `where`, `any`, `count`, `withMost`, `each`. What
  only fits one kind of thing is a function, such as `sameRank(cards)` and `emptySquares(board)`.
- **Orders:** no card is higher than another by itself. `highest((p) ..., by: acesHigh)`, `inOrder(cards, acesLow)`, `atLeast`, `adjacent` and
  `compare` take an `Order`, which has to have a name at the top of a file: the rulebook gives it a section. `rank.asNumber()` is for points.
- **Who does it:** a parameter called `you` is the reader, and steps in it say "your hand". In a test, call the player
  something else (`(p) p.state.score.* >= 100`).
- **Titles** are what the rulebook calls something. An action is a command (`takeTurn "take a turn"`), a value starts
  with "the" (`drawn "the card you drew"`, also in a pattern: `(.some(drawn "the card you drew": _))`), and a function that answers a
  question has its parameters in brackets (`playable "[card] is playable"`). Without one, the words of the name are used. A name that
  ends in an s is for more than one thing, so name a number `dealerTotal`, not `dealers`.
- **Something that may be missing** is an `Option`, and a `match` says what happens then: `top`, `pickOrNone`, `firstOrNone` and
  `onlyOrNone` give one. `topOne`, `pick`, `first` and `only` are for when it is always there, and stop the game if it isn't.
- **At once:** in `atOnce` everyone chooses without seeing what the others do, in any order. Each may only change what is theirs, and
  nothing can be left to chance; a game that does either stops.
- **Leaving** the middle of something is `exit((endRound "end the round": _) { ... })`.

## The words of the table

- A game is a program that stops at `ask` until a player has chosen. Everything about it is then in the memory of its module, so
  copying that copies the game (`save` and `load` in `host.js`).
- The host calls `play(player)`, which asks it for the `chosen` numbers and gives 0 if that isn't allowed, `show(player)`, which draws by
  calling it, and `rules()`. The first number of a choice is the offer and the others are its targets, counting up.
- `show` draws for one player. A card they can't see is a `picture` with the id 0 and no more, so the host never learns what it is. While
  several choose at once, each sees what the others had before.
- `refuse` asks again after a choice whose parts don't go together. `together` of std/wasm is behind `atOnce`.

## The rulebook

- It only looks at the instructions, never at what they mean. Everything is said by way of a `Said`, and a test gets its subject put
  into it. `logic` in `trees.cvl` finds `&&`, `||` and `!` again, and `placeOf` which place something is.
- "What you need" comes from the calls of `seats`, `fill` and the places in `play`.

## Adding a word

A word is an instruction whose operation is a `Word`, with what it means behind it. `says` is how it reads, and gets the instruction's
parts as trees:

```text
shuffle := (pile: Pile) () :: emit(Word("shuffle", .step((xs, scope) rulebook.line("shuffle \(rulebook.place(xs.get(0), scope).text)"))), (pile)) { ... }
```

- It is a `.value`, a `.group`, a `.test`, a `.step`, an `.option` or a `.place`. The functions of `rulebook.cvl` say the parts.
- The other fields of `Word` are for where English has more to say. `count` has one so that a test reads "you have at least 2 cards in your
  hand" and not "the number of cards in your hand is at least 2".
- A word that only puts others together, such as `acesHigh`, is an ordinary function. A game can have words of its own in its file.
- For another kind of thing to play with, write a file like `boards.cvl`: a struct that starts with what a `Piece` has, a `Kind` with what
  one is called, and its words. What `game.cvl` can do with a group then works for it. A new shape of place also needs a case of `Shown`.

`test/games.ts` plays every game at every number of players at random, with what is chosen at once in any order. It checks that no card
or token is lost or shown to who can't see it, that a copy of a game goes on alike (`test/player.ts`), and that the rulebooks' references
lead somewhere.
