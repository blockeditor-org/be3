pub use accesskit;
use std::fmt;

use uuid::Uuid;

/// What the host and an app share.
pub mod types {
    pub use super::accessibility::Color;
    pub use super::accessibility::Description;
    pub use super::blocks::HostingHere;
    pub use super::shell_types::ArtifactDescription;
    pub use be_lib_ui_preferences::types::Preferences;
    pub use be_lib_ui_types::effect::EffectSlab;
    pub use be_lib_ui_types::types::Fonts;
    pub use be_lib_ui_types::types::Input;
    pub use be_lib_ui_types::types::KeyChord;
    pub use be_lib_ui_types::types::Modifiers;
    pub use be_lib_ui_types::types::WindowEdge;
    pub use be_lib_ui_types::types::WindowLevel;
    pub use be_lib_ui_types::types::WindowRequests;
    pub use be_sdk_descriptors::AppIdentity;
    pub use be_sdk_descriptors::ParentView;
    pub use be_wasm_ops::ids::AccountId;
    pub use be_wasm_ops::ids::BlockId;
    pub use be_wasm_ops::ids::BlockTypeId;
    pub use be_wasm_ops::ids::OrganizationId;
    pub use be_wasm_ops::ids::SurfaceId;
    use be_wasm_schema::Schema;
    use uuid::Uuid;

    /// Where a command shows outside its menu.
    #[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen, closed)]
    pub enum MenuPin {
        #[default]
        None,
        Icon,
        Label,
    }

