# One editor

Depends on: projects/be3/plans/simpler_code.md step 1.

The interface step 2 of projects/be3/plans/simpler_code.md is to build: what an app's author sees of the
app they write for. It is written down first, to be agreed to before it is built. No code of it exists.

Today an author meets five objects that overlap: `EditorHost` (231 public functions), `EditorCore`,
be-sdk-beui's `Editor`, `Blocks`, and `BlockGraph` under it. The same thing is reached several ways
(`editor.host().account_id()`, `editor.blocks().account_id()`), and what arrives is read by a watch, a
getter, a trigger and a `take_…` that go together only by convention.

At the end there is one `Editor`. Three rules say how all of it works; the rest is a list of names.

## The three rules

**1. What you ask is a method.** What answers later returns an `Asked<T>`, a future.

```rust
editor.open(OpenRequest::of(block, block_type));
editor.then(editor.paste_blocks(&ids, editor.here()), move |pasted| add(pasted));
```

**2. What you read is a `Live<T>`:** the value now, and a call when it changes.

```rust
impl<T> Live<T> {
    pub fn get(&self) -> T;
    pub fn on_change(&self, run: impl Fn() + 'static) -> Subscription;
}
```

Taking a `Live` is what has it fetched; there is no `watch_x` to call first. One without a parameter (the role, the
members, the displays) stays fetched for the editor's life once read, so a view shown again never starts empty; one with
a parameter (a block, a query, a search) goes with its last holder. Both as today. What is still on its way is a
`Live<Ready<T>>`, where `Ready<T>` is `Result<T, Pending>`: loading, or failed and why.

**3. What happens is a callback, `on_…`,** which hears each event once, in the order they came. It lasts as
long as the `Subscription` it returns.

- **Set late, it misses nothing.** An event that comes while no callback is set is kept, and the next one set
  hears everything kept, in order, before the function that sets it returns. Of a reveal only the last is
  kept, as an older one means nothing. So an app sets a callback once it can act on what it hears.
- **A second one hears only what comes from then on.** What was kept went to the first. After that each event goes to
  every callback set, in the order they were set. Once the last one goes, events are kept again.
- **It may do anything to its own subscription.** If it drops it, the call that is running ends as usual and is the last;
  events of the same turn that it has not heard go to the other callbacks, or are kept if there are none. One it sets
  for the same event while it runs is a second one: it first hears the next event. A callback of
  another's that it drops isn't called again, not for this event either.
- **It is called in the editor's turn:** as the app takes in what came, just before the editor's
  frame, or in place of one for an editor that gets none (a host component). So a callback never
  interrupts other code of the app, and what it changes is in the frame that follows. `on_change`
  is called in the turn too. The answer to an `Asked` is not held for a turn: it runs as it comes, also
  while the editor is hidden, as now.

With beui, a `Live<T>` is read in two ways, and a callback lasts as long as the scope that sets it:

```rust
let can_undo = editor.history(block).signal();  // a Memo, to hand to a component or a closure
let label = editor.info(block).read();          // the value, tracked by the effect or memo it is read in
keep(editor.on_channel(move |event| ...));      // until this scope goes
```

`Editor` is `Copy`: a name for the editor, which be-sdk keeps until the host closes it. Its callbacks and the
answers it waits for end with it, so nothing of the app runs for a closed editor.

## The interface

Everything an app may do without beui. All of it is on `Editor`, in be-sdk. `Uuid`s name blocks, types and accounts.

### Which editor this is

```rust
fn block_id(&self) -> Uuid;            // the block it shows
fn here(&self) -> BlockParent;         // that block, as the parent of what is made in it
fn view_block(&self) -> Option<Uuid>;  // where its view state is kept
fn client_id(&self) -> Uuid;           // this device
fn account_id(&self) -> Uuid;
fn organization_id(&self) -> Uuid;
fn page_origin(&self) -> String;       // empty but on the web
fn role(&self) -> Live<Option<Role>>;  // the account's, in its organization
fn link_base(&self) -> Live<Option<String>>;
```

### Reading and changing a block's content

