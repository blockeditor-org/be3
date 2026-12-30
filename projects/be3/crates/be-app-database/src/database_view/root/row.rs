use std::collections::BTreeMap;

use be_lib_window_system::clip::Clip;
use be_sdk_beui::be_block_content::{BlockContent, ObjectId};
use be_sdk_beui::beui::icons::{
    ICON_CHEVRON_DOWN, ICON_CHEVRON_UP, ICON_COPY, ICON_ELLIPSIS, ICON_EXTERNAL_LINK,
    ICON_FILE_PLUS_CORNER, ICON_TRASH, ICON_X,
};
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::beui::{BackGesture, NodeId};
use be_sdk_beui::{ChildBlock, ChildMode, ChildTarget};
use be_sdk_database::DatabaseBlockPickRequest;
use be_sdk_database::{ChoiceMark, DatabaseValueEditor};
use be_sdk_ui_database::DatabaseValueChange;
use be_type_database::database::{CellValue, DatabaseValue, RowRef, short_id};
use be_type_database::database_schema::{DatabaseField, DatabaseFieldType};
use beui::Overflow;
use beui::styled::on_back;
use uuid::Uuid;

use crate::database_view::root::controls::{ChoicePicker, MARK};
use crate::database_view::root::data::{Data, Line};
use crate::database_view::root::list::{iconic, row_title, visible_groups};
use be_type_text::TextContent;
use beui::{Align, Direction};

const SPACING: Space = Space::Md;
const LABEL_WIDTH: f32 = 104.0;

