# The same id is the same file

Decided: a block keeps its id wherever it goes: to an account on a server, off it again, and from one account to another.
Attaching an online account to an offline one (projects/be3/guides/blocks/client.md, "Attaching a local account") sends what is there under its
own ids. Files the server has under another account are handed over by that account, or the attach stops.

Why: new ids mean rewriting content, the text a person wrote included, and everything elsewhere that names the old ones
stops finding them. With the same ids, two copies that went apart are merged by their history as any two devices' are.

Only what a person asks for as a copy gets new ids (`files::import_copy`: Unlink's copy, a drag with Copy, a template, a
slide). Importing a `.block` file still gives new ids too; whether it should is open.

Rejected: bringing such files in as copies under new ids, which also loses their history. An organization of its own for
each account, so that two accounts could hold one id: sharing and contacts between people rest on the shared one.