```rust
fn content<C>(&self, block: Uuid) -> Content<C>;     // its own or any other's
fn view_state<K>(&self) -> Live<Ready<Option<K>>>;   // what this view remembers: scroll, what is open
fn set_view_state<K>(&self, value: Option<&K>);
```

`Content<C>` reads and edits, and is today's `LiveContent` as it is (`read`, `operate`, the gestures, `append`,
the log, `on_change`), but for `take_appended`, which goes: where an append went shows in the log, and one
refused in `with_refused`. `take_projected` stays, with `record` and `stop_recording`: the edits a text has yet to take in
are no event but something it reads when it is ready (see below).

### Other blocks

```rust
fn blocks(&self, query: BlockQuery) -> Live<Ready<Vec<BlockInfo>>>;  // children, references, roots, ...
fn block_ids(&self, query: BlockQuery) -> Live<Ready<Vec<Uuid>>>;    // changes only as the list itself does
fn block_sizes(&self, query: BlockQuery) -> Live<Ready<HashMap<Uuid, BlockSize>>>;
fn info(&self, block: Uuid) -> Live<Option<BlockInfo>>;
fn access(&self, block: Uuid) -> Live<AccessLevel>;
fn members(&self) -> Live<Ready<Vec<BlockMember>>>;
fn block_types(&self) -> Live<Ready<Rc<BlockCatalog>>>;
fn search(&self, search: Search) -> Live<Option<SearchResults>>;
fn stored_head(&self, block: Uuid) -> Live<Ready<HeadRead>>;
fn artifact(&self, block: Uuid) -> Live<Option<ArtifactState>>;

fn create<C>(&self, content: &C, parent: BlockParent) -> Uuid;
fn create_block(&self, new: NewBlock) -> Uuid;       // with a name, an id, or content already written
fn create_of_file(&self, file: &StoredFile, parent: BlockParent) -> Uuid;
fn replace_content<C>(&self, block: Uuid, content: &C);
fn set_name(&self, block: Uuid, name: Option<String>) -> Result<Uuid, String>;
fn define(&self, block: Uuid, definition: Definition);
fn set_parent(&self, block: Uuid, parent: BlockParent);
fn place_block(&self, block: Uuid, block_type: Uuid, parent: BlockParent, linked: bool) -> Uuid;
fn move_block(&self, block: Uuid, block_type: Uuid, from: BlockParent, to: Uuid, reference: bool) -> Uuid;
fn reorder_block(&self, block: Uuid, parent: Uuid, from: Option<Uuid>, after: Option<Uuid>) -> Uuid;
fn delete_block(&self, block: Uuid, block_type: Uuid, from: BlockParent) -> Uuid;
fn restore_block(&self, block: Uuid) -> Uuid;
fn unlink_block(&self, block: Uuid, container: Uuid);
fn leave_block(&self, block: Uuid);
```

### Undo and versions

```rust
fn history(&self, block: Uuid) -> Live<Option<BlockHistory>>;
fn undo(&self, block: Uuid);
fn redo(&self, block: Uuid);
fn step_changes(&self, changes: &[Uuid], undone: bool) -> Asked<Stepped>;
fn version_status(&self) -> Live<Ready<VersionStatus>>;
fn version(&self, command: VersionCommand);
fn revisions(&self, block: Uuid, since: Option<u64>) -> Asked<Result<RevisionsPage, Failure>>;
fn preview_revision(&self, block: Uuid, commit: [u8; 32]) -> Asked<Result<RevisionPreview, Failure>>;
fn restore_revision(&self, block: Uuid, commit: [u8; 32]) -> Asked<Result<(), Failure>>;
```

### Opening, sharing, and what the host shows

```rust
fn open(&self, request: OpenRequest);                 // also by a container, in a given editor, at a search hit
fn share(&self, block: Uuid);
fn offers_share(&self) -> Live<bool>;
fn show_history(&self, block: Uuid, commit: Option<[u8; 32]>);
fn focused(&self) -> Live<Focus>;                     // the block the person is at, in any app
fn on_reveal(&self, run: impl Fn(SearchLocation) + 'static) -> Subscription;
fn list_access(&self, block: Uuid) -> Asked<Result<AccessListing, Failure>>;
fn set_access(&self, block: Uuid, account: Uuid, access: AccessLevel) -> Asked<Result<(), Failure>>;
fn open_palette(&self, mode: PaletteMode);
fn report_failure(&self, message: impl Into<String>);
fn close(&self);                                      // this editor
```

