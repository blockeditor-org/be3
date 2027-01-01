pub use be_lib_geometry as geometry;

/// How long, by the frame clock, what an app draws stays where it was once it is put elsewhere at
/// another size, while its picture of that size is not there: longer than an app that is only a few
/// frames late takes (60 ms was the longest measured on a phone), so no frame shows the picture of
/// the one in the place of the other, and short enough that what a person did still seems answered
/// at once. One that takes longer is better shown where it goes, with what it has yet to draw empty.
pub const LATE_PICTURE: std::time::Duration = std::time::Duration::from_millis(100);

/// The vocabulary beui and the app protocol share. The Rust in `be-lib-ui-types` is
/// generated from this, so these shapes are what every program serializes.
/// Keys and modifiers are `be3:keys` (`be-lib-ui-keys`), and the preferences and the
/// display and pointer settings `be3:preferences` (`be-lib-ui-preferences`), which
/// settings blocks store; neither has geometry. None of them is frozen
/// (projects/be3/guides/frozen_formats.md), so a shape may change like any other.
pub mod types {
    pub use be_lib_ui_keys::types::Key;
    pub use be_lib_ui_keys::types::KeyChord;
    pub use be_lib_ui_keys::types::Modifiers;
    pub use be_lib_ui_preferences::types::DisplayMode;
    pub use be_lib_ui_preferences::types::DisplayUse;
    pub use be_lib_ui_preferences::types::InputDevice;
    pub use be_lib_ui_preferences::types::PointerSettings;
    pub use be_lib_ui_preferences::types::Rotation;
    use be_wasm_schema::Schema;

    /// One representation of content on the clipboard or dragged: a format
    /// id (`clipboard::formats`), the data in that format and the blocks it
    /// names. A clip lists several, richest first; a paste brings the one the
    /// receiver chose.
    ///
    /// The data names blocks only by position in `refs`, never by id, so
    /// whoever carries a clip can translate the ids without knowing its
    /// format (a host between an app in a checkout and the rest).
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct ClipItem {
        pub format: String,
        pub data: Vec<u8>,
        pub refs: Vec<uuid::Uuid>,
    }

    /// The data of a clip item, and the blocks it names (`clip-item`).
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct ClipBody {
        pub data: Vec<u8>,
        pub refs: Vec<uuid::Uuid>,
    }

