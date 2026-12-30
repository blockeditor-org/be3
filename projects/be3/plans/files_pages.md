# Rows of the files out to tabs

An app opens pages of its own that lie over one another in a tab, and the files and the settings do
(projects/be3/guides/apps/host_services.md, Opening blocks and pages;
projects/be3/decisions/an_app_asks_for_a_page_as_it_opens_a_block.md). What is left is what is carried out of a
page of the files.

## Design

### A row dragged out

It opens where the dock would put a tab, a document as well as a container. Today the dock's places take only its own
tabs and panes.

## Steps

5. **A row dragged out to a tab.** The dock offers its places to a carry its owner says it can open. Done when: a host
   test drops a folder and a document at a pane's edge and into its row. Crates: beui-dock-host,
   be-sdk-api, be-sdk-beui-dock, be-sdk-root, be-sdk-shell, be-app-file-tree.
