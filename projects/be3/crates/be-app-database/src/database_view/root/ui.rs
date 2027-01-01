use std::collections::BTreeMap;

use be_sdk_beui::beui::dock::styled::{DockBarGrip, DockBarInset, DockBarSurface};
use be_sdk_beui::beui::dock::{DockAlign, DockBarPlacement, DockEdge};
use be_sdk_beui::beui::dock::{DockBar, DockPane, DockSplit, DockTab, Docking, SplitSize};
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::beui::{BackGesture, NodeId, Vec2};
use be_sdk_beui::{Editor, EditorExt, LiveExt, Loaded, narrow_chrome, no_picture_while};
use be_sdk_database::DatabaseBlockPickRequest;
use be_sdk_database::DatabaseValueEditor;
use be_sdk_database_view::grid::CellsMenu;
use be_sdk_database_view::styles::CellStyles;
use be_sdk_database_view::table::Line;
use be_sdk_ui_database::DatabaseValueChange;
use be_type_database::database::short_id;
use be_type_database::database_schema::DatabaseField;
use be_type_database::database_view::DatabaseViewKind;
use uuid::Uuid;

use crate::database_schema::root::{Schema, SchemaView};
use crate::database_view::root::calendar::CalendarView;
use crate::database_view::root::data::{Data, FIELDS, ROW, ViewData};
use crate::database_view::root::header::{Heading, HeadingAbove, heading};
use crate::database_view::root::kanban::Kanban;
use crate::database_view::root::list::{ListView, OpenRow};
use crate::database_view::root::scatter::Scatter;
use crate::database_view::root::spreadsheet::Spreadsheet;
use be_sdk_database_view::sort::column_name;
use beui::styled::on_back;
use beui::{Align, Direction};

const CELL_LABEL_WIDTH: f32 = 56.0;
const CELL_EDITOR_HEIGHT: Size = Size::Xl;
const CELL_EDITOR_WIDTH: Size = Size::Custom(360.0);
/// Where little room is, so that the first of what sets its look is beside it and the rest is seen
/// to go on.
const CELL_EDITOR_NARROW: Size = Size::Custom(144.0);
const STAGE: &str = "stage";
const CELL_BAR: &str = "cell-editor";
const ROW_WIDTH: f32 = 460.0;

/// What the editor's block is.
#[derive(Clone, Copy, PartialEq)]
pub enum Shown {
    Table,
    View,
}

impl Shown {
    fn data(self, editor: Editor) -> Data {
        match self {
            Self::Table => ViewData::of_table(editor),
            Self::View => ViewData::of_view(editor),
        }
    }
}

#[component]
pub fn DatabaseViewEditor(editor: Editor, shown: Shown) -> NodeId {
    view! {
        <Loaded label="Loading the database">
            <ViewEditor editor={editor} shown={shown} />
        </Loaded>
    }
}

#[component]
fn ViewEditor(editor: Editor, shown: Shown) -> NodeId {
    let data = shown.data(editor);
    view! {
        <Readable data={data}>
            <EditorBody data={data} />
        </Readable>
    }
}

/// `children`, or why there is nothing to show of a view whose table this account cannot see.
#[component]
fn Readable(data: Data, #[prop(children)] content: BuildFn<Child>) -> NodeId {
    let editor = data.editor();
    let refused = create_memo(move || match data.database_id.get() {
        Some(table) => (editor.info(table).get()).is_some_and(|info| info.no_access()),
        None => false,
    });
    view! {
        <Show value={refused} fallback={move || content.call()}>
            <EmptyState
                title="You can't see this view's table"
                @test_id={"database-view.no-access"}
            />
        </Show>
    }
}

