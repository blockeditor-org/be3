pub use accesskit;
use serde::{Deserialize, Serialize};
use std::fmt;

/// What the host and an app share.
pub mod types {
    pub use super::accessibility::Color;
    pub use super::accessibility::DescribedAction;
    pub use super::accessibility::Description;
    pub use be_lib_ui_preferences::types::Preferences;
    pub use be_lib_ui_types::types::Fonts;
    pub use be_lib_ui_types::types::Input;
    pub use be_lib_ui_types::types::KeyChord;
    pub use be_lib_ui_types::types::Modifiers;
    pub use be_lib_ui_types::types::WindowLevel;
    pub use be_lib_ui_types::types::WindowRequests;
    pub use be_sdk_manifest::types::AppIdentity;
    pub use be_sdk_manifest::types::ParentView;
    pub use be_wasm_ops::ids::AccountId;
    pub use be_wasm_ops::ids::BlockId;
    pub use be_wasm_ops::ids::BlockTypeId;
    pub use be_wasm_ops::ids::OrganizationId;
    pub use be_wasm_ops::ids::SurfaceId;
    pub use be_wasm_ops::ids::Uuid;
    use be_wasm_schema::Schema;

    /// What the host's command palette lists: the actions of the instance
    /// and those around it, or blocks to open.
    #[derive(
        Clone,
        Copy,
        Debug,
        Eq,
        Hash,
        Ord,
        PartialEq,
        PartialOrd,
        Schema,
        ::serde::Serialize,
        ::serde::Deserialize,
    )]
    #[schema(unfrozen, closed)]
    pub enum PaletteMode {
        Actions,
        Blocks,
    }

    /// Where a command shows outside its menu.
    #[derive(
        Clone,
        Copy,
        Debug,
        Default,
        Eq,
        Hash,
        Ord,
        PartialEq,
        PartialOrd,
        Schema,
        ::serde::Serialize,
        ::serde::Deserialize,
    )]
    #[schema(unfrozen, closed)]
    pub enum MenuPin {
        #[default]
        None,
        Icon,
        Label,
        Title,
    }

    #[derive(
        Clone,
        Copy,
        Debug,
        Default,
        Eq,
        Hash,
        Ord,
        PartialEq,
        PartialOrd,
        Schema,
        ::serde::Serialize,
        ::serde::Deserialize,
    )]
    #[schema(unfrozen, closed)]
    pub enum MenuCheck {
        #[default]
        None,
        Checkbox(bool),
        Radio(bool),
    }

    /// `glyph` is an icon's name as the icon library names it (Lucide's),
    /// empty for none.
    #[derive(
        Clone, Debug, Default, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize,
    )]
    #[schema(unfrozen)]
    pub struct MenuCommand {
        pub id: String,
        pub label: String,
        pub glyph: String,
        pub enabled: bool,
        pub check: MenuCheck,
        pub shortcut: Option<KeyChord>,
        pub pin: MenuPin,
    }

    /// A submenu's own fields, `glyph` named as `menu-command`'s; its entries
    /// follow it.
    #[derive(
        Clone, Debug, Default, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize,
    )]
    #[schema(unfrozen)]
    pub struct MenuHeading {
        pub id: String,
        pub label: String,
        pub glyph: String,
    }

    #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen, closed)]
    pub enum MenuItemKind {
        Command(MenuCommand),
        Submenu(MenuHeading),
        Separator,
    }

    /// One entry of a menu flattened in order: the entries of a submenu
    /// follow it one level deeper.
    #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct MenuItem {
        pub depth: u32,
        pub kind: MenuItemKind,
    }

    /// An editor an app's manifest declares.
    pub type EditorId = Uuid;

    /// An installation of the host, as the id it keeps across restarts.
    pub type InstallationId = Uuid;

    /// Why one side did not do what the other asked of it: the host, a call an
    /// editor made, or an editor, a call of the host's.
    #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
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
    #[derive(
        Clone,
        Copy,
        Debug,
        Eq,
        Hash,
        Ord,
        PartialEq,
        PartialOrd,
        Schema,
        ::serde::Serialize,
        ::serde::Deserialize,
    )]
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
    #[derive(
        Clone,
        Copy,
        Debug,
        Eq,
        Hash,
        Ord,
        PartialEq,
        PartialOrd,
        Schema,
        ::serde::Serialize,
        ::serde::Deserialize,
    )]
    #[schema(unfrozen, closed)]
    pub enum ViewPlacement {
        Parent(ParentView),
        Dock,
        Host(HostView),
        Anchored,
    }

    /// A picture as rows of rgba pixels, `width * height * 4` bytes.
    #[derive(
        Clone, Debug, Default, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize,
    )]
    #[schema(unfrozen)]
    pub struct Picture {
        pub width: u32,
        pub height: u32,
        pub rgba: Vec<u8>,
    }

    /// A child's ask for its tab's menu.
    #[derive(Clone, Copy, Debug, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct MenuAsk {
        /// Counts up each time the child asks, so a placer tells a new ask
        /// from the one it already answered.
        pub asked: u64,
        /// Where to open the menu, in the child's points.
        pub at: be_lib_geometry::Pos2,
    }

    #[derive(
        Clone,
        Copy,
        Debug,
        Eq,
        Hash,
        Ord,
        PartialEq,
        PartialOrd,
        Schema,
        ::serde::Serialize,
        ::serde::Deserialize,
    )]
    #[schema(unfrozen, closed)]
    pub enum SurfaceSupport {
        None,
        Texture,
    }

    /// The format a host asks an app's surfaces to be: a canvas format, never sRGB. An app
    /// writes sRGB-encoded values into it (beui's renderers encode themselves), and the host
    /// composites them unchanged.
    #[derive(
        Clone,
        Copy,
        Debug,
        Eq,
        Hash,
        Ord,
        PartialEq,
        PartialOrd,
        Schema,
        ::serde::Serialize,
        ::serde::Deserialize,
    )]
    #[schema(unfrozen, closed)]
    pub enum SurfaceFormat {
        Rgba8Unorm,
        Bgra8Unorm,
    }

    #[derive(
        Clone,
        Copy,
        Debug,
        Eq,
        Hash,
        Ord,
        PartialEq,
        PartialOrd,
        Schema,
        ::serde::Serialize,
        ::serde::Deserialize,
    )]
    #[schema(unfrozen)]
    pub struct SurfaceSpec {
        pub format: SurfaceFormat,
        pub render: bool,
    }

    #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct Hello {
        pub app: AppIdentity,
        pub surface: SurfaceSupport,
    }

    #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct HelloAccepted {
        pub host_name: String,
        pub surface: Option<SurfaceSpec>,
        pub preferences: Preferences,
    }

    #[derive(
        Clone,
        Copy,
        Debug,
        Default,
        Eq,
        Hash,
        Ord,
        PartialEq,
        PartialOrd,
        Schema,
        ::serde::Serialize,
        ::serde::Deserialize,
    )]
    #[schema(unfrozen, closed)]
    pub enum FrameChrome {
        #[default]
        None,
        Drawn,
    }

    #[derive(
        Clone,
        Copy,
        Debug,
        Default,
        Eq,
        Hash,
        Ord,
        PartialEq,
        PartialOrd,
        Schema,
        ::serde::Serialize,
        ::serde::Deserialize,
    )]
    #[schema(unfrozen, closed)]
    pub enum TopBar {
        #[default]
        Hidden,
        Shown,
    }

    /// How a frame shown as a dialog is laid out. The editor draws the
    /// dialog's whole inside, its title, content and actions, with nothing of
    /// the host's around it but the card or sheet.
    #[derive(
        Clone, Copy, Debug, Default, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize,
    )]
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

    #[derive(
        Clone, Copy, Debug, Default, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize,
    )]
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
        /// Laid out as on a phone: set by the host on every frame from what the shell says of
        /// itself (`set-phone-layout`), so every editor, placed or joined, agrees.
        pub phone: bool,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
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
    #[derive(Clone, Debug, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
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
        /// For an editor that pans and zooms through its host's camera, the
        /// part of its world it shows and at what scale, which it lays its
        /// views out against: on its views' requests, so the view and the
        /// frame content it is drawn in come in one call. Every request of
        /// one editor carries the same; of two that differ the first wins.
        /// `none` where the host keeps no camera of it, and after a view,
        /// `none` keeps the last one.
        pub view_frame: Option<ViewFrame>,
    }

    /// Maps a view's logical points to the host window's (host
    /// coordinates): `host = origin + point * scale`, per axis.
    #[derive(Clone, Copy, Debug, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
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
    #[derive(Clone, Copy, Debug, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct AnchorSpace {
        pub to_host: HostTransform,
        pub bounds: be_lib_geometry::Rect,
    }

    #[derive(
        Clone,
        Copy,
        Debug,
        Eq,
        Hash,
        Ord,
        PartialEq,
        PartialOrd,
        Schema,
        ::serde::Serialize,
        ::serde::Deserialize,
    )]
    #[schema(unfrozen)]
    pub struct ScreenPlacement {
        pub screen: crate::ScreenId,
        pub instance: crate::EditorInstanceId,
        pub view: crate::ViewId,
        pub surface: SurfaceId,
        pub width: u32,
        pub height: u32,
        pub scale_factor_millis: u32,
        pub raster_millis: u32,
    }

    #[derive(
        Clone, Debug, Default, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize,
    )]
    #[schema(unfrozen)]
    pub struct ScreenLayout {
        pub screens: Vec<ScreenPlacement>,
    }

    /// `over` names another screen of the app the pointer is over while a
    /// press made in this screen holds it; the event's position is then in that
    /// screen's coordinates. While a press holds it and the pointer is over none
    /// of the app's screens, the host sends `pointer-left` and goes on with
    /// positions in this screen's coordinates.
    #[derive(Clone, Debug, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct TimedInput {
        pub input: Input,
        pub time_micros: Option<u64>,
        pub over: Option<crate::ScreenId>,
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
    #[derive(Clone, Debug, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct InputBatch {
        pub screen: crate::ScreenId,
        pub events: Vec<TimedInput>,
        pub every_sample: bool,
        pub dismissed: Vec<crate::ViewId>,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct ViewSize {
        pub screen: crate::ScreenId,
        pub logical: be_lib_geometry::Vec2,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct PressClaim {
        pub modifiers: Modifiers,
        pub rect: be_lib_geometry::Rect,
    }

    /// A panel of the host's own that an editor can show or place.
    #[derive(
        Clone,
        Copy,
        Debug,
        Eq,
        Hash,
        Ord,
        PartialEq,
        PartialOrd,
        Schema,
        ::serde::Serialize,
        ::serde::Deserialize,
    )]
    #[schema(unfrozen, closed)]
    pub enum HostPanel {
        BlockStack,
        Performance,
        Apps,
        /// The host's menu, which an editor places in a view it anchored to
        /// its menu button.
        Menu,
    }

    #[derive(
        Clone,
        Copy,
        Debug,
        Default,
        Eq,
        Hash,
        Ord,
        PartialEq,
        PartialOrd,
        Schema,
        ::serde::Serialize,
        ::serde::Deserialize,
    )]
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

    #[derive(
        Clone,
        Copy,
        Debug,
        Default,
        Eq,
        Hash,
        Ord,
        PartialEq,
        PartialOrd,
        Schema,
        ::serde::Serialize,
        ::serde::Deserialize,
    )]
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
        /// over the child replays that press in it.
        Active,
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
    /// from (empty for the exporter's own defaults; guides/apps/editor.md,
    /// "Exporting").
    #[derive(
        Clone,
        Debug,
        Eq,
        Hash,
        Ord,
        PartialEq,
        PartialOrd,
        Schema,
        ::serde::Serialize,
        ::serde::Deserialize,
    )]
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
    #[derive(
        Clone,
        Copy,
        Debug,
        Eq,
        Hash,
        Ord,
        PartialEq,
        PartialOrd,
        Schema,
        ::serde::Serialize,
        ::serde::Deserialize,
    )]
    #[schema(unfrozen, closed)]
    pub enum BlockLocation {
        Root,
        Detached,
        Block(BlockId),
        Unfiled,
    }

    /// Which blocks a pick offers: of these types (any when empty), never the
    /// excluded ones, with templates to make new ones from or not, and placed
    /// in `place` once chosen.
    #[derive(
        Clone,
        Debug,
        Default,
        Eq,
        Hash,
        Ord,
        PartialEq,
        PartialOrd,
        Schema,
        ::serde::Serialize,
        ::serde::Deserialize,
    )]
    #[schema(unfrozen)]
    pub struct BlockFilter {
        pub name: String,
        pub block_types: Vec<BlockTypeId>,
        pub excluded: Vec<BlockId>,
        pub templates: bool,
        pub place: Option<BlockLocation>,
    }

    /// A block chosen in a pick, and whether it was linked or placed. `named`
    /// is set when the block has its name already (linked, or imported from a
    /// file), so the editor that asked does not start renaming it.
    #[derive(
        Clone,
        Copy,
        Debug,
        Eq,
        Hash,
        Ord,
        PartialEq,
        PartialOrd,
        Schema,
        ::serde::Serialize,
        ::serde::Deserialize,
    )]
    #[schema(unfrozen)]
    pub struct PickedBlock {
        pub block_id: BlockId,
        pub block_type: BlockTypeId,
        pub linked: bool,
        pub named: bool,
        pub placed: bool,
    }

    /// What a pick answers: the block chosen, or none when the user cancelled.
    pub type BlockPick = Result<Option<PickedBlock>, Failure>;

    /// What a child an editor placed shows.
    #[derive(
        Clone,
        Debug,
        Eq,
        Hash,
        Ord,
        PartialEq,
        PartialOrd,
        Schema,
        ::serde::Serialize,
        ::serde::Deserialize,
    )]
    #[schema(unfrozen, closed)]
    pub enum ChildContent {
        Block {
            block_id: BlockId,
            block_type: BlockTypeId,
            view_block: Option<BlockId>,
            editor: Option<EditorId>,
        },
        WebView(crate::WebViewId),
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
            parent: BlockLocation,
        },
        /// A form renaming a block: the host runs it in the editor whose
        /// manifest accepts `rename` (opened with `opening-kind.rename`), which an
        /// editor places in a view it anchored. The form says it is done with
        /// `close-dialog`, which arrives as the child's `child-status.dialog`.
        Rename(BlockId),
        Export {
            block_id: BlockId,
            request: ExportRequest,
        },
    }

    #[derive(Clone, Debug, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct ChildPlacement {
        pub child: crate::ChildId,
        pub content: ChildContent,
        pub rect: be_lib_geometry::Rect,
        pub clip: be_lib_geometry::Rect,
        pub own_frame: bool,
        pub top_bar: TopBar,
        /// The radius, in the view's points, the host rounds the child's
        /// corners by: it shows the child clipped to its rect with those
        /// corners rounded, as the editor rounds the hole it cuts for it.
        pub corner_radius: f32,
        pub layer: ChildLayer,
        pub mode: ChildMode,
        pub intrinsic: Option<be_lib_geometry::Vec2>,
        /// Places the child sized to its content, taking at most this much
        /// room in the view's points: the host asks the child's view for this
        /// room, the child takes the smaller of it and its content and says
        /// how much it took, and the host shows it from `rect`'s top-left,
        /// clipped to `rect`.
        pub fit: Option<be_lib_geometry::Vec2>,
        pub rotation: f32,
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
    }

    /// A rectangle that hides the children placed before it.
    #[derive(Clone, Copy, Debug, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct Occluder {
        pub after: u32,
        pub rect: be_lib_geometry::Rect,
    }

    /// The children an instance placed in a view.
    #[derive(Clone, Debug, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct ChildPlacements {
        pub instance: crate::EditorInstanceId,
        pub view: crate::ViewId,
        pub children: Vec<ChildPlacement>,
        pub occluders: Vec<Occluder>,
    }

    /// A dimming scrim of one of a view's overlays, for the host to draw.
    #[derive(Clone, Copy, Debug, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct Scrim {
        pub rect: be_lib_geometry::Rect,
        pub color: Color,
        /// The radius of its corners, matching what it dims.
        pub radius: f32,
    }

    /// How far a rectangle sits inside a view, from each of its edges.
    #[derive(
        Clone, Copy, Debug, Default, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize,
    )]
    #[schema(unfrozen)]
    pub struct Insets {
        pub left: f32,
        pub top: f32,
        pub right: f32,
        pub bottom: f32,
    }

    /// An edge of an anchor space's bounds.
    #[derive(
        Clone,
        Copy,
        Debug,
        Eq,
        Hash,
        Ord,
        PartialEq,
        PartialOrd,
        Schema,
        ::serde::Serialize,
        ::serde::Deserialize,
    )]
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
    #[derive(Clone, Copy, Debug, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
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
    #[derive(Clone, Copy, Debug, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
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
    #[derive(Clone, Copy, Debug, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct ViewFrame {
        pub view: be_lib_geometry::Rect,
        pub scale: f32,
    }

    #[derive(Clone, Debug, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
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
        /// The parts of `floating` the overlays paint, which the host draws
        /// above the view's children: their content, with the view's clear
        /// color erased under it, so only what the overlays and the view
        /// draw there shows over the children and windows. A scrim is never
        /// painted into the view's surface: a clear one only blocks
        /// input, and the host draws each one that dims (`scrims`) over the
        /// view's children and under the content, so the children show
        /// dimmed through it.
        pub floating_painted: Vec<be_lib_geometry::Rect>,
        /// The parts of `floating` that are marks over the view's own
        /// children (a dock splitter reaching over them), not overlays, and
        /// of `floating-painted`, `marks-painted`. The host keeps the
        /// windows the view opens above the marks, for drawing and input,
        /// and only the overlays above those windows.
        pub marks: Vec<be_lib_geometry::Rect>,
        pub marks_painted: Vec<be_lib_geometry::Rect>,
        pub scrims: Vec<Scrim>,
        pub drawing: Vec<be_lib_geometry::Rect>,
        pub claims: Vec<PressClaim>,
        /// Only while the host asks the app to `describe`.
        pub description: Option<Description>,
        /// The actions the view offers (`described-action`), sent whenever
        /// the list or a field of it changed, whether or not the host asks
        /// the app to describe; `none` when they did not change since the
        /// view's last report.
        pub actions: Option<Vec<DescribedAction>>,
        /// Set on the report of a screen the app opened for a view it
        /// anchored: how that view hangs, which every report of it repeats.
        /// The view closes when the app's layout no longer lists its
        /// screen.
        pub anchored: Option<AnchoredPlacement>,
        /// Where the windows the app opens from this view are kept, as
        /// insets from the view's edges: the view less the bars it keeps
        /// along them. The host keeps each window it shows for the app
        /// wholly inside the work area of the display the window is on,
        /// on the edges where that area is inset. `none` when the view
        /// keeps no such area.
        pub work_area: Option<Insets>,
        /// The opaque color the view is cleared to, when it is opaque: the
        /// host fills the view's rect with it under the view's children, so
        /// space the view leaves for a child shows it, never what is behind
        /// the view, until the child draws there or after it is gone. `none`
        /// for a view that shows what is behind it (a child placed over a
        /// canvas, a bar, a translucent window).
        pub backdrop: Option<Color>,
        /// The view the editor was handed when it laid this frame out
        /// (`screen-request.view-frame`), for a view showing its content:
        /// a placer whose host keeps its camera elsewhere (a root) maps the
        /// children it places that follow its view
        /// (`child-placement.follows-view`) from it to the view it hands the
        /// editor next, and knows when a view it handed has been laid out.
        pub laid_view: Option<ViewFrame>,
    }

    #[derive(Clone, Debug, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct ScreenWindow {
        pub screen: crate::ScreenId,
        pub window: WindowRequests,
    }

    #[derive(
        Clone,
        Copy,
        Debug,
        Eq,
        Hash,
        Ord,
        PartialEq,
        PartialOrd,
        Schema,
        ::serde::Serialize,
        ::serde::Deserialize,
    )]
    #[schema(unfrozen)]
    pub struct SurfaceRect {
        pub x: u32,
        pub y: u32,
        pub width: u32,
        pub height: u32,
    }

    #[derive(
        Clone,
        Copy,
        Debug,
        Eq,
        Hash,
        Ord,
        PartialEq,
        PartialOrd,
        Schema,
        ::serde::Serialize,
        ::serde::Deserialize,
    )]
    #[schema(unfrozen)]
    pub struct ScreenDamage {
        pub screen: crate::ScreenId,
        pub rect: SurfaceRect,
    }

    /// `painted` is the placement each surface the frame painted was painted
    /// at: its size and raster are those of the texture now on that surface,
    /// which the host shows at that size whatever size the layout has asked for
    /// since, so a layout that lands before the present of its size never
    /// stretches the last one.
    #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct PresentedFrame {
        pub sequence: u64,
        pub damage: Vec<ScreenDamage>,
        pub painted: Vec<ScreenPlacement>,
        /// The screens of `painted` whose view still waited for something it
        /// shows (its content, a child's picture) when painted: a host taking
        /// a picture of a view to keep (a thumbnail) waits for a frame that
        /// does not list it.
        pub loading: Vec<crate::ScreenId>,
    }

    /// A view of the app: an instance and one of its views.
    #[derive(
        Clone,
        Copy,
        Debug,
        Eq,
        Hash,
        Ord,
        PartialEq,
        PartialOrd,
        Schema,
        ::serde::Serialize,
        ::serde::Deserialize,
    )]
    #[schema(unfrozen)]
    pub struct ViewRef {
        pub instance: crate::EditorInstanceId,
        pub view: crate::ViewId,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct WindowOver {
        pub view: ViewRef,
        pub at: be_lib_geometry::Pos2,
    }

    /// Where a window opens: at the pointer, with its corner at `at` in a
    /// view's points, or where a `host-place` the host gave says.
    #[derive(Clone, Debug, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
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
    #[derive(Clone, Debug, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct WindowOpen {
        pub view: crate::ViewId,
        pub screen: crate::ScreenId,
        pub opener: ViewRef,
        pub placement: WindowPlacement,
        pub size: be_lib_geometry::Vec2,
        pub level: WindowLevel,
    }

    #[derive(
        Clone,
        Copy,
        Debug,
        Eq,
        Hash,
        Ord,
        PartialEq,
        PartialOrd,
        Schema,
        ::serde::Serialize,
        ::serde::Deserialize,
    )]
    #[schema(unfrozen, closed)]
    pub enum WindowEdge {
        Top,
        Bottom,
        Left,
        Right,
        TopLeft,
        TopRight,
        BottomLeft,
        BottomRight,
    }

    #[derive(
        Clone,
        Copy,
        Debug,
        Eq,
        Hash,
        Ord,
        PartialEq,
        PartialOrd,
        Schema,
        ::serde::Serialize,
        ::serde::Deserialize,
    )]
    #[schema(unfrozen)]
    pub struct WindowResizeBegin {
        pub view: crate::ViewId,
        pub edge: WindowEdge,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct WindowResize {
        pub view: crate::ViewId,
        pub size: be_lib_geometry::Vec2,
    }

    /// Moves an open window, keeping its size, to where `placement` says, as
    /// `open` would have put it there.
    #[derive(Clone, Debug, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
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
    #[derive(Clone, Debug, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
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
    #[derive(Clone, Debug, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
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
    }

    /// What a frame painted, once it is painted: the answer to `draw`, with
    /// the serial of the layout commit it painted.
    #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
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

    #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct OpenBlock {
        pub block_id: BlockId,
        pub block_type: BlockTypeId,
        pub view_block: Option<BlockId>,
        pub editable: bool,
        /// The origin of the web page the host runs in (`https://be3.example`),
        /// empty where the host is not a web page. On the web `fetch` is the
        /// browser's, so a server answers only if its CORS allows this origin.
        pub page_origin: String,
        /// The host draws the command palette, listing the actions every
        /// instance describes: the editor's frame keeps none of its own and
        /// asks the host for it with `shell-message.open-palette`.
        pub host_palette: bool,
    }

    #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct OpenCreation {
        pub template: String,
    }

    #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct OpenArtifact {
        pub block_id: BlockId,
        pub block_type: BlockTypeId,
        /// The block the artifact is made from.
        pub source: BlockId,
        /// The exporter of the source's editor that makes it.
        pub exporter: String,
        pub data: Vec<u8>,
    }

    /// The Export dialog of a block another editor placed as a child
    /// (`child-content.export`), in the app of the block's editor.
    #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct OpenExport {
        pub block_id: BlockId,
        pub block_type: BlockTypeId,
        pub request: ExportRequest,
    }

    /// A picker another editor placed as a child, which answers with
    /// `shell-message.picked`.
    #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct OpenPicker {
        pub filter: BlockFilter,
        pub parent: BlockLocation,
        /// Placed in a view attached to an edge: the picker draws itself as
        /// a sheet, laid out for touch.
        pub sheet: bool,
    }

    /// A form renaming a block another editor placed as a child
    /// (`child-content.rename`).
    #[derive(
        Clone,
        Copy,
        Debug,
        Eq,
        Hash,
        Ord,
        PartialEq,
        PartialOrd,
        Schema,
        ::serde::Serialize,
        ::serde::Deserialize,
    )]
    #[schema(unfrozen)]
    pub struct OpenRename {
        pub block_id: BlockId,
        /// Placed in a view attached to an edge: the form draws itself as a
        /// sheet.
        pub sheet: bool,
    }

    /// A host component opening on a block (the manifest's `hosts`): no frame,
    /// no view and no input, attached to the block's replica as an editor is.
    /// Host services that need a person or a screen (a picker, a dialog, a
    /// web view, the clipboard) refuse it, and it gets no gpu.
    #[derive(
        Clone,
        Copy,
        Debug,
        Eq,
        Hash,
        Ord,
        PartialEq,
        PartialOrd,
        Schema,
        ::serde::Serialize,
        ::serde::Deserialize,
    )]
    #[schema(unfrozen)]
    pub struct OpenHost {
        pub block_id: BlockId,
        pub block_type: BlockTypeId,
        pub editable: bool,
    }

    /// An editor opening on a block its account may only join
    /// (`access-level.join`; guides/blocks/hosted.md, "Hosting"): it is given no
    /// content, only the block's host channel (`editor-event.channel`,
    /// `block-command.tell-host`). An editor open on a block whose access
    /// falls to Join, or rises from it, is closed and opened again as the
    /// other kind.
    #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct OpenJoin {
        pub block_id: BlockId,
        pub block_type: BlockTypeId,
        pub page_origin: String,
        pub host_palette: bool,
    }

    /// How an editor instance opens: on a block, as a creation dialog, on an
    /// artifact's settings, as a picker, as a form renaming a block, as the
    /// Export dialog of a block, as a host
    /// component, which has no frame, or on a block it may only join.
    #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen, closed)]
    pub enum OpeningKind {
        Block(OpenBlock),
        Creation(OpenCreation),
        Artifact(OpenArtifact),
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
    #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct Opening {
        pub instance: crate::EditorInstanceId,
        pub editor: EditorId,
        pub account_id: AccountId,
        pub organization_id: OrganizationId,
        pub client_id: InstallationId,
        /// Whether editors offer sharing at all (Share, and the access a block
        /// is viewed at): false for a local account, which has no server to
        /// share through (guides/hosting.md, Local accounts). Whether the
        /// account may share a given block is its access, apart from this. It
        /// holds for the instance's life, as the account it opens for does.
        pub offers_share: bool,
        pub kind: OpeningKind,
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
    #[derive(
        Clone,
        Debug,
        Eq,
        Hash,
        Ord,
        PartialEq,
        PartialOrd,
        Schema,
        ::serde::Serialize,
        ::serde::Deserialize,
    )]
    #[schema(unfrozen)]
    pub struct DockTabPath {
        pub via: Vec<crate::ChildId>,
        pub tab: u64,
    }

    /// `horizontal` puts the halves side by side, the first on the left.
    #[derive(
        Clone,
        Copy,
        Debug,
        Eq,
        Hash,
        Ord,
        PartialEq,
        PartialOrd,
        Schema,
        ::serde::Serialize,
        ::serde::Deserialize,
    )]
    #[schema(unfrozen, closed)]
    pub enum DockDirection {
        Horizontal,
        Vertical,
    }

    /// How a split divides its length: `fraction` gives the first half a
    /// share from 0 to 1; `first` and `second` fix that half's width (or
    /// height) in points, which it keeps when the dock is resized, the other
    /// half taking the rest. Dragging the splitter changes the share or the
    /// points, never which of the three it is.
    #[derive(Clone, Copy, Debug, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen, closed)]
    pub enum DockSplitSize {
        Fraction(f32),
        First(f32),
        Second(f32),
    }

    /// Two halves, which follow it one level deeper, first then second.
    #[derive(Clone, Debug, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct DockSplit {
        pub key: String,
        pub direction: DockDirection,
        pub size: DockSplitSize,
    }

    /// A pane of tabs, whose entries (tabs and groups) follow it one level
    /// deeper. `active` indexes the entries; `none` in a declaration keeps
    /// what the holder shows. `area` is the locked area the pane belongs to,
    /// whose tabs stay in it: in a declaration the pane's own key, which
    /// locks it; in a layout also a pane split off a locked one. `empty`, in
    /// a declaration, names a body that is no tab of the tree: the view its
    /// owner draws in the pane while the pane holds no tab. A
    /// `bare` pane shows its one tab with no tab bar and takes no other. A
    /// `hide-empty-bar` pane draws no bar while it holds no tab.
    #[derive(Clone, Debug, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct DockPane {
        pub key: String,
        pub active: Option<u32>,
        pub vertical: bool,
        pub icons_only: bool,
        pub sidebar: f32,
        pub keep: bool,
        pub area: Option<String>,
        pub empty: Option<DockTabPath>,
        pub bare: bool,
        pub hide_empty_bar: bool,
    }

    /// A group of tabs shown as one entry of a pane, whose root (a split or
    /// a pane) follows it one level deeper. A `pinned` group's tabs stay in
    /// it. `child` says the host spliced a docked child's declaration in as
    /// the group; an app declares none of its own.
    #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct DockGroup {
        pub key: String,
        pub pinned: bool,
        pub child: Option<crate::ChildId>,
        /// What the group is called in its pane's bar: for a child's dock spliced in place of
        /// a tab, that tab's title. Empty names it after the tabs inside.
        pub title: String,
    }

    /// A floating window of the dock, in the points of the view that
    /// declares it; its root, if any, follows it one level deeper. `placed`
    /// is, for a window the host shows on its own, the `host-place` it last
    /// reported: where it was put, which `rect` may not be while the host
    /// keeps the window on smaller displays, and where it opens again.
    /// `hidden` opens the window hidden and unfocused the first time it is
    /// added, as a hidden window keeps its place and shows when one of its
    /// tabs is shown; a window already there keeps its state.
    #[derive(Clone, Debug, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct DockWindow {
        pub key: String,
        pub rect: be_lib_geometry::Rect,
        pub placed: Option<String>,
        pub hidden: bool,
    }

    #[derive(Clone, Debug, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen, closed)]
    pub enum DockItemKind {
        Split(DockSplit),
        Pane(DockPane),
        Tab(DockTabPath),
        Group(DockGroup),
        Window(DockWindow),
    }

    /// One node of a dock tree flattened in order, its children following
    /// it one level deeper.
    #[derive(Clone, Debug, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct DockItem {
        pub depth: u32,
        pub kind: DockItemKind,
    }

    /// A dock's tree: at depth 0, at most one split or pane (the main area)
    /// and the floating windows. A declaration names every key; a layout
    /// leaves a key empty for a node the user made.
    #[derive(Clone, Debug, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct DockTree {
        pub items: Vec<DockItem>,
        pub focus: Option<DockTabPath>,
    }

    /// How a declared tab looks. `key` names it for good, across runs, in
    /// the declaring instance: what a layout is saved under, which the host
    /// prefixes when it splices. `glyph` is a glyph of the host's icon font,
    /// as a menu's, or empty.
    #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct DockTab {
        pub tab: DockTabPath,
        pub key: String,
        pub title: String,
        pub glyph: String,
        pub closable: bool,
        /// Whether Back closes the tab when it was opened from the tab Back
        /// returns to. False for a tab whose closing can lose work, such as
        /// a program's window: Back then returns from it and leaves it open.
        pub back_closes: bool,
        /// What is unread in the tab's block, which the tab shows beside its
        /// title as a badge; zero shows none.
        pub unread: u32,
        /// The menu of the tab's view (`shell-message.menu` of that view), which the
        /// root shows on the tab's bar. The host fills it in as it splices a
        /// declaration; a declaring instance leaves it empty. A pick reaches
        /// the owner as its `menu-pick` of that view.
        pub menu: Vec<MenuItem>,
    }

    /// A dialog of the dock, which the root presents as it presents its own,
    /// over `parent` (a tab of the tree or another dialog): a window, modal
    /// when `modal`. A popover-style dialog (a card pointing at a control or
    /// a tab) is no dock dialog: its owner draws it as an anchored view of
    /// its own. Its body is the owner's view `tab`, which is no tab of
    /// the tree; closing it reaches the owner as a `close` of `tab`.
    #[derive(Clone, Debug, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct DockDialog {
        pub tab: DockTabPath,
        pub parent: DockTabPath,
        pub title: String,
        pub glyph: String,
        pub size: be_lib_geometry::Vec2,
        pub modal: bool,
        pub dismiss_on_outside_press: bool,
        pub closable: bool,
    }

    /// An edge of a pane's body.
    #[derive(
        Clone,
        Copy,
        Debug,
        Eq,
        Hash,
        Ord,
        PartialEq,
        PartialOrd,
        Schema,
        ::serde::Serialize,
        ::serde::Deserialize,
    )]
    #[schema(unfrozen, closed)]
    pub enum DockEdge {
        Top,
        Bottom,
        Left,
        Right,
    }

    /// A bar popped out into a window of the dock, its top-left corner at
    /// `origin` in the points of the root's dock, laid out as if along `edge`.
    #[derive(Clone, Copy, Debug, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct DockBarWindow {
        pub edge: DockEdge,
        pub origin: be_lib_geometry::Pos2,
    }

    /// Where along its edge a bar sits: at the edge's start (its
    /// left, or its top), its centre or its end.
    #[derive(
        Clone,
        Copy,
        Debug,
        Eq,
        Hash,
        Ord,
        PartialEq,
        PartialOrd,
        Schema,
        ::serde::Serialize,
        ::serde::Deserialize,
    )]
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
    #[derive(
        Clone,
        Copy,
        Debug,
        Eq,
        Hash,
        Ord,
        PartialEq,
        PartialOrd,
        Schema,
        ::serde::Serialize,
        ::serde::Deserialize,
    )]
    #[schema(unfrozen)]
    pub struct DockBarEdge {
        pub edge: DockEdge,
        pub align: DockAlign,
    }

    /// Where a bar sits: floating `over` an edge of its owner's body, in the
    /// band `beside` the body inside its pane along that edge, which every
    /// bar docked there shares, or in a window.
    #[derive(Clone, Copy, Debug, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen, closed)]
    pub enum DockBarPlacement {
        Over(DockBarEdge),
        Beside(DockBarEdge),
        Window(DockBarWindow),
    }

    /// A bar of the dock: an entry that belongs to the tab `owner` and shows
    /// while it does, or, with no `owner`, to the declaring dock itself,
    /// showing whichever tab is shown and wrapping the whole dock (a docked
    /// dock's own bars, which the root gives the tab that hosts it, so they
    /// wrap its group's first pane), at `placement` (in a declaration the one
    /// it starts at).
    /// Its body is the owner's view `tab`, which is no tab of
    /// the tree, laid out along its placement's edge; `size` is that body's
    /// size as its owner last laid it out, which the root gives it. `key`
    /// names it for good, as a tab's does. `kind` says which bars are the
    /// same bar of different tabs: the declaring editor's block type and the
    /// bar's own key (`{block type}/{key}`), which the host passes on
    /// unchanged. The root places every bar of one kind the same way and
    /// shows the popped-out ones in one window. `pane`, as in
    /// `dock-placed-bar`, is the pane it starts on.
    #[derive(Clone, Debug, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct DockBar {
        pub tab: DockTabPath,
        pub key: String,
        pub kind: String,
        pub owner: Option<DockTabPath>,
        pub placement: DockBarPlacement,
        pub size: be_lib_geometry::Vec2,
        pub pane: Option<DockTabPath>,
    }

    /// The dock a view declares, which its holder shows in place of the
    /// tab the view's instance was placed in, as a pinned group. Every tab
    /// of the tree is described in `tabs`, and only those. An app declares
    /// only its own tabs; the root hears declarations the host spliced.
    #[derive(Clone, Debug, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct DockDeclaration {
        pub tree: DockTree,
        pub tabs: Vec<DockTab>,
        pub dialogs: Vec<DockDialog>,
        pub bars: Vec<DockBar>,
    }

    /// Where a tab moved out of its area belongs: a locked area, by its
    /// key, or a pinned group, by its key.
    #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen, closed)]
    pub enum DockPlace {
        Area(String),
        Group(String),
    }

    #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct DockHome {
        pub tab: DockTabPath,
        pub place: DockPlace,
    }

    /// Where a bar of the layout sits now; `owner` as in `dock-bar`.
    /// A `hidden` bar takes no room and is not drawn until it is shown
    /// again. A bar of a tab hosting a joined dock shows on the pane of
    /// that dock holding the tab `pane`, else on its first pane.
    #[derive(Clone, Debug, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct DockPlacedBar {
        pub bar: DockTabPath,
        pub owner: Option<DockTabPath>,
        pub placement: DockBarPlacement,
        pub hidden: bool,
        pub pane: Option<DockTabPath>,
    }

    /// A pane of the root's outside the declaration's group, by its key, and
    /// the index among its entries.
    #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct DockOutsidePane {
        pub key: String,
        pub index: u32,
    }

    #[derive(Clone, Debug, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen, closed)]
    pub enum DockOutsidePlace {
        Pane(DockOutsidePane),
        /// A floating window of its own, in the points of the root's dock.
        Window(be_lib_geometry::Rect),
    }

    /// A tab of the layout the user moved out of the declaration's group,
    /// and where it went, so a `restore` moves it back there.
    #[derive(Clone, Debug, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct DockOutside {
        pub tab: DockTabPath,
        pub place: DockOutsidePlace,
    }

    /// A dock as its holder holds it, which it hands back to `restore`.
    /// `unlocked` names the areas and pinned groups the user unlocked: their
    /// tabs may leave and, for an area, other tabs may come in.
    /// `auto-hidden` names the edges whose band of the dock's own bars hides
    /// until it is revealed, where the dock offers that.
    #[derive(Clone, Debug, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct DockLayout {
        pub tree: DockTree,
        pub homes: Vec<DockHome>,
        pub bars: Vec<DockPlacedBar>,
        pub outside: Vec<DockOutside>,
        pub unlocked: Vec<DockPlace>,
        pub compact: Vec<DockCompact>,
        pub auto_hidden: Vec<DockEdge>,
    }

    /// How a compact dock arranges a tree with a bare stage pane, by the
    /// stage's tab: the gathered pane of the tree's other tabs shows
    /// `shown`, takes `portrait` points below the stage or `landscape`
    /// points beside it once the user drags its splitter, and is `folded`
    /// to its tab strip.
    #[derive(Clone, Debug, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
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
    #[derive(
        Clone,
        Copy,
        Debug,
        Eq,
        Hash,
        Ord,
        PartialEq,
        PartialOrd,
        Schema,
        ::serde::Serialize,
        ::serde::Deserialize,
    )]
    #[schema(unfrozen, closed)]
    pub enum DockMode {
        Tiled,
        Compact,
        Stacked,
    }

    /// What the root shows of a docked dock, in the declaring instance's own
    /// paths and keys. `layout` is the declaration's group as it now is;
    /// `tabs` every declared tab it holds, in the group or moved out of it;
    /// `visible` the tabs whose bodies are on screen, the only `tab(t)`
    /// views the host shows; `shown` the tab a stacked dock shows. The
    /// host splits what the root hosts into each instance's own part, where
    /// a spliced child's group is the tab it was placed in again.
    #[derive(Clone, Debug, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct DockHosted {
        pub layout: DockLayout,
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
        /// How many `restore`s of this dock the root has taken: the
        /// instance's own, counted by the host from the first it sent, and
        /// in a root's `dock-hold.hosted` of a child, those it took from
        /// the child's `child-request`s. What the root hosted before it
        /// took the last restore asked shows a smaller count.
        pub restored: u64,
    }

    #[derive(Clone, Debug, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct DockCover {
        pub tab: DockTabPath,
        pub rect: be_lib_geometry::Rect,
    }

    /// `area` is the rectangle the tab covers, in the points of the view
    /// that shows the tab's body; `none` covers the whole dock.
    #[derive(Clone, Debug, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct DockFullscreen {
        pub tab: DockTabPath,
        pub area: Option<be_lib_geometry::Rect>,
    }

    /// `none` pops the bar out into a window where it now is.
    #[derive(Clone, Debug, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct DockBarPlace {
        pub bar: DockTabPath,
        pub placement: Option<DockBarPlacement>,
    }

    #[derive(
        Clone,
        Copy,
        Debug,
        Eq,
        Hash,
        Ord,
        PartialEq,
        PartialOrd,
        Schema,
        ::serde::Serialize,
        ::serde::Deserialize,
    )]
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
    #[derive(Clone, Debug, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct DockBarMove {
        pub bar: DockTabPath,
        pub at: be_lib_geometry::Pos2,
        pub stage: DockDragStage,
    }

    /// Hides bar `bar` (`hidden`) or shows it again.
    #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct DockBarHide {
        pub bar: DockTabPath,
        pub hidden: bool,
    }

    /// What a hosted dock asks of its holder: to show a tab, to replace the
    /// group with a layout (restoring one saved, or a fresh one to reset),
    /// to show a tab full screen (`none` leaves full screen), or to place,
    /// move, hide or show one of its bars.
    #[derive(Clone, Debug, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen, closed)]
    pub enum DockRequest {
        Show(DockTabPath),
        Restore(DockLayout),
        Fullscreen(Option<DockFullscreen>),
        PlaceBar(DockBarPlace),
        MoveBar(DockBarMove),
        HideBar(DockBarHide),
    }

    #[derive(Clone, Debug, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct DockDeclare {
        pub view: ViewRef,
        pub declaration: Option<DockDeclaration>,
    }

    #[derive(Clone, Debug, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct DockViewRequest {
        pub view: ViewRef,
        pub request: DockRequest,
    }

    /// A docked child an instance placed.
    #[derive(
        Clone,
        Copy,
        Debug,
        Eq,
        Hash,
        Ord,
        PartialEq,
        PartialOrd,
        Schema,
        ::serde::Serialize,
        ::serde::Deserialize,
    )]
    #[schema(unfrozen)]
    pub struct DockChild {
        pub instance: crate::EditorInstanceId,
        pub child: crate::ChildId,
    }

    /// What the root does with a docked child's tab.
    #[derive(Clone, Debug, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen, closed)]
    pub enum DockHold {
        /// It hosts the child's dock in place of the tab: what it holds of
        /// it, replacing the last.
        Hosted(DockHosted),
        /// It stopped hosting the dock and shows the tab's body again, where
        /// it places the child: the child stays docked until it is placed.
        Placing,
        /// It let the tab go.
        Released,
    }

    /// `seen` is the `epoch` of the last `dock-declared-child` the instance
    /// heard for the child, 0 for none. It sends one again whenever that
    /// changes, even with the same hold: its answer to that declaration.
    #[derive(Clone, Debug, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct DockChildHosted {
        pub child: DockChild,
        pub hold: DockHold,
        pub seen: u64,
    }

    /// `tab` is in the child's paths; the host closes it at its owner.
    #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct DockChildClose {
        pub child: DockChild,
        pub tab: DockTabPath,
    }

    /// The user picked command `id` of the menu `tab` carries; `tab` is in
    /// the child's paths, and the host hands the pick to its owner, with
    /// `anchor`, the tab's rect in host coordinates (`none` while it is not
    /// shown, as in a fullscreen tab), as its `menu-pick` anchor.
    #[derive(Clone, Debug, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct DockChildPick {
        pub child: DockChild,
        pub tab: DockTabPath,
        pub id: String,
        pub anchor: Option<be_lib_geometry::Rect>,
    }

    /// What an app's docks say, in a frame. A docked view (one whose
    /// screen request is `docked`) declares its dock, replacing the last
    /// declaration, `none` withdrawing it, and asks of the root. The root
    /// hosts each docked child's spliced declaration: it says what it does
    /// with the child's tab (`dock-hold`); and it passes on the user closing
    /// a tab or picking from a tab's menu.
    #[derive(Clone, Debug, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen, closed)]
    pub enum DockMessage {
        Declare(DockDeclare),
        Request(DockViewRequest),
        Host(DockChildHosted),
        Close(DockChildClose),
        Pick(DockChildPick),
    }
}

