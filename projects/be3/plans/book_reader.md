# A book reader

Depends on: none at the plan level; see each step.

An app that opens EPUB files and is good enough to read whole books in, on a phone, a desktop and above all the
PineNote (projects/be3/guides/pinenote.md). It is basic on purpose: the book is converted to Markdown, and the app is
a viewer of Markdown that turns pages. What the user asked for, which step 9 compares the whole with:

- beui's own components and its rule for wrapping lines. No fancy typography, no justified text.
- Pages that are turned, not a scroll; two side by side on a landscape page. A landscape picture may cover both, a
  portrait one covers one.
- The place in the book is the word at the top left of the page, and the layout goes forwards and backwards from it,
  never the whole book at once: opening anywhere, turning back, another text size, a turned device and a resized
  window keep that word, and a long book opens as fast as a short one.
- Looking up a selected word in a dictionary, in every app, from the menu of a selection on touch and of a right
  click.
- What has been read, guessed from how long a page stays open: shown in the book's bar, with a way back to the
  furthest place really read. Nobody else sees it, and it is the same on all of a person's devices.
- Choosing a chapter from the book's own table of contents, with what has been read beside each.

Not part of it: search in the book, notes and highlights, other formats, the publisher's fonts and layout, books with
copy protection, lookup in other languages than English.

## What the block holds

The file as it is, as be-type-pdf does: be-type-book, a `Blob<BookFile>` whose header is the file's name, with
`plain_file` in the manifest, so that it exports as it came. The app is be-app-book.

Not the Markdown: it says less than the file, so a better converter would come too late for every book already there,
and the file is what one wants back. Nothing converted is kept between openings either, as converting a chapter is
quick.

## Conversion

It runs in a worker of the app (projects/be3/guides/adding_an_app.md, Workers), be-worker-book-convert, with the types
it shares with the app in be-worker-book. The app hands it the file's bytes once and it keeps them, as the PDF's
renderer does (`Unopened` included). Then it answers three kinds of job:

- `Open`: the zip's directory, the package file and the table of contents (EPUB 3's `nav`, else EPUB 2's `ncx`). It
  answers the title, the cover's path (EPUB 3's `cover-image`, EPUB 2's `meta name="cover"`), the language, which way
  pages go, the contents, and the chapters in reading order, each with its size in the zip's directory. A *chapter*
  here is one document of the book's spine, whatever the book calls it.
- `Chapter(index)`: that document alone, as below.
- `Picture(path, largest size)`: that picture as RGBA, no larger than it is shown.

So opening costs the directory and one chapter, whatever the book's length. Measured on Project Gutenberg's files:
*War and Peace* is 1.8 MB with 4.1 MB of documents in 369 chapters, the largest 50 KB; the King James Bible 4.6 MB in
71, the largest 261 KB; a picture book of 10 MB has 127 pictures and 290 KB of documents. A book of 5 MB and 300
pictures therefore decodes only the pictures of the pages shown, the next and the previous, and lets the others go.

A chapter's answer:

- its Markdown, and where each block of it at the top level begins (a paragraph, a list, a table). Each block stands
  alone: no reference links;
- where each block begins in the chapter's **text**: what is read, in UTF-8 bytes, without the Markdown's own signs. A
  block with no text of its own, a picture or a rule, counts as one byte, so that each has a place of its own and a
  page of nothing else is not empty;
- where each `id` of the document that a link or the contents names lies in that text;
- each picture's path and its size, from the first bytes of its file.

The app parses a block with comrak (be-type-text has it) when a page comes to it, so a chapter of megabytes costs no
more to show than a short one.

