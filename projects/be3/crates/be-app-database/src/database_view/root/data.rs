use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use be_sdk_beui::BlockInfo;
use be_sdk_beui::BlockParent;
use be_sdk_beui::BlockQuery;
use be_sdk_beui::be_block::{PrefixRegistry, PrefixRegistryContent, normal_prefix};
use be_sdk_beui::be_block_content::BlockContent;
use be_sdk_beui::be_block_content::Edit;
use be_sdk_beui::be_block_content::ObjectId;
use be_sdk_beui::be_sdk_ui::BlockLabel;
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::{BlockFilter, ContentProjection, Editor, RelatedContent};
use be_sdk_database::DatabaseBlockPickRequest;
use be_sdk_database::{relation_targets, watch_inverses, watch_row_labels};
use be_type_database::database::Inverse;
use be_type_database::database::{
    Database, DatabaseContent, DatabaseRow, DatabaseValue, RowRef, short_id,
};
use be_type_database::database_schema::{DatabaseField, DatabaseSchemaContent};
use be_type_database::database_view::{
    DatabaseView, DatabaseViewContent, DatabaseViewKind, DatabaseViewSort, ViewFilter,
};
use uuid::Uuid;

use crate::database_view::groups::{Group, GroupKey, group_rows, matches_search};
use crate::database_view::sort::{BlockLabels, display_order, sorted_by};
use be_type_text::{TextBlock, TextContent};

pub type Data = ViewData;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Selection {
    pub row: usize,
    pub field: Option<Uuid>,
    pub id: Option<ObjectId>,
}

#[derive(Clone, Copy)]
pub struct ViewData {
    editor: Editor,
    view: ContentProjection<DatabaseViewContent>,
    database: RelatedContent<DatabaseContent>,
    pub schema_id: Memo<Option<Uuid>>,
    pub database_id: Memo<Option<Uuid>>,
    pub inverses: Memo<Vec<Inverse>>,
    /// Each row as the database's content holds it, shared: a change to one shares the rest.
    pub rows: Memo<Vec<Rc<DatabaseRow>>>,
    pub row_ids: Memo<Vec<ObjectId>>,
    pub row_index: Memo<HashMap<ObjectId, usize>>,
    pub prefix: Memo<String>,
    pub title_field: Memo<Option<Uuid>>,
    pub fields: Memo<Vec<DatabaseField>>,
    pub labels: Memo<BlockLabels>,
    pub kind: Memo<DatabaseViewKind>,
    pub sort: Memo<Option<DatabaseViewSort>>,
    pub filter_items: Memo<Vec<(ObjectId, ViewFilter)>>,
    pub filters: Memo<Vec<ViewFilter>>,
    pub group_by: Memo<Option<Uuid>>,
    pub hidden_fields: Memo<Vec<Uuid>>,
    pub show_empty_groups: Memo<bool>,
    pub defaults: Memo<Vec<(Uuid, DatabaseValue)>>,
    pub search: Signal<String>,
    pub toggled: Signal<HashSet<GroupKey>>,
    pub views: Memo<Vec<(Uuid, String)>>,
    pub name: Memo<String>,
    pub groups: Memo<Vec<Group>>,
    pub scatter_x: Memo<Option<Uuid>>,
    pub scatter_y: Memo<Option<Uuid>>,
    pub calendar_start: Memo<Option<Uuid>>,
    pub calendar_end: Memo<Option<Uuid>>,
    pub selected: Signal<Option<Selection>>,
    pub read_only: Memo<bool>,
    pub reorderable: Memo<bool>,
    pub sharing_prefix: Memo<Vec<Uuid>>,
}