#[component]
pub fn RowPanel(data: Data, row: ObjectId) -> NodeId {
    let entry = create_memo(move || data.row(row));
    let page = create_memo(move || entry.with(|entry| entry.as_ref()?.page()));
    let title = create_memo(move || {
        let field = data.title_field.get();
        entry.with(|entry| {
            match entry
                .as_ref()
                .zip(field)
                .and_then(|(row, field)| row.value(field))
            {
                Some(DatabaseValue::String(text)) => text.clone(),
                _ => String::new(),
            }
        })
    });
    let untitled = title.with_untracked(String::is_empty);
    let properties = create_memo(move || {
        let title = data.title_field.get();
        data.fields.with(|fields| {
            fields
                .iter()
                .filter(|field| Some(field.id) != title && !several(field))
                .map(|field| field.id)
                .collect::<Vec<Uuid>>()
        })
    });
    let link_fields = create_memo(move || {
        data.fields.with(|fields| {
            fields
                .iter()
                .filter(|field| several(field))
                .map(|field| field.id)
                .collect::<Vec<Uuid>>()
        })
    });
    let groups = visible_groups(data);
    let order = create_memo(move || {
        groups.with(|groups| {
            groups
                .iter()
                .flat_map(|group| group.rows.iter().copied())
                .collect::<Vec<ObjectId>>()
        })
    });
    let step = move |by: isize| {
        order.with_untracked(|order| {
            let Some(at) = order.iter().position(|held| *held == row) else {
                return;
            };
            if let Some(next) = at.checked_add_signed(by).and_then(|at| order.get(at)) {
                data.select_row(*next);
            }
        });
    };
    let title_locked = create_memo(move || {
        (data.title_field.get()).is_some_and(|field| data.is_locked(row, field))
    });
    let retitled = move |text: String| {
        let Some(field) = data.title_field.get_untracked() else {
            return;
        };
        if title_locked.get_untracked() {
            return;
        }
        data.set_value(row, field, Some(DatabaseValue::String(text.clone()).into()));
        if let Some(page) = page.get_untracked() {
            // The page's name is its title, cut to what a name holds.
            let name = be_sdk_beui::be_block_content::metadata::clip_name(&text).to_owned();
            let _named = data.editor().set_name(page, Some(name));
        }
    };
    let close = move || data.deselect();
    let open_page = move || data.open_page(row);
    let remove = move || data.remove_row(row);
    let copy_id = move || {
        let prefix = data.prefix.get_untracked();
        copy(Clip::text(short_id(&prefix, row.as_uuid())));
    };
    let add_page = move || {
        data.create_page(row, title.get_untracked());
    };
    let target = create_memo(move || {
        page.get()
            .map(|page| ChildTarget::new(page, TextContent::CONTENT_TYPE))
    });
    let title_off = create_memo(move || data.read_only.get() || title_locked.get());
    let (page_off, delete_off) = (data.read_only, data.read_only);
    let editor = data.editor();
    let row = view! {
        <Frame fill=ColorRole::Background fill_insets=true>
            <List spacing=Space::None>
                <ListItem grow=1.0>
                    <Page>
                        <Toolbar label="Row">||
                            <ListItem grow=1.0 shrink=1.0>
                                <TextInput
                                    value={Binding::new(title, retitled)}
                                    placeholder="Title"
                                    disabled={title_off}
                                    focused={untitled}
                                    @test_id={"database-view.detail.title"}
                                />
                            </ListItem>
                            <Button
                                icon_only=true
                                glyph=ICON_CHEVRON_UP
                                label="Previous row"
                                @test_id={"database-view.detail.previous"}
                                on_click={move || step(-1)}
                            />
                            <Button
                                icon_only=true
                                glyph=ICON_CHEVRON_DOWN
                                label="Next row"
                                @test_id={"database-view.detail.next"}
                                on_click={move || step(1)}
                            />
                            <Button
                                icon_only=true
                                glyph=ICON_EXTERNAL_LINK
                                label="Open the page"
                                @test_id={"database-view.detail.open"}
                                on_click={open_page}
                            />
                            <Button
                                icon_only=true
                                label="More"
                                glyph=ICON_ELLIPSIS
                                @test_id={"database-view.detail.more"}
                                menu={view! {
                                    <MenuItem
                                        label="Copy ID"
                                        glyph=ICON_COPY
                                        @test_id={"database-view.detail.copy-id".to_owned()}
                                        on_click={copy_id}
                                    />
                                    <MenuItem
                                        label="Delete row"
                                        glyph=ICON_TRASH
                                        danger=true
                                        disabled={delete_off}
                                        @test_id={"database-view.detail.delete".to_owned()}
                                        on_click={remove}
                                    />
                                }}
                            />
                        </Toolbar>
                        <List spacing=Space::Xs2>
                            <ForEach value={properties}>|field: Uuid|
                                <Property data={data} row={row} field={field} />
                            </ForEach>
                        </List>
                        <ForEach value={link_fields}>|field: Uuid|
                            <LinkSection data={data} row={row} field={field} />
                        </ForEach>
                        <Separator />
                        <Show value={move || page.get().is_none()}>
                            <List direction=Direction::Horizontal spacing=Space::None>
                                <Button
                                    glyph=ICON_FILE_PLUS_CORNER
                                    label="Write a description"
                                    disabled={page_off}
                                    @test_id={"database-view.detail.add-page"}
                                    on_click={add_page}
                                />
                            </List>
                        </Show>
                    </Page>
                </ListItem>
                <Show value={move || page.get().is_some()}>
                    <ListItem grow=1.0>
                        <ChildBlock
                            editor={editor}
                            block={target}
                            mode=ChildMode::Live
                            own_frame=true
                        />
                    </ListItem>
                </Show>
            </List>
        </Frame>
    };
    on_back(true, move |gesture| {
        if gesture == BackGesture::Invoked {
            close();
        }
    });
    row
}

pub fn several(field: &DatabaseField) -> bool {
    field.field_type == DatabaseFieldType::Relation && field.relation_options.multiple
}