    /// A command an editor offers in one of its views: what its menus name, the
    /// host's command palette and a driver list and a screen reader offers,
    /// and `app-input.run-action` runs.
    #[derive(Clone, Debug, Default, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct Action {
        pub id: String,
        pub label: String,
        /// Its icon's name as the icon library names it (Lucide's), empty for
        /// none.
        pub glyph: String,
        pub shortcut: Option<KeyChord>,
        pub enabled: bool,
        /// Whether it is ticked, for one that is switched on and off.
        pub checked: Option<bool>,
        /// Whether something behind it waits to be looked at, which a dot on its
        /// button shows.
        pub marked: bool,
        /// Whether it answers where the focus is now; the host's palette
        /// lists only these, a driver all of them.
        pub live: bool,
    }

    /// Where a menu names an action.
    #[derive(Clone, Debug, Default, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct MenuAction {
        /// One of the view's `actions`.
        pub id: String,
        /// What the menu calls it, where that is not the action's own label.
        pub label: Option<String>,
        /// Whether it is one of several of which one is ticked.
        pub radio: bool,
        /// Whether it loses something that cannot be brought back, so the menu marks it.
        pub danger: bool,
        /// Where it also shows outside the menu.
        pub pin: MenuPin,
    }

    /// A menu within a menu, `glyph` named as an `action`'s.
    #[derive(Clone, Debug, Default, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct MenuSubmenu {
        pub id: String,
        pub label: String,
        pub glyph: String,
        pub entries: Vec<MenuEntry>,
    }

    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen, closed)]
    pub enum MenuEntry {
        Action(MenuAction),
        Submenu(MenuSubmenu),
        Separator,
    }

    /// An editor an app's manifest declares.
    pub type EditorId = Uuid;

    /// An installation of the host, as the id it keeps across restarts.
    pub type InstallationId = Uuid;

    /// Why one side did not do what the other asked of it: the host, a call an
    /// editor made, or an editor, a call of the host's.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen, closed)]
    pub enum Failure {
        /// The asker may not see or change what it asked about.
        Denied,
        /// The other side does not offer this, or not now: it has no such
        /// service, nothing open to do it with, or it closed first.
        Unavailable,
        /// It tried and could not; the message says why, for the user.
        Failed(String),
    }

    /// A view the host places itself: a window the instance opened
    /// (`window-request.open`), or a further display of a host that shows the
    /// main view on its first display, numbered from 1 in the order the host
    /// lists its displays.
    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen, closed)]
    pub enum HostView {
        Window,
        Display(u32),
    }

    /// Who places a view: the instance's placer (its main view, preview or
    /// artifact settings), the root dock (the body of one of the instance's
    /// own dock tabs, bars or dialogs, or of an empty pane: a `dock-tab-path`
    /// with no `via` names it by its view), the host, or the view itself,
    /// `anchored` against its parent view (`frame-report.anchored`), which
    /// the host never asks for: the instance creates it.
    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen, closed)]
    pub enum ViewPlacement {
        Parent(ParentView),
        Dock,
        Host(HostView),
        Anchored,
    }

    /// A picture as rows of rgba pixels, `width * height * 4` bytes.
    #[derive(Clone, Debug, Default, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct Picture {
        pub width: u32,
        pub height: u32,
        pub rgba: Vec<u8>,
    }

    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen, closed)]
    pub enum SurfaceSupport {
        None,
        Texture,
    }

    /// The format a host asks an app's surfaces to be: a canvas format, never sRGB. An app
    /// writes sRGB-encoded values into it (beui's renderers encode themselves), and the host
    /// composites them unchanged.
    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen, closed)]
    pub enum SurfaceFormat {
        Rgba8Unorm,
        Bgra8Unorm,
    }

    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen)]
    pub struct SurfaceSpec {
        pub format: SurfaceFormat,
        pub render: bool,
    }

    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct Hello {
        pub app: AppIdentity,
        pub surface: SurfaceSupport,
    }

    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct HelloAccepted {
        pub host_name: String,
        pub surface: Option<SurfaceSpec>,
        pub surroundings: Surroundings,
    }

    /// What every app draws by.
    #[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen)]
    pub struct Surroundings {
        /// The person's preferences, resolved.
        pub preferences: Preferences,
        /// The local time's offset from UTC, in seconds east.
        pub utc_offset: i32,
    }

    #[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen, closed)]
    pub enum FrameChrome {
        #[default]
        None,
        Drawn,
        /// A child of the view draws it instead: the view keeps its bars declared with what is in
        /// them. Those in bands stay, and the rest are back in the frame the child leaves.
        Held,
    }

    #[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen, closed)]
    pub enum TopBar {
        #[default]
        Hidden,
        Shown,
    }

    /// How a frame shown as a dialog is laid out. The editor draws the
    /// dialog's whole inside, its title, content and actions, with nothing of
    /// the host's around it but the card or sheet.
    #[derive(Clone, Copy, Debug, Default, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct DialogFrame {
        /// Laid out for a narrow screen or for touch: the footer's buttons
        /// stretch across it, the primary one first.
        pub narrow: bool,
        /// How much of the frame's bottom is covered, by an on-screen keyboard
        /// or a phone's gesture bar, which a footer pinned to the bottom stays
        /// above.
        pub bottom_inset: f32,
        /// The dialog blocks everything else its host shows, so assistive
        /// technology reads it as modal. A dialog that blocks only part of
        /// the host, as one hanging from a tab does, is not.
        pub modal: bool,
    }

    #[derive(Clone, Copy, Debug, Default, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct FrameSpec {
        pub chrome: FrameChrome,
        pub content: Option<be_lib_geometry::Rect>,
        pub top_bar: TopBar,
        /// Set when the frame is shown as a dialog.
        pub dialog: Option<DialogFrame>,
        /// What the frame shows as to the user, in the view's points: the
        /// tab that shows it, or the rect its parent placed it at when it
        /// has no tab (`child-placement.anchor`); `none` when nothing of it
        /// is visible, as in a fullscreen tab. A dialog the editor opens
        /// with no control of its own, from a shortcut or the palette,
        /// points at it.
        pub anchor: Option<be_lib_geometry::Rect>,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct ViewportMetrics {
        pub logical: be_lib_geometry::Vec2,
        pub visible: be_lib_geometry::Pos2,
        pub pixel_width: u32,
        pub pixel_height: u32,
        /// Pixels per logical point the screen is laid out at.
        pub scale_factor: f32,
        /// Pixels per logical point the screen is drawn at, which the pixel
        /// size counts. It differs from the scale factor where the host shows
        /// the screen at another size than it lays it out at, as a panel in VR
        /// does; a change of raster alone needs no new layout, only a painting.
        pub raster: f32,
    }

    /// The host asking for one of an instance's views: `view` placed at
    /// `placement`. `windows` says the host shows the windows the app opens
    /// from this view as windows of its own (`window-request`); otherwise the
    /// app draws them inside the screen. `host-place` is, for a window,
    /// where the host last put it, a value only the host reads, which the
    /// app keeps and hands back to open the window there again.
    /// `docked` says the dock this view shows joins the dock of the
    /// instance that placed it (`child-placement.docks`): it declares itself
    /// (`dock-message.declare`) and draws no chrome, and the host shows each
    /// of its tabs' bodies as a view placed by the dock. `anchor-space` is where
    /// the view may anchor views of its own (`frame-report.anchored`),
    /// `none` where it may anchor none. `origin` is where the host shows the
    /// view's top-left corner in the one space it places the app's windows
    /// and views in (a desktop's points), for a window and for each view its
    /// windows open from; `none` where the host does not say. The host asks
    /// again when it changes, as when the user has moved a window.
    #[derive(Clone, Debug, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct ScreenRequest {
        pub screen: crate::ScreenId,
        pub instance: crate::EditorInstanceId,
        pub view: crate::ViewId,
        pub placement: ViewPlacement,
        pub metrics: ViewportMetrics,
        pub frame: Option<FrameSpec>,
        pub windows: bool,
        pub host_place: Option<String>,
        pub docked: bool,
        pub anchor_space: Option<AnchorSpace>,
        pub origin: Option<be_lib_geometry::Pos2>,
        /// The view is sized to its content: `metrics` is the most room it may
        /// take, and the app lays it out at the smaller of that and its
        /// content, lists its screen at that size and reports it as the view's
        /// `view-size`.
        pub fit: bool,
        /// How far from each edge of the view its placer draws over it, as a dock's bar floats
        /// over a page: the view's background and what scrolls run on beneath, and the rest is laid
        /// out clear of it.
        pub insets: Insets,
        pub effects: ViewEffects,
        /// How its editor is shown. Every request of one editor carries the
        /// same; of two that differ the first wins.
        pub shown: EditorShown,
    }

    /// The effects such as glass the host draws beneath what the app shows, by name: under the view
    /// itself (a bar floating over a page) and under those it anchors (a menu). Where the app would
    /// fill a pane of one of them, it leaves a hole, and says with the frame where the pane is and
    /// how it looks (`presented-frame.effects`). Of any other it draws what fills it instead.
    #[derive(Clone, Debug, Default, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct ViewEffects {
        pub under: Vec<String>,
        pub anchored: Vec<String>,
    }

    /// How the host shows an editor, whichever of its views it shows.
    #[derive(Clone, Copy, Debug, Default, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct EditorShown {
        /// Of an editor that pans and zooms through its host's camera, the part
        /// of its world it shows and at what scale, which it lays its views out
        /// against: on its views' requests, so the view and the frame content
        /// it is drawn in come in one call. `none` where the host keeps no
        /// camera of it, and after a view, `none` keeps the last one.
        pub view_frame: Option<ViewFrame>,
        /// Whether it is presented full screen, itself or within an editor that
        /// is.
        pub presenting: bool,
        /// Lies in a world its placer pans (`child-placement.follows-view`), as
        /// a block on a canvas does, or within an editor that does. Everyone
        /// sees the same amount of it: its text is at its usual size, whatever
        /// text size the person has.
        pub on_canvas: bool,
        /// Laid out as on a phone, as the shell says of itself (`set-phone-layout`).
        pub on_phone: bool,
        /// Placed with a size of its own, the size it is laid out at, once the
        /// person or its placer sized it.
        pub size: Option<be_lib_geometry::Vec2>,
        /// Nothing shows it, as in a dock tab that is hidden: its views stay as they are, and
        /// it hears what is new, but nothing of them moves and none is painted until it is
        /// shown again.
        pub hidden: bool,
    }

    /// Maps a view's logical points to the host window's (host
    /// coordinates): `host = origin + point * scale`, per axis.
    #[derive(Clone, Copy, Debug, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct HostTransform {
        pub origin: be_lib_geometry::Pos2,
        pub scale: be_lib_geometry::Vec2,
    }

    /// Where a view's anchored views go. `to-host` maps the view's points to
    /// host coordinates at the camera this request lays the view out against.
    /// `bounds`, in host coordinates, is where its anchored views may go: the
    /// host window for a trusted app, the app's own box for a confined
    /// one, and never more than the bounds of the view that placed this one.
    /// `insets` is how far the screen goes on past each side of them, beneath
    /// what covers its edges (a phone's gesture bar): a view held to an edge
    /// reaches over them too, and keeps what it holds clear.
    #[derive(Clone, Copy, Debug, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct AnchorSpace {
        pub to_host: HostTransform,
        pub bounds: be_lib_geometry::Rect,
        pub insets: Insets,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct ScreenPlacement {
        pub screen: crate::ScreenId,
        pub instance: crate::EditorInstanceId,
        pub view: crate::ViewId,
        pub surface: SurfaceId,
        pub width: u32,
        pub height: u32,
        pub scale_factor: f32,
        pub raster: f32,
    }

    #[derive(Clone, Debug, Default, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct ScreenLayout {
        pub screens: Vec<ScreenPlacement>,
    }

    /// The event's position is in this screen's coordinates, whatever the
    /// pointer is over. `over` names another screen of the app it is over while
    /// a press made in this one holds it, and where in that one, by the places
    /// the host shows both at. While a press holds it and the pointer is over
    /// none of the app's screens, the host sends `pointer-left`.
    #[derive(Clone, Debug, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct TimedInput {
        pub input: Input,
        pub time_micros: Option<u64>,
        pub over: Option<InputOver>,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct InputOver {
        pub screen: crate::ScreenId,
        pub pos: be_lib_geometry::Pos2,
    }

    /// Input for one screen. Batches waiting for the app merge as a frame's
    /// input does in beui (`ui_types::input::enqueue`): pointer moves fold into
    /// the latest unless `every-sample`, which the host sets while the screen's
    /// `window-requests` ask for it, scrolls and zooms fold into the last of a
    /// run, and everything else stays, in order.
    /// `dismissed` lists the views anchored to this screen's view (and to
    /// each other) a press outside them closed
    /// (`anchored-placement.dismiss-on-outside-press`), each heard before
    /// the batch's events;
    /// a batch that dismisses any never merges into the one before it.
    #[derive(Clone, Debug, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct InputBatch {
        pub screen: crate::ScreenId,
        pub events: Vec<TimedInput>,
        pub every_sample: bool,
        pub dismissed: Vec<crate::ViewId>,
    }

    /// What a person does to an app (`host.input`), in the order they did it. What waits for the
    /// app stays in that order, and merges only with what is just before it: a batch with another
    /// of its screen, and a drag that hangs over an editor's view with where it hung before.
    #[derive(Clone, Debug, PartialEq, Schema)]
    #[schema(unfrozen, closed)]
    pub enum AppInput {
        Batch(InputBatch),
        /// Runs the action `id` of the view `view` (`view-state.actions`), from
        /// whatever listed it: a menu shown anywhere, the command palette, a
        /// driver. `anchor`, in host coordinates, is the control pressed to run
        /// it, where that stays in sight, as a button of the tab's bar does:
        /// what the action opens may hang from it, naming it as what opens and
        /// closes that (`anchored-placement.trigger`), and is closed as the
        /// same action is run from there again. `none` from a menu's row, the
        /// palette or a key: that hangs from `frame-spec.anchor`.
        RunAction {
            view: crate::ViewRef,
            id: String,
            anchor: Option<be_lib_geometry::Rect>,
        },
        /// Runs an action assistive technology asks of a node a screen described.
        NodeAction {
            screen: crate::ScreenId,
            request: super::accessibility::ActionRequest,
        },
        /// Something happened to the editor `instance` where the host shows it.
        Surface {
            instance: crate::EditorInstanceId,
            event: super::shell_types::SurfaceEvent,
        },
    }

    #[derive(Clone, Copy, Debug, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct ViewSize {
        pub screen: crate::ScreenId,
        pub logical: be_lib_geometry::Vec2,
        /// Opened as a picker, whether what is this large is a card, which the
        /// editor that placed it frames, rather than a menu that draws its own
        /// surface.
        pub card: bool,
    }

    /// A panel of the host's own that an editor can show or place.
    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen, closed)]
    pub enum HostPanel {
        BlockStack,
        Performance,
        Apps,
        /// The host's menu, which an editor places in a view it anchored to
        /// its menu button.
        Menu,
    }

    #[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen, closed)]
    pub enum ChildLayer {
        /// Composited under the placer's surface, with the child's space cut
        /// out of it, so whatever the placer draws later covers the child.
        #[default]
        Below,
        /// Composited over the placer's pixels, for a translucent child, which
        /// a hole cannot show correctly. Nothing the placer draws covers it.
        Above,
    }

    #[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen, closed)]
    pub enum ChildMode {
        /// Runs the child but keeps every click for the placer until it is
        /// promoted to `active`.
        #[default]
        Passive,
        /// The host draws the block's preview rather than running its editor.
        /// A block previewed in several places is drawn once, at the largest.
        Preview,
        /// Promoted by the user: takes input and the frame, until the host
        /// takes it back on a click outside or Escape. Promoting during a press
        /// over the child replays that press in it. The serial grows with each
        /// time the user promotes it: the host takes one back
        /// (`child-status.taken-back`) and hears a later one as asked anew.
        Active(std::num::NonZeroU64),
        /// Live from placement and never taken back: the whole of what the
        /// placer shows, such as the slide a presentation edits. Takes the
        /// frame.
        Live,
        /// Live from placement but never takes the frame and draws no chrome.
        /// With an intrinsic size it keeps that layout size and is rendered at
        /// the placed rect's zoom, so it scales with a canvas's camera.
        InPlace,
        /// Kept placed but not shown: the child takes no room, the host draws
        /// nothing of it and treats it as not shown (a program window is
        /// suspended), and it keeps reporting the child's status. A placer
        /// places a child it hides this way to keep hearing it. Only a
        /// program window reports a status while hidden yet; any other
        /// child placed hidden is unavailable.
        Hidden,
    }

    /// Which exporter of a block's editor to run, and the settings it starts
    /// from (empty for the exporter's own defaults; projects/be3/guides/apps/editor.md,
    /// "Exporting").
    #[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen)]
    pub struct ExportRequest {
        pub exporter: String,
        pub settings: Vec<u8>,
    }

    /// Where a block is listed: at the root, detached from every parent,
    /// inside a block, or in the account's Unfiled, which the host resolves
    /// to the account's own and where everything made without a place the
    /// person chose goes. A block in Unfiled reads back as `unfiled`, so an
    /// editor never learns Unfiled's id.
    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen, closed)]
    pub enum BlockParent {
        Root,
        Detached,
        Block(BlockId),
        Unfiled,
    }

    /// What a block is picked for.
    #[derive(Clone, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen, closed)]
    pub enum PickPurpose {
        /// To put in the block that asks: one there already, or made in it.
        #[default]
        Put,
        /// To make in this place, or link there.
        New(BlockParent),
        /// To go to: any the person may see, the `recent` ones first, or one made
        /// where `place` lies.
        GoTo {
            place: BlockParent,
            recent: Vec<BlockId>,
        },
    }

    /// Which blocks a pick offers: of these types (any when empty), never the
    /// excluded ones.
    #[derive(Clone, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen)]
    pub struct BlockFilter {
        pub purpose: PickPurpose,
        pub block_types: Vec<BlockTypeId>,
        pub excluded: Vec<BlockId>,
    }

    /// Where in a block a search found something (`search-hit`): the document
    /// within it, empty for a block that is one document, and the words of its
    /// first match (a phrase's words in a row), which is where the document's text
    /// first matches the query. The editor that shows the block selects the
    /// first place they occur, where it supports a location (`editor-event.reveal`).
    /// The words alone are enough: the first match is the first place in the
    /// text the query matches, so no earlier place holds the same words in text
    /// the editor shows as the index read it.
    #[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen)]
    pub struct SearchLocation {
        pub key: String,
        pub text: String,
    }

    /// A block chosen in a pick, whether it was there already (`linked`), and where the picker
    /// put one it made, none where that is left to whoever asked (`placed`). `name` is
    /// the one it has already (linked, imported from a file, or typed for a new one); `at` is
    /// where the words it was found by are in it.
    #[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen)]
    pub struct PickedBlock {
        pub block_id: BlockId,
        pub block_type: BlockTypeId,
        pub linked: bool,
        pub name: Option<String>,
        pub placed: Option<BlockParent>,
        pub at: Option<SearchLocation>,
    }

    /// What a pick answers: the block chosen, or none when the user cancelled.
    pub type BlockPick = Result<Option<PickedBlock>, Failure>;

    /// What a child an editor placed shows.
    #[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen, closed)]
    pub enum ChildContent {
        Block {
            block_id: BlockId,
            block_type: BlockTypeId,
            view_block: Option<BlockId>,
            editor: Option<EditorId>,
        },
        Host(HostPanel),
        Window(crate::HostWindowId),
        Creation {
            editor: EditorId,
            template: String,
        },
        ArtifactSettings {
            block_id: BlockId,
        },
        /// The body of a tab a descendant declared: the view `tab` of the
        /// instance that owns it, placed by the dock; `via` names at least
        /// one child. Only the root of a dock places one.
        DockTab(DockTabPath),
        Picker {
            filter: BlockFilter,
            parent: BlockParent,
        },
        /// A form renaming a block: the host runs it in the editor whose
        /// manifest accepts `rename` (opened with `opening-kind.rename`), which an
        /// editor places in a view it anchored. The form says it is done with
        /// `close-dialog`, which arrives as the child's `child-status.answer`.
        Rename(BlockId),
        Export {
            block_id: BlockId,
            request: ExportRequest,
        },
    }

    #[derive(Clone, Debug, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct ChildPlacement {
        pub child: crate::ChildId,
        pub content: ChildContent,
        pub rect: be_lib_geometry::Rect,
        pub clip: be_lib_geometry::Rect,
        pub own_frame: bool,
        pub top_bar: TopBar,
        /// The radius, in the view's points, the host rounds each of the
        /// child's corners by, from its top left clockwise: it shows the child
        /// clipped to its rect with those corners rounded, as the editor
        /// rounds the hole it cuts for it.
        pub corner_radii: [f32; 4],
        pub layer: ChildLayer,
        pub mode: ChildMode,
        pub intrinsic: Option<be_lib_geometry::Vec2>,
        /// Places the child sized to its content, taking at most this much
        /// room in the view's points: the host asks the child's view for this
        /// room, the child takes the smaller of it and its content and says
        /// how much it took, and the host shows it from `rect`'s top-left,
        /// clipped to `rect`.
        pub fit: Option<be_lib_geometry::Vec2>,
        pub opacity: f32,
        pub follows_view: bool,
        /// Set when the editor shows the child as a dialog, which the host
        /// passes on to the child's frame.
        pub dialog: Option<DialogFrame>,
        /// The editor's own dock tab whose body the child is placed in: the
        /// child's frame is requested `docked`, and the host splices the
        /// child's dock in place of that tab.
        pub docks: Option<u64>,
        /// What the child shows as to the user, in the view's points: the
        /// tab it is shown in, or its own rect when it has no tab; `none`
        /// when nothing of it is visible (a fullscreen tab). The host passes
        /// it on as the child's `frame-spec.anchor`.
        pub anchor: Option<be_lib_geometry::Rect>,
        /// The placer shows the child full screen. The host tells a program
        /// window it is full screen while this is set.
        pub fullscreen: bool,
        /// For a dialog in a view anchored to an edge, which opens as a sheet:
        /// how high the sheet it takes the place of stands, in whole points,
        /// which its own goes on from; 0 for none. The placer takes that one
        /// away once the dialog says how large it is, which it does as its
        /// sheet shows.
        pub stands: u32,
        /// The editor's latest ask that this child take the keyboard, as the
        /// person opening it or bringing it forward would: a serial that grows
        /// with each ask the editor makes, of any of its children; 0 for none.
        /// At the layout commit that carries a serial above every one the host
        /// acted on for the editor, the host moves the keyboard to the view
        /// that shows the child carrying the highest, at once, whether the
        /// child's app runs yet or not: keys typed before it does are dropped,
        /// never held. It only moves the keyboard within the editor: while the
        /// keyboard is outside the editor's views and the children they show,
        /// or a view that takes the keyboard (a dialog, a popover) is open, an
        /// ask does nothing.
        pub keyboard_ask: u64,
        /// How far from each edge of `rect`, in the view's points, the placer draws over the
        /// child: the child's `screen-request.insets`.
        pub insets: Insets,
    }

    /// A rectangle that hides the children placed before it.
    #[derive(Clone, Copy, Debug, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct Occluder {
        pub after: u32,
        pub rect: be_lib_geometry::Rect,
    }

    /// The children an instance placed in a view.
    #[derive(Clone, Debug, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct ChildPlacements {
        pub instance: crate::EditorInstanceId,
        pub view: crate::ViewId,
        /// The op of the last call the app made for the editor before this that makes a block
        /// (`blocks.create-block`, `create-block-of-file`), `none` before the first. The commit
        /// and that call reach their hosts by ways of their own, so the children open only once
        /// the block stack took a call of the editor's of that op or a later one.
        pub after: Option<u64>,
        pub children: Vec<ChildPlacement>,
        pub occluders: Vec<Occluder>,
    }

    /// How far a rectangle sits inside a view, from each of its edges.
    #[derive(Clone, Copy, Debug, Default, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct Insets {
        pub left: f32,
        pub top: f32,
        pub right: f32,
        pub bottom: f32,
    }

    /// An edge of an anchor space's bounds.
    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen, closed)]
    pub enum ViewEdge {
        Top,
        Bottom,
        Left,
        Right,
    }

    /// How a view that places itself hangs from its parent view: anchored to
    /// a rectangle in the parent's coordinates (the parent's points, or host
    /// coordinates when the parent is itself anchored), as a menu hangs from
    /// its button, or attached to an edge of the anchor space's bounds, as a
    /// sheet is.
    #[derive(Clone, Copy, Debug, PartialEq, Schema)]
    #[schema(unfrozen, closed)]
    pub enum ViewAnchor {
        Rect(be_lib_geometry::Rect),
        Edge(ViewEdge),
    }

    /// How a view the instance anchored places itself: a menu, popover,
    /// tooltip or sheet, allowed outside its parent's rectangle. `parent` is
    /// the view it hangs from: one the host asked for with an anchor space, or
    /// another anchored view of the instance, as a submenu hangs from its
    /// menu. `rect` is where the app laid it out, in host coordinates,
    /// against `anchor-space.bounds` of the view the chain hangs from: the
    /// view's own points are host points from `rect`'s top-left corner.
    /// With `dismiss-on-outside-press`, a press outside the view's chain (it
    /// and the views hanging from it) closes the chain: the instance hears
    /// `input-batch.dismissed`, and the press still reaches what it landed
    /// on. `trigger` is the control that opens and closes the view, in host
    /// coordinates like `rect`: a press on it closes nothing, so the
    /// control's own click closes the view rather than the press closing it
    /// and the click opening it again. `keyboard` gives the instance the
    /// keyboard while the view is open, or the first child the view places
    /// when it places one; `blocks-owner` keeps presses on the view the
    /// chain hangs from from reaching its content.
    #[derive(Clone, Copy, Debug, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct AnchoredPlacement {
        pub parent: crate::ViewId,
        pub anchor: ViewAnchor,
        pub rect: be_lib_geometry::Rect,
        pub dismiss_on_outside_press: bool,
        pub trigger: Option<be_lib_geometry::Rect>,
        pub keyboard: bool,
        pub blocks_owner: bool,
    }

    /// The part of an editor's world its frame shows, and at what scale.
    #[derive(Clone, Copy, Debug, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct ViewFrame {
        pub view: be_lib_geometry::Rect,
        pub scale: f32,
        /// No camera shows it: `view` is where the editor's placer put it, at the scale that fits
        /// the size it says its content wants.
        pub placed: bool,
    }

    /// An area a view dims beneath itself. The host fills it out to the
    /// display's edges for a view held to an edge of its bounds, past what
    /// of the display the view may use (a phone's bars), and for any other
    /// within what shows of the view it hangs from. It takes no input: the
    /// view's `floating` says which presses are the view's.
    #[derive(Clone, Copy, Debug, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct Scrim {
        /// In host coordinates, as `anchored-placement.rect` is.
        pub rect: be_lib_geometry::Rect,
        /// As dark as it is now: it may change with every frame.
        pub color: Color,
    }

    #[derive(Clone, Debug, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct FrameReport {
        pub screen: crate::ScreenId,
        /// The content area, as insets from the view's edges, so the host
        /// finds it for the view's current size while that size changes.
        /// `none` when the view holds none of the editor's content (a dock
        /// bar of its tools, a window of its own): the view that reports
        /// it is where the editor's camera, its active child taking the
        /// frame, and its frame's features are.
        pub content: Option<Insets>,
        pub painted: Vec<be_lib_geometry::Rect>,
        /// Where the view's overlays take input: their content and the
        /// areas their scrims block, clear or not.
        pub floating: Vec<be_lib_geometry::Rect>,
        /// The parts of `floating` the overlays paint, and what paints over
        /// the view's children and takes no input, which the host draws
        /// above the view's children: their content, with the view's clear
        /// color erased under it, so only what the overlays and the view
        /// draw there shows over the children and windows.
        pub floating_painted: Vec<be_lib_geometry::Rect>,
        /// The parts of `floating` that are marks over the view's own
        /// children (a dock splitter reaching over them), not overlays, and
        /// of `floating-painted`, `marks-painted`. The host keeps the
        /// windows the view opens above the marks, for drawing and input,
        /// and only the overlays above those windows.
        pub marks: Vec<be_lib_geometry::Rect>,
        pub marks_painted: Vec<be_lib_geometry::Rect>,
        /// Where the view has surfaces a pen draws on, and a finger only while the person lets
        /// fingers draw (`preferences.canvas-touch`).
        pub drawing: Vec<be_lib_geometry::Rect>,
        pub claims: Vec<be_lib_ui_types::PressClaim>,
        /// Where a press leaves the keyboard with the app's view that has it (a tool bar in a view
        /// of its own, beside the text it is for).
        pub keeps_focus: Vec<be_lib_geometry::Rect>,
        /// What changed of its accessibility tree since its last report: none when nothing did.
        pub description: Option<Description>,
        /// Set on the report of a screen the app opened for a view it
        /// anchored: how that view hangs, which every report of it repeats.
        /// The view closes when the app's layout no longer lists its
        /// screen.
        pub anchored: Option<AnchoredPlacement>,
        /// What a view the app anchored dims, if it dims anything (a sheet,
        /// a dialog): the host fills it under the view, over everything
        /// beneath, whoever drew that.
        pub scrim: Option<Scrim>,
        /// The opaque color the view is cleared to, when it is opaque: the
        /// host fills the view's rect with it under the view's children, so
        /// space the view leaves for a child shows it, never what is behind
        /// the view, until the child draws there or after it is gone. `none`
        /// for a view that shows what is behind it (a child placed over a
        /// canvas, a bar, a translucent window).
        pub backdrop: Option<Color>,
        /// The view the editor was handed when it laid this frame out
        /// (`editor-shown.view-frame`), for a view showing its content:
        /// a placer whose host keeps its camera elsewhere (a root) maps the
        /// children it places that follow its view
        /// (`child-placement.follows-view`) from it to the view it hands the
        /// editor next, and knows when a view it handed has been laid out.
        pub laid_view: Option<ViewFrame>,
    }

    #[derive(Clone, Debug, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct ScreenWindow {
        pub screen: crate::ScreenId,
        pub window: WindowRequests,
    }

    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen)]
    pub struct SurfaceRect {
        pub x: u32,
        pub y: u32,
        pub width: u32,
        pub height: u32,
    }

    /// `painted` is the placement each surface the frame painted was painted
    /// at: its size and raster are those of the texture now on that surface,
    /// which the host shows at that size whatever size the layout has asked for
    /// since, so a layout that lands before the present of its size never
    /// stretches the last one.
    #[derive(Clone, Debug, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct PresentedFrame {
        pub sequence: u64,
        pub painted: Vec<ScreenPlacement>,
        /// The screens of `painted` whose view still waited for something it
        /// shows (its content, a child's picture) when painted: a host taking
        /// a picture of a view to keep (a thumbnail) waits for a frame that
        /// does not list it.
        pub loading: Vec<crate::ScreenId>,
        /// The screens of `painted` whose view lacks something it shows for good (content that does
        /// not open), and says so in its place: a picture of one shows, but is not kept.
        pub failed: Vec<crate::ScreenId>,
        /// What the host draws beneath the screens of `painted` that lie on effects it offered
        /// (`screen-request.effects`). They are of the picture painted: the host shows, keeps and
        /// drops them with it.
        pub effects: Vec<ScreenEffects>,
    }

    /// The slabs a screen lies on, bottom first, under it and all the children its view places, in
    /// the pixels it is painted in. They go no further than the screen shows.
    #[derive(Clone, Debug, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct ScreenEffects {
        pub screen: crate::ScreenId,
        pub slabs: Vec<EffectSlab>,
    }

    /// A view of the app: an instance and one of its views.
    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen)]
    pub struct ViewRef {
        pub instance: crate::EditorInstanceId,
        pub view: crate::ViewId,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct WindowOver {
        pub view: ViewRef,
        pub at: be_lib_geometry::Pos2,
    }

    /// Where a window opens: at the pointer, with its corner at `at` in a
    /// view's points, or where a `host-place` the host gave says.
    #[derive(Clone, Debug, PartialEq, Schema)]
    #[schema(unfrozen, closed)]
    pub enum WindowPlacement {
        AtPointer,
        Over(WindowOver),
        Host(String),
    }

    /// A window the instance opens as a view of its own: `view`, laid out at
    /// `size` and painted in the same commit as `screen`, a screen the app
    /// numbered itself and lists in its layout, so the host shows the window
    /// in the frame that opens it. A window is always a window of its own:
    /// what points back to where it came from (a menu, a picker, a popover)
    /// is an anchored view. `level` keeps a window such as a bar in front of
    /// the app's normal windows; opening the view again changes it.
    #[derive(Clone, Debug, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct WindowOpen {
        pub view: crate::ViewId,
        pub screen: crate::ScreenId,
        pub opener: ViewRef,
        pub placement: WindowPlacement,
        pub size: be_lib_geometry::Vec2,
        pub level: WindowLevel,
    }

    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen)]
    pub struct WindowResizeBegin {
        pub view: crate::ViewId,
        pub edge: WindowEdge,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct WindowResize {
        pub view: crate::ViewId,
        pub size: be_lib_geometry::Vec2,
    }

    /// Moves an open window, keeping its size, to where `placement` says, as
    /// `open` would have put it there.
    #[derive(Clone, Debug, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct WindowPlace {
        pub view: crate::ViewId,
        pub placement: WindowPlacement,
    }

    /// What the app asks of the host about a window it shows: to open it
    /// (as a view of the instance it opened from, which the host places and
    /// shows from the screen the app opened it with),
    /// move or resize it with the pointer as a window manager does, raise it
    /// in front of the app's others, give it another size, put it
    /// somewhere else, or close it.
    /// The host answers through the window's screen: its size and scale, its
    /// `host-place`, focus as input, and closing as the screen going.
    #[derive(Clone, Debug, PartialEq, Schema)]
    #[schema(unfrozen, closed)]
    pub enum WindowRequest {
        Open(WindowOpen),
        BeginMove(crate::ViewId),
        Raise(crate::ViewId),
        BeginResize(WindowResizeBegin),
        Resize(WindowResize),
        Close(crate::ViewId),
        Place(WindowPlace),
    }

    /// What a frame laid out, sent before the app paints it: the size
    /// each view used, what each screen asks of its window and the children
    /// it placed, against the host state at `serial`.
    #[derive(Clone, Debug, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct LayoutCommit {
        pub serial: u64,
        pub sizes: Vec<ViewSize>,
        pub reports: Vec<FrameReport>,
        pub windows: Vec<ScreenWindow>,
        pub children: Vec<ChildPlacements>,
        pub window_requests: Vec<WindowRequest>,
        /// What the app's docks say to the host, in order.
        pub docks: Vec<DockMessage>,
        /// Each editor whose state changed since the last commit, as it is now,
        /// one with no screen included.
        pub editors: Vec<EditorReport>,
        /// Each view whose state changed since the last commit, as it is now.
        pub views: Vec<ViewReport>,
    }

    /// What an editor says of itself, as it is now: its host acts on it, and
    /// an editor that placed it reads it in its status (`child-status.state`).
    /// The app sends it in a layout commit (`layout-commit.editors`) once the
    /// editor opened, and when any of it changed; an editor that has sent none
    /// is as its default says. What belongs to one of its views is that view's
    /// (`view-state`).
    #[derive(Clone, Debug, Default, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct EditorState {
        /// The size its content wants, when it has one: a hint to a placer that
        /// chooses the child's size, such as a canvas card. A child placed sized
        /// to its content (`child-placement.fit`) reports the size it took as its
        /// view's `view-size` instead, which its placer reads here.
        pub intrinsic: Option<be_lib_geometry::Vec2>,
        /// Whether it takes the block dragged over it; false once the drag left
        /// it or was dropped.
        pub accepts_drag: bool,
        /// Where its focus is.
        pub focus: Option<Focus>,
        /// Shown as a dialog, whether it answers a dismissal itself
        /// (`surface-event.dismiss`) by asking to close with `close-dialog`; a
        /// picker does while it makes a block, by its `picked` once that is there.
        /// Until it says so, the host answers a `dismiss-child` for it at once,
        /// with `dismissed`.
        pub handles_dismiss: bool,
        /// Whether it asks to be shown full screen; false once the person ended
        /// it (`surface-event.stop-presenting`). An editor that then asks anew
        /// before it said so sends both, in order: the host shows it full screen
        /// again only once it heard the end.
        pub presents: bool,
        /// Opened on an artifact, what its settings say it is made from.
        pub artifact: Option<ArtifactDescription>,
        /// Why the artifact it makes could not be made again as its source last
        /// changed; none once it was.
        pub artifact_failure: Option<String>,
    }

    /// The state of one editor (`layout-commit.editors`).
    #[derive(Clone, Debug, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct EditorReport {
        pub instance: crate::EditorInstanceId,
        /// Whether it is the first since the editor opened, which every editor
        /// sends: what the host heard of it and of its views before was of an
        /// earlier opening of the same instance, and is forgotten.
        pub opened: bool,
        pub state: EditorState,
    }

    /// What an editor says of one of its views, as it is now.
    #[derive(Clone, Debug, Default, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct ViewState {
        /// The commands it offers: every one it registered, its menu's included,
        /// whether or not the host asks the app to `describe`. In what a placer
        /// reads (`child-status.frame`, `dock-tab.view`), only its menu's.
        pub actions: Vec<Action>,
        /// Its menu, whose entries name its `actions`. That of the view that
        /// holds the editor's content is its frame's (a placer reads it in
        /// `child-status.frame`); a dock view's is its tab's, which the host
        /// gives the root as that tab's `dock-tab.view`.
        pub menu: Vec<MenuEntry>,
    }

    /// The state of one view (`layout-commit.views`).
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct ViewReport {
        pub instance: crate::EditorInstanceId,
        pub view: crate::ViewId,
        pub state: ViewState,
    }

    /// What the host says of an editor, as it is now: an editor opens with it
    /// (`opening.context`) and watches it as a whole (`shell`'s
    /// `editor-context` watch).
    #[derive(Clone, Debug, Default, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct EditorContext {
        /// Whether the person may edit what it shows.
        pub editable: bool,
        /// Whether it shows its user's presence to others.
        pub presence: bool,
        /// Where the focus of the host is.
        pub focus: Option<Focus>,
        /// Whether this device hosts its block, and keeps hosting it.
        pub hosting: HostingHere,
        /// Opened on an artifact, its settings as saved; empty for any other.
        pub artifact: Vec<u8>,
    }

    /// The block an editor's focus is in, and the blocks it is shown through.
    #[derive(Clone, Debug, Default, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct Focus {
        pub block_id: Option<BlockId>,
        pub block_type: BlockTypeId,
        pub via: Vec<BlockId>,
    }

    /// What a frame painted, once it is painted: the answer to `draw`, with
    /// the serial of the layout commit it painted.
    #[derive(Clone, Debug, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct PresentCommit {
        pub serial: u64,
        pub repaint_after_micros: Option<u64>,
        pub animating: bool,
        pub presented: Option<PresentedFrame>,
        /// The frame has not yet taken in all the input it was sent: the host
        /// counts the next frame, not this one, as the one that answers it.
        pub input_waiting: bool,
    }

    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct OpenBlock {
        pub block_id: BlockId,
        pub block_type: BlockTypeId,
        pub view_block: Option<BlockId>,
        /// The origin of the web page the host runs in (`https://be3.example`),
        /// empty where the host is not a web page. On the web `fetch` is the
        /// browser's, so a server answers only if its CORS allows this origin.
        pub page_origin: String,
        /// The host draws the command palette, listing the actions every
        /// instance describes: the editor's frame keeps none of its own and
        /// asks the host for it with `shell-message.open-palette`.
        pub host_palette: bool,
    }

    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct OpenCreation {
        pub template: String,
    }

    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct OpenArtifact {
        pub block_id: BlockId,
        pub block_type: BlockTypeId,
        /// The block the artifact is made from.
        pub source: BlockId,
        /// The exporter of the source's editor that makes it.
        pub exporter: String,
    }

    /// The Export dialog of a block another editor placed as a child
    /// (`child-content.export`), in the app of the block's editor.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct OpenExport {
        pub block_id: BlockId,
        pub block_type: BlockTypeId,
        pub request: ExportRequest,
    }

    /// A picker another editor placed as a child, which answers with
    /// `shell-message.picked`.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct OpenPicker {
        pub filter: BlockFilter,
        pub parent: BlockParent,
        /// Placed in a view attached to an edge: the picker draws itself as
        /// a sheet, laid out for touch, which goes on from this height
        /// (`child-placement.stands`).
        pub sheet: Option<u32>,
    }

    /// A form renaming a block another editor placed as a child
    /// (`child-content.rename`).
    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen)]
    pub struct OpenRename {
        pub block_id: BlockId,
        /// Placed in a view attached to an edge: the form draws itself as a
        /// sheet.
        pub sheet: Option<u32>,
    }

    /// A host component opening on a block (the manifest's `hosts`): no frame,
    /// no view and no input, attached to the block's replica as an editor is.
    /// Host services that need a person or a screen (a picker, a dialog, the
    /// clipboard) refuse it, and it gets no gpu.
    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen)]
    pub struct OpenHost {
        pub block_id: BlockId,
        pub block_type: BlockTypeId,
    }

    /// An editor opening on a block its account may only join
    /// (`access-level.join`; projects/be3/guides/blocks/hosted.md, "Hosting"): it is given no
    /// content, only the block's host channel (`editor-event.channel`,
    /// `block-command.tell-host`). An editor open on a block whose access
    /// falls to Join, or rises from it, is closed and opened again as the
    /// other kind.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct OpenJoin {
        pub block_id: BlockId,
        pub block_type: BlockTypeId,
        pub page_origin: String,
        pub host_palette: bool,
    }

    /// How an editor instance opens: on a block, as the maker of a new one, to keep
    /// an artifact made, as the dialog of an artifact's settings, as a picker, as a form renaming a block, as the
    /// Export dialog of a block, as a host
    /// component, which has no frame, or on a block it may only join.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen, closed)]
    pub enum OpeningKind {
        Block(OpenBlock),
        Creation(OpenCreation),
        Artifact(OpenArtifact),
        ArtifactSettings(OpenArtifact),
        Picker(OpenPicker),
        Rename(OpenRename),
        Export(OpenExport),
        Host(OpenHost),
        Join(OpenJoin),
    }

    /// An editor instance opening: which instance, which editor, who opens it
    /// and how. An instance closed may be opened again under the same id: an
    /// editor whose block's access crosses between Join and View is closed and
    /// opened as the other kind (`open-join`). Each opening follows a close;
    /// an instance is never opened twice without one.
    #[derive(Clone, Debug, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct Opening {
        pub instance: crate::EditorInstanceId,
        pub editor: EditorId,
        pub account_id: AccountId,
        pub organization_id: OrganizationId,
        pub client_id: InstallationId,
        /// The blocks the account's settings on this device are read from, with their types: an
        /// editor that reads settings holds those it reads by at once, where reading each to
        /// learn of the next would have it wait for one after the other.
        pub settings: Vec<(BlockId, BlockTypeId)>,
        /// Whether the account has a server to share through, which a local account has not
        /// (projects/be3/guides/hosting.md, Local accounts): its editors show no access a block is
        /// viewed at, and Share says that it needs an account. Whether the
        /// account may share a given block is its access, apart from this. It
        /// holds for the instance's life, as the account it opens for does.
        pub offers_share: bool,
        pub kind: OpeningKind,
        /// The editor's context as it opens.
        pub context: EditorContext,
    }

    // Docking across apps. A docked view declares its own tree; the

    // host splices each declaration into the one of the instance that placed

    // it, in place of the tab the child is in, up to the root: the outermost

    // instance, whose dock is not docked, which holds the only state and

    // draws every tab bar, and alone hears and hosts its children's docks.

    /// A tab, as the instance that declares it names it: its own tab `tab`
    /// when `via` is empty, or else a tab of a docked child's declaration,
    /// through the children that lead to its owner, outermost first. Each
    /// child is numbered by the instance before it (the first by the instance
    /// that names the path), and `tab` by the owner: the id of the view
    /// (`view-id`) that is the tab's body.
    #[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen)]
    pub struct DockTabPath {
        pub via: Vec<crate::ChildId>,
        pub tab: u64,
    }

    /// What a node of a layout tree is called in its owner's tree: a name the
    /// owner chose, the same across runs, or the number the holder gave one
    /// the user made. Two owners' equal ids are two nodes.
    #[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen, closed)]
    pub enum DockNodeId {
        Own(String),
        Made(u64),
    }

    /// The node another lies in. `up` is 0 for one of the same owner's, and
    /// else how many owners outwards the one it is of is: 1 is the owner of
    /// the tab the tree hangs under. So a tab moved out of its owner's dock
    /// stays a node of its owner's tree.
    #[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen)]
    pub struct DockParent {
        pub up: u32,
        pub id: DockNodeId,
    }

    /// A side of a split's length: a share of what the sides in points leave,
    /// or points it keeps when the dock is resized.
    #[derive(Clone, Copy, Debug, PartialEq, Schema)]
    #[schema(unfrozen, closed)]
    pub enum DockLength {
        Share(f32),
        Points(f32),
    }

    /// One of the two sides of a split, the first on the left or on top.
    #[derive(Clone, Copy, Debug, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct DockSide {
        pub second: bool,
        pub length: DockLength,
    }

    /// Where a floating window is, in the points of the dock. `placed` is,
    /// for a window the host shows on its own, the `host-place` it last
    /// reported: where it was put, which `opens` may not say while the host
    /// keeps the window on smaller displays, and where it opens again. A
    /// `hidden` window keeps its place and shows when one of its tabs is
    /// shown. One of a higher `order` is over those of a lower.
    #[derive(Clone, Debug, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct DockFree {
        pub opens: DockWindowOpening,
        pub placed: Option<String>,
        pub hidden: bool,
        pub order: u32,
    }

    /// Where a node lies in its parent. `body` fills it: the one child of a
    /// tab or a window, or what fills the dock, whose parent is `none`. `at`
    /// is a tab's place among all the tabs of its stack, whoever owns them.
    /// `side` is one of a split's two. `free` is a floating window's, whose
    /// parent is `none`.
    #[derive(Clone, Debug, PartialEq, Schema)]
    #[schema(unfrozen, closed)]
    pub enum DockNodePlace {
        Body,
        At(u32),
        Side(DockSide),
        Free(DockFree),
    }

    /// The locked area a stack belongs to, whose tabs stay in it while it is
    /// `locked`, and into which no other goes. A stack that is locked names
    /// itself; one split off it names the same.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct DockArea {
        pub key: String,
        pub locked: bool,
    }

    /// A stack of tabs. `active` is the tab it shows, `none` where that is
    /// another owner's, it is empty, or the one it showed was closed and the
    /// one shown before that shows. `empty` is the view its owner draws in
    /// it while it holds no tab, which `keep` has it do rather than go. A
    /// `bare` one shows its one tab with no tab bar and takes no other. A
    /// `hide-empty-bar` one draws no bar while it holds no tab. One whose tab is
    /// the `first-page-of` another stands beside the rest with no tab bar and
    /// takes no other: a dock with too little room for it lays it over them when
    /// asked, and a stacked one shows it as the page beneath that other tab. A
    /// dock has one of them at most.
    #[derive(Clone, Debug, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct DockStack {
        pub active: Option<DockNodeId>,
        pub vertical: bool,
        pub icons_only: bool,
        pub sidebar: f32,
        pub keep: bool,
        pub area: Option<DockArea>,
        pub empty: Option<u64>,
        pub bare: bool,
        pub hide_empty_bar: bool,
        pub first_page_of: Option<DockNodeId>,
    }

    /// Whether the tabs in a tab's body, or in the dock joined in its place,
    /// stay in it. A `loose` one's come and go, and it goes once it holds one
    /// alone. So do a `together` one's, of which a stacked dock shows the two
    /// panes shown last, the first with that share of the room. A `locked`
    /// one's are held in it and no other tab comes in, until the user unlocks
    /// it. An `over` one holds pages in one bare stack, each over the one before it:
    /// the bars name it after the active one, which the user goes back from to
    /// the one before. Those after the active one were gone back from, and
    /// their owner is asked to close them.
    #[derive(Clone, Copy, Debug, PartialEq, Schema)]
    #[schema(unfrozen, closed)]
    pub enum DockTabHold {
        Loose,
        Together(f32),
        Locked,
        Unlocked,
        Over,
    }

    /// What a node is: a view (`view-id`) of its owner's, a tab, a stack of
    /// tabs, two sides, or a floating window. A tab's body is its child: its
    /// view, or a stack or split of more tabs. Where another dock is joined
    /// in place of a tab, that dock shows instead of its view.
    #[derive(Clone, Debug, PartialEq, Schema)]
    #[schema(unfrozen, closed)]
    pub enum DockNodeKind {
        View(u64),
        Tab(DockTabHold),
        Stack(DockStack),
        Split(DockDirection),
        Window,
    }

    /// A node of an owner's layout tree, which is a flat list of these. Its
    /// parent is `none` at the top.
    #[derive(Clone, Debug, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct DockTreeNode {
        pub id: DockNodeId,
        pub parent: Option<DockParent>,
        pub place: DockNodePlace,
        pub kind: DockNodeKind,
    }

    /// A change of an owner's tree, by the owner or by who holds it: the
    /// nodes it adds or changes, whole, and those it takes away. `against` is
    /// how many of the other's edits it was made with. The holder has the
    /// last word: an edit of the owner's that touches what the holder has
    /// changed since is dropped, and so are those that owner made on top of
    /// it before it heard so.
    #[derive(Clone, Debug, Default, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct DockEdit {
        pub against: u64,
        pub put: Vec<DockTreeNode>,
        pub gone: Vec<DockNodeId>,
    }

    /// `horizontal` puts the halves side by side, the first on the left.
    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen, closed)]
    pub enum DockDirection {
        Horizontal,
        Vertical,
    }

    /// Where a window opens the first time it is added: at a rect, at a
    /// size where the host puts new windows, or filling its display's area,
    /// to go back to a size.
    #[derive(Clone, Copy, Debug, PartialEq, Schema)]
    #[schema(unfrozen, closed)]
    pub enum DockWindowOpening {
        At(be_lib_geometry::Rect),
        Sized(be_lib_geometry::Vec2),
        Filling(be_lib_geometry::Vec2),
    }

    /// A picture a tab shows. `name` is made of what it shows, so the same
    /// picture has the same name everywhere. `pixels` are left out where the
    /// declaration the dock made before this one has a picture of that name.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct DockPicture {
        pub name: u64,
        pub pixels: Option<super::types::Picture>,
    }

    /// How a declared tab looks. `key` names it for good, across runs, in
    /// the declaring instance: what a layout is saved under, which the host
    /// prefixes when it splices. `glyph` is a glyph of the host's icon font,
    /// as a menu's, or empty.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct DockTab {
        pub tab: DockTabPath,
        /// The tab in its owner's layout tree.
        pub node: DockNodeId,
        /// The locked tab of its owner's layout tree it was declared in, if
        /// any, which it may go back into where the user moved it out.
        pub within: Option<DockNodeId>,
        pub key: String,
        pub title: String,
        pub glyph: String,
        pub closable: bool,
        /// Whether the user may ask to add a document beside it (`dock-tab-event.add`).
        pub adds: bool,
        /// Whether Back closes the tab it leaves. False for a tab whose closing can lose work, such as
        /// a program's window: Back then returns from it and leaves it open. True promises that the
        /// owner closes it on `dock-tab-event.close`, so a page left over another is out of sight.
        pub back_closes: bool,
        /// The places above what the tab shows, from the outermost, such as
        /// the folders it is in: shown before its title where there is room,
        /// for the user to pick one (`dock-tab-event.go-to`). Empty for the
        /// pages it lies over (`dock-tab-hold.over`).
        pub path: Vec<DockPathPlace>,
        /// What is unread in the tab's block, which the tab shows beside its
        /// title as a badge; zero shows none.
        pub unread: u32,
        /// The document this tab is a side pane of, such as its history: a tab
        /// that holds both goes by the document alone.
        pub side_pane_of: Option<DockTabPath>,
        /// Names the tabs whose windows belong together, such as one
        /// program's, which the user steps through apart from the others.
        pub group: Option<String>,
        /// Shown in place of the title while there is one, such as how to
        /// come back from what the tab does with the pointer.
        pub notice: Option<String>,
        /// Shown in place of the glyph.
        pub picture: Option<DockPicture>,
        /// Whether the tab's menu offers full screen.
        pub may_fullscreen: bool,
        /// Whether its floating window can be hidden, by the tab's menu, the
        /// window keys or its content: set by an instance that lists hidden
        /// windows, so each can be found again.
        pub may_hide: bool,
        /// The menu of the tab's view, with the actions it names, which the
        /// root shows on the tab's bar. The host fills it in as it splices a
        /// declaration; a declaring instance leaves it empty. The root runs one
        /// with `shell-message.run-action`.
        pub view: ViewState,
    }

    /// A place above what a tab shows, which its bar names.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct DockPathPlace {
        pub title: String,
        pub glyph: String,
    }

    /// A dialog of the dock, which the root presents as it presents its own,
    /// over `parent` (a tab of the tree or another dialog): a window, modal
    /// when `modal`. A popover-style dialog (a card pointing at a control or
    /// a tab) is no dock dialog: its owner draws it as an anchored view of
    /// its own. Its body is the owner's view `tab`, which is no tab of
    /// the tree; closing it reaches the owner as a `close` of `tab`.
    #[derive(Clone, Debug, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct DockDialog {
        pub tab: DockTabPath,
        pub parent: DockTabPath,
        pub title: String,
        /// Shown in place of the title, as a tab's.
        pub notice: Option<String>,
        pub glyph: String,
        pub size: be_lib_geometry::Vec2,
        pub modal: bool,
        pub closable: bool,
    }

    /// An edge of a pane's body.
    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen, closed)]
    pub enum DockEdge {
        Top,
        Bottom,
        Left,
        Right,
    }

    /// A bar popped out into a window of the dock, its top-left corner at
    /// `origin` from that of the pane that shows its tab, or, for a bar of the
    /// outermost dock's own, of the dock, laid out as if along `edge`.
    #[derive(Clone, Copy, Debug, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct DockBarWindow {
        pub edge: DockEdge,
        pub origin: be_lib_geometry::Pos2,
    }

    /// Where along its edge a bar sits: at the edge's start (its
    /// left, or its top), its centre or its end.
    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen, closed)]
    pub enum DockAlign {
        Start,
        Center,
        End,
    }

    /// Which edge of its owner's body a bar sits at, and where along it:
    /// bars at one edge and alignment line up (floating over it they stack
    /// away from the edge, docked beside it they sit along it), and bars at
    /// different alignments sit side by side.
    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen)]
    pub struct DockBarEdge {
        pub edge: DockEdge,
        pub align: DockAlign,
    }

    /// Where a bar sits: floating `over` an edge of its owner's body, in the
    /// band `beside` the body inside its pane along that edge, which every
    /// bar docked there shares, or in a window.
    #[derive(Clone, Copy, Debug, PartialEq, Schema)]
    #[schema(unfrozen, closed)]
    pub enum DockBarPlacement {
        Over(DockBarEdge),
        Beside(DockBarEdge),
        Window(DockBarWindow),
    }

    /// A bar of the dock: an entry that belongs to the tab `owner` and shows
    /// while it does, or, with no `owner`, to the declaring dock itself,
    /// showing whichever tab is shown and wrapping the whole dock (a docked
    /// dock's own bars, which the root gives the tab that hosts it), at
    /// `placement` (in a declaration the one it starts at).
    /// Its body is the owner's view `tab`, which is no tab of the tree. `size`
    /// is how large its owner measured it along its placement's edge, down the
    /// side if `vertical`, which is the size the root gives the view; zero until
    /// it is measured, and then it takes no room and shows nothing. The
    /// owner lays it out turned only once the view has the size it turned to.
    /// `key` names it for good, as a tab's does. `open` while a menu or panel
    /// its owner opened from it shows, which keeps a band that hides out from
    /// under it.
    /// `display` is the display a dock's own bar is on until it is moved, by the
    /// `name` its holder tells (`dock-hosted-area`), `none` for the first. `like` is
    /// the bar of the first display that one of a dock's own on a further display
    /// starts out placed as.
    #[derive(Clone, Debug, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct DockBar {
        pub tab: DockTabPath,
        pub key: String,
        pub owner: Option<DockTabPath>,
        pub placement: DockBarPlacement,
        pub size: be_lib_geometry::Vec2,
        pub vertical: bool,
        pub open: bool,
        pub display: Option<String>,
        pub like: Option<DockTabPath>,
    }

    /// How the dock a view declares looks, which its holder shows in place
    /// of the tab the view's instance was placed in: its tabs, whose places
    /// its layout tree says (`dock-edit`), and what is beside them. An app
    /// declares only its own; the root hears declarations the host spliced.
    #[derive(Clone, Debug, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct DockDeclaration {
        pub tabs: Vec<DockTab>,
        /// The tab with the focus where the dock is first shown.
        pub focus: Option<DockTabPath>,
        pub groups: Vec<DockGroupTitle>,
        pub dialogs: Vec<DockDialog>,
        pub bars: Vec<DockBar>,
        pub closed: Vec<DockClosedTab>,
        pub lifted: Vec<DockLiftedTab>,
    }

    /// The tab of what an editor drags out of itself (`drag-start.opens`), which
    /// `lifted` numbers: one of those declared, or, where it is not open yet, that of
    /// nothing else declared. Dropped where the root shows tabs, one that is not open
    /// is asked for (`dock-tab-event.open`), and goes there as it is declared; its owner
    /// no longer declaring it here without that is how it says that it opens none.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct DockLiftedTab {
        pub lifted: u64,
        pub tab: DockTabPath,
        pub title: String,
        pub glyph: String,
    }

    /// A tab its owner closed and can open again, which the switcher of a
    /// stacked dock lists after the open ones: `tab` is that of nothing else
    /// declared, and picking it (`dock-tab-event.open`) asks its owner to open it.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct DockClosedTab {
        pub tab: DockTabPath,
        pub title: String,
        pub glyph: String,
    }

    /// What a tab that holds more tabs, and is none of `tabs`, is called in
    /// its bar. `node` is its own in the tree of the dock `via` leads to.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct DockGroupTitle {
        pub via: Vec<crate::ChildId>,
        pub node: DockNodeId,
        pub title: String,
    }

    /// Where a bar of the layout sits now; `owner` as in `dock-bar`.
    /// A `hidden` bar takes no room and is not drawn until it is shown
    /// again. A bar of a tab hosting a joined dock lies around the
    /// whole of that dock. A dock's own
    /// bar shows on the display `display` it was moved to while that is there,
    /// else on its `home` (`dock-bar.display`), and nowhere while neither is.
    #[derive(Clone, Debug, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct DockPlacedBar {
        pub bar: DockTabPath,
        pub owner: Option<DockTabPath>,
        pub placement: DockBarPlacement,
        pub hidden: bool,
        pub home: Option<String>,
        pub display: Option<String>,
    }

    /// A band of a dock's own bars, along `edge` of `display`, which is `none`
    /// for the first.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct DockBand {
        pub display: Option<String>,
        pub edge: DockEdge,
    }

    /// What of a dock's layout its tree does not say: where its bars are,
    /// how it is arranged where it is compact, which bands hide until they
    /// are revealed (`none` for a dock joined in place of a tab of another's,
    /// whose bands they are), and which tab each was opened from. A bar or a
    /// tab it does not name stays as it is.
    #[derive(Clone, Debug, Default, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct DockArranged {
        pub bars: Vec<DockPlacedBar>,
        pub compact: Vec<DockCompact>,
        pub auto_hidden: Option<Vec<DockBand>>,
        pub openers: Vec<DockOpener>,
    }

    /// `tab` was opened from the tab `from`, where back goes from it.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct DockOpener {
        pub tab: DockTabPath,
        pub from: DockTabPath,
        pub going_back: DockGoingBack,
    }

    /// What going back from a tab does with it: one open before stays open,
    /// and one opened from there closes, unless both are documents of one
    /// tab. It then closes with the tab it was opened from.
    #[derive(Clone, Copy, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen, closed)]
    pub enum DockGoingBack {
        Stays,
        Closes,
    }

    /// How a compact dock arranges a tree with a bare stage pane, by the
    /// stage's tab: the gathered pane of the tree's other tabs shows
    /// `shown`, takes `portrait` points below the stage or `landscape`
    /// points beside it once the user drags its splitter, and is `folded`
    /// to its tab strip.
    #[derive(Clone, Debug, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct DockCompact {
        pub stage: DockTabPath,
        pub shown: Option<DockTabPath>,
        pub portrait: Option<f32>,
        pub landscape: Option<f32>,
        pub folded: bool,
    }

    /// How the root lays out its dock: `compact` and `stacked` are a
    /// narrow or short dock, which gathers the panes of a tree with a bare
    /// stage beside the stage (`dock-compact`); `stacked` shows one tab or
    /// gathered tree at a time.
    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen, closed)]
    pub enum DockMode {
        Tiled,
        Compact,
        Stacked,
    }

    /// What the root shows of a docked dock, in the declaring instance's own
    /// paths. Its
    /// layout tree says where each tab is (`dock-edit`), and `arranged` the
    /// rest. `tabs` is every declared tab it holds, `visible` the tabs whose
    /// bodies are on screen, the only `tab(t)`
    /// views the host shows; `shown` the tab a stacked dock shows. The
    /// host splits what the root hosts into each instance's own part, where
    /// a spliced child's group is the tab it was placed in again.
    #[derive(Clone, Debug, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct DockHosted {
        pub arranged: DockArranged,
        pub tabs: Vec<DockTabPath>,
        pub focused: Option<DockTabPath>,
        pub shown: Option<DockTabPath>,
        pub visible: Vec<DockTabPath>,
        pub fullscreen: Option<DockTabPath>,
        pub mode: DockMode,
        /// What the root draws over each tab's body, such as a bar floating
        /// over an edge, in the points of the view that shows the body, so
        /// the editor keeps what it reveals clear of it.
        pub covers: Vec<DockCover>,
        /// The displays it is on, the first first, empty for a dock joined in place
        /// of a tab of another app's.
        pub areas: Vec<DockHostedArea>,
        /// Where the floating window of each tab in one is, empty for a dock
        /// joined in place of a tab of another app's.
        pub windows: Vec<DockPlacedWindow>,
        /// The number of the display the pointer is on, over whatever is shown there. `none` for
        /// a dock joined in place of a tab of another app's.
        pub pointed: Option<u32>,
        /// The tab the user was last called back to, such as a modal dialog
        /// by a press on what it blocks.
        pub called: Option<DockCalled>,
        /// The bar being carried, where the root shows it as it would lie dropped now. Its editor
        /// lays it out for that place, which `arranged` has only once it is dropped.
        pub carried: Option<DockCarriedBar>,
    }

    #[derive(Clone, Debug, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct DockCarriedBar {
        pub bar: DockTabPath,
        pub placement: DockBarPlacement,
    }

    /// A display a dock is on: `display` counts the host's displays as in
    /// `dock-snapped`, and `name` is what the display is known by whatever its
    /// number. `rect` is what the dock's own docked bars leave of it, in points
    /// from its corner, empty until it is laid out.
    #[derive(Clone, Debug, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct DockHostedArea {
        pub display: u32,
        pub name: String,
        pub rect: be_lib_geometry::Rect,
    }

    #[derive(Clone, Debug, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct DockCover {
        pub tab: DockTabPath,
        pub rect: be_lib_geometry::Rect,
    }

    /// `count` goes up with every call, of this tab or another.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct DockCalled {
        pub tab: DockTabPath,
        pub count: u64,
    }

    /// The part of what a display's bars leave that a window fills.
    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen, closed)]
    pub enum DockSnap {
        Left,
        Right,
        Fill,
    }

    /// `display` counts the host's displays from 0, in the order it lists them.
    #[derive(Clone, Copy, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct DockSnapped {
        pub snap: DockSnap,
        pub display: u32,
    }

    /// `rect` is in points from the corner of the display, which `display`
    /// names as in `dock-snapped`.
    #[derive(Clone, Copy, Debug, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct DockWindowAt {
        pub rect: be_lib_geometry::Rect,
        pub display: u32,
    }

    /// Where a floating window is, or is to go.
    #[derive(Clone, Copy, Debug, PartialEq, Schema)]
    #[schema(unfrozen, closed)]
    pub enum DockWindowPlace {
        Hidden,
        Snapped(DockSnapped),
        At(DockWindowAt),
    }

    /// The floating window holding `tab`, at `place`.
    #[derive(Clone, Debug, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct DockPlacedWindow {
        pub tab: DockTabPath,
        pub place: DockWindowPlace,
    }

    /// `none` pops the bar out into a window where it now is.
    #[derive(Clone, Debug, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct DockBarPlace {
        pub bar: DockTabPath,
        pub placement: Option<DockBarPlacement>,
    }

    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen, closed)]
    pub enum DockDragStage {
        Move,
        Drop,
        Cancel,
    }

    /// The user dragging bar `bar` by a grip in its body: `at` is the
    /// pointer in the points of the view showing the body. The first
    /// `move` begins the drag, which the root carries, showing where the bar
    /// would go; `drop` puts it there and `cancel` leaves it.
    #[derive(Clone, Debug, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct DockBarMove {
        pub bar: DockTabPath,
        pub at: be_lib_geometry::Pos2,
        pub stage: DockDragStage,
    }

    /// Hides bar `bar` (`hidden`) or shows it again.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct DockBarHide {
        pub bar: DockTabPath,
        pub hidden: bool,
    }

    /// What a hosted dock asks of its holder: to show a tab the user switches to, which leaves
    /// where back goes from it, to open one from the tab shown, which back then returns to, to
    /// give a tab the keyboard once it shows, to arrange it as it was, to show a tab full screen,
    /// covering the display it is on (`none` leaves full screen), or to place, move, hide or show
    /// one of its bars. `place-window` puts the floating window holding a tab somewhere, showing
    /// it unless that is `hidden`; the root keeps it inside what the display's bars leave. `switch`
    /// opens the list of its tabs, where it shows one at a time.
    #[derive(Clone, Debug, PartialEq, Schema)]
    #[schema(unfrozen, closed)]
    pub enum DockRequest {
        Show(DockTabPath),
        Open(DockOpen),
        GiveKeyboard(DockTabPath),
        Arrange(DockArranged),
        Fullscreen(Option<DockTabPath>),
        PlaceBar(DockBarPlace),
        MoveBar(DockBarMove),
        HideBar(DockBarHide),
        PlaceWindow(DockPlacedWindow),
        Switch,
    }

    /// Opens `tab` from the tab `from`, which holds the link followed, else
    /// from the tab shown.
    #[derive(Clone, Debug, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct DockOpen {
        pub tab: DockTabPath,
        pub from: Option<DockTabPath>,
    }

    #[derive(Clone, Debug, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct DockDeclare {
        pub instance: crate::EditorInstanceId,
        pub declaration: Option<DockDeclaration>,
    }

    /// An instance's change of its layout tree.
    #[derive(Clone, Debug, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct DockInstanceEdit {
        pub instance: crate::EditorInstanceId,
        pub edit: DockEdit,
    }

    #[derive(Clone, Debug, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct DockInstanceRequest {
        pub instance: crate::EditorInstanceId,
        pub request: DockRequest,
    }

    /// A docked child an instance placed.
    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen)]
    pub struct DockChild {
        pub instance: crate::EditorInstanceId,
        pub child: crate::ChildId,
    }

    /// What the root does with a docked child's tab.
    #[derive(Clone, Debug, PartialEq, Schema)]
    #[schema(unfrozen, closed)]
    pub enum DockHold {
        /// It hosts the child's dock in place of the tab: what it holds of
        /// it, replacing the last.
        Hosted(DockHosted),
        /// It shows the tab's body itself, where it places the child, hosting
        /// no dock of the child's: the child stays open while the tab is
        /// hidden and it is not placed.
        Placing,
        /// It let the tab go, or shows another child in it.
        Released,
    }

    /// `tree` is that of the child's own dock (`dock-joined`) the instance
    /// heard last, 0 for none. It sends one again whenever that changes, even
    /// with the same hold: its answer to that dock.
    #[derive(Clone, Debug, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct DockChildHosted {
        pub child: DockChild,
        pub hold: DockHold,
        pub tree: u64,
    }

    /// The root's change of the layout tree `tree` of a child's.
    #[derive(Clone, Debug, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct DockChildEdit {
        pub child: DockChild,
        pub tree: u64,
        pub edit: DockEdit,
    }

    /// What the user does with a tab, which its owner carries out: closes one
    /// that is open, asks for a document to add beside one, opens again one of
    /// `dock-declaration.closed`, or goes from one to a place above it.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen, closed)]
    pub enum DockTabEvent {
        Close(DockTabPath),
        Add(DockTabPath),
        Open(DockTabPath),
        GoTo(DockGoTo),
    }

    /// `place` counts in the `path` of `tab`. The path may have changed since: its owner ignores a
    /// place that is gone.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct DockGoTo {
        pub tab: DockTabPath,
        pub place: u32,
    }

    /// `event` is in the child's paths; the host tells the tab's owner.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct DockChildEvent {
        pub child: DockChild,
        pub event: DockTabEvent,
    }

    /// What an app's docks say, in a frame. An instance whose main view is
    /// `docked` (its screen request) declares its dock, replacing the last
    /// declaration, `none` withdrawing it, changes its layout
    /// tree, and asks of the root. The root
    /// hosts each docked child's spliced declaration: it says what it does
    /// with the child's tab (`dock-hold`), changes the layout trees as the
    /// user does, and passes on what the user does with a tab.
    #[derive(Clone, Debug, PartialEq, Schema)]
    #[schema(unfrozen, closed)]
    pub enum DockMessage {
        Declare(DockDeclare),
        Edit(DockInstanceEdit),
        Request(DockInstanceRequest),
        Host(DockChildHosted),
        ChildEdit(DockChildEdit),
        Event(DockChildEvent),
    }

    /// How a docked child's dock looks, or its withdrawal.
    #[derive(Clone, Debug, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct DockDeclaredChild {
        pub child: crate::ChildId,
        pub declaration: Option<DockDeclaration>,
    }

    /// The layout tree `tree` of the instance `owner` leads to from the child,
    /// itself with none, whose dock is joined in place of the tab whose view
    /// is `tab`. Its nodes follow with `child-edit`, all of them with the
    /// first. A number is never given twice.
    #[derive(Clone, Debug, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct DockJoined {
        pub child: crate::ChildId,
        pub tree: u64,
        pub owner: Vec<crate::ChildId>,
        pub tab: u64,
        /// The block the instance edits.
        pub block: Uuid,
    }

    /// The layout tree `tree` of the child's is no longer in its dock.
    #[derive(Clone, Copy, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct DockLeft {
        pub child: crate::ChildId,
        pub tree: u64,
    }

    /// The change its owner made of the layout tree `tree` of the child's.
    #[derive(Clone, Debug, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct DockJoinedEdit {
        pub child: crate::ChildId,
        pub tree: u64,
        pub edit: DockEdit,
    }

    /// What a child asks, or one placed within it, whose paths are the
    /// child's.
    #[derive(Clone, Debug, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct DockChildRequest {
        pub child: crate::ChildId,
        pub request: DockRequest,
    }

    /// For a docked instance: what the root shows of its own
    /// tabs (`none` until the root hosts it, and again once it lets go), the
    /// root's changes of its layout tree, and
    /// what the user does with one of its tabs. For the root, of each docked child it
    /// placed: how its dock looks with its descendants' spliced
    /// in (`none` once it withdrew it or closed), the layout tree of each and
    /// their changes of it, and what the child or a
    /// descendant asks of the dock.
    #[derive(Clone, Debug, PartialEq, Schema)]
    #[schema(unfrozen, closed)]
    pub enum DockUpdate {
        Hosted(Option<DockHosted>),
        Edit(DockEdit),
        Event(DockTabEvent),
        Child(DockDeclaredChild),
        Joined(DockJoined),
        ChildEdit(DockJoinedEdit),
        Left(DockLeft),
        ChildRequest(DockChildRequest),
    }
}