impl ViewData {
    pub fn new(editor: Editor) -> Data {
        let view = editor.block_content::<DatabaseViewContent>();
        let database_ref = view.project(|view| view.root().database);
        let database_id = create_memo(move || database_ref.get());
        let database = editor.related_content::<DatabaseContent>(database_id);
        let schema_ref = database.field(ObjectId::ROOT, Database::SCHEMA);
        let schema_id = create_memo(move || schema_ref.get());
        let schema = editor.related_content::<DatabaseSchemaContent>(schema_id);

        let stored = database.objects(ObjectId::ROOT, Database::ROWS);
        let row_ids = create_memo(move || {
            stored.with(|rows| rows.iter().map(|(id, _)| *id).collect::<Vec<ObjectId>>())
        });
        let row_index = create_memo(move || {
            row_ids.with(|ids| {
                ids.iter()
                    .enumerate()
                    .map(|(index, id)| (*id, index))
                    .collect::<HashMap<ObjectId, usize>>()
            })
        });
        let found_inverses = watch_inverses(editor, database_id);
        let inverses = create_memo(move || found_inverses.get().unwrap_or_default());
        let rows = create_memo(move || {
            inverses.with(|inverses| {
                stored.with(|rows| {
                    rows.iter()
                        .map(|(id, row)| {
                            let mut row = Rc::clone(row);
                            let id = id.as_uuid();
                            for inverse in
                                inverses.iter().filter(|held| held.rows.contains_key(&id))
                            {
                                inverse.show_on(Rc::make_mut(&mut row), id);
                            }
                            row
                        })
                        .collect::<Vec<Rc<DatabaseRow>>>()
                })
            })
        });
        let prefix = database.field(ObjectId::ROOT, Database::PREFIX);
        let prefix = create_memo(move || prefix.get());
        let sharing_prefix = keep_registered(editor, database_id, prefix);
        let title_field = schema.project(|schema| schema.root().title_field());
        let title_field = create_memo(move || title_field.get());
        let fields = schema.project(|schema| schema.root().fields());
        let fields = create_memo(move || {
            let mut fields = fields.get();
            fields.extend(
                inverses.with(|inverses| inverses.iter().map(Inverse::field).collect::<Vec<_>>()),
            );
            fields
        });
        let kind = view.project(|view| view.root().kind);
        let kind = create_memo(move || kind.get());
        let sort = view.project(|view| view.root().sort);
        let sort = create_memo(move || sort.get());
        let group_by = view.project(|view| view.root().group_by);
        let group_by = create_memo(move || group_by.get());
        let hidden_fields = view.project(|view| view.root().hidden_fields.clone());
        let hidden_fields = create_memo(move || hidden_fields.get());
        let show_empty_groups = view.project(|view| view.root().show_empty_groups);
        let show_empty_groups = create_memo(move || show_empty_groups.get());
        let defaults = schema.project(|schema| schema.root().defaults());
        let defaults = create_memo(move || defaults.get());
        let scatter_x = view.project(|view| view.root().scatter_x);
        let scatter_x = create_memo(move || scatter_x.get());
        let scatter_y = view.project(|view| view.root().scatter_y);
        let scatter_y = create_memo(move || scatter_y.get());
        let calendar_start = view.project(|view| view.root().calendar_start);
        let calendar_start = create_memo(move || calendar_start.get());
        let calendar_end = view.project(|view| view.root().calendar_end);
        let calendar_end = create_memo(move || calendar_end.get());
        let filter_items = view.project(|view| {
            view.root()
                .filters
                .iter()
                .map(|filter| (filter.id, filter.value.clone()))
                .collect::<Vec<(ObjectId, ViewFilter)>>()
        });
        let filter_items = create_memo(move || filter_items.get());
        let filters = create_memo(move || {
            filter_items.with(|items| {
                items
                    .iter()
                    .map(|(_, filter)| filter.clone())
                    .collect::<Vec<ViewFilter>>()
            })
        });
        let targets = create_memo(move || fields.with(|fields| relation_targets(fields)));
        let row_labels = watch_row_labels(editor, targets);
        let labels = watch_labels(editor, database_id, rows, row_labels);

        let selected = create_signal(None::<Selection>);
        create_effect(move || {
            let moved = row_index.with(|indices| {
                let selection = selected.get_untracked()?;
                let index = *indices.get(&selection.id?)?;
                (index != selection.row).then_some(Selection {
                    row: index,
                    ..selection
                })
            });
            if let Some(moved) = moved {
                selected.set(Some(moved));
            }
        });
        let search = create_signal(String::new());
        let toggled = create_signal(HashSet::<GroupKey>::new());
        let views = watch_views(editor, database_id);
        let name = watch_name(editor, database_id);
        let groups = create_memo(move || {
            let search = search.get();
            let prefix = prefix.get();
            let ids = row_ids.get();
            let title = title_field.get();
            let group_by = group_by.get();
            let show_empty = show_empty_groups.get() || kind.get() == DatabaseViewKind::Kanban;
            let sort = sort.get();
            rows.with(|rows| {
                fields.with(|fields| {
                    labels.with(|labels| {
                        filters.with(|filters| {
                            let shown: Vec<usize> = crate::database_view::sort::display_rows(
                                rows, None, sort, filters, fields, labels,
                            )
                            .into_iter()
                            .filter(|index| *index < rows.len())
                            .filter(|index| {
                                let code = || short_id(&prefix, ids[*index].as_uuid());
                                matches_search(&rows[*index], title, code, &search)
                            })
                            .collect();
                            let field = group_by.and_then(|id| fields.iter().find(|f| f.id == id));
                            group_rows(rows, &ids, &shown, field, labels, show_empty)
                        })
                    })
                })
            })
        });

        let read_only = editor.read_only();
        let reorderable = create_memo(move || !read_only.get() && sort.get().is_none());

        Self {
            editor,
            view,
            database,
            schema_id,
            database_id,
            inverses,
            rows,
            row_ids,
            row_index,
            prefix,
            title_field,
            fields,
            labels,
            kind,
            sort,
            filter_items,
            filters,
            group_by,
            hidden_fields,
            show_empty_groups,
            defaults,
            search,
            groups,
            toggled,
            views,
            name,
            scatter_x,
            scatter_y,
            calendar_start,
            calendar_end,
            selected,
            read_only,
            reorderable,
            sharing_prefix,
        }
    }

