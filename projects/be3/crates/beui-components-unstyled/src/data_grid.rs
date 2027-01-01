//! A grid of cells that are gone over, selected and typed in where they are, as in a spreadsheet.
//! It knows nothing of what the cells are of: they are named by the caller's keys, and the caller
//! says what each holds and does what is edited ([`GridSource`]).

use std::fmt::Display;
use std::ops::Range;

use accesskit::{Action as Does, Node, Role};
use beui_view::primitives::*;
use beui_view::reactive::*;
use beui_view::types::{
    Color, KeyPhase, KeyPress, PointerPress, Pos2, Rect, Sticky, TextAlign, Vec2,
};

use crate::actions::action_scope;
use crate::{Drag, Press, TextInputApi};

mod actions;
mod cells;
mod formula;
mod head;
mod keys;
mod over;
mod selection;
mod text;
mod totals;

pub use actions::DataGridItems;
pub use cells::{GridCellHandle, GridCellState, GridRowHeadHandle};
pub use formula::{
    GridFormula, GridFormulas, GridNamed, GridReference, GridSuggestion, GridSuggestionHandle,
    GridSuggestionsHandle, GridTyping,
};
pub use head::{GridHeadHandle, GridWidthItems};
pub use over::GridFieldHandle;
pub use selection::{GridArea, GridKey, GridPick, GridReach, GridSelection};
pub use text::{cells_to_text, text_to_cells};
pub use totals::{GridTotal, GridTotalHandle, GridTotals};

use cells::{Chosen, Row};
use formula::{Pointed, References};
use head::Head;
use keys::GoOn;
use over::{Filling, Selected, Typing};
use selection::{Editing, MenuAt};
use totals::Totals;

/// What a cell holds.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GridValue {
    /// As it is typed. A cell with none is blank.
    pub text: String,
    /// What it shows where that is not as it is typed.
    pub shown: Option<String>,
    /// The box it shows in place of its text, and whether that is ticked.
    pub ticked: Option<bool>,
    /// What is wrong with what it holds.
    pub wrong: Option<String>,
    /// The colour it names, shown before its text.
    pub swatch: Option<Color>,
    /// What there is to say of it that is nothing wrong, such as that it is not worked out as the
    /// rest of its column is.
    pub note: Option<String>,
    pub look: GridLook,
}

impl GridValue {
    pub fn shown(&self) -> &str {
        self.shown.as_ref().unwrap_or(&self.text)
    }
}

/// How a cell looks.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GridLook {
    pub bold: bool,
    pub italic: bool,
    /// Where its text stands, where not at the cell's start.
    pub align: Option<TextAlign>,
    /// The colour of its text, where not the usual.
    pub color: Option<Color>,
    /// What tints the ground behind it.
    pub highlight: Option<Color>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GridSort {
    Ascending,
    Descending,
}

/// What the head of a column says, and how wide the column is.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GridColumn {
    /// What it is called, as a screen reader says it.
    pub name: String,
    /// What its head shows.
    pub label: String,
    pub width: f32,
    pub sorted: Option<GridSort>,
    /// Whether its cells are worked out from a formula.
    pub worked_out: bool,
}

/// What is done to a grid's cells. Each is one step to undo.
#[derive(Clone, Debug)]
pub enum GridEdit<R, C> {
    Typed {
        row: R,
        column: C,
        text: String,
    },
    /// The formula of the whole column.
    Formula {
        column: C,
        text: String,
    },
    /// A box that a cell shows is pressed.
    Toggled {
        row: R,
        column: C,
    },
    Cleared(GridArea),
    /// A paste into the cells of `area`, which is as far as the selection goes.
    Pasted {
        area: GridArea,
        item: ClipItem,
    },
    /// The cells of `from` go on over the rest of `to`, which is longer one way.
    Filled {
        from: GridArea,
        to: GridArea,
    },
    /// A column is as wide as this.
    Widened {
        column: C,
        width: f32,
    },
}

/// Cells on the clipboard as the caller has them, beside their text: in the format it names, which
/// a paste takes before text.
#[derive(Clone, Copy)]
pub struct GridFormat {
    pub name: &'static str,
    pub copied: Func<GridArea, Option<ClipItem>>,
}

