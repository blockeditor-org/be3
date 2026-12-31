use be_lib_picture_size::picture_size;
use be_lib_window_system::clip::Clip;
use be_sdk_beui::be_block_content::BlockContent;
use be_sdk_beui::beui::CanvasView;
use be_sdk_beui::beui::icons::Glyph;
use be_type_database::DatabaseSchemaContent;
use be_type_image::BlobFile as _;
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;

use crate::presence::{CanvasCaret, CanvasCursor};
use be_sdk_beui::StoredFile;
use be_sdk_beui::be_block_content::{
    BlockMove, DeletedFrom, Edit, Misread, MovedBlock, ObjectId, Touched,
};
use be_sdk_beui::be_sdk_ui::BlockLabel;
use be_sdk_beui::beui::icons::{
    ICON_BRUSH, ICON_CIRCLE, ICON_DIAMOND, ICON_ERASER, ICON_LASSO_SELECT, ICON_MOUSE_POINTER_2,
    ICON_MOVE_UP_RIGHT, ICON_RECTANGLE_HORIZONTAL, ICON_SCAN, ICON_SLASH, ICON_TYPE,
};
use be_sdk_beui::beui::native::with_document;
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::{Size, TextSize, ValueDrag, use_text_room};
use be_sdk_beui::beui::{
    Color32, FontId, PointerId, PointerPress, Pos2, Rect, TextLayout, TextScale, Thumbhash, Vec2,
    pos2,
};
use be_sdk_beui::{
    Arrival, BlockFilter, ChildState, Editor, EditorExt, Entered, InteractionMode, LiveExt,
    OpenRequest, Person, ResizeMode, keep,
};
use be_sdk_beui::{BlockParent, BlockQuery, DropAction, PickAnchor};
use be_sdk_beui::{ContentGesture, ContentProjection};
use be_sdk_database::DatabaseBlockPickRequest;
use be_sdk_text::SharedCaret;
use be_type_database::database::{CellValue, DatabaseValue};
use be_type_infinite_canvas::CanvasContent;
use be_type_infinite_canvas::{
    Canvas, CanvasArrowhead, CanvasBinding, CanvasComponent, CanvasEntity, CanvasLayerMove,
    CanvasLook, CanvasPoint, CanvasProfile, CanvasReader, CanvasSample, CanvasShape, CanvasStyle,
    CanvasTextStyle, CanvasTransform, InfiniteCanvasOperation,
};
use uuid::Uuid;

use crate::geometry::*;

use super::entities::{Entities, Selected};
use super::raster::{RasterTools, Stroke};
use super::text::labels;
use crate::images::{image_filter, imported_image};
use crate::raster::PixelTool;
use be_type_image::{ImageContent, ImageFile};
use beui::clipboard::{Blocks, CanvasItems, ClipBlock, ClipFormat as _, formats};

/// What pastes of one clip, and of copies of what they added, have made of what was copied first:
/// no copy goes into another.
#[derive(Default)]
struct Pasted {
    copied: HashSet<Uuid>,
    /// It and all its copies, by their outermost.
    same: HashSet<Uuid>,
}

impl Pasted {
    /// Notes that `entities` are pasted.
    fn copying(&mut self, entities: &[CanvasEntity]) {
        let copied: HashSet<Uuid> = entities.iter().map(|entity| entity.id).collect();
        if self.copied == copied {
            return;
        }
        let outermost = outermost(entities);
        if !outermost.is_subset(&self.same) {
            self.same = outermost;
        }
        self.copied = copied;
    }
}

/// Canvas items a paste waits to place until the canvas they came from has
/// loaded, for the pixels of their raster layers.
#[derive(Clone, PartialEq)]
struct Pasting {
    canvas: Uuid,
    entities: Vec<CanvasEntity>,
    /// Where they are dropped; none pastes them (`paste_center`).
    at: Option<CanvasPoint>,
    /// Whether they are taken out of `canvas` once they are here, as a drop that moves does, and
    /// if so the blocks among them.
    moves: Option<Vec<MovedBlock>>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum CommonValue<T> {
    None,
    Mixed,
    Uniform(T),
}

impl<T: Copy> CommonValue<T> {
    pub(crate) fn or(self, fallback: T) -> T {
        match self {
            CommonValue::Uniform(value) => value,
            CommonValue::Mixed | CommonValue::None => fallback,
        }
    }

    pub(crate) fn mixed(self) -> bool {
        matches!(self, CommonValue::Mixed)
    }

    pub(crate) fn absent(self) -> bool {
        matches!(self, CommonValue::None)
    }
}

pub(crate) fn common_value<T: Copy + PartialEq>(
    values: impl IntoIterator<Item = T>,
) -> CommonValue<T> {
    let mut values = values.into_iter();
    let Some(first) = values.next() else {
        return CommonValue::None;
    };
    match values.all(|value| value == first) {
        true => CommonValue::Uniform(first),
        false => CommonValue::Mixed,
    }
}

/// Where the pointer is over the canvas, and which pointer it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Pointing {
    pub(crate) at: CanvasPoint,
    pub(crate) by: PointerId,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Tool {
    Select,
    Lasso,
    Frame,
    Line,
    Arrow,
    Rectangle,
    Ellipse,
    Diamond,
    Text,
    Pen,
    Eraser,
    Pixel(PixelTool),
}

impl Tool {
    pub(crate) fn glyph(self) -> Glyph {
        match self {
            Tool::Select => ICON_MOUSE_POINTER_2,
            Tool::Lasso => ICON_LASSO_SELECT,
            Tool::Frame => ICON_SCAN,
            Tool::Line => ICON_SLASH,
            Tool::Arrow => ICON_MOVE_UP_RIGHT,
            Tool::Rectangle => ICON_RECTANGLE_HORIZONTAL,
            Tool::Ellipse => ICON_CIRCLE,
            Tool::Diamond => ICON_DIAMOND,
            Tool::Text => ICON_TYPE,
            Tool::Pen => ICON_BRUSH,
            Tool::Eraser => ICON_ERASER,
            Tool::Pixel(tool) => tool.glyph(),
        }
    }

    pub(crate) fn selects(self) -> bool {
        matches!(self, Tool::Select | Tool::Lasso)
    }

    pub(crate) fn draws_a_box(self) -> bool {
        matches!(
            self,
            Tool::Rectangle | Tool::Ellipse | Tool::Diamond | Tool::Frame
        )
    }

    pub(crate) fn draws_a_line(self) -> bool {
        matches!(self, Tool::Line | Tool::Arrow)
    }

    pub(crate) fn styles(self) -> bool {
        !self.selects() && !matches!(self, Tool::Eraser | Tool::Pixel(_))
    }

    pub(crate) fn belongs_to(self, profile: CanvasProfile) -> bool {
        match self {
            Tool::Select | Tool::Lasso => true,
            Tool::Frame => profile != CanvasProfile::Prototyping,
            Tool::Pixel(_) => profile == CanvasProfile::Raster,
            _ => profile != CanvasProfile::Raster,
        }
    }