    pub fn editor(&self) -> Editor {
        self.editor
    }

    pub fn select(&self, row: usize, field: Option<Uuid>) {
        let id = self.row_ids.with_untracked(|ids| ids.get(row).copied());
        self.selected.set(Some(Selection { row, field, id }));
    }

    pub fn step_selection(&self, rows: isize) {
        let Some(selection) = self.selected.get_untracked() else {
            return;
        };
        let display = self.rows.with_untracked(|shown| {
            self.fields.with_untracked(|fields| {
                self.labels.with_untracked(|labels| {
                    self.filters.with_untracked(|filters| {
                        crate::database_view::sort::display_rows(
                            shown,
                            Some(selection.row),
                            self.sort.get_untracked(),
                            filters,
                            fields,
                            labels,
                        )
                    })
                })
            })
        });
        if display.is_empty() {
            return;
        }
        let position = display
            .iter()
            .position(|row| *row == selection.row)
            .unwrap_or(0);
        let next = position.saturating_add_signed(rows).min(display.len() - 1);
        self.select(display[next], selection.field);
    }

    pub fn deselect(&self) {
        self.selected.set(None);
    }

    pub fn operate_view(&self, edit: Edit) {
        self.view.operate(edit);
    }

    pub fn shows(&self, row: &DatabaseRow) -> bool {
        self.fields.with(|fields| {
            self.filters
                .with(|filters| filters.iter().all(|filter| filter.matches(row, fields)))
        })
    }

    pub fn set_search(&self, query: String) {
        self.search.set(query);
    }

    pub fn toggle_group(&self, key: GroupKey) {
        self.toggled.update(|toggled| {
            if !toggled.remove(&key) {
                toggled.insert(key);
            }
        });
    }

    pub fn select_row(&self, row: ObjectId) {
        if let Some(index) = self.index_of(row) {
            self.select(index, self.title_field.get_untracked());
        }
    }

    pub fn selected_row(&self) -> Option<ObjectId> {
        let selection = self.selected.get()?;
        self.row_ids.with(|ids| ids.get(selection.row).copied())
    }

    pub fn new_row(&self, mut values: Vec<(Uuid, DatabaseValue)>) -> ObjectId {
        for (field, value) in self.defaults.get_untracked() {
            if values.iter().all(|(set, _)| *set != field) {
                values.push((field, value));
            }
        }
        let before = self.row_ids.with_untracked(Vec::len);
        let row = self.add_row(values);
        let index = self.index_of(row).unwrap_or(before);
        self.select(index, self.title_field.get_untracked());
        row
    }

    pub fn new_view(&self) {
        let Some(database) = self.database_id.get_untracked() else {
            return;
        };
        let blocks = self.editor.blocks();
        let container = blocks
            .info(self.editor.block_id())
            .and_then(|info| info.parent)
            .and_then(BlockParent::block);
        let mut view = DatabaseView::of(database);
        view.kind = DatabaseViewKind::List;
        view.group_by = self.group_by.get_untracked();
        let count = self.views.with_untracked(Vec::len);
        let created = blocks.create_named(
            &DatabaseViewContent::new(&view),
            match container {
                Some(_) => BlockParent::Detached,
                None => BlockParent::Unfiled,
            },
            format!("View {}", count + 1),
        );
        if let Some(container) = container {
            self.editor.host().place_block(
                created,
                DatabaseViewContent::CONTENT_TYPE,
                container,
                false,
            );
        }
        self.editor
            .host()
            .open_block(created, DatabaseViewContent::CONTENT_TYPE);
    }