/// What an app describes to assistive technology, and what it is asked to
/// do there: AccessKit's shapes, as the app and host exchange them.
pub mod accessibility {
    pub use be_lib_ui_types::types::KeyChord;
    use be_wasm_schema::Schema;
    use uuid::Uuid;

    /// A tree's id, AccessKit's uuid.
    pub type TreeId = Uuid;

    /// A node of a tree, numbered by the app that describes it.
    pub type NodeId = u64;

    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen, closed)]
    pub enum NodeAction {
        Click,
        Focus,
        Blur,
        Collapse,
        Expand,
        CustomAction,
        Decrement,
        Increment,
        HideTooltip,
        ShowTooltip,
        ReplaceSelectedText,
        ScrollDown,
        ScrollLeft,
        ScrollRight,
        ScrollUp,
        ScrollIntoView,
        ScrollToPoint,
        SetScrollOffset,
        SetTextSelection,
        SetSequentialFocusNavigationStartingPoint,
        SetValue,
        ShowContextMenu,
    }

    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen, closed)]
    pub enum ScrollUnit {
        Item,
        Page,
    }

    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen, closed)]
    pub enum ScrollHint {
        TopLeft,
        BottomRight,
        TopEdge,
        BottomEdge,
        LeftEdge,
        RightEdge,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct Point {
        pub x: f64,
        pub y: f64,
    }

    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen)]
    pub struct TextPosition {
        pub node: NodeId,
        pub character_index: u64,
    }

    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen)]
    pub struct TextSelection {
        pub anchor: TextPosition,
        pub focus: TextPosition,
    }

    #[derive(Clone, Debug, PartialEq, Schema)]
    #[schema(unfrozen, closed)]
    pub enum ActionData {
        CustomAction(i32),
        Value(String),
        NumericValue(f64),
        ScrollUnit(ScrollUnit),
        ScrollHint(ScrollHint),
        ScrollToPoint(Point),
        SetScrollOffset(Point),
        SetTextSelection(TextSelection),
    }

    /// An action assistive technology asks of a described node.
    #[derive(Clone, Debug, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct ActionRequest {
        pub action: NodeAction,
        pub target_tree: TreeId,
        pub target_node: NodeId,
        pub data: Option<ActionData>,
    }

    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen, closed)]
    pub enum Role {
        Unknown,
        TextRun,
        Cell,
        Label,
        Image,
        Link,
        Row,
        ListItem,
        ListMarker,
        TreeItem,
        ListBoxOption,
        MenuItem,
        MenuListOption,
        Paragraph,
        GenericContainer,
        CheckBox,
        RadioButton,
        TextInput,
        Button,
        DefaultButton,
        Pane,
        RowHeader,
        ColumnHeader,
        RowGroup,
        List,
        Table,
        LayoutTableCell,
        LayoutTableRow,
        LayoutTable,
        Switch,
        Menu,
        MultilineTextInput,
        SearchInput,
        DateInput,
        DateTimeInput,
        WeekInput,
        MonthInput,
        TimeInput,
        EmailInput,
        NumberInput,
        PasswordInput,
        PhoneNumberInput,
        UrlInput,
        Abbr,
        Alert,
        AlertDialog,
        Application,
        Article,
        Audio,
        Banner,
        Blockquote,
        Canvas,
        Caption,
        Caret,
        Code,
        ColorWell,
        ComboBox,
        EditableComboBox,
        Complementary,
        Comment,
        ContentDeletion,
        ContentInsertion,
        ContentInfo,
        Definition,
        DescriptionList,
        Details,
        Dialog,
        DisclosureTriangle,
        Document,
        EmbeddedObject,
        Emphasis,
        Feed,
        FigureCaption,
        Figure,
        Footer,
        Form,
        Grid,
        GridCell,
        Group,
        Header,
        Heading,
        Iframe,
        IframePresentational,
        ImeCandidate,
        Keyboard,
        Legend,
        LineBreak,
        ListBox,
        Log,
        Main,
        Mark,
        Marquee,
        Math,
        MenuBar,
        MenuItemCheckBox,
        MenuItemRadio,
        MenuListPopup,
        Meter,
        Navigation,
        Note,
        PluginObject,
        ProgressIndicator,
        RadioGroup,
        Region,
        RootWebArea,
        Ruby,
        RubyAnnotation,
        ScrollBar,
        ScrollView,
        Search,
        Section,
        SectionFooter,
        SectionHeader,
        Slider,
        SpinButton,
        Splitter,
        Status,
        Strong,
        Suggestion,
        SvgRoot,
        Tab,
        TabList,
        TabPanel,
        Term,
        Time,
        Timer,
        TitleBar,
        Toolbar,
        Tooltip,
        Tree,
        TreeGrid,
        Video,
        WebView,
        Window,
        PdfActionableHighlight,
        PdfRoot,
        GraphicsDocument,
        GraphicsObject,
        GraphicsSymbol,
        DocAbstract,
        DocAcknowledgements,
        DocAfterword,
        DocAppendix,
        DocBackLink,
        DocBiblioEntry,
        DocBibliography,
        DocBiblioRef,
        DocChapter,
        DocColophon,
        DocConclusion,
        DocCover,
        DocCredit,
        DocCredits,
        DocDedication,
        DocEndnote,
        DocEndnotes,
        DocEpigraph,
        DocEpilogue,
        DocErrata,
        DocExample,
        DocFootnote,
        DocForeword,
        DocGlossary,
        DocGlossRef,
        DocIndex,
        DocIntroduction,
        DocNoteRef,
        DocNotice,
        DocPageBreak,
        DocPageFooter,
        DocPageHeader,
        DocPageList,
        DocPart,
        DocPreface,
        DocPrologue,
        DocPullquote,
        DocQna,
        DocSubtitle,
        DocTip,
        DocToc,
        ListGrid,
        Terminal,
    }

    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen, closed)]
    pub enum NodeFlag {
        Hidden,
        Multiselectable,
        Required,
        Visited,
        Busy,
        LiveAtomic,
        Modal,
        TouchTransparent,
        ReadOnly,
        Disabled,
        Italic,
        ClipsChildren,
        IsLineBreakingObject,
        IsPageBreakingObject,
        IsSpellingError,
        IsGrammarError,
        IsSearchMatch,
        IsSuggestion,
    }

    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen, closed)]
    pub enum Invalid {
        True,
        Grammar,
        Spelling,
    }

    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen, closed)]
    pub enum Toggled {
        False,
        True,
        Mixed,
    }

    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen, closed)]
    pub enum Live {
        Off,
        Polite,
        Assertive,
    }

    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen, closed)]
    pub enum TextDirection {
        LeftToRight,
        RightToLeft,
        TopToBottom,
        BottomToTop,
    }

    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen, closed)]
    pub enum Orientation {
        Horizontal,
        Vertical,
    }

    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen, closed)]
    pub enum SortDirection {
        Ascending,
        Descending,
        Other,
    }

    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen, closed)]
    pub enum AriaCurrent {
        False,
        True,
        Page,
        Step,
        Location,
        Date,
        Time,
    }

    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen, closed)]
    pub enum AutoComplete {
        Inline,
        List,
        Both,
    }

    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen, closed)]
    pub enum HasPopup {
        Menu,
        Listbox,
        Tree,
        Grid,
        Dialog,
    }

    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen, closed)]
    pub enum ListStyle {
        Circle,
        Disc,
        Image,
        Numeric,
        Square,
        Other,
    }

    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen, closed)]
    pub enum TextAlign {
        Left,
        Right,
        Center,
        Justify,
    }

    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen, closed)]
    pub enum VerticalOffset {
        Subscript,
        Superscript,
    }

    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen, closed)]
    pub enum TextDecorationStyle {
        Solid,
        Dotted,
        Dashed,
        Double,
        Wavy,
    }

    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen)]
    pub struct Color {
        pub red: u8,
        pub green: u8,
        pub blue: u8,
        pub alpha: u8,
    }

    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen)]
    pub struct TextDecoration {
        pub style: TextDecorationStyle,
        pub color: Color,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct NodeRect {
        pub x0: f64,
        pub y0: f64,
        pub x1: f64,
        pub y1: f64,
    }

    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct CustomAction {
        pub id: i32,
        pub description: String,
    }

    /// One property of a node AccessKit describes.
    #[derive(Clone, Debug, PartialEq, Schema)]
    #[schema(unfrozen, closed)]
    pub enum NodeProperty {
        Children(Vec<NodeId>),
        Controls(Vec<NodeId>),
        Details(Vec<NodeId>),
        DescribedBy(Vec<NodeId>),
        FlowTo(Vec<NodeId>),
        LabelledBy(Vec<NodeId>),
        Owns(Vec<NodeId>),
        RadioGroup(Vec<NodeId>),
        ActiveDescendant(NodeId),
        ErrorMessage(NodeId),
        InPageLinkTarget(NodeId),
        MemberOf(NodeId),
        NextOnLine(NodeId),
        PreviousOnLine(NodeId),
        PopupFor(NodeId),
        Label(String),
        Description(String),
        Value(String),
        AccessKey(String),
        AuthorId(String),
        ClassName(String),
        FontFamily(String),
        HtmlTag(String),
        InnerHtml(String),
        KeyboardShortcut(String),
        Language(String),
        Placeholder(String),
        RoleDescription(String),
        StateDescription(String),
        Tooltip(String),
        Url(String),
        RowIndexText(String),
        ColumnIndexText(String),
        BrailleLabel(String),
        BrailleRoleDescription(String),
        ScrollX(f64),
        ScrollXMin(f64),
        ScrollXMax(f64),
        ScrollY(f64),
        ScrollYMin(f64),
        ScrollYMax(f64),
        NumericValue(f64),
        MinNumericValue(f64),
        MaxNumericValue(f64),
        NumericValueStep(f64),
        NumericValueJump(f64),
        FontSize(f32),
        FontWeight(f32),
        RowCount(u64),
        ColumnCount(u64),
        RowIndex(u64),
        ColumnIndex(u64),
        RowSpan(u64),
        ColumnSpan(u64),
        Level(u64),
        SizeOfSet(u64),
        PositionInSet(u64),
        ColorValue(Color),
        BackgroundColor(Color),
        ForegroundColor(Color),
        Overline(TextDecoration),
        Strikethrough(TextDecoration),
        Underline(TextDecoration),
        CharacterLengths(Vec<u8>),
        WordStarts(Vec<u8>),
        CharacterPositions(Vec<f32>),
        CharacterWidths(Vec<f32>),
        Expanded(bool),
        Selected(bool),
        Invalid(Invalid),
        Toggled(Toggled),
        Live(Live),
        TextDirection(TextDirection),
        Orientation(Orientation),
        SortDirection(SortDirection),
        AriaCurrent(AriaCurrent),
        AutoComplete(AutoComplete),
        HasPopup(HasPopup),
        ListStyle(ListStyle),
        TextAlign(TextAlign),
        VerticalOffset(VerticalOffset),
        Transform(Vec<f64>),
        Bounds(NodeRect),
        TextSelection(TextSelection),
        TreeId(TreeId),
        CustomActions(Vec<CustomAction>),
    }

    #[derive(Clone, Debug, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct Node {
        pub id: NodeId,
        pub role: Role,
        pub actions: Vec<NodeAction>,
        pub flags: Vec<NodeFlag>,
        pub properties: Vec<NodeProperty>,
    }

    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct Tree {
        pub root: NodeId,
        pub toolkit_name: Option<String>,
        pub toolkit_version: Option<String>,
    }

    /// A change of the tree a screen describes, as AccessKit's tree update.
    #[derive(Clone, Debug, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct TreeUpdate {
        pub nodes: Vec<Node>,
        pub tree: Option<Tree>,
        pub tree_id: TreeId,
        pub focus: NodeId,
    }

    /// What changed of what a screen describes to assistive technology.
    #[derive(Clone, Debug, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct Description {
        pub tree: TreeUpdate,
        /// Nodes of `tree` sent without what the host already holds of them from earlier
        /// descriptions: a node that changed sends its long list of children only when the
        /// list did, and a long value (a text's) as its edit (`Graft::update`).
        pub kept: Vec<KeptNode>,
    }

    /// What a node sent in a description leaves out, which the host holds.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct KeptNode {
        pub node: NodeId,
        /// Its children are the ones the host holds.
        pub children: bool,
        /// Its value is the one the host holds with these edits made, in order; none when the
        /// node carries its value, if it has one.
        pub value: Option<Vec<ValueSplice>>,
    }

    /// An edit of a node's value: `removed` bytes at byte `at` replaced by `inserted`.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct ValueSplice {
        pub at: u64,
        pub removed: u64,
        pub inserted: String,
    }
}