The crates are in the lock file: `zip` with `flate2` for the container, quick-xml for the documents, read as a stream
that forgives what real books get wrong (an element not closed, HTML's named entities, which XML does not know), and
`image` for JPEG, PNG, GIF and WebP. Sizes a file claims are bounded before anything is allocated.

### What becomes of what Markdown can't say

| In the book | In the Markdown, or on the page |
|---|---|
| Headings, emphasis, lists, quotes, code, line breaks, rules | Markdown's own |
| Styles | Only italic, bold, hidden and preformatted are read from the style sheets, for selectors of an element, a class or both, since many books write emphasis as `<span class="i">`. All else is dropped: fonts, colours, sizes, alignment, indents |
| Raised and lowered text | `<sup>` and `<sub>`, which the reader knows and draws smaller, without raising them; with a cell's `<br>` the only HTML it shows |
| A link within the book | A Markdown link to `#chapter/id` |
| A footnote | The same link. Pressed, a link marked as one (`epub:type="noteref"`, `role="doc-noteref"`) or whose text is a number, a letter or a sign of at most four characters shows what it leads to in a popover, with "Go there"; any other goes there |
| A link out of the book | A Markdown link; the host opens it |
| A table | A GFM table: a cell's blocks joined with `<br>`, its pictures as their alternative text, a merged cell's text in its first place and the others empty. One with a single row or column is laid out as paragraphs |
| A picture, also as an SVG's single `<image>` | `![alt](path)`, always a block of its own, but in a table; a smaller one than a line of text becomes its alternative text |
| Formulas, ruby | The formula's `alttext` or its picture; the reading in brackets after its characters |
| SVG drawings, sound, video, scripts | Their alternative text, if any |

**Copy protection.** A file with `META-INF/encryption.xml` naming anything but the two ways fonts are obfuscated
(IDPF's and Adobe's), or with `META-INF/rights.xml`, `sinf.xml` or `license.lcpl`, is refused: "This book is
copy-protected, so it can't be read here." A file that is no EPUB has a sentence too, shown where the page would be,
as the PDF app's is. The block stays and exports either way.

## Places and pages

A **place** is a chapter and a byte of its text. Where it is kept it has the few words on either side too, as
be-app-text's `Place` does, so a place saved before the converter changed is found again.

A **page** runs from one place to another. It is laid out from its start: blocks are laid out one after another until
the height is used up, and the last is cut after the last line that fits. A paragraph that goes on from the page
before is laid out from the word the page starts with. By beui's rule (`Builder::breakpoint`, one pass forward per
line) that breaks its lines as they would have been, so a page's first line never differs from what the page before
promised. A chapter starts a page. A heading is never the last thing on one that is laid out from its start. No other
rule. Of a list's item or a quote that goes on from the page before, the bullet or number is not drawn again, but the
indent and the quote's bar are.

**Turning back** lays out the blocks that end at the page's start, from each block's own beginning, and takes lines
from the bottom up until the page is full or the chapter begins. That page ends exactly where the next begins, so its
last line may be short, and one that reaches the chapter's beginning may be short at its foot. It ends there also when
a heading is then its last line, as where a link led to what follows one.

Both directions extend one list of pages, which lasts as long as the page's size, the text size and the fonts stay as
they are. So turning back to what was laid out before shows the very same page, and forward again the same once more.
When any of those changes, or one goes elsewhere (the contents, a link, the bar), the list is begun anew from the
place. The place itself is never rounded to the new layout: a window resized back and forth shows the same first word
all along. Only pages before the place may then be cut elsewhere than they were.

**Page numbers.** There are none, as nobody knows how many pages a book has without laying it all out. What is shown
is the share of the book, as "37%": the sizes of the chapters before, which the zip's directory says at once, plus the
share of this chapter's text before the place times its size. It is the same on every device and at every text size.
The bar and the contents count by it too.

**Two pages** are shown where the area is wider than high and each would be at least 20 em wide; the place is the
first one's start, and a turn moves by two, counted from the place where the list of pages began. Turning back where
only one page is left before the book's beginning shows that page in the first half and nothing in the second; on from
there is the pair one came from. A page's text is at most 40 em wide, centred in its half.