    pub fn open_view(&self, view: Uuid) {
        if view != self.editor.block_id() {
            self.editor
                .host()
                .open_block(view, DatabaseViewContent::CONTENT_TYPE);
        }
    }

    pub fn open_schema(&self) {
        if let Some(schema) = self.schema_id.get_untracked() {
            self.editor
                .host()
                .open_block(schema, DatabaseSchemaContent::CONTENT_TYPE);
        }
    }

    pub fn open_page(&self, index: usize) {
        let Some(row) = self.row_ids.with_untracked(|ids| ids.get(index).copied()) else {
            return;
        };
        let page = match self.page_of(row) {
            Some(page) => Some(page),
            None if !self.read_only.get_untracked() => {
                let title = self.title_field.get_untracked().and_then(|field| {
                    self.rows
                        .with_untracked(|rows| match rows.get(index)?.value(field)? {
                            DatabaseValue::String(text) => Some(text.clone()),
                            _ => None,
                        })
                });
                self.create_page(row, title.unwrap_or_default())
            }
            None => None,
        };
        if let Some(page) = page {
            self.editor
                .host()
                .open_block(page, TextContent::CONTENT_TYPE);
        }
    }

    pub fn index_of(&self, row: ObjectId) -> Option<usize> {
        self.row_index
            .with_untracked(|indices| indices.get(&row).copied())
    }

    pub fn add_row(&self, values: Vec<(Uuid, DatabaseValue)>) -> ObjectId {
        let (row, edit) = Database::add_row(values);
        self.database.operate(edit);
        row
    }

    pub fn move_row(&self, row: ObjectId, group: GroupKey, after: Option<ObjectId>) {
        let Some((value, first)) = self.groups.with_untracked(|groups| {
            let group = groups.iter().find(|held| held.key == group)?;
            Some((
                group.value(),
                group.rows.iter().copied().find(|shown| *shown != row),
            ))
        }) else {
            return;
        };
        let placed = self
            .reorderable
            .get_untracked()
            .then(|| self.place(row, after, first))
            .flatten();
        let field = self
            .group_by
            .get_untracked()
            .filter(|_| group != GroupKey::All);
        let mut edit = Edit::default();
        if let Some(field) = field {
            let current = self.row_index.with_untracked(|indices| {
                let index = *indices.get(&row)?;
                self.rows.with_untracked(|rows| rows.get(index)?.get(field))
            });
            if current != value {
                match self.is_inverse(field) {
                    true => self.set_value(row, field, value),
                    false => edit
                        .0
                        .extend(self.value_edit(row, field, value).unwrap_or_default().0),
                }
            }
        }
        edit.0.extend(placed.unwrap_or_default().0);
        if !edit.0.is_empty() {
            self.database.operate(edit);
        }
    }

    /// Whether `moved` put in `group` after `after` are not all there already.
    pub fn moves(&self, moved: &[ObjectId], group: GroupKey, after: Option<ObjectId>) -> bool {
        self.groups.with_untracked(|groups| {
            let Some(group) = groups.iter().find(|held| held.key == group) else {
                return false;
            };
            let after = place_after(&group.rows, moved, after);
            let mut placed = group.rows.clone();
            placed.retain(|row| !moved.contains(row));
            let at = after.map_or(0, |after| {
                let before = placed.iter().position(|row| *row == after);
                before.map_or(placed.len(), |before| before + 1)
            });
            placed.splice(at..at, moved.iter().copied());
            placed != group.rows
        })
    }

    /// Puts `moved` in `group` after `after`, one after the other.
    pub fn move_rows(&self, moved: &[ObjectId], group: GroupKey, after: Option<ObjectId>) {
        let mut after = self.groups.with_untracked(|groups| {
            let group = groups.iter().find(|held| held.key == group)?;
            place_after(&group.rows, moved, after)
        });
        for row in moved {
            self.move_row(*row, group, after);
            after = Some(*row);
        }
    }