### Files, the clipboard and the net

```rust
fn pick_file(&self, filter: FileFilter) -> Asked<Result<Option<StoredFile>, String>>;
fn save_file(&self, file: SavedFile) -> Asked<FileSave>;
fn export_block(&self, block: Uuid) -> Asked<FileSave>;
fn export_block_with(&self, block: Uuid, exporter: &str, settings: Vec<u8>);
fn read_plain_file(&self, block: Uuid) -> Asked<Result<SavedFile, Failure>>;
fn file_of_content(&self, block_type: Uuid, content: Vec<u8>, name: String) -> Asked<Result<SavedFile, Failure>>;
fn import_blocks(&self, parent: BlockParent) -> Asked<Result<Option<ImportedBlock>, Failure>>;
fn cut_blocks(&self, blocks: &[Uuid], holder: Uuid);
fn paste_blocks(&self, blocks: &[Uuid], parent: BlockParent, moves: bool) -> Asked<Vec<Pasted>>;
fn copy_blocks(&self, source: Uuid, parent: BlockParent) -> Asked<Result<Option<(Uuid, Uuid)>, Failure>>;
fn request_paste(&self);
fn fetch(&self, request: Request) -> Asked<Result<Response, Failure>>;
fn open_url(&self, url: impl Into<String>) -> Asked<Result<(), Failure>>;
```

### Others in the same block, and hosted blocks

```rust
fn show<P: PresenceKind>(&self, value: Option<&P>);       // what others see of this person here
fn peers<P: PresenceKind>(&self) -> Live<Vec<(u64, P)>>;
fn send_to_peers<M: ChannelKind>(&self, to: Option<u64>, message: &M);

// the host component of a hosted block, and a member without a key to it
fn on_member(&self, run: impl Fn(MemberEvent) + 'static) -> Subscription;
fn tell_member(&self, member: u64, payload: Vec<u8>);
fn on_channel(&self, run: impl Fn(ChannelEvent) + 'static) -> Subscription;
fn tell_host(&self, payload: Vec<u8>);
fn hosting(&self) -> Live<HostingHere>;
fn keep_hosting(&self, keep: bool);
```

### Where and how it is shown

```rust
fn editable(&self) -> Live<bool>;
fn visible(&self) -> Live<bool>;             // shown to the person now
fn presenting(&self) -> Live<bool>;
fn present(&self, presenting: bool);
fn chrome_shown(&self) -> Live<bool>;        // the host asks for its bars
fn placed(&self) -> Live<Rect>;
fn placed_content(&self) -> Live<Option<Rect>>;
fn pixels_per_point(&self) -> Live<f32>;
fn set_intrinsic_size(&self, size: Option<Vec2>);
fn on_resized(&self, run: impl Fn(Vec2) + 'static) -> Subscription;         // by its placer
fn on_show_peer(&self, run: impl Fn(u64) + 'static) -> Subscription;        // scroll to that peer

// where the host holds the camera (the manifest's pan_and_zoom)
fn canvas(&self) -> Live<Option<CanvasView>>;
fn world(&self) -> Live<Option<Vec2>>;
fn scale(&self) -> Live<f32>;
fn pan(&self, delta: Vec2);
fn pan_drag(&self);
fn zoom(&self, factor: f32);
fn zoom_to(&self, scale: f32);
fn reveal(&self, target: Rect);
fn fit(&self, world: Rect, room: Rect, max_scale: f32) -> bool;
```

### Running things

```rust
fn then<T>(&self, asked: impl Future<Output = Option<T>> + 'static, answered: impl FnOnce(T) + 'static) -> Task;
fn on_wake(&self, run: impl Fn() + 'static) -> (Waker, Subscription);   // a worker is done: heard in the turn
fn measure(&self, name: &str) -> Measure;                               // for the performance panel
```

### How an app starts