**Pictures** are drawn at their own size in points, made smaller to fit the page's width and height; one that does not
fit in what is left of the page starts the next. With two pages shown, a picture wider than high that had to be made
smaller covers both when it comes at the start of the first; where it comes at the second, it has that one alone, so
that no page is left blank before it. A press on any picture shows it as large as the window.

**Tables** share the width among their columns by what is in them, at least 4 em each, and their cells wrap. They are
cut between rows; a row higher than a page is cut between its lines. One with more columns than fit is shown a row at
a time, each cell after its column's name.

### Who draws them

The styled `Text`, one for each paragraph's part that is on the page, with `Span`s, under one `SelectableText`, and
`Table`'s looks for a table. Selecting, copying, handles and the menu are that component's, over both pages shown; a
paragraph cut between the two is copied as one line.

Not be-sdk-text and the text area below it: they draw Markdown as it is written, with its signs; they hold lines of a
document that scrolls, and none can begin in the middle of a paragraph or end in one.

Pages are measured before they are in the tree. `beui::lay_out_text` measures a text of one font only, so it takes
runs, each with a font, in place of the one string, as a `Text` does (one API: its callers pass one run), and its
lines say their bytes. Guests draw with the native core everywhere, where what it measures is what is drawn.

### Right-to-left books

The package says which way pages go (`page-progression-direction`). In one that goes from right to left the first of
two pages is the right one, the place is the first word of that page, and the left side, a swipe to the right and the
Left key go on. The text itself is as good as beui's: its layout has no bidi yet, which is the bidi step of
projects/be3/plans/deferred/i18n.md, and nothing of it is done here. Vertical text is shown horizontally.

## Turning

- **Keys**: Right, Down, Page Down and Space go on; Left, Up, Page Up and Shift+Space go back; Home and End go to the
  book's ends. Right and Left are as they look, so a right-to-left book has them the other way round.
- **A tap or click** in the outer third of the area on the right goes on, on the left back. In the middle, or on a
  side while something is selected, it only clears the selection. Links and pictures come first.
- **A swipe** sideways turns as the finger lifts; the page does not go along with it. The wheel turns a page a notch,
  and a touchpad one a stroke.
- Holding a finger on a word selects it, as in any text.

There is no animation, on any device: a page turned is one frame. The next and the previous pages are laid out and
their pictures decoded while the present one is read, so on e-paper a turn is one four-grey update. A turn that comes
before a picture is ready shows its page with the picture's room empty, and the picture when it is there. The reader
asks for no refresh of the panel; the button for it stays the desktop's.

Around the page is only one line at the foot, always there: the button for the contents, the chapter's name, the bar
and the share. On a phone the page keeps clear of the dock's stacked bar, as any app's content.

**Text size** is one for all books, with "Larger text" and "Smaller text" in the ⋯ menu and Ctrl with + and −: an
unfrozen layered settings kind, `BookSettings`, which the device's profile holds (`LayeredSettings::this_device`),
since a PineNote wants another size than a phone. Unset it is the device's body text. Nothing else can be set: no
fonts, margins or colours.

## What has been read

**The guess.** A page counts as read when it was up for at least a third of the time its text takes at 20 letters a
second, or 8 of Chinese or Japanese, and for at least 3 seconds: some 30 seconds for a full page of a paper book, ten
for a short paragraph's. Both pages shown count as one. The time runs only while the editor is visible, and starts
anew each time the page comes up. So flipping through marks nothing, and a book left open marks the one page it lies
at. It is settled as the page is turned or the book closed or hidden, never while the page is up, so nothing on the
page changes as one reads. The bar takes what just counted from the reader itself, in the frame of the turn, and not
from the block once it was written: a turn stays one update on e-paper.

**What is stored.** An owner-only settings kind, `BookReads`, in be-type-book, as `ChatReads` in be-type-chat is:
readable by that account alone, not by administrators or the server, and synced to its devices. It is a map from
`book/device` to

