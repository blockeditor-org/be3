# The language

projects/cvl/examples has a file for each part: `basics.cvl`, `proofs.cvl`, and `pig.cvl`, a dice game and a web
page in one file. The game's words are in `dice.cvl` and its compilers in `dice-js.cvl` and `dice-rules.cvl`; the
page's words and compiler are in `page.cvl`. `squeeze.cvl` makes a compiled text smaller. `table/` has a
larger language for games with cards and boards, and `games/` 17 games in it (projects/cvl/guides/games.md).

## Syntax

```text
item   = head ":" [expr] ["=" expr] | expr      name: Type = value    name := value    label: value
head   = name ["title"] | list                  a name with an optional title, or a pattern
expr   = value (operator value)*                = += -= *= /=  ::  ||  &&  |  == != < <= > >=  + -  * / %
value  = ["!" | "-"] atom suffix*
suffix = "." name | ".*" | list | block | name block
atom   = name | "#" name | "." name | number | string | block | list [expr]
```

- A newline, a `,` and a `;` are the same: each ends an item, inside any bracket, even after an operator. To split a
  long expression, open a bracket.
- A closing bracket lines up with the line that opened it. The formatter keeps the line breaks and only sets the
  indentation, one level a line.
- A list followed by an expression is a function: `(x: Integer) Integer :: x + 1`. A case of a `match` is a function
  whose parameter is a pattern: `(.some(x)) x`. A name in a pattern can have a title: `(.some(drawn "the card you drew": _))`.
- With no space, `(a)(b)` is a call and `(a).b` a field. With one, `(pattern) .b` is a function.
- A parameter whose default is `_` is worked out by the compiler.
- A block given to a parameter of type `() T` is passed on without being run, and `f(x) { ... } name { ... }` gives it
  more of them by name. `if(a) { b } else { c }` needs nothing else.
- `"\(value)"` puts a value into text, through its type's `text`.
- `#import("std")`, `#import("./file")` and `#file("./file")` (the file as text) are read while compiling. After
  `std := #import("std")`, `(List, Text) := std` takes names out of it too.

Order doesn't matter at the top level of a file, and matters in a block.

## Types with functions

`type(BASE, name: function, ...)` makes a type whose functions are called as `value.name(...)`. Operators are such
functions: `a + b` is `a.add(b)`, and `read` and `assign` are what `.*` and `=` call. A number written where a type is
expected goes through its `number`, and text through its `text`. What the type has of its own can be written with just a
dot there, as the cases of an enum can: `.hearts` is `Suit.hearts`.

## References

`:=` always makes a new name. `mut(value)` makes a reference; `n = 1` and `n += 1` change what it refers to, and `n.*`
reads it. A field of a reference to a struct is a reference to the field.

## Leaving

`exit((return) { ... return(x) ... })` hands its block a function that leaves it. It can't be used once the block has
ended.

## Context

`log := context(Text)` makes a key, `with(log, "a") { ... }` provides it and `log.*` reads it. What a function needs is
inferred through everything it calls; `needs((log), Integer)` as a result type promises to need nothing else.