```rust
pub trait App {
    /// Opens an editor. What it returns is kept until the editor closes.
    fn open(opening: Opening) -> Box<dyn Any>;
    /// What draws the app's views, for an app that draws itself. Made once.
    fn views() -> Box<dyn ViewHandler>;
}

pub enum Opening {
    Editor(Editor),
    /// The host component of the editor's block: never shown.
    Host(Editor),
    /// A member without a key to the block: no content, only the channel.
    Join(Editor),
    Creation(Creation),
    Artifact(Artifact),
    ArtifactSettings(Artifact),
    Export(Export),
    Picker(Editor),
    Rename(Editor),
}
```

`Creation` has `editor`, `template`, `create`, `on_create`, `accept`, `cancel`. `Artifact` has `editor`, `source`,
`settings`, `set_settings`, `on_describe`, `on_regenerate` (each answered through what it is handed) and `fail`.
They replace the seventeen methods of `Instance`, most of which an app leaves empty.

A `ShownView` names its `Editor`, not an instance number to look up.

### What only some apps get

Not on `Editor`, so an ordinary app never meets it. Each is one object of a module of its own, and is what step 5 of
projects/be3/plans/a_smaller_app_protocol.md makes a grant.

```rust
let shell = be_sdk::shell::Shell::of(editor);
```

| object | what it has | who |
|---|---|---|
| `shell::Shell` | `on_request` (show a block, a panel, a history, a dialog), `contacts`, `mutes`, `set_mute`, `set_phone_layout`, `share_links`, `make_share_link`, `revoke_share_link`, `contact_link`, `transfer_ownership`, `accept_ownership`, `simulate_access`, `report_focus`, `watch_artifacts`, `regenerate_artifact`, `unlink_artifact` | the workspace, the desktop |
| `dialog::Dialog` | `picker`, `renaming`, `answer_pick`, `show_card`, `commit_child`, `close` | the pickers and dialogs of the workspace app |
| `account::Account` | `storage_usage`, `push_device`, `set_push_device`, `preference_sources` | the settings |
| `agents::Agents` | `create`, `rotate_token`, `remove`, `terminal_host_binary`, `terminal_host_build` | boat |
| `desktop::Desktop` | a `Live<Option<T>>` for each of programs, windows, tray, media, power, displays and the rest, none where the host has no such thing; its calls; `on_input_captured` and `on_pickable_windows`, as the host captures and looks for windows only while someone listens | the desktop, the settings |
| `debug::Debug` | `list_data`, `read_data` | the deterministic game |

### What a toolkit needs

`be_sdk::surface::Surface::of(editor)`: what be-sdk-beui calls, or an app that draws itself and wants the same. An
app that uses beui never names it. It takes the editor's turn's results to a frame: placing children, drags, the menu,
occluding, the dialog's dismissal, what the frame measured.

Drags and menus are callbacks here too:

```rust
fn on_drag(&self, run: impl Fn(DragHeard) + 'static) -> Subscription;       // Over(DragOver), Left, Ended { taken }
fn on_menu_pick(&self, run: impl Fn(MenuPick) + 'static) -> Subscription;   // the view and the row's id
fn on_dismiss(&self, run: impl Fn() + 'static) -> Subscription;
```

`DragOver::answer(rect)` says that the editor takes it. A `DragOver` that is dropped unanswered refuses, so forgetting to
answer can't leave the person's drag hanging.

### What beui adds

Traits of be-sdk-beui on the same `Editor`, so there is no second object:

- on a `Live`, `read` and `signal`; on a `Content`, `signal`, which gives today's `ContentProjection` (`field`,
  `keyed`, `project`, `payload` and the rest). `ContentProjection::following(editor, block)` takes a memo of the
  block and replaces `RelatedContent`, a second type with a part of the same functions;
- its frame: `frame(&node)`, `name_canvas`, `keep_fitted`, `fit_with`, `fit_to`, `zoom_actions`, `keep_history`,
  `show_on_displays`, `notify`, `has_keyboard`;
- what it shows at a node: `pick_block`, `cancel_pick`, `rename_block`, `show_host_menu`, and `copy_references`
  (today `Editor::copy_blocks`, whose name says the same as `EditorHost::copy_blocks`, which copies the blocks themselves);