/// What an app describes to assistive technology, and what it is asked to
/// do there: AccessKit's shapes, as the app and host exchange them.
pub mod accessibility {
    pub use be_lib_ui_types::types::KeyChord;
    pub use be_wasm_ops::ids::Uuid;
    use be_wasm_schema::Schema;

    /// A tree's id, AccessKit's uuid.
    pub type TreeId = Uuid;

    /// A node of a tree, numbered by the app that describes it.
    pub type NodeId = u64;

    #[derive(
        Clone,
        Copy,
        Debug,
        Eq,
        Hash,
        Ord,
        PartialEq,
        PartialOrd,
        Schema,
        ::serde::Serialize,
        ::serde::Deserialize,
    )]
    #[schema(unfrozen, closed)]
    pub enum Action {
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

    #[derive(
        Clone,
        Copy,
        Debug,
        Eq,
        Hash,
        Ord,
        PartialEq,
        PartialOrd,
        Schema,
        ::serde::Serialize,
        ::serde::Deserialize,
    )]
    #[schema(unfrozen, closed)]
    pub enum ScrollUnit {
        Item,
        Page,
    }

    #[derive(
        Clone,
        Copy,
        Debug,
        Eq,
        Hash,
        Ord,
        PartialEq,
        PartialOrd,
        Schema,
        ::serde::Serialize,
        ::serde::Deserialize,
    )]
    #[schema(unfrozen, closed)]
    pub enum ScrollHint {
        TopLeft,
        BottomRight,
        TopEdge,
        BottomEdge,
        LeftEdge,
        RightEdge,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct Point {
        pub x: f64,
        pub y: f64,
    }

    #[derive(
        Clone,
        Copy,
        Debug,
        Eq,
        Hash,
        Ord,
        PartialEq,
        PartialOrd,
        Schema,
        ::serde::Serialize,
        ::serde::Deserialize,
    )]
    #[schema(unfrozen)]
    pub struct TextPosition {
        pub node: NodeId,
        pub character_index: u64,
    }

    #[derive(
        Clone,
        Copy,
        Debug,
        Eq,
        Hash,
        Ord,
        PartialEq,
        PartialOrd,
        Schema,
        ::serde::Serialize,
        ::serde::Deserialize,
    )]
    #[schema(unfrozen)]
    pub struct TextSelection {
        pub anchor: TextPosition,
        pub focus: TextPosition,
    }

    #[derive(Clone, Debug, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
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
    #[derive(Clone, Debug, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct ActionRequest {
        pub action: Action,
        pub target_tree: TreeId,
        pub target_node: NodeId,
        pub data: Option<ActionData>,
    }

    #[derive(
        Clone,
        Copy,
        Debug,
        Eq,
        Hash,
        Ord,
        PartialEq,
        PartialOrd,
        Schema,
        ::serde::Serialize,
        ::serde::Deserialize,
    )]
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

    #[derive(
        Clone,
        Copy,
        Debug,
        Eq,
        Hash,
        Ord,
        PartialEq,
        PartialOrd,
        Schema,
        ::serde::Serialize,
        ::serde::Deserialize,
    )]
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

    #[derive(
        Clone,
        Copy,
        Debug,
        Eq,
        Hash,
        Ord,
        PartialEq,
        PartialOrd,
        Schema,
        ::serde::Serialize,
        ::serde::Deserialize,
    )]
    #[schema(unfrozen, closed)]
    pub enum Invalid {
        True,
        Grammar,
        Spelling,
    }

    #[derive(
        Clone,
        Copy,
        Debug,
        Eq,
        Hash,
        Ord,
        PartialEq,
        PartialOrd,
        Schema,
        ::serde::Serialize,
        ::serde::Deserialize,
    )]
    #[schema(unfrozen, closed)]
    pub enum Toggled {
        False,
        True,
        Mixed,
    }

    #[derive(
        Clone,
        Copy,
        Debug,
        Eq,
        Hash,
        Ord,
        PartialEq,
        PartialOrd,
        Schema,
        ::serde::Serialize,
        ::serde::Deserialize,
    )]
    #[schema(unfrozen, closed)]
    pub enum Live {
        Off,
        Polite,
        Assertive,
    }

    #[derive(
        Clone,
        Copy,
        Debug,
        Eq,
        Hash,
        Ord,
        PartialEq,
        PartialOrd,
        Schema,
        ::serde::Serialize,
        ::serde::Deserialize,
    )]
    #[schema(unfrozen, closed)]
    pub enum TextDirection {
        LeftToRight,
        RightToLeft,
        TopToBottom,
        BottomToTop,
    }

    #[derive(
        Clone,
        Copy,
        Debug,
        Eq,
        Hash,
        Ord,
        PartialEq,
        PartialOrd,
        Schema,
        ::serde::Serialize,
        ::serde::Deserialize,
    )]
    #[schema(unfrozen, closed)]
    pub enum Orientation {
        Horizontal,
        Vertical,
    }

    #[derive(
        Clone,
        Copy,
        Debug,
        Eq,
        Hash,
        Ord,
        PartialEq,
        PartialOrd,
        Schema,
        ::serde::Serialize,
        ::serde::Deserialize,
    )]
    #[schema(unfrozen, closed)]
    pub enum SortDirection {
        Ascending,
        Descending,
        Other,
    }

    #[derive(
        Clone,
        Copy,
        Debug,
        Eq,
        Hash,
        Ord,
        PartialEq,
        PartialOrd,
        Schema,
        ::serde::Serialize,
        ::serde::Deserialize,
    )]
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

    #[derive(
        Clone,
        Copy,
        Debug,
        Eq,
        Hash,
        Ord,
        PartialEq,
        PartialOrd,
        Schema,
        ::serde::Serialize,
        ::serde::Deserialize,
    )]
    #[schema(unfrozen, closed)]
    pub enum AutoComplete {
        Inline,
        List,
        Both,
    }

    #[derive(
        Clone,
        Copy,
        Debug,
        Eq,
        Hash,
        Ord,
        PartialEq,
        PartialOrd,
        Schema,
        ::serde::Serialize,
        ::serde::Deserialize,
    )]
    #[schema(unfrozen, closed)]
    pub enum HasPopup {
        Menu,
        Listbox,
        Tree,
        Grid,
        Dialog,
    }

    #[derive(
        Clone,
        Copy,
        Debug,
        Eq,
        Hash,
        Ord,
        PartialEq,
        PartialOrd,
        Schema,
        ::serde::Serialize,
        ::serde::Deserialize,
    )]
    #[schema(unfrozen, closed)]
    pub enum ListStyle {
        Circle,
        Disc,
        Image,
        Numeric,
        Square,
        Other,
    }

    #[derive(
        Clone,
        Copy,
        Debug,
        Eq,
        Hash,
        Ord,
        PartialEq,
        PartialOrd,
        Schema,
        ::serde::Serialize,
        ::serde::Deserialize,
    )]
    #[schema(unfrozen, closed)]
    pub enum TextAlign {
        Left,
        Right,
        Center,
        Justify,
    }

    #[derive(
        Clone,
        Copy,
        Debug,
        Eq,
        Hash,
        Ord,
        PartialEq,
        PartialOrd,
        Schema,
        ::serde::Serialize,
        ::serde::Deserialize,
    )]
    #[schema(unfrozen, closed)]
    pub enum VerticalOffset {
        Subscript,
        Superscript,
    }

    #[derive(
        Clone,
        Copy,
        Debug,
        Eq,
        Hash,
        Ord,
        PartialEq,
        PartialOrd,
        Schema,
        ::serde::Serialize,
        ::serde::Deserialize,
    )]
    #[schema(unfrozen, closed)]
    pub enum TextDecorationStyle {
        Solid,
        Dotted,
        Dashed,
        Double,
        Wavy,
    }

    #[derive(
        Clone,
        Copy,
        Debug,
        Eq,
        Hash,
        Ord,
        PartialEq,
        PartialOrd,
        Schema,
        ::serde::Serialize,
        ::serde::Deserialize,
    )]
    #[schema(unfrozen)]
    pub struct Color {
        pub red: u8,
        pub green: u8,
        pub blue: u8,
        pub alpha: u8,
    }

    #[derive(
        Clone,
        Copy,
        Debug,
        Eq,
        Hash,
        Ord,
        PartialEq,
        PartialOrd,
        Schema,
        ::serde::Serialize,
        ::serde::Deserialize,
    )]
    #[schema(unfrozen)]
    pub struct TextDecoration {
        pub style: TextDecorationStyle,
        pub color: Color,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct NodeRect {
        pub x0: f64,
        pub y0: f64,
        pub x1: f64,
        pub y1: f64,
    }

    #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct CustomAction {
        pub id: i32,
        pub description: String,
    }

    /// One property of a node AccessKit describes.
    #[derive(Clone, Debug, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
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

    #[derive(Clone, Debug, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct Node {
        pub id: NodeId,
        pub role: Role,
        pub actions: Vec<Action>,
        pub flags: Vec<NodeFlag>,
        pub properties: Vec<NodeProperty>,
    }

    #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct Tree {
        pub root: NodeId,
        pub toolkit_name: Option<String>,
        pub toolkit_version: Option<String>,
    }

    /// A change of the tree a screen describes, as AccessKit's tree update.
    #[derive(Clone, Debug, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct TreeUpdate {
        pub nodes: Vec<Node>,
        pub tree: Option<Tree>,
        pub tree_id: TreeId,
        pub focus: NodeId,
    }

    /// An action a screen offers outside its tree, such as a menu command:
    /// what the host lists in its command palette, a driver lists and a
    /// screen reader offers, and runs with `app.run-action`.
    #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct DescribedAction {
        pub id: String,
        pub label: String,
        /// The icon's name, as the icon library names it.
        pub glyph: Option<String>,
        pub shortcut: Option<KeyChord>,
        pub enabled: bool,
        pub checked: Option<bool>,
        /// Whether it answers where the focus is now; the host's palette
        /// lists only these, a driver all of them.
        pub live: bool,
    }

    /// What a screen describes to assistive technology.
    #[derive(Clone, Debug, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct Description {
        pub tree: Option<TreeUpdate>,
        /// Nodes of `tree` sent without what the host already holds of them from earlier
        /// descriptions: a node that changed sends its long list of children only when the
        /// list did, and a long value (a text's) as its edit (`Graft::update`).
        pub kept: Vec<KeptNode>,
    }

    /// What a node sent in a description leaves out, which the host holds.
    #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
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
    #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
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
    pub use super::types::BlockLocation;
    pub use super::types::BlockPick;
    pub use super::types::EditorId;
    pub use super::types::MenuAsk;
    pub use super::types::MenuItem;
    pub use super::types::PaletteMode;
    pub use super::types::Picture;
    pub use be_lib_ui_types::types::ClipBody;
    pub use be_lib_ui_types::types::ClipItem;
    pub use be_sdk_manifest::types::BlockTypeDescriptor;
    pub use be_sdk_manifest::types::EditorCapabilities;
    pub use be_sdk_manifest::types::Edits;
    pub use be_sdk_manifest::types::InteractionMode;
    pub use be_sdk_manifest::types::ResizeMode;
    pub use be_sdk_manifest::types::TemplateCategory;
    pub use be_wasm_ops::ids::BlockId;
    pub use be_wasm_ops::ids::BlockTypeId;
    pub use be_wasm_ops::ids::ImageId;
    use be_wasm_schema::Schema;

    /// A representation an editor copies: its data and the blocks it names,
    /// or none when it renders it on request.
    #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct OfferedClipItem {
        pub format: String,
        pub body: Option<ClipBody>,
    }

    /// How a drop places what is dragged. The host picks it from what is
    /// dragged and the modifiers held: a block moves by default, Ctrl (or
    /// Option) copies it and Ctrl+Shift adds a reference; files from
    /// outside are always copied in.
    #[derive(
        Clone,
        Copy,
        Debug,
        Eq,
        Hash,
        Ord,
        PartialEq,
        PartialOrd,
        Schema,
        ::serde::Serialize,
        ::serde::Deserialize,
    )]
    #[schema(unfrozen, closed)]
    pub enum DropAction {
        Move,
        Copy,
        Reference,
    }

    /// Something dragged over the editor, where, and whether it was dropped
    /// there. What is dragged is a clip like a paste's, richest first:
    /// `be3/blocks` for blocks from the host, `be3/files` for files from
    /// outside it, whose data comes only with the drop.
    #[derive(Clone, Debug, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct DragOver {
        pub view: crate::ViewId,
        pub pos: be_lib_geometry::Pos2,
        pub items: Vec<ClipItem>,
        pub action: DropAction,
        pub dropped: bool,
    }

    #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen, closed)]
    pub enum Stopped {
        Closed,
        Failed(String),
    }

    #[derive(Clone, Copy, Debug, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen, closed)]
    pub enum FitArea {
        World,
        Centre,
        Rect(be_lib_geometry::Rect),
    }

    #[derive(Clone, Copy, Debug, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen, closed)]
    pub enum ViewChange {
        Pan(be_lib_geometry::Vec2),
        Zoom {
            factor: f32,
            anchor: Option<be_lib_geometry::Pos2>,
        },
        KeepFitted(Option<FitArea>),
        Fit,
        PanDrag,
    }

    /// What an artifact's settings say it is made from, or why they cannot be read.
    #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen, closed)]
    pub enum ArtifactDescription {
        Described(String),
        Unreadable(String),
    }

    /// How far a creation dialog shown as a child got: still asking, since
    /// its editor accepts it itself (`close-dialog`), or making its block.
    #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen, closed)]
    pub enum CreationProgress {
        Options,
        Working,
        Created(BlockId),
        Failed(String),
    }

    /// A picture of a child the host painted, offered to the app as a texture.
    #[derive(
        Clone,
        Copy,
        Debug,
        Eq,
        Hash,
        Ord,
        PartialEq,
        PartialOrd,
        Schema,
        ::serde::Serialize,
        ::serde::Deserialize,
    )]
    #[schema(unfrozen)]
    pub struct PreviewImage {
        pub image: ImageId,
        pub width: u32,
        pub height: u32,
    }

    #[derive(
        Clone,
        Copy,
        Debug,
        Default,
        Eq,
        Hash,
        Ord,
        PartialEq,
        PartialOrd,
        Schema,
        ::serde::Serialize,
        ::serde::Deserialize,
    )]
    #[schema(unfrozen, closed)]
    pub enum ChildPreview {
        #[default]
        Hosted,
        Waiting,
        Label,
        Image(PreviewImage),
    }

    /// How an editor shown as a dialog asks to be closed.
    #[derive(
        Clone,
        Copy,
        Debug,
        Eq,
        Hash,
        Ord,
        PartialEq,
        PartialOrd,
        Schema,
        ::serde::Serialize,
        ::serde::Deserialize,
    )]
    #[schema(unfrozen, closed)]
    pub enum DialogAnswer {
        /// Without doing anything: Cancel, the close button, or a dismissal.
        Dismissed,
        /// Doing what it shows: a creation dialog then makes its block, and
        /// closes once it is made.
        Accepted,
    }

    /// What a child shown as a dialog says about closing.
    #[derive(
        Clone,
        Copy,
        Debug,
        Default,
        Eq,
        Hash,
        Ord,
        PartialEq,
        PartialOrd,
        Schema,
        ::serde::Serialize,
        ::serde::Deserialize,
    )]
    #[schema(unfrozen)]
    pub struct DialogStatus {
        /// Whether the child answers a dismissal itself. Until it says so, the
        /// host answers a `dismiss-child` for it at once, with `dismissed`.
        pub handles_dismiss: bool,
        /// How the child asked to be closed, once it has.
        pub answer: Option<DialogAnswer>,
    }

    /// What the host knows of a child an editor placed.
    #[derive(Clone, Debug, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct ChildStatus {
        pub instance: crate::EditorInstanceId,
        pub view: crate::ViewId,
        pub child: crate::ChildId,
        pub available: bool,
        pub intrinsic: Option<be_lib_geometry::Vec2>,
        pub active: bool,
        pub interaction: InteractionMode,
        pub capabilities: EditorCapabilities,
        pub resize: ResizeMode,
        pub error: Option<String>,
        pub menu: Vec<MenuItem>,
        pub creation: Option<CreationProgress>,
        pub preview: ChildPreview,
        pub dialog: DialogStatus,
        /// What a picker child answered, once it has.
        pub picked: Option<BlockPick>,
        /// Whether a picker child shows a card its placer frames.
        pub card: bool,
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
        /// Counts up each time the child asks to be hidden (a program
        /// minimizing its window). The placer hides the child's window.
        pub minimized: u64,
        /// Whether the child asks to be shown full screen. The placer shows
        /// its tab full screen while it is set.
        pub fullscreen: bool,
        /// What the host wants said about the child right now; the placer
        /// shows it with the tab's title.
        pub notice: Option<String>,
        /// The child's last ask for its tab's menu. The placer opens the
        /// tab's menu there.
        pub menu_asked: Option<MenuAsk>,
    }

    #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct TemplateDescriptor {
        pub editor: EditorId,
        pub template: String,
        pub block_type: BlockTypeId,
        pub name: String,
        pub icon_codepoint: String,
        pub category: TemplateCategory,
        pub dialog: bool,
    }

    #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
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
    #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct ExporterDescriptor {
        pub name: String,
        pub label: String,
    }

    /// The block types, templates and editors the host has.
    #[derive(
        Clone, Debug, Default, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize,
    )]
    #[schema(unfrozen)]
    pub struct Catalog {
        pub types: Vec<BlockTypeDescriptor>,
        pub templates: Vec<TemplateDescriptor>,
        pub editors: Vec<EditorDescriptor>,
    }

    #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct AudioSource {
        pub media_type: String,
        pub bytes: Vec<u8>,
    }

    #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen, closed)]
    pub enum AudioCommand {
        Load(AudioSource),
        Toggle,
        Reset,
    }

    #[derive(
        Clone, Debug, Default, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize,
    )]
    #[schema(unfrozen)]
    pub struct AudioStatus {
        pub playing: bool,
        pub position_micros: u64,
        pub duration_micros: Option<u64>,
        pub error: Option<String>,
    }

    #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen, closed)]
    pub enum WebViewEvent {
        Navigate(String),
        Finished(String),
        Push(String),
        Replace(String),
        Title(String),
        History(i32),
        NewWindow(String),
        Address(String),
        Failed(String),
    }

    /// The menu of one of the editor's views, replacing the one it sent for
    /// that view before. The menu of the view that holds the editor's
    /// content is its frame's (a placer reads it as `child-status.menu`);
    /// a dock view's is its tab's, which the host gives the root as that
    /// tab's `dock-tab.menu`. A pick from any of them arrives as the
    /// editor's `menu-pick` of that view.
    #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct MenuSet {
        pub view: crate::ViewId,
        pub items: Vec<MenuItem>,
    }

    /// The editor picked a command of a child's menu. `anchor`, in host
    /// coordinates, is what the menu belongs to (the child's tab, or the
    /// child), which the host passes on as the child's `menu-pick` anchor.
    #[derive(Clone, Debug, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct ChildMenuChoice {
        pub child: crate::ChildId,
        pub id: String,
        pub anchor: Option<be_lib_geometry::Rect>,
    }

    /// The editor copied: representations of the same content, richest
    /// first. One without a body the editor renders only when a paste asks for
    /// it (`editor.render-clip` with this `serial`); those end with the
    /// instance, while the host keeps the rest as long as the clip.
    #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct ClipOffer {
        pub serial: u64,
        pub items: Vec<OfferedClipItem>,
    }

    /// The editor starts dragging a block out of itself.
    #[derive(
        Clone,
        Copy,
        Debug,
        Eq,
        Hash,
        Ord,
        PartialEq,
        PartialOrd,
        Schema,
        ::serde::Serialize,
        ::serde::Deserialize,
    )]
    #[schema(unfrozen)]
    pub struct DragStart {
        pub block_id: BlockId,
        pub block_type: BlockTypeId,
    }

    /// The editor stopped drawing a view, closed or failed.
    #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct ViewEnd {
        pub view: crate::ViewId,
        pub stopped: Stopped,
    }

    /// The user created the block of a creation dialog the editor placed as a child.
    #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct ChildCreation {
        pub child: crate::ChildId,
        pub parent: BlockLocation,
        pub name: Option<String>,
    }

    /// What an editor tells the shell around it. One `tell` carries a pass's
    /// messages in the order the editor made them in.
    #[derive(Clone, Debug, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen, closed)]
    pub enum ShellMessage {
        /// The menu of one view, replacing its last.
        Menu(MenuSet),
        /// The editor asks to show the details of what it shows, as the
        /// details action of the bar the host draws above its frame.
        Details,
        ChildMenuPick(ChildMenuChoice),
        Copy(ClipOffer),
        /// The editor asks for the clipboard; it arrives as input.
        Paste,
        DragBlock(DragStart),
        /// Whether the editor takes the block dragged over it.
        DragAccepted(bool),
        /// The size the editor's content wants, when it has one: a hint to a
        /// placer that chooses the child's size, such as a canvas card. A child
        /// placed sized to its content (`child-placement.fit`) reports the size it
        /// took as its view's `view-size` instead, and the host ignores this.
        IntrinsicSize(Option<be_lib_geometry::Vec2>),
        /// The editor asks to leave the frame it is shown in.
        LeaveFrame,
        ViewStopped(ViewEnd),
        /// The editor asks to be presented full screen, or no longer.
        Present(bool),
        /// The editor asks the host to move its view.
        ChangeView(ViewChange),
        /// Loads, plays or pauses, or stops the editor's audio.
        PlayAudio(AudioCommand),
        /// Where the editor's focus is now.
        Focused(Focus),
        /// Whether the editor, shown as a dialog, answers a dismissal itself
        /// (the app's `dismiss`) by asking to close with `close-dialog`.
        HandlesDismiss(bool),
        /// The editor, shown as a dialog, asks to be closed.
        CloseDialog(DialogAnswer),
        /// The user asked to dismiss a child the editor shows as a dialog: pressed
        /// Escape or back, or outside it. The host passes it to the child, whose
        /// answer arrives as its `dialog-status`, and answers at once for a child
        /// that does not handle dismissal.
        DismissChild(crate::ChildId),
        /// The person asked to close a child the editor placed, as closing its
        /// tab. For a program window the host asks its program to close it (or
        /// force-closes one that does not respond); the window leaves the list
        /// when it closes. For any other child it does nothing yet.
        CloseChild(crate::ChildId),
        CommitChild(ChildCreation),
        /// The editor, opened as a picker, answers its pick: the block chosen, or
        /// none when the user cancelled.
        Picked(BlockPick),
        /// Opens the host's command palette (`open-block.host-palette`) on the
        /// instance's actions and those of the instances around it, or on
        /// blocks to open.
        OpenPalette(PaletteMode),
        /// The editor, opened as a picker, says whether it shows a card, which the
        /// editor that placed it frames, rather than a menu that draws its own
        /// surface. It arrives as the child's `child-status.card`.
        ShowCard(bool),
        /// What the artifact settings the editor was opened on say.
        ArtifactDescribed(ArtifactDescription),
        /// The user changed the artifact settings the editor shows.
        ArtifactEdited(Vec<u8>),
        /// Why the artifact the editor makes could not be made again as its
        /// source last changed, or none once it was: said each time it changes.
        ArtifactFailed(Option<String>),
        /// Something the user asked the editor for failed, and why, said for
        /// the user to read. The host shows it as it shows its own failures.
        ReportFailure(String),
    }

    /// The block an editor's focus is in, and the blocks it is shown through.
    #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct Focus {
        pub block_id: Option<BlockId>,
        pub block_type: BlockTypeId,
        /// The editor the block is shown with when one was asked for by id
        /// (`open-block-with`); none for its default editor.
        pub editor: Option<EditorId>,
        pub via: Vec<BlockId>,
    }
}

