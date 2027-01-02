use std::fmt::Display;

use beui_components_unstyled as unstyled;
use beui_components_unstyled::{
    DataGridHandle, DataGridItems, GridCellHandle, GridColumn, GridFace, GridFieldHandle,
    GridHeadHandle, GridKey, GridMetrics, GridRowHeadHandle, GridSelection, GridSort, GridSource,
    GridValue, GridWidthItems, MenuItem,
};
use beui_view::reactive::*;
use beui_view::types::icons::{
    ICON_ARROW_DOWN, ICON_ARROW_UP, ICON_CHEVRON_DOWN, ICON_ELLIPSIS, ICON_SQUARE,
    ICON_SQUARE_CHECK, ICON_TRIANGLE_ALERT,
};
use beui_view::types::{Align, Color, Direction, Overflow, TextAlign, TextLayout, TextRun};

use crate::button::Button;
use crate::context_menu::{MenuAnchor, MenuPopup};
use crate::frame::{Border, ColorRole, Frame, Radius};
use crate::list::List;
use crate::name_field::NameField;
use crate::scroll::Scroll;
use crate::text::{Icon, Text, TextColor, TextSize, TextStyle, Weight, use_icon_size};
use crate::theme::{Theme, use_tap_room, use_theme};
use crate::tokens::{Padding, Size, Space, Stroke};

/// How high a row of a [`DataGrid`] is, before a finger or large text needs more.
pub const GRID_ROW_HEIGHT: Size = Size::Row;
/// How wide the heads of its rows are.
pub const GRID_ROW_HEAD_WIDTH: Size = Size::Custom(44.0);

const CELL_PADDING: Space = Space::Sm;
const LINE: Stroke = Stroke::Hairline;
/// The part of a cell its tick box is pressed in.
const MARK_WIDTH: f32 = 28.0;
const FILL_MARK: Size = Size::Custom(8.0);
const HANDLE: Size = Size::Custom(16.0);
const MENU_WIDTH: Size = Size::Md;
const SWATCH_WIDTH: f32 = 18.0;
const SWATCH_HEIGHT: Size = Size::Custom(14.0);

