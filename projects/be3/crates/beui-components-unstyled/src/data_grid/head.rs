//! The heads of the columns: a press on one selects its column, its edge drawn sets its width, and
//! its menu has the rest.

use std::cmp::Reverse;
use std::fmt::Display;

use accesskit::{Node, Role, SortDirection as Sorted};
use beui_view::primitives::*;
use beui_view::reactive::*;
use beui_view::types::icons::{ICON_FOLD_HORIZONTAL, ICON_RULER, ICON_UNFOLD_HORIZONTAL};
use beui_view::types::{
    Align, Align2, Area as Within, CursorIcon, Direction, FingerClaim, PointerPress, Pos2,
};

use super::over::Typing;
use super::selection::Editing;
use super::{
    GridArea, GridColumn, GridEdit, GridKey, GridNamed, GridSort, GridSource, GridValue, Sheet,
};
use crate::{Drag, DragEnd, MenuItem, MenuThen, Press};

/// The part of a head's end that draws its column wider or narrower.
const EDGE: f32 = 10.0;
const LEAST_WIDTH: f32 = 40.0;
const MOST_WIDTH: f32 = 1_200.0;
/// How much wider or narrower the menu makes a column at a time.
const WIDTH_STEP: f32 = 20.0;

/// What the face of a column's head is drawn from.
pub struct GridHeadHandle {
    pub column: Memo<GridColumn>,
    /// What its text is called in a test.
    pub test_id: String,
    /// Whether any of its cells is selected.
    pub chosen: Memo<bool>,
    /// The button that opens its menu, for the face to place.
    pub button: NodeId,
    pub width: Memo<f32>,
    pub height: Memo<f32>,
}

#[component]
pub(super) fn Head<R, C>(sheet: Sheet<R, C>) -> NodeId
where
    R: GridKey,
    C: GridKey + Display,
{
    let selection = sheet.selection;
    component_accessibility(create_memo(|| Node::new(Role::Row)));
    let heads = view! {
        <List direction=Direction::Horizontal spacing={sheet.metrics.line}>
            <HeadButton label={"Select all"} on_click={move || selection.select_all()}>
                {sheet.face.corner.call()}
            </HeadButton>
            <ForEach value={selection.columns}>|column: C|
                <ColumnHead sheet column />
            </ForEach>
        </List>
    };
    // The field is over the heads beside it, as far as what is typed in it goes.
    let typed_over = create_memo(move || {
        let editing = selection.editing.get();
        editing.filter(|editing| editing.row.is_none())
    });
    view! {
        <Layers>
            {sheet.face.row.call(heads)}
            <Show value={typed_over}>|editing: ReadSignal<Editing<R, C>>|
                <Typing sheet editing={editing.get_untracked()} />
            </Show>
        </Layers>
    }
}

/// A button that leaves the keyboard with the cells: by keys, the cells have what it does.
#[component]
pub(super) fn HeadButton(
    label: Prop<String>,
    #[prop(default = None)] description: Prop<Option<String>>,
    on_click: Callback<()>,
    children: NodeId,
) -> NodeId {
    component_accessibility(create_memo(move || {
        let mut node = Node::new(Role::Button);
        node.set_label(label.get());
        if let Some(description) = description.get() {
            node.set_description(description);
        }
        node
    }));
    let press = Press::new().on_click(move || on_click.call(()));
    view! {
        <Interactive
            focusable=true
            tab_stop=false
            press_focus=false
            capture_presses=Within::Whole
            presses={press.presses()}
            on_pointer={press.on_pointer()}
            on_activate={move || on_click.call(())}
        >
            {children}
        </Interactive>
    }
}

#[component]
fn ColumnHead<R, C>(sheet: Sheet<R, C>, column: C) -> NodeId
where
    R: GridKey,
    C: GridKey + Display,
{
    let selection = sheet.selection;
    let id = column;
    let said = create_memo(move || sheet.source.column.call(id));
    let place = create_memo(move || selection.column_at(id));
    let chosen = create_memo(move || {
        let area = selection.area.get();
        place
            .get()
            .zip(area)
            .is_some_and(|(place, area)| area.columns.contains(&place))
    });
    component_accessibility(create_memo(move || {
        let mut node = Node::new(Role::ColumnHeader);
        said.with(|said| {
            node.set_label(said.name.as_str());
            match said.sorted {
                Some(GridSort::Ascending) => node.set_sort_direction(Sorted::Ascending),
                Some(GridSort::Descending) => node.set_sort_direction(Sorted::Descending),
                None => {}
            }
        });
        if let Some(place) = place.get() {
            node.set_column_index(place + 1);
        }
        node
    }));
    let reach = move |press: PointerPress| {
        if let Some((row, across)) = sheet.cell_at(press.pos)
            && let Some((_, over)) = untrack(|| selection.cell_of(row, across))
        {
            selection.select_column(over, true);
            sheet.show(&GridArea::cell(row, across));
        }
    };
    let pick = move |press: PointerPress| {
        if sheet.point(GridNamed::Column(id)) {
            return;
        }
        selection.select_column(id, press.modifiers.shift);
        sheet.touched.set(press.touch);
    };
    let press = Press::new()
        .on_press(move |press: PointerPress| {
            if !press.touch {
                pick(press);
            }
        })
        .on_click_at(move |press: PointerPress| {
            if press.touch {
                pick(press);
            }
        })
        .on_secondary_press(move |press: PointerPress| {
            if !press.touch {
                selection.select_column(id, false);
                sheet.menu.set(Some(id));
            }
            true
        });
    let drag = Drag::new()
        .on_drag(move |press: PointerPress| {
            if !press.touch && sheet.pointing.with_untracked(Option::is_none) {
                reach(press);
            }
        })
        .repeat(true)
        .press(press);
    let menu = NodeRef::new();
    create_effect(move || {
        if sheet.menu.get() == Some(id) {
            sheet.menu_at.set(Some(menu));
        }
    });
    let width = create_memo(move || {
        let width = place.get().map_or(0.0, |place| sheet.width(place));
        (width - sheet.metrics.line).max(0.0)
    });
    let height = sheet.cell_height();
    let button = view! {
        <HeadButton
            @node_ref=&menu
            @test_id={sheet.part(format_args!("column-menu.{id}"))}
            label={move || said.with(|said| format!("Column {}", said.name))}
            on_click={move || sheet.menu.set(Some(id))}
        >
            {sheet.face.column_button.call(said)}
        </HeadButton>
    };
    let face = sheet.face.column.call(GridHeadHandle {
        column: said,
        test_id: sheet.part(format_args!("column.{id}")),
        chosen,
        button,
        width,
        height,
    });
    view! {
        <Layers>
            <Interactive presses={drag.presses()} on_pointer={drag.on_pointer()}>
                {face}
            </Interactive>
            <Show value={move || !sheet.source.widths_read_only.get()}>
                <Edge sheet column={id} width height />
            </Show>
        </Layers>
    }
}

