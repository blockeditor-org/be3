//! The grid of a table's cells, gone over and edited in place.

use std::ops::Range;
use std::rc::Rc;

use be_sdk_beui::beui::accesskit::{Action, Node, Role};
use be_sdk_beui::beui::canvas::Interactive;
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::beui::{
    CursorIcon, KeyPhase, KeyPress, NodeId, PointerPress, Pos2, Rect, TextAlign, Vec2,
};
use be_type_database::database::DatabaseRow;
use beui::clipboard::{ClipFormat as _, ClipItem, formats};
use beui::{Align2, Area as Within, Direction, FingerClaim};
use uuid::Uuid;

use crate::area::{Area, Editing};
use crate::clip::CopiedCells;
use crate::sort::{ROW_HEADER_WIDTH, ROW_HEIGHT};
use crate::table::{Line, TableView};

mod actions;
mod cell;
mod head;
mod keys;

pub use actions::CellsMenu;
use actions::Deeds;
use cell::{Cell, has_mark};
use head::{ColumnDeeds, Head};

const CELL_PADDING: Space = Space::Sm;
/// Between two cells.
const LINE: f32 = Stroke::Hairline.px();
/// The part of a cell its tick box is pressed in.
const MARK_WIDTH: f32 = 28.0;
/// The corner that fills, and what of it is pressed.
const FILL_MARK: f32 = 8.0;
const FILL_REACH: f32 = 14.0;
/// The ends of a selection that a finger draws, and what of them it lands on.
const HANDLE: f32 = 16.0;
const HANDLE_REACH: f32 = 40.0;

/// A grid on screen: what it shows, and where its cells are.
#[derive(Clone, Copy)]
struct Sheet {
    data: TableView,
    /// The cells, without the heads of the columns.
    body: NodeRef,
    /// How high a row is.
    row: Memo<f32>,
    /// Where each column begins, and where the last ends.
    edges: Memo<Vec<f32>>,
    /// Whether a finger selected what is selected.
    touched: Signal<bool>,
    /// The column whose menu is open.
    menu: Signal<Option<Uuid>>,
    /// The button that opens it.
    menu_at: Signal<MenuAnchor>,
    /// Where the menu of the cells is open.
    cells_menu: Signal<Option<Vec2>>,
    /// Where the selection goes as the cell typed in is left.
    then: Signal<Option<(isize, isize)>>,
    /// The cells that a fill under way would be over.
    filling: Signal<Option<Area>>,
    /// The selected cell, where it is drawn.
    active: Signal<Option<NodeId>>,
}

/// What of the grid a point is on.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Spot {
    /// The number of a line.
    Line(usize),
    /// A cell, and how far into it.
    Cell {
        line: usize,
        column: usize,
        into: f32,
    },
}

impl Sheet {
    fn new(data: TableView) -> Self {
        let row = use_tap_room(ROW_HEIGHT);
        Self {
            data,
            body: NodeRef::new(),
            row: create_memo(move || row.get().px()),
            edges: create_memo(move || {
                data.columns.with(|columns| {
                    let mut at = ROW_HEADER_WIDTH;
                    let ends = columns.iter().map(|field| {
                        at += data.width(field);
                        at
                    });
                    let ends = ends.collect::<Vec<f32>>();
                    std::iter::once(ROW_HEADER_WIDTH).chain(ends).collect()
                })
            }),
            touched: create_signal(false),
            menu: create_signal(None),
            menu_at: create_signal(MenuAnchor::Window),
            cells_menu: create_signal(None),
            then: create_signal(None),
            filling: create_signal(None),
            active: create_signal(None),
        }
    }

    /// How high a cell is, without the line below it.
    fn cell_height(self) -> Memo<Size> {
        create_memo(move || Size::Custom(self.row.get() - LINE))
    }

    /// Where the cells are, in the cells' own space.
    fn rect(&self, area: &Area) -> Rect {
        let row = self.row.get();
        self.edges.with(|edges| {
            let edge = |column: usize| edges.get(column).or(edges.last()).copied().unwrap_or(0.0);
            Rect::from_min_max(
                Pos2::new(
                    edge(area.columns.start) - LINE,
                    area.lines.start as f32 * row - LINE,
                ),
                Pos2::new(edge(area.columns.end), area.lines.end as f32 * row),
            )
        })
    }

