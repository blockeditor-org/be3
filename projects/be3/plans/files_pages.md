# The settings go into pages, and rows between pages and out to tabs

An app opens pages of its own that lie over one another in a tab, and the files do
(projects/be3/guides/apps/host_services.md, Opening blocks and pages;
projects/be3/decisions/an_app_asks_for_a_page_as_it_opens_a_block.md). What is left is the settings, whose pages open
beside their list instead, and what is carried between two pages of the files or out of one. The line counts are
estimates.

## Design

### The settings

- **Over the page it was opened from:** every row, and every Open button, that leads to settings: Display, Input, Key
  remaps, Default editors, Tags, Prefixes, Home, Devices, Storage, the organization's policies, Offline, a profile, and
  the settings of a workspace or of a block above. Each says `Over`, and nothing else is written for it.
- **A document, as today:** a tag's block, the remapper's program, a pinned block.
- **The first page of a tab:** Settings from the root's menu and palette, and a folder's or a workspace's settings from
  its menu, as also Tags opened from the files. Nothing lies beneath it, so a pane shows no Back. On a phone, Back leads to what it was opened from, as from every
  document.
- **The list marks no row any more** as the page shown beside it: a page covers its list. `page_shown`, `kind_shown`,
  every `shown` handed down for them and `Focus::editor`, which nothing else reads, go with the two paintings. The rest
  of `each_setting_opens_as_a_page_beside_the_list` stays, renamed, and checks that each request says `Over`.
- **Going into a block in Storage** stays a zoom of the picture, with its own way up: it is one page.

### A row dragged out

It opens where the dock would put a tab, a document as well as a container. Today the dock's places take only its own
tabs and panes.

## Steps

3. **The settings' pages.** The requests say `Over` or `Tab`, rows and buttons get Open in new tab, and the marks go.
   Nothing in the dock, the shell or the host changes but `Focus::editor` going. Done when: host tests at both sizes go
   Settings, Devices, a profile, back by Back and by the path; one opens Storage in a tab of its own; one opens a
   folder's settings from its menu and Tags over them; one opens a tag's block, as a document;
   one chooses Settings in the root's menu while Display lies over them.
   `on_a_phone_short_swipes_…` swipes between documents instead, and `a_settings_page_of_the_same_block_…` says what
   holds now. Crates: be-app-settings, be-sdk-api, be-sdk, be-sdk-shell, be-host-tests.
4. **Carrying between two pages of the files.** What is carried in from another files page lands only on a row that is a
   folder today: it also lands on the page itself and among its rows, as the page's own rows do. Done when: a host test
   moves a file between two folders side by side by dropping it on the other's page. Crates:
   be-app-file-tree.
5. **A row dragged out to a tab.** The dock offers its places to a carry its owner says it can open. Done when: a host
   test drops a folder and a document at a pane's edge and into its row. Depends on: step 4. Crates: beui-dock-host,
   be-sdk-api, be-sdk-beui-dock, be-sdk-root, be-sdk-shell, be-app-file-tree.

About 80 lines go: the marks in the settings.