#[component]
pub(crate) fn EditorBody(data: Data) -> NodeId {
    let editor = data.editor();
    let row = use_tap_room(GRID_ROW_HEIGHT);
    // The other kinds scroll in whatever room they are given, so one that was a spreadsheet keeps
    // the size it had.
    create_effect(move || {
        if data.kind.get() == DatabaseViewKind::Spreadsheet {
            editor.set_intrinsic_size(spreadsheet_size(data, row));
        }
    });

    let opened = create_memo(move || match data.kind.get() {
        DatabaseViewKind::Spreadsheet => None,
        _ => data.selected_row(),
    });
    let row_open = create_memo(move || opened.get().is_some());
    let fields_open = data.fields_open;
    let beside = create_memo(move || row_open.get() || fields_open.get());
    let code = move || {
        opened
            .get()
            .map(|row| short_id(&data.prefix.get(), row.as_uuid()))
            .unwrap_or_default()
    };
    let heading = heading();
    let content = NodeRef::new();
    editor.frame(&content);
    let layout = data.layout;
    view! {
        <Docking layout>
            <DockSplit size={SplitSize::Second(ROW_WIDTH)}>
                <DockPane stage=true>
                    <DockTab id=STAGE>
                        <List spacing=Space::None>
                            <Show value={move || heading.get() == Heading::Above}>
                                <HeadingAbove data={data} />
                            </Show>
                            <ListItem grow=1.0>
                                <Frame @node_ref={&content}>
                                    <Content data={data} heading={heading} />
                                </Frame>
                            </ListItem>
                        </List>
                    </DockTab>
                </DockPane>
                <Show value={beside}>
                    <DockPane>
                        <Show value={row_open}>
                            <DockTab
                                id=ROW
                                title={code}
                                bare=true
                                on_close={move || data.cells.deselect()}
                            >
                                <OpenRow data={data} row={opened} />
                            </DockTab>
                        </Show>
                        <Show value={fields_open}>
                            <DockTab
                                id=FIELDS
                                title="Fields"
                                bare=true
                                on_close={move || fields_open.set(false)}
                            >
                                <FieldsPanel data={data} @test_id={"database.fields"} />
                            </DockTab>
                        </Show>
                    </DockPane>
                </Show>
            </DockSplit>
            <Show value={move || data.kind.get() == DatabaseViewKind::Spreadsheet}>
                <DockBar
                    id=CELL_BAR
                    parent=STAGE
                    placement={DockBarPlacement::Beside(DockEdge::Top, DockAlign::Start)}
                >
                    <DockBarSurface
                        label="Cell"
                        spacing=Space::Md
                        @test_id={"database-view.cell-editor"}
                    >||
                        <DockBarGrip />
                        <DockBarInset>
                            <CellEditor data={data} />
                        </DockBarInset>
                    </DockBarSurface>
                </DockBar>
            </Show>
        </Docking>
    }
}

#[component]
fn FieldsPanel(data: Data) -> NodeId {
    on_back(true, move |gesture| {
        if gesture == BackGesture::Invoked {
            data.fields_open.set(false);
        }
    });
    view! {
        <SchemaView
            editor={data.editor()}
            schema={Schema::Table(data.table())}
            read_only={data.table_read_only}
        />
    }
}

#[component]
pub fn DatabaseViewPreview(editor: Editor, shown: Shown) -> NodeId {
    view! {
        <Loaded label="Loading the database">
            <PreviewContent editor={editor} shown={shown} />
        </Loaded>
    }
}

#[component]
fn PreviewContent(editor: Editor, shown: Shown) -> NodeId {
    let data = shown.data(editor);
    let heading = create_memo(|| Heading::None);
    view! {
        <Readable data={data}>
            <Pictured data={data} heading={heading} />
        </Readable>
    }
}

/// The rows in a preview, which has no picture while there are none.
#[component]
fn Pictured(data: Data, heading: Memo<Heading>) -> NodeId {
    no_picture_while(move || data.rows.keys().with(Vec::is_empty));
    view! {
        <Content data={data} heading={heading} />
    }
}

#[component]
fn Content(data: Data, heading: Memo<Heading>) -> NodeId {
    let kind = data.kind;
    view! {
        <List spacing=Space::None>
            <Dynamic value={kind}>|kind: DatabaseViewKind| {
                match kind {
                    DatabaseViewKind::Spreadsheet => view! {
                        <ListItem grow=1.0>
                            <Spreadsheet data={data} heading={heading} />
                        </ListItem>
                    },
                    DatabaseViewKind::Kanban => view! {
                        <ListItem grow=1.0>
                            <Kanban data={data} heading={heading} />
                        </ListItem>
                    },
                    DatabaseViewKind::Scatter => view! {
                        <ListItem grow=1.0>
                            <Scatter data={data} heading={heading} />
                        </ListItem>
                    },
                    DatabaseViewKind::List => view! {
                        <ListItem grow=1.0>
                            <ListView data={data} heading={heading} />
                        </ListItem>
                    },
                    DatabaseViewKind::Calendar => view! {
                        <ListItem grow=1.0>
                            <CalendarView data={data} heading={heading} />
                        </ListItem>
                    },
                }
            }</Dynamic>
        </List>
    }
}