Two needs come from the language: `program`, of whatever might not finish or has effects (references, loops, recursion
that doesn't get smaller, instructions), and `target`, of whatever leaves an instruction for a target.

## Proofs

A statement is a `Prop` and a proof a value of it. An enum whose cases have different results is an indexed family, and
matching on one refines what the rest of the case knows; a case that can't happen may not be written, and one that can
may not be left out. Induction is a function that calls itself on a smaller part.

A proof may not need `program`. Matching on a proof can't decide what a program computes. Universes are plain levels:
`Prop`, `Type`, `Type(1)`.

## Compilers

`emit(op, (a, b)) { meaning }` leaves an instruction, a value of a library's own enum, whose type is whatever the function
around it says. Nothing checks the operands against the instruction: the library that calls `emit` answers for them. The block
is what the instruction means, in ordinary code. That is what happens while compiling, and what a target gets that doesn't
have that enum for its instructions. Without one, only its target can do it. projects/cvl/examples/play.cvl plays a whole game
by what the words of `dice.cvl` mean.

A compiler is a function that returns the text of a file, made with `compiled` (projects/cvl/lib/std/target.cvl).
What it takes is its own affair: no interface is shared. `compiled` needs:

- the function to start from, which has to be defined at the top of a file. Everything it uses is compiled too;
- `unit`, which turns the tree of one definition into a `Chunk`, text with references to other definitions in it;
- the `padding` byte, and whether pieces may be in `.any` `order` or stay in a `.fixed` one;
- the text at both ends, `first` and `last`, if there is any;
- the `primitives`: the operations of the language that the compiler can do itself, by their names without the `#`. Others are
  made of fewer ones in projects/cvl/lib/std/lists.cvl, and one that isn't there either is a mistake;
- the `layout`: `.patched`, or `.clean` for text that only depends on the program (Unfinished text, below).

`unit` sees less than the language has:

- What can be worked out while compiling is, unless it needs one of the compiler's own instructions or something outside.
- Functions that take blocks, and those that are only an instruction, are written out where they are called; other calls stay
  calls. Arguments are worked out once, in order. A generic function is compiled once for each type it is used with, and
  types themselves are gone.
- A `match` has one level of patterns, and `if` is one on a `Bool`. A part is taken out with `.field`. `==` on structs, enums
  with parts and lists is a call of a function made for the type.
- A struct, a case of an enum, a tuple or a list that is put together comes as a `.data` node with its parts.
- `shape(node)` says what kind of type a node or a local has, `children(node)` what is directly in it, and `definition(node)` what the
  name it mentions stands for.
- A reference to a field of something that changes becomes reading and writing the whole of it.

`error(node, "...")` reports a mistake at the code the node came from. projects/cvl/lib/std/javascript.cvl compiles any ordinary
program this way.

### Binary files

`compiledBinary` makes one, such as a WebAssembly module. It takes a list of sections, and `unit` says what goes in which with
`Chunk.section`. Each character of a text in it is one byte: `"\u{6a}"` is one, and `text.utf8()` turns other text into them. A number
that is only known once everything has its place, such as a length or the index of a function, is a `Chunk.number`. The
result can be a file, or go into another text through its `base64()`.

### WebAssembly

projects/cvl/lib/std/wasm.cvl compiles ordinary programs. An `Integer` stops the program when it gets too large for 64 bits, rather
than giving another answer than while compiling. A function can't be kept in a variable whose value isn't known while compiling.

- `compile(main, hosts, exports)`: `hosts` are functions that the program may call with `emit(wasm.Op.host(name), ...)`, and
  `exports` functions of the program that the host may call.
- `pause()` stops the program. The module's `main` is given 0 to start and gives the frame to go on with, or 0 at the end.
  Between calls the program is only its memory and its globals, all exported, so a copy of them can go on by itself.
- `together(numbers) { (i) ... }` runs a block for each number, and all may pause. One may only change what was made in `as(i) { ... }`
  with its number, and sees what the others had at the start. So the order in which they go on changes nothing.

## Building

A program exports `build`, a function that runs while compiling and returns the folder to write:

```text
rulebook := #import("./dice-rules")

pig := CardGame(title: "Pig", play: main)

build := (arguments: List(Text)) Folder :: Folder((
  File("index.html", html.compile(index))
  File("rules.md", rulebook.compile(pig))
  File("play.js", javascript.compile(pig))
))
```

- The text of a file is what a compiler returns, or any other text. `compile` is an ordinary function of the imported file, and
  `CardGame` a struct of the game's language, so each output can use what the game says about itself.
- A path may name folders, folders add up with `+`, and `folder.inside("web")` puts one in another.
- One file can use several languages, as projects/cvl/examples/pig.cvl does: each definition is in the language of the
  words it uses, and only the compilers of that language can compile it. When two have the same word, import one whole:
  `std := #import("std")`, then `std.if(...)`.
- `arguments` are the texts after the file in `cvl build FILE TEXT...`.

## Unfinished text

The text a compiler returns is like any other: it can be joined, measured, changed and put in another file or program. It
isn't worked out until something looks inside it.

```text
a := javascript.compile(pig)
b := squeeze(a)                    waits for a, if anything looks at b
c := rulebook.compile(pig)         waits for nothing
Folder((File("a.js", a), File("c.md", c)))
```

- A call to a function at the top of a file waits only for the values it looks at, and only what looks at its answer waits
  for the call. Here `b` never runs. Passing a value on, storing it and joining text don't look at it.
- Such a call is kept, and runs again only when what it looked at changes. All of it runs again, so a loop over each
  character of a text costs the whole text.
- What `build` looks at itself, it waits for: `if(a.length() > 1000) { ... }`, or a path with a length in it. Put the
  work in a function, so that only that runs again.
- A mistake in a call that nobody looks at isn't found.
- A call that prints, or is given a reference, isn't put off. What called it waits instead. A call that looks at
  unfinished text can't use a reference that is kept at the top level.
- Reading a `.patched` text gives what is in the file, padding too, and that depends on what was built before. Ask for
  `layout: .clean` where that matters, such as for a hash of it. `cvl build --release` makes every text clean.