    #[derive(Clone, Debug, Default, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct FileFilter {
        pub name: String,
        pub extensions: Vec<String>,
        pub mime_types: Vec<String>,
    }

    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct PickedFile {
        pub name: String,
        pub data: Vec<u8>,
    }

    /// A file the host stored for an editor, `size` bytes, as a part of the block the editor
    /// edits (`stored`, be-block-store's `PartRef` in be-wasm-ops' encoding): dropped on it from
    /// outside its host's window (`clipboard::StoredFiles`), or picked for it (`StoredPick`).
    /// The editor makes a block of it by that part (`Blob::stored`), which leaves its bytes
    /// where they are. `picture` is how many pixels wide and high it is where it starts as a
    /// picture does, so an editor lays it out before anything decodes it.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct StoredFile {
        pub name: String,
        pub size: u64,
        pub picture: Option<(u32, u32)>,
        pub stored: Vec<u8>,
    }

    /// A file picked for an editor (`host-services.pick-file`), stored in its block: none for a
    /// pick the person cancelled, or why it failed.
    pub type StoredPick = Result<Option<StoredFile>, String>;

    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct SavedFile {
        pub name: String,
        pub mime_type: String,
        pub data: Vec<u8>,
    }

    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen, closed)]
    pub enum FileSave {
        Saved,
        Cancelled,
        Failed(String),
    }

    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen, closed)]
    pub enum PointerButton {
        Primary,
        Secondary,
        Middle,
        Back,
        Forward,
        Other(u16),
    }

    /// Where a surface takes a press ahead of what it places, while all of `modifiers` are held: one
    /// of any button, or of `button` alone.
    #[derive(Clone, Copy, Debug, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct PressClaim {
        pub modifiers: Modifiers,
        pub button: Option<PointerButton>,
        pub rect: be_lib_geometry::Rect,
    }

    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen, closed)]
    pub enum PenPhase {
        Move,
        Down(PointerButton),
        Up(PointerButton),
        Gone,
    }

    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen, closed)]
    pub enum TouchPhase {
        Start,
        Move,
        End,
        Cancel,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Schema)]
    #[schema(unfrozen, closed)]
    pub enum BackGesture {
        Started { edge: BackEdge },
        Progressed(f32),
        Cancelled,
        Invoked,
    }

    #[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen, closed)]
    pub enum BackEdge {
        #[default]
        None,
        Left,
        Right,
    }

    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen, closed)]
    pub enum ImeEvent {
        Enabled,
        Disabled,
        SetComposingText(String),
        CommitText(String),
        FinishComposing,
        SetComposingRegion(#[schema(with = (u64, u64))] core::ops::Range<usize>),
        ReplaceText {
            #[schema(with = (u64, u64))]
            range: core::ops::Range<usize>,
            text: String,
        },
        DeleteSurrounding {
            #[schema(with = u64)]
            before: usize,
            #[schema(with = u64)]
            after: usize,
        },
        SetSelection {
            #[schema(with = u64)]
            anchor: usize,
            #[schema(with = u64)]
            focus: usize,
        },
    }

    #[derive(Clone, Debug, Default, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct ImeText {
        #[schema(with = u64)]
        pub start: usize,
        pub text: String,
        #[schema(with = (u64, u64))]
        pub selection: core::ops::Range<usize>,
        #[schema(with = Option<(u64, u64)>)]
        pub composing: Option<core::ops::Range<usize>>,
    }

    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen, closed)]
    pub enum Keyboard {
        Held,
        Shown { asks: u32 },
    }

    #[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen, closed)]
    pub enum CursorIcon {
        #[default]
        Default,
        Crosshair,
        Grab,
        Grabbing,
        NotAllowed,
        PointingHand,
        ResizeHorizontal,
        ResizeVertical,
        ResizeNeSw,
        ResizeNwSe,
        Text,
        Wait,
        None,
        Move,
        Progress,
        Help,
        Alias,
        ContextMenu,
        Cell,
        VerticalText,
        Copy,
        NoDrop,
        AllScroll,
        ZoomIn,
        ZoomOut,
        ResizeColumn,
        ResizeRow,
        ResizeNorth,
        ResizeEast,
        ResizeSouth,
        ResizeWest,
        ResizeNorthEast,
        ResizeNorthWest,
        ResizeSouthEast,
        ResizeSouthWest,
        Touch,
    }

    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen)]
    pub struct TouchId {
        pub device: u64,
        pub finger: u64,
    }

    #[derive(Clone, Copy, Debug, Default, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct Pen {
        pub pressure: f32,
        pub tilt: be_lib_geometry::Vec2,
        pub eraser: bool,
    }

    #[derive(Clone, Debug, Default, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct Keystroke {
        pub key: Option<Key>,
        pub pressed: bool,
        pub repeat: bool,
        pub evdev: Option<u32>,
        pub text: Option<String>,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Schema)]
    #[schema(unfrozen, closed)]
    pub enum ScrollDelta {
        Pixels(be_lib_geometry::Vec2),
        Lines(be_lib_geometry::Vec2),
        Pages(be_lib_geometry::Vec2),
    }

    /// Fingers on a touchpad swiping, pinching or held still. A swipe, pinch
    /// or hold begins with its number of fingers and ends cancelled or not.
    #[derive(Clone, Copy, Debug, PartialEq, Schema)]
    #[schema(unfrozen, closed)]
    pub enum TouchpadGesture {
        SwipeBegan(u32),
        /// How far the fingers' centre moved, in pixels.
        Swiped(be_lib_geometry::Vec2),
        SwipeEnded(bool),
        PinchBegan(u32),
        Pinched {
            /// How far the fingers' centre moved, in pixels.
            delta: be_lib_geometry::Vec2,
            /// The fingers' spread against when the pinch began.
            scale: f32,
            /// Degrees turned clockwise since the last update.
            rotation: f32,
        },
        PinchEnded(bool),
        HoldBegan(u32),
        HoldEnded(bool),
    }

    /// The raw input every platform, drive, the on-screen keyboard and
    /// the app protocol produce.
    #[derive(Clone, Debug, PartialEq, Schema)]
    #[schema(unfrozen, closed)]
    pub enum Input {
        Focus(bool),
        /// Whether the focus shows its ring, told what was given the keyboard: it does after a
        /// key moved it there, as somebody going by keys needs, and not after a press of a
        /// pointer. What it hears itself decides from then on.
        FocusVisible(bool),
        Modifiers(Modifiers),
        Key(Keystroke),
        Text(String),
        /// The representation of the clipboard the focus chose
        /// (`window-requests.pastes`).
        Paste(ClipItem),
        /// A leading piece of a paste too large for one message: the pieces
        /// and the `paste` after them join, in order, into one.
        PastePiece(ClipItem),
        Ime(ImeEvent),
        PointerMoved(be_lib_geometry::Pos2),
        /// The pointer at this point without having moved: what is under it moved or
        /// appeared, as when a view opens beneath a still pointer. It hovers what is there as
        /// `pointer-moved` does, but does not count as pointing at it.
        PointerRested(be_lib_geometry::Pos2),
        PointerLeft,
        PointersCancelled,
        /// Motion of a locked pointer, unaccelerated, in pixels.
        PointerMotion(be_lib_geometry::Vec2),
        /// The host took the pointer back from what has the keyboard, and with it every key it
        /// was given.
        PointerUnlocked,
        PointerButton {
            pos: be_lib_geometry::Pos2,
            button: PointerButton,
            pressed: bool,
        },
        ScrollStarted,
        Scroll(ScrollDelta),
        ScrollEnded,
        Zoom(f32),
        Touchpad(TouchpadGesture),
        Touch {
            id: TouchId,
            phase: TouchPhase,
            pos: be_lib_geometry::Pos2,
            force: Option<f32>,
        },
        Pen {
            phase: PenPhase,
            pos: be_lib_geometry::Pos2,
            pen: Pen,
        },
        Predicted(be_lib_geometry::Pos2),
        Back(BackGesture),
        InterceptedKey {
            key: Key,
            pressed: bool,
            repeat: bool,
        },
        InterceptedTap(Key),
    }

    #[derive(Clone, Debug, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct ImeArea {
        pub rect: be_lib_geometry::Rect,
        pub cursor: be_lib_geometry::Rect,
        pub text: Option<ImeText>,
        /// Whether what is typed there stays hidden, as a password's: an input method neither
        /// suggests words for it nor keeps any of it.
        pub masked: bool,
        pub keyboard: Keyboard,
    }

    #[derive(Clone, Debug, Default, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct WindowRequests {
        pub cursor: CursorIcon,
        pub pointer_locked: bool,
        /// Whether what has the keyboard keeps the pointer within itself, as a program may. It
        /// moves as ever, and Super+Escape lets it out.
        pub pointer_confined: bool,
        pub ime: Option<ImeArea>,
        pub handles_back: bool,
        /// Whether the program shows a masked field, in whichever of its views: each view says
        /// the same, from the frame the field appears in.
        pub masked: be_wasm_password::Masked,
        pub wants_keyboard: bool,
        /// The chords the program takes before what it places hears them, whichever of its views
        /// has the keyboard: each view says the same.
        pub intercepted_keys: Vec<KeyChord>,
        /// The formats the focus takes from the clipboard, preferred first.
        pub pastes: Vec<String>,
        /// Whether what has the keyboard takes the clipboard's keys itself, as a terminal does.
        /// It then keeps most other chords too from the editors around it
        /// (`intercepted_keys`).
        pub clipboard_keys: bool,
        /// Whether what has the keyboard is a text with a caret, typed into or only read, which
        /// Alt+Left and Alt+Right move by a word: the editors around it leave it those.
        pub caret: bool,
        pub keyboard_toggles: u32,
        /// Whether the window hears every pointer sample the device reports.
        /// Otherwise a frame hears each pointer's moves coalesced into its
        /// latest (`ui_types::input::enqueue`).
        pub every_sample: bool,
        /// Whether a drag under way here keeps its finger: a second one that lands does nothing
        /// until it lifts, where it would otherwise call the drag off and pinch or pan with the
        /// first.
        pub keeps_finger: bool,
        /// Whether what has the keyboard here hears every key, as a remote desktop or a nested
        /// one does: the chords its host and what hosts it would take for themselves reach it
        /// as keys. Its host keeps its own Super chords (Super+L, which locks the session) and
        /// Super+Escape, which takes the keys and the pointer back until it is pressed or
        /// given the keyboard again. Nothing shows that it does.
        pub every_key: bool,
        /// The end of the document Tab went past this frame, in a document that
        /// hands Tab on at its ends rather than wrapping (beui's
        /// `DocumentInput::set_tab_hands_on`): its host moves the keyboard on.
        pub tabbed_past: Option<TabEnd>,
        /// The chords pressed this frame that nothing in the document took, for its host
        /// to hand on.
        pub unheard_keys: Vec<KeyChord>,
    }

    /// An end of a document's Tab order.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Schema)]
    #[schema(unfrozen, closed)]
    pub enum TabEnd {
        /// Its first stop: Shift+Tab goes past it.
        First,
        /// Its last stop: Tab goes past it.
        Last,
    }

    /// Where a window opens: at the pointer, with its top-left corner at `at`
    /// in another window's points, or where a host placed it before.
    #[derive(Clone, Debug, PartialEq, Schema)]
    #[schema(unfrozen, closed)]
    pub enum WindowPlacement {
        AtPointer,
        Over {
            window: crate::window::WindowId,
            at: be_lib_geometry::Pos2,
        },
        Host(crate::window::HostPlacement),
    }

    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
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

    /// What a window is for. A `keyboard` is an on-screen keyboard: the
    /// host never gives it the focus and places it by the field it types into.
    /// A `popup` is a menu of another program's window the app shows (a
    /// Wayland or Win32 popup), placed over that window, which keeps the
    /// focus: the host never gives the popup the focus either, and closes it
    /// on a press outside it. An app's windows have no role: what of an
    /// app points back to where it came from is an anchored view.
    #[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen, closed)]
    pub enum WindowRole {
        #[default]
        Normal,
        Keyboard,
        Popup,
    }

    /// Where a window stacks among the host's windows. An `above` window,
    /// such as a taskbar or toolbar, stays in front of every `normal` one,
    /// still behind the host's own menus and lock screen. A `fullscreen`
    /// window stacks as a `normal` one but covers its whole display, bars and
    /// all: the host never keeps it out of the display's work area. A window
    /// asks again with `open` to change its level.
    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen, closed)]
    pub enum WindowLevel {
        Normal,
        Above,
        Fullscreen,
    }

    /// What an app asks of the host that shows its windows. `raise` puts a
    /// window in front of the app's others, as when it takes the focus.
    /// `place` moves an open window to where its placement says, as `open`
    /// would have put it, keeping its size.
    #[derive(Clone, Debug, PartialEq, Schema)]
    #[schema(unfrozen, closed)]
    pub enum WindowRequest {
        Open {
            window: crate::window::WindowId,
            placement: WindowPlacement,
            size: be_lib_geometry::Vec2,
            role: WindowRole,
            level: WindowLevel,
        },
        BeginMove(crate::window::WindowId),
        Raise(crate::window::WindowId),
        BeginResize {
            window: crate::window::WindowId,
            edge: WindowEdge,
        },
        Resize {
            window: crate::window::WindowId,
            size: be_lib_geometry::Vec2,
        },
        Close(crate::window::WindowId),
        Place {
            window: crate::window::WindowId,
            placement: WindowPlacement,
        },
    }

    /// What the host that shows an app's windows tells it about them.
    #[derive(Clone, Debug, PartialEq, Schema)]
    #[schema(unfrozen, closed)]
    pub enum WindowReport {
        Resized {
            window: crate::window::WindowId,
            size: be_lib_geometry::Vec2,
        },
        Placed {
            window: crate::window::WindowId,
            placement: crate::window::HostPlacement,
        },
        /// The display it is on has this many pixels a point, and it is laid out for them.
        Scaled {
            window: crate::window::WindowId,
            pixels_per_point: f32,
        },
        /// It is drawn at this many pixels a point, however many it is laid out for.
        Rastered {
            window: crate::window::WindowId,
            pixels_per_point: f32,
        },
        Moved {
            window: crate::window::WindowId,
            origin: be_lib_geometry::Pos2,
        },
        /// So much of each of its edges is covered from now on, in points: by the system's bars, a
        /// cutout or a soft keyboard.
        Covered {
            window: crate::window::WindowId,
            left: f32,
            top: f32,
            right: f32,
            bottom: f32,
        },
        Closed(crate::window::WindowId),
        Focused {
            window: crate::window::WindowId,
            focused: bool,
        },
    }

    /// How a display shows its part of the desktop: the platform's own choice wherever none is
    /// made.
    #[derive(Clone, Debug, Default, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct DisplaySetup {
        /// The display, by the id its platform lists it by.
        pub id: String,
        pub mode: Option<DisplayMode>,
        pub rotation: Rotation,
        /// Its physical pixels per point.
        pub scale: Option<f32>,
        pub used: DisplayUse,
        /// Where its top left corner is on the desktop, in points.
        pub position: Option<be_lib_geometry::Pos2>,
    }

    /// How the platform's displays are set up. One it does not name is set up as `DisplaySetup`'s
    /// default, and one it names that is not connected waits to be.
    #[derive(Clone, Debug, Default, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct DisplayConfig {
        pub displays: Vec<DisplaySetup>,
        /// The main display, which new windows and the desktop's own bar go to.
        pub main: Option<String>,
    }

    /// A pointing device of the platform's.
    #[derive(Clone, Debug, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct PointerDevice {
        pub device: InputDevice,
        /// What the device does before the user changes it.
        pub defaults: PointerSettings,
        /// Set for a touchscreen or a pen, whose touches land on a display.
        pub pointing: Option<Pointing>,
    }

    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct Pointing {
        /// The id of the display the device lands on until the user chooses one;
        /// none while it spans every display, as a tablet with no screen does.
        pub automatic: Option<String>,
    }

    /// How the platform reads its keyboards: the keymap by its xkb names, each empty for the
    /// platform's own, and how a held key repeats.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct KeyboardConfig {
        pub layout: String,
        pub variant: String,
        pub options: String,
        /// How long a key is held before it repeats, in milliseconds.
        pub repeat_delay: u32,
        /// How many times a second it repeats then.
        pub repeat_rate: u32,
    }

    /// A pointing device's own settings, over every device's.
    #[derive(Clone, Debug, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct PointerSetup {
        pub device: InputDevice,
        pub settings: PointerSettings,
        /// The id of the display its touches land on, if one was chosen.
        pub display: Option<String>,
    }

    /// The module the platform hands every key, button and wheel turn before anything else sees
    /// it, which answers what they become (be-lib-remap's protocol).
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct InputRemap {
        /// The app it ships with, and its path among the files shipped with the host.
        pub app: String,
        pub module: String,
        /// What it is configured with, in its own encoding.
        pub config: Vec<u8>,
    }

    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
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
    #[derive(Clone, Copy, Debug, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct ScreenWall {
        pub id: u32,
        pub display: be_lib_geometry::Rect,
        pub side: ScreenSide,
        pub start: f32,
        pub end: f32,
    }

    /// A rect of the desktop, in desktop points, where the root hears the pointer and
    /// fingers. With `captures-touch`, a finger landing in it is the root's until it lifts and
    /// never reaches what is under it.
    #[derive(Clone, Copy, Debug, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct ScreenRegion {
        pub id: u32,
        pub rect: be_lib_geometry::Rect,
        pub captures_touch: bool,
    }

    /// Everything a desktop's shell watches the pointer and fingers at, set as one.
    #[derive(Clone, Debug, Default, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct WatchedScreen {
        pub walls: Vec<ScreenWall>,
        pub regions: Vec<ScreenRegion>,
    }

    /// `against`: the pointer rests against the wall. `pushed`: how far relative motion that
    /// began with the pointer against it has run on past it, in all, in points; it only grows, so
    /// a reader that misses changes still sees all of it.
    #[derive(Clone, Copy, Debug, Default, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct ScreenWallState {
        pub id: u32,
        pub against: bool,
        pub pushed: f32,
    }

    /// `pointer`: the pointer is in the region. `touch-downs` counts fingers that landed in it.
    /// `touch` is where the finger it captured is, while one is down; when that finger lifts,
    /// `lifts` counts one more and `lifted` is where it lifted (nothing when it was cancelled).
    #[derive(Clone, Copy, Debug, Default, PartialEq, Schema)]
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
    #[derive(Clone, Debug, Default, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct ScreenInputState {
        pub walls: Vec<ScreenWallState>,
        pub regions: Vec<ScreenRegionState>,
        pub touch_downs: u32,
    }

    /// How the platform reads its input devices.
    #[derive(Clone, Debug, Default, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct InputConfig {
        pub keyboard: KeyboardConfig,
        /// Every pointing device's settings.
        pub every_pointer: PointerSettings,
        pub pointers: Vec<PointerSetup>,
        /// Whether a middle click pastes the text selected last, where the platform's programs
        /// do that.
        pub middle_click_paste: bool,
        pub remap: Option<InputRemap>,
    }

    /// What a font face is for.
    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen, closed)]
    pub enum FontRole {
        Text,
        Monospace,
        Fallback,
        Icons,
    }

    /// A font file, or one face of a collection (`index`).
    #[derive(Clone, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct FontFace {
        pub role: FontRole,
        pub index: u32,
        pub data: Vec<u8>,
    }

    /// Faces to add, or with `replace` the whole set: the fonts a host bundles, which it tells
    /// an app and a root.
    #[derive(Clone, Debug, Default, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct Fonts {
        pub replace: bool,
        pub faces: Vec<FontFace>,
    }
}

