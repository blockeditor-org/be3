# Vision

What BE3 is meant to become. This document covers the destination only: it does not say what is
built, how it is built, or in what order. "Must" marks what BE3 fails without. "Should" marks what
it aims for and may give up for a good reason.

## 1. Purpose

Every application saves its own files, then builds its own collaboration, sharing, permissions,
accounts, undo, history and search, or goes without them. People pay for that twice: their work is
split across services that don't work together, and most software never gets these things at all.

BE3 is a new base for personal computing. Everything a person makes is a **block**, and every block
gets those features from the platform instead of from its application. Work belongs to the people who
made it, stays private to those they choose, and opens in any application that understands it.

If BE3 succeeds, a small app written by one person over a weekend has collaboration, offline use,
sharing and history as good as the best products of large companies.

## 2. Who it is for

- **People who keep and share documents.** Those who use Google Docs, Notion or Obsidian today, for
  themselves, their family or their team. They come for the apps and never need to know what a
  block is.
- **Teams and organizations** that want shared work without handing its contents to a vendor.
- **Developers** who want to write an app and not the infrastructure under it.
- **People who want a computer of their own**, on which all of this is the desktop itself.

When their needs conflict, the first group wins. A platform nobody uses for its apps attracts no
developers.

## 3. Principles

In order. When two conflict, the earlier one wins.

1. **Never lose work.** A power cut may cost the last moments of typing. It must never cost hours of
   work, or a file someone has had for years, and neither may a conflict, a lost connection, an
   update or a mistake. What was done can be undone. What was deleted waits in the trash long
   enough to notice a mistake, and is then removed for good without anyone having to empty it.
   History thins out as it ages, dropping the many small steps in between and then old versions.
   What a person has not deleted stays, in its current version and in any version they chose to
   keep.
2. **Private by construction.** Whoever runs the server can't read what is stored on it. Where a
   feature can't keep that promise, the product says so where the person decides to use it.
3. **The person is in control.** We must not be able to push anyone out. Someone who dislikes a
   change can go back to the version before it and keep working, because old versions keep running.
   They can write and run apps of their own with no restrictions, run their own server, and replace
   any part of the system down to the bootloader, wherever the device allows it.
4. **Works offline.** The network makes BE3 better but is not needed to work. Being offline is a
   normal state, not an error.
5. **Fast.** Opening, typing, scrolling and drawing feel immediate, on a modest phone and in a very
   large document.
6. **The same everywhere.** A person's work opens, and can be edited, on every device they own, as
   far as the device's maker allows.
7. **Approachable and deep.** A newcomer can start without setup or a manual, and it is hard for them
   to end up in a confusing or broken state. The power user's features are all there too, found as
   they are needed. There is no "advanced mode" switch between the two.

## 4. Blocks

A block is one thing a person made or keeps: a note, a drawing, a table, a conversation, a folder, a
photo, a game world, a link to something elsewhere.

Every block must:

- have a name, a place, an owner and a list of who may do what with it;
- be linkable from any other block, with links that survive renames and moves;
- be findable by its name;
- have a history that can be browsed, compared and restored, in full detail for recent changes and
  more coarsely further back;
- take part in version control: two versions that grew apart from a common one can be compared and
  merged, even if for some kinds of block merging only means choosing a side.

Other abilities are for each app to offer or not. Being shown live and editable inside another block
is one, so that a drawing in a note is the drawing and not a picture of it. Having its contents
searched is another, which a password manager would rightly refuse. BE3's own apps should offer
nearly all of them wherever they make sense.

### 4.1 What the platform provides

The platform offers its services as layers. A block uses as many as suit it, and gets the guarantees
of those it uses.

1. **Identity, organization and sharing**: who people are, where the block lives and who may reach
   it. Every block has these, even one that is only a link to another service.
2. **Connection**: bringing the people in a block together, so that their devices can talk directly.
3. **Storage and history**: private, durable, versioned contents of any size, with changes made
   offline merged later. What a block only links to has whatever history its own service keeps.
4. **Live collaboration**: everyone sees each other's edits and presence as they happen. An app may
   bring its own way of doing this and keep the layers above.
5. **A ready-made document model**: collaboration, merging and undo without the app's author having
   to think about any of them.

### 4.2 Files from elsewhere

BE3 must accept any file, including kinds it doesn't understand. Those are stored, shared, versioned
and searched by name like anything else, and open in the program that does understand them where
there is one. Where two people's changes can't be merged, BE3 warns before they collide, shows both
versions when they do, and keeps the one not chosen.

Export to other formats is a feature to weigh for each kind of block, worth building where a good
format exists. Plain documents must have it.