    /// What is nearest to this point of the window.
    fn spot(&self, pos: Pos2) -> Option<Spot> {
        let body = self.body.try_get()?;
        let at = (pos - window_rect(body)?.min) / window_scale(body);
        let lines = self.data.lines.with_untracked(Vec::len);
        let line = (at.y / self.row.get_untracked()).floor().max(0.0) as usize;
        let line = line.min(lines.checked_sub(1)?);
        if at.x < ROW_HEADER_WIDTH {
            return Some(Spot::Line(line));
        }
        self.edges.with_untracked(|edges| {
            let last = edges.len().checked_sub(2)?;
            let column = edges.partition_point(|edge| *edge <= at.x);
            let column = column.saturating_sub(1).min(last);
            Some(Spot::Cell {
                line,
                column,
                into: at.x - edges[column],
            })
        })
    }

    /// The cell nearest to this point of the window.
    fn cell_at(&self, pos: Pos2) -> Option<(usize, usize)> {
        Some(match self.spot(pos)? {
            Spot::Line(line) => (line, 0),
            Spot::Cell { line, column, .. } => (line, column),
        })
    }

    /// Brings the cells into view.
    fn show(&self, area: &Area) {
        let Some(body) = self.body.try_get() else {
            return;
        };
        let (rect, size) = untrack(|| {
            let lines = self.data.lines.with(Vec::len) as f32 * self.row.get();
            let wide = self.edges.with(|edges| edges.last().copied());
            (self.rect(area), Vec2::new(wide.unwrap_or(0.0), lines))
        });
        if size.x <= 0.0 || size.y <= 0.0 {
            return;
        }
        let part = |pos: Pos2| Pos2::new(pos.x / size.x, pos.y / size.y);
        body.reveal_part(Rect::from_min_max(part(rect.min), part(rect.max)));
    }

    /// Goes to the cell, or has the selection reach it with `extend`.
    fn go(&self, line: usize, column: usize, extend: bool) {
        match extend && self.data.selected.with_untracked(Option::is_some) {
            true => self.data.reach_to(line, column),
            false => self.data.select_at(line, column),
        }
    }

    /// Types in the selected cell where it is, over what it holds if something was `typed`.
    fn edit(&self, typed: Option<String>) {
        let Some((line, field)) = self.selected() else {
            return;
        };
        if self.data.takes(line, field) {
            self.data.editing.set(Some(Editing { line, field, typed }));
        }
    }

    fn selected(&self) -> Option<(Line, Uuid)> {
        let selected = self.data.selected.get_untracked()?;
        Some((selected.line, selected.field?))
    }

    /// Ticks the box of the selected cell, if that is what it holds.
    fn toggle(&self) -> bool {
        let Some((line, field)) = self.selected() else {
            return false;
        };
        let marked = untrack(|| has_mark(&self.data, line, field));
        if marked && self.data.takes(line, field) {
            self.data.toggle(line, field);
        }
        marked
    }

    fn press(&self, press: PointerPress, spot: Spot) {
        let extend = press.modifiers.shift;
        self.touched.set(press.touch);
        match spot {
            Spot::Line(line) => self.data.select_line(line, extend),
            Spot::Cell { line, column, .. } => self.go(line, column, extend),
        }
    }

    fn click(&self, press: PointerPress) {
        let Some(spot) = self.spot(press.pos) else {
            return;
        };
        if press.touch {
            self.press(press, spot);
        }
        let Spot::Cell { into, .. } = spot else {
            return;
        };
        if press.modifiers.shift {
            return;
        }
        let marked = into < MARK_WIDTH && self.toggle();
        if press.clicks == 2 && !marked {
            self.edit(None);
        }
    }

