# A command is one `Action`, run by its view and id

A view offers its commands as `Action`s in its `ViewState`, and its menu is a tree that names them.
Every menu, wherever it is shown, the command palette and a driver run one with
`app-input.run-action` (view, id, anchor). An app that shows the menu of something it placed asks the host
to (`ShellMessage::RunAction`), naming the child or the dock tab, since it knows no other instance.

## Why

- A menu's command and a described action were one thing in two types, and were run five ways, each
  carried separately through the docks, the placers and the root.
- What a menu alone decides (its own wording for a command, a radio mark, whether it is pinned
  outside the menu) is in the menu's entry, so two menus may show one action differently.

## Rejected

- Naming the screen that described the action: a tab's menu is shown while its view has no screen.
- Sending a menu's action only in the menu when the view does not describe it: two places to look
  an id up. It is in the view's list, not live, so the palette leaves it out.
- Folding accessibility's node actions in: they act on a node of the description (focus, scroll,
  set a value), not on a command.