- settings and tags, as they are.

## Three apps written against it

### The triangle, without beui

All of the app but its tree and its GPU code, which don't change:

```rust
impl App for TriangleApp {
    fn open(opening: Opening) -> Box<dyn Any> {
        match opening {
            Opening::Creation(creation) => Box::new(
                creation.on_create(|creation| Ok(creation.create(&TriangleContent::default()))),
            ),
            _ => Box::new(()),
        }
    }

    fn views() -> Box<dyn ViewHandler> {
        Box::new(TriangleViews::default())
    }
}

impl ViewHandler for TriangleViews {
    fn input(&mut self, view: &ShownView, event: &TimedInput, _over: Option<ViewRef>) {
        match &event.input {
            Input::Key(stroke) if stroke.pressed => {
                if stroke.key == Some(Key::P) {
                    view.editor.request_paste();
                }
                if stroke.key == Some(Key::A) {
                    self.animated.insert(view.id());
                }
                if let Some(broken) = stroke.key.and_then(Broken::of) {
                    self.broken.insert(view.id(), broken);
                }
            }
            // Asked once the keyboard went elsewhere, which its host refuses.
            Input::Focus(false) => view.editor.request_paste(),
            _ => {}
        }
    }
    // frame and paint as they are
}
```

`Triangle`, `Instance`, `EditorHost`, `Module` and `handle_views` are gone from it. A triangle that read something
would do it the same way as any app:

```rust
Opening::Editor(editor) => {
    let editable = editor.editable();
    Box::new(editable.on_change(move || redraw(editor)))
}
```

### The chat, with beui

What it asks of the host, each beside what it is now:

```rust
fn Chat(editor: Editor) -> NodeId {
    let block = editor.block_id();
    let chat = editor.content::<ChatContent>(block).signal(); // editor.block_content::<ChatContent>()
    let me = editor.account_id();                             // editor.blocks().account_id()
    let device = editor.client_id();                          // editor.host().client_id()
    let members = editor.members().signal();                  // editor.members()
    let shown = editor.visible().signal();                    // editor.presence_visible()
    ...
}

/// The type of each block the chat's messages may carry, with whether it is the chat's child.
/// Today two block lists, a signal and an effect that writes it.
fn attached(editor: Editor, block: Uuid) -> Memo<HashMap<Uuid, (Uuid, bool)>> {
    let children = editor.blocks(BlockQuery::Children(block)).signal();
    let references = editor.blocks(BlockQuery::References(block)).signal();
    create_memo(move || {
        let listed = |blocks: Ready<Vec<BlockInfo>>, child| {
            let blocks = blocks.unwrap_or_default().into_iter();
            blocks.map(move |info| (info.id, (info.block_type, child)))
        };
        let mut known: HashMap<_, _> = listed(references.get(), false).collect();
        known.extend(listed(children.get(), true));
        known
    })
}

fn paste_image(editor: Editor, chat: Chat, me: Uuid, composer: Composer, file: PickedFile) {
    let image = ImageFile::from_file(file.name, file.data);
    let id = editor.create(&image, editor.here());            // editor.create_child(&image)
    draft_made(chat, me, composer, id, ImageContent::CONTENT_TYPE);
}
```

The effect that took the answers to its appends, only so that they would not pile up, goes with `take_appended`.

### The canvas, where the host pushes the most

```rust
// Today two effects over signals that hold a value for one frame only.
keep(editor.on_resized(move |size| state.resize_first_frame(size)));
keep(editor.on_show_peer(move |peer| state.reveal_peer(peer)));

let dependencies = editor.blocks(BlockQuery::References(editor.block_id())).signal();
let labels = create_memo(move || {
    let types = editor.block_types().read()?;
    Ok(dependencies.get()?.iter().map(|to| (to.id, to.label(types.as_ref()))).collect())
});

/// Pastes references to blocks as editors under the pointer, those the host lets this canvas show.
fn paste_blocks(self, blocks: Blocks) {
    let ids: Vec<Uuid> = blocks.blocks.iter().map(|block| block.id).collect();
    let center = self.paste_center();
    self.editor.then(self.editor.paste_blocks(&ids, self.editor.here(), false), move |pasted| {
        if self.is_alive() {
            self.add_cascaded(pasted, center);
            self.put_down_tool();
        }
    });
}
```

