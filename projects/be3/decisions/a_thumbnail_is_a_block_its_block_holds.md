# A thumbnail is a block its block holds, drawn only when a place asks

A block's picture for the files' tiles and other previews is a block of
`be_block_graph::THUMBNAIL_TYPE` under the block it pictures, named by the block's
`THUMBNAIL` metadata reference and held like a search index (projects/be3/guides/blocks/host.md,
"Thumbnails"). It is current while its header's `source` (the manifest root the block's head
holds) and `app` are still the block's, and drawn again only when a place
shows it and finds it stale. Its header also says whether it was drawn in a light theme: a picture for a
theme of the other kind is kept beside it, on the device that drew it alone, while it is current.

## Why

- A block of its own keeps its source's history and head out of every render: later renders
  replace the thumbnail's content and never touch the source.
- The server knows it by its type and parent, so it holds it to exactly its source's access:
  it is never readable by someone who cannot read the block.
- It is shared only if the editor that drew it was given nothing of any other block: no content, name,
  nor what a listing says. Whoever reads the block may then read all its picture shows, whatever is
  moved, shared or taken back later. Any other (a folder's, a board's, a text's that names a block it
  links to) stays on the device that drew it, which draws it once. The stack counts what it gave, so
  no app can forget to say.
- Keying it on the content alone keeps a rename, a define (the `THUMBNAIL` define itself) or a
  settings change from making it stale.
- Drawing only for a place that asks makes the cost follow what is looked at.

## Rejected

- **An image block as the thumbnail.** The server cannot read metadata, so it could not tell a
  thumbnail from an image a person put under a block, nor hold it to its source's access; it
  would also be offered to image editors, carry its own derived metadata, and be listed wherever
  images are.
- **The picture in the source's metadata.** Metadata rides in every commit of the source, so
  every render would be a commit of the source (moving its head, which would make the thumbnail
  stale at once), need a seal of its open session, and grow its history.
- **A derived metadata key, as the thumbhash is.** Derived metadata is computed by the type's
  module from content, which cannot draw: drawing needs the editor's app and a GPU.
- **Keying staleness on the head commit.** The define that names the thumbnail, and every rename,
  move the head without changing what the preview shows.
- **Drawing again when an app is updated.** Every deploy would redraw every thumbnail; a
  thumbnail keeps its look until its content changes.
- **Drawing on every head change, or a whole folder when it opens.** Only a place that asks
  draws.
- **Sharing a picture of other blocks where all its readers may read them.** What is beneath a block
  may be read by its readers, but a picture shows names, rows and labels besides the blocks inside it, a
  block may be moved out or a grant taken back after the picture is stored, and one waiting in the outbox
  goes out unchecked. Each needed a rule of its own.
- **A picture for each set of readers**, or one drawn with what not all may read left out: what each
  reader may read changes with no edit of the block, and the editor's app cannot draw as another.
- **Viewers writing shared thumbnails.** Someone who cannot change a block would change what
  everyone sees of it; a reader without Edit keeps its picture on its device alone.
- **Keeping a picture of a live preview once its block is saved.** A live preview is laid out
  at its place's size, not the thumbnail's, so keeping one needs a second offscreen render of
  the editor; and a save can land between the frame and the read of its source, marking a
  picture of older content current. A stale thumbnail is drawn again when next shown instead.
- **A picture for each kind of theme, or a background in it.** Two would double what is kept and
  synced for the few who look at one block in both; a background would hide what a preview lies
  on, a canvas or a card.
- **Thumbnails of artifacts**, until "dynamic artifacts" are decided: an artifact already names
  its source with a metadata reference (`ARTIFACT.source`).