/// What a grid shows and who changes it.
pub struct GridSource<R: 'static, C: 'static> {
    pub column: Func<C, GridColumn>,
    /// Which row it is, counted from 1, whatever the order they are shown in.
    pub number: Func<R, usize>,
    pub value: Func<(R, C), GridValue>,
    /// Whether the cell takes what is typed in it.
    pub takes: Func<(R, C), bool>,
    /// Whether no cell takes any change.
    pub read_only: Memo<bool>,
    /// Whether the columns' widths take none.
    pub widths_read_only: Memo<bool>,
    pub format: Option<GridFormat>,
    pub formulas: Option<GridFormulas<R, C>>,
    pub totals: Option<GridTotals<C>>,
    pub on_edit: Callback<GridEdit<R, C>>,
}

impl<R, C> Clone for GridSource<R, C> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<R, C> Copy for GridSource<R, C> {}

/// How much room a grid's face gives its parts.
#[derive(Clone, Copy)]
pub struct GridMetrics {
    /// A row and a column's head, the line below them among it.
    pub row: Memo<f32>,
    /// The heads of the rows.
    pub row_head: f32,
    /// Between two cells.
    pub line: f32,
    /// The part of a cell its box is pressed in.
    pub mark: f32,
    /// How wide a column's head is to show all it says, and a cell to show all it holds.
    pub head_width: Func<GridColumn, f32>,
    pub cell_width: Func<GridValue, f32>,
    /// What the cells are scrolled across in.
    pub view: NodeRef,
}

/// What a grid's face shows beside its cells.
pub struct DataGridHandle<C: 'static> {
    /// The heads and the cells, as wide as the columns are.
    pub cells: NodeId,
    /// The column whose menu is open, closed by setting none.
    pub column_menu: Signal<Option<C>>,
    /// Has a column as wide as what it holds.
    pub fit: Callback<C>,
    /// The button that opens it.
    pub column_button: Memo<Option<NodeRef>>,
    /// The column whose total's menu is open, closed by setting none.
    pub total_menu: Signal<Option<C>>,
    /// The total it is of.
    pub total_button: Memo<Option<NodeRef>>,
    /// Where the menu of the cells is open in `body`, closed by setting none.
    pub cells_menu: Signal<Option<Vec2>>,
    pub body: NodeRef,
}

/// How a grid looks, a part at a time.
#[derive(Clone, Copy)]
pub struct GridFace {
    /// Around a row's head and cells, and around the heads of the columns.
    pub row: RenderFn<NodeId, NodeId>,
    /// What selects every cell.
    pub corner: BuildFn<NodeId>,
    pub column: RenderFn<GridHeadHandle, NodeId>,
    /// The button in a column's head that opens its menu.
    pub column_button: RenderFn<Memo<GridColumn>, NodeId>,
    pub row_head: RenderFn<GridRowHeadHandle, NodeId>,
    pub cell: RenderFn<GridCellHandle, NodeId>,
    /// The line around the cells selected.
    pub outline: BuildFn<NodeId>,
    /// The corner that fills, in the middle of what of it is pressed.
    pub fill: BuildFn<NodeId>,
    /// An end of the selection that a finger draws, in the middle of what it lands on.
    pub handle: BuildFn<NodeId>,
    /// The field a cell is typed in.
    pub field: RenderFn<GridFieldHandle, NodeId>,
    /// What shows that cells are named in a formula, in the colour of that name.
    pub reference: RenderFn<usize, NodeId>,
    /// What stands below the field a formula is typed in, and a name in it.
    pub suggestions: RenderFn<GridSuggestionsHandle, NodeId>,
    pub suggestion: RenderFn<GridSuggestionHandle, NodeId>,
    pub total: RenderFn<GridTotalHandle, NodeId>,
}