- the place the device last had that book at, with when;
- the parts read: from one place to another each, sorted, those that touch made one. Reading a book through is one
  part, and turning up here and there a few dozen.

Each device writes its own entry, so two never overwrite each other, and what is shown is all of them together. A
write adds the parts read to those stored, so a book open in two tabs loses nothing. An entry is written when a page
has counted or been up for 2 seconds as it is left, and when the book is hidden or closed, never for each page flipped
past.

**Where a book opens**: at the place that is latest by its time, whichever device wrote it. A book that is open does
not move by itself when another device reads on. It is not kept in the tab's view state beside that: two places for
one thing would disagree.

**Where one was.** The bar at the foot is the whole book by share: what was read is filled, a mark stands at the
place, and a press on it goes there. Above the contents are up to two rows that go back:

- "Furthest read, 41%": the end of the last part of the book with at least 6,000 bytes of text read in one go, some
  three pages, so that a page lingered on somewhere does not count. With none that long, the end of the last part;
- "Before that, 12%": the end of the longest part read, if that is another one.

After one went elsewhere (by the contents, a link, the bar or these rows), the line at the foot has "Back to 12%"
until it is pressed or the book closed; Alt+Left and the system's back do the same.

It can be wrong at times, and is only ever a help: nothing else follows from it.

## The contents

beui's `Popover` from the button at the foot, which is a sheet where a finger opened it
(projects/be3/decisions/beui_anchored_popups_sheet_on_finger_touch.md): the two rows of "Where one was", then the
book's own entries, nested as it has them, scrolled to the one the place is in. Each has its share of the book and a
short bar with what was read of it, from its place to the next entry's. An entry that names an `id` within a chapter
needs that chapter converted to have a place; they are converted in turn once it is open, and until then such an entry
has the chapter's place. A book without contents lists its chapters by their first heading, or else "Part 3".

## The dictionary

**One comes with be3**: Open English WordNet's 2025 edition (https://en-word.net, CC BY 4.0, and WordNet's own licence
for what it is made from), 128,009 entries with 107,519 meanings. With two examples a meaning it is 11.3 MB of text,
and 3.8 MB packed with zstd in pieces of 64 KB. It is the same on every platform, works offline and sends nothing
anywhere. It is English alone; a word it lacks says so: "“Haus” isn't in the English dictionary."

Not the platform's own: Linux, the PineNote, Windows and the web have none to ask, so ours is needed in any case.
Android's "define" hands the word to another program, which sends it on; macOS' would be a second look and a second
way, which the VMs agents run in cannot test. Not an online one: a word would leave the device. Other languages would
be files of the same form, from Wiktionary (CC BY-SA), once somebody asks.

**Its file**: be-tool-dictionary makes it in the build from the archive pinned in third-party/dependencies.json: an
index of the entries, irregular forms included, and the meanings in packed pieces. be-lib-dictionary reads it:
`look_up(text)` gives each word that matches with its part of speech, meanings and examples. It tries the text as it
stands, in lower case, its irregular form, then English's regular endings (WordNet's rules: "running" finds "run"),
and a word of several parts ("give up") as one. The file is staged beside the apps, once.

**Who answers**: one new call for every app, `look-up(text)` in `be3:app/host-services`, which the root answers from
the file, along the way `read-data` goes. An app cannot read it itself, as it reads only its own data. The root reads
the file at the first word asked for and keeps it. On the web that downloads it whole, so the server never learns the
word, and the page's service worker keeps it for offline. The credit its licence asks for stands under each answer.

**In beui** it is a thing of text, not of be3: `provide_dictionary` takes an async function from a text to its
entries. Where one is provided, both menus of text, `TextContextMenu`'s (areas and fields, but not a masked one) and
`SelectableText`'s, have "Look Up" for a selection of at most 60 bytes in one line, in the toolbar on touch and in the
menu of a right click. The answer is beui's `Popover` at the selection, and so a sheet after a finger. Without one the
item is not there. be-sdk-beui provides the host's for every editor, and the roots for their own text; beui-demo one
of a few words.

