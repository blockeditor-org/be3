# The card games

projects/cvl/examples/cards is a language for card games, two compilers for it, and 14 games. Building `hoyle.cvl` gives
each game a page to play it on against the computer (`index.html`, `play.js`) and its rules in English (`rules.md`).

| File | What it is |
|---|---|
| `cards.cvl` | The words: `CardGame`, decks, places, groups, steps and choices. Each is an instruction. |
| `cards-js.cvl` | Compiles a game to lists of steps in JavaScript |
| `cards-rules.cvl` | Compiles a game to a rulebook |
| `trees.cvl` | What both compilers need to look at a program |
| `runtime.js` | Runs the steps, and the computer players |
| `table.js`, `table.css` | Draw the table and ask the person playing |
| `games/` | The games, one file each, which export a `CardGame` |
| `hoyle.cvl` | `build`: all games, the shared files and a page that links to them |

## Adding a game

Write `games/NAME.cvl` and add it to `games` in `hoyle.cvl`. `games/top-card.cvl` is the smallest. No rule is written
twice: the rulebook says what the code does, so what reads badly there is named badly in the game.

- **Places** are values at the top of the file (`hand := eachPile("hand", .private)`), and `each` and `shared` of the
  `CardGame` list them. They are used in no other way than through `hand.of(you)`, `hand.all()`, `score.of(you) += 1`.
- **Who does it:** a parameter called `you` is the reader, and steps in it say "your hand". In a test, call the player
  something else (`(p) score.of(p).* >= 100`).
- **Titles** are what the rulebook calls something. An action is a command (`takeTurn "take a turn"`), a value starts
  with "the" (`drawn "the card you drew"`), and a function that answers a question has its parameters in brackets
  (`playable "[card] is playable"`). Without one, the words of the name are used. A name that ends in an s is for more
  than one thing, so name a number `dealerTotal`, not `dealers`.
- **Something that may be missing** is a `Maybe`: the top card of a pile, or a choice with nothing to choose from. Say
  what happens then with `given(...) else`, `.or { leave }` or an option made with `using`. `.surely()` promises that it
  is there, and the game stops if it isn't.
- **Leaving** the middle of something is `exit((endRound "end the round": _) { ... })`.

## The compilers

- An instruction is either a step or part of a value. A function that only works something out becomes a JavaScript
  function (`isValue` in `trees.cvl`); any other becomes a list of steps, and can only be called as a step of its own.
- Everything that has happened in a game is plain data (`Game.state` in `runtime.js`), so a computer player copies it,
  deals the cards it can't see at random, and plays out each choice many times. Keep it that way: a step may not hide
  anything in a closure.
- A step that asks something is stopped and run again with the answer. It has to work out all of its values before it
  changes anything.
- In the rulebook everything is said by way of a `Said`, and a test gets its subject put into it. To add a word, add it
  to `Op` and `cards.cvl`, to both compilers and to `runtime.js`; each compiler gives a mistake for an instruction it can't say.

`test/cards.ts` plays every game at every number of players and checks that the rulebooks' references lead somewhere.