pub mod clipboard;
pub mod device;
pub mod devices;
pub mod effect;
pub mod files;
pub mod input;
pub mod window;

pub use be_lib_ui_preferences::{
    CanvasTouch, DEFAULT_IDLE_MINUTES, DEFAULT_KEYBOARD_PERCENT, DEFAULT_SCALE_PERCENT,
    DisplayMode, DisplayUse, GlassUse, InputDevice, MainPointer, Motion, PointerSetting,
    PointerSettings, PointerSpeed, PreferenceLayer, Preferences, Rotation, TextScale, ThemeKind,
};
pub use be_wasm_password::Masked;
pub use clipboard::ClipItem;
pub use device::{HostDevice, KeptStorage, PushDevice};
pub use devices::{
    DisplayConfig, DisplaySetup, InputConfig, InputRemap, KeyboardConfig, PointerDevice,
    PointerSetup, Pointing,
};
pub use files::{
    DroppedFile, FileFilter, FilePick, FileSave, FileSource, KeptFile, OpenFile, PickedFile,
    SavedFile, StoredFile, StoredPick,
};
pub use input::{
    BackEdge, BackGesture, CursorIcon, ImeEvent, ImeText, Input, Key, KeyChord, KeyPress, Keyboard,
    Keystroke, Modifiers, Pen, PenPhase, PointerButton, ScrollDelta, TouchId, TouchPhase,
};
pub use types::{
    FontFace, FontRole, Fonts, PressClaim, ScreenInputState, ScreenRegion, ScreenRegionState,
    ScreenSide, ScreenWall, ScreenWallState, WatchedScreen,
};
pub use window::{
    HostPlacement, ImeArea, WindowEdge, WindowId, WindowLevel, WindowPlacement, WindowReport,
    WindowRequest, WindowRequests, WindowRole,
};

impl PressClaim {
    /// Whether it takes a press of `button` at `at` while `held` are held.
    pub fn takes(&self, held: Modifiers, button: PointerButton, at: be_lib_geometry::Pos2) -> bool {
        held.holds(self.modifiers)
            && self.button.is_none_or(|taken| taken == button)
            && self.rect.contains(at)
    }
}

impl std::fmt::Debug for FontFace {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("FontFace")
            .field("role", &self.role)
            .field("index", &self.index)
            .field("bytes", &self.data.len())
            .finish()
    }
}