## Steps

### 1. The converter

be-worker-book and be-worker-book-convert, as "Conversion" has them, with no app yet. Tests call `run` on books made
in the test: each row of the table, several pictures in a row without alternative text, both ways a cover is named, a
broken document, both kinds of contents, every sign of copy protection, sizes that lie. One checks for each that the
text the converter counted is the text comrak reads from the Markdown, block by block. Report how long `Open` and a
chapter take for the Gutenberg books above (not checked in), in release.

### 2. Measuring runs

`lay_out_text` takes runs, on both cores, as "Who draws them" has it; every caller moves over. Its tests: a styled
`Text` and what was measured have the same lines, over random runs and widths, also for a part that begins at a line's
start.

### 3. The app, with its pages

Depends on: steps 1 and 2.

be-type-book and be-app-book: opening, places, pages in both directions, two side by side, all ways of turning,
right-to-left order, the line at the foot with the share and the bar without what was read, the text size, the two
refusals, a preview with the book's cover. Links, tables and pictures stand as their text. Tests: over random books,
sizes and turns, no word is skipped or shown twice, back and forth shows the same pages, also from an odd page and
from right after a heading, and a resize keeps the first word; `settles_at_once` on the e-paper tablet for a turn by
tap, swipe and key. The guide projects/be3/guides/books.md, and what projects/be3/guides/pinenote.md and
projects/be3/plans/deferred/blocks_in_programs.md say of reading EPUB files. Two tests take an `.epub` as a file no
app claims and need another: `a_picked_file_becomes_a_block_of_the_type_that_claims_it` (be-host-stack) and
`a_file_with_no_editor_of_its_own_opens_in_the_program_for_its_extension` (be-app-workspace). Measured in release: the
first page of *War and Peace* is up no more than 20 ms after that of a book of one chapter and the same file size.

### 4. Links in a text

beui's `Span` takes `on_press`, which makes it a link on both cores: the pointer's shape, a press by mouse, finger and
key, a Tab stop, and a link to a screen reader, while a drag over it still selects. It is in beui-demo and
projects/be3/guides/beui/text.md.

### 5. Links, footnotes, tables and pictures

Depends on: steps 3 and 4.

As "What becomes of…", "Pictures" and "Tables" have them, with "Back to" in the foot's line. Tests as in step 3 with
these among the random blocks, runs of pictures too, and that a book of 300 pictures never holds more of them than
those of the pages beside the place.

### 6. The contents

Depends on: step 5.

The popover, with each entry's share of the book, but without what was read.

### 7. What has been read

Depends on: step 6.

`BookReads`, where a book opens, the bar's filling, and in the contents the two rows and each entry's bar. Tests with
the test's clock: reading, flipping, a run of pages with a picture alone, a book left open, hidden while open, two
devices at once, two tabs of one, and somebody who opened it elsewhere and finds back; and `settles_at_once` for a
turn that makes a page count.

### 8. The dictionary

Look Up everywhere. Not at the same time as a step of projects/be3/plans/a_smaller_app_protocol.md, which changes the
same interface. The file, be-lib-dictionary, the call, `provide_dictionary` and the menus, in one, as none is of use
without the others. Tests: the forms of words; the item in an area, a field, a selectable text and a password's field;
by touch and right click; in a text block and a chat through the host; the web page offline after the first. It
records in projects/be3/decisions/ why the dictionary is ours. Report what it adds to each download.

### 9. The whole against the list

Depends on: steps 7 and 8.

Read a book in the release build headless as the PineNote runs it, on a phone's size and a desktop's, with long,
illustrated and right-to-left ones. Go through the user's list at the top of this plan point by point, mend what falls
short, measure opening and turning, and look at the recorded turns with `drive epaper`. Then this plan goes.