## 5. Working together

- **Sharing is one idea.** The same few levels of access work for every block, whether shared with
  one person, a team or anyone holding a link. Sharing a folder shares what is in it.
- **A link is enough.** Someone sent a link should be looking at the block within seconds, in a
  browser, with nothing installed. If its owner allows it, they need no account either.
- **No reach to strangers.** Every relationship starts outside BE3, with a link one person gives
  another. There is no directory of people, no public feed and no way to message someone who
  didn't invite it. The app store (section 6) is the one place where strangers' work is on show,
  and people go to it; it doesn't come to them.
- **Authorship can be trusted.** Who wrote something can be checked, not merely claimed. Neither the
  server nor another member can put words in someone's mouth.
- **Shared doesn't have to mean fully visible.** A block can be run by one member for others who see
  only their part of it: a game with hidden cards, an exam, a private poll.
- **Notifications serve the person.** They come only from what a person chose to be part of, are
  easy to silence, and reveal nothing to the services that carry them.

### 5.1 History and versions

Version control is one of the best tools programmers have, and almost nobody else gets it. BE3 must
bring it to everyone. Trying an idea on a separate copy, seeing what changed and bringing it back
should be as ordinary as making a folder, for a novel or a floor plan as much as for code.

It has no traps: nothing is ever "uncommitted", conflicts wait until someone is ready to resolve
them, and every step can be undone. The history of one document and the versions of a whole project
are the same idea at two sizes. It must also be good enough for programmers to prefer it, including
for BE3's own source.

### 5.2 Organizations

An organization can set policies, manage members and recover its work when someone leaves. What is
kept inside an organization is the organization's, and its administrators' powers over it are
visible to its members.

A person's own work belongs outside it, in a separate organization of their own, which no other can
read, restrict or delete. Where an employer manages the device itself, that separation isn't enough:
personal work then belongs on another account and another device, and BE3 should say so.

### 5.3 Delegated access

A person can give a program access to a chosen part of their account: a script that runs every night,
a machine that serves a terminal, an AI agent working on a project. The program has an identity of
its own, reaches only what it was given, works on the same blocks as everyone else, and leaves a
history showing what it did. The person who made it can see its access, undo its work or end it at
any moment.

AI agents are one use of this and get no special standing. BE3 favours no AI provider, works
completely with none, and sends nothing to one unless the person asked for it.

## 6. Apps

Everything a person edits or views is handled by an app, including what ships with BE3. First-party
apps use the same means as anyone else's. If one needs something others can't have, the platform is
missing something.

- **Anyone can publish an app**, without our permission or involvement. We run a store, where people
  can find good apps, but it is never the only way to get one.
- **Opening is safe.** Seeing a block sent by a stranger, in an app written by a stranger, must not
  put a person's device or other work at risk. Installing an app is a separate, deliberate step that
  gives it more trust.
- **Apps get only what they are given.** An app reaches the blocks and services a person allowed and
  nothing else. Anything that lets data leave the device is asked for in plain language.
- **Apps can't disappear.** Installing an app puts it in the person's workspace, as a block like any
  other. It and its earlier releases stay, whatever becomes of its publisher or the store, so what
  was made with it can always be opened. BE3 can't promise this for an app that is only a link to a
  web service, or that ships only for particular machines, and says so before it is installed. An old
  app may lose dangerous abilities, such as reaching the network, but it keeps running.
- **People choose their apps.** Several apps may edit the same kind of block.
- **Any technology.** Apps may be written in any language and with any interface toolkit, including
  web technology. BE3 offers a toolkit of its own that makes a good app the easy result, and never
  requires it.
- **Outside products can connect.** A product with its own site and login can work with a person's
  blocks where they already are, on whichever server, limited to what that person agreed to.
- **A stable platform.** Once apps from others are welcome, an update to BE3 does not break them.

## 7. First-party apps

BE3 puts forward only apps that are really good. One we maintain that isn't there yet is distributed
separately or kept out of the way, never offered beside the good ones.

### 7.1 Core

These decide whether anyone uses BE3.

- **Files.** Where everything is found and organized: folders, search, recent work, shared work and
  trash. As familiar as a file manager, and as quick as typing a name. People who live in one app
  should also be able to start there instead.
- **Text.** Notes and long documents, from a shopping list to a book, and code. Quick to open,
  pleasant to write in, and as good for links between notes as the best note-keeping apps.
- **Canvas.** An endless surface for sketching, diagrams and thinking together, as quick to reach for
  as a sheet of paper. It shows only the tools the task needs, so deeper kinds of 2D work can be
  modes of it (section 7.3).