/// What an editor tells the shell around it.
#[be_wasm_ops::interface(package = "be3:app")]
pub mod shell {
    pub use super::shell_types::AudioStatus;
    pub use super::shell_types::Catalog;
    pub use super::shell_types::ChildStatus;
    pub use super::shell_types::ShellMessage;
    pub use super::shell_types::WebViewEvent;

    /// The status of the audio the editor plays, watched like preferences once
    /// it plays any.
    #[resource]
    pub trait AudioStatusWatch {
        #[constructor]
        fn new(instance: crate::EditorInstanceId);
        async fn next(&self) -> AudioStatus;
    }

    /// A web view the editor shows at a child it places; dropping it closes it.
    #[resource]
    pub trait WebView {
        #[constructor]
        fn new(instance: crate::EditorInstanceId, id: crate::WebViewId, url: String);
        async fn load(&self, url: String);
        async fn reload(&self);
        async fn focus_host(&self);
        /// The events since the last answer, in order. A title, address or
        /// failure right after one of its own kind replaces it, and at most
        /// 256 events wait: past that the oldest goes.
        #[standing]
        async fn next_events(&self) -> Vec<WebViewEvent>;
    }

    /// The statuses of the children an editor placed. `next` answers with every
    /// status that changed since the last answer, the latest of each child.
    #[resource]
    pub trait ChildStatusesWatch {
        #[constructor]
        fn new(instance: crate::EditorInstanceId);
        async fn next(&self) -> Vec<ChildStatus>;
    }