#[component]
fn Property(data: Data, row: ObjectId, field: Uuid) -> NodeId {
    let known = create_memo(move || {
        data.fields
            .with(|fields| fields.iter().find(|known| known.id == field).cloned())
    });
    let name = create_memo(move || {
        known.with(|known| {
            known
                .as_ref()
                .map(|known| known.name.clone())
                .unwrap_or_default()
        })
    });
    let unread = create_memo(move || data.misread(row, field));
    let values = create_memo(move || {
        data.row(row)
            .map(|row| data.fields.with(|fields| row.cells(fields)))
            .unwrap_or_default()
    });
    let choice = create_memo(move || {
        let formula =
            || values.with(|values| matches!(values.get(&field), Some(CellValue::Formula(_))));
        unread.get().is_none()
            && known.with(|known| {
                known
                    .as_ref()
                    .is_some_and(|known| known.field_type == DatabaseFieldType::Enum)
            })
            && !formula()
    });
    let chosen = create_memo(move || {
        values.with(|values| match values.get(&field) {
            Some(CellValue::Value(DatabaseValue::Enum(option))) => Some(*option),
            _ => None,
        })
    });
    let picked = move |option: Option<Uuid>| {
        data.set_value(
            row,
            field,
            option.map(|option| DatabaseValue::Enum(option).into()),
        );
    };
    let changed = move |change: DatabaseValueChange| {
        data.set_value(row, change.field_id, change.value);
    };
    let pick_block =
        move |request: DatabaseBlockPickRequest| data.pick_value(Line::Row(row), request);
    let labels = data.labels;
    let (choice_off, value_off) = (data.read_only, data.read_only);
    view! {
        <List direction=Direction::Horizontal align=Align::Center spacing=SPACING>
            <ListItem length=LABEL_WIDTH>
                <Frame>
                    <Text style=TextStyle::CAPTION overflow=Overflow::Ellipsis>{name}</Text>
                </Frame>
            </ListItem>
            <ListItem grow=1.0>
                <Frame>
                    <Show
                        value={choice}
                        fallback={move || view! {
                            <DatabaseValueEditor
                                fields={move || known.get().into_iter().collect::<Vec<_>>()}
                                values={values}
                                unread={move || unread.get().map(|why| (field, why)).into_iter().collect::<BTreeMap<_, _>>()}
                                labels={labels}
                                disabled={value_off}
                                prefix="database-view.detail"
                                headings=false
                                on_change={changed}
                                on_pick={pick_block}
                            />
                        }}
                    >
                        <ChoicePicker
                            field={known}
                            chosen={chosen}
                            disabled={choice_off}
                            picker_id={format!("database-view.detail.field.{field}")}
                            on_pick={picked}
                        />
                    </Show>
                </Frame>
            </ListItem>
        </List>
    }
}

#[component]
fn LinkSection(data: Data, row: ObjectId, field: Uuid) -> NodeId {
    let known = create_memo(move || {
        data.fields
            .with(|fields| fields.iter().find(|known| known.id == field).cloned())
    });
    let links = create_memo(move || {
        data.row(row)
            .map(|row| row.links_of(field))
            .unwrap_or_default()
    });
    let heading = create_memo(move || {
        known.with(|known| {
            known
                .as_ref()
                .map(|known| known.name.clone())
                .unwrap_or_default()
        })
    });
    let count = create_memo(move || match links.with(Vec::len) {
        0 => String::new(),
        count => count.to_string(),
    });
    let addable = create_memo(move || {
        let Some(database) = known.with(|known| known.as_ref()?.relation_options.database) else {
            return Vec::new();
        };
        let held = links.get();
        let own = data.database_id.get().map(|database| RowRef {
            database,
            row: row.as_uuid(),
        });
        data.labels.with(|labels| {
            labels
                .rows_of(database)
                .into_iter()
                .filter(|(link, _)| !held.contains(link) && Some(*link) != own)
                .collect::<Vec<_>>()
        })
    });
    let add_keys = create_memo(move || {
        addable.with(|rows| rows.iter().map(|(link, _)| *link).collect::<Vec<RowRef>>())
    });
    let added = move |chosen: Option<RowRef>| {
        let Some(link) = chosen else {
            return;
        };
        let mut wanted = links.get_untracked();
        wanted.push(link);
        data.set_value(row, field, Some(CellValue::Links(wanted)));
    };
    let add_off = create_memo(move || data.read_only.get() || data.is_locked(row, field));
    view! {
        <List spacing=Space::Xs>
            <List direction=Direction::Horizontal align=Align::Center spacing=Space::Sm wrap=true>
                <Text>{heading}</Text>
                <Text style=TextStyle::CAPTION>{count}</Text>
                <ListItem grow=1.0>
                    <Frame />
                </ListItem>
                <ListItem length=180.0>
                    <Frame>
                        <Select
                            options={view! {
                                <ForEach value={add_keys}>|link: RowRef| {
                                    let label = create_memo(move || {
                                        addable.with(|rows| {
                                            rows.iter()
                                                .find(|(held, _)| *held == link)
                                                .map_or_else(String::new, |(_, label)| label.clone())
                                        })
                                    });
                                    view! {
                                        <ChoiceItem value=link label={label} />
                                    }
                                }</ForEach>
                            }}
                            selected={Binding::new(None, added)}
                            label="Link a row"
                            placeholder="Link a row"
                            disabled={add_off}
                            @test_id={format!("database-view.detail.links.{field}.add")}
                        />
                    </Frame>
                </ListItem>
            </List>
            <ForEach value={links}>|link: RowRef|
                <LinkedRow data={data} row={row} field={field} link={link} links={links} />
            </ForEach>
        </List>
    }
}