    /// What a fill from `area` drawn to this point is over: as far as it, down or across, whichever
    /// is further.
    fn filled_to(&self, area: &Area, pos: Pos2) -> Option<Area> {
        let (line, column) = self.cell_at(pos)?;
        let to = area.with(line, column);
        let drawn = untrack(|| self.rect(&to).size() - self.rect(area).size());
        Some(match drawn.y >= drawn.x {
            true => Area {
                lines: to.lines,
                columns: area.columns.clone(),
            },
            false => Area {
                lines: area.lines.clone(),
                columns: to.columns,
            },
        })
    }
}

/// The table as a grid of cells, whose head stays in view as the scroll around it goes down.
#[component]
pub fn Grid(data: TableView) -> NodeId {
    let sheet = Sheet::new(data);
    let (menu, cells_menu) = (sheet.menu, sheet.cells_menu);
    let open = create_memo(move || menu.get().is_some());
    let cells_open = create_memo(move || cells_menu.get().is_some());
    let at = create_memo(move |was: Option<&MenuAnchor>| match cells_menu.get() {
        Some(at) => MenuAnchor::Point(sheet.body, at),
        // Kept while it closes.
        None => was.copied().unwrap_or_default(),
    });
    create_effect(move || {
        // The end of the selection that moves, unless it is every line or column.
        let whole = data
            .reach
            .get()
            .is_some_and(|reach| reach.line.is_none() || reach.field.is_none());
        if let Some((line, column)) = data.corner().filter(|_| !whole) {
            sheet.show(&Area::cell(line, column));
        }
    });
    view! {
        <List spacing=Space::None>
            <Scroll direction=Direction::Horizontal>
                <Cells sheet={sheet} />
            </Scroll>
            <MenuPopup
                items={view! {
                    <ColumnDeeds sheet={sheet} />
                }}
                anchor={sheet.menu_at}
                open={Binding::new(open, move |open: bool| {
                    if !open {
                        menu.set(None);
                    }
                })}
            />
            <MenuPopup
                items={view! {
                    <Deeds data={data} />
                }}
                anchor={at}
                open={Binding::new(cells_open, move |open: bool| {
                    if !open {
                        cells_menu.set(None);
                    }
                })}
            />
        </List>
    }
}