    /// The host's catalog of block types, templates and editors, watched like
    /// preferences.
    #[resource]
    pub trait BlockTypesWatch {
        #[constructor]
        fn new();
        async fn next(&self) -> Catalog;
    }

    pub trait Shell {
        /// What the editor tells the shell: one pass's messages, in the order the
        /// guest sends them. The host answers once the whole list is taken.
        async fn tell(instance: crate::EditorInstanceId, messages: Vec<ShellMessage>);
    }
}

/// The blocks an editor reads and changes through its host: the block graph,
/// a block's content, history and version control, and asks to open blocks.
#[be_wasm_ops::interface(package = "be3:app")]
pub mod blocks {
    pub use super::types::BlockLocation;
    pub use super::types::EditorId;
    pub use super::types::ExportRequest;
    pub use super::types::Failure;
    pub use super::types::HostPanel;
    pub use be_wasm_ops::access::AccessLevel;
    pub use be_wasm_ops::ids::AccountId;
    pub use be_wasm_ops::ids::BlockId;
    pub use be_wasm_ops::ids::BlockTypeId;
    pub use be_wasm_ops::ids::CommitId;
    pub use be_wasm_ops::ids::ContentTypeId;
    pub use be_wasm_ops::ids::Uuid;
    use be_wasm_schema::Schema;