- **Database.** Structured information that a person can shape without being a programmer, seen as a
  table, a board, a calendar or a map. Good enough to run a project on.
- **Chat.** Conversations beside the work they are about, private to their members.

### 7.2 The desktop environment

What a complete and useful computer is expected to have, on a phone, a folding phone, a tablet, a
laptop, a desktop or a headset, each fitted to that device. These include settings, a calculator, a
clock, a calendar, a camera, maps, a web browser, a terminal, a book reader, and viewers for photos,
music, video and PDF.

### 7.3 The productivity suite

Full tools for particular kinds of work, for those who need them:

- **Presentations**, from making the slides to showing them to a room or to people far away.
- **Video editing**, fully featured.
- **Vector graphics**, fully featured, probably as a mode of the canvas.
- **Pixel art**, fully featured, probably as a mode of the canvas.

### 7.4 Games and experiments

Games, 3D worlds and other experiments show what the platform can carry beyond documents. They
should push the platform forward, and must never slow the core apps down.

## 8. Where it runs

- **Linux, Windows, macOS, Android and the web** are all first-class. None is a cut-down companion to
  another. The interface follows the habits of the device it is on: touch, pen, mouse and keyboard
  are each a complete way to use it.
- **iOS is a companion.** BE3's own apps should be as good there as anywhere, but Apple's rules rule
  out part of the vision: people can't go back to older apps or run their own, only some apps from
  others can run, and those that do run slower. For a good experience on iOS, the maker of an app
  will need to ship it in Apple's store as an app of its own, connected to the person's blocks.
- **The web needs no apology.** In a browser, BE3 behaves as a good web page does: it loads quickly,
  its text can be selected and found, and browser and accessibility tools work with it.
- **BE3 as the computer.** On hardware a person chooses, BE3 is the whole desktop: it starts with
  the machine, manages its windows, displays and settings, and runs ordinary programs beside
  blocks. A person's desktop is then available wherever they sign in.
- **Unusual devices.** E-paper tablets and headsets are worth supporting where BE3 can be better
  than what they ship with. In a headset, the same work is laid out in space. It is not a separate
  product.

### 8.1 For everyone

BE3 must be fully usable with a screen reader, by keyboard alone, and at any text size. It must work
in any language and writing direction. These hold for apps by default, so an author has to go out of
their way to break them.

## 9. Servers and trust

- **Anyone can run a server**, with every feature and without contacting us. One person with a small
  machine should be able to keep one running.
- **No server is needed** for someone who keeps their work on one device. They can add one later
  without starting over.
- **One client, many servers.** A person can use accounts on several servers side by side.
- **The server is not trusted** with the contents of blocks, or to say who someone is. It should
  learn as little as it can about the rest, and what it does learn is documented plainly.
- **Keys must not be a burden.** Adding a device or recovering an account must be something an
  ordinary person can do without help. They are told clearly, in advance, what can't be recovered.
- **What is saved stays readable.** From the first public release, every later version opens
  everything an earlier one saved.

### 9.1 Abuse

Private storage and public links can be misused, and whoever runs a server can't look inside to
check. The answer starts where things become public: anyone who can open a block can report it, along
with what is needed to see it, and links posted openly on the internet can be looked for and
followed. What people keep to themselves or share privately stays unseen.

## 10. What it will not be

- **A social network.** No public profiles, followers, feeds or discovery of people.
- **An importer of every service.** It can link to work kept elsewhere, but does not try to mirror
  other products.
- **A platform only for programmers.** Anything that can be done only by writing code or running a
  command is unfinished for everyone else.

## 11. How we will know

Each of these is a level of trust that people give BE3, and each rests on the one before.

1. **Someone keeps their own notes in it**, and would not go back.
2. **They share it with people who don't care how it works**, and those people stay.
3. **A team runs its work on it**, as this project does.
4. **A stranger publishes an app** that people use, and never needed our help.
5. **Someone's computer runs it**, and they don't miss what they had before.

## 12. Open questions

- How much version control can someone who has never heard of it use, and in what words?
- How does a person tell at a glance which guarantees a block keeps, when an app brings its own
  collaboration or the block lives in another service?
- How does an older version of an app, which a person chose to keep, work on a block that a newer
  version has since changed?
- What does an app have to be to appear in the store, who decides, and how much may its publisher and
  its users say to each other there without it becoming a way to reach strangers?
- Should a person's own device check what is behind a public link, and report it automatically? It
  would catch more abuse. It would also have software reporting on the person it works for, which
  sits badly with the second and third principles.
