# The language

projects/cvl/examples has a file for each part: `basics.cvl`, `proofs.cvl`, and `pig.cvl`, a dice game and a web
page in one file. The game's words are in `dice.cvl` and its compilers in `dice-js.cvl` and `dice-rules.cvl`; the
page's words and compiler are in `page.cvl`.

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
  whose parameter is a pattern: `(.some(x)) x`.
- With no space, `(a)(b)` is a call and `(a).b` a field. With one, `(pattern) .b` is a function.
- A parameter whose default is `_` is worked out by the compiler.
- A block given to a parameter of type `() T` is passed on without being run, and `f(x) { ... } name { ... }` gives it
  more of them by name. `if(a) { b } else { c }` needs nothing else.
- `"\(value)"` puts a value into text, through its type's `text`.
- `#import("std")`, `#import("./file")` and `#file("./file")` (the file as text) are read while compiling.

Order doesn't matter at the top level of a file, and matters in a block.

## Types with functions

`type(BASE, name: function, ...)` makes a type whose functions are called as `value.name(...)`. Operators are such
functions: `a + b` is `a.add(b)`, and `read` and `assign` are what `.*` and `=` call. A number written where a type is
expected goes through its `number`, and text through its `text`.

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

`emit(op, (a, b))` leaves an instruction, a value of a library's own enum, whose type is whatever the function around it
says. Nothing checks the operands against the instruction: the library that calls `emit` answers for them.

A compiler is a function that returns the `Content` of a file, made with `compiled` (projects/cvl/lib/std/target.cvl).
What it takes is its own affair: no interface is shared. `compiled` needs:

- the function to start from, which has to be defined at the top of a file. Everything it uses is compiled too;
- `unit`, which turns the tree of one definition into a `Chunk`, text with references to other definitions in it;
- the `padding` byte, and whether pieces may be in `.any` `order` or stay in a `.fixed` one;
- the text at both ends, `first` and `last`, if there is any.

Functions that take blocks, and those that are only an instruction, are expanded
before `unit` sees them; other calls stay calls. `error(node, "...")` reports a mistake at the code the node came
from.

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

- The content of a file is what a compiler returns, or text. `compile` is an ordinary function of the imported file, and
  `CardGame` a struct of the game's language, so each output can use what the game says about itself.
- A path may name folders, folders add up with `+`, and `folder.inside("web")` puts one in another.
- One file can use several languages, as projects/cvl/examples/pig.cvl does: each definition is in the language of the
  words it uses, and only the compilers of that language can compile it. When two have the same word, import one whole:
  `std := #import("std")`, then `std.if(...)`.
- `arguments` are the texts after the file in `cvl build FILE TEXT...`.
