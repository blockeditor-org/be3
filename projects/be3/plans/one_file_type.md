# One type for every file

Depends on: step 2 of projects/be3/plans/replacing_a_frozen_type.md and step 1 of
projects/be3/plans/unanswered_edits.md, each where a step says so.

## Goal

A file is a block of one type, File, whose content is a media type and bytes, nothing else. Its editor is
chosen by the media type. It takes the place of text, image and file, which are frozen and whose blocks
all go on opening, and of PDF and audio, which are not and whose blocks are lost
(projects/be3/decisions/a_file_is_its_media_type_and_bytes.md).

Not part of it: game modules, which are made only of a file chosen for one, and thumbnails, which the
server knows by their type.

## The content

`{ media_type: String, bytes }`, under a new id, the media type in the first part, so a list, an editor
and a replica know it without the bytes. The bytes are kept one of two ways, which the content says of
itself:

- **Live**: text as a `Text` is now, a shared sequence saved in small parts. Edits by several people
  merge, and a replica loads it whole.
- **At rest**: one part left in the store, as a blob's payload is now. It is read by range and replaced
  whole, a file dropped or picked reuses the part it was stored as, and a merge takes the side that
  changed.

What begins as text, by today's `claims`, and is no larger than a limit is made live, all else at rest.
An editor that edits bytes (text, hex) asks for a file at rest to be made live, which is one commit, and
refuses past the limit. Nothing goes back by itself. Both forms hold any bytes: the form is how they are
kept, never what the file is, and no app sees it but by what it may do.

The media type is a register. An unknown one is kept. Another person may have written it, so an editor
takes it as a hint and checks the bytes as it does now.

## What goes elsewhere

Metadata is what a list of files shows of a block. So of what the old types held:

| Was | Is |
|---|---|
| `TextBlock::language` | the media type: `text/markdown`, `text/plain`, `text/x-rust`, …, and `text/x-<extension>` for one no table names, which gives the extension back |
| `TextBlock::indentation` | nowhere: guessed from the text (below) |
| `source_name` | `NAME`, which importing a file defines already |
| `ImageHeader`'s size and thumbhash | a defined metadata key the image editor writes once, with the hash of the bytes it is of, and shown only while they are those |
| a smaller copy of an image | the thumbnail it has already |
| the media type, beside the content | a derived key as well, for icons, "Open with" and lists |

`THUMBHASH` stays, for what other content derives. `INTRINSIC_NAME` is still a text's first
line, as now.

**Indentation** is a pure function of the text, asked once as an editor opens it, never while someone
types, or Tab would change under them. A text with no line indented takes its language's default, else
two spaces. What a person picks lasts while the editor is open.

## Editors

- An editor's manifest names the media types it edits beside the type: `text/*`, `image/*`,
  `application/pdf`. An exact one goes before `type/*`, and that before an editor of any file. It
  replaces the match by extension that desktop programs have (`BlockCatalog::programs_for`).
- The default editor is set by media type for files, and by block type for the rest.
- A file's icon, colour and the name of its kind come from the media type, as does what "New" makes and
  which kinds search narrows to.
- What asks for the image type now (canvas, map, chat, a text's embeds) and for the text type (a
  database's pages, `be`, the tracker) asks for the media type.
- Only `text/*` is searched and has its block links read and repointed.

## Old blocks

Each old type's decoder (projects/be3/plans/replacing_a_frozen_type.md):

- **Text**: live; the media type from `language`. A chosen indentation is dropped.
- **Image**: at rest, its payload's part reused; the media type from its header; starting metadata from its
  name, and from its size and thumbhash where it was measured.
- **File**: at rest, its part reused; the media type from its header; starting metadata from its name.

A block whose derived metadata has no media type yet, as it was not saved since, is taken by its old id:
text for a text, `image/*` for an image, its name's extension for a file.

A PDF's or an audio's block stays listed, and opening it says that an update lost it and offers Delete. Its
type is one no app brings any more, not one whose content does not read, so whether today's words for the
second (projects/be3/guides/blocks/host.md, "Blocks saved by another build") come for it is to be tested.
No decoder is written for them.

An EPUB book is a file too. The book reader (projects/be3/plans/book_reader.md) brings a type of its own, as
PDF has; the switch takes it with PDF's and audio's, `application/epub+zip` opens in the reader, and
what it keeps of a book (`BookReads`) goes by the block's id and needs no change.

## Steps

1. **The two forms, as a prototype** in a type of be-sdk-type-testing: what a replica loads is decided by
   the content's first part and no more by the type (`BlockContent::LOADS`). Measured: a file of 1 GB
   dropped in and read by range, never whole in a module's memory; typing in a text of 1 MB against
   today's; making one live. It settles the limit, the stored layout and whether an operation or a
   replacement makes a file live with others in the session.
2. **The File type**, unfrozen and made by nothing but tests, with its metadata keys.
   Depends on: step 1.
3. **Editors by media type**, in manifests, the catalog, the default editors and "New".
   Depends on: step 2.
4. **The text, image, PDF and audio editors edit Files**, with indentation guessed.
   Depends on: step 3.
5. **The switch, in one pull request**: the decoders of text, image and file, every importer and maker of a
   file makes a File, the old types' editing code goes, PDF's and audio's types go whole, and File is
   frozen with a new snapshot of it beside the old one (be-tool-frozen), whose texts, image and file
   open, merge, show their history and come back from their `.block` file. It is one step, as an old
   block edited is saved as a File, which every later build must read.
   Depends on: step 4; step 2 of projects/be3/plans/replacing_a_frozen_type.md; step 1 of
   projects/be3/plans/unanswered_edits.md, as the switch drops a text's edits that no commit holds.
   AGENTS.md and projects/be3/guides/frozen_formats.md list File, and the old types as read only.