/// A grid on screen: what it shows, and where its cells are.
struct Sheet<R: 'static, C: 'static> {
    selection: GridSelection<R, C>,
    source: GridSource<R, C>,
    metrics: GridMetrics,
    face: GridFace,
    /// What the names of its parts begin with in a test.
    parts: Stored<String>,
    /// The cells, without the heads of the columns.
    body: NodeRef,
    /// Where each column begins, and where the last ends.
    edges: Memo<Vec<f32>>,
    /// The column whose edge is being drawn, and how wide it is meanwhile.
    drawn: Signal<Option<(C, f32)>>,
    /// Whether a finger selected what is selected.
    touched: Signal<bool>,
    /// The column whose menu is open.
    menu: Signal<Option<C>>,
    /// The button that opens it.
    menu_at: Signal<Option<NodeRef>>,
    total_menu: Signal<Option<C>>,
    total_at: Signal<Option<NodeRef>>,
    cells_menu: Signal<MenuAt>,
    /// Where the selection goes as the cell typed in is left.
    then: Signal<Option<GoOn>>,
    /// The column that going across began in, and the cell it has come to.
    across: Signal<Option<(C, GridPick<R, C>)>>,
    /// Whether the last key was a Space that did something: what it types is then not wanted.
    spaced: Signal<bool>,
    /// The cells that a fill under way would be over.
    filling: Signal<Option<GridArea>>,
    chosen: Selector<usize, Chosen>,
    /// The picked cell, where it is drawn.
    active: Signal<Option<NodeId>>,
    /// The field a cell is typed in, while one is.
    field: ComponentRef<TextInputApi>,
    /// What there is to say of the formula typed, or of the picked cell's.
    formula: Memo<Option<GridFormula>>,
    /// The name suggested that a key would take, and whether keys went to it.
    suggested: Signal<(usize, bool)>,
    pointed: Signal<Pointed>,
    /// What of the formula typed a cell pressed takes the place of.
    pointing: Memo<Option<Range<usize>>>,
}

impl<R, C> Clone for Sheet<R, C> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<R, C> Copy for Sheet<R, C> {}

/// What of the grid a point is on.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Spot {
    /// The head of a row.
    Row(usize),
    /// A cell, and how far into it.
    Cell {
        row: usize,
        column: usize,
        into: f32,
    },
}

impl<R: GridKey, C: GridKey> Sheet<R, C> {
    fn new(
        selection: GridSelection<R, C>,
        source: GridSource<R, C>,
        metrics: GridMetrics,
        face: GridFace,
        parts: String,
    ) -> Self {
        let drawn = create_signal(None::<(C, f32)>);
        let edges = create_memo(move || {
            let columns = selection.columns.get();
            let drawn = drawn.get();
            let mut at = metrics.row_head;
            let ends = columns.into_iter().map(|column| {
                let drawn = drawn.filter(|(drawn, _)| *drawn == column);
                at += drawn.map_or_else(|| source.column.call(column).width, |(_, width)| width);
                at
            });
            let ends = ends.collect::<Vec<f32>>();
            std::iter::once(metrics.row_head).chain(ends).collect()
        });

        let formula = selection.watch_formula(source.formulas);
        let sheet = Self {
            selection,
            source,
            metrics,
            face,
            parts: store(parts),
            body: NodeRef::new(),
            edges,
            drawn,
            touched: create_signal(false),
            menu: create_signal(None),
            menu_at: create_signal(None),
            total_menu: create_signal(None),
            total_at: create_signal(None),
            cells_menu: create_signal(None),
            then: create_signal(None),
            across: create_signal(None),
            spaced: create_signal(false),
            filling: create_signal(None),
            chosen: create_set_selector(move || Chosen {
                area: selection.area.get(),
                picked: selection.cursor(),
            }),
            active: create_signal(None),
            field: ComponentRef::new(),
            formula: create_memo(move || Some(formula.get()?.1)),
            suggested: create_signal((0, false)),
            pointed: create_signal(None),
            pointing: create_memo(|| None),
        };
        Self {
            pointing: sheet.watch_pointing(),
            ..sheet
        }
    }

    /// What `part` is called in a test.
    fn part(&self, part: impl Display) -> String {
        self.parts.with(|parts| format!("{parts}.{part}"))
    }

    /// How high a cell is, without the line below it.
    fn cell_height(self) -> Memo<f32> {
        create_memo(move || self.metrics.row.get() - self.metrics.line)
    }

    /// How wide the column at this place is, with the line past it.
    fn width(&self, column: usize) -> f32 {
        self.edges
            .with(|edges| match (edges.get(column), edges.get(column + 1)) {
                (Some(start), Some(end)) => end - start,
                _ => 0.0,
            })
    }

    /// Where the cells are, in the cells' own space.
    fn rect(&self, area: &GridArea) -> Rect {
        let (row, line) = (self.metrics.row.get(), self.metrics.line);
        self.edges.with(|edges| {
            let edge = |column: usize| edges.get(column).or(edges.last()).copied().unwrap_or(0.0);
            Rect::from_min_max(
                Pos2::new(
                    edge(area.columns.start) - line,
                    area.rows.start as f32 * row - line,
                ),
                Pos2::new(edge(area.columns.end), area.rows.end as f32 * row),
            )
        })
    }