    pub(crate) fn usable_in(self, profile: CanvasProfile) -> bool {
        self == Tool::Frame || self.belongs_to(profile)
    }
}

fn seeded(entity: CanvasEntity, id: Uuid, start: CanvasPoint) -> CanvasEntity {
    let mut entity = entity.with_id(id);
    entity.style.seed = drawn_seed(entity.shape, start);
    entity
}

pub(crate) fn profile_style(profile: CanvasProfile) -> CanvasStyle {
    match profile {
        CanvasProfile::Prototyping => CanvasStyle {
            look: CanvasLook::HandDrawn,
            ..CanvasStyle::default()
        },
        CanvasProfile::Vector | CanvasProfile::Raster => CanvasStyle::default(),
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum TextEntry {
    At(Pos2),
    All,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Alignment {
    Left,
    HorizontalCenter,
    Right,
    Top,
    VerticalCenter,
    Bottom,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CanvasCommand {
    SelectAll,
    InvertSelection,
    Duplicate,
    Delete,
    Lock,
    Unlock,
    Group,
    Ungroup,
    Copy,
    Cut,
    Paste,
}

/// What the canvas has chosen (`CanvasState::chosen`).
#[derive(Clone, PartialEq)]
pub(crate) struct Chosen {
    selection: HashSet<Uuid>,
    group: Option<Uuid>,
    pub(crate) editor: Option<Uuid>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Gesture {
    Create {
        id: Uuid,
        tool: Tool,
        start: CanvasPoint,
        current: CanvasPoint,
        pointer: CanvasPoint,
        from_center: bool,
        detached: bool,
        snapped: bool,
    },
    Pen {
        id: Uuid,
        samples: Vec<CanvasSample>,
        /// The camera's scale as it began, which says how finely it is kept.
        zoom: f32,
        predicted: Option<CanvasPoint>,
        ink: Option<crate::freehand::Ink>,
    },
    SelectBox {
        start: CanvasPoint,
        current: CanvasPoint,
        pointer: CanvasPoint,
        from_center: bool,
        additive: bool,
    },
    Lasso {
        points: Vec<CanvasPoint>,
        additive: bool,
    },
    /// Moving the selection, carried on the drag board (`lift_move`): its site chooses
    /// `current` from the point, and the drop or put-down ends it. `carried` once the board
    /// holds it.
    Move {
        start: CanvasPoint,
        current: CanvasPoint,
        originals: Vec<CanvasEntity>,
        /// What the originals hold, which goes along with them.
        held: HashSet<Uuid>,
        duplicate: bool,
        rasters: Rasters,
        snapped: bool,
        carried: bool,
    },
    Resize {
        handle: ResizeHandle,
        frame: SelectionFrame,
        current: CanvasPoint,
        grab: CanvasPoint,
        originals: Vec<CanvasEntity>,
        default_preserve_aspect_ratio: bool,
        force_preserve_aspect_ratio: bool,
        preserve_aspect_ratio: bool,
        scale_text: bool,
        scale_editors: bool,
        snapped: bool,
    },
    Endpoint {
        original: Box<CanvasEntity>,
        end: usize,
        current: CanvasPoint,
        grab: CanvasPoint,
        snap: bool,
        detached: bool,
        snapped: bool,
    },
    Bend {
        original: Box<CanvasEntity>,
        index: usize,
        current: CanvasPoint,
        grab: CanvasPoint,
        snapped: bool,
    },
    Rotate {
        frame: SelectionFrame,
        start_angle: f32,
        current: CanvasPoint,
        originals: Vec<CanvasEntity>,
        snap_angle: bool,
    },
    Erase {
        trail: Vec<CanvasPoint>,
        erased: Vec<CanvasEntity>,
    },
    Raster {
        layer: Uuid,
        at: (i32, i32),
        constrained: bool,
    },
}

impl Gesture {
    /// Whether the gesture chooses one result that only its release settles
    /// (projects/be3/decisions/tentative_edits_wait_for_release.md), so its writes are held in a tentative
    /// gesture: a half-finished move, resize, rotation, bend or erase is not one anyone made.
    /// The rest make something as they go and write it as they go: a stroke, a shape drawn
    /// out, and a copy carried off by a duplicating move, since a tentative edit creates
    /// nothing.
    pub(crate) fn chooses(&self) -> bool {
        match self {
            Gesture::Move { duplicate, .. } => !duplicate,
            Gesture::Resize { .. }
            | Gesture::Rotate { .. }
            | Gesture::Endpoint { .. }
            | Gesture::Bend { .. }
            | Gesture::Erase { .. } => true,
            Gesture::Create { .. }
            | Gesture::Pen { .. }
            | Gesture::Raster { .. }
            | Gesture::SelectBox { .. }
            | Gesture::Lasso { .. } => false,
        }
    }

    /// Whether the gesture is one of the select tools', which arranges or selects what is there,
    /// rather than drawing or erasing.
    pub(crate) fn selects(&self) -> bool {
        match self {
            Gesture::Move { .. }
            | Gesture::Resize { .. }
            | Gesture::Rotate { .. }
            | Gesture::Endpoint { .. }
            | Gesture::Bend { .. }
            | Gesture::SelectBox { .. }
            | Gesture::Lasso { .. } => true,
            Gesture::Create { .. }
            | Gesture::Pen { .. }
            | Gesture::Erase { .. }
            | Gesture::Raster { .. } => false,
        }
    }
}

/// What a move that is let go does (`CanvasState::landing`).
#[derive(Default)]
pub(crate) struct Landing {
    /// The frame that takes those of `going`, none for the canvas itself.
    frame: Option<Uuid>,
    going: Vec<Uuid>,
    /// The frames that what doesn't go stays in.
    keeping: HashSet<Uuid>,
}

impl Landing {
    /// The frames that hold what is carried then, in a steady order.
    pub(crate) fn frames(self) -> Vec<Uuid> {
        let takes = self.frame.filter(|_| !self.going.is_empty());
        let mut frames: Vec<Uuid> = self.keeping.into_iter().chain(takes).collect();
        frames.sort_unstable();
        frames.dedup();
        frames
    }
}

pub(crate) const ERASER_TRAIL: usize = 24;
const ERASED_OPACITY: f32 = 0.25;

pub(crate) fn gesture_entities(gesture: &Gesture) -> Vec<CanvasEntity> {
    match gesture {
        Gesture::Move {
            start,
            current,
            originals,
            held,
            snapped,
            ..
        } => {
            let delta = CanvasPoint::new(current.x - start.x, current.y - start.y);
            unbound_from_the_rest(
                originals,
                held,
                originals
                    .iter()
                    .cloned()
                    .map(|mut entity| {
                        // A copy's holder is copied with it, and takes it along.
                        if held.contains(&entity.id) {
                            return entity;
                        }
                        entity.shift(CanvasPoint::new(delta.x, delta.y));
                        match snapped {
                            true => moved_to_whole_units(entity),
                            false => entity,
                        }
                    })
                    .collect(),
            )
        }
        Gesture::Resize {
            handle,
            frame,
            current,
            originals,
            preserve_aspect_ratio,
            scale_text,
            scale_editors,
            snapped,
            ..
        } => {
            let resized = resize_entities(
                *handle,
                *frame,
                *current,
                originals,
                *preserve_aspect_ratio,
                *scale_text,
                *scale_editors,
            );
            unbound_from_the_rest(
                originals,
                &HashSet::new(),
                match snapped {
                    true => resized.into_iter().map(sized_to_whole_units).collect(),
                    false => resized,
                },
            )
        }
        Gesture::Rotate {
            frame,
            start_angle,
            current,
            originals,
            snap_angle,
        } => unbound_from_the_rest(
            originals,
            &HashSet::new(),
            rotate_entities(*frame, *start_angle, *current, originals, *snap_angle),
        ),
        Gesture::Endpoint {
            original,
            end,
            current,
            snap,
            snapped,
            ..
        } => {
            let current = &snapped_point(*current, *snapped);
            let at = match snap {
                true => constrain_point_angle(
                    path_neighbour(original, *end),
                    *current,
                    std::f32::consts::FRAC_PI_4,
                ),
                false => *current,
            };
            let mut moved = with_end(original.as_ref().clone(), *end, at);
            moved.bindings[*end] = None;
            vec![moved]
        }
        Gesture::Bend {
            original,
            index,
            current,
            snapped,
            ..
        } => vec![with_point(
            original.as_ref().clone(),
            *index,
            snapped_point(*current, *snapped),
        )],
        Gesture::Erase { erased, .. } => erased
            .iter()
            .cloned()
            .map(|mut entity| {
                entity.style.opacity *= ERASED_OPACITY;
                entity
            })
            .collect(),
        Gesture::Create { .. }
        | Gesture::Pen { .. }
        | Gesture::SelectBox { .. }
        | Gesture::Lasso { .. }
        | Gesture::Raster { .. } => Vec::new(),
    }
}

pub(crate) fn snapped_point(point: CanvasPoint, snapped: bool) -> CanvasPoint {
    match snapped {
        true => CanvasPoint::new(point.x.round(), point.y.round()),
        false => point,
    }
}

pub(crate) fn moved_to_whole_units(mut entity: CanvasEntity) -> CanvasEntity {
    let transform = entity.transform();
    let corner = |center: f32, size: f32| center - size.abs() * 0.5;
    let left = corner(transform.center.x, transform.size.x);
    let top = corner(transform.center.y, transform.size.y);
    entity.shift(CanvasPoint::new(left.round() - left, top.round() - top));
    entity
}

pub(crate) fn sized_to_whole_units(mut entity: CanvasEntity) -> CanvasEntity {
    let mut transform = entity.transform();
    let whole = |center: &mut f32, size: &mut f32| {
        let (start, end) = (*center - *size * 0.5, *center + *size * 0.5);
        let (start, mut end) = (start.round(), end.round());
        if start == end && *size != 0.0 {
            end = start + size.signum();
        }
        *center = (start + end) * 0.5;
        *size = end - start;
    };
    whole(&mut transform.center.x, &mut transform.size.x);
    whole(&mut transform.center.y, &mut transform.size.y);
    entity.set_transform(transform);
    entity
}

/// `entities`, changed from `originals`, bound to nothing but one another and what they `held`.
fn unbound_from_the_rest(
    originals: &[CanvasEntity],
    held: &HashSet<Uuid>,
    mut entities: Vec<CanvasEntity>,
) -> Vec<CanvasEntity> {
    if entities.as_slice() == originals {
        return entities;
    }
    let moved: HashSet<Uuid> = entities.iter().map(|entity| entity.id).collect();
    for entity in &mut entities {
        for binding in &mut entity.bindings {
            let along = |id: Uuid| moved.contains(&id) || held.contains(&id);
            if binding.is_some_and(|binding| !along(binding.entity)) {
                *binding = None;
            }
        }
    }
    entities
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct RemoteCursor {
    pub(crate) pointer: Option<CanvasPoint>,
    pub(crate) color: Color32,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct RemoteSelection {
    pub(crate) frame: SelectionFrame,
    pub(crate) color: Color32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Presence {
    pub(crate) cursors: Vec<RemoteCursor>,
    pub(crate) selections: Vec<RemoteSelection>,
    pub(crate) carets: Vec<(CanvasCaret, Color32)>,
    /// Where each device's person is: at their pointer, or else what they selected.
    pub(crate) places: Vec<(u64, CanvasPoint)>,
}

#[derive(Clone)]
struct Placeholder {
    entity: CanvasEntity,
    fitted: bool,
}

/// Cards added together (one block, a paste of several, a drop of files) and the undo group
/// they were added in, which the first size each card's child tells joins, whatever its resize
/// mode, so the add is one undo step however late they tell (`write_first_size`). It is the
/// canvas's own group unless the add went into a gesture of the canvas's already open (`own`).
/// It is committed once every card has its size or at the canvas's next other write
/// (`committed`), and kept as one step if the canvas closes first (the host commits an undo
/// group its editor leaves open). A size told after the canvas committed it is a step of its
/// own; one told after an undo or redo ended it is not written.
struct Adding {
    group: ContentGesture,
    own: bool,
    committed: bool,
    waiting: HashSet<Uuid>,
}

struct CanvasCells {
    content: ContentProjection<CanvasContent>,
    /// Each PNG a paste of a copy asked for, while the PNG exporter makes it, and whether it is
    /// made yet.
    rendering: RefCell<Vec<(std::rc::Rc<Cell<bool>>, beui::reactive::Scope)>>,
    pasting: Signal<Option<Pasting>>,
    pending_image_center: Cell<Option<CanvasPoint>>,
    context_position: Cell<Option<CanvasPoint>>,
    pointer_down: Cell<bool>,
    touch: Cell<bool>,
    pen_seen: Cell<bool>,
    /// What the last press was on, and how many clicks it was of that.
    clicked: Cell<(Option<Uuid>, u32)>,
    retapped: Cell<Option<(Uuid, Pos2)>>,
    /// What was chosen before the press under way and what the press chose (`choose_again`).
    pressed_choice: Cell<Option<(Chosen, Chosen)>>,
    text_entry: Cell<Option<TextEntry>>,
    /// The field the text being edited is typed into, and from where up to its caret is selected.
    typing: Cell<Option<(NodeRef, Option<(usize, usize)>)>>,
    client: u64,
    surface: NodeRef,
    /// The select tool the person chose last, which putting another down goes back to.
    select_tool: Cell<Option<Tool>>,
    children: RefCell<HashMap<Uuid, ChildState>>,
    placeholders: RefCell<HashMap<Uuid, Placeholder>>,
    adding: RefCell<Vec<Adding>>,
    shown: RefCell<Option<CanvasCursor>>,
    /// The undo group the canvas's writes go in while one is open (`open_writes`): what a
    /// person makes as they go, a stroke, a shape drawn out, new text.
    writing: Cell<Option<ContentGesture>>,
    /// The tentative gesture the canvas's writes go in while one is open (`open_hold`), ahead
    /// of `writing`: a drag choosing one result, which only its release writes.
    holding: Cell<Option<ContentGesture>>,
    /// A control in the sidebar is being dragged (`drag_value`): its hold outlives the
    /// canvas's own gestures.
    dragging_value: Cell<bool>,
    written_points: Cell<usize>,
    drafting: Cell<Option<Uuid>>,
    /// The stage, clear of what covers its canvas's edges.
    clear: Signal<Rect>,
    /// Where its canvas is laid out.
    stage: Signal<Rect>,
    /// The canvas point a block is picked for, and where the frame shows it.
    picking_at: Signal<CanvasPoint>,
    picking_from: Memo<Pos2>,
    stroke: RefCell<Option<Stroke>>,
    /// The holders that were deleted last here, each with what it held then (`note_kept`).
    deleted: RefCell<HashMap<Uuid, HashSet<Uuid>>>,
    pasted: RefCell<Pasted>,
    drawing_tool: Cell<PixelTool>,
    /// The drag board the canvas's moves are carried on.
    board: std::rc::Rc<beui::styled::Board>,
}

thread_local! {
    /// What each canvas open here has selected, with its block, in the order they opened:
    /// what an export from it starts from (`selection_of`). Each takes out only its own.
    static SELECTIONS: RefCell<Vec<(Uuid, Signal<HashSet<Uuid>>)>> = RefCell::default();
}

/// The items the canvas open on `block` has selected (the one opened last, when several are),
/// none when it is not open here.
pub(crate) fn selection_of(block: Uuid) -> Vec<Uuid> {
    SELECTIONS
        .with(|shown| {
            shown
                .borrow()
                .iter()
                .rev()
                .find(|(shown, _)| *shown == block)
                .map(|(_, selection)| *selection)
        })
        .map(|selection| selection.with_untracked(|selection| selection.iter().copied().collect()))
        .unwrap_or_default()
}

const FRAME_LABEL_HEIGHT: Size = Size::Custom(20.0);

/// Which way what is selected can go among what is held with it.
#[derive(Clone, Copy, Default, PartialEq)]
struct Raises {
    up: bool,
    down: bool,
}

impl Raises {
    fn of(entities: Entities, selected: &HashSet<Uuid>) -> Self {
        let holders: HashSet<Option<Uuid>> = entities.read(|content| {
            let holders = selected
                .iter()
                .filter_map(|id| Canvas::holder_of(content, *id));
            holders.collect()
        });
        let mut raises = Self::default();
        for holder in holders {
            let held = entities.held_by(holder);
            let held = held.iter().map(|id| selected.contains(id));
            // Whether something that isn't selected lies before the last of them, or past the first.
            raises.down |= held.clone().rev().skip_while(|is| !is).any(|is| !is);
            raises.up |= held.skip_while(|is| !is).any(|is| !is);
        }
        raises
    }
}

#[derive(Clone, Copy)]
pub(crate) struct CanvasState {
    cells: Stored<CanvasCells>,
    editor: Editor,
    preview: bool,
    pub(crate) pointer: Signal<Option<Pointing>>,
    caret: Signal<Option<CanvasCaret>>,
    pub(crate) entities: Entities,
    /// The part of the canvas shown where another editor places it, which asks for that size.
    pub(crate) region: Memo<WorldRect>,
    /// The tool the person chose, None until they do and once one is put down that was chosen
    /// with nothing before it.
    chosen: Signal<Option<Tool>>,
    /// Whether what last hovered over the canvas or pressed it is a pen.
    pub(crate) pen_near: Signal<bool>,
    /// The tool a finger or a mouse uses: Select while none is chosen, when a pen draws
    /// (`tool_for`).
    pub(crate) tool: Memo<Tool>,
    pub(crate) tool_locked: Signal<bool>,
    pub(crate) binds: Signal<bool>,
    snap_choices: Signal<HashMap<CanvasProfile, bool>>,
    pub(crate) snaps: Memo<bool>,
    pub(crate) profile: Signal<CanvasProfile>,
    pub(crate) raster: RasterTools,
    styles: Signal<HashMap<CanvasProfile, CanvasStyle>>,
    pub(crate) selection: Signal<HashSet<Uuid>>,
    selected: Memo<Selected>,
    raises: Memo<Raises>,
    /// The group whose members are selected alone.
    pub(crate) entered_group: Signal<Option<Uuid>>,
    pub(crate) gesture: Signal<Option<Gesture>>,
    /// The editor that was entered, by its entity.
    pub(crate) entered: Signal<Entered<Uuid>>,
    pub(crate) focused_editor: Memo<Option<Uuid>>,
    pub(crate) editing_text: Signal<Option<Uuid>>,
    labels: Memo<Ready<HashMap<Uuid, BlockLabel>>>,
    types: Memo<HashMap<Uuid, Uuid>>,
    thumbhashes: Memo<HashMap<Uuid, Thumbhash>>,
    pub(crate) child_states: Signal<HashMap<Uuid, ChildState>>,
    pub(crate) presence: Signal<Presence>,
    peer_carets: Memo<Vec<(CanvasCaret, Color32)>>,
    /// Who else is in the canvas.
    pub(crate) people: Memo<Vec<(Person, CanvasCursor)>>,
    own_stroke: Memo<Option<Uuid>>,
    strokes: Memo<Vec<Uuid>>,
    /// How high the name over each frame is, on the screen.
    pub(crate) frame_label: Memo<Size>,
    text_scale: ReadSignal<TextScale>,
    pixels_per_point: Memo<f32>,
}

impl CanvasState {
    pub(crate) fn new(editor: Editor, preview: bool) -> Self {
        let content = editor.content_signal::<CanvasContent>(editor.block_id());
        let entities = Entities::new(content);
        let placed_content = editor.placed_content().signal();
        let in_place = editor.in_place().signal();
        let drawn = create_memo(move |before: Option<&(bool, Option<WorldRect>)>| {
            let worked_in = in_place.get() && placed_content.get().is_some();
            // It stays while someone works in it there, so its place and what is drawn there do
            // too: from when it is known what the canvas holds.
            match before {
                Some((true, extent)) if worked_in => (true, *extent),
                _ => (content.ready().is_ok(), entities.extent()),
            }
        });
        let region = create_memo(move || {
            let frame = entities.first_frame();
            embedded_region(frame.as_ref().map(entity_bounds), drawn.get().1)
        });
        let profile = create_signal(CanvasProfile::default());
        let read_profile = create_signal(false);
        create_effect(move || {
            if read_profile.get_untracked() {
                return;
            }
            if let Ok(stored) = content.read(|canvas| canvas.field(ObjectId::ROOT, Canvas::PROFILE))
            {
                read_profile.set(true);
                profile.set(stored);
            }
        });
        let chosen = create_signal(None::<Tool>);
        let tool = create_memo(move || chosen.get().unwrap_or(Tool::Select));
        let styles = create_signal(HashMap::new());
        let snap_choices = create_signal(HashMap::new());
        let snaps = create_memo(move || {
            let profile = profile.get();
            snap_choices.with(|choices: &HashMap<CanvasProfile, bool>| {
                choices
                    .get(&profile)
                    .copied()
                    .unwrap_or(profile == CanvasProfile::Raster)
            })
        });
        let selection = create_signal(HashSet::new());
        if !preview {
            let block = editor.block_id();
            SELECTIONS.with(|shown| shown.borrow_mut().push((block, selection)));
            on_cleanup(move || {
                SELECTIONS.with(|shown| shown.borrow_mut().retain(|(_, kept)| *kept != selection));
            });
        }
        let selected = entities.among(selection);
        // By their names, which a drag does not change: what lies about them is walked.
        let unlocked: Memo<HashSet<Uuid>> = create_memo(move || {
            selected.with(|selected| {
                let unlocked = selected.whole.iter().filter(|entity| !entity.is_locked());
                unlocked.map(|entity| entity.id).collect()
            })
        });
        let raises = create_memo(move || {
            entities.nested().track();
            unlocked.with(|unlocked| Raises::of(entities, unlocked))
        });
        let entered_group = create_signal(None);
        let gesture = create_signal(None);
        let entered = create_signal(Entered::default());
        let focused_editor = create_memo(move || entered.get().child());
        let editing_text = create_signal(None);
        let dependencies = editor.blocks(BlockQuery::References(editor.block_id()));
        let references = create_memo(move || dependencies.get());
        let labels = create_memo(move || {
            let catalog = editor.block_types().get();
            Ok(references
                .get()?
                .iter()
                .map(|reference| (reference.id, reference.label(catalog.as_ref())))
                .collect())
        });
        // The blocks made under it are known by their type as soon as the host makes them,
        // before its own content lists them as references: a block made of a dropped file
        // has the type the host's types chose for it.
        let made = editor.blocks(BlockQuery::Children(editor.block_id()));
        let children = create_memo(move || made.get());
        let types = create_memo(move || {
            let mut types: HashMap<Uuid, Uuid> = children.with(|children| {
                children
                    .iter()
                    .flatten()
                    .map(|child| (child.id, child.block_type))
                    .collect()
            });
            references.with(|references| {
                types.extend(
                    references
                        .iter()
                        .flatten()
                        .map(|reference| (reference.id, reference.block_type)),
                );
            });
            types
        });
        let thumbhashes = create_memo(move || {
            references.with(|references| {
                references
                    .iter()
                    .flatten()
                    .filter_map(|reference| {
                        let thumbhash = reference.thumbhash()?;
                        Some((
                            reference.id,
                            Thumbhash {
                                hash: thumbhash.hash,
                                width: thumbhash.width,
                                height: thumbhash.height,
                            },
                        ))
                    })
                    .collect()
            })
        });
        let child_states = create_signal(HashMap::new());
        let presence = create_signal(Presence::default());
        let peer_carets = create_memo(move || presence.with(|presence| presence.carets.clone()));
        let pointer = create_signal(None);
        let caret = create_signal(None);
        let stage = create_signal(Rect::ZERO);
        let picking_at = create_signal(CanvasPoint::default());
        let picking_from = create_memo(move || {
            let (stage, at) = (stage.get(), picking_at.get());
            let seen = Rect::from_min_size(Pos2::ZERO, stage.size());
            camera_view(editor.canvas().get(), editor.world().get(), seen, None)
                .map_or(stage.center(), |camera| {
                    camera.to_screen(pos2(at.x, at.y)) + stage.min.to_vec2()
                })
        });
        let cells = store(CanvasCells {
            content,
            rendering: RefCell::new(Vec::new()),
            pasting: create_signal(None),
            pending_image_center: Cell::new(None),
            context_position: Cell::new(None),
            pointer_down: Cell::new(false),
            touch: Cell::new(false),
            pen_seen: Cell::new(false),
            clicked: Cell::new((None, 0)),
            retapped: Cell::new(None),
            pressed_choice: Cell::new(None),
            text_entry: Cell::new(None),
            typing: Cell::new(None),
            client: Uuid::new_v4().as_u64_pair().0 | 1 << 63,
            surface: NodeRef::new(),
            select_tool: Cell::new(None),
            children: RefCell::new(HashMap::new()),
            placeholders: RefCell::new(HashMap::new()),
            adding: RefCell::new(Vec::new()),
            shown: RefCell::new(None),
            writing: Cell::new(None),
            holding: Cell::new(None),
            dragging_value: Cell::new(false),
            written_points: Cell::new(0),
            drafting: Cell::new(None),
            clear: create_signal(Rect::ZERO),
            stage,
            picking_at,
            picking_from,
            stroke: RefCell::new(None),
            deleted: RefCell::default(),
            pasted: RefCell::default(),
            drawing_tool: Cell::new(PixelTool::Pencil),
            board: beui::styled::drag_board(),
        });

        let peers = editor.peers::<CanvasCursor>().signal();
        let own_stroke = create_memo(move || {
            gesture.with(|gesture| match gesture {
                Some(Gesture::Pen { id, .. }) => Some(*id),
                _ => None,
            })
        });
        let strokes = create_memo(move || {
            let mut strokes: Vec<Uuid> = own_stroke.get().into_iter().collect();
            peers.with(|peers| {
                strokes.extend(peers.iter().filter_map(|peer| peer.shown.drawing));
            });
            strokes
        });
        let state = Self {
            cells,
            editor,
            preview,
            pointer,
            caret,
            entities,
            region,
            chosen,
            pen_near: create_signal(false),
            tool,
            tool_locked: create_signal(false),
            binds: create_signal(true),
            snap_choices,
            snaps,
            profile,
            raster: RasterTools::new(),
            styles,
            selection,
            selected,
            raises,
            entered_group,
            gesture,
            entered,
            focused_editor,
            editing_text,
            labels,
            types,
            thumbhashes,
            child_states,
            presence,
            peer_carets,
            people: editor.people(),
            own_stroke,
            strokes,
            frame_label: use_text_room(FRAME_LABEL_HEIGHT),
            text_scale: use_text_scale(),
            pixels_per_point: pixels_per_point(),
        };
        content.on_gesture_ended(move |ended| state.gesture_ended(ended));
        content.on_touched(Touched::Subtree(ObjectId::ROOT), move |content, _| {
            state.note_kept(content);
        });
        state
    }

    fn drawn_shape(&self, gesture: &Gesture) -> Option<CanvasEntity> {
        let Gesture::Create {
            id,
            tool,
            start,
            current,
            from_center,
            detached,
            snapped,
            ..
        } = *gesture
        else {
            return None;
        };
        let entity = self.created_entity(
            tool,
            snapped_point(start, snapped),
            snapped_point(current, snapped),
            from_center,
            detached,
        )?;
        Some(seeded(entity, id, start))
    }

    pub(crate) fn toggle_snapping(&self) {
        let (profile, snaps) = (self.profile.get_untracked(), self.snaps.get_untracked());
        self.snap_choices.update(|choices| {
            choices.insert(profile, !snaps);
        });
    }

    pub(crate) fn is_alive(&self) -> bool {
        self.cells.is_alive()
    }

    pub(crate) fn set_stage(&self, clear: Rect, stage: Rect) {
        self.cells.value().clear.set(clear);
        self.cells.value().stage.set(stage);
    }

    pub(crate) fn editor(&self) -> Editor {
        self.editor
    }

    pub(crate) fn previewing(&self) -> bool {
        self.preview
    }

    pub(crate) fn grid(&self) -> Memo<be_type_infinite_canvas::CanvasGrid> {
        self.cells.value().content.field(
            be_sdk_beui::be_block_content::be_block_model::ObjectId::ROOT,
            be_type_infinite_canvas::Canvas::GRID,
        )
    }

    pub(crate) fn set_grid(&self, grid: be_type_infinite_canvas::CanvasGrid) {
        self.write(be_type_infinite_canvas::Canvas::set_grid(grid));
    }

    pub(crate) fn block_id(&self) -> Uuid {
        self.editor.block_id()
    }

    /// The camera as the stage shows it: none for a preview whose stage is not measured yet
    /// (`camera_view`), which has no scale. A preview takes drops, so what maps a point through
    /// it (`world_at`) has none either, and bails.
    pub(crate) fn camera(&self) -> Option<CanvasView> {
        camera_view(
            self.editor.canvas().current(),
            self.editor.world().current(),
            self.clear(),
            self.framed(),
        )
    }

    /// The stage in its canvas's own points, which the camera is in.
    fn clear(&self) -> Rect {
        let clear = self.cells.value().clear.get_untracked();
        clear.translate(-self.stage_corner())
    }

    /// Where the stage's canvas is in the frame, whose points the pointer and drops are in.
    fn stage_corner(&self) -> Vec2 {
        self.cells.value().stage.get_untracked().min.to_vec2()
    }

    pub(crate) fn framed(&self) -> Option<WorldRect> {
        (self.preview || self.editor.in_place().current()).then(|| self.region.get())
    }

    /// The camera's scale, which sizes what is drawn or reached at a constant size on screen:
    /// 1 with no camera, which shows nothing.
    pub(crate) fn scale(&self) -> f32 {
        self.camera()
            .map_or(1.0, |camera| camera.scale.max(f32::EPSILON))
    }

    /// The world point under `at` on the stage: none with no camera.
    pub(crate) fn world_at(&self, at: Pos2) -> Option<CanvasPoint> {
        let canvas = self.camera()?.to_canvas(at - self.stage_corner());
        Some(CanvasPoint::new(canvas.x, canvas.y))
    }

    /// The world the stage shows, clear of what covers its canvas: nothing, at the origin, with no camera.
    pub(crate) fn visible_world(&self) -> Rect {
        self.camera()
            .map_or(Rect::ZERO, |camera| camera.rect_to_canvas(self.clear()))
    }

    pub(crate) fn viewport_center(&self) -> CanvasPoint {
        let center = self.visible_world().center();
        CanvasPoint::new(center.x, center.y)
    }

    pub(crate) fn type_value(&self, before: CanvasEntity, after: CanvasEntity) {
        self.open_hold();
        self.record_update(vec![before], vec![after]);
    }

    pub(crate) fn label_of(&self, reference: Uuid) -> Option<BlockLabel> {
        self.labels
            .with(|labels| labels.as_ref().ok()?.get(&reference).cloned())
    }

    pub(crate) fn unlabeled(&self) -> String {
        self.labels.with(|labels| match labels {
            Err(Pending::Failed(error)) => error.clone(),
            _ => "Loading…".to_owned(),
        })
    }

    pub(crate) fn thumbhash_of(&self, reference: Uuid) -> Option<Thumbhash> {
        self.thumbhashes
            .with(|thumbhashes| thumbhashes.get(&reference).cloned())
    }

    pub(crate) fn block_type_of(&self, id: Uuid) -> Option<Uuid> {
        self.types
            .get()
            .get(&id)
            .copied()
            .or_else(|| self.editor.info(id).get().map(|info| info.block_type))
    }

    pub(crate) fn child_state(&self, entity: Uuid) -> ChildState {
        self.child_states
            .get()
            .get(&entity)
            .cloned()
            .unwrap_or_default()
    }

    pub(crate) fn report_child(&self, entity: Uuid, state: ChildState) {
        if self.entered.get_untracked().left(entity, &state) {
            self.focus_editor(None);
        }
        self.cells
            .value()
            .children
            .borrow_mut()
            .insert(entity, state);
        let held = self.cells.value().children.borrow().clone();
        self.child_states.set(held);
    }

    /// Drops what the block shown in `entity` last reported, shown no longer.
    pub(crate) fn forget_child(&self, entity: Uuid) {
        let Some(cells) = self.cells.try_value() else {
            return;
        };
        if self.focused_editor.get_untracked() == Some(entity) {
            self.focus_editor(None);
        }
        if cells.children.borrow_mut().remove(&entity).is_some() {
            self.child_states.update(|held| {
                held.remove(&entity);
            });
        }
    }

    /// Whether the stage shows the block of `entity` by its app.
    pub(crate) fn embeds(&self, entity: Uuid) -> bool {
        self.cells.value().children.borrow().contains_key(&entity)
    }

    fn peek_child(&self, entity: Uuid) -> ChildState {
        self.cells
            .value()
            .children
            .borrow()
            .get(&entity)
            .cloned()
            .unwrap_or_default()
    }

    pub(crate) fn interaction(&self, entity: Uuid) -> Option<InteractionMode> {
        self.peek_child(entity).interaction
    }

    pub(crate) fn resize_mode(&self, entity: &CanvasEntity) -> ResizeMode {
        match entity.shape {
            CanvasShape::Editor => self.peek_child(entity.id).resize,
            CanvasShape::Group => ResizeMode::None,
            _ => ResizeMode::Both,
        }
    }

    pub(crate) fn takes_frame(&self, entity: Uuid) -> bool {
        let child = self.peek_child(entity);
        child.interaction.is_some() && child.capabilities.pan_and_zoom
    }

    pub(crate) fn works_in_place(&self, entity: Uuid) -> bool {
        let child = self.child_state(entity);
        child.interaction == Some(InteractionMode::Live) && !child.capabilities.pan_and_zoom
    }

    pub(crate) fn shows_preview(&self, entity: Uuid) -> bool {
        let focused = self.focused_editor.get_untracked() == Some(entity);
        !focused && self.interaction(entity) == Some(InteractionMode::Preview)
    }
}

/// The camera the stage shows the canvas through, in the stage canvas's own points (as `stage`
/// is): the host's `view`, or, with none, one fitted to `framed` (a preview's). None while fitting to a stage not measured yet, which has no
/// scale: the canvas is then shown through none, rather than one of nothing.
pub(crate) fn camera_view(
    view: Option<CanvasView>,
    world: Option<Vec2>,
    stage: Rect,
    framed: Option<WorldRect>,
) -> Option<CanvasView> {
    let centre = framed.map_or_else(CanvasPoint::default, WorldRect::center);
    let Some(view) = view else {
        if framed.is_some() && !stage.is_positive() {
            return None;
        }
        let scale = framed.map_or(1.0, |framed| fit_scale(stage, framed));
        return Some(CanvasView::new(
            Pos2::new(
                stage.center().x - centre.x * scale,
                stage.center().y - centre.y * scale,
            ),
            scale,
        ));
    };
    let scale = view.scale.max(f32::EPSILON);
    let world = world.unwrap_or_else(|| Vec2::new(stage.width() / scale, stage.height() / scale));
    Some(CanvasView::new(
        Pos2::new(
            view.origin.x + (world.x / 2.0 - centre.x) * scale,
            view.origin.y + (world.y / 2.0 - centre.y) * scale,
        ),
        scale,
    ))
}

const FIT_MARGIN: f32 = 20.0;

const FITTED_ROOM: Vec2 = Vec2::new(640.0, 480.0);

fn fit_to_child(entity: &CanvasEntity, intrinsic: Vec2) -> Option<CanvasEntity> {
    if entity.shape != CanvasShape::Editor {
        return None;
    }
    if intrinsic.x <= 0.0 || intrinsic.y <= 0.0 {
        return None;
    }
    let room = direct_editor_layout(entity)?.content.size();
    let room = Vec2::new(room.x.max(FITTED_ROOM.x), room.y.max(FITTED_ROOM.y));
    let scale = (room.x / intrinsic.x)
        .min(room.y / intrinsic.y)
        .clamp(f32::EPSILON, 1.0);
    let mut fitted = entity.clone();
    fitted.scale = scale;
    // About its centre, where the card was dropped or added, so a tall child stays in view.
    fitted.set_size(direct_editor_entity_size(intrinsic, scale));
    Some(fitted)
}

fn fit_scale(stage: Rect, framed: WorldRect) -> f32 {
    let size = framed.size();
    (stage.width() / size.x.max(f32::EPSILON))
        .min(stage.height() / size.y.max(f32::EPSILON))
        .max(f32::EPSILON)
}

impl CanvasState {
    pub(crate) fn operate(&self, operation: &InfiniteCanvasOperation) {
        self.operate_all(std::slice::from_ref(operation));
    }

    fn edit_of(&self, operations: &[InfiniteCanvasOperation]) -> Option<Edit> {
        self.cells
            .value()
            .content
            .read(|canvas| {
                operations
                    .iter()
                    .flat_map(|operation| Canvas::edit_in(canvas, operation).0)
                    .collect::<Edit>()
            })
            .ok()
            .filter(|edit| !edit.0.is_empty())
    }

    fn operate_all(&self, operations: &[InfiniteCanvasOperation]) {
        let operations = self.redrafted(operations);
        if let Some(edit) = self.edit_of(&operations) {
            self.open_for_gesture();
            self.write(edit);
        }
    }

    /// `operations` less what they do to the draft (`Entities::set_draft`), which changes
    /// it here instead: it is written only with its first keystroke (`write_draft`).
    fn redrafted(&self, operations: &[InfiniteCanvasOperation]) -> Vec<InfiniteCanvasOperation> {
        let Some(drafted) = self.entities.drafted_untracked() else {
            return operations.to_vec();
        };
        operations
            .iter()
            .filter_map(|operation| match operation {
                InfiniteCanvasOperation::Add { entity, .. } if self.entities.redraft(entity) => {
                    None
                }
                InfiniteCanvasOperation::Update { entities } => {
                    let entities: Vec<CanvasEntity> = entities
                        .iter()
                        .filter(|entity| !self.entities.redraft(entity))
                        .cloned()
                        .collect();
                    (!entities.is_empty()).then_some(InfiniteCanvasOperation::Update { entities })
                }
                InfiniteCanvasOperation::Remove { ids } if ids.contains(&drafted) => {
                    self.entities.set_draft(None);
                    let ids: Vec<Uuid> = ids.iter().copied().filter(|id| *id != drafted).collect();
                    (!ids.is_empty()).then_some(InfiniteCanvasOperation::Remove { ids })
                }
                operation => Some(operation.clone()),
            })
            .collect()
    }

    /// Writes the draft `id` (`Entities::set_draft`) in a new undo group, which the typing
    /// that wrote it joins: the first keystroke, composition or paste into a new text box.
    pub(crate) fn write_draft(&self, id: Uuid) {
        let Some(draft) = self
            .entities
            .draft_untracked()
            .filter(|draft| draft.id == id)
        else {
            return;
        };
        // Past `redrafted`, which would keep the Add as a change of the draft.
        let Some(edit) = self.edit_of(&[InfiniteCanvasOperation::Add {
            entity: Box::new(draft),
            pixels: None,
        }]) else {
            return;
        };
        self.open_writes();
        self.write(edit);
        self.entities.set_draft(None);
    }

    /// Whether `id` is the draft, not written yet.
    pub(crate) fn drafts(&self, id: Uuid) -> bool {
        self.entities.drafted_untracked() == Some(id)
    }

    /// Opens what a gesture in progress writes in: a tentative gesture for one that chooses
    /// a result, else an undo group.
    fn open_for_gesture(&self) {
        match self
            .gesture
            .with_untracked(|gesture| gesture.as_ref().map(Gesture::chooses))
        {
            Some(true) => self.open_hold(),
            Some(false) => self.open_writes(),
            None => {}
        }
    }

    /// Commits the undo groups of the cards added since the last write (`Adding`).
    fn commit_adding(&self) {
        let content = self.content();
        let cells = self.cells.value();
        let groups: Vec<ContentGesture> = {
            let mut adding = cells.adding.borrow_mut();
            let groups = adding
                .iter()
                .filter(|adding| adding.own && !adding.committed)
                .map(|adding| adding.group)
                .collect();
            for adding in adding.iter_mut() {
                adding.committed = true;
            }
            adding.retain(|adding| !adding.waiting.is_empty());
            groups
        };
        for group in groups {
            if content.gesture_open(group) {
                content.commit_gesture(group);
            }
        }
    }

    fn waits_for_size(&self, id: Uuid) -> bool {
        self.cells
            .value()
            .adding
            .borrow()
            .iter()
            .any(|adding| adding.waiting.contains(&id))
    }

    /// Takes the first size the child of a card waiting in `Adding` told, as `sized`, or
    /// `None` where the card already has it, and writes it where `Adding` says. The group is
    /// committed once its last card has its size. A size the canvas cannot write now (its
    /// content cannot be read) is not taken: the card keeps waiting, and the next autosize
    /// tells it again.
    fn write_first_size(&self, id: Uuid, sized: Option<CanvasEntity>) {
        let edit = match sized {
            Some(sized) => match self.cells.value().content.read(|canvas| {
                Canvas::edit_in(
                    canvas,
                    &InfiniteCanvasOperation::Update {
                        entities: vec![sized],
                    },
                )
                .0
                .into_iter()
                .collect::<Edit>()
            }) {
                Ok(edit) => Some(edit).filter(|edit| !edit.0.is_empty()),
                Err(_) => {
                    if let Some(held) = self.cells.value().placeholders.borrow_mut().get_mut(&id) {
                        held.fitted = false;
                    }
                    return;
                }
            },
            None => None,
        };
        let content = self.content();
        let cells = self.cells.value();
        let (group, own, committed, done) = {
            let mut adding = cells.adding.borrow_mut();
            let Some(at) = adding
                .iter()
                .position(|adding| adding.waiting.contains(&id))
            else {
                return;
            };
            adding[at].waiting.remove(&id);
            let held = &adding[at];
            let found = (
                held.group,
                held.own,
                held.committed,
                held.waiting.is_empty(),
            );
            if found.3 {
                adding.remove(at);
            }
            found
        };
        let open = !committed && content.gesture_open(group);
        if let Some(edit) = edit {
            match (open, committed || !own) {
                (true, _) => content.operate_in(group, edit),
                // The canvas wrote something else first: a step of its own.
                (false, true) => self.write_keeping_adds(edit),
                // An undo or redo ended the add's step.
                (false, false) => {}
            }
        }
        if done && open && own {
            content.commit_gesture(group);
        }
    }

    pub(crate) fn with_stroke<R>(&self, change: impl FnOnce(&mut Option<Stroke>) -> R) -> R {
        change(&mut self.cells.value().stroke.borrow_mut())
    }

    pub(crate) fn hold_stroke(&self, stroke: Option<Stroke>) {
        *self.cells.value().stroke.borrow_mut() = stroke;
    }

    pub(crate) fn last_drawing_tool(&self) -> PixelTool {
        self.cells.value().drawing_tool.get()
    }

    /// Makes `edit` in the open tentative gesture (`open_hold`), else in the open undo group
    /// (`open_writes`), or outside any.
    fn write(&self, edit: Edit) {
        self.commit_adding();
        self.write_keeping_adds(edit);
    }

    /// `write`, leaving the groups of cards just added open: what the canvas writes of itself,
    /// fitting its children, which their own fits may still join.
    fn write_keeping_adds(&self, edit: Edit) {
        let content = self.content();
        // An undo or redo committed the group a stroke writes in: the rest of it is a group of
        // its own, still one step.
        let writing = &self.cells.value().writing;
        if let Some(group) = writing.get()
            && !content.gesture_open(group)
        {
            // Ending it sends nothing: it lets the projection forget it.
            content.commit_gesture(group);
            writing.set(Some(content.begin_gesture()));
        }
        let cells = self.cells.value();
        match cells.holding.get().or(cells.writing.get()) {
            Some(gesture) => content.operate_in(gesture, edit),
            None => content.operate(edit),
        }
    }

    pub(crate) fn open_writes(&self) {
        let writing = &self.cells.value().writing;
        if writing.get().is_none() {
            writing.set(Some(self.content().begin_gesture()));
        }
    }

    /// Opens the tentative gesture the canvas's writes go in until `commit_hold`: they show in
    /// every view of the block on this device, and are sent and saved only on release.
    pub(crate) fn open_hold(&self) {
        let holding = &self.cells.value().holding;
        if holding.get().is_none() {
            holding.set(Some(self.content().begin_tentative()));
        }
    }

    /// A sidebar control (a number scrubbed, a colour or slider dragged) starts or ends a
    /// drag: what it writes between is held, written once when the drag is kept, and dropped
    /// when it is called off or the control goes mid-drag.
    pub(crate) fn drag_value(&self, change: ValueDrag) {
        self.cells
            .value()
            .dragging_value
            .set(change == ValueDrag::Started);
        match change {
            ValueDrag::Started => self.open_hold(),
            ValueDrag::Kept => self.commit_hold(),
            ValueDrag::Cancelled => self.drop_hold(),
        }
    }

    pub(crate) fn commit_hold(&self) {
        let cells = self.cells.value();
        if cells.dragging_value.get() {
            return;
        }
        if let Some(gesture) = cells.holding.take() {
            self.content().commit_gesture(gesture);
        }
    }

    fn drop_hold(&self) {
        if let Some(gesture) = self.cells.value().holding.take() {
            self.content().cancel_gesture(gesture);
        }
    }

    pub(crate) fn commit_writes(&self) {
        self.commit_hold();
        let cells = self.cells.value();
        if cells.drafting.get().is_some() {
            return;
        }
        if let Some(gesture) = cells.writing.take() {
            self.content().commit_gesture(gesture);
        }
    }

    pub(crate) fn cancel_writes(&self) {
        if !self.cells.value().dragging_value.get() {
            self.drop_hold();
        }
        if self.cells.value().drafting.get().is_none() {
            self.drop_writes();
        }
        // A text box being drawn out is dropped with its gesture.
        if self
            .entities
            .drafted_untracked()
            .is_some_and(|drafted| Some(drafted) != self.editing_text.get_untracked())
        {
            self.entities.set_draft(None);
        }
    }

    /// The replica ended a gesture the canvas holds open: an undo cancelled the tentative
    /// layer, or what it moved was replaced. A drag on the canvas lets go of what it carried,
    /// and the board puts down a move it carries;
    /// a sidebar drag keeps its handle, whose later writes are dropped, until it ends.
    fn gesture_ended(&self, ended: ContentGesture) {
        let cells = self.cells.value();
        let carried = self.carries();
        if cells.holding.get() == Some(ended) && !cells.dragging_value.get() {
            cells.holding.set(None);
            self.take_gesture();
        }
        if cells.writing.get() == Some(ended) {
            cells.writing.set(None);
            if carried {
                self.take_gesture();
            }
        }
        // A move the board carries ends on the board too: it is put down, dropping nothing.
        if carried && !self.carries() {
            self.board().cancel();
        }
    }

    fn drop_writes(&self) {
        if let Some(gesture) = self.cells.value().writing.take() {
            self.content().cancel_gesture(gesture);
        }
    }

    fn keep_draft(&self, id: Uuid) {
        let drafting = &self.cells.value().drafting;
        if drafting.get() == Some(id) {
            drafting.set(None);
            self.commit_writes();
        }
    }

    fn holds(&self, id: Uuid) -> bool {
        self.content()
            .read(|canvas| canvas.tree().contains(ObjectId::from_uuid(id)))
            .unwrap_or(false)
    }

    /// Which frame takes what is drawn or put down at `at`, but for `entities`.
    fn frame_for(&self, at: CanvasPoint, entities: &[CanvasEntity]) -> Option<Uuid> {
        let ids = entities.iter().map(|entity| entity.id).collect();
        self.entities.frame_under(at, &ids)
    }

    /// Puts `entities`, not on the canvas yet, into `holder`, or says why they can't be.
    fn put_into(&self, entities: &mut [CanvasEntity], holder: Option<Uuid>) {
        let Some(holder) = holder else {
            return;
        };
        let fits = self.entities.read(|content| {
            let fits = Canvas::nests(content, holder, entities);
            if fits {
                let reader = CanvasReader::new(content);
                let outer = entities
                    .iter_mut()
                    .filter(|entity| entity.holder().is_none());
                outer.for_each(|entity| reader.put_into(entity, holder));
            }
            fits
        });
        if !fits {
            self.report_too_deep();
        }
    }

    /// Writes `entities` as they are now: those not there yet into the frame at `drawn`, if they
    /// are drawn there.
    pub(crate) fn put_live(
        &self,
        entities: Vec<CanvasEntity>,
        rasters: &Rasters,
        drawn: Option<CanvasPoint>,
    ) {
        let (held, mut added): (Vec<_>, Vec<_>) = entities
            .into_iter()
            .partition(|entity| self.holds(entity.id));
        if let Some(drawn) = drawn
            && !added.is_empty()
        {
            let holder = self.frame_for(drawn, &added);
            self.put_into(&mut added, holder);
        }
        let mut operations: Vec<InfiniteCanvasOperation> = added
            .into_iter()
            .map(|entity| InfiniteCanvasOperation::Add {
                pixels: rasters.get(&entity.id).cloned(),
                entity: Box::new(entity),
            })
            .collect();
        if !held.is_empty() {
            operations.push(InfiniteCanvasOperation::Update { entities: held });
        }
        self.operate_all(&operations);
    }

    /// Writes `entity` as it is drawn now, from `start` on. A frame goes right below the lowest thing
    /// wholly within it, which its background would cover, and on top while there is none.
    fn put_drawn(&self, entity: CanvasEntity, start: CanvasPoint) {
        let (id, framed) = (entity.id, entity.is_frame());
        self.put_live(vec![entity], &Rasters::new(), Some(start));
        let Some(frame) = self.entities.get_untracked(id).filter(|_| framed) else {
            return;
        };
        let holder = frame.holder();
        let below = self
            .entities
            .lying_in(&frame)
            .next()
            .map(|lowest| lowest.id);
        let lies = self.entities.read(|content| {
            let above = Canvas::index_in(content, holder, id)? + 1;
            Some(Canvas::at_in(content, holder, above) == below)
        });
        if lies == Some(false) {
            let ids = vec![id];
            self.operate(&InfiniteCanvasOperation::Place { ids, holder, below });
        }
    }

    fn write_gesture(&self) {
        let Some(gesture) = self.gesture.get_untracked() else {
            return;
        };
        match &gesture {
            Gesture::Create {
                id,
                tool,
                start,
                current,
                ..
            } if start != current => match self.drawn_shape(&gesture) {
                Some(entity) if entity.shape == CanvasShape::Text => {
                    self.entities.set_draft(Some(entity))
                }
                Some(entity) => self.put_drawn(entity, *start),
                None if self.holds(*id) => {
                    self.operate(&InfiniteCanvasOperation::Remove { ids: vec![*id] })
                }
                None => {}
            },
            Gesture::Pen {
                id, samples, zoom, ..
            } => {
                let written = &self.cells.value().written_points;
                let from = written.get();
                if from >= 2 && self.holds(*id) {
                    if from < samples.len() {
                        self.operate(&InfiniteCanvasOperation::Extend {
                            id: *id,
                            samples: samples[from..].to_vec(),
                        });
                    }
                } else if let [start, _, ..] = samples[..] {
                    let entity = pen_entity(samples, *zoom, self.default_style());
                    let entity = seeded(entity, *id, start.at());
                    self.put_live(vec![entity], &Rasters::new(), Some(start.at()));
                }
                written.set(samples.len());
            }
            Gesture::Move {
                duplicate: true,
                rasters,
                held,
                ..
            } => {
                let mut copies = gesture_entities(&gesture);
                if copies.iter().any(|copy| self.holds(copy.id)) {
                    copies.retain(|copy| !held.contains(&copy.id));
                }
                self.put_live(copies, rasters, None)
            }
            Gesture::Endpoint { .. } => self.operate(&InfiniteCanvasOperation::Update {
                entities: self.endpoint_entities(&gesture),
            }),
            Gesture::Raster { .. } => self.write_stroke(),
            Gesture::Move { .. }
            | Gesture::Resize { .. }
            | Gesture::Rotate { .. }
            | Gesture::Bend { .. }
            | Gesture::Erase { .. } => {
                let updates = gesture_entities(&gesture);
                if !updates.is_empty() {
                    self.operate(&InfiniteCanvasOperation::Update { entities: updates });
                }
            }
            Gesture::Create { .. } | Gesture::SelectBox { .. } | Gesture::Lasso { .. } => {}
        }
    }

    fn add_selected(&self, entities: Vec<CanvasEntity>, rasters: &Rasters) {
        self.selection.set(outermost(&entities));
        let operations = entities
            .into_iter()
            .map(|entity| InfiniteCanvasOperation::Add {
                pixels: rasters.get(&entity.id).cloned(),
                entity: Box::new(entity),
            })
            .collect::<Vec<_>>();
        self.operate_all(&operations);
    }

    pub(crate) fn record_update(&self, before: Vec<CanvasEntity>, after: Vec<CanvasEntity>) {
        if before == after || after.is_empty() {
            return;
        }
        self.operate(&InfiniteCanvasOperation::Update { entities: after });
    }

    pub(crate) fn next_style(&self) -> CanvasStyle {
        let profile = self.profile.get();
        self.styles.with(|styles| {
            styles
                .get(&profile)
                .copied()
                .unwrap_or_else(|| profile_style(profile))
        })
    }

    pub(crate) fn default_style(&self) -> CanvasStyle {
        CanvasStyle {
            start_arrowhead: CanvasArrowhead::None,
            end_arrowhead: CanvasArrowhead::None,
            seed: 0,
            ..untrack(|| self.next_style())
        }
    }

    pub(crate) fn remember_style(&self, update: impl FnOnce(&mut CanvasStyle)) {
        let profile = self.profile.get_untracked();
        self.styles.update(|styles| {
            update(
                styles
                    .entry(profile)
                    .or_insert_with(|| profile_style(profile)),
            )
        });
    }

    pub(crate) fn switch_profile(&self, profile: CanvasProfile) {
        self.profile.set(profile);
        if !self.tool.get_untracked().belongs_to(profile) {
            self.put_down_tool();
        }
        if let Ok(edit) = self
            .cells
            .value()
            .content
            .read(|canvas| Canvas::set_profile(canvas, profile))
            && !edit.0.is_empty()
        {
            self.write(edit);
        }
    }

    pub(crate) fn styled(&self, mut entity: CanvasEntity) -> CanvasEntity {
        entity.style = CanvasStyle {
            seed: drawn_seed(entity.shape, entity.transform().center),
            ..self.default_style()
        };
        entity
    }

    /// Whether a pen draws because no tool is chosen, unless the canvas is only to be read.
    pub(crate) fn pen_draws(&self) -> bool {
        self.chosen.with(Option::is_none) && self.editor.editable().get()
    }

    pub(crate) fn set_tool(&self, tool: Tool) {
        if tool.selects() {
            self.cells.value().select_tool.set(Some(tool));
        }
        if let Tool::Pixel(pixel) = tool
            && pixel.draws()
        {
            self.cells.value().drawing_tool.set(pixel);
        }
        self.hold_tool(Some(tool));
    }

    fn hold_tool(&self, tool: Option<Tool>) {
        self.chosen.set(tool);
        if self.gesture.with_untracked(Option::is_some) {
            self.begin_gesture(None);
        }
    }

    pub(crate) fn select_tool(&self) -> Tool {
        match self.tool.get() {
            tool if tool.selects() => tool,
            _ => self.last_select_tool(),
        }
    }

    fn last_select_tool(&self) -> Tool {
        self.cells.value().select_tool.get().unwrap_or(Tool::Select)
    }

    pub(crate) fn switch_select_tool(&self) {
        self.set_tool(match self.tool.get_untracked() {
            Tool::Select => Tool::Lasso,
            Tool::Lasso => Tool::Select,
            _ => self.last_select_tool(),
        });
    }

    pub(crate) fn put_down_tool(&self) {
        if !self.tool.get_untracked().selects() {
            self.hold_tool(self.cells.value().select_tool.get());
        }
    }

    pub(crate) fn begin_gesture(&self, gesture: Option<Gesture>) {
        self.cancel_writes();
        if !matches!(gesture, Some(Gesture::Raster { .. })) {
            self.hold_stroke(None);
        }
        self.cells.value().written_points.set(0);
        self.gesture.set(gesture);
        self.write_gesture();
    }

    pub(crate) fn update_gesture(&self, update: impl FnOnce(&mut Gesture)) {
        let mut held = self.gesture.get_untracked();
        if let Some(gesture) = held.as_mut() {
            update(gesture);
            self.gesture.set(held);
            self.write_gesture();
        }
    }

    pub(crate) fn take_gesture(&self) -> Option<Gesture> {
        let gesture = self.gesture.get_untracked();
        if gesture.is_some() {
            self.gesture.set(None);
        }
        gesture
    }

    pub(crate) fn focus_editor(&self, entity: Option<Uuid>) {
        let entered = self.entered.get_untracked();
        self.entered.set(match entity {
            Some(entity) => entered.enter(entity),
            None => entered.leave(),
        });
    }

    pub(crate) fn edit_text(&self, entity: Option<Uuid>) {
        let was = self.editing_text.get_untracked();
        if was == entity {
            return;
        }
        let content = self.content();
        match entity {
            Some(_) => {
                content.record();
                content.take_projected();
            }
            None => content.stop_recording(),
        }
        self.cells.value().typing.set(None);
        self.editing_text.set(entity);
        if let Some(was) = was {
            self.stop_editing(was);
        }
    }

    /// Edits `entity`, a new text box, as the canvas's draft: it is written with its first
    /// keystroke (`write_draft`), and left behind unwritten if editing ends before one. The frame
    /// at `at` holds it.
    fn draft_text(&self, mut entity: CanvasEntity, at: CanvasPoint) {
        let id = entity.id;
        self.put_into(std::slice::from_mut(&mut entity), self.frame_for(at, &[]));
        self.entities.set_draft(Some(entity));
        self.edit_text(Some(id));
        self.cells.value().drafting.set(Some(id));
    }

    fn stop_editing(&self, id: Uuid) {
        let drafting = &self.cells.value().drafting;
        let draft = drafting.get() == Some(id);
        if draft {
            drafting.set(None);
        }
        let empty = self.entities.get_untracked(id).is_some_and(|entity| {
            entity.shape == CanvasShape::Text && entity.text.is_empty() && !entity.is_locked()
        });
        if empty {
            self.selection.update(|selection| {
                selection.remove(&id);
            });
        }
        if self.drafts(id) {
            self.entities.set_draft(None);
            return;
        }
        match (draft, empty) {
            (true, true) => self.drop_writes(),
            (true, false) => self.commit_writes(),
            (false, true) => self.operate(&InfiniteCanvasOperation::Remove { ids: vec![id] }),
            (false, false) => {}
        }
    }

    pub(crate) fn content(&self) -> ContentProjection<CanvasContent> {
        self.cells.value().content
    }

    pub(crate) fn retext(&self, id: Uuid, text: &str) {
        let content = self.content();
        let client = self.cells.value().client;
        if let Ok(Some(edit)) = content.read(|canvas| Canvas::retext(canvas, client, id, text)) {
            self.write(edit);
        }
    }

    pub(crate) fn fit_edited_text(&self, id: Uuid, content: Vec2) -> bool {
        let Some(held) = self.entities.get_untracked(id) else {
            return false;
        };
        let fitted = fit_text(held.clone(), content);
        let grown = fitted.transform() != held.transform();
        if grown {
            self.record_update(vec![held], vec![fitted]);
        }
        grown
    }

    pub(crate) fn edit_text_at(&self, entity: Uuid, entry: TextEntry) {
        self.cells.value().text_entry.set(Some(entry));
        self.edit_text(Some(entity));
    }

    pub(crate) fn take_text_entry(&self) -> Option<TextEntry> {
        self.cells.value().text_entry.take()
    }

    /// Has the text being edited typed into `field`. Answers what was selected in the one it was
    /// typed into before, as where its frame was removed and it is drawn on the canvas itself.
    pub(crate) fn type_into(&self, field: NodeRef) -> Option<(usize, usize)> {
        let typing = &self.cells.value().typing;
        let selected = typing.get().and_then(|(_, selected)| selected);
        typing.set(Some((field, selected)));
        selected
    }

    /// The field the text being edited is typed into.
    pub(crate) fn typed_into(&self) -> Option<NodeRef> {
        self.cells.value().typing.get().map(|(field, _)| field)
    }

    /// Notes what is selected in `field`, if the text being edited is typed into that.
    pub(crate) fn note_selected(&self, field: NodeRef, selected: Option<(usize, usize)>) {
        if self.typed_into() == Some(field) {
            self.cells.value().typing.set(Some((field, selected)));
        }
    }

    pub(crate) fn finish_text(&self) {
        self.edit_text(None);
    }

    pub(crate) fn board(&self) -> std::rc::Rc<beui::styled::Board> {
        std::rc::Rc::clone(&self.cells.value().board)
    }

    pub(crate) fn surface(&self) -> NodeRef {
        self.cells.value().surface
    }

    pub(crate) fn focus_surface(&self) {
        if let Some(surface) = self.surface().try_get() {
            surface.focus();
        }
    }

    pub(crate) fn take_context_position(&self) -> Option<CanvasPoint> {
        self.cells.value().context_position.take()
    }

    pub(crate) fn note_context_position(&self, at: Option<CanvasPoint>) {
        self.cells.value().context_position.set(at);
    }

    /// The strokes being drawn, by this person and by the others.
    pub(crate) fn strokes(&self) -> Memo<Vec<Uuid>> {
        self.strokes
    }

    pub(crate) fn being_drawn(&self, id: Uuid) -> bool {
        self.strokes.with(|strokes| strokes.contains(&id))
    }

    pub(crate) fn peer_carets(&self) -> Memo<Vec<(CanvasCaret, Color32)>> {
        self.peer_carets
    }

    /// Whether a peer writes in the text of `entity`.
    pub(crate) fn peer_writes(&self, entity: Uuid) -> bool {
        let carets = self.peer_carets;
        carets.with(|carets| carets.iter().any(|(caret, _)| caret.entity == entity))
    }

    pub(crate) fn note_caret(&self, entity: Uuid, caret: Option<SharedCaret>) {
        let held = self.caret.get_untracked();
        let caret = match caret {
            Some(caret) => Some(CanvasCaret { entity, caret }),
            None if held.is_some_and(|held| held.entity != entity) => return,
            None => None,
        };
        if held != caret {
            self.caret.set(caret);
        }
    }

    pub(crate) fn note_pointer(&self, at: CanvasPoint, by: PointerId) {
        self.pointer.set(Some(Pointing { at, by }));
    }

    pub(crate) fn hold_pointer(&self, down: bool) {
        self.cells.value().pointer_down.set(down);
    }

    pub(crate) fn pointer_held(&self) -> bool {
        self.cells.value().pointer_down.get()
    }

    pub(crate) fn note_touch(&self, touch: bool) {
        self.cells.value().touch.set(touch);
    }

    pub(crate) fn touching(&self) -> bool {
        self.cells.value().touch.get()
    }

    pub(crate) fn note_pen(&self) {
        self.cells.value().pen_seen.set(true);
    }

    /// Whether a pen is at hand, so a finger in the pen tool is not one that draws.
    pub(crate) fn has_pen(&self) -> bool {
        self.cells.value().pen_seen.get()
    }

    pub(crate) fn chosen(&self) -> Chosen {
        Chosen {
            selection: self.selection.get_untracked(),
            group: self.entered_group.get_untracked(),
            editor: self.focused_editor.get_untracked(),
        }
    }

    /// Notes what was chosen before the press under way and after it, for `choose_again`.
    pub(crate) fn note_choice(&self, choice: Option<(Chosen, Chosen)>) {
        self.cells.value().pressed_choice.set(choice);
    }

    /// Chooses again what was chosen before the press that was called off, unless something else
    /// was chosen since.
    pub(crate) fn choose_again(&self) {
        let Some((before, _)) = self
            .cells
            .value()
            .pressed_choice
            .take()
            .filter(|(_, made)| *made == self.chosen())
        else {
            return;
        };
        if self.selection.get_untracked() != before.selection {
            self.selection.set(before.selection);
        }
        if self.entered_group.get_untracked() != before.group {
            self.entered_group.set(before.group);
        }
        if self.focused_editor.get_untracked() != before.editor {
            self.focus_editor(before.editor);
        }
    }

    /// How many clicks `press` is of what is at `world`: beui counts those on the canvas, and two
    /// quick taps on neighbours are one on each.
    pub(crate) fn clicks_at(&self, press: PointerPress, world: CanvasPoint) -> u32 {
        let at = self.entity_at(world);
        let cells = self.cells.value();
        let (last, clicks) = cells.clicked.get();
        let clicks = match press.clicks > 1 && last == at {
            true => (clicks + 1).min(press.clicks),
            false => 1,
        };
        cells.clicked.set((at, clicks));
        clicks
    }

    pub(crate) fn note_retap(&self, retap: Option<(Uuid, Pos2)>) {
        self.cells.value().retapped.set(retap);
    }

    pub(crate) fn take_retap(&self) -> Option<(Uuid, Pos2)> {
        self.cells.value().retapped.take()
    }

    pub(crate) fn request_fit_selection(&self) {
        if let Some(bounds) = self.selected_bounds() {
            self.fit_into_view(bounds);
        }
    }

    pub(crate) fn first_frame(&self) -> Option<CanvasEntity> {
        self.entities.first_frame()
    }

    pub(crate) fn request_fit_frame(&self) {
        if let Some(frame) = untrack(|| self.entities.first_frame()) {
            self.fit_into_view(entity_bounds(&frame));
        }
    }

    pub(crate) fn request_fit_all(&self) {
        if untrack(|| self.entities.first_frame()).is_some() {
            return self.request_fit_frame();
        }
        let extents = self
            .entities
            .all_untracked()
            .iter()
            .filter(|entity| !entity.is_hidden())
            .map(entity_bounds)
            .reduce(WorldRect::union);
        match extents {
            Some(extents) => self.fit_into_view_within(extents, 1.0),
            None => {
                let centre = self
                    .framed()
                    .map_or_else(CanvasPoint::default, WorldRect::center);
                self.fit_into_view_within(WorldRect::from_points(centre, centre), 1.0);
            }
        }
    }

    /// The entities selected, each with all it holds, in the order the canvas draws them.
    pub(crate) fn selected_entities(&self) -> Rc<Vec<CanvasEntity>> {
        self.selected.with(|selected| Rc::clone(&selected.whole))
    }

    /// The same with what they hold for a group: what has a look, and a size of its own.
    pub(crate) fn selected_members(&self) -> Rc<Vec<CanvasEntity>> {
        self.selected.with(|selected| Rc::clone(&selected.members))
    }

    pub(crate) fn selected_members_unlocked(&self) -> Vec<CanvasEntity> {
        self.selected_members()
            .iter()
            .filter(|entity| !entity.is_locked())
            .cloned()
            .collect()
    }

    pub(crate) fn selected_unlocked(&self) -> Vec<CanvasEntity> {
        self.selected_entities()
            .iter()
            .filter(|entity| !entity.is_locked())
            .cloned()
            .collect()
    }

    pub(crate) fn selected_path(&self) -> Option<CanvasEntity> {
        match self.selected_entities().as_slice() {
            [entity] if !entity.is_locked() && entity.shape == CanvasShape::Path => {
                Some(entity.clone())
            }
            _ => None,
        }
    }

    pub(crate) fn anchors(&self, path: &CanvasEntity) -> Vec<[CanvasPoint; 2]> {
        path.bindings
            .iter()
            .zip(path_ends(path))
            .filter_map(|(binding, end)| {
                let binding = (*binding)?;
                let target = self.entities.get(binding.entity)?;
                Some([end, target.transform().to_world(binding.anchor)])
            })
            .collect()
    }

    fn binding_for(&self, point: CanvasPoint, path: Uuid, detached: bool) -> Option<CanvasBinding> {
        match detached || !self.binds.get_untracked() {
            true => None,
            false => self.binding_at(point, path),
        }
    }

    fn binding_at(&self, point: CanvasPoint, path: Uuid) -> Option<CanvasBinding> {
        let radius = HIT_RADIUS / self.scale();
        self.shown_at(point, radius)
            .into_iter()
            .filter(|entity| entity.id != path && entity.shape.bindable())
            .find(|entity| {
                let local = entity.transform().to_local(point);
                let grown = CanvasPoint::new(
                    local.x * entity.transform().size.x
                        / (entity.transform().size.x + radius * 2.0),
                    local.y * entity.transform().size.y
                        / (entity.transform().size.y + radius * 2.0),
                );
                entity.shape.contains_local(grown)
            })
            .map(|entity| CanvasBinding {
                entity: entity.id,
                anchor: entity.shape.within(entity.transform().to_local(point)),
            })
    }

    pub(crate) fn selection_has_unlocked(&self) -> bool {
        self.selected_members()
            .iter()
            .any(|entity| !entity.is_locked())
    }

    /// What selecting `id` selects: the outermost group it is in below the one entered, or itself.
    fn selection_of(&self, id: Uuid) -> Option<Uuid> {
        self.group_to_enter(id).or_else(|| {
            let there = self.holds(id) || self.entities.drafted_untracked() == Some(id);
            there.then_some(id)
        })
    }

    /// The outermost group `id` is in below the one entered.
    fn group_to_enter(&self, id: Uuid) -> Option<Uuid> {
        let entered = self.entered_group.get_untracked();
        let groups = self.entities.groups_untracked(id).into_iter();
        groups.take_while(|group| Some(*group) != entered).last()
    }

    pub(crate) fn select(&self, id: Uuid, additive: bool) {
        let Some(id) = self.selection_of(id) else {
            return;
        };
        let mut selection = self.selection.get_untracked();
        let selected = selection.contains(&id);
        if additive && selected {
            selection.remove(&id);
        } else {
            if !additive && !selected {
                selection.clear();
            }
            selection.insert(id);
        }
        self.selection.set(selection);
    }

    /// Selects `ids` alone, in the nearest group all of them are in, which is entered: one that is
    /// in another there is selected with that.
    pub(crate) fn select_all_of(&self, ids: &[Uuid]) {
        let groups = ids.iter().map(|id| self.entities.groups_untracked(*id));
        let shared = groups.reduce(|mut shared, groups| {
            shared.retain(|group| groups.contains(group));
            shared
        });
        let entered = shared.and_then(|shared| shared.first().copied());
        if self.entered_group.get_untracked() != entered {
            self.entered_group.set(entered);
        }
        self.selection
            .set(ids.iter().filter_map(|id| self.selection_of(*id)).collect());
    }

    /// Enters the group `member` is selected with, one level in, and selects what `member` is
    /// selected with there. Answers whether there was one.
    pub(crate) fn enter_group(&self, member: Uuid) -> bool {
        let Some(group) = self.group_to_enter(member) else {
            return false;
        };
        self.entered_group.set(Some(group));
        self.selection
            .set(self.selection_of(member).into_iter().collect());
        true
    }

    /// Goes out of the group entered as far as one that holds `reached`, or out of all.
    pub(crate) fn leave_groups_without(&self, reached: Option<Uuid>) {
        let Some(entered) = self.entered_group.get_untracked() else {
            return;
        };
        let around = reached.map(|id| self.entities.groups_untracked(id));
        let around = around.unwrap_or_default();
        let mut groups = std::iter::once(entered).chain(self.entities.groups_untracked(entered));
        let held = groups.find(|group| around.contains(group));
        if held != Some(entered) {
            self.entered_group.set(held);
        }
    }

    /// Goes one level out of the group entered, and selects it. Answers whether one was.
    pub(crate) fn leave_group(&self) -> bool {
        let Some(left) = self.entered_group.get_untracked() else {
            return false;
        };
        let around = self.entities.groups_untracked(left);
        self.entered_group.set(around.first().copied());
        self.selection
            .set(self.selection_of(left).into_iter().collect());
        true
    }

    /// Says so when what was deleted here, which takes what it held then, is there after all: it
    /// stays when someone put something in it meanwhile.
    fn note_kept(&self, content: &CanvasContent) {
        let Some(cells) = self.cells.try_value() else {
            return;
        };
        let mut added = false;
        cells.deleted.borrow_mut().retain(|id, held| {
            if Canvas::holder_of(content, *id).is_none() {
                return true;
            }
            let now = Canvas::with_held(content, *id);
            added |= now.iter().any(|id| !held.contains(id));
            false
        });
        if added {
            self.editor
                .report_failure("What you deleted stays: someone put something in it meanwhile.");
        }
    }

    pub(crate) fn clear_selection(&self) {
        if !self.selection.get_untracked().is_empty() {
            self.selection.set(HashSet::new());
        }
    }

    pub(crate) fn selected_bounds(&self) -> Option<WorldRect> {
        self.selected_members()
            .iter()
            .map(entity_bounds)
            .reduce(WorldRect::union)
    }

    pub(crate) fn written_at(&self, point: CanvasPoint) -> Option<CanvasEntity> {
        let writes = |entity: &CanvasEntity| super::text::writes(entity);
        match self.entity_at(point) {
            Some(id) => self.entities.get_untracked(id).filter(writes),
            None => self
                .shown_at(point, 0.0)
                .into_iter()
                .filter(writes)
                .find(|entity| {
                    entity.shape != CanvasShape::Path
                        && super::text::text_box(entity).contains(pos2(point.x, point.y))
                }),
        }
    }

    pub(crate) fn write_at(&self, point: CanvasPoint) {
        let text = self.text_at(point);
        let id = text.id;
        self.add_entity(text, point);
        self.edit_text_at(id, TextEntry::All);
    }

    fn text_at(&self, point: CanvasPoint) -> CanvasEntity {
        let mut text = self.styled(CanvasEntity::new(
            CanvasShape::Text,
            CanvasTransform::new(point, CanvasPoint::new(16.0, 32.0), 0.0),
        ));
        text.placeholder = "Text".into();
        let height = text.style.text_size.px() * text.text_style.line_height + 2.0 * TEXT_INSET;
        text.set_transform(CanvasTransform::new(
            CanvasPoint::new(point.x + 16.0 / 2.0 - TEXT_INSET, point.y),
            CanvasPoint::new(16.0, height),
            0.0,
        ));
        text
    }

    pub(crate) fn entity_at(&self, point: CanvasPoint) -> Option<Uuid> {
        let scale = self.scale();
        let radius = HIT_RADIUS / scale;
        let mut shown = self.shown_at(point, radius);
        shown.retain(|entity| hit_entity(entity, point, radius));
        let hit = |frame| shown.iter().find(|entity| entity.is_frame() == frame);
        let thing = hit(false).map(|entity| entity.id);
        // The names of frames lie above all but what is shown by its app.
        thing
            .filter(|id| self.embeds(*id))
            .or_else(|| self.frame_named_at(point))
            .or(thing)
            .or_else(|| hit(true).map(|frame| frame.id))
    }

    /// The frame whose name is at `point`.
    fn frame_named_at(&self, point: CanvasPoint) -> Option<Uuid> {
        let scale = self.scale();
        let height = self.frame_label.get_untracked().px() / scale;
        let text_size = TextSize::Sm.at(self.text_scale.get_untracked());
        let pixels = self.pixels_per_point.get_untracked();
        let width = |frame: &CanvasEntity| {
            let name = frame.text.to_str_lossy();
            let font = FontId::proportional(text_size);
            lay_out_text(&name, font, TextLayout::DEFAULT, pixels)
                .map_or(0.0, |name| name.size().x / scale)
        };
        self.entities.frames().with_untracked(|frames| {
            let named = |frame: &&CanvasEntity| {
                let corner = entity_bounds(frame).min;
                !frame.is_hidden()
                    && (corner.y - height..=corner.y).contains(&point.y)
                    && corner.x <= point.x
                    && point.x <= corner.x + width(frame)
            };
            frames.iter().rev().find(named).map(|frame| frame.id)
        })
    }

    /// What shows at `point` of what draws within `reach` of it, the topmost first.
    pub(crate) fn shown_at(&self, point: CanvasPoint, reach: f32) -> Vec<CanvasEntity> {
        let near = WorldRect::from_points(point, point).expanded(reach);
        let near = self.entities.near_untracked(near);
        showing_at(near, point, |id| self.embeds(id)).collect()
    }

    pub(crate) fn begin_erasing(&self, at: CanvasPoint) {
        self.begin_gesture(Some(Gesture::Erase {
            trail: Vec::new(),
            erased: Vec::new(),
        }));
        self.erase_toward(at, false);
    }

    pub(crate) fn erase_toward(&self, at: CanvasPoint, restore: bool) {
        let Some(Gesture::Erase { trail, .. }) = self.gesture.get_untracked() else {
            return;
        };
        let from = trail.last().copied().unwrap_or(at);
        let crossed = self.erasable_between(from, at);
        let mut restored = Vec::new();
        self.update_gesture(|gesture| {
            let Gesture::Erase { trail, erased } = gesture else {
                return;
            };
            if trail.len() == ERASER_TRAIL {
                trail.remove(0);
            }
            trail.push(at);
            match restore {
                true => {
                    let (kept, back): (Vec<_>, Vec<_>) = std::mem::take(erased)
                        .into_iter()
                        .partition(|entity| !crossed.iter().any(|hit| hit.id == entity.id));
                    *erased = kept;
                    restored = back;
                }
                false => {
                    for entity in crossed {
                        if !erased.iter().any(|held| held.id == entity.id) {
                            erased.push(entity);
                        }
                    }
                }
            }
        });
        if !restored.is_empty() {
            self.operate(&InfiniteCanvasOperation::Update { entities: restored });
        }
    }

    fn erasable_between(&self, from: CanvasPoint, to: CanvasPoint) -> Vec<CanvasEntity> {
        let radius = HIT_RADIUS / self.scale();
        let steps = (distance(from, to) / radius).ceil().max(1.0) as usize;
        let samples: Vec<CanvasPoint> = (0..=steps)
            .map(|step| {
                let t = step as f32 / steps as f32;
                CanvasPoint::new(from.x + (to.x - from.x) * t, from.y + (to.y - from.y) * t)
            })
            .collect();
        let swept = WorldRect::from_points(from, to).expanded(radius);
        let erasable = |entity: &CanvasEntity| {
            !entity.is_hidden() && !entity.is_locked() && !entity.is_frame() && !entity.is_group()
        };
        let near = self.entities.near_untracked(swept);
        let mut crossed = HashSet::new();
        for point in samples {
            let shown = showing_at(&near, point, |id| self.embeds(id));
            let hit = shown.filter(|entity| erasable(entity) && hit_entity(entity, point, radius));
            crossed.extend(hit.map(|entity| entity.id));
        }
        let crossed = (crossed.into_iter())
            .filter_map(|id| self.selection_of(id))
            .collect();
        self.entities
            .with_held(&self.entities.among_untracked(&crossed))
            .into_iter()
            .filter(erasable)
            .collect()
    }

    /// Adds `entity`, held by the frame at `at`.
    pub(crate) fn add_entity(&self, entity: CanvasEntity, at: CanvasPoint) {
        let (id, shape) = (entity.id, entity.shape);
        match shape {
            CanvasShape::Text => self.draft_text(entity, at),
            _ => self.put_live(vec![entity], &Rasters::new(), Some(at)),
        }
        self.select_added(id, shape);
    }

    fn select_added(&self, id: Uuid, shape: CanvasShape) {
        let select_after_add = !matches!(
            shape,
            CanvasShape::Path
                | CanvasShape::Rectangle
                | CanvasShape::Ellipse
                | CanvasShape::Diamond
                | CanvasShape::Freehand
        );
        let mut selection = HashSet::new();
        if select_after_add {
            selection.insert(id);
        }
        self.selection.set(selection);
    }

    /// Selects none of what a copy would lack some of, before the selection is copied
    /// (`CanvasEntity::copies_short`), and says why when that leaves nothing to copy.
    fn leave_unread(&self) {
        let selected = self.selected_entities();
        let short = |entity: &CanvasEntity| {
            let held = self.entities.with_held([entity]);
            held.iter().any(CanvasEntity::copies_short)
        };
        if !selected.iter().any(short) {
            return;
        }
        let read: HashSet<Uuid> = selected
            .iter()
            .filter(|entity| !short(entity))
            .map(|entity| entity.id)
            .collect();
        if read.is_empty() {
            self.editor.report_failure(
                "This can't be copied: some of it can't be read here, so a copy would lack it.",
            );
        }
        self.selection.set(read);
    }

    pub(crate) fn duplicate_selection(&self) {
        self.leave_unread();
        let selected = self.entities.with_held(self.selected_entities().iter());
        let rasters = self.rasters_of(&selected);
        let ids: Vec<Uuid> = selected.iter().map(|entity| entity.id).collect();
        let (mut duplicates, rasters) = duplicate_entities(
            selected,
            CanvasPoint::new(IMPORT_CASCADE_OFFSET, IMPORT_CASCADE_OFFSET),
            &rasters,
        );
        for (duplicate, of) in duplicates.iter_mut().zip(ids) {
            if duplicate.holder().is_none() {
                self.entities.put_beside(duplicate, of);
            }
        }
        self.add_selected(duplicates, &rasters);
    }

    fn rasters_of(&self, entities: &[CanvasEntity]) -> Rasters {
        self.content()
            .read(|canvas| {
                entities
                    .iter()
                    .filter(|entity| entity.shape == CanvasShape::Raster)
                    .filter_map(|entity| Some((entity.id, Canvas::raster(canvas, entity.id)?)))
                    .collect()
            })
            .unwrap_or_default()
    }

    pub(crate) fn begin_move(&self, world: CanvasPoint, duplicate: bool) {
        if duplicate {
            self.leave_unread();
        }
        let moved = self.selected_unlocked();
        let mut originals = self.entities.with_held(&moved);
        let mut rasters = Rasters::new();
        if duplicate {
            let pixels = self.rasters_of(&originals);
            (originals, rasters) = duplicate_entities(originals, CanvasPoint::default(), &pixels);
            self.selection.set(outermost(&originals));
        }
        let outermost = match duplicate {
            true => outermost(&originals),
            false => moved.iter().map(|entity| entity.id).collect(),
        };
        let held = (originals.iter())
            .map(|entity| entity.id)
            .filter(|id| !outermost.contains(id))
            .collect();
        if !duplicate {
            originals = moved;
        }
        self.begin_gesture((!originals.is_empty()).then_some(Gesture::Move {
            start: world,
            current: world,
            originals,
            held,
            duplicate,
            rasters,
            snapped: self.snaps.get_untracked(),
            carried: false,
        }));
    }

    pub(crate) fn set_hidden(&self, id: Uuid, hidden: bool) {
        let Some(held) = self.entities.get_untracked(id) else {
            return;
        };
        let mut updated = held.clone();
        updated.hidden = hidden;
        self.record_update(vec![held], vec![updated]);
    }

    /// What puts those of `moved` that are still there into `holder` or onto the canvas itself, in the
    /// order they are drawn, right below `below` or on top of what is there: None where they may
    /// not go, or are. A drag asks at each of its moves, so it reads no list whole.
    pub(crate) fn placing(
        &self,
        moved: &[Uuid],
        holder: Option<Uuid>,
        below: Option<Uuid>,
    ) -> Option<InfiniteCanvasOperation> {
        self.entities.read(|content| {
            let reader = CanvasReader::new(content);
            let moved = Canvas::in_order(content, moved.iter().copied());
            let taken: HashSet<Uuid> = moved.iter().copied().collect();
            let holds = |id| Canvas::holders(content, id).any(|holder| taken.contains(&holder));
            let takes = |holder| {
                let outline = reader.outline(holder);
                outline.is_some_and(|outline| outline.is_holder() && !outline.is_locked())
                    && !taken.contains(&holder)
                    && !holds(holder)
            };
            let stays = |id: &Uuid| reader.outline(*id).is_none_or(|moved| moved.is_locked());
            if !holder.is_none_or(takes) || moved.iter().any(stays) {
                return None;
            }
            // What another of them holds goes along with that.
            let ids: Vec<Uuid> = moved.iter().copied().filter(|id| !holds(*id)).collect();
            // Right below one of them is right below what lies over that.
            let below = below.and_then(|below| match taken.contains(&below) {
                true => {
                    let at = Canvas::index_in(content, holder, below)?;
                    let mut over = (at..).map_while(|at| Canvas::at_in(content, holder, at));
                    over.find(|over| !taken.contains(over))
                }
                false => Some(below),
            });
            let first = Canvas::index_in(content, holder, *ids.first()?);
            let stays = first.is_some_and(|first| {
                let next = first + ids.len();
                (first..)
                    .zip(&ids)
                    .all(|(at, id)| Canvas::index_in(content, holder, *id) == Some(at))
                    && match below {
                        Some(below) => Canvas::index_in(content, holder, below) == Some(next),
                        None => next == Canvas::count_in(content, holder),
                    }
            });
            (!stays).then_some(InfiniteCanvasOperation::Place { ids, holder, below })
        })
    }

    /// Does `operation`, which puts things into others, or says why it can't.
    pub(crate) fn hold(&self, operation: InfiniteCanvasOperation) {
        if (self.entities).read(|content| Canvas::too_deep(content, &operation)) {
            self.report_too_deep();
        }
        self.operate(&operation);
    }

    fn report_too_deep(&self) {
        self.editor
            .report_failure("This can't be put there: things can hold one another only 30 deep.");
    }

    /// What becomes of what a move carries, let go now: it goes into the frame at the pointer, or
    /// out of the one it is in where there is none. While that is the frame it was pressed in, as where
    /// it hangs over the edge of its own, it stays in its own as long as it touches that. A member
    /// stays in its group.
    pub(crate) fn landing(&self, gesture: &Gesture) -> Landing {
        let Gesture::Move {
            start,
            current,
            originals,
            held,
            ..
        } = gesture
        else {
            return Landing::default();
        };
        if start == current {
            return Landing::default();
        }
        let ids: HashSet<Uuid> = originals.iter().map(|entity| entity.id).collect();
        let frame = self.entities.frame_under(*current, &ids);
        let mut landing = Landing {
            frame,
            ..Landing::default()
        };
        let stays = self.entities.frame_under(*start, &ids) == frame;
        // The area of each frame something may stay in.
        let mut areas: HashMap<Uuid, Option<WorldRect>> = HashMap::new();
        let by = CanvasPoint::new(current.x - start.x, current.y - start.y);
        for entity in originals.iter().filter(|entity| !held.contains(&entity.id)) {
            let holder = (self.entities).read(|content| Canvas::holder_of(content, entity.id));
            match holder {
                None => {}
                Some(Some(holder)) if self.entities.is_group(holder) => {}
                Some(holder) if holder == frame => landing.keeping.extend(holder),
                Some(Some(holder)) if stays => {
                    let area = areas.entry(holder).or_insert_with(|| {
                        Some(entity_bounds(&self.entities.get_untracked(holder)?))
                    });
                    let there = entity_bounds(entity).moved(by.x, by.y);
                    match area.is_some_and(|area| area.touches(there)) {
                        true => {
                            landing.keeping.insert(holder);
                        }
                        false => landing.going.push(entity.id),
                    }
                }
                Some(_) => landing.going.push(entity.id),
            }
        }
        landing
    }

    pub(crate) fn selection_can_group(&self) -> bool {
        let selected = self.selected_entities();
        selected.len() > 1 && !selected.iter().any(CanvasEntity::is_locked)
    }

    pub(crate) fn group_selection(&self) {
        if !self.selection_can_group() {
            return;
        }
        let (id, ids) = (Uuid::new_v4(), self.selected_entities());
        let ids = ids.iter().map(|entity| entity.id).collect();
        self.hold(InfiniteCanvasOperation::Group { id, ids });
        if self.holds(id) {
            self.selection.set(HashSet::from([id]));
        }
    }

    pub(crate) fn selection_can_ungroup(&self) -> bool {
        self.selected_unlocked()
            .iter()
            .any(|entity| self.lets_out(entity))
    }

    fn lets_out(&self, entity: &CanvasEntity) -> bool {
        entity.is_group()
            || (entity.is_frame() && !self.entities.held_by(Some(entity.id)).is_empty())
    }

    pub(crate) fn ungroup_selection(&self) {
        let groups = self.selected_unlocked().into_iter();
        let groups: Vec<Uuid> = groups
            .filter(|entity| self.lets_out(entity))
            .map(|group| group.id)
            .collect();
        if groups.is_empty() {
            return;
        }
        let mut selection = self.selection.get_untracked();
        for group in &groups {
            selection.remove(group);
            selection.extend(self.entities.held_by(Some(*group)));
        }
        self.operate(&InfiniteCanvasOperation::Ungroup { ids: groups });
        self.selection.set(selection);
    }

    pub(crate) fn selection_can_unlock(&self) -> bool {
        self.selected_entities()
            .iter()
            .any(|entity| entity.locked && !entity.is_newer())
    }

    pub(crate) fn set_selection_locked(&self, locked: bool) {
        let before = self
            .selected_entities()
            .iter()
            .filter(|entity| entity.locked != locked && !entity.is_newer())
            .cloned()
            .collect::<Vec<_>>();
        let after = before
            .iter()
            .cloned()
            .map(|mut entity| {
                entity.locked = locked;
                entity
            })
            .collect();
        self.record_update(before, after);
    }

    pub(crate) fn align_selection(&self, alignment: Alignment) {
        let before = self.selected_unlocked();
        if before.len() < 2 {
            return;
        }
        let bounds = before
            .iter()
            .map(entity_bounds)
            .reduce(WorldRect::union)
            .unwrap();
        let after = before
            .iter()
            .cloned()
            .map(|mut entity| {
                let own = entity_bounds(&entity);
                let center = own.center();
                let (dx, dy) = match alignment {
                    Alignment::Left => (bounds.min.x - own.min.x, 0.0),
                    Alignment::HorizontalCenter => (bounds.center().x - center.x, 0.0),
                    Alignment::Right => (bounds.max.x - own.max.x, 0.0),
                    Alignment::Top => (0.0, bounds.min.y - own.min.y),
                    Alignment::VerticalCenter => (0.0, bounds.center().y - center.y),
                    Alignment::Bottom => (0.0, bounds.max.y - own.max.y),
                };
                entity.shift(CanvasPoint::new(dx, dy));
                entity
            })
            .collect();
        self.record_update(before, after);
    }

    pub(crate) fn distribute_selection(&self, horizontal: bool) {
        let before = self.selected_unlocked();
        if before.len() < 3 {
            return;
        }
        let mut ordered = before.clone();
        ordered.sort_by(|a, b| {
            let a = entity_bounds(a).center();
            let b = entity_bounds(b).center();
            let (a, b) = match horizontal {
                true => (a.x, b.x),
                false => (a.y, b.y),
            };
            a.partial_cmp(&b).unwrap_or(std::cmp::Ordering::Equal)
        });
        let first = entity_bounds(ordered.first().unwrap()).center();
        let last = entity_bounds(ordered.last().unwrap()).center();
        let span = match horizontal {
            true => last.x - first.x,
            false => last.y - first.y,
        };
        let step = span / (ordered.len() - 1) as f32;
        let after = ordered
            .iter()
            .cloned()
            .enumerate()
            .map(|(index, mut entity)| {
                let center = entity_bounds(&entity).center();
                let wanted = match horizontal {
                    true => first.x + step * index as f32,
                    false => first.y + step * index as f32,
                };
                match horizontal {
                    true => entity.shift(CanvasPoint::new(wanted - center.x, 0.0)),
                    false => entity.shift(CanvasPoint::new(0.0, wanted - center.y)),
                }
                entity
            })
            .collect();
        self.record_update(ordered, after);
    }

    pub(crate) fn can_reorder(&self, movement: CanvasLayerMove) -> bool {
        let raises = self.raises.get();
        match movement {
            CanvasLayerMove::BringToFront | CanvasLayerMove::ForwardOne => raises.up,
            CanvasLayerMove::BackOne | CanvasLayerMove::SendToBack => raises.down,
        }
    }

    pub(crate) fn reorder(&self, movement: CanvasLayerMove) {
        let ids = self
            .selected_unlocked()
            .iter()
            .map(|entity| entity.id)
            .collect::<Vec<_>>();
        if !ids.is_empty() {
            self.operate(&InfiniteCanvasOperation::Reorder { ids, movement });
        }
    }

    pub(crate) fn run(&self, command: CanvasCommand) {
        // While the board carries the selection, nothing changes what it carries.
        if self.carries() {
            return;
        }
        match command {
            CanvasCommand::SelectAll => {
                let all = self.entities.outermost_untracked();
                self.selection.set(all.into_iter().collect());
                self.put_down_tool();
            }
            CanvasCommand::InvertSelection => {
                let selection = self.selection.get_untracked();
                let mut chosen = selection.clone();
                self.entities.read(|content| {
                    for id in &selection {
                        chosen.extend(Canvas::holders(content, *id));
                    }
                });
                let inverted = self
                    .entities
                    .outermost_untracked()
                    .into_iter()
                    .filter(|id| !chosen.contains(id))
                    .collect();
                self.selection.set(inverted);
                self.put_down_tool();
            }
            CanvasCommand::Duplicate => self.duplicate_selection(),
            CanvasCommand::Delete => {
                let ids = self
                    .selected_entities()
                    .iter()
                    .filter(|entity| entity.is_removable())
                    .map(|entity| entity.id)
                    .collect::<Vec<_>>();
                if !ids.is_empty() {
                    let removed: HashSet<_> = ids.iter().copied().collect();
                    let mut selection = self.selection.get_untracked();
                    selection.retain(|id| !removed.contains(id));
                    self.selection.set(selection);
                    let mut held: HashMap<_, _> = self.entities.read(|content| {
                        let held = |id: &Uuid| {
                            let held = Canvas::with_held(content, *id);
                            (held.len() > 1).then(|| (*id, held.into_iter().collect()))
                        };
                        ids.iter().filter_map(held).collect()
                    });
                    self.operate(&InfiniteCanvasOperation::Remove { ids });
                    // What holds something locked stays, as nobody needs telling.
                    held.retain(|id, _| !self.holds(*id));
                    self.cells.value().deleted.replace(held);
                }
            }
            CanvasCommand::Lock => self.set_selection_locked(true),
            CanvasCommand::Unlock => self.set_selection_locked(false),
            CanvasCommand::Group => self.group_selection(),
            CanvasCommand::Ungroup => self.ungroup_selection(),
            CanvasCommand::Copy => {
                self.copy_selection();
            }
            CanvasCommand::Cut => {
                if self.copy_selection() {
                    let blocks = self
                        .entities
                        .leaving(&self.selected_entities())
                        .iter()
                        .filter_map(|entity| entity.block)
                        .collect::<Vec<_>>();
                    if !blocks.is_empty() {
                        self.editor.cut_blocks(&blocks, self.block_id());
                    }
                    self.run(CanvasCommand::Delete);
                }
            }
            CanvasCommand::Paste => self.ask_to_paste(),
        }
    }

    /// References to the blocks `entities` show, for `be3/blocks`.
    fn blocks_of(&self, entities: &[CanvasEntity]) -> Blocks {
        let organization = self.editor.organization_id();
        Blocks {
            blocks: entities
                .iter()
                .filter_map(|entity| entity.block)
                .map(|block| ClipBlock {
                    id: block,
                    organization: (!organization.is_nil()).then_some(organization),
                    block_type: untrack(|| self.block_type_of(block)).unwrap_or_default(),
                    title: self
                        .label_of(block)
                        .map(|label| label.name)
                        .unwrap_or_default(),
                    listed_in: None,
                })
                .collect(),
        }
    }

    /// What a copy or a drag of `entities` gives other programs: canvas items, and the blocks they
    /// show, for what takes blocks alone; none, said to the person, where they do not encode.
    pub(super) fn clip_items(&self, entities: &[CanvasEntity]) -> Option<Vec<ClipItem>> {
        let mut items = vec![self.canvas_items(entities)?.to_item()];
        let blocks = self.blocks_of(entities);
        if !blocks.blocks.is_empty() {
            items.push(blocks.to_item());
        }
        Some(items)
    }

    fn canvas_items(&self, entities: &[CanvasEntity]) -> Option<CanvasItems> {
        let mut blank = entities.to_vec();
        let mut blocks = Vec::new();
        for entity in &mut blank {
            for block in entity.blocks_mut() {
                blocks.push(std::mem::take(block));
            }
        }
        match be_wasm_schema::encode(&blank) {
            Ok(entities) => Some(CanvasItems {
                canvas: self.block_id(),
                blocks,
                entities,
            }),
            Err(error) => {
                self.editor
                    .report_failure(format!("The canvas objects could not be copied. {error}"));
                None
            }
        }
    }

    /// Copies the selection as canvas items, which name this canvas for the
    /// pixels of their raster layers, and as a PNG rendered only when a paste
    /// asks for it.
    fn copy_selection(&self) -> bool {
        self.leave_unread();
        // A text box not written yet is empty and nobody else's: it is not copied.
        let drafted = self.entities.drafted_untracked();
        let entities: Vec<CanvasEntity> = self
            .entities
            .with_held(self.selected_entities().iter())
            .into_iter()
            .filter(|entity| Some(entity.id) != drafted)
            .collect();
        if entities.is_empty() {
            return false;
        }
        let Some(items) = self.clip_items(&entities) else {
            return false;
        };
        let mut clip = Clip::items(items);
        // A frame alone is drawn as one.
        let selected = self.selected_entities();
        let items = selected.iter().map(|entity| entity.id);
        let items: Vec<Uuid> = items.filter(|id| Some(*id) != drafted).collect();
        let state = *self;
        clip = clip.with_lazy(formats::PNG, move |answer| {
            if !state.is_alive() {
                return answer(None);
            }
            let settings = super::export::ImageExport {
                items: items.clone(),
                ..super::export::ImageExport::default()
            };
            let made = std::rc::Rc::new(Cell::new(false));
            let done = std::rc::Rc::clone(&made);
            let rendering =
                super::export::png_exporter().once(state.editor(), settings, move |made| {
                    done.set(true);
                    answer(made.ok().map(|made| made.content.data().to_vec().into()));
                });
            let cells = state.cells.value();
            let mut renderings = cells.rendering.borrow_mut();
            renderings.retain(|(made, _)| !made.get());
            renderings.push((made, rendering));
        });
        let text = entities
            .iter()
            .filter(|entity| entity.shape == CanvasShape::Text)
            .map(|entity| entity.text.to_str_lossy().into_owned())
            .filter(|text| !text.is_empty())
            .collect::<Vec<_>>();
        if !text.is_empty() {
            clip = clip.with(ClipItem::text(text.join("\n")));
        }
        copy(clip);
        true
    }

    fn paste_center(&self) -> CanvasPoint {
        let context = self.take_context_position();
        self.pointer
            .get_untracked()
            .map(|pointer| pointer.at)
            .or(context)
            .unwrap_or_else(|| self.viewport_center())
    }

    pub(crate) fn ask_to_paste(&self) {
        be_sdk_beui::beui::reactive::request_paste();
    }

    /// Puts canvas items about `at`, or under the pointer for a paste, once the canvas they
    /// came from has loaded the pixels of their raster layers; `moves` takes them out of it.
    /// Entities that show blocks wait for the host to say which of those
    /// blocks may be pasted here; the rest are left out.
    fn paste_items(&self, items: CanvasItems, at: Option<CanvasPoint>, moves: bool) {
        match be_wasm_schema::decode::<Vec<CanvasEntity>>(&items.entities) {
            Ok(mut entities) if !entities.is_empty() => {
                let mut named = entities
                    .iter_mut()
                    .flat_map(CanvasEntity::blocks_mut)
                    .collect::<Vec<_>>();
                if named.len() != items.blocks.len() {
                    return self.editor.report_failure(
                        "The canvas objects could not be pasted. The clip names the wrong number of blocks.",
                    );
                }
                for (block, from) in named.iter_mut().zip(items.blocks) {
                    **block = from;
                }
                let canvas = items.canvas;
                let pasting = self.cells.value().pasting;
                let blocks = entities
                    .iter()
                    .filter_map(|entity| entity.block)
                    .collect::<Vec<_>>();
                let paste = move |entities, moved| Pasting {
                    canvas,
                    entities,
                    at,
                    moves: moves.then_some(moved),
                };
                if blocks.is_empty() {
                    return pasting.set(Some(paste(entities, Vec::new())));
                }
                // As a cut and a paste do: the blocks that are the other canvas's come along.
                if moves {
                    self.editor.cut_blocks(&blocks, canvas);
                }
                let state = *self;
                let asked =
                    self.editor
                        .paste_blocks(&blocks, BlockParent::Block(self.block_id()), false);
                self.editor.then(asked, move |pasted| {
                    if !state.is_alive() {
                        return;
                    }
                    let allowed = pasted
                        .iter()
                        .map(|pasted| pasted.block)
                        .collect::<HashSet<_>>();
                    let entities = entities
                        .into_iter()
                        .filter(|entity| entity.block.is_none_or(|block| allowed.contains(&block)))
                        .collect::<Vec<_>>();
                    let moved = pasted.iter().map(|pasted| MovedBlock {
                        block: pasted.block,
                        parent: pasted.moved.then_some(DeletedFrom::Block(canvas)),
                    });
                    let entities = without_empty_groups(entities);
                    if !entities.is_empty() {
                        pasting.set(Some(paste(entities, moved.collect())));
                    }
                });
            }
            Ok(_) => {}
            Err(error) => self
                .editor
                .report_failure(format!("The canvas objects could not be pasted. {error}")),
        }
    }

    /// Pastes references to blocks as editors under the pointer, those the
    /// host lets this canvas show.
    fn paste_blocks(&self, blocks: Blocks) {
        let ids = blocks
            .blocks
            .iter()
            .map(|block| block.id)
            .collect::<Vec<_>>();
        let state = *self;
        let (center, holder) = self.paste_place(&HashSet::new());
        let asked = self
            .editor
            .paste_blocks(&ids, BlockParent::Block(self.block_id()), false);
        self.editor.then(asked, move |pasted| {
            if !state.is_alive() {
                return;
            }
            state.add_direct_editors(
                pasted
                    .into_iter()
                    .enumerate()
                    .map(|(index, pasted)| {
                        let offset = IMPORT_CASCADE_OFFSET * index as f32;
                        (
                            pasted.block,
                            CanvasPoint::new(center.x + offset, center.y + offset),
                            None,
                        )
                    })
                    .collect(),
                holder,
            );
            state.put_down_tool();
        });
    }

    /// The pixels of the raster layers among `entities`, read from `canvas`,
    /// this one or another.
    fn rasters_from(&self, canvas: Uuid, entities: &[CanvasEntity]) -> Result<Rasters, Pending> {
        let layered = entities
            .iter()
            .any(|entity| entity.shape == CanvasShape::Raster);
        if !layered {
            return Ok(Rasters::new());
        }
        if canvas == self.block_id() {
            return Ok(self.rasters_of(entities));
        }
        self.editor
            .content_signal::<CanvasContent>(canvas)
            .read(|content| {
                entities
                    .iter()
                    .filter(|entity| entity.shape == CanvasShape::Raster)
                    .filter_map(|entity| Some((entity.id, Canvas::raster(content, entity.id)?)))
                    .collect()
            })
    }

    /// Where a paste without a place of its own goes, and what takes it: the holder selected, or the
    /// frame there, but for `copies`, those of what is pasted and that itself, beside which it goes.
    fn paste_place(&self, copies: &HashSet<Uuid>) -> (CanvasPoint, Option<Uuid>) {
        let at = self.paste_center();
        let selected = self.selected_entities();
        if let [holder] = &selected[..]
            && holder.is_holder()
            && !holder.is_locked()
            && !copies.contains(&holder.id)
        {
            let bounds = entity_bounds(holder);
            let at = match bounds.contains(at) {
                true => at,
                false => bounds.center(),
            };
            return (at, Some(holder.id));
        }
        (at, self.entities.frame_under(at, copies))
    }

    fn place_pasted(
        &self,
        entities: Vec<CanvasEntity>,
        rasters: &Rasters,
        at: Option<CanvasPoint>,
    ) {
        let Some(bounds) = entities.iter().map(entity_bounds).reduce(WorldRect::union) else {
            return;
        };
        let from = bounds.center();
        let cells = self.cells.value();
        cells.pasted.borrow_mut().copying(&entities);
        let (to, holder) = match at {
            Some(at) => (at, self.frame_for(at, &entities)),
            None => self.paste_place(&cells.pasted.borrow().same),
        };
        let (mut duplicates, rasters) = duplicate_entities(
            entities,
            CanvasPoint::new(to.x - from.x, to.y - from.y),
            rasters,
        );
        (cells.pasted.borrow_mut().same).extend(outermost(&duplicates));
        self.put_into(&mut duplicates, holder);
        self.add_selected(duplicates, &rasters);
        self.put_down_tool();
    }

    pub(crate) fn open_block_picker(self, center: Option<CanvasPoint>) {
        let at = center.unwrap_or_else(|| self.viewport_center());
        let cells = self.cells.value();
        cells.picking_at.set(at);
        self.pick_block_from(Some(at), cells.picking_from);
    }

    pub(crate) fn open_block_picker_at(self, button: NodeRef) {
        self.pick_block_from(None, button);
    }

    fn pick_block_from(self, center: Option<CanvasPoint>, anchor: impl Into<PickAnchor>) {
        let state = self;
        self.editor
            .pick_block(BlockFilter::default(), anchor, move |picked| {
                if state.is_alive() {
                    state.place_picked_block(picked.block_id, center);
                }
            });
    }

    fn place_picked_block(&self, block_id: Uuid, center: Option<CanvasPoint>) {
        let center = center.unwrap_or_else(|| self.viewport_center());
        self.editor
            .set_parent(block_id, BlockParent::Block(self.block_id()));
        self.add_direct_editor(block_id, center);
        self.put_down_tool();
    }

    pub(crate) fn open_image_picker(self, center: Option<CanvasPoint>) {
        self.cells.value().pending_image_center.set(center);
        let state = self;
        let editor = self.editor;
        editor.then(editor.pick_file(image_filter()), move |pick| {
            if state.is_alive() {
                state.take_image_pick(pick);
            }
        });
    }

    pub(crate) fn open_component_picker(self, anchor: impl Into<be_sdk_beui::PickAnchor>) {
        let selected = self
            .selected_entities()
            .iter()
            .map(|entity| entity.id)
            .collect::<HashSet<_>>();
        let state = self;
        self.editor.pick_block(
            BlockFilter {
                name: "Component".to_owned(),
                block_types: vec![DatabaseSchemaContent::CONTENT_TYPE],
                ..BlockFilter::default()
            },
            anchor,
            move |picked| {
                if state.is_alive() {
                    state.attach_picked_component(&selected, picked.block_id);
                }
            },
        );
    }

    fn attach_picked_component(&self, selected: &HashSet<Uuid>, reference: Uuid) {
        let before = self.entities.among_untracked(selected);
        let mut after = before.clone();
        attach_component(&mut after, selected, reference);
        self.record_update(before, after);
    }

    pub(crate) fn open_value_picker(self, schema_id: Uuid, request: DatabaseBlockPickRequest) {
        let field_id = request.field_id;
        let selected = self.selection.get_untracked();
        let filter = match request.block_type {
            Some(block_type) => BlockFilter {
                name: "Value".to_owned(),
                block_types: vec![block_type],
                ..BlockFilter::default()
            },
            None => BlockFilter::default(),
        };
        let state = self;
        self.editor
            .pick_block(filter, request.anchor, move |picked| {
                if state.is_alive() {
                    state.set_picked_value(&selected, schema_id, field_id, picked.block_id);
                }
            });
    }

    fn set_picked_value(
        &self,
        selected: &HashSet<Uuid>,
        schema_id: Uuid,
        field_id: Uuid,
        reference: Uuid,
    ) {
        let before = self.entities.among_untracked(selected);
        let mut after = before.clone();
        set_component_value(
            &mut after,
            selected,
            schema_id,
            field_id,
            Some(DatabaseValue::Block(reference).into()),
        );
        self.record_update(before, after);
    }

    pub(crate) fn update_selected(
        &self,
        compatible: impl Fn(&CanvasEntity) -> bool,
        mut update: impl FnMut(&mut CanvasStyle),
    ) {
        self.remember_style(&mut update);
        let before = self
            .selected_members()
            .iter()
            .filter(|entity| compatible(entity))
            .cloned()
            .collect::<Vec<_>>();
        let after = before
            .iter()
            .cloned()
            .map(|mut entity| {
                update(&mut entity.style);
                entity
            })
            .collect();
        self.record_update(before, after);
    }

    pub(crate) fn update_selected_text(
        &self,
        mut update: impl FnMut(&mut CanvasTextStyle, &mut CanvasStyle),
    ) {
        let before = self
            .selected_members()
            .iter()
            .filter(|entity| entity.shape == CanvasShape::Text)
            .cloned()
            .collect::<Vec<_>>();
        let after = before
            .iter()
            .cloned()
            .map(|mut entity| {
                update(&mut entity.text_style, &mut entity.style);
                entity
            })
            .collect::<Vec<_>>();
        if let Some(text_size) = after.first().map(|entity| entity.style.text_size) {
            self.remember_style(|style| style.text_size = text_size);
        }
        self.record_update(before, after);
    }
}

/// Those of `entities` that none of them holds.
fn outermost(entities: &[CanvasEntity]) -> HashSet<Uuid> {
    let ids: HashSet<Uuid> = entities.iter().map(|entity| entity.id).collect();
    let held = |entity: &&CanvasEntity| entity.holder().is_some_and(|holder| ids.contains(&holder));
    let outermost = entities.iter().filter(|entity| !held(entity));
    outermost.map(|entity| entity.id).collect()
}

/// The frame around the `selected` members.
pub(crate) fn selection_frame(selected: &[CanvasEntity]) -> Option<SelectionFrame> {
    match selected {
        [] => None,
        [entity] => Some(SelectionFrame {
            center: entity.transform().center,
            size: entity.transform().size,
            rotation: entity.transform().rotation,
        }),
        _ => selected
            .iter()
            .map(entity_bounds)
            .reduce(WorldRect::union)
            .map(SelectionFrame::from_world_rect),
    }
}

pub(crate) fn selected_outlines(selected: &[CanvasEntity]) -> Vec<SelectionFrame> {
    if selected.len() < 2 {
        return Vec::new();
    }
    selected
        .iter()
        .map(|entity| SelectionFrame {
            center: entity.transform().center,
            size: entity.transform().size,
            rotation: entity.transform().rotation,
        })
        .collect()
}

pub(crate) fn attach_component(
    entities: &mut [CanvasEntity],
    selected: &HashSet<Uuid>,
    schema_id: Uuid,
) {
    for entity in entities {
        if selected.contains(&entity.id)
            && !entity
                .components
                .iter()
                .any(|component| component.schema_id == schema_id)
        {
            entity.components.push(CanvasComponent {
                schema_id,
                values: BTreeMap::new(),
                unread: BTreeMap::new(),
            });
        }
    }
}

/// Clears the value of `field_id` where it is damaged: the others' stay, as it is not theirs that
/// was shown.
pub(crate) fn clear_damaged_value(
    entities: &mut [CanvasEntity],
    selected: &HashSet<Uuid>,
    schema_id: Uuid,
    field_id: Uuid,
) {
    let selected = (entities.iter_mut()).filter(|entity| selected.contains(&entity.id));
    for component in selected.flat_map(|entity| &mut entity.components) {
        if component.schema_id == schema_id
            && component.unread.get(&field_id) == Some(&Misread::Damaged)
        {
            component.unread.remove(&field_id);
        }
    }
}

pub(crate) fn set_component_value(
    entities: &mut [CanvasEntity],
    selected: &HashSet<Uuid>,
    schema_id: Uuid,
    field_id: Uuid,
    value: Option<CellValue>,
) {
    for entity in entities {
        if !selected.contains(&entity.id) {
            continue;
        }
        let Some(component) = entity
            .components
            .iter_mut()
            .find(|component| component.schema_id == schema_id)
        else {
            continue;
        };
        match value.clone() {
            Some(value) => component.values.insert(field_id, value),
            None => component.values.remove(&field_id),
        };
    }
}

pub(crate) fn remove_component(
    entities: &mut [CanvasEntity],
    selected: &HashSet<Uuid>,
    schema_id: Uuid,
) {
    for entity in entities {
        if selected.contains(&entity.id) {
            entity
                .components
                .retain(|component| component.schema_id != schema_id);
        }
    }
}

impl CanvasState {
    pub(crate) fn edit_components(
        &self,
        edit: impl FnOnce(&mut Vec<CanvasEntity>, &HashSet<Uuid>),
    ) {
        let selection = self.selection.get_untracked();
        let before = self.selected_entities().to_vec();
        let mut after = before.clone();
        edit(&mut after, &selection);
        self.record_update(before, after);
    }

    pub(crate) fn selection_defaults_to_proportional(&self) -> bool {
        self.selected_members_unlocked().iter().any(|entity| {
            entity.shape == CanvasShape::Raster
                || entity.shape.embeds_block()
                    && self
                        .peek_child(entity.id)
                        .capabilities
                        .preserve_aspect_ratio
        })
    }

    pub(crate) fn selection_forces_proportional(&self) -> bool {
        self.selected_members_unlocked().iter().any(|entity| {
            entity.shape == CanvasShape::Editor
                && self
                    .peek_child(entity.id)
                    .capabilities
                    .preserve_aspect_ratio
        })
    }

    pub(crate) fn selection_allows_rotation(&self) -> bool {
        self.selected_members_unlocked()
            .iter()
            .all(|entity| match entity.shape {
                CanvasShape::Editor => {
                    let state = self.peek_child(entity.id);
                    !state.placed || state.capabilities.rotation
                }
                CanvasShape::Frame
                | CanvasShape::Text
                | CanvasShape::Raster
                | CanvasShape::Group => false,
                _ => true,
            })
    }

    pub(crate) fn selection_resize(&self) -> ResizeMode {
        let selected = self.selected_members_unlocked();
        if selected.is_empty() {
            return ResizeMode::None;
        }
        let mut horizontal = true;
        let mut vertical = true;
        for entity in &selected {
            let resize = self.resize_mode(entity);
            horizontal &= resize.horizontal();
            vertical &= resize.vertical();
        }
        match (horizontal, vertical) {
            (true, true) => ResizeMode::Both,
            (true, false) => ResizeMode::Horizontal,
            (false, true) => ResizeMode::Vertical,
            (false, false) => ResizeMode::None,
        }
    }

    pub(crate) fn selection_handles(&self) -> (ResizeMode, bool) {
        match self.selection_resize() {
            ResizeMode::None if self.selection_has_unlocked() => (ResizeMode::Both, true),
            resize => (resize, false),
        }
    }

    pub(crate) fn add_direct_editor(&self, block_id: Uuid, center: CanvasPoint) {
        self.add_direct_editors(vec![(block_id, center, None)], self.frame_for(center, &[]));
    }

    /// Adds a card for each block, about its point, in one undo step with their first fits
    /// (`Adding`), and selects them. One of a picture whose size is known has that size at once.
    /// `holder` holds them.
    fn add_direct_editors(
        &self,
        blocks: Vec<(Uuid, CanvasPoint, Option<(u32, u32)>)>,
        holder: Option<Uuid>,
    ) {
        if blocks.is_empty() {
            return;
        }
        let sized = |picture: Option<(u32, u32)>| {
            picture.map_or_else(new_card_size, |(width, height)| {
                direct_editor_entity_size(Vec2::new(width as f32, height as f32), 1.0)
            })
        };
        let mut entities: Vec<CanvasEntity> = blocks
            .into_iter()
            .map(|(block_id, center, picture)| {
                let transform = CanvasTransform::new(center, sized(picture), 0.0);
                let mut card = CanvasEntity::new(CanvasShape::Editor, transform);
                card.block = Some(block_id);
                card
            })
            .collect();
        self.put_into(&mut entities, holder);
        let ids: HashSet<Uuid> = entities.iter().map(|entity| entity.id).collect();
        self.open_for_gesture();
        let cells = self.cells.value();
        let (group, own) = match cells.holding.get().or(cells.writing.get()) {
            Some(open) => (open, false),
            None => (self.content().begin_gesture(), true),
        };
        cells
            .placeholders
            .borrow_mut()
            .extend(entities.iter().map(|entity| {
                (
                    entity.id,
                    Placeholder {
                        entity: entity.clone(),
                        fitted: false,
                    },
                )
            }));
        cells.adding.borrow_mut().push(Adding {
            group,
            own,
            committed: false,
            waiting: ids.clone(),
        });
        self.selection.set(ids);
        let added: Vec<InfiniteCanvasOperation> = entities
            .into_iter()
            .map(|entity| InfiniteCanvasOperation::Add {
                entity: Box::new(entity),
                pixels: None,
            })
            .collect();
        if let Some(edit) = self.edit_of(&added) {
            self.content().operate_in(group, edit);
        }
    }

    fn add_imported_image(
        &self,
        image: &ImageContent,
        size: Option<(u32, u32)>,
        center: CanvasPoint,
        holder: Option<Uuid>,
    ) {
        let block = self.editor.create(image, self.editor.here());
        self.add_direct_editors(vec![(block, center, size)], holder);
    }

    pub(crate) fn toggle_selected_block_mode(&self) {
        let selected = self.selected_entities();
        let [entity] = selected.as_slice() else {
            return;
        };
        let Some(block_id) = entity.block else {
            return;
        };
        let updated = match entity.shape {
            CanvasShape::Editor => {
                if self.focused_editor.get_untracked() == Some(entity.id) {
                    self.focus_editor(None);
                }
                direct_editor_to_preview(entity, block_id)
            }
            CanvasShape::Block => self
                .peek_child(entity.id)
                .said
                .intrinsic
                .map(|intrinsic| preview_to_direct_editor(entity, block_id, intrinsic)),
            _ => None,
        };
        if let Some(updated) = updated {
            self.record_update(vec![entity.clone()], vec![updated]);
        }
    }

    pub(crate) fn edit_selected(&self) {
        let selected = self.selected_entities();
        let [entity] = selected.as_slice() else {
            return;
        };
        match (entity.shape, entity.block) {
            (CanvasShape::Editor, Some(block_id)) => {
                if self.interaction(entity.id) == Some(InteractionMode::Playback) {
                    self.open_referenced_block(block_id);
                } else {
                    self.focus_editor(Some(entity.id));
                }
            }
            (shape, _) if !entity.is_locked() && (shape == CanvasShape::Text || labels(shape)) => {
                self.edit_text_at(entity.id, TextEntry::All);
            }
            (CanvasShape::Block | CanvasShape::Image, Some(block_id)) => {
                self.open_referenced_block(block_id)
            }
            _ => {}
        }
    }

    pub(crate) fn open_referenced_block(&self, id: Uuid) {
        let Some(block_type) = self.block_type_of(id) else {
            return;
        };
        self.editor.open(OpenRequest::of(id, block_type));
    }

    pub(crate) fn finish_gesture(&self, gesture: Gesture) {
        match gesture {
            Gesture::Create { .. } => {
                let Some(entity) = self.drawn_shape(&gesture) else {
                    return;
                };
                let (created, shape) = (entity.id, entity.shape);
                let Gesture::Create { start, .. } = gesture else {
                    return;
                };
                match shape {
                    CanvasShape::Text => self.draft_text(entity, start),
                    _ => self.put_drawn(entity, start),
                }
                if shape == CanvasShape::Frame {
                    let frame = self.entities.get_untracked(created);
                    let within = (frame.iter()).flat_map(|frame| self.entities.lying_in(frame));
                    let ids = within.filter(|entity| !entity.is_locked());
                    let ids = ids.map(|entity| entity.id).collect();
                    let (holder, below) = (Some(created), None);
                    self.hold(InfiniteCanvasOperation::Place { ids, holder, below });
                }
                self.select_added(created, shape);
                if !self.tool_locked.get_untracked() {
                    self.put_down_tool();
                    self.selection.set(HashSet::from([created]));
                }
            }
            Gesture::Pen {
                id, samples, zoom, ..
            } => {
                if let Some(start) = samples.first() {
                    let entity = pen_entity(&samples, zoom, self.default_style());
                    let entity = seeded(entity, id, start.at());
                    self.put_live(vec![entity], &Rasters::new(), Some(start.at()));
                    self.select_added(id, CanvasShape::Freehand);
                }
            }
            Gesture::SelectBox {
                start,
                current,
                from_center,
                additive,
                ..
            } => {
                let mut selection = match additive {
                    true => self.selection.get_untracked(),
                    false => HashSet::new(),
                };
                if distance(start, current) >= HIT_RADIUS / self.scale() {
                    let box_rect = gesture_rect(start, current, from_center);
                    let hits = self
                        .entities
                        .near_untracked(box_rect)
                        .iter()
                        .filter(|entity| {
                            !entity.is_hidden() && box_rect.contains_rect(entity_bounds(entity))
                        })
                        .map(|entity| entity.id)
                        .collect::<Vec<_>>();
                    selection.extend(hits.into_iter().filter_map(|id| self.selection_of(id)));
                }
                self.selection.set(self.entities.outer(&selection));
            }
            Gesture::Lasso { points, additive } => {
                let mut selection = match additive {
                    true => self.selection.get_untracked(),
                    false => HashSet::new(),
                };
                let hits = WorldRect::around(points.iter().copied())
                    .map(|lassoed| self.entities.near_untracked(lassoed))
                    .unwrap_or_default()
                    .iter()
                    .filter(|entity| !entity.is_hidden() && lasso_encloses(&points, entity))
                    .map(|entity| entity.id)
                    .collect::<Vec<_>>();
                selection.extend(hits.into_iter().filter_map(|id| self.selection_of(id)));
                self.selection.set(self.entities.outer(&selection));
            }
            Gesture::Erase { erased, .. } => {
                // The dimming was held: the removal alone is written.
                self.drop_hold();
                let ids: Vec<Uuid> = erased.iter().map(|entity| entity.id).collect();
                if !ids.is_empty() {
                    let mut selection = self.selection.get_untracked();
                    selection.retain(|id| !ids.contains(id));
                    self.selection.set(selection);
                    self.operate(&InfiniteCanvasOperation::Remove { ids });
                }
            }
            Gesture::Endpoint { .. } => self.operate(&InfiniteCanvasOperation::Update {
                entities: self.endpoint_entities(&gesture),
            }),
            Gesture::Raster { .. } => self.hold_stroke(None),
            Gesture::Move { .. } => {
                let landing = self.landing(&gesture);
                if !landing.going.is_empty() {
                    self.hold(InfiniteCanvasOperation::Place {
                        ids: landing.going,
                        holder: landing.frame,
                        below: None,
                    });
                }
            }
            Gesture::Resize { .. } | Gesture::Rotate { .. } | Gesture::Bend { .. } => {}
        }
    }

    fn endpoint_entities(&self, gesture: &Gesture) -> Vec<CanvasEntity> {
        let Gesture::Endpoint { end, detached, .. } = *gesture else {
            return Vec::new();
        };
        let mut moved = gesture_entities(gesture);
        for path in &mut moved {
            let at = path_ends(path)[end];
            path.bindings[end] = self.binding_for(at, path.id, detached);
        }
        moved
    }

    fn created_entity(
        &self,
        tool: Tool,
        start: CanvasPoint,
        current: CanvasPoint,
        from_center: bool,
        detached: bool,
    ) -> Option<CanvasEntity> {
        let boxed = |shape: CanvasShape| {
            let bounds = gesture_rect(start, current, from_center);
            self.styled(CanvasEntity::new(
                shape,
                CanvasTransform::new(
                    bounds.center(),
                    CanvasPoint::new(bounds.size().x.max(MIN_SIZE), bounds.size().y.max(MIN_SIZE)),
                    0.0,
                ),
            ))
        };
        match tool {
            Tool::Line | Tool::Arrow if distance(start, current) >= MIN_SIZE => {
                let mut path = self.styled(CanvasEntity::path(&[start, current]));
                if tool == Tool::Arrow {
                    path.style.end_arrowhead = CanvasArrowhead::Arrow;
                }
                path.bindings = [
                    self.binding_for(start, path.id, detached),
                    self.binding_for(current, path.id, detached),
                ];
                Some(path)
            }
            Tool::Rectangle => Some(boxed(CanvasShape::Rectangle)),
            Tool::Ellipse => Some(boxed(CanvasShape::Ellipse)),
            Tool::Diamond => Some(boxed(CanvasShape::Diamond)),
            Tool::Text if distance(start, current) < MIN_SIZE => Some(self.text_at(start)),
            Tool::Text => {
                let bounds = WorldRect::from_points(start, current);
                let size = CanvasPoint::new(bounds.size().x.max(60.0), bounds.size().y.max(32.0));
                let mut text = self.styled(CanvasEntity::new(
                    CanvasShape::Text,
                    CanvasTransform::new(bounds.center(), size, 0.0),
                ));
                text.placeholder = "Text".into();
                text.text_style = CanvasTextStyle {
                    wrap: true,
                    ..CanvasTextStyle::default()
                };
                Some(text)
            }
            Tool::Frame => {
                let bounds = gesture_rect(start, current, from_center);
                if bounds.size().x < MIN_SIZE || bounds.size().y < MIN_SIZE {
                    return None;
                }
                let count = self.entities.frames().with_untracked(Vec::len);
                let mut frame = CanvasEntity::new(
                    CanvasShape::Frame,
                    CanvasTransform::new(bounds.center(), bounds.size(), 0.0),
                );
                frame.text = format!("Frame {}", count + 1).as_str().into();
                Some(frame)
            }
            Tool::Line
            | Tool::Arrow
            | Tool::Select
            | Tool::Lasso
            | Tool::Pen
            | Tool::Eraser
            | Tool::Pixel(_) => None,
        }
    }
}

impl CanvasState {
    pub(crate) fn watch(self) {
        let state = self;
        // Left where another editor places it, it shows what it holds and nothing to change it by.
        let (in_place, placed) = (
            self.editor.in_place().signal(),
            self.editor.placed_content().signal(),
        );
        create_effect_on_change(
            move || in_place.get() && placed.get().is_some(),
            move |&worked_in, _| {
                if !worked_in {
                    state.clear_selection();
                }
            },
        );
        let pasting = self.cells.value().pasting;
        // Whether the canvas a drop takes items out of can be changed: they are copied from one
        // that cannot.
        let source = create_memo(move || {
            let paste = pasting.get().filter(|paste| paste.moves.is_some())?;
            Some(paste.canvas)
        });
        let access = create_memo(move || {
            let blocks = state
                .editor
                .blocks(BlockQuery::Block(source.get()?))
                .signal();
            Some(blocks)
        });
        create_effect(move || {
            let Some(paste) = pasting.get() else {
                return;
            };
            let taken_from = match access.get().map(|blocks| blocks.get()) {
                Some(Err(Pending::Loading)) => return,
                Some(Ok(blocks)) if blocks.iter().any(|block| block.can_edit()) => {
                    let from = state.editor.content_signal::<CanvasContent>(paste.canvas);
                    if let Err(Pending::Loading) = from.read(|_| ()) {
                        return;
                    }
                    Some(from)
                }
                _ => None,
            };
            let rasters = match state.rasters_from(paste.canvas, &paste.entities) {
                Ok(rasters) => rasters,
                Err(Pending::Loading) => return,
                Err(Pending::Failed(_)) => Rasters::new(),
            };
            untrack(|| {
                pasting.set(None);
                // Whatever could not be brought whole stays where it was, in its group: one goes
                // with the last thing in it.
                let ids = paste
                    .entities
                    .iter()
                    .filter(|entity| {
                        !entity.is_group()
                            && (entity.shape != CanvasShape::Raster
                                || rasters.contains_key(&entity.id))
                    })
                    .map(|entity| entity.id)
                    .collect();
                let Some(from) = taken_from else {
                    return state.place_pasted(paste.entities, &rasters, paste.at);
                };
                // One move, which an undo in either canvas takes back in both, once blocks move:
                // the host steps it with them.
                let blocks = paste.moves.unwrap_or_default();
                let of = (!blocks.is_empty()).then(|| BlockMove {
                    id: Uuid::now_v7(),
                    blocks,
                    from: Some(paste.canvas),
                    to: Some(state.block_id()),
                });
                let begin = |content: &ContentProjection<CanvasContent>| match &of {
                    Some(of) => content.begin_move(of.clone()),
                    None => content.begin_gesture(),
                };
                state.commit_writes();
                let content = state.content();
                let writing = &state.cells.value().writing;
                let written = writing.replace(Some(begin(&content)));
                state.place_pasted(paste.entities, &rasters, paste.at);
                if let Some(group) = writing.replace(written) {
                    content.commit_gesture(group);
                }
                // Added here first, so a move cut short leaves a copy, never nothing.
                let remove = InfiniteCanvasOperation::Remove { ids };
                if let Ok(edit) = from.read(|canvas| Canvas::edit_in(canvas, &remove)) {
                    let group = begin(&from);
                    from.operate_in(group, edit);
                    from.commit_gesture(group);
                }
            });
        });
        if self.preview {
            return;
        }
        let state = self;
        create_effect(move || {
            let Some(id) = state.editing_text.get() else {
                return;
            };
            if state
                .entities
                .get(id)
                .is_some_and(|text| !text.text.is_empty())
            {
                untrack(|| {
                    with_document(|document| {
                        document.report_after_layout(move || {
                            if state.is_alive() {
                                state.keep_draft(id);
                            }
                        })
                    })
                });
            }
        });
        let state = self;
        create_effect_on(
            move || {
                state.entities.track_edits();
                state.child_states.track();
            },
            move |_, _| state.autosize_direct_editors(),
        );
        let state = self;
        let visible = self.editor.visible().signal();
        create_effect_on(
            move || {
                visible.track();
                state.pointer.track();
                state.caret.track();
                state.selection.track();
                state.own_stroke.track();
                state.entities.drafted().track();
            },
            move |_, _| state.publish_presence(),
        );
        let state = self;
        create_effect_on(
            move || {
                state.entities.track_edits();
                state.people.track();
            },
            move |_, _| state.read_presence(),
        );
        let state = self;
        keep(
            self.editor
                .on_resized(move |size| state.resize_first_frame(size)),
        );
    }

    fn take_image_pick(&self, pick: Result<Option<StoredFile>, String>) {
        match pick {
            Ok(Some(file)) => {
                let center = self
                    .cells
                    .value()
                    .pending_image_center
                    .take()
                    .unwrap_or_else(|| self.viewport_center());
                let size = file.picture;
                let holder = self.frame_for(center, &[]);
                self.add_imported_image(&imported_image(file), size, center, holder);
                self.put_down_tool();
            }
            Err(error) => {
                self.cells.value().pending_image_center.set(None);
                self.editor
                    .report_failure(format!("The image could not be added. {error}"));
            }
            Ok(None) => self.cells.value().pending_image_center.set(None),
        }
    }

    /// Whether what is dragged in from elsewhere can go on the canvas.
    pub(crate) fn takes(&self, arrival: &Arrival) -> bool {
        self.editor.editable().current()
            && self.focused_editor.get_untracked().is_none()
            && (arrival.files().is_some()
                || arrival.blocks_into(self.block_id()).is_some()
                || arrival
                    .read::<CanvasItems>()
                    .is_some_and(|items| !items.blocks.contains(&self.block_id())))
    }

    /// The room what is dragged in from elsewhere takes: what canvas items span, else a card.
    pub(crate) fn arriving_size(&self, arrival: &Arrival) -> CanvasPoint {
        let bounds = arrival.read::<CanvasItems>().and_then(|items| {
            let entities = be_wasm_schema::decode::<Vec<CanvasEntity>>(&items.entities).ok()?;
            entities.iter().map(entity_bounds).reduce(WorldRect::union)
        });
        bounds.map_or_else(new_card_size, |bounds| {
            let size = bounds.rect().size();
            CanvasPoint::new(size.x, size.y)
        })
    }

    /// Puts what was dragged in from elsewhere on the canvas about `center`.
    pub(crate) fn take_arrival(&self, arrival: &Arrival, center: CanvasPoint) {
        if let Some(items) = arrival.read::<CanvasItems>() {
            let moves = arrival.action() == DropAction::Move;
            return self.paste_items(items, Some(center), moves);
        }
        let cascaded = move |index: usize| {
            let offset = IMPORT_CASCADE_OFFSET * index as f32;
            CanvasPoint::new(center.x + offset, center.y + offset)
        };
        let holder = self.frame_for(center, &[]);
        // Each file becomes a block of the type that takes it, which the host's types decide
        // (an image, a sound, a PDF), reusing the part the host stored it as.
        let files = arrival.files().unwrap_or_default();
        let created = files.iter().enumerate();
        self.add_direct_editors(
            created
                .map(|(index, file)| {
                    let block = self.editor.create_of_file(file, self.editor.here());
                    (block, cascaded(index), file.picture)
                })
                .collect(),
            holder,
        );
        let here = BlockParent::Block(self.block_id());
        let blocks = arrival.blocks().unwrap_or_default();
        if arrival.action() == DropAction::Copy {
            for (index, block) in blocks.iter().enumerate() {
                let state = *self;
                let asked = self.editor.copy_blocks(block.id, here);
                self.editor.then(asked, move |copied| match copied {
                    Ok(Some((copy, _))) if state.is_alive() => {
                        state.add_direct_editor(copy, cascaded(index));
                    }
                    Err(failure) => state
                        .editor
                        .report_failure(format!("The block could not be copied here. {failure}")),
                    Ok(_) => {}
                });
            }
            return;
        }
        if arrival.action() == DropAction::Move {
            for block in &blocks {
                self.editor.set_parent(block.id, here);
            }
        }
        let placed = blocks.iter().enumerate();
        self.add_direct_editors(
            placed
                .map(|(index, block)| (block.id, cascaded(index), None))
                .collect(),
            holder,
        );
    }

    pub(crate) fn take_paste(&self, pasted: ClipItem) {
        if let Some(items) = pasted.decode::<CanvasItems>() {
            return self.paste_items(items, None, false);
        }
        if let Some(blocks) = pasted.decode::<Blocks>() {
            return self.paste_blocks(blocks);
        }
        if pasted.format == formats::PNG {
            let (center, holder) = self.paste_place(&HashSet::new());
            let size = picture_size("", &pasted.data);
            let image = ImageFile::from_file("Pasted Image.png", pasted.data);
            self.add_imported_image(&image, size, center, holder);
        }
    }

    fn publish_presence(&self) {
        let cursor = self.editor.visible().current().then(|| {
            // Peers are shown nothing of a text box not written yet.
            let drafted = self.entities.drafted().get_untracked();
            CanvasCursor {
                pointer: self.pointer.get_untracked().map(|pointer| pointer.at),
                selection: self
                    .selection
                    .get_untracked()
                    .iter()
                    .copied()
                    .filter(|id| Some(*id) != drafted)
                    .collect(),
                caret: self
                    .caret
                    .get_untracked()
                    .filter(|caret| Some(caret.entity) != drafted),
                drawing: self.own_stroke.get_untracked(),
            }
        });
        if *self.cells.value().shown.borrow() == cursor {
            return;
        }
        self.editor.show(cursor.as_ref());
        self.cells.value().shown.replace(cursor);
    }

    /// The devices whose people said where they are.
    pub(crate) fn placed(&self) -> Memo<Vec<u64>> {
        let presence = self.presence;
        create_memo(move || {
            presence.with(|presence| presence.places.iter().map(|(client, _)| *client).collect())
        })
    }

    /// Brings where the person of `client` is into view.
    pub(crate) fn go_to(&self, client: u64) {
        let place = self.presence.with_untracked(|presence| {
            let mut places = presence.places.iter();
            Some(places.find(|(person, _)| *person == client)?.1)
        });
        let (Some(place), Some(view), Some(camera)) =
            (place, self.editor.canvas().current(), self.camera())
        else {
            return;
        };
        let place = view.to_canvas(camera.to_screen(point(place)));
        self.editor.reveal(Rect::from_min_max(place, place));
    }

    fn read_presence(&self) {
        let mut presence = Presence::default();
        for (person, cursor) in self.people.get_untracked() {
            let color = person.color;
            let mut place = cursor.pointer;
            if !cursor.selection.is_empty()
                && let Some(bounds) = cursor
                    .selection
                    .iter()
                    .filter_map(|id| self.entities.get_untracked(*id))
                    .map(|entity| entity_bounds(&entity))
                    .reduce(WorldRect::union)
            {
                place = place.or_else(|| Some(bounds.center()));
                presence.selections.push(RemoteSelection {
                    frame: SelectionFrame::from_world_rect(bounds),
                    color,
                });
            }
            if let Some(caret) = cursor.caret {
                presence.carets.push((caret, color));
            }
            if cursor.pointer.is_some() {
                presence.cursors.push(RemoteCursor {
                    pointer: cursor.pointer,
                    color,
                });
            }
            if let Some(place) = place {
                presence.places.push((person.client, place));
            }
        }
        self.presence.set(presence);
    }

    fn resize_first_frame(&self, size: Vec2) {
        let Some(frame) = untrack(|| self.entities.first_frame()) else {
            return;
        };
        let wanted = CanvasPoint::new(size.x.max(MIN_SIZE), size.y.max(MIN_SIZE));
        let held = frame.transform().size;
        if (wanted.x - held.x).abs() < 0.01 && (wanted.y - held.y).abs() < 0.01 {
            return;
        }
        let mut resized = frame.clone();
        resized.set_size(wanted);
        self.record_update(vec![frame], vec![resized]);
    }

    fn fit_into_view(&self, bounds: WorldRect) {
        self.fit_into_view_within(bounds, f32::INFINITY);
    }

    fn fit_into_view_within(&self, bounds: WorldRect, max_scale: f32) {
        let Some(view) = self.editor.canvas().current() else {
            return;
        };
        let Some(camera) = self.camera() else {
            return;
        };
        let shown = camera.rect_to_screen(bounds.rect());
        let stage = self.cells.value().clear.get_untracked();
        self.editor.fit(
            view.rect_to_canvas(shown),
            stage.expand(-FIT_MARGIN),
            max_scale,
        );
    }

    fn autosize_direct_editors(&self) {
        let mut before = Vec::new();
        let mut after = Vec::new();
        let placed: Vec<Uuid> = self
            .cells
            .value()
            .children
            .borrow()
            .iter()
            .filter(|(_, child)| child.placed)
            .map(|(id, _)| *id)
            .collect();
        for entity in placed
            .into_iter()
            .filter_map(|id| self.entities.get_untracked(id))
        {
            if entity.shape != CanvasShape::Editor {
                continue;
            }
            let scale = entity.scale;
            let child = self.peek_child(entity.id);
            if !child.placed {
                continue;
            }
            let placeholder = self
                .cells
                .value()
                .placeholders
                .borrow()
                .get(&entity.id)
                .cloned();
            if let Some(placeholder) = placeholder {
                if child.resize != ResizeMode::Both {
                    self.cells
                        .value()
                        .placeholders
                        .borrow_mut()
                        .remove(&entity.id);
                } else if placeholder.entity == entity {
                    if !placeholder.fitted
                        && let Some(fitted) = child
                            .said
                            .intrinsic
                            .and_then(|intrinsic| fit_to_child(&entity, intrinsic))
                    {
                        if let Some(held) = self
                            .cells
                            .value()
                            .placeholders
                            .borrow_mut()
                            .get_mut(&entity.id)
                        {
                            held.fitted = true;
                        }
                        self.write_first_size(entity.id, Some(fitted));
                    }
                    continue;
                }
            }
            let intrinsic = match child.resize {
                ResizeMode::Horizontal => {
                    let width = direct_editor_layout(&entity)
                        .map(|layout| layout.content.size().x / scale.max(f32::EPSILON))
                        .unwrap_or(MIN_SIZE);
                    child
                        .said
                        .intrinsic
                        .map(|intrinsic| Vec2::new(width, intrinsic.y))
                }
                _ => child.said.intrinsic,
            };
            let Some(intrinsic) = intrinsic else {
                continue;
            };
            let intrinsic_size = direct_editor_entity_size(intrinsic, scale);
            let desired = CanvasPoint::new(
                match child.resize.horizontal() {
                    true => entity.transform().size.x,
                    false => intrinsic_size.x,
                },
                match child.resize.vertical() {
                    true => entity.transform().size.y,
                    false => intrinsic_size.y,
                },
            );
            let unchanged = (entity.transform().size.x - desired.x).abs() < 0.01
                && (entity.transform().size.y - desired.y).abs() < 0.01
                && entity.transform().rotation == 0.0;
            let first = self.waits_for_size(entity.id);
            let updated = (!unchanged).then(|| {
                let bounds = entity_bounds(&entity);
                let mut updated = entity.clone();
                // About its centre at first, as `fit_to_child` has it, and then from its corner.
                let center = match first {
                    true => bounds.center(),
                    false => CanvasPoint::new(
                        bounds.min.x + desired.x * 0.5,
                        bounds.min.y + desired.y * 0.5,
                    ),
                };
                updated.set_transform(CanvasTransform::new(center, desired, 0.0));
                updated
            });
            // A card just added takes its first size in the add's step, whatever its resize.
            if first {
                self.write_first_size(entity.id, updated);
                continue;
            }
            let Some(updated) = updated else {
                continue;
            };
            before.push(entity);
            after.push(updated);
        }
        if before != after
            && let Some(edit) = self.edit_of(&[InfiniteCanvasOperation::Update { entities: after }])
        {
            self.open_for_gesture();
            self.write_keeping_adds(edit);
        }
    }

    fn is_placeholder(&self, entity: &CanvasEntity) -> bool {
        self.cells
            .value()
            .placeholders
            .borrow()
            .get(&entity.id)
            .is_some_and(|placeholder| placeholder.entity == *entity)
    }

    pub(crate) fn assigned_intrinsic(&self, entity: &CanvasEntity) -> Option<Vec2> {
        if entity.shape != CanvasShape::Editor {
            return None;
        }
        let scale = entity.scale;
        if self.peek_child(entity.id).resize != ResizeMode::Both || self.is_placeholder(entity) {
            return None;
        }
        let content = direct_editor_layout(entity)?.content.size();
        Some(Vec2::new(
            content.x / scale.max(f32::EPSILON),
            content.y / scale.max(f32::EPSILON),
        ))
    }
}

fn fit_text(mut entity: CanvasEntity, content: Vec2) -> CanvasEntity {
    if entity.shape != CanvasShape::Text {
        return entity;
    }
    let text_style = entity.text_style;
    let mut size = text_box_size(&text_style, entity.style.text_size.px(), content);
    if text_style.wrap {
        size = CanvasPoint::new(
            entity.transform().size.x,
            entity.transform().size.y.max(size.y),
        );
    }
    if (entity.transform().size.x - size.x).abs() >= 0.5
        || (entity.transform().size.y - size.y).abs() >= 0.5
    {
        entity.set_transform(text_grown(entity.transform(), &text_style, size));
    }
    entity
}
