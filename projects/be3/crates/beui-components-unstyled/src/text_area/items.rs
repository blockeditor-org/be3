//! Items of a list carried to another place in the text, by their markers: a mouse drags one, a
//! finger holds one and moves on. What is nested under an item goes with it, and moving sideways
//! picks how deep it lands.

use beui_text_editor_core::{EditorCommand, ListItem as Item, Position};
use beui_view::drag::custom;
use beui_view::primitives::*;
use beui_view::reactive::*;
use beui_view::types::{
    Align2, Area, Extent, FingerClaim, MainPointer, PointerInput, PointerPress, PointerStage, Pos2,
    Presses, Rect, Sides,
};

use super::hooks::{MarkerColumn, TextMarkerHandle};
use super::lines::RowCopy;
use super::rows::Inline;
use super::{Context, TextAreaState};
use crate::drop_site::{carrying, use_drop_site};

/// How solid an item is where it stands, while it is carried.
const LIFTED: f32 = 0.35;

/// What the words of a copy have beyond their own width, so that they wrap as they did.
const ROUNDING: f32 = 1.0;

/// An item that is carried.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct Lifted {
    state: TextAreaState,
    /// Where its marker's line starts.
    item: Position,
    /// Where in the area it was grabbed, and where a marker is there at no depth.
    from: Pos2,
    margin: f32,
}

/// Where it lands: above a line, or after the last one.
#[derive(Clone, Copy, PartialEq)]
struct Landing {
    line: usize,
    depth: usize,
    /// Where that is in the area, from the marker's left to the text's right.
    at: Pos2,
    width: f32,
    /// Whether it is where the item stands already.
    stands: bool,
}

/// What an area knows of an item carried in it.
#[derive(Clone, Copy)]
pub(super) struct Items {
    /// The lines of the item that is carried.
    lifted: Memo<Option<Item>>,
    landing: ReadSignal<Option<Landing>>,
}

impl Items {
    /// How solid a line shows.
    pub(super) fn opacity(self, line: usize) -> f32 {
        let lifted =
            |item: &Option<Item>| item.as_ref().is_some_and(|item| item.lines.contains(&line));
        match self.lifted.with(lifted) {
            true => LIFTED,
            false => 1.0,
        }
    }
}

pub(super) fn items(state: TextAreaState, context: StoredCell<Option<Context>>) -> Items {
    let own = move |lifted: &Lifted| lifted.state == state;
    let lifted = create_memo(move || {
        let lifted = carrying::<Lifted>().into_iter().find(own)?;
        state.content().track();
        item_at(state, lifted.item)
    });
    let site = use_drop_site(
        Func::new(move |lifted: Lifted| own(&lifted)),
        Func::new(move |lifted: Lifted| {
            let area = context.get().map(|cx| cx.viewport).unwrap_or_default();
            custom(area, move |at: Pos2, _| landing(context.get()?, lifted, at))
        }),
        Callback::new(move |(lifted, landing): (Lifted, Landing)| {
            if let Some(cx) = context.get() {
                land(cx, lifted, landing);
            }
        }),
    );
    Items {
        lifted,
        landing: site.over,
    }
}

fn item_at(state: TextAreaState, item: Position) -> Option<Item> {
    state.with_core_mut(|core| {
        let line = core.lines().line_of(core.position_index(item)?);
        core.list_item(line)
    })
}

/// An item as its marker is grabbed.
pub(super) struct Grabbed {
    pub(super) lifted: Lifted,
    /// Of each of its lines that is laid out, how far below the marker's it is, and how far in from
    /// the leftmost it stands.
    pub(super) shown: Vec<(usize, f32)>,
    pub(super) width: f32,
    /// Where they are from the pointer.
    pub(super) rect: Rect,
}