#[component]
fn LinkedRow(
    data: Data,
    row: ObjectId,
    field: Uuid,
    link: RowRef,
    links: Memo<Vec<RowRef>>,
) -> NodeId {
    let local = create_memo(move || {
        let database = data.database_id.get()?;
        if link.database != database {
            return None;
        }
        data.row(ObjectId::from_uuid(link.row))
    });
    let option = create_memo(move || {
        let entry = local.get()?;
        data.fields.with(|fields| {
            fields
                .iter()
                .filter(|field| iconic(field))
                .find_map(|field| match entry.value(field.id) {
                    Some(DatabaseValue::Enum(option)) => field.option(*option).cloned(),
                    _ => None,
                })
        })
    });
    let marked = create_memo(move || option.with(Option::is_some));
    let code = create_memo(move || match local.get() {
        Some(_) => short_id(&data.prefix.get(), link.row),
        None => String::new(),
    });
    let label = create_memo(move || match local.get() {
        Some(entry) => row_title(Some(&entry), data.title_field.get()),
        None => data.labels.with(|labels| labels.row(&link)),
    });
    let open = move || {
        if local.get_untracked().is_some() {
            data.select_row(ObjectId::from_uuid(link.row));
        }
    };
    let remove = move || {
        let wanted: Vec<RowRef> = links
            .get_untracked()
            .into_iter()
            .filter(|held| *held != link)
            .collect();
        data.set_value(
            row,
            field,
            (!wanted.is_empty()).then_some(CellValue::Links(wanted)),
        );
    };
    let spoken = create_memo(move || {
        let (code, label) = (code.get(), label.get());
        match code.is_empty() {
            true => label,
            false => format!("{code}, {label}"),
        }
    });
    let side = use_icon_size(MARK);
    let read_only = data.read_only;
    view! {
        <RowWithControls
            controls={move || view! {
                <Button
                    icon_only=true
                    glyph=ICON_X
                    label="Remove link"
                    disabled={read_only}
                    @test_id={format!("database-view.detail.links.{field}.{}.remove", link.row)}
                    on_click={remove}
                />
            }}
        >
            <ActionRow
                label={spoken}
                @test_id={format!("database-view.detail.links.{field}.{}", link.row)}
                on_click={open}
            >||
                <List direction=Direction::Horizontal align=Align::Center spacing=Space::Md>
                    <Frame width=side height=side>
                        <Show
                            value={marked}
                            fallback={|| view! {
                                <Frame />
                            }}
                        >
                            <ChoiceMark option={option} size=MARK />
                        </Show>
                    </Frame>
                    <Text style=TextStyle::CAPTION>{code}</Text>
                    <ListItem grow=1.0 shrink=1.0>
                        <Text overflow=Overflow::Ellipsis>{label}</Text>
                    </ListItem>
                </List>
            </ActionRow>
        </RowWithControls>
    }
}