    #[derive(
        Clone,
        Copy,
        Debug,
        Eq,
        Hash,
        Ord,
        PartialEq,
        PartialOrd,
        Schema,
        ::serde::Serialize,
        ::serde::Deserialize,
    )]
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

    /// Metadata keyed by the uuid of its kind, each value its encoded bytes.
    pub type MetadataEntries = Vec<(Uuid, Vec<u8>)>;

    #[derive(
        Clone, Debug, Default, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize,
    )]
    #[schema(unfrozen)]
    pub struct BlockMetadata {
        pub defined: MetadataEntries,
        pub derived: MetadataEntries,
    }

    #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct BlockInfo {
        pub block_id: BlockId,
        pub block_type: BlockTypeId,
        pub author: Option<AccountId>,
        pub parent: Option<BlockLocation>,
        pub references: Vec<BlockId>,
        pub access: AccessLevel,
        pub metadata: BlockMetadata,
        pub locked: bool,
        pub deleted: bool,
        /// The block has a grant of its own to an account.
        pub sets_access: bool,
        /// Bytes the server keeps for this block alone, history included.
        pub size: u64,
        /// `size` plus each child's `tree-size`, as the server counts them.
        pub tree_size: u64,
        /// The host is offline and holds no version of the block's content whole, so the block
        /// can be neither opened nor changed until it reconnects.
        pub out_of_reach: bool,
        /// How many things in the block's content this account has not read, for a type
        /// that counts them (a chat's new messages); zero otherwise.
        pub unread: u32,
    }

    #[derive(
        Clone,
        Copy,
        Debug,
        Eq,
        Hash,
        Ord,
        PartialEq,
        PartialOrd,
        Schema,
        ::serde::Serialize,
        ::serde::Deserialize,
    )]
    #[schema(unfrozen, closed)]
    pub enum ArtifactAction {
        Regenerate,
        Unlink,
    }

    #[derive(
        Clone, Debug, Default, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize,
    )]
    #[schema(unfrozen)]
    pub struct ArtifactState {
        pub block_id: BlockId,
        pub source_type: Uuid,
        pub source: BlockId,
        pub summary: Option<String>,
        pub error: Option<String>,
        pub regenerating: bool,
    }

    #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct StoredHead {
        pub commit: CommitId,
        pub content_type: ContentTypeId,
        pub bytes: Vec<u8>,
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
    #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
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
        Delete {
            block_type: BlockTypeId,
            source: BlockLocation,
        },
        Move {
            block_type: BlockTypeId,
            source: BlockLocation,
            destination: BlockId,
            is_reference: bool,
        },
        Reorder {
            parent: BlockId,
            after: Option<BlockId>,
        },
        Place {
            block_type: BlockTypeId,
            parent: BlockId,
            linked: bool,
        },
        Restore,
        Version(VersionCommand),
        Share,
        /// Shows the block's Export dialog, from the instance that draws the
        /// window (`shell-dialog.export`).
        Export(ExportRequest),
        Leave,
        CloseEditor,
        SetParent(BlockLocation),
        Define {
            key: Uuid,
            value: Option<Vec<u8>>,
        },
        /// Sends a member of the block's host channel `payload`, sealed on its
        /// channel (guides/blocks/hosted.md, "Hosting"). Only a host component
        /// of the block, while this device hosts it, and only to a member it
        /// heard join (`member-event.joined`).
        TellMember(MemberSaid),
        /// Sends the block's host `payload`, sealed on this device's channel to
        /// it (guides/blocks/hosted.md, "Hosting"). Only an editor opened as a
        /// Join member (`opening-kind.join`), and only while the channel is
        /// open (`channel-event.open`): what is told while it is not is lost.
        TellHost(Vec<u8>),
        /// Keeps this device hosting the block after its last editor here
        /// closes (`true`), or no longer (guides/blocks/hosted.md, "Hosting"):
        /// the shell lists it among what this device hosts, with Stop. Kept in
        /// memory only, so quitting the host stops it.
        KeepHosting(bool),
    }

    /// Whether this device hosts an editor's block: runs its host component
    /// (guides/blocks/hosted.md, "Hosting"), and whether it keeps hosting it
    /// once its editors here close (`block-command.keep-hosting`).
    #[derive(
        Clone,
        Copy,
        Debug,
        Eq,
        Hash,
        Ord,
        PartialEq,
        PartialOrd,
        Schema,
        ::serde::Serialize,
        ::serde::Deserialize,
    )]
    #[schema(unfrozen, closed)]
    pub enum HostingHere {
        No,
        Yes,
        Kept,
    }

    /// The host channel of the block an editor opened as a Join member
    /// (`opening-kind.join`; guides/blocks/hosted.md, "Hosting"): what the host
    /// says on it, and whether it is open.
    #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen, closed)]
    pub enum ChannelEvent {
        /// A host answered: the channel is open to the account that hosts.
        /// Told again, after `closed`, when another account's device takes the
        /// lease or the channel is made again.
        Open(AccountId),
        /// No host is online, or the channel broke and is being made again:
        /// what was told on it and not answered may be lost.
        Closed,
        Said(Vec<u8>),
    }

    /// A member of the host channel of the block a host component runs on came,
    /// spoke or went (guides/blocks/hosted.md, "Hosting"). The host admits a
    /// member once the signed logs give its account Join or above and it proves
    /// its key; one whose access ends, or that leaves, goes.
    #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen, closed)]
    pub enum MemberEvent {
        Joined(JoinedMember),
        Said(MemberSaid),
        Left(u64),
    }

    /// A member admitted to the channel: the number the host calls it by while
    /// it stays, its account, and the level the signed logs give it, as the host
    /// checked them.
    #[derive(
        Clone,
        Copy,
        Debug,
        Eq,
        Hash,
        Ord,
        PartialEq,
        PartialOrd,
        Schema,
        ::serde::Serialize,
        ::serde::Deserialize,
    )]
    #[schema(unfrozen)]
    pub struct JoinedMember {
        pub member: u64,
        pub account: AccountId,
        pub level: AccessLevel,
    }

    /// What a member said, or what is said to it.
    #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct MemberSaid {
        pub member: u64,
        pub payload: Vec<u8>,
    }

    #[derive(
        Clone,
        Copy,
        Debug,
        Eq,
        Hash,
        Ord,
        PartialEq,
        PartialOrd,
        Schema,
        ::serde::Serialize,
        ::serde::Deserialize,
    )]
    #[schema(unfrozen, closed)]
    pub enum ConflictSide {
        Base,
        Ours,
        Theirs,
        Merged,
    }

    /// What a version control editor asks of the checkout or repository it
    /// shows.
    #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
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

    #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct VersionOperation {
        pub id: Uuid,
        pub time: i64,
        pub author: AccountId,
        pub description: String,
        pub undone: bool,
    }

    #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct VersionBranch {
        pub name: String,
        pub head: CommitId,
    }

    #[derive(
        Clone,
        Copy,
        Debug,
        Eq,
        Hash,
        Ord,
        PartialEq,
        PartialOrd,
        Schema,
        ::serde::Serialize,
        ::serde::Deserialize,
    )]
    #[schema(unfrozen, closed)]
    pub enum VersionChangeKind {
        Added,
        Removed,
        Modified,
        Moved,
    }

    #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct VersionChange {
        pub block_id: BlockId,
        pub block_type: BlockTypeId,
        pub name: Option<String>,
        pub kind: VersionChangeKind,
    }

    #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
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

    #[derive(
        Clone, Debug, Default, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize,
    )]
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

    #[derive(
        Clone,
        Copy,
        Debug,
        Default,
        Eq,
        Hash,
        Ord,
        PartialEq,
        PartialOrd,
        Schema,
        ::serde::Serialize,
        ::serde::Deserialize,
    )]
    #[schema(unfrozen)]
    pub struct BlockHistory {
        pub head: Option<CommitId>,
        pub can_undo: bool,
        pub can_redo: bool,
        /// Undo stopped at the session restart that committed this: steps made
        /// before it no longer apply, and version history holds what they did.
        pub restarted_at: Option<CommitId>,
        /// Edits made with another build of the block's type were lost when
        /// it opened, since this build cannot replay them.
        pub lost_edits: bool,
    }

    /// Where in a block a search found something (`search-hit`): the document
    /// within it, empty for a block that is one document, and the words of its
    /// first match (a phrase's words in a row), which is where the document's text
    /// first matches the query. The editor that shows the block selects the
    /// first place they occur, where it supports a location (`editor-event.reveal`).
    /// The words alone are enough: the first match is the first place in the
    /// text the query matches, so no earlier place holds the same words in text
    /// the editor shows as the index read it.
    #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct SearchLocation {
        pub key: String,
        pub text: String,
    }

    /// A block to open or show, through which block and with which editor
    /// when the request names them, and where in it when it names that.
    #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct OpenRequest {
        pub block_id: BlockId,
        pub block_type: BlockTypeId,
        pub via: Option<BlockId>,
        pub editor: Option<EditorId>,
        pub at: Option<SearchLocation>,
    }

    /// A block's version history, at a commit when named.
    #[derive(
        Clone,
        Copy,
        Debug,
        Eq,
        Hash,
        Ord,
        PartialEq,
        PartialOrd,
        Schema,
        ::serde::Serialize,
        ::serde::Deserialize,
    )]
    #[schema(unfrozen)]
    pub struct HistoryRequest {
        pub block_id: BlockId,
        pub commit: Option<CommitId>,
    }

    /// What the host asks a shell editor to show.
    #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen, closed)]
    pub enum ShowRequest {
        Block(OpenRequest),
        Panel(HostPanel),
        History(HistoryRequest),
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
        fn frames(&self) -> Stream<Vec<u8>>;
        /// A frame for the replica, in order with the editor's others. The
        /// host answers once it has taken the frame in; an editor sends no
        /// more than a stream window (items and bytes) of frames ahead of
        /// those answers, and keeps the rest until they come.
        async fn send(&self, frame: Vec<u8>);
    }

    /// An account that may view the editor's own block, or its author, and
    /// the name to show for it (`block-subject.members`). `verified` when the
    /// name is the one on the account's contact card, which this device
    /// verified, or the signed-in account's own; otherwise it is the name the
    /// account gave the server, which the server could have changed, and the
    /// editor marks it as unverified.
    #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct BlockMember {
        pub account: AccountId,
        pub name: String,
        pub verified: bool,
    }

    /// What a `block-watch` follows: the blocks a query lists, a block's undo
    /// history, the content stored at its head, an artifact block's state, or,
    /// of the editor's own block, its version control status (for a block that
    /// has one) or its members.
    #[derive(
        Clone,
        Copy,
        Debug,
        Eq,
        Hash,
        Ord,
        PartialEq,
        PartialOrd,
        Schema,
        ::serde::Serialize,
        ::serde::Deserialize,
    )]
    #[schema(unfrozen, closed)]
    pub enum BlockSubject {
        Blocks(BlockQuery),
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
    #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen, closed)]
    pub enum BlockValue {
        Blocks(Result<Vec<BlockInfo>, Failure>),
        History(BlockHistory),
        Head(Result<Option<StoredHead>, Failure>),
        Artifact(Option<ArtifactState>),
        Version(VersionStatus),
        Members(Result<Vec<BlockMember>, Failure>),
    }

    /// Follows a subject. `next` answers with its latest value once it differs
    /// from what it last answered, so the first answer is the current one; so
    /// does `search-watch`.
    #[resource]
    pub trait BlockWatch {
        #[constructor]
        fn new(subject: BlockSubject);
        async fn next(&self) -> BlockValue;
    }

    /// A document full-text search found (guides/blocks/host.md, "Search").
    #[derive(
        Clone, Debug, Default, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize,
    )]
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

    #[derive(
        Clone, Debug, Default, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize,
    )]
    #[schema(unfrozen)]
    pub struct SearchResults {
        /// The best first.
        pub hits: Vec<SearchHit>,
        /// Every edit this device made is indexed.
        pub complete: bool,
    }

    /// Full-text search over names and content, of everything the account views in the
    /// open organization or of `within`'s tree: words, `"quoted phrases"`, the last word
    /// a prefix. `next` answers again whenever an index it read changes.
    #[resource]
    pub trait SearchWatch {
        #[constructor]
        fn new(text: String, within: Option<BlockId>);
        async fn next(&self) -> SearchResults;
    }

    /// What the host asks the editor to show. `next` answers with every
    /// request since the last answer, in order; a request already waiting
    /// moves to the end instead of waiting twice.
    #[resource]
    pub trait ShowRequests {
        #[constructor]
        fn new();
        #[standing]
        async fn next(&self) -> Vec<ShowRequest>;
    }

    pub trait Blocks {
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
            parent: BlockLocation,
            defined: MetadataEntries,
            content: Option<be_block_store::WrittenContent>,
            owner_only: bool,
        );
        /// Gives a block content. With `replace`, replaces the content of a block
        /// the editor may edit; without, seeds a block the editor holds, unless it
        /// already has content. A part `content` reuses by its ref (a file the
        /// host stored for a drop on the editor) is resealed for the block.
        async fn write_content(
            block: BlockId,
            content_type: ContentTypeId,
            content: be_block_store::WrittenContent,
            replace: bool,
        );
    }
}

/// What an app asks of its host.
#[be_wasm_ops::interface(package = "be3:app")]
pub mod host {
    pub use super::types::Fonts;
    pub use super::types::Hello;
    pub use super::types::HelloAccepted;
    pub use super::types::InputBatch;
    pub use super::types::LayoutCommit;
    pub use super::types::ScreenLayout;
    pub use be_lib_ui_preferences::types::Preferences;

    /// The user's preferences. `next` answers with the latest once they differ
    /// from what it last answered, so the first answer is the current value.
    #[resource]
    pub trait PreferencesWatch {
        #[constructor]
        fn new();
        async fn next(&self) -> Preferences;
    }

    /// The local time's offset from UTC in seconds, watched like preferences.
    #[resource]
    pub trait UtcOffsetWatch {
        #[constructor]
        fn new();
        async fn next(&self) -> i32;
    }

    /// Faces the app draws with. `next` answers with every change since the
    /// last answer, merged: faces to add, or with `replace` the whole set.
    #[resource]
    pub trait FontsWatch {
        #[constructor]
        fn new();
        async fn next(&self) -> Fonts;
    }

    /// Input for the app's screens. `next` answers with the batches that
    /// arrived since the last answer, merged as `input-batch` says.
    #[resource]
    pub trait Input {
        #[constructor]
        fn new();
        #[standing]
        async fn next(&self) -> Vec<InputBatch>;
    }

    pub trait Host {
        /// The app's first call. Nothing else reaches it before the answer.
        async fn connect(hello: Hello) -> HelloAccepted;
        /// Where each screen the host asked for is drawn, after the screens changed.
        /// Standing: the host acks it lazily, with what it next sends the app (`Wire::acks`),
        /// and nothing in the app waits on the ack.
        #[standing]
        async fn layout(layout: ScreenLayout);
        /// What the frame `draw` asked for laid out, sent before the app paints
        /// it, so the host can place children and resize their apps while it
        /// paints. Every draw sends exactly one, before its answer.
        /// Standing: the host acks it lazily, with what it next sends the app (`Wire::acks`),
        /// and nothing in the app waits on the ack.
        #[standing]
        async fn laid_out(commit: LayoutCommit);
        /// Something changed that the next frame shows; the host answers with `draw`.
        /// The host answers input, `run-action`, `node-action` and `editor.hear`
        /// with a `draw` of its own, so the app need not ask for one for them.
        /// Standing: the host acks it lazily, with what it next sends the app (`Wire::acks`),
        /// and nothing in the app waits on the ack.
        #[standing]
        async fn frame_needed();
        /// Characters no face the app has can draw; the host answers with fonts.
        /// Standing: the host acks it lazily, with what it next sends the app (`Wire::acks`),
        /// and nothing in the app waits on the ack.
        #[standing]
        async fn missing_characters(characters: Vec<char>);
    }
}

/// What an app offers its host.
#[be_wasm_ops::interface(package = "be3:app", export)]
pub mod app {
    pub use super::accessibility::ActionRequest;
    pub use super::blocks::ChannelEvent;
    pub use super::blocks::HostingHere;
    pub use super::blocks::MemberEvent;
    pub use super::blocks::SearchLocation;
    pub use super::shell_types::DragOver;
    pub use super::shell_types::Focus;
    pub use super::types::ExportRequest;
    pub use super::types::Failure;
    pub use super::types::Opening;
    pub use super::types::PresentCommit;
    pub use super::types::ScreenRequest;
    pub use be_lib_ui_types::types::ClipBody;
    pub use be_wasm_ops::ids::BlockId;
    use be_wasm_schema::Schema;