What is dragged onto the canvas reaches it through beui's drop zone (`takes`, `take_arrival`), as now.

## What happens to each event that is queued today

"Kept" is until the first callback is set, or for as long as the editor is open. Everything is heard in the turn,
which is where the queues are drained today, so the times are the same but where the table says otherwise.

| today | then | when it is heard | what could be lost, and what holds it |
|---|---|---|---|
| `take_reveal` | `on_reveal` | same: once the app can jump | Set as the text opens, a callback would look for the words in an empty text, and the jump would be gone; set before the text's saved position is back, that position would win over it. The text app sets it once both are there, and hears the reveal kept until then. It is the only app that has one. A second search hit before that replaces the first. If the content never comes, nothing is told, as now |
| `resized` (for one frame) | `on_resized` | same | **changes:** missed today if nobody reads it in that frame; kept now |
| `revealed` (for one frame) | `on_show_peer` | same | **changes:** as above. The last one only. A peer who left meanwhile is not found, as now |
| `take_drags`, `answer_drop` | `Surface::on_drag`, `DragOver::answer` | same: before the frame, whose layout then says what is under the pointer | A drop has to be answered within the frame it came in. beui keeps the `DragOver` from the callback to its layout and answers there. Dropped unanswered it refuses, as the host is told now at the end of the frame. A drop over an editor whose content is still loading is refused, as now: there is no drop zone yet |
| `take_menu_picks` | `Surface::on_menu_pick` | same | A row picked for a hidden view waits for its next frame, as now. beui's menu is made in the frame and the callback comes before it, so beui keeps the pick until the menu is there, as it does now |
| `take_view_menu_picks` | the same callback, with the view | same | A pick for a dock tab that is gone is dropped, as now |
| `take_dismiss_request` | `Surface::on_dismiss` | same | Setting the callback is what tells the host that the dialog handles its own dismissal (today `handles_dismiss`). A request from before that is the host's own to act on |
| `take_child_details`, `take_child_focus` | two callbacks of a placed child | same: once the child's id is known | none |
| `take_member_events` | `on_member` | same | A member who joined before the callback was set is heard first, as now. The rules need the content too, which may still load: the app looks after the members itself, as gem hunt does |
| `take_channel_events` | `on_channel` | same | as above |
| `take_show_requests`, `take_history_requests`, `take_panel_requests`, `take_dialog_requests` | one `Shell::on_request` | same, and still sooner than other frames for a request of another app | **changes:** heard in the order they were asked, over all four kinds. Today each kind has a queue and they are drained dialogs first and blocks last, so "open this block, then its share dialog" opens the dialog first. The host is asked for requests only once a callback is set, so none is sent to an app that doesn't listen |
| `take_appended` | goes | | Nothing: its one reader, the chat, empties it and looks at none of it |
| `take_projected` | **stays**, as a read | when the text asks | As a callback it would break the text. The text first sends what was typed, then takes in the others' edits, and reads the whole content again where both happened. An edit told in the turn would come before what was typed is sent, and be applied to a text the content doesn't have |
| `peer_messages_since` | goes | | No app receives messages of peers. `send_to_peers`, which the terminal uses, stays |

The answer of `pick_block` is no event but the `FnOnce` handed to it. The editor keeps it, not the view, until a row is
picked or the picker is closed. If the editor is hidden meanwhile the row is taken in its next frame, as now.

## Where each function goes

Not listed: what keeps its name and its place.

**Goes, as nothing calls it but tests or nothing at all:** `reads`, `watch_revision`, `on_watched`,
`push_content_operations_of`, `peer_messages_seen`, `peer_messages_since`, `Editor::on_peer_message`,
`request_content_resend` (inside be-sdk only), `EditorCore::snapshots`.