/// What the shell around an editor and the editor share: its menus, the
/// actions of its bar and the children it places.
pub mod shell_types {
    pub use super::blocks::ChannelEvent;
    pub use super::blocks::MemberEvent;
    pub use super::types::BlockParent;
    pub use super::types::BlockPick;
    pub use super::types::EditorId;
    pub use super::types::EditorState;
    pub use super::types::ExportRequest;
    pub use super::types::Picture;
    pub use super::types::SearchLocation;
    pub use super::types::ViewState;
    pub use be_lib_ui_types::types::ClipBody;
    pub use be_lib_ui_types::types::ClipItem;
    pub use be_lib_ui_types::types::FileFilter;
    pub use be_sdk_descriptors::BlockTypeDescriptor;
    pub use be_sdk_descriptors::EditorCapabilities;
    pub use be_sdk_descriptors::Edits;
    pub use be_sdk_descriptors::InteractionMode;
    pub use be_sdk_descriptors::TemplateCategory;
    pub use be_wasm_ops::ids::BlockId;
    pub use be_wasm_ops::ids::BlockTypeId;
    pub use be_wasm_ops::ids::ImageId;
    use be_wasm_schema::Schema;

    /// How a drop places what is dragged. The host picks it from what is
    /// dragged and the modifiers held: a block moves by default, Ctrl (or
    /// Option) copies it and Ctrl+Shift adds a reference; files from
    /// outside are always copied in.
    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen, closed)]
    pub enum DropAction {
        Move,
        Copy,
        Reference,
    }

    /// Something dragged over the editor, where, and whether it was dropped
    /// there.
    #[derive(Clone, Debug, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct DragOver {
        pub view: crate::ViewId,
        pub pos: be_lib_geometry::Pos2,
        /// What is dragged, as a clip like a paste's, richest first: what the
        /// editor it comes from gave (`drag-start.items`), or `be3/files` for
        /// files from outside the host, which are named only with the drop. Said
        /// as it comes over the view and when it changes; none while it is what
        /// was said last.
        pub items: Option<Vec<ClipItem>>,
        /// What the drop does, as the keys held pick. The editor that takes it
        /// does all of it: it asks the host to move a block out of where it is,
        /// or writes an editor's own items in its block and then removes them
        /// from theirs, and the editor they come from removes nothing. So a
        /// move lands whole even when that editor is gone, and one cut short
        /// leaves a copy, never nothing.
        pub action: DropAction,
        pub dropped: bool,
        /// Whether the editor started the drag itself, which needs no clip to
        /// know what it is: `items` is none. It answers the drop all the same.
        pub own: bool,
    }

    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen, closed)]
    pub enum Stopped {
        Closed,
        Failed(String),
    }

    /// What an editor asks its camera to show: the world's point `world` at `at` in the
    /// editor's points, at `scale`, or as near it as the camera zooms, or at the scale it has.
    #[derive(Clone, Copy, Debug, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct ViewTarget {
        pub world: be_lib_geometry::Pos2,
        pub at: be_lib_geometry::Pos2,
        pub scale: Option<f32>,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Schema)]
    #[schema(unfrozen, closed)]
    pub enum ViewChange {
        Pan(be_lib_geometry::Vec2),
        Zoom(f32),
        Show(ViewTarget),
        PanDrag,
    }

    /// What an artifact's settings say it is made from, or why they cannot be read.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen, closed)]
    pub enum ArtifactDescription {
        Described(String),
        Unreadable(String),
    }

    /// How far a creation placed as a child got: waiting for its placer's
    /// `commit-child`, or making its block.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen, closed)]
    pub enum CreationProgress {
        Uncommitted,
        Working,
        Created(BlockId),
        Failed(String),
    }

    /// A picture of a child the host painted, offered to the app as a texture.
    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen)]
    pub struct PreviewImage {
        pub image: ImageId,
        pub width: u32,
        pub height: u32,
    }

    #[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen, closed)]
    pub enum ChildPreview {
        #[default]
        Hosted,
        Waiting,
        Label,
        Image(PreviewImage),
    }

    /// How an editor shown as a dialog asks to be closed.
    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen, closed)]
    pub enum DialogAnswer {
        /// Without doing anything: Cancel, the close button, or a dismissal.
        Dismissed,
        /// Doing what it shows.
        Accepted,
    }

    /// How a child an editor placed is: what its editor says of itself, and
    /// beside it what only the host knows.
    #[derive(Clone, Debug, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct ChildStatus {
        pub instance: crate::EditorInstanceId,
        pub view: crate::ViewId,
        pub child: crate::ChildId,
        /// What its editor says of itself. For a program window, the host says
        /// it for its program: the size it wants, and whether it asks to be
        /// shown full screen (`presents`), which its placer shows its tab in.
        pub state: EditorState,
        /// Whether it is a picker showing a card the size it wants
        /// (`view-size.card`), which its placer frames.
        pub card: bool,
        /// For a child that takes its placer's frame, the state of the view
        /// whose chrome is drawn there, whose menu the placer may show: the
        /// child's own, or that of the innermost child taking the frame in turn.
        pub frame: ViewState,
        /// Whether it is shown. While it is not, `error` says why; without one its editor is
        /// still opening.
        pub available: bool,
        pub active: bool,
        /// The serial of the `child-mode.active` it is placed in, once the host
        /// took that back.
        pub taken_back: Option<std::num::NonZeroU64>,
        pub interaction: InteractionMode,
        pub error: Option<String>,
        /// Whether its app stopped too often on what it shows for the host to
        /// open it again, until its placer asks to (`reopen-child`): `error`
        /// says why.
        pub reopens: bool,
        pub creation: Option<CreationProgress>,
        pub preview: ChildPreview,
        /// How a child shown as a dialog asked to be closed (`close-dialog`),
        /// once it has.
        pub answer: Option<DialogAnswer>,
        /// What a picker child answered (`picked`), once it has.
        pub picked: Option<BlockPick>,
        /// The child's own name for its tab, chip and header. For a program
        /// window, the host's name for it.
        pub title: Option<String>,
        /// The child's icon. For a program window, the program's icon.
        pub icon: Option<Picture>,
        /// Which children are one app's: the placer cycles a group's
        /// children together. For a program window, its program id.
        pub group: Option<String>,
        /// Counts up each time the child asks to be brought forward (a
        /// program activating its window, a press on it). The placer shows
        /// the child's tab.
        pub raised: u64,
        /// Counts up each time the child asks for attention (a program's
        /// bell). The placer flashes its tab and chip.
        pub rung: u64,
        /// For a program window, whether its program stopped answering. The
        /// placer says so with the tab's title, before `notice`.
        pub unresponsive: bool,
        /// What the host wants said about the child right now; the placer
        /// shows it with the tab's title.
        pub notice: Option<String>,
    }

    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct TemplateDescriptor {
        pub editor: EditorId,
        pub template: String,
        pub block_type: BlockTypeId,
        pub name: String,
        pub icon_codepoint: String,
        pub category: TemplateCategory,
        /// Its place among the common kinds, which are offered at once, the least
        /// first.
        pub common: Option<u8>,
        /// The files a block of it is made of: a picker asks for one of them
        /// (`import-blocks`) rather than have the editor make the block.
        pub file: Option<FileFilter>,
    }

    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct EditorDescriptor {
        pub editor: EditorId,
        pub edits: Edits,
        pub name: String,
        pub icon_codepoint: String,
        /// The file extensions, without the dot, a program editor opens: a
        /// block whose file name ends in one opens in it. Empty for an app.
        pub extensions: Vec<String>,
        /// What the editor exports its block as, in its manifest's order.
        pub exporters: Vec<ExporterDescriptor>,
    }

    /// An exporter an editor's manifest declares: the name its code registers
    /// it under, and what menus call it.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct ExporterDescriptor {
        pub name: String,
        pub label: String,
    }

    /// The block types, templates and editors the host has.
    #[derive(Clone, Debug, Default, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct Catalog {
        pub types: Vec<BlockTypeDescriptor>,
        pub templates: Vec<TemplateDescriptor>,
        pub editors: Vec<EditorDescriptor>,
    }

    /// The user ran a command of what the editor placed, from a menu it shows
    /// for it: the host runs it (`app-input.run-action`) in the view whose menu that
    /// is, with `anchor`.
    #[derive(Clone, Debug, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct ActionRun {
        pub of: ActionOf,
        pub id: String,
        pub anchor: Option<be_lib_geometry::Rect>,
    }

    /// Whose command runs.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen, closed)]
    pub enum ActionOf {
        /// A child's, of the view whose state the placer reads as its
        /// `child-status.frame`.
        Child(crate::ChildId),
        /// A tab's of a docked child's dock (`dock-tab.view`).
        DockTab(DockedTab),
    }

    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct DockedTab {
        pub child: crate::ChildId,
        /// In the child's paths.
        pub tab: crate::DockTabPath,
    }

    /// Which pointer a drag begins with.
    #[derive(Clone, Copy, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen, closed)]
    pub enum DragPointer {
        Mouse,
        Pen,
        Touch(crate::TouchId),
    }

    /// The editor starts dragging something out of itself: from here its host
    /// carries it, over any editor, until `pointer` lifts. The press ends
    /// cancelled in the editor, which hears the drag over its own views
    /// (`drag-over.own`) and how it ended (`surface-event.drag-ended`).
    #[derive(Clone, Debug, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct DragStart {
        /// The view `pointer` pressed.
        pub view: crate::ViewId,
        pub pointer: DragPointer,
        /// What another editor hears is dragged, as a clip, richest first.
        pub items: Vec<ClipItem>,
        /// What the host names it as while it carries it.
        pub label: String,
        /// Where it is in the view, which it goes back to when nothing takes it.
        pub rect: be_lib_geometry::Rect,
        /// The number of what it opens as, where it is dropped among the tabs the root
        /// shows: a random one, which the editor's `open-request.lifted` gives the shell too.
        pub opens: Option<u64>,
    }

    /// The editor stopped drawing a view, closed or failed.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct ViewEnd {
        pub view: crate::ViewId,
        pub stopped: Stopped,
    }

    /// The block of a creation the editor placed as a child is to be made.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct ChildCreation {
        pub child: crate::ChildId,
        pub parent: BlockParent,
        pub name: Option<String>,
    }

    /// What the copy an editor numbered `copy` (`shell-message.copying`) holds,
    /// richest first.
    #[derive(Clone, Debug, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct CopiedItems {
        pub copy: u64,
        pub items: Vec<ClipItem>,
    }

    /// What an editor tells the shell around it. One `tell` carries a pass's
    /// messages in the order the editor made them in.
    #[derive(Clone, Debug, PartialEq, Schema)]
    #[schema(unfrozen, closed)]
    pub enum ShellMessage {
        /// The editor asks to show the details of what it shows, as the
        /// details action of the bar the host draws above its frame.
        Details,
        RunAction(ActionRun),
        /// The editor copies something, which `copy` carries once each
        /// representation is rendered: it takes the place of every copy started
        /// before it, whoever's. The editor numbers each.
        Copying(u64),
        /// What a copy the editor started holds: nothing comes of it once
        /// another was started since.
        Copy(CopiedItems),
        /// The editor asks for the clipboard; it arrives as input.
        Paste,
        /// The editor began to drag something out of itself, held by a pointer
        /// pressing one of its views, or takes it back: what it dragged is gone.
        /// The host answers each it began with `surface-event.drag-ended`.
        Drag(Option<DragStart>),
        /// Where the editor put what was just dropped on it (`drag-over.dropped`),
        /// in the view it was dropped on; none when it did not take it. Every
        /// drop is answered, in the frame it is heard in: until then what was
        /// dropped stays shown where it was let go, or until the next press.
        Dropped(Option<be_lib_geometry::Rect>),
        /// The editor asks to leave the frame it is shown in.
        LeaveFrame,
        ViewStopped(ViewEnd),
        /// The editor asks the host to move its view.
        ChangeView(ViewChange),
        /// The editor, shown as a dialog, asks to be closed.
        CloseDialog(DialogAnswer),
        /// The editor, shown as an artifact's settings, asks to be closed
        /// accepted, with the settings to store on the artifact.
        ApplySettings(Vec<u8>),
        /// The user asked to dismiss a child the editor shows as a dialog: pressed
        /// Escape or back, or outside it. The host passes it to the child, whose
        /// answer arrives as its `child-status.answer`, and answers at once for a child
        /// that does not handle dismissal.
        DismissChild(crate::ChildId),
        /// The person asked to close a child the editor placed, as closing its
        /// tab. For a program window the host asks its program to close it (or
        /// force-closes one that does not respond); the window leaves the list
        /// when it closes. For any other child it does nothing yet.
        CloseChild(crate::ChildId),
        /// The person asked to try a child again that its app stopped on too
        /// often for the host to open it by itself (`child-status.reopens`).
        ReopenChild(crate::ChildId),
        /// The person asked to try again what the host could not list
        /// (`block-value.blocks`).
        TryAgain,
        CommitChild(ChildCreation),
        /// The editor, opened as a picker, answers its pick: the block chosen, or
        /// none when the user cancelled.
        Picked(BlockPick),
        /// Opens the host's command palette (`open-block.host-palette`) on the
        /// instance's actions and those of the instances around it.
        OpenPalette,
        /// A finger landed where one draws in the editor and did nothing, as the person has
        /// touch off on canvases (`preferences.canvas-touch`). The host may say so.
        TouchIgnored,
        /// Something the host says to the person for the editor, over whatever it shows.
        Notify(EditorNotice),
    }

    /// Something said to the person for an editor. One that says the same as another of that
    /// editor's still showing takes its place.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct EditorNotice {
        pub message: String,
        /// Something went wrong: it reads as an alert and stays until it is dismissed.
        pub failure: bool,
        /// What it tells of, when that is said only once however many editors come to tell of it:
        /// one that names what was told of before is not shown.
        pub once: Option<String>,
        pub offer: Option<NoticeOffer>,
    }

    /// What a notice offers to do: a button that says `label`. Chosen, the notice goes and the
    /// editor hears `surface-event.notice-taken` with `id`, its own number for it.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct NoticeOffer {
        pub id: u64,
        pub label: String,
    }

    /// What the instance that draws the window does for a block it shows:
    /// shows its sharing dialog, shows its Export dialog (placing a
    /// `child-content.export`), or closes it (the editor showing the block
    /// asked to close itself).
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen, closed)]
    pub enum ShellDialog {
        Share,
        Export(ExportRequest),
        Close,
    }

    /// A dialog the instance that draws the window draws.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct DialogRequest {
        pub block: BlockId,
        pub dialog: ShellDialog,
    }

    /// How the drag of what an editor dragged out of itself ended.
    #[derive(Clone, Copy, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen, closed)]
    pub enum DragEnd {
        /// Nothing took it.
        PutDown,
        /// An editor took it, or the root's dock moved the tab it is.
        Taken,
        /// The root's dock takes it as a tab, which it has the session open: that has no
        /// need to hear that the drag ended.
        Opened,
    }

    /// Something that happened to an editor where the host shows it
    /// (`app-input.surface`).
    #[derive(Clone, Debug, PartialEq, Schema)]
    #[schema(unfrozen, closed)]
    pub enum SurfaceEvent {
        /// The user asked for the details of a child the editor placed, from
        /// the child's bar.
        ChildDetails(crate::ChildId),
        /// The user focused a child the editor placed.
        ChildFocused(crate::ChildId),
        /// Something is dragged over the editor, or dropped on it; none when what
        /// was dragged over it left without being dropped.
        Drag(Option<DragOver>),
        /// What the editor dragged out of itself (`shell-message.drag`) is carried
        /// no more.
        DragEnded(DragEnd),
        /// The user asked to dismiss the dialog the editor is shown as: pressed
        /// Escape or back, or outside it. Sent only once the editor said it
        /// handles dismissal; it answers with `close-dialog`.
        Dismiss,
        /// The user ended the full screen the editor asked for: pressed Escape
        /// or back. The editor asks for it no longer (`editor-state.presents`).
        StopPresenting,
        /// The person took what a notice of the editor's offers (`notice-offer.id`).
        NoticeTaken(u64),
        /// What the root's docks have for the editor, in order: of the docks it declares, and of
        /// the docks of the children it placed. What it says back travels in its frames, as
        /// `dock-message`s.
        Docks(Vec<crate::DockUpdate>),
    }

    /// Something that happened to what an editor edits.
    #[derive(Clone, Debug, PartialEq, Schema)]
    #[schema(unfrozen, closed)]
    pub enum EditorEvent {
        /// Shows one of the dialogs the instance that draws the window draws.
        ShowDialog(DialogRequest),
        /// The block the editor shows was opened at a place in it: the editor
        /// selects it and brings it into view, where it supports a location.
        Reveal(SearchLocation),
        /// To a host component only: a member of its block's host channel came,
        /// spoke or went (projects/be3/guides/blocks/hosted.md, "Hosting").
        Member(MemberEvent),
        /// To an editor opened as a Join member only: its block's host channel
        /// opened, closed, or carried what the host said.
        Channel(ChannelEvent),
        /// Makes the block the editor was opened to make: it answers
        /// with `creation-committed`.
        CommitCreation,
        /// Generates the artifact these settings describe again: the editor
        /// answers with `artifact-regenerated`.
        RegenerateArtifact(Vec<u8>),
    }
}

/// What an editor tells the shell around it.
#[be_wasm_ops::interface(package = "be3:app")]
pub mod shell {
    pub use super::shell_types::Catalog;
    pub use super::shell_types::ChildStatus;
    pub use super::shell_types::EditorEvent;
    pub use super::shell_types::ShellMessage;
    pub use super::types::EditorContext;
    pub use super::types::Failure;
    pub use super::types::Opening;
    pub use be_wasm_ops::ids::BlockId;

    pub trait Shell {
        /// The statuses of the children an editor placed: every status that changed since the
        /// last, the latest of each child.
        fn child_statuses() -> Watch<Vec<ChildStatus>>;
        /// What the host says of an editor (`editor-context`) each time it differs from what the
        /// editor last heard, the context it opened with first.
        fn editor_context() -> Watch<EditorContext>;
        /// What happens around an editor: everything that happened since it last
        /// took some in, in order, but for what a later event
        /// replaces while it waits (`editor-event.queue`). An editor asked to do
        /// something (`commit-creation`, `regenerate-artifact`) answers with a call
        /// once it did, and may read on meanwhile: only closing, or dropping this,
        /// refuses it. Settings to regenerate an artifact with take the place of
        /// any before them, which are answered no more.
        fn editor_events() -> Watch<Vec<EditorEvent>>;
        /// The host's catalog of block types, templates and editors, watched like
        /// preferences.
        fn block_types() -> Watch<Catalog>;
        /// What the editor opens as, asked first under each `held` made of its grant. The
        /// block stack ends a `held` to open the editor anew, as when its access came to be to
        /// join its block or stopped being so: another `held`, asked this, says as what. It
        /// fails `denied` once the editor is closed.
        async fn opening() -> Opening;
        /// What an editor tells the shell: one pass's messages, in the order the guest sends
        /// them. Its parent is the `editor` that tells it.
        fn tell(messages: Vec<ShellMessage>);
        /// The block an editor asked to make it (`editor-event.commit-creation`)
        /// made, or why it made none.
        async fn creation_committed(created: Result<BlockId, Failure>);
        /// How an editor asked to generate its artifact again
        /// (`editor-event.regenerate-artifact`) with `settings` did, once it is
        /// done.
        async fn artifact_regenerated(settings: Vec<u8>, outcome: Result<(), Failure>);
    }
}

/// The blocks an editor reads and changes through its host: the block graph,
/// a block's content, history and version control, and asks to open blocks.
#[be_wasm_ops::interface(package = "be3:app")]
pub mod blocks {
    use std::collections::BTreeMap;