    /// What is nearest to this point of the window.
    fn spot(&self, pos: Pos2) -> Option<Spot> {
        let body = self.body.try_get()?;
        let at = (pos - window_rect(body)?.min) / window_scale(body);
        let (rows, _) = self.selection.size();
        let row = (at.y / self.metrics.row.get_untracked()).floor().max(0.0) as usize;
        let row = row.min(rows.checked_sub(1)?);
        if at.x < self.metrics.row_head {
            return Some(Spot::Row(row));
        }
        self.edges.with_untracked(|edges| {
            let last = edges.len().checked_sub(2)?;
            let column = edges.partition_point(|edge| *edge <= at.x);
            let column = column.saturating_sub(1).min(last);
            Some(Spot::Cell {
                row,
                column,
                into: at.x - edges[column],
            })
        })
    }

    /// The cell nearest to this point of the window.
    fn cell_at(&self, pos: Pos2) -> Option<(usize, usize)> {
        Some(match self.spot(pos)? {
            Spot::Row(row) => (row, 0),
            Spot::Cell { row, column, .. } => (row, column),
        })
    }

    /// Brings the cells into view.
    fn show(&self, area: &GridArea) {
        let Some(body) = self.body.try_get() else {
            return;
        };
        let (rect, size) = untrack(|| {
            let high = self.selection.rows.with(Vec::len) as f32 * self.metrics.row.get();
            let wide = self.edges.with(|edges| edges.last().copied());
            (self.rect(area), Vec2::new(wide.unwrap_or(0.0), high))
        });
        if size.x <= 0.0 || size.y <= 0.0 {
            return;
        }
        let part = |pos: Pos2| Pos2::new(pos.x / size.x, pos.y / size.y);
        body.reveal_part(Rect::from_min_max(part(rect.min), part(rect.max)));
    }

    /// Goes to the cell, or has the selection reach it with `extend`.
    fn go(&self, row: usize, column: usize, extend: bool) {
        match extend && self.selection.picked.with_untracked(Option::is_some) {
            true => self.selection.reach_to(row, column),
            false => self.selection.select_at(row, column),
        }
    }

    /// Goes on from the picked cell to another.
    fn go_on(&self, on: GoOn) {
        let selection = self.selection;
        let Some(from) = selection.picked.get_untracked() else {
            return;
        };
        let began = self.across.get_untracked();
        let began = began.filter(|(_, at)| *at == from).map(|(began, _)| began);
        self.across.set(None);
        match on {
            GoOn::By(0, 0) => {}
            GoOn::By(rows, columns) => selection.step(rows, columns),
            GoOn::Across { back } => {
                selection.step(0, if back { -1 } else { 1 });
                let to = selection.picked.get_untracked();
                self.across.set(began.or(from.column).zip(to));
            }
            GoOn::Down => {
                selection.step(1, 0);
                let to = selection.picked.get_untracked();
                if let Some((to, column)) = to.zip(began) {
                    selection.select(to.row, Some(column));
                }
            }
        }
    }

    fn value(&self, row: R, column: C) -> GridValue {
        untrack(|| self.source.value.call((row, column)))
    }

    fn takes(&self, row: R, column: C) -> bool {
        untrack(|| !self.source.read_only.get() && self.source.takes.call((row, column)))
    }

    /// Types in the picked cell where it is, over what it holds if something was `typed`.
    fn edit(&self, typed: Option<String>) {
        self.selection.type_in_cell(self.source, typed);
    }

    fn picked(&self) -> Option<(R, C)> {
        let picked = self.selection.picked.get_untracked()?;
        Some((picked.row, picked.column?))
    }

    /// Ticks the box of the picked cell, if it shows one.
    fn toggle(&self) -> bool {
        let Some((row, column)) = self.picked() else {
            return false;
        };
        let marked = self.value(row, column).ticked.is_some();
        if marked && self.takes(row, column) {
            self.source.on_edit.call(GridEdit::Toggled { row, column });
        }
        marked
    }

    /// Presses what is there, and returns the cell it then is that is named in a formula.
    fn press(&self, press: PointerPress, spot: Spot) -> Option<(usize, usize)> {
        if let Spot::Cell { row, column, .. } = spot
            && self.point(GridNamed::Cells(GridArea::cell(row, column)))
        {
            return Some((row, column));
        }
        let extend = press.modifiers.shift;
        self.touched.set(press.touch);
        match spot {
            Spot::Row(row) => self.selection.select_row(row, extend),
            Spot::Cell { row, column, .. } => self.go(row, column, extend),
        }
        None
    }