#[component]
fn CellEditor(data: Data) -> NodeId {
    let field = selected_field(data);
    let chosen = create_memo(move || field.get().is_some());
    let label = create_memo(move || {
        let (Some(selection), Some(field)) = (data.cells.picked.get(), field.get()) else {
            return String::new();
        };
        let column = data.position(field.id);
        match column {
            Some(column) => format!("{}{}", column_name(column), data.index(selection.row) + 1),
            None => String::new(),
        }
    });
    let values =
        create_memo(
            move || match data.cells.picked.get().map(|selection| selection.row) {
                Some(Line::Row(row)) => data
                    .row(row)
                    .map(|row| data.fields.with(|fields| row.cells(fields)))
                    .unwrap_or_default(),
                _ => Default::default(),
            },
        );
    let unread = create_memo(move || {
        let selection = data.cells.picked.get()?;
        let (Line::Row(row), field) = (selection.row, selection.column?) else {
            return None;
        };
        data.misread(row, field).map(|misread| (field, misread))
    });
    let formats = create_memo(move || {
        let format = data.cells.picked.get().and_then(|selection| {
            let style = |field: &DatabaseField| data.style(selection.row, field);
            field.with(|field| Some((field.as_ref()?.id, style(field.as_ref()?).number)))
        });
        format.into_iter().collect::<BTreeMap<_, _>>()
    });
    let changed = move |change: DatabaseValueChange| {
        if let Some(selection) = data.cells.picked.get_untracked() {
            data.change_cell(selection.row, change);
        }
    };
    let picked = move |request: DatabaseBlockPickRequest| {
        if let Some(selection) = data.cells.picked.get_untracked() {
            data.pick_value(selection.row, request);
        }
    };
    let submitted = move |_: Uuid| data.cells.step(1, 0);
    let narrow = narrow_chrome();
    let width = use_text_room(create_memo(move || match narrow.get() {
        true => CELL_EDITOR_NARROW,
        false => CELL_EDITOR_WIDTH,
    }));
    let labels = data.labels;
    let read_only = data.table_read_only;
    view! {
        <Frame height={use_tap_room(CELL_EDITOR_HEIGHT)}>
            <List direction=Direction::Horizontal align=Align::Center spacing=Space::Md>
                <CellsMenu data={*data} />
                <ListItem min=CELL_LABEL_WIDTH>
                    <Frame>
                        <Text @test_id={"database-view.cell-editor.cell"}>{label}</Text>
                    </Frame>
                </ListItem>
                <ListItem length={move || width.get().px()}>
                    <Show value={chosen} fallback={|| view! {
                        <Text
                            color=TextColor::Muted
                            @test_id={"database-view.cell-editor.none"}
                        >
                            "Select a cell"
                        </Text>
                    }}>
                        <DatabaseValueEditor
                            fields={move || field.get().into_iter().collect::<Vec<_>>()}
                            values={values}
                            unread={move || unread.get().into_iter().collect::<BTreeMap<_, _>>()}
                            formats={formats}
                            labels={labels}
                            disabled={read_only}
                            prefix="database-view.cell-editor"
                            headings=false
                            on_change={changed}
                            on_pick={picked}
                            on_submit={submitted}
                        />
                    </Show>
                </ListItem>
                <CellStyles data={*data} />
            </List>
        </Frame>
    }
}

fn selected_field(data: Data) -> Memo<Option<DatabaseField>> {
    create_memo(move || {
        let field = data.cells.picked.get()?.column?;
        data.columns
            .with(|fields| fields.iter().find(|shown| shown.id == field).cloned())
    })
}

fn spreadsheet_size(data: Data, row: Memo<Size>) -> Vec2 {
    let width = GRID_ROW_HEAD_WIDTH.px()
        + data
            .columns
            .with(|fields| fields.iter().map(|field| data.width(field)).sum::<f32>());
    let rows = data.rows.keys().with(Vec::len) + 2;
    Vec2::new(width, row.get().px() * rows as f32)
}