    pub use super::types::BlockParent;
    pub use super::types::EditorId;
    pub use super::types::ExportRequest;
    pub use super::types::Failure;
    pub use super::types::HostPanel;
    pub use super::types::SearchLocation;
    pub use be_wasm_ops::access::AccessLevel;
    pub use be_wasm_ops::ids::AccountId;
    pub use be_wasm_ops::ids::BlockId;
    pub use be_wasm_ops::ids::BlockTypeId;
    pub use be_wasm_ops::ids::CommitId;
    pub use be_wasm_ops::ids::ContentTypeId;
    pub use be_wasm_password::HoldsSecrets;
    use be_wasm_schema::Schema;
    use uuid::Uuid;

    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen, closed)]
    pub enum BlockQuery {
        Roots,
        Detached,
        Shared,
        /// What is in the account's own Unfiled, whose id the editor never
        /// learns: each such block reads back with the parent `unfiled`.
        Unfiled,
        Children(BlockId),
        References(BlockId),
        Backrefs(BlockId),
        Parents(BlockId),
        Block(BlockId),
        /// The nearest kind of each type, above the block, that is open to
        /// anyone who views a block inside its owner.
        OpenSettings(BlockId),
        /// The blocks whose owners offered them to this account, not yet
        /// accepted or withdrawn: answered again whenever an offer is made,
        /// withdrawn, accepted or ends with the account's access.
        OwnerOffers,
    }

    /// Metadata by the uuid of its kind, each value its encoded bytes.
    pub type MetadataEntries = BTreeMap<Uuid, Vec<u8>>;

    #[derive(Clone, Debug, Default, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct BlockMetadata {
        pub defined: MetadataEntries,
        pub derived: MetadataEntries,
    }

    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct BlockInfo {
        pub block_id: BlockId,
        pub block_type: BlockTypeId,
        pub author: Option<AccountId>,
        pub parent: Option<BlockParent>,
        pub references: Vec<BlockId>,
        pub access: AccessLevel,
        /// Edits of the block are refused for now though `access` would allow them, as ones made
        /// here were discarded. It may still be shared.
        pub edits_refused: bool,
        pub metadata: BlockMetadata,
        pub locked: bool,
        pub deleted: bool,
        /// The block has a grant of its own to an account.
        pub sets_access: bool,
        /// The host is offline and holds no version of the block's content whole, so the block
        /// can be neither opened nor changed until it reconnects.
        pub out_of_reach: bool,
        /// What of the block's content does not read, unless that may pass: all of it a newer
        /// version's, which an update reads, or not all of it had yet. Its editors say those.
        pub unreadable: Option<Unreadable>,
        /// How many things in the block's content this account has not read, for a type
        /// that counts them (a chat's new messages); zero otherwise.
        pub unread: u32,
    }

    /// How much of a block's content does not read.
    #[derive(Clone, Copy, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen, closed)]
    pub enum Unreadable {
        /// All of it is damaged, so its editors show nothing until its head moves.
        Damaged,
        /// Part of what its head names is nowhere to be found any more, so its editors show nothing
        /// until its head moves.
        Gone,
        /// A newer version made some of it: that is kept, and what it is part of takes no change.
        PartNewer,
        /// As `PartNewer`, for what is damaged.
        PartDamaged,
    }

    /// What a block takes on the server. Apart from its `block-info`, as an edit in a block
    /// changes its size and the tree size of every block above it, which a listing of them need
    /// not hear.
    #[derive(Clone, Copy, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct BlockSize {
        pub block_id: BlockId,
        /// Bytes the server keeps for this block alone, history included.
        pub own: u64,
        /// `own` plus each child's `tree`, as the server counts them.
        pub tree: u64,
    }

    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen, closed)]
    pub enum ArtifactAction {
        Regenerate,
        Unlink,
    }

    #[derive(Clone, Debug, Default, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct ArtifactState {
        pub block_id: BlockId,
        pub source_type: Uuid,
        pub source: BlockId,
        pub summary: Option<String>,
        pub error: Option<String>,
        pub regenerating: bool,
    }

    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct StoredHead {
        pub commit: CommitId,
        pub content_type: ContentTypeId,
        pub bytes: Vec<u8>,
        pub secrets: HoldsSecrets,
    }

    /// What an editor asks the host to do with a block: undo or redo it, show
    /// its version history (at a commit when named), act on its artifact,
    /// unlink, delete, move, reorder, place or restore it, act on the
    /// checkout or repository it shows (its own block only), share it, leave
    /// it, close its editor, set its parent or define its metadata.
    ///
    /// `move` takes the block out of one container's content and into
    /// another's, through their editors, and sets its parent unless it moves
    /// a link; `set-parent` only sets the parent in the graph, for a block the
    /// editor already holds in content of its own. An editor renames a block
    /// or shows the host's menu by placing a `child-content.rename` or
    /// `host(menu)` child in a view it anchored.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen, closed)]
    pub enum BlockCommand {
        Undo,
        Redo,
        History(Option<CommitId>),
        Artifact {
            action: ArtifactAction,
        },
        Unlink {
            container: BlockId,
        },
        /// A delete, move, reorder, placement or restore goes by `change`, an id the editor makes
        /// for it, which `step-changes` takes it back by.
        Delete {
            change: Uuid,
            block_type: BlockTypeId,
            source: BlockParent,
        },
        Move {
            change: Uuid,
            block_type: BlockTypeId,
            source: BlockParent,
            destination: BlockId,
            is_reference: bool,
        },
        /// Puts the block after `after` among the children of `parent`, or first: it is after
        /// `from` now, or first, where taking it back puts it.
        Reorder {
            change: Uuid,
            parent: BlockId,
            from: Option<BlockId>,
            after: Option<BlockId>,
        },
        /// Puts the block in `parent`, a block or the root: out of the block it is in, if it is
        /// in one, or as a link beside it (`linked`). One already there stays, and taking that
        /// back deletes it, as for one the editor made there.
        Place {
            change: Uuid,
            block_type: BlockTypeId,
            parent: BlockParent,
            linked: bool,
        },
        Restore {
            change: Uuid,
        },
        Version(VersionCommand),
        Share,
        /// Shows the block's Export dialog, from the instance that draws the
        /// window (`shell-dialog.export`).
        Export(ExportRequest),
        Leave,
        CloseEditor,
        SetParent(BlockParent),
        /// Defines the block's metadata under `key`. By `change`, if it is named, `step-changes`
        /// takes it back, only while the metadata is as this left it.
        Define {
            change: Option<Uuid>,
            key: Uuid,
            value: Option<Vec<u8>>,
        },
        /// Sends a member of the block's host channel `payload`, sealed on its
        /// channel (projects/be3/guides/blocks/hosted.md, "Hosting"). Only a host component
        /// of the block, while this device hosts it, and only to a member it
        /// heard join (`member-event.joined`).
        TellMember(MemberSaid),
        /// Sends the block's host `payload`, sealed on this device's channel to
        /// it (projects/be3/guides/blocks/hosted.md, "Hosting"). Only an editor opened as a
        /// Join member (`opening-kind.join`), and only while the channel is
        /// open (`channel-event.open`): what is told while it is not is lost.
        /// An empty payload is refused: the platform's own asks the host for the
        /// block's state (`member-event.joined`).
        TellHost(Vec<u8>),
        /// Keeps this device hosting the block after its last editor here
        /// closes (`true`), or no longer (projects/be3/guides/blocks/hosted.md, "Hosting"):
        /// the shell lists it among what this device hosts, with Stop. Kept in
        /// memory only, so quitting the host stops it.
        KeepHosting(bool),
    }

    /// Whether this device hosts an editor's block: runs its host component
    /// (projects/be3/guides/blocks/hosted.md, "Hosting"), and whether it keeps hosting it
    /// once its editors here close (`block-command.keep-hosting`).
    #[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen, closed)]
    pub enum HostingHere {
        #[default]
        No,
        Yes,
        Kept,
    }

    /// The host channel of the block an editor opened as a Join member
    /// (`opening-kind.join`; projects/be3/guides/blocks/hosted.md, "Hosting"): what the host
    /// says on it, and whether it is open.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen, closed)]
    pub enum ChannelEvent {
        /// A host answered: the channel is open to the account that hosts.
        /// Told again, after `closed`, when another account's device takes the
        /// lease or the channel is made again. The host then sends the block's
        /// state, which replaces what the editor had; what it says meanwhile
        /// may come before it.
        Open(AccountId),
        /// No host is online, or the channel broke and is being made again:
        /// what was told on it and not answered may be lost.
        Closed,
        /// The block's state among it, whenever another editor of the block on
        /// this device had the host send it.
        Said(Vec<u8>),
    }

    /// A member of the host channel of the block a host component runs on came,
    /// spoke or went (projects/be3/guides/blocks/hosted.md, "Hosting"). The host admits a
    /// member once the signed logs give its account Join or above and it proves
    /// its key; one whose access ends, or that leaves, goes.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen, closed)]
    pub enum MemberEvent {
        /// Send this member the block's state. Told as the member is admitted,
        /// and again whenever it asks, as another editor of it comes, with no
        /// `left` between: a host must not count members by it.
        Joined(JoinedMember),
        Said(MemberSaid),
        Left(u64),
    }

    /// A member admitted to the channel: the number the host calls it by while
    /// it stays, its account, and the level the signed logs give it, as the host
    /// checked them.
    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen)]
    pub struct JoinedMember {
        pub member: u64,
        pub account: AccountId,
        pub level: AccessLevel,
    }

    /// What a member said, or what is said to it.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct MemberSaid {
        pub member: u64,
        pub payload: Vec<u8>,
    }

    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen, closed)]
    pub enum ConflictSide {
        Base,
        Ours,
        Theirs,
        Merged,
    }

    /// What a version control editor asks of the checkout or repository it
    /// shows.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen, closed)]
    pub enum VersionCommand {
        Adopt {
            block_id: BlockId,
        },
        Finish {
            description: String,
        },
        Update,
        Switch {
            branch: String,
        },
        CreateBranch {
            name: String,
        },
        /// Lets go of what was changed on a branch that is gone.
        Discard {
            branch: String,
        },
        Merge {
            branch: String,
        },
        NewCheckout {
            branch: String,
        },
        Resolve {
            block_id: BlockId,
            take: ConflictSide,
        },
        Undo {
            operation: Uuid,
        },
        Fork,
        PullUpstream,
        PushUpstream,
    }

    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct VersionOperation {
        pub id: Uuid,
        pub time: i64,
        pub author: AccountId,
        pub description: String,
        pub undone: bool,
    }

    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct VersionBranch {
        pub name: String,
        /// Its newest version; none for a branch that is gone, whose changes are kept.
        pub head: Option<CommitId>,
        /// How many blocks were changed on it in this checkout since that no version holds.
        pub unsaved: u32,
    }

    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen, closed)]
    pub enum VersionChangeKind {
        Added,
        Removed,
        Modified,
        Moved,
    }

    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct VersionChange {
        pub block_id: BlockId,
        pub block_type: BlockTypeId,
        pub name: Option<String>,
        pub kind: VersionChangeKind,
    }

    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct VersionCommit {
        pub id: CommitId,
        pub change: Uuid,
        pub parents: Vec<CommitId>,
        pub author: AccountId,
        pub time: i64,
        pub message: String,
        pub conflicted: bool,
    }

    #[derive(Clone, Debug, Default, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct VersionStatus {
        pub busy: bool,
        pub error: Option<String>,
        pub behind: bool,
        pub branches: Vec<VersionBranch>,
        pub changes: Vec<VersionChange>,
        pub working: Option<VersionCommit>,
        pub log: Vec<VersionCommit>,
        pub operations: Vec<VersionOperation>,
    }

    /// Edits of a block that were lost.
    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen)]
    pub struct LostEdits {
        /// The commit they were made on, if there was one: the same each time the block opens
        /// until it has another.
        pub since: Option<CommitId>,
    }

    #[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen)]
    pub struct BlockHistory {
        pub head: Option<CommitId>,
        pub can_undo: bool,
        pub can_redo: bool,
        /// Undo stopped at the session restart that committed this: steps made
        /// before it no longer apply, and version history holds what they did.
        pub restarted_at: Option<CommitId>,
        /// Edits in other formats of the block's type were lost when
        /// it opened, since this build cannot replay them.
        pub lost_edits: Option<LostEdits>,
        /// Goes up as the host came by more of the block's versions than it had listed: a name, or a
        /// version of its own. Listed again (`list-revisions`), they are told.
        pub versions_read: u64,
    }

    /// Where a page an editor opens goes.
    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen, closed)]
    pub enum PagePlace {
        /// Over the page it is opened from, in that one's tab: going back
        /// from it shows that one again. A page already there beneath is gone
        /// back to.
        Over,
        /// In a tab of its own.
        Tab,
    }

    /// What becomes of a block that an editor drags as a tab, by its number (`drag-start.opens`).
    #[derive(Clone, Copy, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen, closed)]
    pub enum Lifted {
        /// It was lifted, and may leave the editor: the shell says which tab it is, or would be
        /// (`dock-declaration.lifted`).
        As(u64),
        /// It is carried no more, and the shell says so no more.
        LetGo(u64),
    }

    /// A block to open or show, through which block and with which editor
    /// when the request names them, and where in it when it names that.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct OpenRequest {
        pub block_id: BlockId,
        pub block_type: BlockTypeId,
        pub via: Option<BlockId>,
        pub editor: Option<EditorId>,
        pub at: Option<SearchLocation>,
        /// Whether the person goes on in it: it takes the keyboard.
        pub keyboard: bool,
        /// Opens it as a page, one of several a tab can hold: the block in the
        /// editor named, which is then shown whether or not it edits the
        /// block's type. None opens the block's document.
        pub page: Option<PagePlace>,
        /// It is only dragged, and the shell opens nothing yet.
        pub lifted: Option<Lifted>,
        /// The child of the shell it is opened from, or beside: one that shows a link followed
        /// there, itself or in what it places, as the host tells the shell. Only a shell names one
        /// itself.
        pub from: Option<crate::ChildId>,
    }

    /// A block's version history, at a commit when named, asked for in `from`
    /// as a block is (`open-request.from`).
    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen)]
    pub struct HistoryRequest {
        pub block_id: BlockId,
        pub commit: Option<CommitId>,
        pub from: Option<crate::ChildId>,
    }

    /// What the host asks a shell editor to show.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen, closed)]
    pub enum ShowRequest {
        Block(OpenRequest),
        Panel(HostPanel),
        History(HistoryRequest),
    }

    /// A frame between an editor and a replica, as the block's type encodes it. The host, which
    /// knows the type, says whether its content may be a secret, and the editor of what it sends
    /// a replica as the host said of what it heard from it.
    #[derive(Clone, Debug, Default, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct ReplicaFrame {
        pub bytes: std::sync::Arc<Vec<u8>>,
        pub secrets: HoldsSecrets,
    }

    /// A frame of a type that holds no secrets.
    impl From<Vec<u8>> for ReplicaFrame {
        fn from(bytes: Vec<u8>) -> Self {
            Self {
                bytes: bytes.into(),
                secrets: HoldsSecrets(false),
            }
        }
    }

    /// The editor's link to the replica of a block's content: its own block's,
    /// or one it watches. Opening it holds the block; dropping it lets go.
    #[resource]
    pub trait Replica {
        #[constructor]
        fn new(block: BlockId, content_type: ContentTypeId);
        /// Every frame the replica sends the editor, in order, no further
        /// ahead than the editor's credit allows.
        #[standing]
        fn frames(&self) -> Stream<ReplicaFrame>;
        /// A frame for the replica, in order with the editor's others. The
        /// host answers once it has taken the frame in; an editor sends no
        /// more than a stream window (items and bytes) of frames ahead of
        /// those answers, and keeps the rest until they come.
        async fn send(&self, frame: ReplicaFrame);
    }

    /// An account that may view the editor's own block, or its author, and
    /// the name to show for it (`block-subject.members`). `verified` when the
    /// name is the one on the account's contact card, which this device
    /// verified, or the signed-in account's own; otherwise it is the name the
    /// account gave the server, which the server could have changed, and the
    /// editor marks it as unverified.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct BlockMember {
        pub account: AccountId,
        pub name: String,
        pub verified: bool,
    }

    /// What a `blocks.watch` follows: the blocks a query lists, the sizes of those, a block's undo
    /// history, the content stored at its head, an artifact block's state, or,
    /// of the editor's own block, its version control status (for a block that
    /// has one) or its members.
    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen, closed)]
    pub enum BlockSubject {
        Blocks(BlockQuery),
        Sizes(BlockQuery),
        History(BlockId),
        Head(BlockId),
        Artifact(BlockId),
        Version,
        Members,
    }

    /// The latest value of a `block-subject`, the variant of the same name.
    /// `head` is none for a block without content; `artifact` none while the
    /// host knows no state for it. `members` is answered again as who may view
    /// the block or the contacts' names change; it fails while the host cannot
    /// ask the server (offline, or a host with none).
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen, closed)]
    pub enum BlockValue {
        /// `blocks` failed, and are asked for again as the person wants it
        /// (`shell-message.try-again`): they are loading until the next answer.
        Waiting,
        Blocks(Result<Vec<BlockInfo>, Failure>),
        Sizes(Result<Vec<BlockSize>, Failure>),
        History(BlockHistory),
        Head(Result<Option<StoredHead>, Failure>),
        Artifact(Option<ArtifactState>),
        Version(VersionStatus),
        Members(Result<Vec<BlockMember>, Failure>),
    }

    /// A full-text search over names and content (projects/be3/guides/blocks/host.md, "Search"):
    /// words, `"quoted phrases"`, the last word a prefix. With no text it lists the blocks there
    /// are: of `types` the newest first, and of any those opened last before the others.
    #[derive(Clone, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen)]
    pub struct Search {
        pub text: String,
        /// The tree it is within; everything the account views in the open organization, for none.
        pub within: Option<BlockId>,
        /// The types whose blocks are found; any, for none.
        pub types: Vec<BlockTypeId>,
        /// Blocks it finds none of.
        pub except: Vec<BlockId>,
        /// Where a block lies that it does not find, which one deeper in that is found all the same.
        pub outside: Option<BlockParent>,
        /// The most blocks found by name.
        pub most: u32,
    }

    /// A document full-text search found (projects/be3/guides/blocks/host.md, "Search").
    #[derive(Clone, Debug, Default, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct SearchHit {
        pub block_id: BlockId,
        /// The document within the block; empty for a block that is one document.
        pub key: String,
        /// The stretch of its text around the first match, or its start when only the
        /// block's name matched.
        pub snippet: String,
        /// The matched words, as byte ranges of `snippet` in order: a phrase where its
        /// words occur in a row is one range, and a word of it alone is none.
        pub matches: Vec<(u32, u32)>,
    }

    /// A block found by its name or those of the blocks it lies in
    /// (projects/be3/guides/blocks/host.md, "The table of names").
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct NamedBlock {
        pub block_id: BlockId,
        pub block_type: BlockTypeId,
        /// Its own name, else its type's.
        pub name: String,
        pub parent: Option<BlockParent>,
        /// The names of the blocks it lies in, the outermost first.
        pub folders: Vec<String>,
    }

    #[derive(Clone, Debug, Default, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct SearchResults {
        /// The blocks whose names match, the best first, which are answered at once; none for a
        /// search within a block.
        pub names: Vec<NamedBlock>,
        /// Whether names that are not answered match too.
        pub more: bool,
        /// The types of all the blocks the account may view, whatever is searched for; none for a
        /// search within a block.
        pub kinds: Vec<BlockTypeId>,
        /// Whether more names may yet come: this device has still to learn of all the blocks the
        /// account may view, or some of them do not open yet.
        pub listing: bool,
        /// Whether `hits` were searched for: until they are, only `names` are answered.
        pub searched: bool,
        /// The best first.
        pub hits: Vec<SearchHit>,
        /// Every edit this device made is indexed.
        pub complete: bool,
    }

    pub trait Blocks {
        /// Follows a subject: its latest value each time it differs from the last told, so the
        /// first is the current one. So does `search`.
        fn watch(subject: BlockSubject) -> Watch<BlockValue>;
        /// It is told again whenever a name or an index it read changes.
        fn search(asked: Search) -> Watch<SearchResults>;
        /// What the host asks the editor to show, in order; a request already waiting
        /// moves to the end instead of waiting twice.
        fn show_requests() -> Watch<Vec<ShowRequest>>;
        /// Asks the host to open a block for the user.
        async fn open_block(request: OpenRequest);
        /// Asks the host to act on a block. The host refuses what the editor may
        /// not do.
        async fn act(block: BlockId, command: BlockCommand);
        /// Creates a block with the id the editor chose, so it can name the block
        /// before the host has seen it. With `owner-only`, only this account
        /// reads it, on any of its devices: a settings kind whose type says
        /// `KindVisibility::Owner`, whose key is never escrowed. Its first
        /// `content` is in its written form, as `write-content`'s is.
        async fn create_block(
            block: BlockId,
            block_type: BlockTypeId,
            parent: BlockParent,
            defined: MetadataEntries,
            content: Option<be_lib_parts::WrittenContent>,
            owner_only: bool,
        );
        /// Makes a block, named after it, of a file named `name` the host stored for
        /// the editor as `stored` (be-sdk-api's `StoredFile.stored`, a file dropped on
        /// it), as `create-block` does: the host's types say which takes it, by its
        /// name and first bytes, and the block reuses the part where its type keeps a
        /// file's bytes in the store.
        async fn create_block_of_file(
            block: BlockId,
            parent: BlockParent,
            name: String,
            stored: Vec<u8>,
        );
        /// Replaces the content of a block the editor may edit. A part `content`
        /// reuses by its ref (a file the host stored for a drop on the editor) is
        /// resealed for the block.
        async fn write_content(
            block: BlockId,
            content_type: ContentTypeId,
            content: be_lib_parts::WrittenContent,
        );
    }
}

/// What an app asks of its host.
#[be_wasm_ops::interface(package = "be3:app")]
pub mod host {
    pub use super::types::AppInput;
    pub use super::types::Fonts;
    pub use super::types::Hello;
    pub use super::types::HelloAccepted;
    pub use super::types::LayoutCommit;
    pub use super::types::ScreenLayout;
    pub use super::types::Surroundings;

    pub trait Host {
        /// Each time they differ from the last told, so the first are the current ones.
        fn surroundings() -> Watch<Surroundings>;
        /// Faces the app draws with, every change since the last merged: faces to add, or with
        /// `replace` the whole set.
        fn fonts() -> Watch<Fonts>;
        /// What the person did to the app since the last, its one stream of that, merged as
        /// `app-input` and `input-batch` say.
        fn input() -> Watch<Vec<AppInput>>;
        /// The app's first call. Nothing else reaches it before the answer.
        async fn connect(hello: Hello) -> HelloAccepted;
        /// Where each screen the host asked for is drawn, after the screens changed.
        fn layout(layout: ScreenLayout);
        /// What the frame `draw` asked for laid out, sent before the app paints
        /// it, so the host can place children and resize their apps while it
        /// paints. Every draw sends exactly one, before its answer.
        fn laid_out(commit: LayoutCommit);
        /// Something changed that the next frame shows; the host answers with `draw`.
        /// The host answers `input` with a `draw` of
        /// its own, so the app need not ask for one for it. One the host hears
        /// after it sent a `draw` and before that draw's `laid-out` is met by that
        /// frame: an app that needs another after it, such as one whose framework
        /// asks for a repaint as it lays out, sends it after `laid-out`. `for_another_app`
        /// is whether it shows what another app asked of this one, such as a block
        /// to open (`show-requests`), or a child's menu (`child-status.frame`): the host draws
        /// that before it shows the frame it has, so what one press does in both apps shows at once.
        fn frame_needed(for_another_app: bool);
        /// Characters no face the app has can draw; the host answers with fonts.
        fn missing_characters(characters: Vec<char>);
    }
}

/// What an app offers its host.
#[be_wasm_ops::interface(package = "be3:app", export)]
pub mod app {
    pub use super::types::PresentCommit;
    pub use super::types::ScreenRequest;

    /// An editor instance, whose content the block stack serves the app through the grant
    /// `grant` (`be3:sandbox`'s `held`): the app holds it, asks what to open (`shell.opening`)
    /// and makes every call about the editor's content under it. What it tells the shell
    /// (`shell.tell`) it tells under this. Dropping this closes the
    /// editor, which it answers once the editor sent the last of what it had to say.
    #[resource]
    pub trait Editor {
        #[constructor]
        fn new(grant: String);
    }

    pub trait App {
        /// The screens the host shows, replacing the ones it showed before.
        async fn screens(screens: Vec<ScreenRequest>);
        /// Numbers the screens and views sent since the last configure; the frame
        /// that shows them carries the serial back.
        async fn configure(serial: u64);
        /// Draws a frame of every screen: the app lays it out, sends the host
        /// its `laid-out` commit, paints it, and answers with what it presented.
        /// `wall-micros` is the host's wall clock at `now-micros`, in
        /// microseconds since the Unix epoch: the app's wall clock, so a host
        /// that pins its own (a test) pins every app's too. A draw that finds no
        /// screens left (the host took them away after asking) is answered all
        /// the same, with nothing `presented`; its `laid-out` commit, if it sends
        /// one, says only what its editors say of themselves. So is one asked of
        /// an app given no screen, whose editors still say that.
        async fn draw(now_micros: u64, wall_micros: u64) -> PresentCommit;
        /// Has the app take in what it was sent, as a `draw` would but painting nothing, and send
        /// now what its editors hold back to send later of where they stand: its host goes to the
        /// background, where it asks for no frame, or closes. It answers once it sent it all.
        async fn put_away();
        /// Stops the app; it answers once it saved what it holds.
        async fn shutdown();
    }
}

/// What an editor asks of its host and waits for: files and their dialogs, a
/// block's revisions, who it is shared with, and blocks to import. An editor
/// makes every call for itself, its `editor` the call's parent, so closing the
/// editor cancels whatever it still waits on: the host drops that work (an
/// import or export not yet made) and answers `canceled`.
#[be_wasm_ops::interface(package = "be3:app")]
pub mod host_services {
    pub use super::account::NotifyMode;
    pub use super::types::BlockParent;
    pub use super::types::Failure;
    pub use be_lib_ui_types::KeptStorage;
    pub use be_lib_ui_types::types::FileFilter;
    pub use be_lib_ui_types::types::FileSave;
    pub use be_lib_ui_types::types::SavedFile;
    pub use be_lib_ui_types::types::StoredPick;
    pub use be_wasm_ops::access::AccessLevel;
    pub use be_wasm_ops::ids::AccountId;
    pub use be_wasm_ops::ids::BlockId;
    pub use be_wasm_ops::ids::BlockTypeId;
    pub use be_wasm_ops::ids::CommitId;
    pub use be_wasm_password::SecretText;
    use be_wasm_schema::Schema;

    /// A saved revision of a block: its commit, when it was saved in
    /// milliseconds since the epoch, and whether it is the block's head.
    #[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen)]
    pub struct Revision {
        pub commit: CommitId,
        pub time: i64,
        pub current: bool,
        /// What it is called, if it was kept under a name. One the host is yet to read lists without
        /// (`block-history.versions-read`).
        pub name: Option<String>,
    }