    fn click(&self, press: PointerPress) {
        let Some(spot) = self.spot(press.pos) else {
            return;
        };
        let alone = self.selection.area.get_untracked();
        if press.touch && self.press(press, spot).is_some() || self.is_typed_in() {
            return;
        }
        let Spot::Cell { row, column, into } = spot else {
            return;
        };
        // A finger types in the cell it taps again.
        let again = press.touch && alone == Some(GridArea::cell(row, column));
        if press.modifiers.shift {
            return;
        }
        let marked = into < self.metrics.mark && self.toggle();
        if (press.clicks == 2 || again) && !marked {
            self.edit(None);
        }
    }

    fn is_typed_in(&self) -> bool {
        self.selection.editing.with_untracked(Option::is_some)
    }

    /// What a fill from `area` drawn to this point is over: as far as it, down or across, whichever
    /// is further.
    fn filled_to(&self, area: &GridArea, pos: Pos2) -> Option<GridArea> {
        let (row, column) = self.cell_at(pos)?;
        let to = area.with(row, column);
        let drawn = untrack(|| self.rect(&to).size() - self.rect(area).size());
        Some(match drawn.y >= drawn.x {
            true => GridArea {
                rows: to.rows,
                columns: area.columns.clone(),
            },
            false => GridArea {
                rows: area.rows.clone(),
                columns: to.columns,
            },
        })
    }
}

/// The cells of `selection` as `source` has them, one Tab stop whose keys are a spreadsheet's
/// (projects/be3/guides/beui_keyboard.md). `face` is how its parts look; its children place the
/// cells and open the menus that are asked for. The columns' heads stay in view as the scroll
/// around the grid goes down.
#[component]
pub fn DataGrid<R, C>(
    selection: GridSelection<R, C>,
    source: GridSource<R, C>,
    label: Prop<String>,
    metrics: GridMetrics,
    face: GridFace,
    parts_test_id: String,
    children: Render<DataGridHandle<C>, NodeId>,
) -> NodeId
where
    R: GridKey,
    C: GridKey + Display,
{
    let sheet = Sheet::new(selection, source, metrics, face, parts_test_id);
    create_effect(move || {
        // The end of the selection that moves, unless it is every row or column.
        let reach = selection.reach.get();
        let whole = reach.is_some_and(|reach| reach.row.is_none() || reach.column.is_none());
        if selection.picked.with(Option::is_none) || whole {
            return;
        }
        // Rows that come and go do not bring it back into view, only its own row that comes late.
        let corner = untrack(|| selection.corner()).or_else(|| selection.corner());
        if let Some((row, column)) = corner {
            sheet.show(&GridArea::cell(row, column));
        }
    });
    let cells = view! {
        <Cells sheet label />
    };
    children.call(DataGridHandle {
        cells,
        column_menu: sheet.menu,
        fit: Callback::new(move |column: C| sheet.fit(column)),
        column_button: create_memo(move || sheet.menu_at.get()),
        total_menu: sheet.total_menu,
        total_button: create_memo(move || sheet.total_at.get()),
        cells_menu: sheet.cells_menu,
        body: sheet.body,
    })
}