**No longer public, as be-sdk calls it itself, or the test harness through be-sdk's `testing` module:** every `set_…` and
`push_…` that says what the host said (`set_blocks`, `set_sizes`, `fail_blocks`, `set_head`, `set_search`, `set_history`,
`set_artifact`, `set_members`, `set_version_status`, `set_watched`, `set_peers`, `push_peer_messages`, `set_editable`,
`set_view`, `set_view_block`, `set_block_type`, `set_block_content`, `set_content_of`, `push_content_operations`,
`set_client_id`, `set_account_id`, `set_organization_id`, `set_offers_share`, `set_page_origin`, `set_presenting`,
`set_on_canvas`, `set_placed_content`, `set_chrome_shown`, `set_child_statuses`, `retain_child_statuses`, `set_host_palette`,
`set_capabilities`, `show_block`, `show_dialog`, `show_panel`, `history_requested`, `receive_from_replica`,
`report_resize`, `report_presence_visible`, `report_reveal`); every queue that be-sdk sends out (`take_told`, `take_opens`,
`take_graph_commands`, `take_shown_presence`, `take_seeded_content`, `take_sent_to_peers`, `take_content_operations`,
`take_content_operations_of`, `take_content_updates`, `take_frame_request`, `flush_graph`, `operate_content`,
`updated_content`, `watched_content`, `watched_blocks`, `watched_sizes`); `join_module`, `module`, `instance`, `hear_of`,
`change_flag`, `revision`, `on_pushed`, `on_watched_of`, `watch_revision_of`, `defer_graph_changes_unless`,
`begin_frame`, `end_frame`, `on_pumped`, `on_shown`, `pump`, `exporters`.

**Of `EditorHost`:**

| today | then |
|---|---|
| `open_block`, `open_block_with`, `open_block_via`, `open_block_at` | `open(OpenRequest)` |
| `watched::<W>`, `offers::<W>` | the subject's own method, a `Live<Option<T>>`: `editor.role()`, `Desktop::power()` |
| `follow_watch` | `Desktop::on_input_captured`, `Desktop::on_pickable_windows` |
| `act` | a method of `Desktop` for each call |
| `watch_history` + `history`, `watch_head` + `head`, `watch_search` + `search`, `watch_version` + `version_status` + `version_known`, `watch_members` + `members`, `block_types` + `block_types_known` | one `Live` each |
| `artifact`, `focused_block`, `hosting`, `offers_share`, `editable`, `presenting`, `chrome_shown`, `placed_content` | the `Live` of that subject |
| `joined` | which `Opening` it is |
| `keep_hosting`, `tell_host`, `tell_member` with a block | without: always its own |
| `share_block` | `share` |
| `close_editor(block)` | `close()` for its own; `Shell::close(block)` for another's |
| `list_revisions` | `revisions` |
| `graph` | its functions are on `Editor` |
| `seed_content` | `create_block` with the content, as a block and its first content are made together |
| `replace_written`, `replace_content` | `replace_content`; the written form is `Surface`'s |
| `handle_views`, `handles_views` | `App::views` |
| `performance` | `measure` |
| `request_frame_in` | `Frame::repaint_after`, which the view answers already |
| `waker`, `extension`, `block_type`, `capabilities`, `view`, `view_scale`, `pan_view`, `zoom_view`, `show_view`, `keep_fitted`, `fit_view`, `pan_drag_view`, `drag`, `answer_drop`, `accept_drag`, `copying`, `saved_settings`, `apply_settings`, `leave_frame`, `show_details`, `set_menu`, `frame_anchor`, `run_action_of`, `on_canvas`, `occlude`, `report_content`, `in_view`, `place_child`, `child_status`, `handles_dismiss`, `dismiss_child`, `reopen_child`, `close_child`, `settings_blocks`, `host_palette`, `watch_content`, `show_presence` | `Surface`, for be-sdk-beui |
| `watch_artifacts`, `unlink_artifact`, `regenerate_artifact`, `simulate_access`, `report_focus`, `share_links`, `make_share_link`, `revoke_share_link`, `contact_link`, `transfer_ownership`, `accept_ownership`, `set_mute`, `set_phone_layout` | `Shell` |
| `renaming`, `picker`, `answer_pick`, `show_card`, `commit_child`, `close_dialog` | `Dialog` |
| `set_push_device` | `Account` |
| `create_block_agent`, `rotate_agent_token`, `remove_agent`, `terminal_host_binary`, `terminal_host_build` | `Agents` |
| `list_data`, `read_data` | `Debug` |