    /// A block's revisions as listed for an editor (`list-revisions`): `whole`,
    /// every one of them, or else what changed since the listing it named:
    /// the revisions new or changed, and the commits no longer listed. An
    /// editor names `sequence` to be told what changes after it.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct RevisionsPage {
        pub sequence: u64,
        pub whole: bool,
        pub revisions: Vec<Revision>,
        pub removed: Vec<CommitId>,
    }

    /// Who has access to a block: what they were granted, if anything, and
    /// what they may do once their organization and the block's parents count.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct AccessGrant {
        pub account: AccountId,
        pub email: String,
        pub display_name: String,
        pub administrator: bool,
        pub author: bool,
        pub granted: Option<AccessLevel>,
        /// What reaches the block from above, without its own grant.
        pub inherited: AccessLevel,
        pub effective: AccessLevel,
        /// The block whose grant or authorship gave `effective`.
        pub source: Option<BlockId>,
        pub waiting: bool,
        /// Their grant came through a share link they opened.
        pub through_link: bool,
        /// A guest of the organization, there only through share links.
        pub guest: bool,
    }

    /// Who a share link admits.
    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen, closed)]
    pub enum LinkAdmits {
        /// Members of the block's organization.
        Members,
        /// Any account on the server, which joins the organization as a
        /// guest.
        Anyone,
        /// The first account to open it, as `anyone` admits it, and no
        /// other after.
        One,
    }

    /// A share link open on a block, as its managers see it.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct ShareLink {
        /// The link's id, which revoking it names.
        pub id: String,
        pub access: AccessLevel,
        pub admits: LinkAdmits,
        /// The link to send, when the signed-in account made it and keeps
        /// its code; empty otherwise.
        pub url: SecretText,
        pub maker: AccountId,
        pub maker_name: String,
        /// For a link that admits one, the display name of the person it
        /// admitted, once they opened it; none before.
        pub opened_by: Option<String>,
    }

    /// Who has access to a block, whether its organization is a company, and
    /// how many blocks inside it set access of their own.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct AccessListing {
        pub grants: Vec<AccessGrant>,
        pub company: bool,
        pub set_inside: u32,
        /// The levels the block's type offers, in the order to list them, when
        /// it is hosted (an app runs a host component on its type): each named
        /// for what it adds for the stored block. Its share links grant Join by
        /// default, and only its links offer Join. Empty for any other block,
        /// which offers the core levels by their own names.
        pub levels: Vec<OfferedLevel>,
        /// The account hosting the block now: the one whose device holds its
        /// live session's lease. Always filled; meaningful only on a hosted
        /// block (`levels` not empty). None when no one with edit access is in
        /// a session of it.
        pub host: Option<AccountId>,
        /// The account the block's owner offered it to, until it accepts
        /// (`accept-ownership`) or the owner withdraws the offer.
        pub offered: Option<AccountId>,
    }

    /// A level a hosted type offers in the share dialog, with its name and
    /// one line saying what it means.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct OfferedLevel {
        pub access: AccessLevel,
        pub name: String,
        pub line: String,
    }

    /// A block a file was imported into, named as the file is, or a copy of
    /// one, which has no `name` here.
    #[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen)]
    pub struct ImportedBlock {
        pub block_id: BlockId,
        pub block_type: BlockTypeId,
        pub name: Option<String>,
    }

    /// A read-only block showing `block` as it was at `commit`, which the
    /// editor shows while it holds this. Dropping it closes the preview.
    #[resource]
    pub trait RevisionPreview {
        #[constructor]
        fn new(block: BlockId, commit: CommitId);
        /// The preview's block once it opened, or why it did not.
        async fn opened(&self) -> Result<BlockId, Failure>;
    }

    /// How taking changes back, or making them again, went (`step-changes`).
    #[derive(Clone, Copy, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen, closed)]
    pub enum Stepped {
        Made,
        /// Not now, as offline: it may be asked again.
        Later,
        Never,
    }

    /// A block a paste of `be3/blocks` placed (`paste-blocks`).
    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen)]
    pub struct PastedBlock {
        pub block_id: BlockId,
        pub block_type: BlockTypeId,
        /// Whether the block itself was cut, from its parent, and so moves
        /// here: the host moved it, unless the editor said it `moves` it.
        /// Otherwise the editor adds a reference to it.
        pub moved: bool,
        /// The block it was cut from (`cut-blocks`), when this paste used up
        /// that cut: the parent it moves from, or one that still holds the
        /// reference and may be changed. An editor that keeps references moves
        /// one out of there rather than adding another.
        pub cut_from: Option<BlockId>,
    }

    /// An agent bound to one block (`create-block-agent`): its account, and
    /// the credentials `be` signs in as it with, the JSON object
    /// `BE3_AGENT_CREDENTIALS` holds, recovery phrase and token included.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct BlockAgent {
        pub agent: AccountId,
        pub credentials: SecretText,
    }

    /// Where a `be` of the host's own build comes from (`terminal-host-binary`).
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct TerminalHostDownload {
        /// The deployment's copy of `be`, under its `data/{build}/be-{triple}/be`.
        pub url: String,
        /// Its SHA-256, lower-case hex, to check once downloaded.
        pub sha256: String,
    }

    /// One file of a development build's `be`, built on this machine.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct TerminalHostFile {
        /// Its name beside `be`, a plain file name: `be` itself, or the
        /// apps' manifests and type modules it reads blocks through.
        pub name: String,
        pub bytes: Vec<u8>,
    }

    /// A deployed build's `be` is downloaded, and reads its apps from its
    /// release; a development build's is its files, built on this machine:
    /// `be` and the apps' manifests and type modules to put beside it.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen, closed)]
    pub enum TerminalHostSource {
        Download(TerminalHostDownload),
        Files(Vec<TerminalHostFile>),
    }

    /// The `be` of the host's own build for one architecture, and the
    /// `build-info.json` to put beside it, which names the build to the
    /// server.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct TerminalHostBe {
        pub source: TerminalHostSource,
        pub build_info: String,
    }

    pub trait HostServices {
        /// The block's saved revisions, newest first (by time, then the current
        /// one, then by commit): whole, or with `since` the sequence of the last
        /// page this editor took of the block, what changed since. A `since` the
        /// host no longer holds is answered whole.
        async fn list_revisions(
            block: BlockId,
            since: Option<u64>,
        ) -> Result<RevisionsPage, Failure>;
        /// Makes `commit`'s content the block's newest revision.
        async fn restore_revision(block: BlockId, commit: CommitId) -> Result<(), Failure>;
        /// Asks the user for a file to open, which the host stores as a part of the editor's
        /// block a chunk at a time, as a file dropped on it is: answered with it stored.
        /// Standing: it waits for a person to choose, which is no work of the host's.
        #[standing]
        async fn pick_file(filter: FileFilter) -> StoredPick;
        /// Asks the user where to save `file`.
        /// Standing: it waits for a person to choose, which is no work of the host's.
        #[standing]
        async fn save_file(file: SavedFile) -> FileSave;
        /// Saves a block and everything inside it as a block file the user places.
        /// Standing: it waits for a person to choose, which is no work of the host's.
        #[standing]
        async fn export_block(block: BlockId) -> FileSave;
        /// The block as the plain file its type writes it as.
        async fn read_plain_file(block: BlockId) -> Result<SavedFile, Failure>;
        /// `content`, a block of `block-type`'s content, as the plain file its
        /// type writes it as, named `name` (with the type's extension): what
        /// `read-plain-file` reads for a block that holds it, without one.
        async fn file_of_content(
            block_type: BlockTypeId,
            content: Vec<u8>,
            name: String,
        ) -> Result<SavedFile, Failure>;
        /// Asks the user for a file and imports it into `parent`, none when they
        /// cancel: with `kind` a block of that type made of the file, of those
        /// its template offers and the type claims, else the blocks a block file holds, or a
        /// block of the type that takes the file. Withdrawn before the block is
        /// made, it makes none.
        async fn import_blocks(
            parent: BlockParent,
            kind: Option<BlockTypeId>,
        ) -> Result<Option<ImportedBlock>, Failure>;
        /// The editor cut references to `blocks` that it holds in `holder`. The
        /// host records the cut, not the clip, and only when `holder` may be
        /// changed: the first paste of a block whose parent `holder` was moves it
        /// there, and the first paste of any other block answers `cut-from`
        /// (`paste-blocks`). With no `blocks` the host forgets every cut, whatever
        /// `holder` is: a copy does this, so a paste after it links.
        async fn cut_blocks(blocks: Vec<BlockId>, holder: BlockId);
        /// The editor pastes `be3/blocks` into `parent`. The host answers with the
        /// blocks the editor may view, which it adds references to; a block cut
        /// from its parent and not yet pasted moves to `parent`, unless the
        /// editor `moves` what was cut itself (`move`, `place`), as one that
        /// takes that back by its change does. Every paste uses up the cut, so
        /// later ones add references.
        async fn paste_blocks(
            blocks: Vec<BlockId>,
            parent: BlockParent,
            moves: bool,
        ) -> Result<Vec<PastedBlock>, Failure>;
        /// Takes back (`undone`), or makes again, changes this editor, or another with its view
        /// block, asked for (a delete, move,
        /// reorder, placement, restore or definition of any block, by its `change`), given in the
        /// order it asked: exactly those, whatever was changed since, and all of them or, when
        /// one cannot, none, the person told why. Answered once they are. The host remembers
        /// them while an editor with that view block is open.
        async fn step_changes(changes: Vec<uuid::Uuid>, undone: bool) -> Stepped;
        /// Copies `source` and everything inside it into `parent`.
        async fn copy_blocks(
            source: BlockId,
            parent: BlockParent,
        ) -> Result<Option<ImportedBlock>, Failure>;
        /// Everyone who has access to the block or could be given it.
        async fn list_access(block: BlockId) -> Result<AccessListing, Failure>;
        /// Grants `account` `access` to the block. Fails, with the message to show where the person
        /// shared, when the server could not take it (offline, it needs the server).
        async fn set_access(
            block: BlockId,
            account: AccountId,
            access: AccessLevel,
        ) -> Result<(), Failure>;
        /// Offers ownership of the block, which the signed-in account owns, to `account`, a contact
        /// with access to it listed, in place of any offer before; offered to the signed-in account
        /// itself, it withdraws the offer. Nothing moves until `account` accepts
        /// (`accept-ownership`): then they manage it as its owner, and the account keeps Edit. Fails,
        /// with the message to show, as `set-access` does.
        async fn transfer_ownership(block: BlockId, account: AccountId) -> Result<(), Failure>;
        /// Accepts ownership of the block, which its owner offered the signed-in account
        /// (`access-listing.offered`): the account manages it as its owner from then on. Fails, with
        /// the message to show, as `set-access` does.
        async fn accept_ownership(block: BlockId) -> Result<(), Failure>;
        /// The share links open on the block ("anyone with the link"), for its
        /// managers.
        async fn list_share_links(block: BlockId) -> Result<Vec<ShareLink>, Failure>;
        /// Makes a share link granting `access` (view or edit) to the block to
        /// whoever `admits` lets open it, and answers the link to send.
        async fn make_share_link(
            block: BlockId,
            access: AccessLevel,
            admits: LinkAdmits,
        ) -> Result<SecretText, Failure>;
        /// Revokes the share link `link` on the block: everyone it granted loses
        /// that access.
        async fn revoke_share_link(block: BlockId, link: String) -> Result<(), Failure>;
        /// A contact link whose taker is granted `access` to the block.
        async fn make_contact_link(
            block: BlockId,
            access: AccessLevel,
        ) -> Result<SecretText, Failure>;
        /// Makes an agent named `name` that reaches `block` and the blocks under
        /// it with Edit, and nothing else, for a program that hosts the block
        /// from a machine trusted less than the person's devices. Needs Manage on
        /// the block, which is the editor's own or one below it, and is denied
        /// unless the app's manifest sets `block_agents`. The app hands the
        /// credentials to the machine itself.
        async fn create_block_agent(block: BlockId, name: String) -> Result<BlockAgent, Failure>;
        /// A new token for an agent `create-block-agent` made, answered alone;
        /// every older token stops signing it in.
        async fn rotate_agent_token(agent: AccountId) -> Result<SecretText, Failure>;
        /// Deletes an agent `create-block-agent` made.
        async fn remove_agent(agent: AccountId) -> Result<(), Failure>;
        /// Where to get `be` of the host's own build for a Linux machine of `arch`
        /// (`x86_64` or `arm64`), for a terminal host the app installs on a
        /// machine of its own (projects/be3/guides/terminal.md). A development build without
        /// one built fails naming what to build. Denied unless the app's manifest
        /// sets `block_agents`.
        async fn terminal_host_binary(arch: String) -> Result<TerminalHostBe, Failure>;
        /// The `build-info.json` a `be` of the host's own build carries, which
        /// names the build: what an app compares with the `be` a machine of its
        /// own runs, without `terminal-host-binary`'s bytes. Denied unless the
        /// app's manifest sets `block_agents`.
        async fn terminal_host_build() -> Result<String, Failure>;
        /// Sets how the signed-in account is notified about the block
        /// (`account.mutes` follows every block's).
        async fn set_mute(block: BlockId, mode: NotifyMode) -> Result<(), Failure>;
        /// Turns pushes to this device on or off (`account.device`'s `push`
        /// follows them). Turning them on asks the person's permission, so it must
        /// follow their press; a refusal answers a failure.
        async fn set_push_device(on: bool) -> Result<(), Failure>;
        /// Whether what this device holds stays kept. A browser that may delete it when it runs
        /// short of space is asked not to first, if `ask` says so, which may ask the person's
        /// permission, so it must follow their press.
        async fn keep_storage(ask: bool) -> Result<KeptStorage, Failure>;
        /// The shell lays out as on a phone, or no longer does. The host tells every
        /// editor it shows (`editor-shown.on-phone`), and that it does not when the shell changes.
        /// Any other app is answered with a failure, and changes nothing.
        async fn set_phone_layout(on: bool) -> Result<(), Failure>;
        /// The files the app ships in its data directory.
        async fn list_data() -> Result<Vec<String>, Failure>;
        /// One file of the app's data directory.
        async fn read_data(path: String) -> Result<Vec<u8>, Failure>;
    }
}

/// The network an app reaches through its host, its only one on every
/// platform: an app has no sockets of its own. The shapes follow what a
/// browser's `fetch` offers, since the web is the narrowest host. An editor
/// makes every call for itself, its `editor` the call's parent, so closing the
/// editor ends whatever it still has open.
#[be_wasm_ops::interface(package = "be3:app")]
pub mod network {
    pub use super::types::Failure;
    use be_wasm_schema::Schema;

    /// One header of a request or response. Names are compared without case.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct Header {
        pub name: String,
        pub value: String,
    }

    /// What `fetch` sends: any method a browser allows (`GET`, `POST`, ...),
    /// an `https://` URL the manifest's `network` reaches, and the body, empty
    /// for none. The host adds no credentials of its own; in a browser CORS
    /// applies as it does to the page.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct Request {
        pub method: String,
        pub url: String,
        pub headers: Vec<Header>,
        pub body: Vec<u8>,
    }

    /// The status and headers of a response, whatever the status: a 404 or a
    /// 500 is a response, not a failure.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct ResponseHead {
        pub status: u16,
        pub headers: Vec<Header>,
    }

    /// One request and its response. Dropping it aborts the request, and the
    /// body with it.
    #[resource]
    pub trait Fetch {
        /// Sends `request`, refused unless the manifest's `network` reaches
        /// its URL.
        #[constructor]
        fn new(request: Request);
        /// The response's status and headers once they arrive, or why none
        /// came.
        async fn response(&self) -> Result<ResponseHead, Failure>;
        /// The response's body as it arrives, no further ahead than the app's
        /// credit allows, so no limit applies to its length. It ends once the
        /// body is whole; a failed item, which ends it too, says why the rest
        /// did not arrive.
        fn body(&self) -> Stream<Result<Vec<u8>, Failure>>;
    }

    pub trait Network {
        /// Opens `url`, an `http://` or `https://` link, in the system's browser,
        /// or a new tab on the web. Where the browser blocks a tab the app opened,
        /// the host shows the link for the person to press instead.
        async fn open_url(url: String) -> Result<(), Failure>;
    }
}

/// What the host knows of the account it is signed in as and of itself,
/// watched by any editor.
#[be_wasm_ops::interface(package = "be3:app")]
pub mod account {
    pub use be_lib_ui_types::HostDevice;
    pub use be_wasm_ops::ids::BlockId;
    use be_wasm_schema::Schema;

    /// What the organization open says of the account: what it is there, the
    /// base of its links, and how what it changes there reaches the server.
    #[derive(Clone, Debug, Default, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct AccountStanding {
        /// None until the host knows which organization is open and what the
        /// account is there, so nothing is offered on a guess.
        pub role: Option<AccountRole>,
        /// What links to blocks are made from, empty on a local server.
        pub link_base: String,
        /// The organization's name, where the account is in several.
        pub among: Option<String>,
        /// Whether changes wait that can't be sent now: the device is offline, its
        /// server takes none, or some were refused.
        pub held_up: bool,
    }

    /// What the account is in the organization open: an administrator of a
    /// company, a guest (it reaches only what share links gave it, and keeps
    /// nothing of its own there but its settings), or a member.
    #[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen, closed)]
    pub enum AccountRole {
        #[default]
        Member,
        Administrator,
        Guest,
    }

    /// What the server keeps for the account against its quota, in bytes.
    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen)]
    pub struct AccountStorage {
        /// Held by the blocks the account pays for.
        pub held: u64,
        /// Uploaded and not yet held by any block.
        pub pending: u64,
        /// None when there is no limit.
        pub quota: Option<u64>,
    }

    /// Which notifications about a block reach the signed-in account.
    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen, closed)]
    pub enum NotifyMode {
        All,
        /// Only those that mention the account.
        Mentions,
        Off,
    }

    /// A block the account muted: its notifications set to other than `all`.
    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen)]
    pub struct BlockMute {
        pub block: BlockId,
        pub mode: NotifyMode,
    }

    pub trait Account {
        fn standing() -> Watch<AccountStanding>;
        /// What the host says of the device, whose `push` `host-services.set-push-device`
        /// changes.
        fn device() -> Watch<HostDevice>;
        /// The account's storage, none until the server has said (or on a host
        /// with no server).
        fn storage_usage() -> Watch<Option<AccountStorage>>;
        /// Every block whose mode the account set to other than `all`, which
        /// every other block is; none until the server has said (or on a host with
        /// no server). Changes made on other devices arrive as the server tells
        /// the host.
        fn mutes() -> Watch<Option<Vec<BlockMute>>>;
    }
}

/// The account's contacts, watched only by the shell's editor.
#[be_wasm_ops::interface(package = "be3:app")]
pub mod contacts {
    pub use be_wasm_ops::ids::AccountId;
    use be_wasm_schema::Schema;

    #[derive(Clone, Debug, Default, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct HostContact {
        pub account: AccountId,
        pub display_name: String,
        pub email: String,
        pub verified: bool,
    }

    pub trait Contacts {
        fn contacts() -> Watch<Vec<HostContact>>;
    }
}

/// The desktop's interfaces (`be3:desktop`), which a shell is granted.
pub mod desktop {
    /// Shapes the desktop's interfaces share.
    ///
    /// `be3:desktop` is an extension beside the core app protocol, not part
    /// of it: what a host that runs a desktop (be-host's Linux session or its
    /// Windows host, or a compositor written in another language) offers the
    /// editors that draw the desktop, one interface per part of the session. An
    /// editor names the package in its manifest's `extensions` to use it; the host
    /// answers a call from any other with `denied`, and a host with no desktop
    /// answers every watch `unsupported`. A watch the host has nothing for yet is not answered.
    pub mod types {
        use be_wasm_schema::Schema;

        /// An image a program gave the host, as rows of rgba pixels.
        #[derive(Clone, Debug, Default, Eq, PartialEq, Schema)]
        #[schema(unfrozen)]
        pub struct HostImage {
            pub width: u32,
            pub height: u32,
            pub rgba: Vec<u8>,
        }
    }

    /// The windows of other programs the host shows.
    ///
    /// A shell places each window as a `window` child (`child-content.window`) and
    /// hears the rest from that child's `child-status`: its title, icon, group,
    /// raises, bell, full screen ask, whether its program answers, notice and menu ask. It closes one with
    /// `close-child` and gives it the keyboard by asking in its placement
    /// (`keyboard-ask`); a window placed nowhere is suspended.
    #[be_wasm_ops::interface(package = "be3:desktop")]
    pub mod windows {
        use be_wasm_schema::Schema;

        /// Where a window came from: the program the desktop launched, the command
        /// it ran and the launch it answers.
        #[derive(Clone, Debug, Default, Eq, PartialEq, Schema)]
        #[schema(unfrozen)]
        pub struct WindowOrigin {
            pub program: Option<String>,
            pub command: Vec<String>,
            pub launch: Option<u64>,
            /// Whether something else started the program, so that ending it (`end-program`)
            /// only closes its windows and it may run on.
            pub foreign: bool,
        }

        /// What an entry is: a program's window, or one whole display.
        #[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
        #[schema(unfrozen, closed)]
        pub enum WindowKind {
            #[default]
            Window,
            Display,
        }

        /// What a shell needs to place a window and match it to a tab it keeps
        /// for a program that is not running.
        #[derive(Clone, Debug, PartialEq, Schema)]
        #[schema(unfrozen)]
        pub struct HostWindow {
            pub id: crate::HostWindowId,
            pub kind: WindowKind,
            pub parent: Option<crate::HostWindowId>,
            pub modal: bool,
            pub program_id: String,
            pub origin: WindowOrigin,
            /// The size the program picked for itself, in points; none until it
            /// picks one. A placeholder commit (Firefox's 1×1 buffer) or a size
            /// under the window's own least size (the 148×200 GTK commits first for
            /// Firefox) is not a pick. A shell opens a new window at it.
            pub size: Option<be_lib_geometry::Vec2>,
            /// The program asked to be maximized, as Firefox does before its
            /// first frame. A shell opens such a window filling its area, at
            /// `size` once restored.
            pub maximized: bool,
        }

        /// A program with a window open, without the window, which only the shell
        /// sees: what an app that names programs (the input remaps) offers to pick.
        #[derive(Clone, Debug, Eq, PartialEq, Schema)]
        #[schema(unfrozen)]
        pub struct OpenProgram {
            pub program_id: String,
            pub command: Vec<String>,
        }

        /// A window or display the host could show, in the `pickable-windows` watch.
        #[derive(Clone, Debug, Eq, PartialEq, Schema)]
        #[schema(unfrozen)]
        pub struct PickableWindow {
            /// The host's number for it while the watch is open.
            pub id: u64,
            pub kind: WindowKind,
            /// The window's title, or the display's name.
            pub title: String,
            /// As a `host-window`'s, so a shell can match a tab kept for its program.
            pub program_id: String,
        }

        pub trait Windows {
            fn windows() -> Watch<Vec<HostWindow>>;
            /// The programs with windows open, each once, for any app.
            fn open_programs() -> Watch<Vec<OpenProgram>>;
            /// Answered only where the host shows no window or display until the person picks it
            /// (Windows, where be-host owns none of them): true there. A shell then offers to add a
            /// window or display (`pickable-windows`, `pick`) and to stop showing one (`unpick`).
            /// Where every program window is the host's own (a compositor), each is listed as it opens.
            fn picks_windows() -> Watch<bool>;
            /// What can be picked: every window and display the host could show and does not yet,
            /// displays first. The host looks for them only while some shell watches this, keeping the
            /// list current; once none does it drops the list and stops whatever kept it, so open it
            /// only while a picker shows. Answered where `picks-windows` is.
            fn pickable_windows() -> Watch<Vec<PickableWindow>>;
            /// Shows the window or display numbered `id` in the open `pickable-windows` watch, listing
            /// it in the `windows` watch. A window answers `launch` as its `origin.launch`, so it fills the
            /// tab kept under that launch id. Dropped once the watch has closed.
            async fn pick(id: u64, launch: Option<u64>);
            /// Stops showing `window`, a window or display the host shows because it was picked or
            /// its program was launched from the shell: it leaves the `windows` watch, with its dialogs.
            async fn unpick(window: crate::HostWindowId);
            /// Ends the program of `window`, whose `child-status` says it is `unresponsive`: its
            /// own process alone, with all its windows and whatever it had not saved, so a shell
            /// asks the person first. A program that answered meanwhile goes on.
            async fn end_program(window: crate::HostWindowId);
        }
    }

    /// The pointing devices and the input remaps of the session.
    #[be_wasm_ops::interface(package = "be3:desktop")]
    pub mod input {
        pub use be_lib_ui_types::types::PointerDevice;
        pub use be_lib_ui_types::types::Pointing;
        use be_wasm_schema::Schema;

        /// Whether the session remaps input, and whether the remapping stopped.
        #[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
        #[schema(unfrozen, closed)]
        pub enum RemapState {
            #[default]
            Off,
            On,
            Stopped,
        }

        /// A wheel notch, by the way it turned.
        #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
        #[schema(unfrozen, closed)]
        pub enum WheelTurn {
            Up,
            Down,
            Left,
            Right,
        }

        #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
        #[schema(unfrozen, closed)]
        pub enum CapturedTrigger {
            /// A key or button, by Linux input code (buttons from 0x100).
            Source(u16),
            Wheel(WheelTurn),
        }

        /// A chord the session caught for a remap editor.
        #[derive(Clone, Debug, Eq, PartialEq, Schema)]
        #[schema(unfrozen)]
        pub struct CapturedChord {
            /// Keys and buttons held when it was caught, by Linux input code, in the order pressed.
            pub held: Vec<u16>,
            pub trigger: CapturedTrigger,
        }

        /// What an input capture has seen so far.
        #[derive(Clone, Debug, Default, Eq, PartialEq, Schema)]
        #[schema(unfrozen)]
        pub struct InputCapture {
            /// Keys and buttons held now, in the order pressed, for the editor to show while it waits.
            pub held: Vec<u16>,
            /// The chord caught, once there is one; the capture then ends.
            pub chord: Option<CapturedChord>,
        }

        /// Which of the input settings that are not a device's own take effect in the session.
        #[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
        #[schema(unfrozen)]
        pub struct InputReach {
            /// The keymap and key repeat: for the keyboards the session reads, and the programs it hosts.
            pub keyboard: bool,
            /// Middle-click paste, for the programs the session hosts.
            pub middle_click_paste: bool,
        }

        /// One of the layouts the keymap holds.
        #[derive(Clone, Debug, Default, Eq, PartialEq, Schema)]
        #[schema(unfrozen)]
        pub struct KeyboardLayout {
            /// Its name, as the keymap gives it: "English (US)", "German".
            pub name: String,
            /// A short label for an indicator, upper case: "EN", "DE".
            pub label: String,
        }

        /// The keymap's layouts and the one keys type in.
        #[derive(Clone, Debug, Default, Eq, PartialEq, Schema)]
        #[schema(unfrozen)]
        pub struct KeyboardLayouts {
            /// In the order the keymap's settings list them.
            pub layouts: Vec<KeyboardLayout>,
            /// The index in `layouts` of the active one.
            pub active: u32,
        }

        pub trait Input {
            fn input_devices() -> Watch<Vec<PointerDevice>>;
            /// Answered only where the session filters input before programs see it: the Linux login
            /// session. Elsewhere it is never offered.
            fn remaps() -> Watch<RemapState>;
            /// While an editor watches this, the session catches key, button and wheel input before
            /// remapping and gives it to the editor instead of to the remapper and programs. Answered
            /// where `remaps` is; open it only while a chord is waited for, since a
            /// watch's opening starts a capture.
            ///
            /// Capturing starts when the watch opens and ends at the first chord; a watch opened later
            /// starts a new one and never hears an earlier one's chord. Pointer motion and the primary
            /// button pass through, so the editor can still be clicked, and so do keys held when it
            /// starts, until released. A chord is caught at the press of a key or button that is not
            /// Shift, Ctrl, Alt or Super while others are held; at a wheel notch; or else at the first
            /// release, as the last key pressed with the ones pressed before it held, so Ctrl alone gives
            /// Ctrl. Keys still held after it stay away from programs until released. The session's own
            /// keys (Ctrl+Alt+Backspace, Ctrl+Alt+F<n>, Super+L, Super+Escape) keep working, and nothing
            /// is caught while the screen is locked.
            fn input_capture() -> Watch<InputCapture>;
            /// Answered only where some of them do. The pointers' settings take effect where
            /// `input-devices` is answered.
            fn input_reach() -> Watch<InputReach>;
            /// Answered where the keymap takes effect (`input-reach`'s `keyboard`).
            fn keyboard_layouts() -> Watch<KeyboardLayouts>;
            /// Makes the layout at `index` the one keys type in, for every program the session
            /// hosts and for the session's own text. An index past the last does nothing.
            async fn switch_layout(index: u32);
        }
    }

