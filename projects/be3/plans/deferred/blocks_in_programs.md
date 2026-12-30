# Blocks opened in native programs

Depends on: none.

Under `--desktop` a program with a `.desktop` entry was an editor of every block with a plain-file
form (its manifest's `plain_file`, projects/be3/guides/type_modules.md) whose file name has an
extension the entry's `MimeType` names: an EPUB file block opened in KOReader as a tab of the
shell that opened it. Only be-host's own UI ever started such a session, reading and saving the
block through a stack in be-host's own process. Since the switch no stack runs there, and under
the root nothing started a session at all, so the path was deleted: the program editors the host
listed (`host.program-editors`), the sessions (be-host-desktop's `programs::show`), the files
written for programs and watched (`programs/files.rs`, `programs/watch.rs`), windows bound to a
block and hidden from the shell (`programs::bound_windows`, `DesktopHost::opening_windows`, the
launch tag's block), and be-host-programs' `MimeGlobs`. Git has them before this plan was written.

What the old sessions did stays the behaviour to build: write the file to
`DATA/files/<block id>/<file name>` only when its bytes differ, so what a program keeps beside it
(KOReader's `.sdr/` reading position) stays valid; launch the entry with the path for
`%f`/`%F`/`%u`/`%U`, tagged with the block, so its first toplevel window shows in the block's
view rather than floating on the desktop; take a changed file back into the block as a
`from-file` commit, and one changed while nothing watched on the next open; close the window
when the view closes, so the program saves as usual. A single-instance program that hands a
second file to its running process opens a window that is not tagged, an ordinary window.

## Steps

1. **End to end through the root.** Each part goes through the root, which reaches the stack
   only through its instance:
   1. The host lists the programs that open files, each with the extensions it opens, and the
      root adds them to the catalog it tells its apps as editors (`Edits::Any`).
   2. When an editor opens a block with a program's editor, the stack's instance routes the
      open to the root, which asks the host to show the block in that program.
   3. The host asks the root for the block's plain file, which the root asks of the instance:
      `be3:stack` gains a plain-file read, as be-host-stack's `plain_file` does natively, and
      a from-file write (`Change::FromFile`).
   4. The program's window becomes the child of the editor that placed the block
      (`ChildContent::Window`), shown in its view rather than on the desktop.
   5. What the program saves goes back the same way: the host hands the file to the root,
      which writes it to the block through the instance.
   Done when: a host test opens a block in a native program, reads it, saves a change back and
   sees the block hold it, and the window shows in the block's view. Touches be-host-desktop,
   be-host-programs, be-host (`src/root*`), be-wasm-root-api, be-wasm-root-host, be-sdk-root,
   be-wasm-stack-api, be-host-stack, be-host-stack-instance.