    /// The user picked command `id` of the menu of the editor's view `view`
    /// (`shell-message.menu`), wherever the menu was shown. `anchor`, in host
    /// coordinates, is what the menu belongs to: the tab that shows the view,
    /// or the rect a parent placed the editor at when it has no tab; `none`
    /// when nothing of it is visible. A dialog the command opens points at it.
    #[derive(Clone, Debug, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct MenuChoice {
        pub view: crate::ViewId,
        pub id: String,
        pub anchor: Option<be_lib_geometry::Rect>,
    }

    /// What the instance that draws the window does for a block it shows:
    /// shows its sharing dialog, shows its Export dialog (placing a
    /// `child-content.export`), or closes it (the editor showing the block
    /// asked to close itself).
    #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen, closed)]
    pub enum ShellDialog {
        Share,
        Export(ExportRequest),
        Close,
    }

    /// A dialog the instance that draws the window draws.
    #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct DialogRequest {
        pub block: BlockId,
        pub dialog: ShellDialog,
    }

    /// Something that happened around an editor.
    #[derive(Clone, Debug, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen, closed)]
    pub enum EditorEvent {
        MenuPick(MenuChoice),
        /// The user asked for the details of a child the editor placed, from
        /// the child's bar.
        ChildDetails(crate::ChildId),
        /// The user focused a child the editor placed.
        ChildFocused(crate::ChildId),
        /// Whether the user may edit what the editor shows.
        SetEditable(bool),
        /// Whether the editor is presented full screen.
        PresentingChanged(bool),
        /// Whether the editor shows its user's presence to others.
        Presence(bool),
        /// Where the focus of the host is.
        FocusChanged(Focus),
        /// The user resized the editor.
        Resized(be_lib_geometry::Vec2),
        /// A block or files are dragged over the editor, or dropped on it; none
        /// when what was dragged over it left without being dropped.
        Drag(Option<DragOver>),
        /// The artifact settings the editor shows, saved.
        ArtifactSettings(Vec<u8>),
        /// The user asked to dismiss the dialog the editor is shown as: pressed
        /// Escape or back, or outside it. Sent only once the editor said it
        /// handles dismissal; it answers with `close-dialog`.
        Dismiss,
        /// Shows one of the dialogs the instance that draws the window draws.
        ShowDialog(DialogRequest),
        /// The block the editor shows was opened at a place in it: the editor
        /// selects it and brings it into view, where it supports a location.
        Reveal(SearchLocation),
        /// To a host component only: a member of its block's host channel came,
        /// spoke or went (guides/blocks/hosted.md, "Hosting").
        Member(MemberEvent),
        /// To an editor opened as a Join member only: its block's host channel
        /// opened, closed, or carried what the host said.
        Channel(ChannelEvent),
        /// Whether this device hosts the editor's block, and keeps hosting it;
        /// told when it changes, `no` included.
        Hosting(HostingHere),
    }

    /// An editor instance. Dropping it closes it.
    #[resource]
    pub trait Editor {
        #[constructor]
        fn new(opening: Opening);
        /// What happened around the editor, in the order it happened. Nothing
        /// answers: the editor takes each in turn. The host follows it with a
        /// `draw`, so the app need not call `frame-needed` for it.
        async fn hear(&self, events: Vec<EditorEvent>);
        /// Creates the block of the creation dialog the editor shows.
        async fn commit_creation(&self) -> Result<BlockId, Failure>;
        /// Generates the artifact the settings describe again.
        async fn regenerate_artifact(&self, data: Vec<u8>) -> Result<(), Failure>;
        /// Renders representation `format` of the editor's copy `serial`
        /// (`shell-message.copy`), which a paste asked for; none once the editor
        /// copied something else or cannot.
        async fn render_clip(&self, serial: u64, format: String) -> Option<ClipBody>;
    }

    pub trait App {
        /// Whether the host wants screens described to assistive technology.
        async fn describe(on: bool);
        /// Runs an action a screen described. The host follows it with a `draw`, so
        /// the app need not call `frame-needed` for it.
        async fn run_action(screen: crate::ScreenId, id: String);
        /// Runs an action assistive technology asks of a node a screen described.
        /// The host follows it with a `draw`, so the app need not call
        /// `frame-needed` for it.
        async fn node_action(screen: crate::ScreenId, request: ActionRequest);
        /// The screens the host shows, replacing the ones it showed before.
        async fn screens(screens: Vec<ScreenRequest>);
        /// Numbers the screens and views sent since the last configure; the frame
        /// that shows them carries the serial back.
        async fn configure(serial: u64);
        /// Draws a frame of every screen: the app lays it out, sends the host
        /// its `laid-out` commit, paints it, and answers with what it presented.
        /// `wall-micros` is the host's wall clock at `now-micros`, in
        /// microseconds since the Unix epoch: the app's wall clock, so a host
        /// that pins its own (a test) pins every app's too.
        async fn draw(now_micros: u64, wall_micros: u64, seen: bool) -> PresentCommit;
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
    pub use super::types::BlockLocation;
    pub use super::types::Failure;
    pub use be_lib_ui_types::types::FileFilter;
    pub use be_lib_ui_types::types::FileSave;
    pub use be_lib_ui_types::types::SavedFile;
    pub use be_lib_ui_types::types::StoredPick;
    pub use be_wasm_ops::access::AccessLevel;
    pub use be_wasm_ops::ids::AccountId;
    pub use be_wasm_ops::ids::BlockId;
    pub use be_wasm_ops::ids::BlockTypeId;
    pub use be_wasm_ops::ids::CommitId;
    use be_wasm_schema::Schema;

    /// A saved revision of a block: its commit, when it was saved in
    /// milliseconds since the epoch, and whether it is the block's head.
    #[derive(
        Clone,
        Copy,
        Debug,
        Eq,
        Hash,
        Ord,
        PartialEq,
        PartialOrd,
        Schema,
        ::serde::Serialize,
        ::serde::Deserialize,
    )]
    #[schema(unfrozen)]
    pub struct Revision {
        pub commit: CommitId,
        pub time: i64,
        pub current: bool,
    }

    /// A block's revisions as listed for an editor (`list-revisions`): `whole`,
    /// every one of them, or else what changed since the listing it named:
    /// the revisions new or changed, and the commits no longer listed. An
    /// editor names `sequence` to be told what changes after it.
    #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct RevisionsPage {
        pub sequence: u64,
        pub whole: bool,
        pub revisions: Vec<Revision>,
        pub removed: Vec<CommitId>,
    }

    /// Who has access to a block: what they were granted, if anything, and
    /// what they may do once their organization and the block's parents count.
    #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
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
    #[derive(
        Clone,
        Copy,
        Debug,
        Eq,
        Hash,
        Ord,
        PartialEq,
        PartialOrd,
        Schema,
        ::serde::Serialize,
        ::serde::Deserialize,
    )]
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
    #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct ShareLink {
        /// The link's id, which revoking it names.
        pub id: String,
        pub access: AccessLevel,
        pub admits: LinkAdmits,
        /// The link to send, when the signed-in account made it and keeps
        /// its code; empty otherwise.
        pub url: String,
        pub maker: AccountId,
        pub maker_name: String,
        /// For a link that admits one, the display name of the person it
        /// admitted, once they opened it; none before.
        pub opened_by: Option<String>,
    }

    /// Who has access to a block, whether its organization is a company, and
    /// how many blocks inside it set access of their own.
    #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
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
    #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct OfferedLevel {
        pub access: AccessLevel,
        pub name: String,
        pub line: String,
    }

    /// A block a file was imported into.
    #[derive(
        Clone,
        Copy,
        Debug,
        Eq,
        Hash,
        Ord,
        PartialEq,
        PartialOrd,
        Schema,
        ::serde::Serialize,
        ::serde::Deserialize,
    )]
    #[schema(unfrozen)]
    pub struct ImportedBlock {
        pub block_id: BlockId,
        pub block_type: BlockTypeId,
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

    /// A block a paste of `be3/blocks` placed (`paste-blocks`).
    #[derive(
        Clone,
        Copy,
        Debug,
        Eq,
        Hash,
        Ord,
        PartialEq,
        PartialOrd,
        Schema,
        ::serde::Serialize,
        ::serde::Deserialize,
    )]
    #[schema(unfrozen)]
    pub struct PastedBlock {
        pub block_id: BlockId,
        pub block_type: BlockTypeId,
        /// Whether the paste moved the block here, from the parent it was
        /// cut from; otherwise the editor adds a reference to it.
        pub moved: bool,
        /// The block a reference to it was cut from (`cut-blocks`), when this
        /// paste used up that cut and the block still holds the reference and
        /// may be changed. An editor that keeps references moves it out of
        /// there rather than adding another; without it, it adds one.
        pub cut_from: Option<BlockId>,
    }

    /// An agent bound to one block (`create-block-agent`): its account, and
    /// the credentials `be` signs in as it with, the JSON object
    /// `BE3_AGENT_CREDENTIALS` holds, recovery phrase and token included.
    #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct BlockAgent {
        pub agent: AccountId,
        pub credentials: String,
    }

    /// Where a `be` of the host's own build comes from (`terminal-host-binary`).
    #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct TerminalHostDownload {
        /// The deployment's copy of `be`, under its `data/{build}/be-{triple}/be`.
        pub url: String,
        /// Its SHA-256, lower-case hex, to check once downloaded.
        pub sha256: String,
    }

    /// One file of a development build's `be`, built on this machine.
    #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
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
    #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen, closed)]
    pub enum TerminalHostSource {
        Download(TerminalHostDownload),
        Files(Vec<TerminalHostFile>),
    }

    /// The `be` of the host's own build for one architecture, and the
    /// `build-info.json` to put beside it, which names the build to the
    /// server.
    #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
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
        /// Asks the user for a block file and imports it into `parent`, none when
        /// they cancel.
        async fn import_blocks(parent: BlockLocation) -> Result<Option<ImportedBlock>, Failure>;
        /// The editor cut references to `blocks` that it holds in `holder`. The
        /// host records the cut, not the clip, and only when `holder` may be
        /// changed: the first paste of a block whose parent `holder` was moves it
        /// there, and the first paste of any other block answers `cut-from`
        /// (`paste-blocks`). With no `blocks` the host forgets every cut, whatever
        /// `holder` is: a copy does this, so a paste after it links.
        async fn cut_blocks(blocks: Vec<BlockId>, holder: BlockId);
        /// The editor pastes `be3/blocks` into `parent`. The host answers with the
        /// blocks the editor may view, which it adds references to; a block cut
        /// from its parent and not yet pasted moves to `parent`. Every paste
        /// uses up the cut, so later ones add references.
        async fn paste_blocks(
            blocks: Vec<BlockId>,
            parent: BlockLocation,
        ) -> Result<Vec<PastedBlock>, Failure>;
        /// Copies `source` and everything inside it into `parent`.
        async fn copy_blocks(
            source: BlockId,
            parent: BlockLocation,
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
        ) -> Result<String, Failure>;
        /// Revokes the share link `link` on the block: everyone it granted loses
        /// that access.
        async fn revoke_share_link(block: BlockId, link: String) -> Result<(), Failure>;
        /// A contact link whose taker is granted `access` to the block.
        async fn make_contact_link(block: BlockId, access: AccessLevel) -> Result<String, Failure>;
        /// Makes an agent named `name` that reaches `block` and the blocks under
        /// it with Edit, and nothing else, for a program that hosts the block
        /// from a machine trusted less than the person's devices. Needs Manage on
        /// the block, which is the editor's own or one below it, and is denied
        /// unless the app's manifest sets `block_agents`. The app hands the
        /// credentials to the machine itself.
        async fn create_block_agent(block: BlockId, name: String) -> Result<BlockAgent, Failure>;
        /// A new token for an agent `create-block-agent` made, answered alone;
        /// every older token stops signing it in.
        async fn rotate_agent_token(agent: AccountId) -> Result<String, Failure>;
        /// Deletes an agent `create-block-agent` made.
        async fn remove_agent(agent: AccountId) -> Result<(), Failure>;
        /// Where to get `be` of the host's own build for a Linux machine of `arch`
        /// (`x86_64` or `arm64`), for a terminal host the app installs on a
        /// machine of its own (guides/terminal.md). A development build without
        /// one built fails naming what to build. Denied unless the app's manifest
        /// sets `block_agents`.
        async fn terminal_host_binary(arch: String) -> Result<TerminalHostBe, Failure>;
        /// The `build-info.json` a `be` of the host's own build carries, which
        /// names the build: what an app compares with the `be` a machine of its
        /// own runs, without `terminal-host-binary`'s bytes. Denied unless the
        /// app's manifest sets `block_agents`.
        async fn terminal_host_build() -> Result<String, Failure>;
        /// Sets how the signed-in account is notified about the block
        /// (`account.mutes-watch` follows every block's).
        async fn set_mute(block: BlockId, mode: NotifyMode) -> Result<(), Failure>;
        /// Turns pushes to this device on or off (`account.push-device-watch`
        /// follows them). Turning them on asks the person's permission, so it must
        /// follow their press; a refusal answers a failure.
        async fn set_push_device(on: bool) -> Result<(), Failure>;
        /// The shell lays out as on a phone, or no longer does. The host sets `frame-spec.phone` on
        /// every frame from it, and back to false when the shell changes. Any other app is answered
        /// with a failure, and changes nothing.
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
    #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct Header {
        pub name: String,
        pub value: String,
    }

    /// What `fetch` sends: any method a browser allows (`GET`, `POST`, ...),
    /// an `https://` URL the manifest's `network` reaches, and the body, empty
    /// for none. The host adds no credentials of its own; in a browser CORS
    /// applies as it does to the page.
    #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct Request {
        pub method: String,
        pub url: String,
        pub headers: Vec<Header>,
        pub body: Vec<u8>,
    }

    /// The status and headers of a response, whatever the status: a 404 or a
    /// 500 is a response, not a failure.
    #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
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
    pub use be_lib_ui_preferences::types::PreferenceLayer;
    pub use be_wasm_ops::ids::BlockId;
    use be_wasm_schema::Schema;

    /// Where the preferences an editor is drawn with come from, below the
    /// user's own: the system's and the developer's.
    #[derive(
        Clone,
        Copy,
        Debug,
        Default,
        Eq,
        Hash,
        Ord,
        PartialEq,
        PartialOrd,
        Schema,
        ::serde::Serialize,
        ::serde::Deserialize,
    )]
    #[schema(unfrozen)]
    pub struct HostPreferenceSources {
        pub system: PreferenceLayer,
        pub developer: PreferenceLayer,
    }

    /// What the account is in the organization open: an administrator of a
    /// company, a guest (it reaches only what share links gave it, and keeps
    /// nothing of its own there but its settings), or a member.
    #[derive(
        Clone,
        Copy,
        Debug,
        Default,
        Eq,
        Hash,
        Ord,
        PartialEq,
        PartialOrd,
        Schema,
        ::serde::Serialize,
        ::serde::Deserialize,
    )]
    #[schema(unfrozen, closed)]
    pub enum AccountRole {
        #[default]
        Member,
        Administrator,
        Guest,
    }

    /// The account's role in the organization open; none until the host knows
    /// which organization is open and what the account is there, so nothing is
    /// offered on a guess.
    #[resource]
    pub trait RoleWatch {
        #[constructor]
        fn new();
        async fn next(&self) -> Option<AccountRole>;
    }

    /// The base links to blocks are made from, empty on a local server.
    #[resource]
    pub trait LinkBaseWatch {
        #[constructor]
        fn new();
        async fn next(&self) -> String;
    }

    /// The system's and the developer's preference layers.
    #[resource]
    pub trait PreferenceSourcesWatch {
        #[constructor]
        fn new();
        async fn next(&self) -> HostPreferenceSources;
    }

    /// What the server keeps for the account against its quota, in bytes.
    #[derive(
        Clone,
        Copy,
        Debug,
        Eq,
        Hash,
        Ord,
        PartialEq,
        PartialOrd,
        Schema,
        ::serde::Serialize,
        ::serde::Deserialize,
    )]
    #[schema(unfrozen)]
    pub struct AccountStorage {
        /// Held by the blocks the account pays for.
        pub held: u64,
        /// Uploaded and not yet held by any block.
        pub pending: u64,
        /// None when there is no limit.
        pub quota: Option<u64>,
    }

    /// The account's storage, none until the server has said (or on a host
    /// with no server).
    #[resource]
    pub trait StorageUsageWatch {
        #[constructor]
        fn new();
        async fn next(&self) -> Option<AccountStorage>;
    }

    /// Which notifications about a block reach the signed-in account.
    #[derive(
        Clone,
        Copy,
        Debug,
        Eq,
        Hash,
        Ord,
        PartialEq,
        PartialOrd,
        Schema,
        ::serde::Serialize,
        ::serde::Deserialize,
    )]
    #[schema(unfrozen, closed)]
    pub enum NotifyMode {
        All,
        /// Only those that mention the account.
        Mentions,
        Off,
    }

    /// A block the account muted: its notifications set to other than `all`.
    #[derive(
        Clone,
        Copy,
        Debug,
        Eq,
        Hash,
        Ord,
        PartialEq,
        PartialOrd,
        Schema,
        ::serde::Serialize,
        ::serde::Deserialize,
    )]
    #[schema(unfrozen)]
    pub struct BlockMute {
        pub block: BlockId,
        pub mode: NotifyMode,
    }

    /// Whether this device shows notifications pushed to it.
    #[derive(
        Clone,
        Copy,
        Debug,
        Eq,
        Hash,
        Ord,
        PartialEq,
        PartialOrd,
        Schema,
        ::serde::Serialize,
        ::serde::Deserialize,
    )]
    #[schema(unfrozen, closed)]
    pub enum PushDevice {
        Off,
        On,
        /// The person refused the permission to show notifications; only the
        /// browser's own settings undo that.
        Denied,
    }

    /// This device's state, which `host-services.set-push-device` changes; none
    /// on a host that cannot receive pushes (no browser push service).
    #[resource]
    pub trait PushDeviceWatch {
        #[constructor]
        fn new();
        async fn next(&self) -> Option<PushDevice>;
    }

    /// Every block whose mode the account set to other than `all`, which
    /// every other block is; none until the server has said (or on a host with
    /// no server). Changes made on other devices arrive as the server tells
    /// the host.
    #[resource]
    pub trait MutesWatch {
        #[constructor]
        fn new();
        async fn next(&self) -> Option<Vec<BlockMute>>;
    }
}

/// The account's contacts, watched only by the shell's editor.
#[be_wasm_ops::interface(package = "be3:app")]
pub mod contacts {
    pub use be_wasm_ops::ids::AccountId;
    use be_wasm_schema::Schema;

    #[derive(
        Clone, Debug, Default, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize,
    )]
    #[schema(unfrozen)]
    pub struct HostContact {
        pub account: AccountId,
        pub display_name: String,
        pub email: String,
        pub verified: bool,
    }

    #[resource]
    pub trait ContactsWatch {
        #[constructor]
        fn new();
        async fn next(&self) -> Vec<HostContact>;
    }
}

/// What the host tells an editor instance about the docks it declares and
/// the docks of the children it placed. What the instance says back travels
/// in its frames, as `dock-message`s.
#[be_wasm_ops::interface(package = "be3:app")]
pub mod dock {
    pub use super::types::DockDeclaration;
    pub use super::types::DockHosted;
    pub use super::types::DockRequest;
    pub use super::types::DockTabPath;
    use be_wasm_schema::Schema;