**Of `EditorCore`, `BlockGraph` and `Blocks`:** all three go.

| today | then |
|---|---|
| `Blocks::watch`, `BlockList::read`, `Editor::watch_blocks` | `blocks(query)` |
| `BlockList::ids`, `on_order_change` | `block_ids(query)` |
| `watch_sizes`, `BlockSizes::of` | `block_sizes(query)` |
| `info`, `on_info`, `access` | `info(block)`, `access(block)` |
| `create`, `create_child` | `create(content, parent)`, with `editor.here()` for a child |
| `create_named`, `create_with`, `create_at` | `create_block(NewBlock)`: `NewBlock::of(&content, parent).named("Notes")` |
| `create_of_file`, `create_child_of_file` | `create_of_file(file, parent)` |
| `set_name`, twice, one of them unchecked | `set_name`, checked |
| `content`, `content_of`, `watched_content` | `content(block)` |
| `view_content` | `view_state` |
| `peers_since`, `new_peers` | `peers` |
| `new_peer_messages` | goes |
| `woken` | `on_wake` |
| `intrinsic_size` | `Surface`; an app only sets it |
| `to_host`, `place_content`, `place_canvas`, `add_child`, `fit_area`, `fit_now`, `ratio`, `scaled`, `contents` | `Surface` |

**Of be-sdk-beui's `Editor`:**

| today | then |
|---|---|
| `host`, `core`, `blocks` | go: the editor is all of them |
| `block_content`, `content_of` | `content(block).signal()` |
| `related_content` | `ContentProjection::following` |
| `editor.content(&node)` | `editor.frame(&node)` |
| `read_only` | `!editable` |
| `presence_visible` | `visible` |
| `focused_block` | `focused` |
| `watch::<W>`, `offered::<W>` | the subject's `Live` |
| `watch_while::<W>` | the two callbacks of `Desktop` above, set while they are needed |
| `pushed(Pushed)` and `Pushed` itself | go: each `Live` tells of its own changes |
| `take_panel_requests` | `Shell::on_request` |
| `canvas_rect`, `content_rect`, `frame_anchor` | `Surface`, but for `canvas_rect`, which the map, the PDF and the game read: `canvas().rect` |
| `revealed`, `resized` | `on_show_peer`, `on_resized` |

## What to decide

The document says what is recommended; these are the places where it could be otherwise.

1. **`editor.content::<C>(editor.block_id())` for the editor's own content.** It is the call every app makes, and longer than
   today's `block_content`. It is one call where there were three, as agreed. The alternative is to keep a
   short form for the own block, which is a second way to say one thing. Written here: the one.
2. **The shell's requests in the order they were asked** (the table above) is a change of behaviour,
   though it looks like a mend. Written here: in order.
3. **`Opening` in place of `Instance`** goes beyond the plan's step. Without it the triangle keeps an empty `connect` and an
   `open_view` that sets up a module, which are the parts of it that read worst.

## Building it

Each lands by itself, callers moved, nothing kept beside it:

1. `Pending` and `Ready` in one crate that both be-sdk and beui use, in place of be-sdk's `Unready` and beui-reactive's.
2. `Live<T>` and its `read` and `signal`, and the reads moved to it; `Pushed` goes.
3. The callbacks, with the tests of "set late", of a second one, of one that drops itself, and of each row above that says **changes**.
4. `Opening`, `App::views`, and `ShownView` with its editor.
5. The six objects only some apps get, and `Surface`.
6. `Editor` in be-sdk and be-sdk-beui's as traits on it; `EditorHost`, `EditorCore`, `BlockGraph` and `Blocks` go. The
   apps' callers are moved by a script that can be run again.

What must not get slower is what is read most: `info` for each row of the file tree, and `scale` and `canvas` at each step of a
pan. Each `Live` of one subject shares one source, so reading it again opens nothing and wakes only its own readers.

Done when be-app-example-triangle and be-app-file-tree read as above, and no app names `EditorHost`,
`EditorCore`, `Blocks` or `Pushed`.
