# The Games app's games, written in cvl

Depends on: nothing. The games are in projects/cvl/examples/games (projects/cvl/guides/games.md).

Set aside until the user picks it up.

Goal: every game in the Games app is written in cvl (projects/cvl/AGENTS.md), and one source gives both the module the app
plays and the rulebook it shows. The `tabletop-rules-*` crates and what only they use are deleted. Nothing about a game
module is frozen, so modules already copied into workspaces may stop working.

## Design

**The boundary.** Today a module's `play` is one long call that wasmi pauses at each move, and commands and screens cross as
encoded bytes, which needs `cabi_realloc` and WASI in every guest. Instead, every call returns, and a game describes its
screen by calling its host. It stays a WIT interface. Its functions take only numbers and strings and return only numbers,
which needs no allocation in the guest:

```text
the game exports
  start: func()
  play: func(player: u32)          what they chose is read with `chosen`
  show: func(player: u32)          describes the screen with the calls below
  rules: func()                    gives the rulebook with `say`

the host answers
  chosen: func(index: u32) -> u32  what they chose, out of what was offered to them
  random: func(below: u32) -> u32  from a hash of the log so far
  say, place, hold, label          text, a sprite in an area, a card in hand
  offer, answer                    a move with its gesture, a choice in words
  record, over, stop               a history line, the result, a failure with a message
```

projects/cvl has its own small host of this interface for its tests. Where the two disagree when this starts, that one is
what the games were written against.

- A player is a small number, in the order they first appear in the log. A game never sees a UUID.
- An action is a list of numbers, since a move can be several choices ("pass 3 cards").
- The host keeps the history, and checks that a move was one of those offered.
- Several players can have a choice open at once. Until all have chosen, a player's screen only says who has.
- Between calls, a game is only its memory and globals, so the host can copy it.

**The editor.** It still decides how everything looks (projects/be3/decisions/games_describe_their_table_and_never_draw.md).
Dragging a card that can be clicked onto the table is the same as clicking it. A move with no gesture is a button, where
today it can't be made at all.

## Steps

1. **The new boundary, beside the old one.** In tabletop-host, chosen by what a module imports, so the Rust games keep
   working. Copies of a game's memory are kept along the history, and stepping back starts from the nearest one.
   Done when: the existing tests pass, and a small hand-written module can be played, two players choosing at once among
   its tests.
2. **The editor.** Depends on: step 1. Moves of several choices, buttons, several players choosing at once, and a page with
   the game's rules. Done when: each has a test, with the module of step 1.
3. **Moving the games.** Depends on: step 1. The language for games, the games and their tests go from projects/cvl/examples/table and
   projects/cvl/examples/games to projects/be3/games, with the random edits as a thorough test there. A buck2 rule runs `cvl build` and gives its folder to
   the Games app beside the Rust modules. be3 then depends on cvl, which projects/monorepo/guides/projects.md has to allow.
   cvl keeps a small game as its example and for its own tests, and the web page that plays the games there is deleted.
   Done when: cvl's tests pass without the games, and the app's manifest lists them.
4. **The card games in the app.** Depends on: steps 2 and 3. Crazy Eights replaces tabletop-rules-crazy-8s. They differ: one
   scores rounds to 100, the other is a single round with more decks for more players. Done when: each game is played to the
   end in the app's tests, no screen shows a viewer a card they may not see, and size, load time and fuel per move are
   compared with the Rust module's.
5. **Board games.** Depends on: step 3. Tic-Tac-Toe and Connect Four exist in cvl. Words for sides, moving and capturing go beside
   those for boards. Then Checkers, Chess, and Chess vs Checkers. Measure chess's move generation in wasmi against
   the 10 million units of fuel a move has (`TURN_FUEL`) before writing the rest. Done when: the tests of the Rust games pass
   on the cvl ones.
6. **Deleting the Rust games.** Depends on: steps 4 and 5. The `tabletop-rules-*` crates, tabletop-pieces, the guest half of
   tabletop-api, and the old boundary and WASI in tabletop-host. projects/be3/guides/adding_a_game.md is rewritten. Done when:
   nothing builds a game from Rust.