/// The end of a head, which draws its column wider or narrower.
#[component]
fn Edge<R, C>(sheet: Sheet<R, C>, column: C, width: Memo<f32>, height: Memo<f32>) -> NodeId
where
    R: GridKey,
    C: GridKey + Display,
{
    let (drawn, source) = (sheet.drawn, sheet.source);
    let from = create_signal(None::<(Pos2, f32)>);
    let pressed = move |press: PointerPress| {
        let width = width.get_untracked() + sheet.metrics.line;
        from.set(Some((press.pos, width)));
    };
    let drag = Drag::new()
        .on_drag(move |press: PointerPress| {
            if let Some((start, width)) = from.get_untracked() {
                drawn.set(Some((column, clamped(width + press.pos.x - start.x))));
            }
        })
        .on_drag_end(move |end: DragEnd| {
            if let Some((_, width)) = drawn.get_untracked()
                && !end.cancelled
            {
                source.on_edit.call(GridEdit::Widened { column, width });
            }
            drawn.set(None);
        })
        .press(
            Press::new()
                .on_press(pressed)
                .on_click_at(move |press: PointerPress| {
                    if press.clicks == 2 {
                        sheet.fit(column);
                    }
                }),
        );
    view! {
        <Frame align=Align2::new(Align::End, Align::Center)>
            <Interactive
                @test_id={sheet.part(format_args!("column-edge.{column}"))}
                presses={drag.presses()}
                on_pointer={drag.on_pointer()}
                capture_presses=Within::Whole
                takes={FingerClaim::along(Direction::Horizontal)}
                cursor={Some(CursorIcon::ResizeColumn)}
            >
                <Frame width=EDGE height={height} />
            </Interactive>
        </Frame>
    }
}

/// How many of a column's cells are measured to fit it: those that say the most.
const MEASURED: usize = 64;

impl<R: GridKey, C: GridKey> Sheet<R, C> {
    /// Has the column as wide as what it holds and is called.
    pub(super) fn fit(&self, column: C) {
        let (selection, source, metrics) = (self.selection, self.source, self.metrics);
        let width = untrack(|| {
            let rows = selection
                .rows
                .with(|rows| rows[..selection.filled()].to_vec());
            let held = rows.into_iter().map(|row| source.value.call((row, column)));
            let mut held = held.collect::<Vec<GridValue>>();
            held.sort_by_cached_key(|value| Reverse(value.shown().chars().count()));
            let cells = held.into_iter().take(MEASURED);
            let cells = cells.map(|value| metrics.cell_width.call(value));
            cells.fold(
                metrics.head_width.call(source.column.call(column)),
                f32::max,
            )
        });
        // The line past the column is counted in its width.
        let width = clamped((width + metrics.line).ceil());
        source.on_edit.call(GridEdit::Widened { column, width });
    }
}

fn clamped(width: f32) -> f32 {
    width.round().clamp(LEAST_WIDTH, MOST_WIDTH)
}

/// The items of a column's menu that set its width, for the column `of`.
#[component]
pub fn GridWidthItems<R, C>(
    source: GridSource<R, C>,
    of: ReadSignal<C>,
    fit: Callback<C>,
    parts_test_id: String,
) -> Children<MenuItem>
where
    R: GridKey,
    C: GridKey,
{
    let id = move |what: &str| format!("{parts_test_id}.column.{what}");
    let locked = source.widths_read_only;
    let widen = move |by: f32| {
        let column = of.get_untracked();
        let width = untrack(|| source.column.call(column)).width;
        let width = clamped(width + by);
        source.on_edit.call(GridEdit::Widened { column, width });
    };
    view! {
        <MenuItem
            label="Wider"
            glyph=ICON_UNFOLD_HORIZONTAL
            separated=true
            then=MenuThen::Stay
            disabled={locked}
            @test_id={id("wider")}
            on_click={move || widen(WIDTH_STEP)}
        />
        <MenuItem
            label="Narrower"
            glyph=ICON_FOLD_HORIZONTAL
            then=MenuThen::Stay
            disabled={locked}
            @test_id={id("narrower")}
            on_click={move || widen(-WIDTH_STEP)}
        />
        <MenuItem
            label="Fit to contents"
            glyph=ICON_RULER
            disabled={locked}
            @test_id={id("fit")}
            on_click={move || fit.call(of.get_untracked())}
        />
    }
}