    pub fn slot_in(&self, row: ObjectId, group: GroupKey) -> Option<usize> {
        let field = self.group_by.get_untracked()?;
        let (value, others) = self.groups.with_untracked(|groups| {
            let group = groups.iter().find(|held| held.key == group)?;
            let others: Vec<ObjectId> = group
                .rows
                .iter()
                .copied()
                .filter(|shown| *shown != row)
                .collect();
            Some((group.value(), others))
        })?;
        self.row_index.with_untracked(|indices| {
            let index = *indices.get(&row)?;
            self.rows.with_untracked(|rows| {
                let mut moved = rows.get(index)?.as_ref().clone();
                moved.values = moved
                    .values
                    .iter()
                    .filter(|(id, _)| **id != field)
                    .map(|(id, value)| (*id, value.clone()))
                    .chain(value.map(|value| (field, value)))
                    .collect();
                self.fields.with_untracked(|fields| {
                    let shown = self.filters.with_untracked(|filters| {
                        filters.iter().all(|filter| filter.matches(&moved, fields))
                    });
                    if !shown {
                        return None;
                    }
                    let sorted = sorted_by(self.sort.get_untracked(), fields);
                    self.labels.with_untracked(|labels| {
                        let before = |other: &ObjectId| {
                            let at = *indices.get(other)?;
                            let order =
                                display_order((rows.get(at)?, at), (&moved, index), sorted, labels);
                            Some(order == Ordering::Less)
                        };
                        Some(
                            others
                                .iter()
                                .filter(|other| before(other).unwrap_or(false))
                                .count(),
                        )
                    })
                })
            })
        })
    }

    fn place(
        &self,
        row: ObjectId,
        after: Option<ObjectId>,
        first: Option<ObjectId>,
    ) -> Option<Edit> {
        if after == Some(row) {
            return None;
        }
        self.row_ids.with_untracked(|ids| {
            let before = |at: usize| ids[..at].iter().rev().copied().find(|id| *id != row);
            let wanted = match after {
                Some(after) => Some(after),
                None => before(ids.iter().position(|id| Some(*id) == first)?),
            };
            let current = before(ids.iter().position(|id| *id == row)?);
            (current != wanted).then(|| Database::move_row(row, wanted))
        })
    }

    fn is_inverse(&self, field: Uuid) -> bool {
        self.inverses
            .with_untracked(|inverses| inverses.iter().any(|inverse| inverse.id == field))
    }

    pub fn set_value(&self, row: ObjectId, field: Uuid, value: Option<DatabaseValue>) {
        let inverse = self.inverses.with_untracked(|inverses| {
            inverses.iter().find(|inverse| inverse.id == field).cloned()
        });
        if let Some(inverse) = inverse {
            self.set_inverse(&inverse, row, value);
            return;
        }
        if let Some(edit) = self.value_edit(row, field, value) {
            self.database.operate(edit);
        }
    }

    fn value_edit(&self, row: ObjectId, field: Uuid, value: Option<DatabaseValue>) -> Option<Edit> {
        match value {
            Some(DatabaseValue::Links(targets)) => self
                .database
                .read(|database| database.root().set_links(row, field, &targets)),
            None => self.database.read(|database| {
                Database::set_value(row, field, None)
                    .0
                    .into_iter()
                    .chain(database.root().set_links(row, field, &[]).0)
                    .collect()
            }),
            Some(value) => Some(Database::set_value(row, field, Some(&value))),
        }
    }

    pub fn set_prefix(&self, prefix: String) {
        self.database.operate(Database::set_prefix(prefix));
    }

    pub fn page_of(&self, row: ObjectId) -> Option<Uuid> {
        self.database
            .read(|database| database.root().rows.get(row).and_then(|row| row.page()))
            .flatten()
    }

    pub fn create_page(&self, row: ObjectId, name: String) -> Option<Uuid> {
        let database = self.database_id.get_untracked()?;
        let page = self.editor.blocks().create_named(
            &TextBlock::new("").content(),
            BlockParent::Block(database),
            name,
        );
        self.database.operate(Database::set_page(row, Some(page)));
        Some(page)
    }

    pub fn remove_row(&self, row: ObjectId) {
        if let Some(page) = self.page_of(row) {
            self.editor.blocks().set_parent(page, BlockParent::Detached);
        }
        if self
            .selected
            .get_untracked()
            .is_some_and(|selection| Some(selection.row) == self.index_of(row))
        {
            self.deselect();
        }
        let Some(database) = self.database_id.get_untracked() else {
            return;
        };
        if let Some(edit) = self
            .database
            .read(|content| content.root().remove_row_and_links(database, row))
        {
            self.database.operate(edit);
        }
    }