/// The item whose marker was grabbed.
pub(super) fn grab(cx: Context, press: PointerPress) -> Option<Grabbed> {
    let modified = press.modifiers.shift || press.modifiers.alt || press.modifiers.ctrl;
    // A caret's or a selection's handle may hang over a marker.
    let on_handle = cx.state.grab().is_some();
    if cx.locked.get_untracked() || modified || on_handle {
        return None;
    }
    let from = cx.grabbed.get();
    let line = cx.marker_at(from)?;
    let area = cx.node_rect(&cx.viewport)?;
    let item = cx.state.with_core_mut(|core| core.list_item(line))?;
    let position = cx
        .state
        .with_core(|core| core.position(core.lines().start(line)));
    // Each of its lines that is laid out, and what its words take of the width.
    let rows: Vec<(usize, Rect)> = {
        let held = cx.held.value();
        let rows = held.rows.borrow();
        let own = rows.range(item.lines.clone());
        own.filter_map(|(line, entry)| {
            let row = window_rect(entry.geometry.get()?)?;
            let lines = entry.text()?.lines().into_iter();
            let right = lines.map(|line| line.rect.max.x).reduce(f32::max)?;
            // Of one a block stands in place of, only its name is carried.
            let right = match entry.model.hidden.get_untracked() {
                true => row.min.x,
                false => right,
            };
            let words = Rect::from_min_max(row.min, Pos2::new(right, row.max.y));
            Some((*line, words))
        })
        .collect()
    };
    let whole = rows
        .iter()
        .map(|(_, words)| *words)
        .reduce(|one, other| one.union(other))?;
    let marker = cx.marker_left(line)?;
    let lifted = Lifted {
        state: cx.state,
        item: position,
        from: cx.within(area, from),
        margin: cx.within(area, Pos2::new(marker, from.y)).x - item.depth as f32 * cx.indent(),
    };
    let shown = rows
        .iter()
        .map(|(line, words)| {
            (
                line - item.lines.start,
                (words.min.x - whole.min.x) / cx.scale(),
            )
        })
        .collect();
    cx.state.set_selecting(false);
    Some(Grabbed {
        lifted,
        shown,
        width: whole.width() / cx.scale(),
        rect: whole.translate(Pos2::ZERO - press.pos),
    })
}

/// The words of a carried item under the pointer: of the lines that showed as it was lifted, each
/// as far in as it stood.
#[component]
pub(super) fn ItemCopy(
    cx: Context,
    lifted: Lifted,
    shown: Vec<(usize, f32)>,
    width: f32,
) -> NodeId {
    let first = create_memo(move || {
        cx.state.content().track();
        cx.state.with_core(|core| {
            let index = core.position_index(lifted.item).unwrap_or_default();
            core.lines().line_of(index)
        })
    });
    let lines: Vec<usize> = (0..shown.len()).collect();
    let shown = store(shown);
    let words = view! {
        <Frame width={Extent::px(width + ROUNDING)}>
            <List spacing=0.0>
                <ForEach value={lines}>|at: usize| {
                    let (within, left) = shown.with(|shown| shown[at]);
                    view! {
                        <Frame padding={Sides::ZERO.left(left)}>
                            <RowCopy cx line={create_memo(move || first.get() + within)} />
                        </Frame>
                    }
                }</ForEach>
            </List>
        </Frame>
    };
    let shown = match cx.carried {
        Some(face) => face.call(words),
        None => words,
    };
    view! {
        <Frame align={Align2::START}>{shown}</Frame>
    }
}

/// Where the item lands with the pointer `at` a place in the area: in the nearest gap, as deep as
/// the item stood and the pointer went sideways since.
fn landing(cx: Context, lifted: Lifted, at: Pos2) -> Option<Landing> {
    let area = cx.node_rect(&cx.viewport)?;
    let shown = 0.0..=area.height() / cx.scale();
    if !shown.contains(&at.y) {
        return None;
    }
    let item = item_at(cx.state, lifted.item)?;
    let rows: Vec<(usize, Rect)> = cx
        .placed_rows()
        .into_iter()
        .map(|(line, rect)| {
            let min = cx.within(area, rect.min);
            (line, Rect::from_min_size(min, rect.size() / cx.scale()))
        })
        .collect();
    let (last, end) = rows.last().map(|(line, rect)| (*line, rect.max.y))?;
    let after = cx.visible.with_untracked(|lines| {
        let next = lines.partition_point(|line| *line <= last);
        lines.get(next).copied()
    });
    let after = after.unwrap_or_else(|| cx.state.with_core(|core| core.lines().count()));
    let edges = rows.iter().map(|(line, rect)| (*line, rect.min.y));
    let own = rows
        .iter()
        .filter(|(line, _)| item.lines.contains(line))
        .map(|(_, rect)| *rect)
        .reduce(|one, other| one.union(other));
    let gaps = edges.chain([(after, end)]).filter_map(|(line, y)| {
        let gap = cx.state.with_core_mut(|core| core.list_gap(&item, line))?;
        let within = |own: &Rect| (own.min.y..own.max.y).contains(&at.y);
        match gap.line == item.lines.start && own.as_ref().is_some_and(within) {
            true => Some((0.0, y, gap)),
            false => shown.contains(&y).then(|| ((y - at.y).abs(), y, gap)),
        }
    });
    let (_, y, gap) = gaps.min_by(|a, b| a.0.total_cmp(&b.0))?;
    let steps = ((at.x - lifted.from.x) / cx.indent()).round() as isize;
    let depth = item
        .depth
        .saturating_add_signed(steps)
        .clamp(*gap.depths.start(), *gap.depths.end());
    let right = own.or(rows.first().map(|(_, rect)| *rect))?.max.x;
    let left = lifted.margin + depth as f32 * cx.indent();
    let stands = gap.line == item.lines.start;
    let y = match own.filter(|_| stands) {
        // Its top may be scrolled out.
        Some(own) => own.min.y.max(*shown.start()),
        None => y,
    };
    Some(Landing {
        line: gap.line,
        depth,
        at: Pos2::new(left, y),
        width: (right - left).max(0.0),
        stands: stands && depth == item.depth,
    })
}