/// The heads and the cells, which have the keyboard together.
#[component]
fn Cells<R, C>(sheet: Sheet<R, C>, label: Prop<String>) -> NodeId
where
    R: GridKey,
    C: GridKey + Display,
{
    let (selection, source) = (sheet.selection, sheet.source);
    let keyboard = selection.keyboard;
    component_accessibility(create_memo(move || {
        let mut node = Node::new(Role::Grid);
        node.set_label(label.get());
        node.set_row_count(selection.rows.with(Vec::len) + 1);
        node.set_column_count(selection.columns.with(Vec::len));
        if source.read_only.get() {
            node.set_read_only();
        }
        node.add_action(Does::Focus);
        if let Some(active) = sheet.active.get() {
            node.set_active_descendant(accessibility_reference(active));
        }
        node
    }));
    action_scope(&keyboard);
    actions::register(selection, source);
    let taken = source.format.map(|format| format.name.to_owned());
    on_paste(
        keyboard,
        taken
            .into_iter()
            .chain([formats::TEXT.to_owned()])
            .collect::<Vec<String>>(),
        move |item: ClipItem| {
            if let Some(area) = selection.area.get_untracked() {
                source.on_edit.call(GridEdit::Pasted { area, item });
            }
        },
    );
    on_key(
        KeyAt::Node(keyboard),
        KeyPhase::Capture,
        KeyReveal::Nothing,
        move |event| {
            event
                .press()
                .is_some_and(|press| keys::while_typing(&sheet, press))
        },
    );
    let typed = move |text: String| {
        let spaced = text == " " && sheet.spaced.get_untracked();
        if !spaced && !text.chars().any(char::is_control) {
            sheet.edit(Some(text));
        }
    };
    let totals = create_memo(move || source.totals.is_some_and(|totals| totals.shown.get()));
    view! {
        <Interactive
            @node_ref=&keyboard
            focusable=true
            press_focus={move || sheet.pointing.with(Option::is_none)}
            on_key={move |press: KeyPress| keys::over_cells(&sheet, press)}
            on_text={typed}
        >
            <List spacing=0.0>
                <ListItem sticky=Sticky::Start>
                    <Head sheet />
                </ListItem>
                <Body sheet />
                <Show value={totals}>
                    <ListItem sticky=Sticky::End>
                        <Totals sheet />
                    </ListItem>
                </Show>
            </List>
        </Interactive>
    }
}

#[component]
fn Body<R, C>(sheet: Sheet<R, C>) -> NodeId
where
    R: GridKey,
    C: GridKey + Display,
{
    let selection = sheet.selection;
    let row = sheet.metrics.row;
    let from_head = create_signal(false);
    // Where the cells named in a formula are drawn from.
    let named_from = create_signal(None::<(usize, usize)>);
    let press = Press::new()
        .on_press(move |press: PointerPress| {
            if press.touch {
                return;
            }
            if let Some(spot) = sheet.spot(press.pos) {
                from_head.set(matches!(spot, Spot::Row(_)));
                named_from.set(sheet.press(press, spot));
            }
        })
        .on_click_at(move |press: PointerPress| sheet.click(press))
        .on_secondary_press(move |press: PointerPress| {
            if press.touch {
                return true;
            }
            let Some((row, column)) = sheet.cell_at(press.pos) else {
                return true;
            };
            let area = selection.area.get_untracked();
            if !area.is_some_and(|area| area.holds(row, column)) {
                selection.select_at(row, column);
            }
            sheet.touched.set(false);
            selection.focus();
            sheet.cells_menu.set(Some(press.local.to_vec2()));
            true
        });
    let drag = Drag::new()
        .on_drag(move |press: PointerPress| {
            if press.touch {
                return;
            }
            if let Some((row, column)) = named_from.get_untracked() {
                if let Some(to) = sheet.cell_at(press.pos) {
                    let area = GridArea::cell(row, column).with(to.0, to.1);
                    sheet.point(GridNamed::Cells(area));
                }
                return;
            }
            match sheet.cell_at(press.pos) {
                Some((row, _)) if from_head.get_untracked() => selection.select_row(row, true),
                Some((row, column)) => selection.reach_to(row, column),
                None => {}
            }
        })
        .repeat(true)
        .press(press);
    let named = create_memo(move || sheet.formula.with(Option::is_some));
    let typed_in = create_memo(move || {
        let editing = selection.editing.get();
        editing.filter(|editing| editing.row.is_some())
    });
    view! {
        <Interactive presses={drag.presses()} on_pointer={drag.on_pointer()}>
            <Layers @node_ref={&sheet.body}>
                <VirtualList
                    value={selection.rows}
                    item_size={move || row.get()}
                    overscan={move || row.get() * 2.0}
                >|key: ReadSignal<R>, position: ReadSignal<usize>|
                    <Row sheet key position />
                </VirtualList>
                <Show value={named}>
                    <References sheet />
                </Show>
                <Show value={selection.area}>|area: ReadSignal<GridArea>|
                    <Selected sheet area />
                </Show>
                <Show value={sheet.filling}>|area: ReadSignal<GridArea>|
                    <Filling sheet area />
                </Show>
                <Show value={typed_in}>|editing: ReadSignal<Editing<R, C>>|
                    <Typing sheet editing={editing.get_untracked()} />
                </Show>
            </Layers>
        </Interactive>
    }
}