    #[derive(Clone, Debug, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct DockHostedView {
        pub view: crate::ViewId,
        pub hosted: Option<DockHosted>,
    }

    #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct DockClosedTab {
        pub view: crate::ViewId,
        pub tab: DockTabPath,
    }

    /// A docked child's dock, or its withdrawal. `epoch` grows with every
    /// one the host sends for the child, and the instance names the last it
    /// heard in each `dock-child-hosted` for the child, so the host can tell
    /// an answer to this one from one sent before it arrived.
    #[derive(Clone, Debug, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct DockDeclaredChild {
        pub child: crate::ChildId,
        pub declaration: Option<DockDeclaration>,
        pub epoch: u64,
    }

    /// `owner` leads from the child to the instance that asked, whose
    /// spliced group a `restore` replaces; the request's paths and keys are
    /// the child's.
    #[derive(Clone, Debug, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct DockChildRequest {
        pub child: crate::ChildId,
        pub owner: Vec<crate::ChildId>,
        pub request: DockRequest,
    }

    /// For a docked view of the instance: what the root shows of its own
    /// tabs (`none` until the root hosts it, and again once it lets go) and
    /// the user closing one of them. A pick from a tab's menu arrives as the
    /// editor's `menu-pick` of the tab's view. For the root, of each docked child it
    /// placed: the child's latest declaration with its descendants' spliced
    /// in (`none` once it withdrew it or closed), and what the child or a
    /// descendant asks of the dock.
    #[derive(Clone, Debug, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen, closed)]
    pub enum DockUpdate {
        Hosted(DockHostedView),
        Close(DockClosedTab),
        Child(DockDeclaredChild),
        ChildRequest(DockChildRequest),
    }

    /// The dock updates of an instance. `next` answers with every update
    /// since the last answer, in order, except that a `hosted` for a view
    /// or a `child` for a child replaces one still waiting, at the end.
    #[resource]
    pub trait DockWatch {
        #[constructor]
        fn new(instance: crate::EditorInstanceId);
        async fn next(&self) -> Vec<DockUpdate>;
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
        #[derive(
            Clone, Debug, Default, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize,
        )]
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
    /// raises, bell, full screen ask, notice and menu ask. It closes one with
    /// `close-child` and gives it the keyboard by asking in its placement
    /// (`keyboard-ask`); a window placed nowhere is suspended.
    #[be_wasm_ops::interface(package = "be3:desktop")]
    pub mod windows {
        use be_wasm_schema::Schema;

        /// Where a window came from: the program the desktop launched, the command
        /// it ran and the launch it answers.
        #[derive(
            Clone, Debug, Default, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize,
        )]
        #[schema(unfrozen)]
        pub struct WindowOrigin {
            pub program: Option<String>,
            pub command: Vec<String>,
            pub launch: Option<u64>,
        }

        /// What an entry is: a program's window, or one whole display.
        #[derive(
            Clone,
            Copy,
            Debug,
            Default,
            Eq,
            Hash,
            Ord,
            PartialEq,
            PartialOrd,
            Schema,
            ::serde::Serialize,
            ::serde::Deserialize,
        )]
        #[schema(unfrozen, closed)]
        pub enum WindowKind {
            #[default]
            Window,
            Display,
        }

        /// What a shell needs to place a window and match it to a tab it keeps
        /// for a program that is not running.
        #[derive(Clone, Debug, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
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

        #[resource]
        pub trait WindowsWatch {
            #[constructor]
            fn new();
            async fn next(&self) -> Vec<HostWindow>;
        }

        /// A program with a window open, without the window, which only the shell
        /// sees: what an app that names programs (the input remaps) offers to pick.
        #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
        #[schema(unfrozen)]
        pub struct OpenProgram {
            pub program_id: String,
            pub command: Vec<String>,
        }

        /// The programs with windows open, each once, for any app.
        #[resource]
        pub trait OpenProgramsWatch {
            #[constructor]
            fn new();
            async fn next(&self) -> Vec<OpenProgram>;
        }

        /// Answered only where the host shows no window or display until the person picks it
        /// (Windows, where be-host owns none of them): true there. A shell then offers to add a
        /// window or display (`pickable-windows-watch`, `pick`) and to stop showing one (`unpick`).
        /// Where every program window is the host's own (a compositor), each is listed as it opens.
        #[resource]
        pub trait PicksWindowsWatch {
            #[constructor]
            fn new();
            async fn next(&self) -> bool;
        }

        /// A window or display the host could show, in `pickable-windows-watch`.
        #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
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

        /// What can be picked: every window and display the host could show and does not yet,
        /// displays first. The host looks for them only while some shell watches this, keeping the
        /// list current; once none does it drops the list and stops whatever kept it, so open it
        /// with `watch_while`, only while a picker shows. Answered where `picks-windows-watch` is.
        #[resource]
        pub trait PickableWindowsWatch {
            #[constructor]
            fn new();
            async fn next(&self) -> Vec<PickableWindow>;
        }

        /// Whether the system keeps Super's chords for itself, as Windows does, so the
        /// shell's window keys use Ctrl+Alt in their place; answered only where it does.
        #[resource]
        pub trait SuperKeptWatch {
            #[constructor]
            fn new();
            async fn next(&self) -> bool;
        }

        pub trait Windows {
            /// Shows the window or display numbered `id` in the open `pickable-windows-watch`, listing
            /// it in `windows-watch`. A window answers `launch` as its `origin.launch`, so it fills the
            /// tab kept under that launch id. Dropped once the watch has closed.
            async fn pick(id: u64, launch: Option<u64>);
            /// Stops showing `window`, a window or display the host shows because it was picked or
            /// its program was launched from the shell: it leaves `windows-watch`, with its dialogs.
            async fn unpick(window: crate::HostWindowId);
        }
    }

    /// The pointing devices and the input remaps of the session.
    #[be_wasm_ops::interface(package = "be3:desktop")]
    pub mod input {
        pub use be_lib_ui_preferences::types::InputDevice;
        pub use be_lib_ui_preferences::types::PointerSettings;
        use be_wasm_schema::Schema;

        #[derive(Clone, Debug, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
        #[schema(unfrozen)]
        pub struct HostInputDevice {
            pub device: InputDevice,
            /// What the device does before the user changes it.
            pub defaults: PointerSettings,
            /// Set for a touchscreen or a pen, whose touches land on a display.
            pub pointing: Option<Pointing>,
        }

        #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
        #[schema(unfrozen)]
        pub struct Pointing {
            /// The id of the display the device lands on until the user chooses one;
            /// none while it spans every display, as a tablet with no screen does.
            pub automatic: Option<String>,
        }

        /// Whether the session remaps input, and whether the remapping stopped.
        #[derive(
            Clone,
            Copy,
            Debug,
            Default,
            Eq,
            Hash,
            Ord,
            PartialEq,
            PartialOrd,
            Schema,
            ::serde::Serialize,
            ::serde::Deserialize,
        )]
        #[schema(unfrozen, closed)]
        pub enum RemapState {
            #[default]
            Off,
            On,
            Stopped,
        }

        #[resource]
        pub trait InputDevicesWatch {
            #[constructor]
            fn new();
            async fn next(&self) -> Vec<HostInputDevice>;
        }

        /// Answered only where the session filters input before programs see it: the Linux login
        /// session. Elsewhere it is never offered.
        #[resource]
        pub trait RemapsWatch {
            #[constructor]
            fn new();
            async fn next(&self) -> RemapState;
        }

        /// A wheel notch, by the way it turned.
        #[derive(
            Clone,
            Copy,
            Debug,
            Eq,
            Hash,
            Ord,
            PartialEq,
            PartialOrd,
            Schema,
            ::serde::Serialize,
            ::serde::Deserialize,
        )]
        #[schema(unfrozen, closed)]
        pub enum WheelTurn {
            Up,
            Down,
            Left,
            Right,
        }

        #[derive(
            Clone,
            Copy,
            Debug,
            Eq,
            Hash,
            Ord,
            PartialEq,
            PartialOrd,
            Schema,
            ::serde::Serialize,
            ::serde::Deserialize,
        )]
        #[schema(unfrozen, closed)]
        pub enum CapturedTrigger {
            /// A key or button, by Linux input code (buttons from 0x100).
            Source(u16),
            Wheel(WheelTurn),
        }

        /// A chord the session caught for a remap editor.
        #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
        #[schema(unfrozen)]
        pub struct CapturedChord {
            /// Keys and buttons held when it was caught, by Linux input code, in the order pressed.
            pub held: Vec<u16>,
            pub trigger: CapturedTrigger,
        }

        /// What an input capture has seen so far.
        #[derive(
            Clone, Debug, Default, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize,
        )]
        #[schema(unfrozen)]
        pub struct InputCapture {
            /// Keys and buttons held now, in the order pressed, for the editor to show while it waits.
            pub held: Vec<u16>,
            /// The chord caught, once there is one; the capture then ends.
            pub chord: Option<CapturedChord>,
        }

        /// While an editor watches this, the session catches key, button and wheel input before
        /// remapping and gives it to the editor instead of to the remapper and programs. Answered
        /// where `remaps-watch` is; open it with `Editor::watch_while`, since a watch's opening
        /// starts a capture.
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
        #[resource]
        pub trait InputCaptureWatch {
            #[constructor]
            fn new();
            async fn next(&self) -> InputCapture;
        }

        /// Which of the input settings that are not a device's own take effect in the session.
        #[derive(
            Clone,
            Copy,
            Debug,
            Default,
            Eq,
            Hash,
            Ord,
            PartialEq,
            PartialOrd,
            Schema,
            ::serde::Serialize,
            ::serde::Deserialize,
        )]
        #[schema(unfrozen)]
        pub struct InputReach {
            /// The keymap and key repeat: for the keyboards the session reads, and the programs it hosts.
            pub keyboard: bool,
            /// Middle-click paste, for the programs the session hosts.
            pub middle_click_paste: bool,
        }

        /// Answered only where some of them do. The pointers' settings take effect where
        /// `input-devices-watch` is answered.
        #[resource]
        pub trait InputReachWatch {
            #[constructor]
            fn new();
            async fn next(&self) -> InputReach;
        }

        /// One of the layouts the keymap holds.
        #[derive(
            Clone, Debug, Default, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize,
        )]
        #[schema(unfrozen)]
        pub struct KeyboardLayout {
            /// Its name, as the keymap gives it: "English (US)", "German".
            pub name: String,
            /// A short label for an indicator, upper case: "EN", "DE".
            pub label: String,
        }

        /// The keymap's layouts and the one keys type in.
        #[derive(
            Clone, Debug, Default, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize,
        )]
        #[schema(unfrozen)]
        pub struct KeyboardLayouts {
            /// In the order the keymap's settings list them.
            pub layouts: Vec<KeyboardLayout>,
            /// The index in `layouts` of the active one.
            pub active: u32,
        }

        /// Answered where the keymap takes effect (`input-reach`'s `keyboard`).
        #[resource]
        pub trait KeyboardLayoutsWatch {
            #[constructor]
            fn new();
            async fn next(&self) -> KeyboardLayouts;
        }

        pub trait Input {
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
        #[derive(Clone, Debug, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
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

        #[resource]
        pub trait DisplaysWatch {
            #[constructor]
            fn new();
            async fn next(&self) -> Vec<HostDisplay>;
        }

        /// Whether the session shows the desktop's bar, where the display settings put buttons;
        /// answered only where it does.
        #[resource]
        pub trait DesktopBarWatch {
            #[constructor]
            fn new();
            async fn next(&self) -> bool;
        }

        #[derive(
            Clone,
            Copy,
            Debug,
            Eq,
            Hash,
            Ord,
            PartialEq,
            PartialOrd,
            Schema,
            ::serde::Serialize,
            ::serde::Deserialize,
        )]
        #[schema(unfrozen, closed)]
        pub enum ScreenSide {
            Top,
            Bottom,
            Left,
            Right,
        }

        /// A stretch of `side` of `display`, from `start` to `end` along it, all in desktop points,
        /// that relative pointer motion cannot cross, whether the desktop ends there or another
        /// display begins. Absolute pointers (tablets) and a locked pointer pass it.
        #[derive(
            Clone, Copy, Debug, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize,
        )]
        #[schema(unfrozen)]
        pub struct ScreenWall {
            pub id: u32,
            pub display: be_lib_geometry::Rect,
            pub side: ScreenSide,
            pub start: f32,
            pub end: f32,
        }

        /// A rect of the desktop, in desktop points, where the shell hears the pointer and fingers.
        /// With `captures-touch`, a finger landing in it is the shell's until it lifts and never
        /// reaches what is under it.
        #[derive(
            Clone, Copy, Debug, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize,
        )]
        #[schema(unfrozen)]
        pub struct ScreenRegion {
            pub id: u32,
            pub rect: be_lib_geometry::Rect,
            pub captures_touch: bool,
        }

        /// Everything the shell watches the pointer and fingers at, set as one.
        #[derive(Clone, Debug, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
        #[schema(unfrozen)]
        pub struct ScreenInput {
            pub walls: Vec<ScreenWall>,
            pub regions: Vec<ScreenRegion>,
        }

        /// `against`: the pointer rests against the wall. `pushed`: how far relative motion that
        /// began with the pointer against it has run on past it, in all, in points; it only grows, so
        /// a reader that misses changes still sees all of it.
        #[derive(
            Clone, Copy, Debug, Default, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize,
        )]
        #[schema(unfrozen)]
        pub struct ScreenWallState {
            pub id: u32,
            pub against: bool,
            pub pushed: f32,
        }

        /// `pointer`: the pointer is in the region. `touch-downs` counts fingers that landed in it.
        /// `touch` is where the finger it captured is, while one is down; when that finger lifts,
        /// `lifts` counts one more and `lifted` is where it lifted (nothing when it was cancelled).
        #[derive(
            Clone, Copy, Debug, Default, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize,
        )]
        #[schema(unfrozen)]
        pub struct ScreenRegionState {
            pub id: u32,
            pub pointer: bool,
            pub touch_downs: u32,
            pub touch: Option<be_lib_geometry::Pos2>,
            pub lifts: u32,
            pub lifted: Option<be_lib_geometry::Pos2>,
        }

        /// Each wall and region as it stands, and `touch-downs`, every finger that landed on a
        /// display. A wall or region keeps its counts while its `id` stays.
        #[derive(
            Clone, Debug, Default, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize,
        )]
        #[schema(unfrozen)]
        pub struct ScreenInputState {
            pub walls: Vec<ScreenWallState>,
            pub regions: Vec<ScreenRegionState>,
            pub touch_downs: u32,
        }

        /// Answered only where the host moves the pointer itself (a login session).
        #[resource]
        pub trait ScreenInputWatch {
            #[constructor]
            fn new();
            async fn next(&self) -> ScreenInputState;
        }

        pub trait Displays {
            /// Replaces the walls and regions the shell watches.
            async fn set_screen_input(input: ScreenInput);
        }
    }

    /// Locking the screen and ending the session.
    #[be_wasm_ops::interface(package = "be3:desktop")]
    pub mod power {
        use be_wasm_schema::Schema;

        #[derive(
            Clone,
            Copy,
            Debug,
            Eq,
            Hash,
            Ord,
            PartialEq,
            PartialOrd,
            Schema,
            ::serde::Serialize,
            ::serde::Deserialize,
        )]
        #[schema(unfrozen, closed)]
        pub enum PowerAction {
            Lock,
            Suspend,
            Restart,
            PowerOff,
            LogOut,
        }

        /// How the session is ending: be-host's window or the shell closing, or a power action.
        #[derive(
            Clone,
            Copy,
            Debug,
            Eq,
            Hash,
            Ord,
            PartialEq,
            PartialOrd,
            Schema,
            ::serde::Serialize,
            ::serde::Deserialize,
        )]
        #[schema(unfrozen, closed)]
        pub enum SessionEnd {
            Close,
            LogOut,
            Restart,
            PowerOff,
        }

        /// What the person chose while the session waits for its programs to close.
        #[derive(
            Clone,
            Copy,
            Debug,
            Eq,
            Hash,
            Ord,
            PartialEq,
            PartialOrd,
            Schema,
            ::serde::Serialize,
            ::serde::Deserialize,
        )]
        #[schema(unfrozen, closed)]
        pub enum EndingAnswer {
            /// Stop ending: the programs still open stay open.
            Cancel,
            /// End now, with the programs still open.
            EndNow,
        }

        /// Which power actions the session may take now, whether the host runs
        /// the login session (without it only locking is possible), and how the
        /// session is ending, if it is.
        #[derive(
            Clone,
            Copy,
            Debug,
            Default,
            Eq,
            Hash,
            Ord,
            PartialEq,
            PartialOrd,
            Schema,
            ::serde::Serialize,
            ::serde::Deserialize,
        )]
        #[schema(unfrozen)]
        pub struct PowerAvailability {
            pub lock: bool,
            pub suspend: bool,
            pub restart: bool,
            pub power_off: bool,
            pub log_out: bool,
            pub session: bool,
            pub ending: Option<SessionEnd>,
        }

        #[resource]
        pub trait PowerWatch {
            #[constructor]
            fn new();
            async fn next(&self) -> PowerAvailability;
        }

        pub trait Power {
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
        #[derive(
            Clone, Copy, Debug, Default, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize,
        )]
        #[schema(unfrozen)]
        pub struct MediaLevel {
            pub level: f32,
            pub muted: bool,
        }

        #[derive(
            Clone, Debug, Default, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize,
        )]
        #[schema(unfrozen)]
        pub struct AudioOutput {
            pub id: String,
            pub name: String,
        }

        #[derive(
            Clone, Debug, Default, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize,
        )]
        #[schema(unfrozen)]
        pub struct MediaLevels {
            pub output: Option<MediaLevel>,
            pub input: Option<MediaLevel>,
            pub brightness: Option<f32>,
            pub outputs: Vec<AudioOutput>,
            pub default_output: Option<String>,
        }

        #[derive(
            Clone,
            Copy,
            Debug,
            Eq,
            Hash,
            Ord,
            PartialEq,
            PartialOrd,
            Schema,
            ::serde::Serialize,
            ::serde::Deserialize,
        )]
        #[schema(unfrozen, closed)]
        pub enum PlayerCommand {
            PlayPause,
            Next,
            Previous,
            Stop,
        }

        #[derive(Clone, Debug, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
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

        #[resource]
        pub trait MediaWatch {
            #[constructor]
            fn new();
            async fn next(&self) -> MediaLevels;
        }

        pub trait Media {
            async fn request(request: MediaRequest);
        }
    }

    /// Wi-Fi networks and the connection to one.
    #[be_wasm_ops::interface(package = "be3:desktop")]
    pub mod wifi {
        use be_wasm_schema::Schema;

        #[derive(
            Clone,
            Copy,
            Debug,
            Default,
            Eq,
            Hash,
            Ord,
            PartialEq,
            PartialOrd,
            Schema,
            ::serde::Serialize,
            ::serde::Deserialize,
        )]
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

        #[derive(
            Clone, Debug, Default, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize,
        )]
        #[schema(unfrozen)]
        pub struct WifiNetwork {
            pub ssid: String,
            /// From 0 to 100.
            pub strength: u8,
            pub security: WifiSecurity,
            pub saved: bool,
        }

        #[derive(
            Clone, Debug, Default, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize,
        )]
        #[schema(unfrozen, closed)]
        pub enum WifiLink {
            #[default]
            Disconnected,
            Connecting(String),
            Connected(String),
        }

        #[derive(
            Clone, Debug, Default, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize,
        )]
        #[schema(unfrozen)]
        pub struct WifiStatus {
            pub available: bool,
            pub enabled: bool,
            pub link: WifiLink,
            pub networks: Vec<WifiNetwork>,
            pub failed: Option<String>,
        }

        #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
        #[schema(unfrozen, closed)]
        pub enum WifiRequest {
            SetEnabled(bool),
            Scan,
            Connect {
                ssid: String,
                password: Option<String>,
            },
            JoinHidden {
                ssid: String,
                security: WifiSecurity,
                password: Option<String>,
            },
            Disconnect,
        }

        #[resource]
        pub trait WifiWatch {
            #[constructor]
            fn new();
            async fn next(&self) -> WifiStatus;
        }

        pub trait Wifi {
            async fn request(request: WifiRequest);
        }
    }

    /// An e-paper display.
    #[be_wasm_ops::interface(package = "be3:desktop")]
    pub mod epaper {
        /// Whether the session draws on e-paper; answered only where it does.
        #[resource]
        pub trait EpaperWatch {
            #[constructor]
            fn new();
            async fn next(&self) -> bool;
        }

        pub trait Epaper {
            /// Redraws the whole panel, clearing what earlier frames left on it.
            async fn refresh();
        }
    }

    /// Notifications programs send, which the desktop shows and answers.
    #[be_wasm_ops::interface(package = "be3:desktop")]
    pub mod notifications {
        pub use super::types::HostImage;
        use be_wasm_schema::Schema;

        #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
        #[schema(unfrozen)]
        pub struct HostNotificationAction {
            pub key: String,
            pub label: String,
        }

        #[derive(
            Clone,
            Copy,
            Debug,
            Eq,
            Hash,
            Ord,
            PartialEq,
            PartialOrd,
            Schema,
            ::serde::Serialize,
            ::serde::Deserialize,
        )]
        #[schema(unfrozen, closed)]
        pub enum NotificationUrgency {
            Low,
            Normal,
            Critical,
        }

        #[derive(
            Clone, Debug, Default, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize,
        )]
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

        #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
        #[schema(unfrozen, closed)]
        pub enum NotificationRequest {
            Notify(IncomingNotification),
            Close(u32),
        }

        /// The requests the desktop has not reported it received, by serial.
        #[derive(
            Clone, Debug, Default, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize,
        )]
        #[schema(unfrozen)]
        pub struct NotificationInbox {
            pub requests: Vec<(u64, NotificationRequest)>,
        }

        #[derive(
            Clone,
            Copy,
            Debug,
            Eq,
            Hash,
            Ord,
            PartialEq,
            PartialOrd,
            Schema,
            ::serde::Serialize,
            ::serde::Deserialize,
        )]
        #[schema(unfrozen, closed)]
        pub enum NotificationCloseReason {
            Expired,
            Dismissed,
            Closed,
        }

        #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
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
        #[derive(
            Clone, Debug, Default, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize,
        )]
        #[schema(unfrozen)]
        pub struct NotificationReport {
            pub received: Option<u64>,
            pub signals: Vec<NotificationSignal>,
            pub kept: Vec<u32>,
        }

        #[resource]
        pub trait NotificationsWatch {
            #[constructor]
            fn new();
            async fn next(&self) -> NotificationInbox;
        }

        pub trait Notifications {
            async fn report(report: NotificationReport);
        }
    }

    /// Whether the screen is locked.
    #[be_wasm_ops::interface(package = "be3:desktop")]
    pub mod screen_lock {
        #[resource]
        pub trait ScreenLockedWatch {
            #[constructor]
            fn new();
            async fn next(&self) -> bool;
        }
    }

    /// The programs installed, and starting them.
    #[be_wasm_ops::interface(package = "be3:desktop")]
    pub mod programs {
        pub use super::types::HostImage;
        use be_wasm_schema::Schema;

        #[derive(
            Clone, Debug, Default, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize,
        )]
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
        #[derive(
            Clone, Debug, Default, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize,
        )]
        #[schema(unfrozen)]
        pub struct ProgramCatalog {
            pub listed: bool,
            pub programs: Vec<HostProgram>,
            pub shell: Vec<String>,
        }

        #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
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

        #[resource]
        pub trait ProgramsWatch {
            #[constructor]
            fn new();
            async fn next(&self) -> ProgramCatalog;
        }

        pub trait Programs {
            async fn request(action: ProgramAction);
        }
    }

    /// The status notifier items programs show, and their menus.
    #[be_wasm_ops::interface(package = "be3:desktop")]
    pub mod tray {
        pub use super::types::HostImage;
        use be_wasm_schema::Schema;

        #[derive(
            Clone,
            Copy,
            Debug,
            Eq,
            Hash,
            Ord,
            PartialEq,
            PartialOrd,
            Schema,
            ::serde::Serialize,
            ::serde::Deserialize,
        )]
        #[schema(unfrozen, closed)]
        pub enum TrayStatus {
            Passive,
            Active,
            NeedsAttention,
        }

        #[derive(
            Clone,
            Copy,
            Debug,
            Default,
            Eq,
            Hash,
            Ord,
            PartialEq,
            PartialOrd,
            Schema,
            ::serde::Serialize,
            ::serde::Deserialize,
        )]
        #[schema(unfrozen, closed)]
        pub enum TrayToggle {
            #[default]
            None,
            Check(bool),
            Radio(bool),
        }

        /// An entry of an item's menu, after its parent: one deeper than the
        /// submenu it is in.
        #[derive(
            Clone, Debug, Default, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize,
        )]
        #[schema(unfrozen)]
        pub struct TrayMenuItem {
            pub depth: u32,
            pub id: i32,
            pub label: String,
            pub separator: bool,
            pub enabled: bool,
            pub toggle: TrayToggle,
        }

        #[derive(
            Clone, Debug, Default, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize,
        )]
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
        #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
        #[schema(unfrozen)]
        pub struct TrayClick {
            pub item: String,
            pub x: i32,
            pub y: i32,
        }

        #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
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

        #[resource]
        pub trait TrayWatch {
            #[constructor]
            fn new();
            async fn next(&self) -> Vec<HostTrayItem>;
        }

        pub trait Tray {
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
        pub use be_wasm_ops::ids::Uuid;
        use be_wasm_schema::Schema;

        #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
        #[schema(unfrozen, closed)]
        pub enum PerformanceMeasurement {
            Duration { name: String, nanoseconds: u64 },
            Count { name: String, count: u64 },
        }

        /// A template of a debugging editor, which a picker lists apart: the
        /// editor that declares it and the template's id.
        #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
        #[schema(unfrozen)]
        pub struct DebugTemplate {
            pub editor: Uuid,
            pub template: String,
        }

        /// The templates of the host's catalog that are for debugging, watched
        /// like the catalog.
        #[resource]
        pub trait DebugTemplatesWatch {
            #[constructor]
            fn new();
            async fn next(&self) -> Vec<DebugTemplate>;
        }

        pub trait Debug {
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
        Dock(dock::embed::Call),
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
                Dock dock,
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
            /// each an interface's `METHODS`: what a host relaying its frames tells ops apart by
            /// (`ops::open::Kinds`).
            pub fn interfaces() -> Vec<&'static [ops::Method]> {
                vec![$($($module)::+::METHODS,)* crate::app::METHODS, crate::debug::paintings::METHODS]
            }

            /// The latest-value watches of every interface.
            pub fn watches() -> impl Iterator<Item = &'static ops::Watching> {
                std::iter::empty()$(.chain($($module)::+::WATCHES))*
            }

            /// The name of the method `method` is, of whichever interface.
            pub fn method_name(method: ops::MethodId) -> Option<&'static str> {
                None$(.or_else(|| $($module)::+::method_name(method)))*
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

