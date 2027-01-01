# An app asks for a page as it opens a block

What the files and the settings go into is a page over the one it was opened from, in its tab. The request that opens it
says so (`OpenRequest::page`): the block in the editor named, over the page the request was made in or in a tab of its
own. The shell's dock has the pages, with one bar and one Back for all of them, and any app has them by asking,
with whatever it is written. The dock shows no path: a folder's page tells the folders above it itself, from the
blocks' parents, and other pages have none.

Rejected:

- **A list of the apps or editors that have pages**, in the shell or in the manifest: the request says it, for any app.
- **A path on every page, from the blocks' parents:** Devices is the block Settings is, and an organization's policies
  are in no block of the person's.
- **A back of the files' own, inside their tab:** the dock's bar can't know of it, so a phone had two.
- **A dock of the files' own, joined in its tab:** its pages would be panes and tabs of that dock, so a folder could
  not be a tab beside a document without a second way to open it.
- **A view block for each page:** each click on a folder would write one, and how a folder is arranged would be lost
  with it. The pages of a tab share one view.