    fn set_inverse(&self, inverse: &Inverse, row: ObjectId, value: Option<DatabaseValue>) {
        let Some(database) = self.database_id.get_untracked() else {
            return;
        };
        let wanted = match value {
            Some(DatabaseValue::Links(links)) => links,
            Some(DatabaseValue::Relation(link)) => vec![link],
            _ => Vec::new(),
        };
        let target = RowRef {
            database,
            row: row.as_uuid(),
        };
        let source = self.editor.content_of::<DatabaseContent>(inverse.source);
        let edit = source.read(|source| inverse.edits(&source.root(), target, &wanted));
        if let Some(edit) = edit.ok().filter(|edit| !edit.0.is_empty()) {
            source.operate(edit);
        }
    }

    pub fn set_cell(&self, row_index: usize, field_id: Uuid, value: Option<DatabaseValue>) {
        let existing = self
            .row_ids
            .with_untracked(|ids| ids.get(row_index).copied());
        match (existing, &value) {
            (Some(row), Some(DatabaseValue::Links(_))) => self.set_value(row, field_id, value),
            (None, Some(DatabaseValue::Links(_))) => {}
            (existing, _) => {
                if let Some(row) = existing.filter(|_| value.is_none()) {
                    let unlinked = self
                        .database
                        .read(|database| database.root().set_links(row, field_id, &[]));
                    if let Some(unlinked) = unlinked.filter(|edit| !edit.0.is_empty()) {
                        self.database.operate(unlinked);
                    }
                }
                set_cell(&self.database, row_index, field_id, value);
            }
        }
    }

    pub fn pick_value(&self, row: usize, request: DatabaseBlockPickRequest) {
        let Some(name) = self.fields.with_untracked(|fields| {
            fields
                .iter()
                .find(|field| field.id == request.field_id)
                .map(|field| field.name.clone())
        }) else {
            return;
        };
        let database = self.database;
        self.editor.pick_block(
            value_block_filter(&name, request),
            request.anchor,
            move |picked| {
                set_cell(
                    &database,
                    row,
                    request.field_id,
                    Some(DatabaseValue::Block(picked.id())),
                );
            },
        );
    }
}

fn set_cell(
    database: &RelatedContent<DatabaseContent>,
    row_index: usize,
    field_id: Uuid,
    value: Option<DatabaseValue>,
) {
    if let Some(edit) =
        database.read(|database| database.root().set_cell(row_index, field_id, value))
    {
        database.operate(edit);
    }
}

pub fn value_block_filter(field_name: &str, request: DatabaseBlockPickRequest) -> BlockFilter {
    BlockFilter {
        name: field_name.to_owned(),
        block_types: request
            .block_type
            .into_iter()
            .map(Uuid::into_bytes)
            .collect(),
        excluded: Vec::new(),
        templates: false,
        place: None,
    }
}

fn watch_database_blocks<T: Clone + PartialEq + Default + 'static>(
    editor: Editor,
    database_id: Memo<Option<Uuid>>,
    query: fn(Uuid) -> BlockQuery,
    derive: impl Fn(Vec<BlockInfo>) -> T + 'static,
) -> Memo<T> {
    let found = create_signal(T::default());
    let derive = Rc::new(derive);
    let client = editor.blocks();
    create_binding(move || {
        let Some(database_id) = database_id.get() else {
            return;
        };
        let list = client.watch(query(database_id));
        let derive = Rc::clone(&derive);
        create_binding(move || {
            if let Ok(blocks) = list.read() {
                found.set(derive(blocks));
            }
        });
    });
    create_memo(move || found.get())
}

fn watch_labels(
    editor: Editor,
    database_id: Memo<Option<Uuid>>,
    rows: Memo<Vec<Rc<DatabaseRow>>>,
    row_labels: be_sdk_database::RowLabels,
) -> Memo<BlockLabels> {
    let labels = watch_database_blocks(
        editor,
        database_id,
        BlockQuery::References,
        move |references| {
            let types = editor.block_types();
            let known: HashMap<Uuid, BlockLabel> = references
                .into_iter()
                .map(|reference| (reference.id, reference.label(types.as_ref())))
                .collect();
            rows.with(|rows| {
                row_references(rows)
                    .into_iter()
                    .filter_map(|reference| Some((reference, known.get(&reference)?.clone())))
                    .collect::<HashMap<Uuid, BlockLabel>>()
            })
        },
    );
    create_memo(move || BlockLabels {
        blocks: labels.get(),
        rows: row_labels.labels.get(),
        unreachable: row_labels.unreachable.get(),
    })
}

