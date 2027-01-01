# A file is its media type and bytes

Decided in January 2027: text, images, PDFs, audio and any other file are to be blocks of one type, which
holds a media type and bytes and nothing else. The media type chooses the editor. Not built yet:
projects/be3/plans/one_file_type.md.

What describes a file's content goes in the block's metadata only if a list of files shows it: its name,
icon, media type, and an image's size and thumbhash. What only an editor wants is worked out from the
bytes, as a text's indentation is, or is the editor's own view state.

## Why

- Whether bytes are a text or an image is a matter of who reads them: a file changes its kind or opens in
  another editor without becoming another block.
- A new kind of file needs an editor and no type, so no format to freeze.

## Rejected

- **Text, already frozen, with a media type added.** Image and file are frozen too and need decoders in any
  case, so text costs only one more, and the new type carries no field nobody writes.
- **Fields for what some files have** (size, source name, indentation): each is a part of a frozen format,
  for the sake of a few kinds.
- **Indentation in metadata**: no list shows it.
- **Carrying PDFs and audio over**: their types are not frozen.