pub use accessibility::DescribedAction;
pub use app::ShellDialog;
/// Content an editor hands the host in its written form (`blocks.create-block`, `write-content`).
pub use be_block_store::WrittenContent;
/// The fonts a host bundles, which it tells an app and a root (be3:ui's).
pub use be_lib_ui_types::{FontFace, FontRole, Fonts};
pub use be_wasm_ops as ops;
pub use be_wasm_ops::access::AccessLevel;
pub use blocks::{
    ArtifactAction, ArtifactState, BlockCommand, BlockInfo, BlockMember, BlockMetadata, BlockQuery,
    ConflictSide, SearchHit, SearchLocation, SearchResults, StoredHead, VersionBranch,
    VersionChange, VersionChangeKind, VersionCommand, VersionCommit, VersionOperation,
    VersionStatus,
};
pub use debug::debug::{DebugTemplate, PerformanceMeasurement};
pub use dock::guest::DockWatch;
pub use dock::{DockChildRequest, DockClosedTab, DockDeclaredChild, DockHostedView, DockUpdate};
pub use host_services::{
    AccessGrant, AccessListing, BlockAgent, ImportedBlock, LinkAdmits, OfferedLevel, PastedBlock,
    Revision, RevisionsPage, ShareLink, TerminalHostBe, TerminalHostDownload, TerminalHostFile,
    TerminalHostSource,
};
pub use shell_types::ChildStatus;
pub use shell_types::{
    ArtifactDescription, AudioCommand, AudioSource, AudioStatus, Catalog, ChildPreview,
    CreationProgress, DialogAnswer, DialogStatus, DropAction, EditorDescriptor, ExporterDescriptor,
    FitArea, OfferedClipItem, PreviewImage, Stopped, TemplateDescriptor, ViewChange, WebViewEvent,
};
pub use types::{
    AnchorSpace, AnchoredPlacement, ChildContent, ChildLayer, ChildMode, ChildPlacement,
    ChildPlacements, DialogFrame, Failure, FrameChrome, FrameReport, FrameSpec, Hello,
    HelloAccepted, HostPanel, HostTransform, HostView, InputBatch, Insets, LayoutCommit, MenuAsk,
    Occluder, OpenArtifact, OpenBlock, OpenCreation, OpenHost, OpenJoin, Opening, OpeningKind,
    Picture, PresentCommit, PresentedFrame, PressClaim, ScreenDamage, ScreenLayout,
    ScreenPlacement, ScreenRequest, ScreenWindow, Scrim, SurfaceFormat, SurfaceRect, SurfaceSpec,
    SurfaceSupport, TimedInput, TopBar, ViewAnchor, ViewEdge, ViewFrame, ViewPlacement, ViewSize,
    ViewportMetrics,
};
pub use types::{
    BlockFilter, BlockLocation, BlockPick, ExportRequest, OpenExport, OpenPicker, OpenRename,
    PickedBlock,
};
pub use types::{
    DockAlign, DockBar, DockBarEdge, DockBarHide, DockBarMove, DockBarPlace, DockBarPlacement,
    DockBarWindow, DockChild, DockChildClose, DockChildHosted, DockChildPick, DockCompact,
    DockCover, DockDeclaration, DockDeclare, DockDialog, DockDirection, DockDragStage, DockEdge,
    DockFullscreen, DockGroup, DockHold, DockHome, DockHosted, DockItem, DockItemKind, DockLayout,
    DockMessage, DockMode, DockOutside, DockOutsidePane, DockOutsidePlace, DockPane, DockPlace,
    DockPlacedBar, DockRequest, DockSplit, DockSplitSize, DockTab, DockTabPath, DockTree,
    DockViewRequest, DockWindow,
};
pub use types::{
    MenuCheck, MenuCommand, MenuHeading, MenuItem, MenuItemKind, MenuPin, PaletteMode,
};
pub use types::{
    ViewRef, WindowEdge, WindowOpen, WindowOver, WindowPlace, WindowPlacement, WindowRequest,
    WindowResize, WindowResizeBegin,
};

pub use account::AccountStorage;
pub use account::HostPreferenceSources;
pub use account::guest::{
    LinkBaseWatch, MutesWatch, PreferenceSourcesWatch, PushDeviceWatch, RoleWatch,
    StorageUsageWatch,
};
pub use account::{AccountRole, BlockMute, NotifyMode, PushDevice};
pub use be_wasm_ops::Watched;
pub use contacts::HostContact;
pub use contacts::guest::ContactsWatch;
pub use desktop::{
    displays::guest::{DesktopBarWatch, DisplaysWatch, ScreenInputWatch},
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
    windows::guest::{
        OpenProgramsWatch, PickableWindowsWatch, PicksWindowsWatch, SuperKeptWatch, WindowsWatch,
    },
};
pub use desktop::{
    displays::{
        HostDisplay, ScreenInput, ScreenInputState, ScreenRegion, ScreenRegionState, ScreenSide,
        ScreenWall, ScreenWallState,
    },
    input::{
        CapturedChord, CapturedTrigger, HostInputDevice, InputCapture, InputReach, KeyboardLayout,
        KeyboardLayouts, Pointing, RemapState, WheelTurn,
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
pub use desktop_types::TrayMenuEntry;

mod accesskit_mirror;
mod block_ids;
mod desktop_types;
mod docking;
mod fetching;
mod input;
mod nesting;
pub mod requested;
mod watch;
pub use be_lib_ui_types::clipboard;
pub use be_lib_ui_types::geometry::{Pos2, Rect, Vec2};
pub use be_lib_ui_types::{
    BackEdge, BackGesture, ClipItem, CursorIcon, FileFilter, FilePick, FileSave, ImeEvent, ImeText,
    Input, Key, KeyChord, Keyboard, Keystroke, Modifiers, Pen, PenPhase, PickedFile, PointerButton,
    SavedFile, ScrollDelta, StoredFile, StoredPick, TouchId, TouchPhase,
};
pub use be_lib_ui_types::{
    CanvasTouch, DisplayMode, InputDevice, Motion, PointerSettings, PointerSpeed, PreferenceLayer,
    Preferences, Rotation, ThemeKind,
};
pub use be_lib_ui_types::{ImeArea, WindowLevel, WindowRequests};
use be_sdk_manifest::extension_of;
pub use be_sdk_manifest::{
    AppIdentity, BlockTypeDescriptor, ChildOperations, EditorCapabilities, Edits, InteractionMode,
    MAX_STRING_BYTES, PanMode, ParentView, Press, ResizeMode, TemplateCategory,
};
pub use block_ids::BlockIdRole;
pub use docking::{
    DockEntry, DockFloating, DockNode, DockNodes, MAX_DOCK_DEPTH, MAX_DOCK_NESTING, dock_prefix,
    dock_prefix_block,
};
pub use watch::{Encoded, WAITING_WEB_VIEW_EVENTS, Watch};

pub const MAX_COLLECTION_ITEMS: usize = 1024;
pub const MAX_MENU_DEPTH: usize = 8;
pub const MAX_TEXT_BYTES: usize = 64 * 1024 * 1024;
pub const MAX_BLOB_BYTES: usize = 64 * 1024 * 1024;
pub const MAX_OPAQUE_DESCRIPTOR_BYTES: usize = 64 * 1024;
pub const MAX_CHILDREN: usize = 256;
pub const MAX_ACCESSIBILITY_NODES: usize = 64 * 1024;
pub const MAX_LISTED_BLOCKS: usize = 16 * 1024;

impl PickedBlock {
    pub fn id(&self) -> uuid::Uuid {
        uuid::Uuid::from_bytes(self.block_id)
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

#[derive(
    Clone,
    Copy,
    Debug,
    Hash,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Serialize,
    Deserialize,
    be_wasm_schema::Schema,
)]
#[schema(unfrozen)]
pub struct EditorInstanceId(pub u64);

#[derive(
    Clone,
    Copy,
    Debug,
    Hash,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Serialize,
    Deserialize,
    be_wasm_schema::Schema,
)]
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

#[derive(
    Clone,
    Copy,
    Debug,
    Hash,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Serialize,
    Deserialize,
    be_wasm_schema::Schema,
)]
#[schema(unfrozen)]
pub struct HostWindowId(pub u64);

impl TopBar {
    pub fn shown(self) -> bool {
        matches!(self, Self::Shown)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MenuEntry {
    Command(MenuCommand),
    Submenu(MenuSubmenu),
    Separator,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MenuSubmenu {
    pub id: String,
    pub label: String,
    pub glyph: String,
    pub entries: Vec<MenuEntry>,
}

impl MenuEntry {
    pub fn command(entries: &[MenuEntry], id: &str) -> Option<MenuCommand> {
        entries.iter().find_map(|entry| match entry {
            MenuEntry::Command(command) => (command.id == id).then(|| command.clone()),
            MenuEntry::Submenu(submenu) => MenuEntry::command(&submenu.entries, id),
            MenuEntry::Separator => None,
        })
    }

    pub fn flatten(entries: &[MenuEntry]) -> Vec<MenuItem> {
        nesting::flatten(
            entries,
            |entry| match entry {
                MenuEntry::Submenu(submenu) => &submenu.entries,
                MenuEntry::Command(_) | MenuEntry::Separator => &[],
            },
            |entry, depth| MenuItem {
                depth,
                kind: match entry {
                    MenuEntry::Command(command) => MenuItemKind::Command(command.clone()),
                    MenuEntry::Separator => MenuItemKind::Separator,
                    MenuEntry::Submenu(submenu) => MenuItemKind::Submenu(MenuHeading {
                        id: submenu.id.clone(),
                        label: submenu.label.clone(),
                        glyph: submenu.glyph.clone(),
                    }),
                },
            },
        )
    }

    pub fn nest(items: Vec<MenuItem>) -> Result<Vec<MenuEntry>, DecodeError> {
        for item in &items {
            let opens = matches!(item.kind, MenuItemKind::Submenu(_)) as usize;
            if item.depth as usize + opens > MAX_MENU_DEPTH {
                return Err(DecodeError::LimitExceeded("menu depth"));
            }
        }
        nesting::nest(
            items,
            |item| item.depth,
            |item, entries| match item.kind {
                MenuItemKind::Command(command) if entries.is_empty() => {
                    strings([&command.id, &command.label, &command.glyph])?;
                    Ok(MenuEntry::Command(command))
                }
                MenuItemKind::Separator if entries.is_empty() => Ok(MenuEntry::Separator),
                MenuItemKind::Submenu(heading) => {
                    strings([&heading.id, &heading.label, &heading.glyph])?;
                    Ok(MenuEntry::Submenu(MenuSubmenu {
                        id: heading.id,
                        label: heading.label,
                        glyph: heading.glyph,
                        entries,
                    }))
                }
                MenuItemKind::Command(_) | MenuItemKind::Separator => {
                    Err(DecodeError::MalformedPayload)
                }
            },
        )
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Description {
    pub tree: Option<accesskit::TreeUpdate>,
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
    root: Option<accesskit::NodeId>,
}

impl SentTree {
    /// A value shorter than this is sent whole: its edit would save little.
    const LONG_VALUE: usize = 256;

    /// `tree`, an update of the tree (AccessKit's, of what changed, or all of it), less what
    /// the host holds.
    pub fn describe(&mut self, mut tree: accesskit::TreeUpdate) -> Description {
        if let Some(described) = &tree.tree {
            self.root = Some(described.root);
        }
        let mut kept = Vec::new();
        let mut restructured = false;
        for (id, node) in std::mem::take(&mut tree.nodes) {
            match self.nodes.get(&id) {
                Some(held) if *held == node => continue,
                Some(held) => {
                    restructured |= held.children() != node.children();
                    let (changed, left_out) = Self::left_out(id, held, &node);
                    tree.nodes.push((id, changed));
                    kept.extend(left_out);
                }
                None => {
                    restructured = true;
                    tree.nodes.push((id, node.clone()));
                }
            }
            self.nodes.insert(id, node);
        }
        // What an update cuts off from the root the host lets go of, and so does this.
        if restructured && let Some(root) = self.root {
            let mut reached = be_lib_stable_hash::HashSet::default();
            let mut walk = vec![root];
            while let Some(at) = walk.pop() {
                if reached.insert(at)
                    && let Some(node) = self.nodes.get(&at)
                {
                    walk.extend(node.children().iter().copied());
                }
            }
            self.nodes.retain(|id, _| reached.contains(id));
        }
        Description {
            tree: Some(tree),
            kept,
        }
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

impl ScreenPlacement {
    pub fn scale_factor(&self) -> f32 {
        self.scale_factor_millis as f32 / 1000.0
    }

    pub fn raster(&self) -> f32 {
        self.raster_millis as f32 / 1000.0
    }
}

fn millis(value: f32) -> u32 {
    (value * 1000.0).round().max(1.0) as u32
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
                    scale_factor_millis: millis(request.metrics.scale_factor),
                    raster_millis: millis(request.metrics.raster),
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

#[derive(
    Clone,
    Copy,
    Debug,
    Hash,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Serialize,
    Deserialize,
    be_wasm_schema::Schema,
)]
#[schema(unfrozen)]
pub struct ChildId(pub u64);

#[derive(
    Clone,
    Copy,
    Debug,
    Hash,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Serialize,
    Deserialize,
    be_wasm_schema::Schema,
)]
#[schema(unfrozen)]
pub struct WebViewId(pub u32);

#[derive(
    Clone,
    Copy,
    Debug,
    Default,
    Hash,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Serialize,
    Deserialize,
    be_wasm_schema::Schema,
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
    pub fn block_id(&self) -> Option<[u8; 16]> {
        match self {
            Self::Block { block_id, .. } => Some(*block_id),
            Self::WebView(_)
            | Self::Host(_)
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

pub fn is_published(interface: &str) -> bool {
    interface == RoleWatch::INTERFACE
        || interface == ContactsWatch::INTERFACE
        || extension_of(interface).is_some()
}

/// Whether every opening of the watch `open` starts something anew on the host (an input
/// capture), so a new watch is told only what is published after it opens.
pub fn starts_anew(open: ops::MethodId) -> bool {
    open == InputCaptureWatch::OPEN
}

pub use blocks::MetadataEntries;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum WebViewCommand {
    Open(String),
    Load(String),
    Reload,
    FocusHost,
    Close,
}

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
}

impl FitArea {
    pub fn fit(self, world: Vec2, room: Vec2) -> (f32, Pos2) {
        let area = match self {
            Self::World => Rect::from_min_size(Pos2::ZERO, world),
            Self::Centre => Rect::from_min_size(Pos2::ZERO + world * 0.5, Vec2::ZERO),
            Self::Rect(rect) => rect,
        };
        let size = area.size();
        let scale = (room.x.max(1.0) / size.x.max(f32::EPSILON))
            .min(room.y.max(1.0) / size.y.max(f32::EPSILON))
            .min(1.0);
        (scale, area.center())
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
            Call::ReplicaSend { frame, .. } => blob(frame),
            Call::Act {
                command: BlockCommand::Version(command),
                ..
            } => match command {
                VersionCommand::Finish { description: value }
                | VersionCommand::Switch { branch: value }
                | VersionCommand::CreateBranch { name: value }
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
    entries.iter().try_for_each(|(_, value)| descriptor(value))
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

fn strings<'a>(values: impl IntoIterator<Item = &'a String>) -> Result<(), DecodeError> {
    for value in values {
        string(value)?;
    }
    Ok(())
}

fn written(content: &WrittenContent) -> Result<(), DecodeError> {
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