/// The heads and the cells, which have the keyboard together.
#[component]
fn Cells(sheet: Sheet) -> NodeId {
    let data = sheet.data;
    let keyboard = data.keyboard;
    component_accessibility(create_memo(move || {
        let mut node = Node::new(Role::Grid);
        node.set_label("Table");
        node.set_row_count(data.lines.with(Vec::len) + 1);
        node.set_column_count(data.columns.with(Vec::len));
        if data.table_read_only.get() {
            node.set_read_only();
        }
        node.add_action(Action::Focus);
        if let Some(active) = sheet.active.get() {
            node.set_active_descendant(accessibility_reference(active));
        }
        node
    }));
    action_scope(&keyboard);
    actions::register(data);
    on_paste(
        keyboard,
        vec![CopiedCells::FORMAT.to_owned(), formats::TEXT.to_owned()],
        move |pasted: ClipItem| {
            if let Some(cells) = CopiedCells::of(&pasted) {
                data.paste(&cells);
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
        if !text.chars().any(char::is_control) {
            sheet.edit(Some(text));
        }
    };
    view! {
        <Interactive
            @node_ref=&keyboard
            focusable=true
            on_key={move |press: KeyPress| keys::over_cells(&sheet, press)}
            on_text={typed}
        >
            <List spacing=Space::None>
                <ListItem sticky=true>
                    <Head sheet={sheet} />
                </ListItem>
                <Body sheet={sheet} />
            </List>
        </Interactive>
    }
}

#[component]
fn Body(sheet: Sheet) -> NodeId {
    let data = sheet.data;
    let row = sheet.row;
    let from_head = create_signal(false);
    let press = Press::new()
        .on_press(move |press: PointerPress| {
            if press.touch {
                return;
            }
            if let Some(spot) = sheet.spot(press.pos) {
                from_head.set(matches!(spot, Spot::Line(_)));
                sheet.press(press, spot);
            }
        })
        .on_click_at(move |press: PointerPress| sheet.click(press))
        .on_secondary_press(move |press: PointerPress| {
            if press.touch {
                return true;
            }
            let Some((line, column)) = sheet.cell_at(press.pos) else {
                return true;
            };
            let area = data.area.get_untracked();
            if !area.is_some_and(|area| area.holds(line, column)) {
                data.select_at(line, column);
            }
            sheet.touched.set(false);
            data.keyboard.get().focus();
            sheet.cells_menu.set(Some(press.local.to_vec2()));
            true
        });
    let drag = Drag::new()
        .on_drag(move |press: PointerPress| {
            if press.touch {
                return;
            }
            match sheet.spot(press.pos) {
                Some(Spot::Line(line)) if from_head.get_untracked() => {
                    data.select_line(line, true);
                }
                Some(Spot::Cell { line, .. }) if from_head.get_untracked() => {
                    data.select_line(line, true);
                }
                Some(Spot::Cell { line, column, .. }) => data.reach_to(line, column),
                Some(Spot::Line(line)) => data.reach_to(line, 0),
                None => {}
            }
        })
        .repeat(true)
        .press(press);
    view! {
        <Interactive presses={drag.presses()} on_pointer={drag.on_pointer()}>
            <Layers @node_ref={&sheet.body}>
                <VirtualList
                    value={data.lines}
                    item_size={move || row.get()}
                    overscan={move || row.get() * 2.0}
                >|line: ReadSignal<Line>, position: ReadSignal<usize>|
                    <Row sheet={sheet} line={line} position={position} />
                </VirtualList>
                <Show value={data.area}>|area: ReadSignal<Area>|
                    <Selected sheet={sheet} area={area} />
                </Show>
                <Show value={sheet.filling}>|area: ReadSignal<Area>|
                    <Outlined sheet={sheet} area={create_memo(move || area.get())} />
                </Show>
                <Show value={data.editing}>|editing: ReadSignal<Editing>|
                    <Typing sheet={sheet} editing={editing.get_untracked()} />
                </Show>
            </Layers>
        </Interactive>
    }
}

/// What is drawn over the cells selected: a line around the selected one and around them all, and
/// what draws them on.
#[component]
fn Selected(sheet: Sheet, area: ReadSignal<Area>) -> NodeId {
    let data = sheet.data;
    let whole = create_memo(move || area.get());
    let several = create_memo(move || !area.with(Area::is_cell));
    let cursor = create_memo(move || {
        let (line, column) = data.cursor().unwrap_or_default();
        Area::cell(line, column)
    });
    let still = create_memo(move || data.editing.with(Option::is_none));
    let drawn = create_memo(move || still.get() && sheet.touched.get());
    let fills =
        create_memo(move || still.get() && !sheet.touched.get() && !data.table_read_only.get());
    view! {
        <Layers>
            <Show value={still}>
                <Outlined sheet={sheet} area={whole} />
            </Show>
            <Show value={several}>
                <Outlined sheet={sheet} area={cursor} />
            </Show>
            <Show value={fills}>
                <FillMark sheet={sheet} area={whole} />
            </Show>
            <Show value={drawn}>
                <Handle sheet={sheet} area={whole} last=false />
            </Show>
            <Show value={drawn}>
                <Handle sheet={sheet} area={whole} last=true />
            </Show>
        </Layers>
    }
}

#[component]
fn Outlined(sheet: Sheet, area: Memo<Area>) -> NodeId {
    let rect = create_memo(move || area.with(|area| sheet.rect(area)));
    view! {
        <Placed rect={rect}>
            <Frame border={Border::new(ColorRole::Accent).width(Stroke::Focus)} />
        </Placed>
    }
}

/// `children` at `rect` of the cells.
#[component]
fn Placed(rect: Memo<Rect>, children: NodeId) -> NodeId {
    view! {
        <Frame align=Align2::START>
            <Frame
                translate={move || rect.get().min.to_vec2()}
                width={create_memo(move || Size::Custom(rect.get().width()))}
                height={create_memo(move || Size::Custom(rect.get().height()))}
            >
                {children}
            </Frame>
        </Frame>
    }
}

/// A square of this size about the first corner of the cells, or about the last.
fn corner(sheet: Sheet, area: Memo<Area>, last: bool, size: f32) -> Memo<Rect> {
    create_memo(move || {
        let rect = area.with(|area| sheet.rect(area));
        let at = match last {
            true => rect.max,
            false => rect.min,
        };
        Rect::from_center_size(at, Vec2::splat(size))
    })
}

/// The corner of the selection that fills the cells it is drawn over.
#[component]
fn FillMark(sheet: Sheet, area: Memo<Area>) -> NodeId {
    let filling = sheet.filling;
    let drag = Drag::new()
        .on_drag(move |press: PointerPress| {
            let to = sheet.filled_to(&area.get_untracked(), press.pos);
            if let Some(to) = &to {
                let (line, column) = (to.lines.end - 1, to.columns.end - 1);
                let first = area.with_untracked(|area| *area == *to);
                match first {
                    true => {}
                    false => sheet.show(&Area::cell(line, column)),
                }
            }
            filling.set(to);
        })
        .on_drag_end(move |end: DragEnd| {
            let from = area.get_untracked();
            let to = filling.get_untracked();
            filling.set(None);
            if let Some(to) = to.filter(|to| !end.cancelled && *to != from) {
                sheet.data.fill(&from, &to);
            }
        })
        .repeat(true);
    view! {
        <Placed rect={corner(sheet, area, true, FILL_REACH)}>
            <Interactive
                @test_id={"database-view.fill"}
                presses={drag.presses()}
                on_pointer={drag.on_pointer()}
                capture_presses=Within::Whole
                cursor={Some(CursorIcon::Crosshair)}
            >
                <Frame align=Align2::CENTER>
                    <Frame
                        width={Size::Custom(FILL_MARK)}
                        height={Size::Custom(FILL_MARK)}
                        fill=ColorRole::Accent
                        border={Border::new(ColorRole::Background)}
                    />
                </Frame>
            </Interactive>
        </Placed>
    }
}

/// An end of the selection, which a finger draws over more cells or fewer.
#[component]
fn Handle(sheet: Sheet, area: Memo<Area>, last: bool) -> NodeId {
    let data = sheet.data;
    let other = create_signal((0, 0));
    let press = Press::new().on_press(move |_: PointerPress| {
        let area = area.get_untracked();
        other.set(match last {
            true => (area.lines.start, area.columns.start),
            false => (area.lines.end - 1, area.columns.end - 1),
        });
    });
    let drag = Drag::new()
        .on_drag(move |press: PointerPress| {
            if let Some((line, column)) = sheet.cell_at(press.pos) {
                let (held, across) = other.get_untracked();
                data.select_at(held, across);
                data.reach_to(line, column);
            }
        })
        .repeat(true)
        .press(press);
    let id = match last {
        true => "database-view.selection.end",
        false => "database-view.selection.start",
    };
    view! {
        <Placed rect={corner(sheet, area, last, HANDLE_REACH)}>
            <Interactive
                @test_id={id}
                presses={drag.presses()}
                on_pointer={drag.on_pointer()}
                capture_presses=Within::Whole
                takes={FingerClaim::all()}
            >
                <Frame align=Align2::CENTER>
                    <Frame
                        width={Size::Custom(HANDLE)}
                        height={Size::Custom(HANDLE)}
                        radius=Radius::Full
                        fill=ColorRole::Accent
                        border={Border::new(ColorRole::Background)}
                    />
                </Frame>
            </Interactive>
        </Placed>
    }
}

/// The field a cell is typed in, in its place.
#[component]
fn Typing(sheet: Sheet, editing: Editing) -> NodeId {
    let data = sheet.data;
    let Editing { line, field, typed } = editing;
    let held = data.text_at(line, field);
    let select = typed.is_none();
    let begins = typed.unwrap_or_else(|| held.clone());
    let label = untrack(|| data.with_field(field, |field| field.name.clone())).unwrap_or_default();
    let rect = create_memo(move |was: Option<&Rect>| {
        let at = data
            .lines
            .with(|lines| lines.iter().position(|shown| *shown == line));
        let cell = at.zip(data.column_at(field));
        match cell {
            Some((line, column)) => sheet.rect(&Area::cell(line, column)),
            None => was.copied().unwrap_or(Rect::ZERO),
        }
    });
    let height = create_memo(move || Size::Custom(rect.get().height()));
    let ended = move |end: NameEnd| {
        data.editing.set(None);
        let (text, then) = match end {
            NameEnd::Enter(text) => (Some(text), Some((1, 0))),
            NameEnd::Left(text) => (Some(text), sheet.then.get_untracked()),
            NameEnd::Escaped => (None, Some((0, 0))),
        };
        sheet.then.set(None);
        if let Some(text) = text.filter(|text: &String| !select || *text != held) {
            data.type_cell(line, field, &text);
        }
        if let Some((rows, columns)) = then {
            data.keyboard.get().focus();
            if (rows, columns) != (0, 0) {
                data.step_selection(rows, columns);
            }
        }
    };
    view! {
        <Placed rect={rect}>
            <Interactive capture_presses=Within::Whole>
                <NameField
                    @test_id={"database-view.typing"}
                    name={begins}
                    label={label}
                    select={select}
                    height={height}
                    padding={Space::Custom(CELL_PADDING.px() + LINE)}
                    on_end={ended}
                />
            </Interactive>
        </Placed>
    }
}

#[component]
fn Row(sheet: Sheet, line: ReadSignal<Line>, position: ReadSignal<usize>) -> NodeId {
    let data = sheet.data;
    let entry = create_memo(move || match line.get() {
        Line::Row(row) => data.row(row),
        Line::New(_) => None,
    });
    let number = create_memo(move || (position.get() + 1).to_string());
    let fields = data.columns;
    let keys = create_memo(move || {
        fields.with(|fields| fields.iter().map(|field| field.id).collect::<Vec<Uuid>>())
    });
    let chosen = create_memo(move || {
        let position = position.get();
        data.area.with(|area| {
            let area = area.as_ref()?;
            area.lines.contains(&position).then(|| Chosen {
                columns: area.columns.clone(),
                alone: area.is_cell(),
            })
        })
    });
    let active = create_memo(move || {
        let selected = data.selected.get()?;
        selected.field.filter(|_| selected.line == line.get())
    });
    let header_fill = create_memo(move || match chosen.with(Option::is_some) {
        true => ColorRole::Picked,
        false => ColorRole::Surface,
    });
    let height = sheet.cell_height();
    let shared = Shared {
        entry,
        position,
        height,
        chosen,
        active,
    };
    component_accessibility(create_memo(move || {
        let mut node = Node::new(Role::Row);
        node.set_row_index(position.get() + 1);
        node
    }));
    view! {
        <Frame
            fill=ColorRole::Border
            padding={Padding::ZERO.bottom(Space::Custom(LINE)).right(Space::Custom(LINE))}
        >
            <List direction=Direction::Horizontal spacing=Space::Custom(LINE)>
                <RowHead number={number} fill={header_fill} height={height} />
                <ForEach value={keys}>|id: Uuid|
                    <Cell sheet={sheet} row={shared} id />
                </ForEach>
            </List>
        </Frame>
    }
}

#[component]
fn RowHead(number: Memo<String>, fill: Memo<ColorRole>, height: Memo<Size>) -> NodeId {
    component_accessibility(create_memo(move || {
        let mut node = Node::new(Role::RowHeader);
        node.set_label(number.get());
        node
    }));
    view! {
        <Frame width={Size::Custom(ROW_HEADER_WIDTH - LINE)} height={height} fill={fill}>
            <Text style=TextStyle::CAPTION align=TextAlign::Center>{number}</Text>
        </Frame>
    }
}

/// What the cells of a row have from it. What is selected is worked out a row at a time, so that
/// going from one cell to another asks only the cells of their rows.
#[derive(Clone, Copy)]
struct Shared {
    /// The row the line shows, if it is one.
    entry: Memo<Option<Rc<DatabaseRow>>>,
    position: ReadSignal<usize>,
    height: Memo<Size>,
    /// What is selected of the row.
    chosen: Memo<Option<Chosen>>,
    /// The field of the selected cell, if the row has it.
    active: Memo<Option<Uuid>>,
}

#[derive(Clone, Debug, PartialEq)]
struct Chosen {
    columns: Range<usize>,
    /// Whether it is the selected cell alone.
    alone: bool,
}