    /// The displays connected to the session.
    #[be_wasm_ops::interface(package = "be3:desktop")]
    pub mod displays {
        pub use be_lib_ui_preferences::types::DisplayMode;
        pub use be_lib_ui_preferences::types::Rotation;
        use be_wasm_schema::Schema;

        /// `rect` is where the display shows the desktop, in points, and `scale` its pixels per point;
        /// `default-scale` is the scale it has until one is chosen, which suits its size and resolution.
        #[derive(Clone, Debug, PartialEq, Schema)]
        #[schema(unfrozen)]
        pub struct HostDisplay {
            pub id: String,
            pub name: String,
            pub connector: String,
            pub modes: Vec<DisplayMode>,
            pub default: DisplayMode,
            pub current: DisplayMode,
            pub rotation: Rotation,
            pub rect: be_lib_geometry::Rect,
            pub scale: f32,
            pub default_scale: f32,
        }

        pub trait Displays {
            fn displays() -> Watch<Vec<HostDisplay>>;
            /// Whether the session shows the desktop's bar, where the display settings put buttons;
            /// answered only where it does.
            fn desktop_bar() -> Watch<bool>;
        }
    }

    /// Locking the screen and ending the session.
    #[be_wasm_ops::interface(package = "be3:desktop")]
    pub mod power {
        use be_wasm_schema::Schema;

        #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
        #[schema(unfrozen, closed)]
        pub enum PowerAction {
            Lock,
            Suspend,
            Restart,
            PowerOff,
            LogOut,
        }

        /// How the session is ending: be-host's window or the shell closing, or a power action.
        #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
        #[schema(unfrozen, closed)]
        pub enum SessionEnd {
            Close,
            LogOut,
            Restart,
            PowerOff,
        }

        /// What the person chose while the session waits for its programs to close.
        #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
        #[schema(unfrozen, closed)]
        pub enum EndingAnswer {
            /// Stop ending: the programs still open stay open.
            Cancel,
            /// End now, with the programs still open.
            EndNow,
        }

        /// Which power actions the session may take now, whether the host runs
        /// the login session (without it only locking is possible), and how the
        /// session is ending, if it is, and whether it can no longer be stopped.
        #[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
        #[schema(unfrozen)]
        pub struct PowerAvailability {
            pub lock: bool,
            pub suspend: bool,
            pub restart: bool,
            pub power_off: bool,
            pub log_out: bool,
            pub session: bool,
            pub ending: Option<SessionEnd>,
            pub too_late: bool,
        }

        pub trait Power {
            fn power() -> Watch<PowerAvailability>;
            async fn request(action: PowerAction);
            /// Answers the ending the availability names; ignored when none is.
            async fn answer_ending(answer: EndingAnswer);
        }
    }

    /// Sound levels and outputs, the brightness and the media players.
    #[be_wasm_ops::interface(package = "be3:desktop")]
    pub mod media {
        use be_wasm_schema::Schema;

        /// A level from 0 to 1, where 1 is full; an output's volume may be louder
        /// than full, up to 1.5 (`MediaLevel::LOUDEST`).
        #[derive(Clone, Copy, Debug, Default, PartialEq, Schema)]
        #[schema(unfrozen)]
        pub struct MediaLevel {
            pub level: f32,
            pub muted: bool,
        }

        #[derive(Clone, Debug, Default, Eq, PartialEq, Schema)]
        #[schema(unfrozen)]
        pub struct AudioOutput {
            pub id: String,
            pub name: String,
        }

        #[derive(Clone, Debug, Default, PartialEq, Schema)]
        #[schema(unfrozen)]
        pub struct MediaLevels {
            pub output: Option<MediaLevel>,
            pub input: Option<MediaLevel>,
            pub brightness: Option<f32>,
            pub outputs: Vec<AudioOutput>,
            pub default_output: Option<String>,
        }

        #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
        #[schema(unfrozen, closed)]
        pub enum PlayerCommand {
            PlayPause,
            Next,
            Previous,
            Stop,
        }

        #[derive(Clone, Debug, PartialEq, Schema)]
        #[schema(unfrozen, closed)]
        pub enum MediaRequest {
            StepVolume(f32),
            SetVolume(f32),
            ToggleMute,
            SetMute(bool),
            ChooseOutput(String),
            ToggleMicMute,
            StepBrightness(f32),
            Player(PlayerCommand),
        }

        pub trait Media {
            fn media() -> Watch<MediaLevels>;
            async fn request(request: MediaRequest);
        }
    }

    /// Wi-Fi networks and the connection to one.
    #[be_wasm_ops::interface(package = "be3:desktop")]
    pub mod wifi {
        pub use be_wasm_password::SecretText;
        use be_wasm_schema::Schema;

        #[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
        #[schema(unfrozen, closed)]
        pub enum WifiSecurity {
            #[default]
            Open,
            /// WPA or WPA3, joined with a password.
            Password,
            /// The old WEP, joined with a key.
            Wep,
            /// WPA Enterprise (802.1X), which needs a sign-in only a saved connection has.
            Enterprise,
        }

        #[derive(Clone, Debug, Default, Eq, PartialEq, Schema)]
        #[schema(unfrozen)]
        pub struct WifiNetwork {
            pub ssid: String,
            /// From 0 to 100.
            pub strength: u8,
            pub security: WifiSecurity,
            pub saved: bool,
        }

        #[derive(Clone, Debug, Default, Eq, PartialEq, Schema)]
        #[schema(unfrozen, closed)]
        pub enum WifiLink {
            #[default]
            Disconnected,
            Connecting(String),
            Connected(String),
        }

        #[derive(Clone, Debug, Default, Eq, PartialEq, Schema)]
        #[schema(unfrozen)]
        pub struct WifiStatus {
            pub available: bool,
            pub enabled: bool,
            pub link: WifiLink,
            pub networks: Vec<WifiNetwork>,
            pub failed: Option<String>,
        }

        #[derive(Clone, Debug, Eq, PartialEq, Schema)]
        #[schema(unfrozen, closed)]
        pub enum WifiRequest {
            SetEnabled(bool),
            Scan,
            Connect {
                ssid: String,
                password: Option<SecretText>,
            },
            JoinHidden {
                ssid: String,
                security: WifiSecurity,
                password: Option<SecretText>,
            },
            Disconnect,
        }

        pub trait Wifi {
            fn wifi() -> Watch<WifiStatus>;
            async fn request(request: WifiRequest);
        }
    }

    /// An e-paper display.
    #[be_wasm_ops::interface(package = "be3:desktop")]
    pub mod epaper {
        pub trait Epaper {
            /// Whether the session draws on e-paper; answered only where it does.
            fn epaper() -> Watch<bool>;
            /// Redraws the whole panel, clearing what earlier frames left on it.
            async fn refresh();
        }
    }

    /// Notifications programs send, which the desktop shows and answers.
    #[be_wasm_ops::interface(package = "be3:desktop")]
    pub mod notifications {
        pub use super::types::HostImage;
        use be_wasm_schema::Schema;

        #[derive(Clone, Debug, Eq, PartialEq, Schema)]
        #[schema(unfrozen)]
        pub struct HostNotificationAction {
            pub key: String,
            pub label: String,
        }

        #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
        #[schema(unfrozen, closed)]
        pub enum NotificationUrgency {
            Low,
            Normal,
            Critical,
        }

        #[derive(Clone, Debug, Default, Eq, PartialEq, Schema)]
        #[schema(unfrozen)]
        pub struct IncomingNotification {
            pub id: u32,
            pub app_name: String,
            pub summary: String,
            pub body: String,
            pub actions: Vec<HostNotificationAction>,
            pub urgency: NotificationUrgency,
            pub image: Option<HostImage>,
            pub transient: bool,
            pub resident: bool,
            /// In milliseconds; -1 leaves it to the desktop and 0 never expires.
            pub expire_timeout: i32,
            /// The serial of the request that carried it.
            pub received: u64,
        }

        #[derive(Clone, Debug, Eq, PartialEq, Schema)]
        #[schema(unfrozen, closed)]
        pub enum NotificationRequest {
            Notify(IncomingNotification),
            Close(u32),
        }

        /// The requests the desktop has not reported it received, by serial.
        #[derive(Clone, Debug, Default, Eq, PartialEq, Schema)]
        #[schema(unfrozen)]
        pub struct NotificationInbox {
            pub requests: Vec<(u64, NotificationRequest)>,
        }

        #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
        #[schema(unfrozen, closed)]
        pub enum NotificationCloseReason {
            Expired,
            Dismissed,
            Closed,
        }

        #[derive(Clone, Debug, Eq, PartialEq, Schema)]
        #[schema(unfrozen, closed)]
        pub enum NotificationSignal {
            Closed {
                id: u32,
                reason: NotificationCloseReason,
            },
            ActionInvoked {
                id: u32,
                key: String,
            },
        }

        /// The last request the desktop received, what happened to its
        /// notifications and which of them it still shows.
        #[derive(Clone, Debug, Default, Eq, PartialEq, Schema)]
        #[schema(unfrozen)]
        pub struct NotificationReport {
            pub received: Option<u64>,
            pub signals: Vec<NotificationSignal>,
            pub kept: Vec<u32>,
        }

        pub trait Notifications {
            fn notifications() -> Watch<NotificationInbox>;
            async fn report(report: NotificationReport);
        }
    }

    /// Whether the screen is locked.
    #[be_wasm_ops::interface(package = "be3:desktop")]
    pub mod screen_lock {

        pub trait ScreenLock {
            fn screen_locked() -> Watch<bool>;
        }
    }

    /// The programs installed, and starting them.
    #[be_wasm_ops::interface(package = "be3:desktop")]
    pub mod programs {
        pub use super::types::HostImage;
        use be_wasm_schema::Schema;

        #[derive(Clone, Debug, Default, Eq, PartialEq, Schema)]
        #[schema(unfrozen)]
        pub struct HostProgram {
            pub id: String,
            pub name: String,
            pub generic_name: String,
            pub comment: String,
            pub keywords: Vec<String>,
            /// The `host-window.program-id` its windows carry, which a shell
            /// matches a window from last time to the program by: a desktop
            /// entry's StartupWMClass on Linux; a shortcut's AppUserModelID,
            /// else its target, on Windows.
            pub wm_class: Option<String>,
            pub icon: Option<HostImage>,
        }

        /// The programs the host found. `listed` is false until it has looked
        /// for them once, so an empty list can mean "not yet" or "none".
        /// `shell` runs a typed command line through the platform's shell: the
        /// line goes after it as one more argument of an `exec`. A host may run an
        /// `exec` that starts with its `shell` its own way (Windows runs the line as
        /// its Run dialog does).
        #[derive(Clone, Debug, Default, Eq, PartialEq, Schema)]
        #[schema(unfrozen)]
        pub struct ProgramCatalog {
            pub listed: bool,
            pub programs: Vec<HostProgram>,
            pub shell: Vec<String>,
        }

        #[derive(Clone, Debug, Eq, PartialEq, Schema)]
        #[schema(unfrozen, closed)]
        pub enum ProgramAction {
            /// Lists the programs, answered through the watch.
            List {
                /// The icons' size in pixels, at most 256.
                icon_size: u32,
            },
            Launch {
                program: String,
                launch: Option<u64>,
            },
            /// Runs a command: a program and its arguments.
            Exec {
                command: Vec<String>,
                launch: Option<u64>,
            },
        }

        pub trait Programs {
            fn programs() -> Watch<ProgramCatalog>;
            async fn request(action: ProgramAction);
        }
    }

    /// The status notifier items programs show, and their menus.
    #[be_wasm_ops::interface(package = "be3:desktop")]
    pub mod tray {
        pub use super::types::HostImage;
        use be_wasm_schema::Schema;

        #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
        #[schema(unfrozen, closed)]
        pub enum TrayStatus {
            Passive,
            Active,
            NeedsAttention,
        }

        #[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
        #[schema(unfrozen, closed)]
        pub enum TrayToggle {
            #[default]
            None,
            Check(bool),
            Radio(bool),
        }

        /// An entry of an item's menu, after its parent: one deeper than the
        /// submenu it is in.
        #[derive(Clone, Debug, Default, Eq, PartialEq, Schema)]
        #[schema(unfrozen)]
        pub struct TrayMenuItem {
            pub depth: u32,
            pub id: i32,
            pub label: String,
            pub separator: bool,
            pub enabled: bool,
            pub toggle: TrayToggle,
        }

        #[derive(Clone, Debug, Default, Eq, PartialEq, Schema)]
        #[schema(unfrozen)]
        pub struct HostTrayItem {
            pub id: String,
            pub title: String,
            pub tooltip: String,
            pub status: TrayStatus,
            pub icon: Option<HostImage>,
            /// The item only shows its menu: it says so (`ItemIsMenu`), or it
            /// has no `Activate` to take a click.
            pub item_is_menu: bool,
            pub menu: Vec<TrayMenuItem>,
        }

        /// A click on an item, `x` and `y` where it was in desktop points: the
        /// compositor's global coordinates, which X11 programs see as the screen's.
        #[derive(Clone, Debug, Eq, PartialEq, Schema)]
        #[schema(unfrozen)]
        pub struct TrayClick {
            pub item: String,
            pub x: i32,
            pub y: i32,
        }

        #[derive(Clone, Debug, Eq, PartialEq, Schema)]
        #[schema(unfrozen, closed)]
        pub enum TrayRequest {
            Activate(TrayClick),
            SecondaryActivate(TrayClick),
            Scroll {
                item: String,
                delta: i32,
                horizontal: bool,
            },
            MenuOpened(TrayClick),
            MenuClosed(String),
            MenuChosen {
                item: String,
                entry: i32,
            },
        }

        pub trait Tray {
            fn tray() -> Watch<Vec<HostTrayItem>>;
            async fn request(request: TrayRequest);
        }
    }
}

/// Debugging (`be3:debug`).
pub mod debug {
    /// An extension beside the core app protocol, not part of it: what the
    /// host's own debugging tools hear from an app and tell it. A host without
    /// those tools answers no watch here and ignores every call, and an app may
    /// leave all of it out; nothing in the core protocol depends on it. Every call
    /// is made under the editor resource it is for.
    #[be_wasm_ops::interface(package = "be3:debug")]
    pub mod debug {
        pub use be_wasm_ops::access::AccessLevel;
        pub use be_wasm_ops::ids::BlockId;
        use be_wasm_schema::Schema;
        use uuid::Uuid;

        #[derive(Clone, Debug, Eq, PartialEq, Schema)]
        #[schema(unfrozen, closed)]
        pub enum PerformanceMeasurement {
            Duration { name: String, nanoseconds: u64 },
            Count { name: String, count: u64 },
        }

        /// A template of a debugging editor, which a picker lists apart: the
        /// editor that declares it and the template's id.
        #[derive(Clone, Debug, Eq, PartialEq, Schema)]
        #[schema(unfrozen)]
        pub struct DebugTemplate {
            pub editor: Uuid,
            pub template: String,
        }

        pub trait Debug {
            /// The templates of the host's catalog that are for debugging, watched
            /// like the catalog.
            fn debug_templates() -> Watch<Vec<DebugTemplate>>;
            /// Measurements for the host's performance panel.
            async fn performance(group: String, measurements: Vec<PerformanceMeasurement>);
            /// Shows the block as if the user had only `access` to it, until the
            /// editor asks again with `edit`.
            async fn simulate_access(block: BlockId, access: AccessLevel);
        }
    }

    /// What the host's tests ask of an app.
    #[be_wasm_ops::interface(package = "be3:debug", export)]
    pub mod paintings {

        pub trait Paintings {
            /// What the app's screens painted, in beui-paint-format's encoding of screen
            /// paintings, for the tests to compare.
            async fn paintings() -> Vec<u8>;
        }
    }
}

/// What an app reaches of its host (the world `editor-app`): be-wasm-gpu-abi's gpu, and the
/// interfaces below, whose calls `Call` takes as one; and what it exports, `app` and
/// `debug::paintings`, which `executor` serves.
pub mod editor_app {
    pub use super::*;

    /// A call an app made of its host, of whichever interface.
    #[derive(Debug)]
    pub enum Call {
        Host(host::embed::Call),
        Blocks(blocks::embed::Call),
        Shell(shell::embed::Call),
        HostServices(host_services::embed::Call),
        Network(network::embed::Call),
        Account(account::embed::Call),
        Contacts(contacts::embed::Call),
        Windows(desktop::windows::embed::Call),
        Input(desktop::input::embed::Call),
        Displays(desktop::displays::embed::Call),
        Power(desktop::power::embed::Call),
        Media(desktop::media::embed::Call),
        Wifi(desktop::wifi::embed::Call),
        Epaper(desktop::epaper::embed::Call),
        Notifications(desktop::notifications::embed::Call),
        ScreenLock(desktop::screen_lock::embed::Call),
        Programs(desktop::programs::embed::Call),
        Tray(desktop::tray::embed::Call),
        Debug(debug::debug::embed::Call),
    }

    macro_rules! each_interface {
        ($apply:ident) => {
            $apply! {
                Host host,
                Blocks blocks,
                Shell shell,
                HostServices host_services,
                Network network,
                Account account,
                Contacts contacts,
                Windows desktop::windows,
                Input desktop::input,
                Displays desktop::displays,
                Power desktop::power,
                Media desktop::media,
                Wifi desktop::wifi,
                Epaper desktop::epaper,
                Notifications desktop::notifications,
                ScreenLock desktop::screen_lock,
                Programs desktop::programs,
                Tray desktop::tray,
                Debug debug::debug
            }
        };
    }

    macro_rules! call_methods {
        ($($case:ident $($module:ident)::+),*) => {
            impl Call {
                /// Takes `started` as the call it is, decoding its arguments, or refuses it
                /// (answering it unsupported) when it is none of these interfaces' or does not
                /// decode.
                pub fn accept(connection: &mut ops::Connection, started: ops::Started) -> Option<Self> {
                    $(
                        if $($module)::+::embed::Call::accepts(&started) {
                            return $($module)::+::embed::Call::accept(connection, started).map(Self::$case);
                        }
                    )*
                    connection.complete(started.op, ops::Outcome::Err(ops::OpError::Unsupported));
                    None
                }

                /// Whether `started` is a call of one of these interfaces.
                pub fn accepts(started: &ops::Started) -> bool {
                    false $(|| $($module)::+::embed::Call::accepts(started))*
                }

                /// The op the call was started as, which its answer completes.
                pub fn op(&self) -> ops::OpId {
                    match self {
                        $(Self::$case(call) => call.op(),)*
                    }
                }

                pub fn refuse(self, error: ops::OpError) -> (ops::OpId, ops::Outcome) {
                    match self {
                        $(Self::$case(call) => call.refuse(error),)*
                    }
                }
            }

            /// The methods of every interface of the app protocol, the app's exports among them,
            /// each an interface's `METHODS`: what a host relaying its frames names ops by
            /// (`ops::open::MethodNames`).
            pub fn interfaces() -> Vec<&'static [ops::Method]> {
                vec![$($($module)::+::METHODS,)* crate::app::METHODS, crate::debug::paintings::METHODS]
            }

            /// The method `method` is the id of, of whichever interface.
            pub fn method(method: ops::MethodId) -> Option<ops::Method> {
                None$(.or_else(|| $($module)::+::method(method)))*
            }
        };
    }

    each_interface!(call_methods);

    /// What runs an app's exports (`app` and `debug::paintings`), served by `guest`.
    pub fn executor<G: app::exports::Guest + debug::paintings::exports::Guest>(
        guest: G,
    ) -> ops::guest::Executor {
        let guest = std::rc::Rc::new(guest);
        ops::guest::Executor::new(Box::new(move |resources, started| {
            let mut started = started;
            if let Some(served) = app::exports::dispatch(&guest, resources, &mut started) {
                return served;
            }
            debug::paintings::exports::dispatch(&guest, resources, &mut started).unwrap_or(
                ops::guest::Serve::Done(ops::Outcome::Err(ops::OpError::Unsupported)),
            )
        }))
    }
}

pub use be_lib_ui_types::effect::{EffectPane, EffectSlab};
/// The fonts a host bundles, which it tells an app and a root (be3:ui's).
pub use be_lib_ui_types::{FontFace, FontRole, Fonts};
pub use be_wasm_ops as ops;
pub use be_wasm_ops::access::AccessLevel;
pub use be_wasm_password::{HoldsSecrets, SecretText};
pub use blocks::{
    ArtifactAction, ArtifactState, BlockCommand, BlockInfo, BlockMember, BlockMetadata, BlockQuery,
    BlockSize, ConflictSide, NamedBlock, ReplicaFrame, Search, SearchHit, SearchLocation,
    SearchResults, StoredHead, Unreadable, VersionBranch, VersionChange, VersionChangeKind,
    VersionCommand, VersionCommit, VersionOperation, VersionStatus,
};
pub use debug::debug::{DebugTemplate, PerformanceMeasurement};
pub use host_services::{
    AccessGrant, AccessListing, BlockAgent, ImportedBlock, LinkAdmits, OfferedLevel, PastedBlock,
    Revision, RevisionsPage, ShareLink, Stepped, TerminalHostBe, TerminalHostDownload,
    TerminalHostFile, TerminalHostSource,
};
pub use shell_types::ChildStatus;
pub use shell_types::{
    ArtifactDescription, Catalog, ChildPreview, CreationProgress, DialogAnswer, DragEnd,
    DropAction, EditorDescriptor, ExporterDescriptor, PreviewImage, ShellDialog, Stopped,
    TemplateDescriptor, ViewChange, ViewTarget,
};
pub use types::{Action, MenuAction, MenuEntry, MenuPin, MenuSubmenu};
pub use types::{
    AnchorSpace, AnchoredPlacement, AppInput, ChildContent, ChildLayer, ChildMode, ChildPlacement,
    ChildPlacements, DialogFrame, EditorContext, EditorReport, EditorShown, EditorState, Failure,
    Focus, FrameChrome, FrameReport, FrameSpec, Hello, HelloAccepted, HostPanel, HostTransform,
    HostView, InputBatch, InputOver, Insets, LayoutCommit, Occluder, OpenArtifact, OpenBlock,
    OpenCreation, OpenHost, OpenJoin, Opening, OpeningKind, Picture, PresentCommit, PresentedFrame,
    ScreenEffects, ScreenLayout, ScreenPlacement, ScreenRequest, ScreenWindow, Scrim,
    SurfaceFormat, SurfaceRect, SurfaceSpec, SurfaceSupport, Surroundings, TimedInput, TopBar,
    ViewAnchor, ViewEdge, ViewEffects, ViewFrame, ViewPlacement, ViewReport, ViewSize, ViewState,
    ViewportMetrics,
};
pub use types::{
    BlockFilter, BlockParent, BlockPick, ExportRequest, OpenExport, OpenPicker, OpenRename,
    PickPurpose, PickedBlock,
};
pub use types::{
    DockAlign, DockArea, DockArranged, DockBand, DockBar, DockBarEdge, DockBarHide, DockBarMove,
    DockBarPlace, DockBarPlacement, DockBarWindow, DockCalled, DockCarriedBar, DockChild,
    DockChildEdit, DockChildEvent, DockChildHosted, DockChildRequest, DockClosedTab, DockCompact,
    DockCover, DockDeclaration, DockDeclare, DockDeclaredChild, DockDialog, DockDirection,
    DockDragStage, DockEdge, DockEdit, DockFree, DockGoTo, DockGoingBack, DockGroupTitle, DockHold,
    DockHosted, DockHostedArea, DockInstanceEdit, DockInstanceRequest, DockJoined, DockJoinedEdit,
    DockLeft, DockLength, DockLiftedTab, DockMessage, DockMode, DockNodeId, DockNodeKind,
    DockNodePlace, DockOpen, DockOpener, DockParent, DockPathPlace, DockPicture, DockPlacedBar,
    DockPlacedWindow, DockRequest, DockSide, DockSnap, DockSnapped, DockStack, DockTab,
    DockTabEvent, DockTabHold, DockTabPath, DockTreeNode, DockUpdate, DockWindowAt,
    DockWindowOpening, DockWindowPlace,
};
pub use types::{
    ViewRef, WindowOpen, WindowOver, WindowPlace, WindowPlacement, WindowRequest, WindowResize,
    WindowResizeBegin,
};

pub use account::AccountStorage;
pub use account::guest::{DeviceWatch, MutesWatch, StandingWatch, StorageUsageWatch};
pub use account::{AccountRole, AccountStanding, BlockMute, NotifyMode};
pub use be_wasm_ops::Watched;
pub use contacts::HostContact;
pub use contacts::guest::ContactsWatch;
pub use desktop::{
    displays::HostDisplay,
    input::{
        CapturedChord, CapturedTrigger, InputCapture, InputReach, KeyboardLayout, KeyboardLayouts,
        PointerDevice, Pointing, RemapState, WheelTurn,
    },
    media::{AudioOutput, MediaLevel, MediaLevels, MediaRequest, PlayerCommand},
    notifications::{
        HostNotificationAction, IncomingNotification, NotificationCloseReason, NotificationInbox,
        NotificationReport, NotificationRequest, NotificationSignal, NotificationUrgency,
    },
    power::{EndingAnswer, PowerAction, PowerAvailability, SessionEnd},
    programs::{HostProgram, ProgramAction, ProgramCatalog},
    tray::{HostTrayItem, TrayClick, TrayMenuItem, TrayRequest, TrayStatus, TrayToggle},
    types::HostImage,
    wifi::{WifiLink, WifiNetwork, WifiRequest, WifiSecurity, WifiStatus},
    windows::{HostWindow, OpenProgram, PickableWindow, WindowKind, WindowOrigin},
};
pub use desktop::{
    displays::guest::{DesktopBarWatch, DisplaysWatch},
    epaper::guest::EpaperWatch,
    input::guest::{
        InputCaptureWatch, InputDevicesWatch, InputReachWatch, KeyboardLayoutsWatch, RemapsWatch,
    },
    media::guest::MediaWatch,
    notifications::guest::NotificationsWatch,
    power::guest::PowerWatch,
    programs::guest::ProgramsWatch,
    screen_lock::guest::ScreenLockedWatch,
    tray::guest::TrayWatch,
    wifi::guest::WifiWatch,
    windows::guest::{OpenProgramsWatch, PickableWindowsWatch, PicksWindowsWatch, WindowsWatch},
};
pub use desktop_types::TrayMenuEntry;

