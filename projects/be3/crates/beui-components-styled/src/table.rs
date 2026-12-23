use crate::border::Separator;
use crate::frame::Frame;
use crate::list::List;
use crate::place::{Place, provide_place};
use crate::text::{Text, TextColor, TextStyle};
use crate::tokens::{Padding, Space};
use beui_components_unstyled as unstyled;
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::Direction;

const LABEL_WEIGHT: f32 = 4.0;
const CELL_WEIGHT: f32 = 3.0;
const CELL_PADDING_HORIZONTAL: Space = Space::Xl;
const CELL_PADDING: Padding = Padding::symmetric(CELL_PADDING_HORIZONTAL, Space::Md);
const CELL_SPACING: Space = Space::Lg;
const CAPTION_SPACING: Space = Space::Xs2;
const COLUMN_TITLE: TextStyle = TextStyle::CAPTION.bold();

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct TableColumn {
    pub title: String,
    pub caption: String,
}

impl TableColumn {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            caption: String::new(),
        }
    }

    pub fn caption(mut self, caption: impl Into<String>) -> Self {
        self.caption = caption.into();
        self
    }
}

#[component]
pub fn Table(
    #[prop(default = String::new())] label: Prop<String>,
    #[prop(default = String::new())] heading: Prop<String>,
    columns: Prop<Vec<TableColumn>>,
    children: Children<ListItem>,
) -> NodeId {
    let heading = create_memo(move || TableColumn::new(heading.get()));
    let columns = create_memo(move || columns.get());
    view! {
        <unstyled::Table label>
            <List spacing=Space::None>
                <TableHeader heading={heading} columns={columns} />
                {children}
            </List>
        </unstyled::Table>
    }
}

#[component]
fn TableHeader(heading: Memo<TableColumn>, columns: Memo<Vec<TableColumn>>) -> NodeId {
    view! {
        <unstyled::TableRow>
            <Frame padding=CELL_PADDING>
                <List direction=Direction::Horizontal spacing=CELL_SPACING>
                    <ColumnHeading weight=LABEL_WEIGHT column={heading} />
                    <ForEach value={columns}>|column: TableColumn|
                        <ColumnHeading weight=CELL_WEIGHT column />
                    </ForEach>
                </List>
            </Frame>
        </unstyled::TableRow>
    }
}

#[component]
fn ColumnHeading(weight: f32, column: Prop<TableColumn>) -> ListItem {
    let column = create_memo(move || column.get());
    let title = create_memo(move || column.with(|column| column.title.clone()));
    let caption = create_memo(move || column.with(|column| column.caption.clone()));
    let label = create_memo(move || spoken(&title.get(), &caption.get()));
    view! {
        <ListItem grow=weight>
            <unstyled::TableColumnHeader label={label}>
                <List spacing=Space::None>
                    <Text style=COLUMN_TITLE>{title}</Text>
                    <Show value={move || !caption.with(String::is_empty)}>
                        <Text style=TextStyle::CAPTION>{caption}</Text>
                    </Show>
                </List>
            </unstyled::TableColumnHeader>
        </ListItem>
    }
}

#[component]
pub fn TableRow(
    label: Prop<String>,
    #[prop(children)] children: Build<Children<ListItem>>,
) -> NodeId {
    provide_place(Place::Row);
    let label = create_memo(move || label.get());
    view! {
        <unstyled::TableRow>
            <List spacing=Space::None>
                <Frame padding={Padding::horizontal(CELL_PADDING_HORIZONTAL)}>
                    <Separator />
                </Frame>
                <Frame padding=CELL_PADDING>
                    <List direction=Direction::Horizontal spacing=CELL_SPACING>
                        <RowHeading label={label} />
                        {children.call()}
                    </List>
                </Frame>
            </List>
        </unstyled::TableRow>
    }
}

#[component]
fn RowHeading(label: Memo<String>) -> ListItem {
    view! {
        <ListItem grow=LABEL_WEIGHT>
            <unstyled::TableRowHeader label={label}>
                <Text>{label}</Text>
            </unstyled::TableRowHeader>
        </ListItem>
    }
}

#[component]
pub fn TableCell(
    #[prop(default = String::new())] text: Prop<String>,
    #[prop(default = String::new())] caption: Prop<String>,
    #[prop(default = TextColor::Default)] color: Prop<TextColor>,
) -> ListItem {
    let text = create_memo(move || text.get());
    let caption = create_memo(move || caption.get());
    let label = create_memo(move || spoken(&text.get(), &caption.get()));
    view! {
        <ListItem grow=CELL_WEIGHT>
            <unstyled::TableCell label={label}>
                <List spacing=CAPTION_SPACING>
                    <Text color={color}>{text}</Text>
                    <Show value={move || !caption.with(String::is_empty)}>
                        <Text style=TextStyle::CAPTION>{caption}</Text>
                    </Show>
                </List>
            </unstyled::TableCell>
        </ListItem>
    }
}

fn spoken(text: &str, caption: &str) -> String {
    match caption.is_empty() {
        true => text.to_owned(),
        false => format!("{text}, {caption}"),
    }
}