fn land(cx: Context, lifted: Lifted, landing: Landing) {
    if landing.stands || cx.locked.get_untracked() {
        return;
    }
    let to = cx.state.with_core(|core| {
        let lines = core.lines();
        core.position(match landing.line < lines.count() {
            true => lines.start(landing.line),
            false => usize::MAX,
        })
    });
    cx.state.execute(EditorCommand::MoveItem {
        item: lifted.item,
        to,
        depth: landing.depth,
    });
}

/// The line that shows where a carried item lands.
#[component]
pub(super) fn LandingLine(items: Items, face: BuildFn<NodeId>) -> DynamicSegment<CanvasItem> {
    let landing = create_memo(move || items.landing.get().filter(|landing| !landing.stands));
    let shown = create_memo(move || landing.with(Option::is_some));
    let of = move |part: fn(Landing) -> f32| create_memo(move || landing.get().map_or(0.0, part));
    let (x, y) = (of(|landing| landing.at.x), of(|landing| landing.at.y));
    let width = of(|landing| landing.width);
    view! {
        <Show value={shown}>
            <CanvasItem x y width={width}>{face.call()}</CanvasItem>
        </Show>
    }
}

/// A task's marker: its box, which a click checks, in a column where fingers are the main pointer
/// that takes theirs up to the text. Either carries the item as a marker of any kind does.
#[component]
pub fn CheckColumn(marker: TextMarkerHandle, content: NodeId) -> NodeId {
    let TextMarkerHandle {
        cx,
        checked,
        disabled,
        ..
    } = marker;
    let pointer = use_main_pointer();
    let finger =
        create_memo(move || Area::when(pointer.get() == MainPointer::Coarse && !disabled.get()));
    let grip = cx.grip.get();
    let carries = move |input: PointerInput| {
        if input.stage == PointerStage::Down {
            cx.grabbed.set(input.pos);
        }
        grip.is_some_and(|grip| grip.on_pointer().call(input))
    };
    let takes = move || grip.map_or(Prop::Static(FingerClaim::none()), |grip| grip.takes_none());
    let press = crate::Press::new().on_click(move || checked.set(!checked.get_untracked()));
    let pressed = press.on_pointer();
    let content = view! {
        <Interactive
            capture_presses=true
            press_focus=false
            presses={Presses::PRIMARY}
            on_pointer={carries}
            takes={takes()}
        >
            {content}
        </Interactive>
    };
    view! {
        <Interactive
            hit_area={finger}
            capture_presses={finger}
            press_focus=false
            presses={press.presses()}
            on_pointer={move |input: PointerInput| carries(input) | pressed.call(input)}
            takes={takes()}
        >
            <MarkerColumn marker content />
        </Interactive>
    }
}

impl Context {
    /// The line of the list marker `pos` is on.
    pub(super) fn marker_at(&self, pos: Pos2) -> Option<usize> {
        let (entry, _, item) = self.inline_at(pos)?;
        matches!(item.inline, Inline::Marker(_)).then(|| entry.model.line.get_untracked())
    }

    /// The left of `line`'s marker, in the window.
    fn marker_left(&self, line: usize) -> Option<f32> {
        let entry = self.entry(line)?;
        let row = entry.row();
        let marker = row.to_display(row.start + row.row.look.marker.start);
        Some(entry.text()?.caret_rect(marker, 0.0)?.min.x)
    }

    /// How far right a list stands from the one it is in.
    fn indent(&self) -> f32 {
        self.font_size.get_untracked() * self.document.get_untracked().list_indent_em()
    }

    /// Where a place in the window is in the area, which is at `area` there.
    fn within(&self, area: Rect, pos: Pos2) -> Pos2 {
        Pos2::ZERO + (pos - area.min) / self.scale()
    }

    /// The lines that are laid out, and where they are in the window.
    fn placed_rows(&self) -> Vec<(usize, Rect)> {
        let held = self.held.value();
        let rows = held.rows.borrow();
        rows.iter()
            .filter_map(|(line, entry)| Some((*line, entry.rect()?)))
            .collect()
    }
}