mod accesskit_mirror;
mod block_ids;
mod desktop_types;
mod docking;
mod fetching;
mod input;
mod nesting;
mod queue;
pub mod requested;
pub use be_lib_ui_types::clipboard;
pub use be_lib_ui_types::effect::HostEffects;
pub use be_lib_ui_types::geometry::{Pos2, Rect, Vec2};
pub use be_lib_ui_types::{
    BackEdge, BackGesture, ClipItem, CursorIcon, FileFilter, FileSave, ImeEvent, ImeText, Input,
    Key, KeyChord, Keyboard, Keystroke, Modifiers, Pen, PenPhase, PickedFile, PointerButton,
    PressClaim, SavedFile, ScrollDelta, StoredFile, StoredPick, TouchId, TouchPhase,
};
pub use be_lib_ui_types::{
    CanvasTouch, DisplayMode, HostDevice, InputDevice, KeptStorage, MainPointer, Motion,
    PointerSettings, PointerSpeed, PreferenceLayer, Preferences, PushDevice, Rotation, ThemeKind,
};
pub use be_lib_ui_types::{ImeArea, WindowEdge, WindowLevel, WindowRequests};
use be_sdk_descriptors::extension_of;
pub use be_sdk_descriptors::{
    AppIdentity, BlockTypeDescriptor, ChildOperations, EditorCapabilities, Edits, InteractionMode,
    MAX_STRING_BYTES, PanMode, ParentView, Press, TemplateCategory,
};
pub use block_ids::BlockIdRole;
pub use docking::{
    ChildDocks, ChildTree, DockRefusal, HeldTree, MAX_DOCK_NESTING, OwnedTree, dock_prefix,
};

pub const MAX_COLLECTION_ITEMS: usize = 1024;
pub const MAX_MENU_DEPTH: usize = 8;
pub const MAX_TEXT_BYTES: usize = 64 * 1024 * 1024;
pub const MAX_BLOB_BYTES: usize = 64 * 1024 * 1024;
pub const MAX_OPAQUE_DESCRIPTOR_BYTES: usize = 64 * 1024;
pub const MAX_CHILDREN: usize = 256;
pub const MAX_ACCESSIBILITY_NODES: usize = 64 * 1024;
pub const MAX_LISTED_BLOCKS: usize = 16 * 1024;

impl BlockParent {
    pub const fn block(self) -> Option<Uuid> {
        match self {
            Self::Block(id) => Some(id),
            Self::Detached | Self::Root | Self::Unfiled => None,
        }
    }
}

impl SearchHit {
    /// The ranges of `matches` that lie within the snippet, on character boundaries.
    pub fn matched(&self) -> impl Iterator<Item = std::ops::Range<usize>> + '_ {
        (self.matches.iter())
            .map(|(start, end)| *start as usize..*end as usize)
            .filter(move |range| self.snippet.get(range.clone()).is_some())
    }
}

impl PickedBlock {
    /// Whether the editor that asked should start naming it: it was made just now, and has no
    /// name yet.
    pub fn wants_a_name(&self) -> bool {
        !self.linked && self.name.is_none()
    }
}

impl fmt::Display for Failure {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Denied => formatter.write_str("The host refused this request."),
            Self::Unavailable => formatter.write_str("The host can't answer this."),
            Self::Failed(message) => formatter.write_str(message),
        }
    }
}

impl std::error::Error for Failure {}

impl From<ops::OpError> for Failure {
    fn from(error: ops::OpError) -> Self {
        match error {
            ops::OpError::Denied => Self::Denied,
            ops::OpError::Unsupported | ops::OpError::Canceled | ops::OpError::Unanswered => {
                Self::Unavailable
            }
        }
    }
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, PartialOrd, Ord, be_wasm_schema::Schema)]
#[schema(unfrozen)]
pub struct EditorInstanceId(pub u64);

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, PartialOrd, Ord, be_wasm_schema::Schema)]
#[schema(unfrozen)]
pub struct ScreenId(pub u64);

impl ScreenId {
    const OPENED: u64 = 1 << 63;

    pub const fn opened(index: u64) -> Self {
        Self(Self::OPENED | index)
    }

    pub fn is_opened(self) -> bool {
        self.0 & Self::OPENED != 0
    }
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, PartialOrd, Ord, be_wasm_schema::Schema)]
#[schema(unfrozen)]
pub struct HostWindowId(pub u64);

impl TopBar {
    pub fn shown(self) -> bool {
        matches!(self, Self::Shown)
    }
}

impl MenuEntry {
    /// The entry of `entries` naming the action `id`, at any depth.
    pub fn action<'a>(entries: &'a [MenuEntry], id: &str) -> Option<&'a MenuAction> {
        entries.iter().find_map(|entry| match entry {
            MenuEntry::Action(action) => (action.id == id).then_some(action),
            MenuEntry::Submenu(submenu) => MenuEntry::action(&submenu.entries, id),
            MenuEntry::Separator => None,
        })
    }

    /// Adds to `named` every action `entries` name, at any depth.
    fn names<'a>(entries: &'a [MenuEntry], named: &mut be_lib_stable_hash::HashSet<&'a str>) {
        for entry in entries {
            match entry {
                MenuEntry::Action(action) => {
                    named.insert(&action.id);
                }
                MenuEntry::Submenu(submenu) => MenuEntry::names(&submenu.entries, named),
                MenuEntry::Separator => {}
            }
        }
    }
}

impl ViewState {
    /// Its menu, with the actions that names: what a placer reads of it.
    pub fn of_menu(&self) -> ViewState {
        let mut named = be_lib_stable_hash::HashSet::default();
        MenuEntry::names(&self.menu, &mut named);
        ViewState {
            actions: self
                .actions
                .iter()
                .filter(|action| named.contains(action.id.as_str()))
                .cloned()
                .collect(),
            menu: self.menu.clone(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Description {
    pub tree: accesskit::TreeUpdate,
    /// What nodes of `tree` leave out, which the host holds (`accessibility::Description::kept`).
    pub kept: Vec<accessibility::KeptNode>,
}

/// An accessibility tree as a describer's host holds it, from the updates it was sent: each
/// description sends only what changed, less what the host holds of a node that changed
/// (`accessibility::KeptNode`): its children when they are the same, and a long value that
/// changed in part as its edit. So a keystroke into a long text sends its edit, not the text.
/// The host grafts each onto what it holds (`Graft::update`); one that holds none of it is
/// sent the tree whole by a new `SentTree`.
#[derive(Default)]
pub struct SentTree {
    nodes: be_lib_stable_hash::HashMap<accesskit::NodeId, accesskit::Node>,
    /// The node that last listed each node as a child.
    parents: be_lib_stable_hash::HashMap<accesskit::NodeId, accesskit::NodeId>,
    root: Option<accesskit::NodeId>,
    focus: Option<accesskit::NodeId>,
    /// How many nodes were looked at to see what an update cut off.
    #[cfg(test)]
    looked_at: usize,
}

impl SentTree {
    /// A value shorter than this is sent whole: its edit would save little.
    const LONG_VALUE: usize = 256;

    /// `tree`, an update of the tree (AccessKit's, of what changed, or all of it), less what
    /// the host holds: none when it holds all of it.
    pub fn describe(&mut self, mut tree: accesskit::TreeUpdate) -> Option<Description> {
        let mut changed = self.focus.replace(tree.focus) != Some(tree.focus);
        // Nodes that may be cut off from the root, each with the parent it has if it is.
        let mut cut_off = Vec::new();
        if let Some(described) = &tree.tree {
            let before = self.root.replace(described.root);
            changed |= before != Some(described.root);
            cut_off.extend(before.map(|root| (root, None)));
        }
        let mut kept = Vec::new();
        for (id, node) in std::mem::take(&mut tree.nodes) {
            let held = self.nodes.get(&id);
            if held == Some(&node) {
                continue;
            }
            if held.map(accesskit::Node::children) != Some(node.children()) {
                let before = held.into_iter().flat_map(|held| held.children());
                for child in before {
                    // Listed again below, unless it is gone or another node has it.
                    if self.parents.get(child) == Some(&id) {
                        self.parents.remove(child);
                        cut_off.push((*child, None));
                    }
                }
                for child in node.children() {
                    self.parents.insert(*child, id);
                }
            }
            match held {
                Some(held) => {
                    let (changed, left_out) = Self::left_out(id, held, &node);
                    tree.nodes.push((id, changed));
                    kept.extend(left_out);
                }
                None => tree.nodes.push((id, node.clone())),
            }
            self.nodes.insert(id, node);
        }
        // What an update cuts off from the root the host lets go of, and so does this.
        while let Some((id, parent)) = cut_off.pop() {
            #[cfg(test)]
            {
                self.looked_at += 1;
            }
            if Some(id) == self.root || self.parents.get(&id).copied() != parent {
                continue;
            }
            self.parents.remove(&id);
            if let Some(node) = self.nodes.remove(&id) {
                cut_off.extend(node.children().iter().map(|child| (*child, Some(id))));
            }
        }
        (changed || !tree.nodes.is_empty()).then_some(Description { tree, kept })
    }

    /// All of the tree the host holds, for one that holds none of it.
    pub fn whole(&self) -> Option<Description> {
        let root = self.root?;
        let mut nodes: Vec<_> = self
            .nodes
            .iter()
            .map(|(id, node)| (*id, node.clone()))
            .collect();
        nodes.sort_unstable_by_key(|(id, _)| id.0);
        Some(Description {
            tree: accesskit::TreeUpdate {
                nodes,
                tree: Some(accesskit::Tree::new(root)),
                tree_id: accesskit::TreeId::ROOT,
                focus: self.focus.unwrap_or(root),
            },
            kept: Vec::new(),
        })
    }

    /// `node`, which changed since the host was sent `held`, less what the host holds of it.
    fn left_out(
        id: accesskit::NodeId,
        held: &accesskit::Node,
        node: &accesskit::Node,
    ) -> (accesskit::Node, Option<accessibility::KeptNode>) {
        let mut changed = node.clone();
        let children = !node.children().is_empty() && held.children() == node.children();
        if children {
            changed.clear_children();
        }
        let value = match (held.value(), node.value()) {
            (Some(before), Some(now)) if now.len() >= Self::LONG_VALUE => {
                let splice = accessibility::ValueSplice::between(before, now);
                (splice.inserted.len() < now.len() / 2).then(|| {
                    changed.clear_value();
                    match before == now {
                        true => Vec::new(),
                        false => vec![splice],
                    }
                })
            }
            _ => None,
        };
        let kept = (children || value.is_some()).then(|| accessibility::KeptNode {
            node: id.0,
            children,
            value,
        });
        (changed, kept)
    }
}

impl accessibility::KeptNode {
    /// Puts back into `node`, sent less what its receiver holds, what `held` has of it: its
    /// children, or its value with the edits made. False when the edits do not fit.
    pub fn restore(&self, held: &accesskit::Node, node: &mut accesskit::Node) -> bool {
        if self.children {
            node.set_children(held.children().to_vec());
        }
        if let Some(splices) = &self.value {
            let Some(mut value) = held.value().map(str::to_owned) else {
                return false;
            };
            for splice in splices {
                let Some(edited) = splice.apply(&value) else {
                    return false;
                };
                value = edited;
            }
            node.set_value(value);
        }
        true
    }
}

impl accessibility::ValueSplice {
    /// The edit that turns `old` into `new`: what lies between their common start and end, on
    /// characters.
    pub fn between(old: &str, new: &str) -> Self {
        let mut start = old
            .bytes()
            .zip(new.bytes())
            .take_while(|(a, b)| a == b)
            .count();
        while !old.is_char_boundary(start) || !new.is_char_boundary(start) {
            start -= 1;
        }
        let mut end = old[start..]
            .bytes()
            .rev()
            .zip(new[start..].bytes().rev())
            .take_while(|(a, b)| a == b)
            .count();
        while !old.is_char_boundary(old.len() - end) || !new.is_char_boundary(new.len() - end) {
            end -= 1;
        }
        Self {
            at: start as u64,
            removed: (old.len() - end - start) as u64,
            inserted: new[start..new.len() - end].to_owned(),
        }
    }

    /// `value` with this edit made, or none for one that does not fit it.
    pub fn apply(&self, value: &str) -> Option<String> {
        let at = usize::try_from(self.at).ok()?;
        let end = at.checked_add(usize::try_from(self.removed).ok()?)?;
        if end > value.len() || !value.is_char_boundary(at) || !value.is_char_boundary(end) {
            return None;
        }
        Some(format!(
            "{}{}{}",
            &value[..at],
            self.inserted,
            &value[end..]
        ))
    }
}

impl ScreenLayout {
    pub fn placed(screens: &[ScreenRequest], surface: impl FnMut(ScreenId) -> u32) -> Self {
        let mut surface = surface;
        Self {
            screens: screens
                .iter()
                .filter(|request| {
                    request.metrics.pixel_width > 0 && request.metrics.pixel_height > 0
                })
                .map(|request| ScreenPlacement {
                    screen: request.screen,
                    instance: request.instance,
                    view: request.view,
                    surface: surface(request.screen),
                    width: request.metrics.pixel_width,
                    height: request.metrics.pixel_height,
                    scale_factor: request.metrics.scale_factor,
                    raster: request.metrics.raster,
                })
                .collect(),
        }
    }

    pub fn placement(&self, screen: ScreenId) -> Option<&ScreenPlacement> {
        self.screens
            .iter()
            .find(|placement| placement.screen == screen)
    }

    pub fn is_empty(&self) -> bool {
        self.screens.is_empty()
    }

    pub fn same_placements(&self, other: &Self) -> bool {
        self.screens == other.screens
    }
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, PartialOrd, Ord, be_wasm_schema::Schema)]
#[schema(unfrozen)]
pub struct ChildId(pub u64);

#[derive(
    Clone, Copy, Debug, Default, Hash, PartialEq, Eq, PartialOrd, Ord, be_wasm_schema::Schema,
)]
#[schema(unfrozen)]
pub struct ViewId(pub u64);

impl ViewId {
    pub const MAIN: Self = Self(0);
    const REQUESTED: u64 = 1 << 63;
    pub const PREVIEW: Self = Self(Self::REQUESTED);
    pub const ARTIFACT_SETTINGS: Self = Self(Self::REQUESTED + 1);

    pub const fn display(display: u32) -> Self {
        Self(Self::REQUESTED + 1 + display as u64)
    }

    pub fn is_main(self) -> bool {
        self == Self::MAIN
    }
}

impl ViewPlacement {
    /// Whether views anchored in it (a select's list, a menu) open as views of their own past
    /// its bounds: every view but a preview, which takes no input. An artifact's settings view,
    /// a dialog, is one.
    pub fn anchors(self) -> bool {
        !matches!(self, Self::Parent(ParentView::Preview))
    }

    pub fn reports(self) -> bool {
        !matches!(
            self,
            Self::Parent(ParentView::Preview | ParentView::ArtifactSettings)
        )
    }
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub struct View {
    pub id: ViewId,
    pub placement: ViewPlacement,
}

impl View {
    pub const MAIN: Self = Self::parent(ParentView::Main);
    pub const PREVIEW: Self = Self::parent(ParentView::Preview);
    pub const ARTIFACT_SETTINGS: Self = Self::parent(ParentView::ArtifactSettings);

    pub const fn parent(view: ParentView) -> Self {
        Self {
            id: match view {
                ParentView::Main => ViewId::MAIN,
                ParentView::Preview => ViewId::PREVIEW,
                ParentView::ArtifactSettings => ViewId::ARTIFACT_SETTINGS,
            },
            placement: ViewPlacement::Parent(view),
        }
    }

    pub const fn display(display: u32) -> Self {
        Self {
            id: ViewId::display(display),
            placement: ViewPlacement::Host(HostView::Display(display)),
        }
    }

    pub const fn window(id: ViewId) -> Self {
        Self {
            id,
            placement: ViewPlacement::Host(HostView::Window),
        }
    }

    pub const fn dock(id: ViewId) -> Self {
        Self {
            id,
            placement: ViewPlacement::Dock,
        }
    }

    pub fn requested(id: ViewId) -> Option<Self> {
        match id {
            ViewId::MAIN => Some(Self::MAIN),
            ViewId::PREVIEW => Some(Self::PREVIEW),
            ViewId::ARTIFACT_SETTINGS => Some(Self::ARTIFACT_SETTINGS),
            ViewId(raw) => {
                let display = raw.checked_sub(ViewId::ARTIFACT_SETTINGS.0)?;
                let display = u32::try_from(display).ok().filter(|display| *display > 0)?;
                Some(Self::display(display))
            }
        }
    }

    pub fn is_main(self) -> bool {
        self.id.is_main()
    }

    pub fn is_preview(self) -> bool {
        self.placement == ViewPlacement::Parent(ParentView::Preview)
    }

    pub fn is_window(self) -> bool {
        self.placement == ViewPlacement::Host(HostView::Window)
    }

    pub const fn anchored(id: ViewId) -> Self {
        Self {
            id,
            placement: ViewPlacement::Anchored,
        }
    }

    pub fn is_anchored(self) -> bool {
        self.placement == ViewPlacement::Anchored
    }
}

impl HostTransform {
    pub const IDENTITY: Self = Self {
        origin: Pos2::ZERO,
        scale: Vec2::new(1.0, 1.0),
    };

    pub fn point(self, point: Pos2) -> Pos2 {
        Pos2::new(
            self.origin.x + point.x * self.scale.x,
            self.origin.y + point.y * self.scale.y,
        )
    }

    pub fn rect(self, rect: Rect) -> Rect {
        Rect::from_min_max(self.point(rect.min), self.point(rect.max))
    }

    pub fn inverse_point(self, point: Pos2) -> Pos2 {
        Pos2::new(
            (point.x - self.origin.x) / self.scale.x,
            (point.y - self.origin.y) / self.scale.y,
        )
    }

    pub fn inverse_rect(self, rect: Rect) -> Rect {
        Rect::from_min_max(self.inverse_point(rect.min), self.inverse_point(rect.max))
    }
}

impl HostPanel {
    pub const ALL: [Self; 3] = [Self::BlockStack, Self::Performance, Self::Apps];

    pub fn title(self) -> &'static str {
        match self {
            Self::BlockStack => "Block Stack State",
            Self::Performance => "Performance",
            Self::Apps => "Running Apps",
            Self::Menu => "Menu",
        }
    }
}

impl ChildContent {
    pub fn block_id(&self) -> Option<Uuid> {
        match self {
            Self::Block { block_id, .. } => Some(*block_id),
            Self::Host(_)
            | Self::Window(_)
            | Self::Creation { .. }
            | Self::ArtifactSettings { .. }
            | Self::DockTab(_)
            | Self::Picker { .. }
            | Self::Rename(_)
            | Self::Export { .. } => None,
        }
    }
}

impl ChildPlacements {
    pub fn occluded(&self, index: usize, point: Pos2) -> bool {
        self.occluders
            .iter()
            .filter(|occluder| occluder.after as usize > index)
            .any(|occluder| occluder.rect.contains_half_open(point))
    }
}

impl DockBar {
    /// Whether its body was measured (`size`).
    pub fn measured(&self) -> bool {
        self.size.x > 0.0 && self.size.y > 0.0
    }
}

/// Whether a view of `view` points is one for a bar that is `size` laid out down a side
/// (`vertical`) or across: as thick as it, and no longer.
pub fn is_for_bar(
    view: be_lib_geometry::Vec2,
    size: be_lib_geometry::Vec2,
    vertical: bool,
) -> bool {
    const SLACK: f32 = 1.0;
    let ((across, along), (thick, long)) = match vertical {
        true => ((view.x, view.y), (size.x, size.y)),
        false => ((view.y, view.x), (size.y, size.x)),
    };
    (across - thick).abs() <= SLACK && along <= long + SLACK
}

pub fn is_published(interface: &str) -> bool {
    interface == StandingWatch::INTERFACE
        || interface == ContactsWatch::INTERFACE
        || extension_of(interface).is_some()
}

/// Whether every opening of the watch `open` starts something anew on the host (an input
/// capture), so a new watch is told only what is published after it opens.
pub fn starts_anew(open: ops::MethodId) -> bool {
    open == InputCaptureWatch::OPEN
}

pub use blocks::MetadataEntries;

impl Insets {
    pub fn between(outer: Rect, inner: Rect) -> Self {
        Self {
            left: inner.min.x - outer.min.x,
            top: inner.min.y - outer.min.y,
            right: outer.max.x - inner.max.x,
            bottom: outer.max.y - inner.max.y,
        }
    }

    pub fn inside(self, outer: Rect) -> Rect {
        Rect::from_min_max(
            Pos2::new(outer.min.x + self.left, outer.min.y + self.top),
            Pos2::new(outer.max.x - self.right, outer.max.y - self.bottom),
        )
    }

    /// Those of `outer` around `clear` that lie beside `bounds`, within it: none at a side where
    /// `bounds` stops short of `clear`.
    pub fn beside(outer: Rect, clear: Rect, bounds: Rect) -> Self {
        const MEETS: f32 = 0.5;
        let (around, short) = (Self::between(outer, clear), Self::between(clear, bounds));
        let kept = |around: f32, short: f32| match short.abs() < MEETS {
            true => around,
            false => 0.0,
        };
        Self {
            left: kept(around.left, short.left),
            top: kept(around.top, short.top),
            right: kept(around.right, short.right),
            bottom: kept(around.bottom, short.bottom),
        }
    }
}

impl From<Input> for TimedInput {
    fn from(input: Input) -> Self {
        Self {
            input,
            time_micros: None,
            over: None,
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum DecodeError {
    MalformedPayload,
    LimitExceeded(&'static str),
}

impl fmt::Display for DecodeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{self:?}")
    }
}

impl std::error::Error for DecodeError {}

impl LayoutCommit {
    pub fn validate(&self) -> Result<(), DecodeError> {
        for placements in &self.children {
            let mut covered = 0;
            for occluder in &placements.occluders {
                let after = occluder.after as usize;
                if after > placements.children.len() || after < covered {
                    return Err(DecodeError::MalformedPayload);
                }
                covered = after;
            }
        }
        collection(self.docks.len())?;
        self.docks.iter().try_for_each(DockMessage::validate)
    }
}

impl PresentCommit {
    pub fn validate(&self) -> Result<(), DecodeError> {
        let screens = self.presented.iter().flat_map(|frame| &frame.effects);
        let mut panes = screens
            .flat_map(|screen| &screen.slabs)
            .flat_map(|slab| &slab.panes);
        match panes.all(EffectPane::is_finite) {
            true => Ok(()),
            false => Err(DecodeError::MalformedPayload),
        }
    }
}

impl blocks::embed::Call {
    pub fn validate(&self) -> Result<(), DecodeError> {
        use blocks::embed::Call;
        match self {
            Call::CreateBlock {
                defined, content, ..
            } => {
                metadata(defined)?;
                content.as_ref().map_or(Ok(()), written)
            }
            Call::Act {
                command:
                    BlockCommand::Define {
                        value: Some(value), ..
                    },
                ..
            } => descriptor(value),
            Call::WriteContent { content, .. } => written(content),
            Call::ReplicaSend { frame, .. } => blob(&frame.bytes),
            Call::Act {
                command: BlockCommand::Version(command),
                ..
            } => match command {
                VersionCommand::Finish { description: value }
                | VersionCommand::Switch { branch: value }
                | VersionCommand::CreateBranch { name: value }
                | VersionCommand::Discard { branch: value }
                | VersionCommand::Merge { branch: value }
                | VersionCommand::NewCheckout { branch: value } => string(value),
                VersionCommand::Adopt { .. }
                | VersionCommand::Update
                | VersionCommand::Resolve { .. }
                | VersionCommand::Undo { .. }
                | VersionCommand::Fork
                | VersionCommand::PullUpstream
                | VersionCommand::PushUpstream => Ok(()),
            },
            _ => Ok(()),
        }
    }
}

fn descriptor(data: &[u8]) -> Result<(), DecodeError> {
    if data.len() > MAX_OPAQUE_DESCRIPTOR_BYTES {
        Err(DecodeError::LimitExceeded("artifact settings"))
    } else {
        Ok(())
    }
}

fn metadata(entries: &MetadataEntries) -> Result<(), DecodeError> {
    collection(entries.len())?;
    entries.values().try_for_each(|value| descriptor(value))
}

fn collection(length: usize) -> Result<(), DecodeError> {
    if length > MAX_COLLECTION_ITEMS {
        Err(DecodeError::LimitExceeded("collection"))
    } else {
        Ok(())
    }
}

fn string(value: &str) -> Result<(), DecodeError> {
    if value.len() > MAX_STRING_BYTES {
        Err(DecodeError::LimitExceeded("string"))
    } else {
        Ok(())
    }
}

/// A paste as input: one `Paste`, after as many `PastePiece`s as its data
/// needs to stay within `MAX_TEXT_BYTES` a message; the receiver joins them.
impl DropAction {
    /// The action of a drop of blocks with `modifiers` held, as file managers
    /// pick it: a move, Ctrl or Alt (Option) for a copy, Ctrl+Shift for a
    /// reference.
    pub fn of(modifiers: Modifiers) -> Self {
        match (modifiers.ctrl, modifiers.shift, modifiers.alt) {
            (true, true, _) => Self::Reference,
            (true, false, _) | (false, _, true) => Self::Copy,
            (false, _, false) => Self::Move,
        }
    }
}

pub fn paste_events(item: ClipItem) -> Vec<Input> {
    paste_pieces(item, MAX_TEXT_BYTES)
}

fn paste_pieces(item: ClipItem, limit: usize) -> Vec<Input> {
    let ClipItem { format, data, refs } = item;
    let mut pieces = data
        .chunks(limit)
        .map(|piece| ClipItem::new(format.clone(), piece.to_vec()))
        .collect::<Vec<_>>();
    let mut last = pieces
        .pop()
        .unwrap_or_else(|| ClipItem::new(format, Vec::new()));
    last.refs = refs;
    pieces
        .into_iter()
        .map(Input::PastePiece)
        .chain([Input::Paste(last)])
        .collect()
}

fn written(content: &be_lib_parts::WrittenContent) -> Result<(), DecodeError> {
    blob(&content.bytes)?;
    collection(content.parts.len())
}

fn blob(value: &[u8]) -> Result<(), DecodeError> {
    if value.len() > MAX_BLOB_BYTES {
        Err(DecodeError::LimitExceeded("blob"))
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests;

impl TerminalHostFile {
    /// Whether `name` is one a development build's file may have beside `be`: a plain file
    /// name, which no shell command reads as a path, an option or a quote. The host refuses to
    /// answer any other, and an app to place one.
    pub fn plain_name(name: &str) -> bool {
        !name.is_empty()
            && !name.starts_with(['.', '-'])
            && name
                .chars()
                .all(|character| character.is_ascii_alphanumeric() || "._-".contains(character))
    }
}