/// A grid of cells that are selected, typed in, filled, copied and pasted where they are, as in a
/// spreadsheet, in a scroll of its own across; the one down is around it. `source` says what the
/// cells hold and hears what is done to them, and `selection` is shared with what stands beside the
/// grid. A column's menu has `column_items` and, below them, its width.
#[component]
pub fn DataGrid<R, C>(
    selection: GridSelection<R, C>,
    source: GridSource<R, C>,
    label: Prop<String>,
    column_items: Option<RenderFn<ReadSignal<C>, Children<MenuItem>>>,
    #[prop(default = String::from("grid"))] parts_test_id: String,
) -> NodeId
where
    R: GridKey,
    C: GridKey + Display,
{
    let row = use_tap_room(GRID_ROW_HEIGHT);
    let menu_width = use_tap_room(MENU_WIDTH);
    let icon = use_icon_size(TextSize::Body);
    let (scale, pixels) = (use_text_scale(), pixels_per_point());
    let text_width = move |text: &str, style: TextStyle| {
        let font = style.font(scale.get());
        let laid = lay_out_text(
            &[TextRun::new(text, font)],
            TextLayout::DEFAULT,
            pixels.get(),
        );
        laid.map_or(0.0, |laid| laid.size().x)
    };
    let metrics = GridMetrics {
        row: create_memo(move || row.get().px()),
        row_head: GRID_ROW_HEAD_WIDTH.px(),
        line: LINE.px(),
        mark: MARK_WIDTH,
        head_width: Func::new(move |column: GridColumn| {
            let button = menu_width.get().px();
            text_width(&column.label, TextStyle::BODY)
                + button
                + (CELL_PADDING.px() + 2.0 * Space::Xs.px())
        }),
        cell_width: Func::new(move |value: GridValue| {
            let marks = [
                value.ticked.is_some().then(|| icon.get().px()),
                value.wrong.is_some().then(|| icon.get().px()),
                value.swatch.is_some().then_some(SWATCH_WIDTH),
            ];
            let marks = marks.into_iter().flatten();
            let marks = marks.map(|mark| mark + CELL_PADDING.px()).sum::<f32>();
            text_width(&in_one_line(&value), cell_style(&value)) + marks + 2.0 * CELL_PADDING.px()
        }),
    };
    let items_test_id = parts_test_id.clone();
    view! {
        <unstyled::DataGrid
            selection
            source
            label
            metrics
            face={face(metrics, menu_width)}
            parts_test_id={parts_test_id.clone()}
        >|handle: DataGridHandle<C>| {
            let DataGridHandle { cells, column_menu, fit, column_button, cells_menu, body } = handle;
            // Each is kept while its menu closes.
            let of = create_memo(move |was: Option<&Option<C>>| {
                column_menu.get().or_else(|| was.copied().flatten())
            });
            let at = create_memo(move |was: Option<&MenuAnchor>| match cells_menu.get() {
                Some(at) => MenuAnchor::Point(body, at),
                None => was.copied().unwrap_or_default(),
            });
            let button = create_memo(move || match column_button.get() {
                Some(button) => MenuAnchor::Node(button),
                None => MenuAnchor::Window,
            });
            let column_open = create_memo(move || column_menu.get().is_some());
            let cells_open = create_memo(move || cells_menu.get().is_some());
            view! {
                <List spacing=Space::None>
                    <Scroll direction=Direction::Horizontal>{cells}</Scroll>
                    <MenuPopup
                        items={view! {
                            <Show value={of}>|of: ReadSignal<C>| {
                                let own = column_items.map(|items| items.call(of));
                                let parts_test_id = items_test_id.clone();
                                view! {
                                    {own.unwrap_or_default()}
                                    <GridWidthItems source of fit parts_test_id />
                                }
                            }</Show>
                        }}
                        anchor={button}
                        open={Binding::new(column_open, move |open: bool| {
                            if !open {
                                column_menu.set(None);
                            }
                        })}
                    />
                    <MenuPopup
                        items={view! {
                            <DataGridItems selection source parts_test_id />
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
        }</unstyled::DataGrid>
    }
}

/// The menu of the cells selected in a [`DataGrid`], as a button for a bar beside it: for a finger,
/// which opens none on the cells themselves.
#[component]
pub fn DataGridMenu<R, C>(
    selection: GridSelection<R, C>,
    source: GridSource<R, C>,
    #[prop(default = String::from("grid"))] parts_test_id: String,
) -> NodeId
where
    R: GridKey,
    C: GridKey,
{
    let id = format!("{parts_test_id}.cells");
    view! {
        <Button
            icon_only=true
            glyph=ICON_ELLIPSIS
            label="Cells"
            disabled={move || selection.area.with(Option::is_none)}
            @test_id={id}
            menu={view! {
                <DataGridItems selection source parts_test_id />
            }}
        />
    }
}

fn face(metrics: GridMetrics, menu_width: Memo<Size>) -> GridFace {
    let height = create_memo(move || Size::Custom(metrics.row.get() - metrics.line));
    let mark = |size: Size, radius: Radius| {
        BuildFn::new(move || {
            view! {
                <Frame
                    width=size
                    height=size
                    radius
                    fill=ColorRole::Accent
                    border={Border::new(ColorRole::Background)}
                />
            }
        })
    };
    GridFace {
        row: RenderFn::new(move |cells: NodeId| {
            view! {
                <Frame
                    fill=ColorRole::Border
                    padding={Padding::ZERO.bottom(Space::Custom(LINE.px())).right(Space::Custom(LINE.px()))}
                >
                    {cells}
                </Frame>
            }
        }),
        corner: BuildFn::new(move || {
            view! {
                <Frame
                    width={Size::Custom(metrics.row_head - metrics.line)}
                    height={height}
                    fill=ColorRole::Surface
                />
            }
        }),
        column: RenderFn::new(move |handle: GridHeadHandle| {
            view! {
                <ColumnFace handle height />
            }
        }),
        column_button: RenderFn::new(move |column: Memo<GridColumn>| {
            view! {
                <Frame width={menu_width} height={height}>
                    <Text color=TextColor::Muted align=TextAlign::Center>
                        <Icon
                            glyph={move || match column.with(|column| column.sorted) {
                                Some(GridSort::Ascending) => ICON_ARROW_UP,
                                Some(GridSort::Descending) => ICON_ARROW_DOWN,
                                None => ICON_CHEVRON_DOWN,
                            }}
                        />
                    </Text>
                </Frame>
            }
        }),
        row_head: RenderFn::new(move |handle: GridRowHeadHandle| {
            let GridRowHeadHandle {
                number,
                chosen,
                width,
                ..
            } = handle;
            view! {
                <Frame
                    width={Size::Custom(width)}
                    height={height}
                    fill={move || head_fill(chosen.get())}
                >
                    <Text style=TextStyle::CAPTION align=TextAlign::Center>{number}</Text>
                </Frame>
            }
        }),
        cell: RenderFn::new(move |handle: GridCellHandle| {
            view! {
                <CellFace handle height />
            }
        }),
        outline: BuildFn::new(move || {
            view! {
                <Frame border={Border::new(ColorRole::Accent).width(Stroke::Focus)} />
            }
        }),
        fill: mark(FILL_MARK, Radius::None),
        handle: mark(HANDLE, Radius::Full),
        field: RenderFn::new(move |handle: GridFieldHandle| {
            let GridFieldHandle {
                test_id: id,
                text,
                select,
                label,
                height,
                on_end,
            } = handle;
            view! {
                <NameField
                    @test_id={id}
                    name={text}
                    label={label}
                    select={select}
                    height={create_memo(move || Size::Custom(height.get()))}
                    padding={Space::Custom(CELL_PADDING.px() + LINE.px())}
                    on_end
                />
            }
        }),
    }
}

fn head_fill(chosen: bool) -> ColorRole {
    match chosen {
        true => ColorRole::Picked,
        false => ColorRole::Surface,
    }
}

#[component]
fn ColumnFace(handle: GridHeadHandle, height: Memo<Size>) -> NodeId {
    let GridHeadHandle {
        column,
        test_id: id,
        chosen,
        button,
        width,
        ..
    } = handle;
    let label = create_memo(move || column.with(|column| column.label.clone()));
    view! {
        <Frame
            width={create_memo(move || Size::Custom(width.get()))}
            height={height}
            fill={move || head_fill(chosen.get())}
            padding={Padding::ZERO.left(CELL_PADDING).right(Space::Xs)}
        >
            <List direction=Direction::Horizontal align=Align::Center spacing=Space::Xs>
                <ListItem grow=1.0>
                    <Text overflow=Overflow::Ellipsis @test_id={id}>{label}</Text>
                </ListItem>
                {button}
            </List>
        </Frame>
    }
}

/// A cell shows one line, whatever was pasted into it.
fn in_one_line(value: &GridValue) -> String {
    let shown = value.shown();
    match (value.ticked, shown.contains(['\n', '\r'])) {
        (Some(_), _) => String::new(),
        (None, true) => shown.lines().collect::<Vec<&str>>().join(" "),
        (None, false) => shown.to_owned(),
    }
}

fn cell_style(value: &GridValue) -> TextStyle {
    let look = &value.look;
    let weight = match look.bold {
        true => Weight::Bold,
        false => Weight::Regular,
    };
    let color = match (&value.wrong, look.color) {
        (Some(_), _) => TextColor::Danger,
        (None, Some(color)) => TextColor::Custom(color),
        (None, None) => TextColor::Default,
    };
    TextStyle::BODY
        .weight(weight)
        .italic(look.italic)
        .color(color)
}

/// How a cell shows its text.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Look {
    /// Whether anything stands before it ([`Marks`]).
    marked: bool,
    style: TextStyle,
    align: Option<TextAlign>,
    highlight: Option<Color>,
}

impl Look {
    fn of(value: &GridValue) -> Self {
        Self {
            marked: value.wrong.is_some() || value.ticked.is_some() || value.swatch.is_some(),
            style: cell_style(value),
            align: value.look.align,
            highlight: value.look.highlight,
        }
    }
}

/// How much of what is behind a highlighted cell is the colour it was given, for its text to be read.
const HIGHLIGHT: f32 = 0.25;

#[component]
fn CellFace(handle: GridCellHandle, height: Memo<Size>) -> NodeId {
    let GridCellHandle {
        test_id: id,
        value,
        state,
        width,
        ..
    } = handle;
    // Most cells are only text, and make nothing for the rest. What is the same of most of them is
    // one memo, as every cell of a row is drawn again whenever the row comes into view.
    let look = create_memo(move || value.with(Look::of));
    let marked = move || look.get().marked;
    let text = create_memo(move || value.with(in_one_line));
    let theme = use_theme();
    let filled = move || state.get().filled;
    // Where what is picked is another ground, as on e-paper, it is that alone, and its text that
    // ground's: no other colour can be read on it.
    let turned = move || filled() && Theme::on_picked(theme.kind.get()).is_some();
    let fill = move || match (look.get().highlight.filter(|_| !turned()), filled()) {
        (Some(color), picked) => {
            let ground = if picked {
                theme.picked
            } else {
                theme.background
            };
            ColorRole::Custom(ground.get().mix(color, HIGHLIGHT))
        }
        (None, true) => ColorRole::Picked,
        (None, false) => ColorRole::Background,
    };
    let style = move || match (look.get().style, turned()) {
        (style, true) => style.color(TextColor::Default),
        (style, false) => style,
    };
    let align = move || look.get().align;
    view! {
        <Frame
            @test_id={id}
            width={create_memo(move || Size::Custom(width.call(())))}
            height={height}
            fill={fill}
            padding={Padding::horizontal(CELL_PADDING)}
        >
            <List direction=Direction::Horizontal align=Align::Center spacing=CELL_PADDING>
                <Show value={marked}>
                    <Marks cell_id={id} value />
                </Show>
                <ListItem grow=1.0>
                    <Text align={align} style={style} overflow=Overflow::Ellipsis>{text}</Text>
                </ListItem>
            </List>
        </Frame>
    }
}

/// What a cell shows before its text: its box, that something is wrong with it, and its colour.
#[component]
fn Marks(cell_id: Memo<String>, value: Memo<GridValue>) -> NodeId {
    let boxed = create_memo(move || value.with(|value| value.ticked.is_some()));
    let wrong = create_memo(move || value.with(|value| value.wrong.is_some()));
    let swatch = create_memo(move || value.with(|value| value.swatch));
    view! {
        <List direction=Direction::Horizontal align=Align::Center spacing=CELL_PADDING>
            <Show value={boxed}>
                <Text align=TextAlign::Center @test_id={move || format!("{}.tick", cell_id.get())}>
                    <Icon
                        glyph={move || match value.with(|value| value.ticked) {
                            Some(true) => ICON_SQUARE_CHECK,
                            _ => ICON_SQUARE,
                        }}
                    />
                </Text>
            </Show>
            <Show value={wrong}>
                <Text color=TextColor::Danger align=TextAlign::Center>
                    <Icon glyph=ICON_TRIANGLE_ALERT />
                </Text>
            </Show>
            <Show value={swatch}>|color: ReadSignal<Color>|
                <ListItem length=SWATCH_WIDTH>
                    <Frame
                        height=SWATCH_HEIGHT
                        fill={ColorRole::custom(color)}
                        border={Border::new(ColorRole::Border)}
                        radius=Radius::Mark
                    />
                </ListItem>
            </Show>
        </List>
    }
}