fn watch_views(editor: Editor, database_id: Memo<Option<Uuid>>) -> Memo<Vec<(Uuid, String)>> {
    let own = editor.block_id();
    watch_database_blocks(editor, database_id, BlockQuery::Backrefs, move |backrefs| {
        let mut found: Vec<(Uuid, String)> = backrefs
            .into_iter()
            .filter(|info| info.block_type == DatabaseViewContent::CONTENT_TYPE)
            .map(|info| (info.id, info.name().unwrap_or_default()))
            .collect();
        if found.iter().all(|(id, _)| *id != own) {
            found.insert(0, (own, String::new()));
        }
        found.sort_by_key(|(id, _)| *id != own);
        let count = found.len();
        for (index, (_, name)) in found.iter_mut().enumerate() {
            if name.trim().is_empty() {
                *name = match count {
                    1 => "All".to_owned(),
                    _ => format!("View {}", index + 1),
                };
            }
        }
        found
    })
}

fn watch_name(editor: Editor, database_id: Memo<Option<Uuid>>) -> Memo<String> {
    watch_database_blocks(editor, database_id, BlockQuery::Block, |block| {
        block
            .into_iter()
            .next()
            .and_then(|info| info.name())
            .filter(|name| !name.trim().is_empty())
            .unwrap_or_else(|| "Database".to_owned())
    })
}

fn keep_registered(
    editor: Editor,
    database_id: Memo<Option<Uuid>>,
    prefix: Memo<String>,
) -> Memo<Vec<Uuid>> {
    let nearest = editor.nearest_settings(editor.block_id(), PrefixRegistryContent::CONTENT_TYPE);
    let registry = create_memo(move || nearest.get().map(|set| set.block));
    let editable = editor.editable();
    create_effect(move || {
        let (Some(database), true) = (database_id.get(), editable.get()) else {
            return;
        };
        let wanted = normal_prefix(&prefix.get());
        match registry.get() {
            Some(registry) => {
                let held = editor.content_of::<PrefixRegistryContent>(registry);
                let Ok(registered) =
                    held.read(|content| content.root().prefix_of(database).map(normal_prefix))
                else {
                    return;
                };
                let owner = untrack(|| nearest.get().map(|set| set.owner));
                if registered.unwrap_or_default() != wanted
                    && owner
                        .is_some_and(|owner| untrack(|| editor.blocks().access(owner)).can_edit())
                {
                    untrack(|| held.operate(PrefixRegistry::register(database, Some(&wanted))));
                }
            }
            None if !wanted.is_empty() => untrack(|| {
                let Some(owner) = editor.workspace_of(editor.block_id()) else {
                    return;
                };
                let mut content = PrefixRegistryContent::default();
                content.apply(&PrefixRegistry::register(database, Some(&wanted)));
                editor.ensure_block_kind::<PrefixRegistry>(owner, content);
            }),
            None => {}
        }
    });
    create_memo(move || {
        let Some(registry) = registry.get() else {
            return Vec::new();
        };
        let wanted = prefix.get();
        let own = database_id.get();
        editor
            .content_of::<PrefixRegistryContent>(registry)
            .read(|content| {
                content
                    .root()
                    .databases_with(&wanted)
                    .into_iter()
                    .filter(|database| Some(*database) != own)
                    .collect()
            })
            .unwrap_or_default()
    })
}

fn row_references(rows: &[Rc<DatabaseRow>]) -> Vec<Uuid> {
    rows.iter()
        .flat_map(|row| row.values().values())
        .filter_map(|value| match value {
            DatabaseValue::Block(reference) => Some(*reference),
            _ => None,
        })
        .collect()
}

/// The row that what goes after `after` is after, once those `moved` are gone from `rows`.
fn place_after(rows: &[ObjectId], moved: &[ObjectId], after: Option<ObjectId>) -> Option<ObjectId> {
    let at = rows.iter().position(|row| Some(*row) == after)?;
    let before = rows[..=at].iter().rev();
    before.copied().find(|row| !moved.contains(row))
}
