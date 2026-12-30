use super::*;
use be_sdk_beui::be_block_content::Undo;
use be_type_database::database_view::FilterCondition;

/// Numbers that look random, the same for a seed.
struct Numbers(u64);

impl Numbers {
    fn below(&mut self, count: usize) -> usize {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut mixed = (self.0 ^ (self.0 >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((mixed ^ (mixed >> 31)) % count as u64) as usize
    }

    fn of<T: Clone>(&mut self, held: &[T]) -> T {
        held[self.below(held.len())].clone()
    }
}

const WORDS: [&str; 6] = ["Apple", "apple", "Banana", "cherry", "Date", ""];

struct Edited {
    fixture: Fixture,
    numbers: Numbers,
    steps: Vec<<DatabaseContent as Undo>::Step>,
}

impl Edited {
    fn new(seed: u64) -> Self {
        let mut fixture = viewed(&[
            ("Name", DatabaseFieldType::String),
            ("Rank", DatabaseFieldType::Number),
            ("Status", DatabaseFieldType::Enum),
            ("Parent", DatabaseFieldType::Relation),
        ]);
        let (status, parent) = (fixture.fields[2], fixture.fields[3]);
        for name in ["To do", "Doing", "Done"] {
            fixture.option(status, name);
        }
        let related = DatabaseRelationOptions {
            database: Some(fixture.database),
            multiple: false,
            inverse: "Children".into(),
        };
        fixture.harness.edit::<DatabaseSchemaContent>(
            Some(fixture.schema),
            &DatabaseSchema::set_relation_options(parent, related),
        );
        let mut edited = Self {
            fixture,
            numbers: Numbers(seed),
            steps: Vec::new(),
        };
        edited.edit_rows(40);
        edited.sort_by(1);
        let store = edited.fixture.harness.store();
        for edit in [
            DatabaseView::set_kind(DatabaseViewKind::List),
            DatabaseView::set_group_by(Some(status.into())),
        ] {
            store.edit::<DatabaseViewContent>(None, &edit);
        }
        edited
    }

    fn options(&self) -> Vec<Uuid> {
        let schema = Some(self.fixture.schema);
        let schema = self
            .fixture
            .harness
            .content::<DatabaseSchemaContent>(schema);
        let status = self.fixture.fields[2];
        let fields = schema.root().fields();
        let field = fields.iter().find(|field| field.id == status);
        let options = &field.expect("the field is there").enum_options;
        options.iter().map(|option| option.id).collect()
    }

    fn value(&mut self, field: usize, rows: &[ObjectId]) -> Option<CellValue> {
        if self.numbers.below(5) == 0 {
            return None;
        }
        Some(match field {
            0 => DatabaseValue::String(self.numbers.of(&WORDS).into()).into(),
            1 => DatabaseValue::Number(self.numbers.below(6) as f64).into(),
            2 => {
                let options = self.options();
                DatabaseValue::Enum(*options.get(self.numbers.below(options.len().max(1)))?).into()
            }
            _ => CellValue::Links(vec![RowRef {
                database: self.fixture.database,
                row: rows.get(self.numbers.below(rows.len().max(1)))?.as_uuid(),
            }]),
        })
    }

    fn set_cell(&mut self, rows: &[ObjectId]) -> Edit {
        let row = self.numbers.of(rows);
        // Mostly what the view is sorted and grouped by.
        let field = self.numbers.of(&[0, 1, 1, 1, 2, 2, 3]);
        let value = self.value(field, rows);
        let content = self.fixture.database();
        let held = content.rows.get(row).map(|held| (**held).clone());
        // One put in by the same edit is not there yet.
        let held = held.unwrap_or_default();
        held.set_cell(row, self.fixture.fields[field], value)
    }

    /// Cells set, and no row put in, moved or removed, which would sort them all again.
    fn edit_cells(&mut self) {
        let rows = self.fixture.order();
        if rows.is_empty() {
            // The first of them was undone.
            return self.edit_rows(40);
        }
        let mut edit = Edit::default();
        for _ in 0..1 + self.numbers.below(3) {
            edit.0.extend(self.set_cell(&rows).0);
        }
        let step = self.apply(&edit);
        self.steps.extend(step);
    }

    /// An edit of `count` rows at once: cells set, rows put in the middle, moved and removed.
    fn edit_rows(&mut self, count: usize) {
        let mut rows = self.fixture.order();
        let mut edit = Edit::default();
        for _ in 0..count {
            let what = self.numbers.below(10);
            if what < 3 || rows.len() < 40 {
                let mut values = Vec::new();
                for field in 0..4 {
                    let value = self.value(field, &rows);
                    values.extend(value.map(|value| (self.fixture.fields[field], value)));
                }
                let (row, added) = Database::add_row(values);
                edit.0.extend(added.0);
                if !rows.is_empty() {
                    let after = self.numbers.of(&rows);
                    edit.0.extend(Database::move_row(row, Some(after)).0);
                }
                rows.push(row);
                continue;
            }
            let row = self.numbers.of(&rows);
            let change = match what {
                3 => {
                    rows.retain(|held| *held != row);
                    Database::remove_row(row)
                }
                4 | 5 => {
                    let after = self.numbers.of(&rows);
                    Database::move_row(row, (after != row).then_some(after))
                }
                _ => self.set_cell(&rows),
            };
            edit.0.extend(change.0);
        }
        let step = self.apply(&edit);
        self.steps.extend(step);
    }

    fn apply(&mut self, edit: &Edit) -> Option<<DatabaseContent as Undo>::Step> {
        let database = Some(self.fixture.database);
        let store = self.fixture.harness.store();
        let step = store.content::<DatabaseContent>(database).step(edit);
        store.edit::<DatabaseContent>(database, edit);
        step
    }

    fn undo(&mut self) {
        let Some(step) = self.steps.pop() else {
            return;
        };
        let database = Some(self.fixture.database);
        let held = self.fixture.harness.content::<DatabaseContent>(database);
        for edit in held.revert(&step) {
            self.apply(&edit);
        }
    }

    fn edit_options(&mut self) {
        let status = self.fixture.fields[2];
        let options = self.options();
        let what = self.numbers.below(4);
        let edit = match options.is_empty() || what == 0 {
            true => DatabaseSchema::add_enum_option(status, self.numbers.of(&WORDS)).1,
            false => {
                let option = self.numbers.of(&options);
                match what {
                    1 => DatabaseSchema::rename_enum_option(option, self.numbers.of(&WORDS)),
                    2 => {
                        let after = self.numbers.of(&options);
                        let after = (after != option).then_some(after);
                        DatabaseSchema::move_enum_option(status, option, after)
                    }
                    _ => DatabaseSchema::remove_enum_option(option),
                }
            }
        };
        let schema = Some(self.fixture.schema);
        let store = self.fixture.harness.store();
        store.edit::<DatabaseSchemaContent>(schema, &edit);
    }

    fn sort_by(&mut self, field: usize) {
        let direction = match self.numbers.below(2) {
            0 => SortDirection::Ascending,
            _ => SortDirection::Descending,
        };
        let field = self.fixture.fields.get(field).copied();
        self.fixture.sort_by(field, direction);
    }

    fn edit_view(&mut self) {
        let field = self.numbers.below(5);
        let what = self.numbers.below(8);
        if what == 0 || what > 5 {
            return self.sort_by(field);
        }
        let field = self.fixture.fields.get(field).copied().map(ColumnRef::from);
        let edit = match what {
            1 => DatabaseView::set_group_by(field),
            2 => DatabaseView::set_show_empty_groups(self.numbers.below(2) == 0),
            3 => DatabaseView::set_kind(match self.numbers.below(3) {
                0 => DatabaseViewKind::Spreadsheet,
                1 => DatabaseViewKind::List,
                _ => DatabaseViewKind::Kanban,
            }),
            _ => match self.fixture.view_state().filters.iter().next() {
                Some(filter) => DatabaseView::remove_filter(filter.id),
                None => {
                    let Some(field) = field else { return };
                    let condition = match self.numbers.below(3) {
                        0 => FilterCondition::IsSet,
                        1 => FilterCondition::IsEmpty,
                        _ => FilterCondition::Contains,
                    };
                    let value = Wanted::Value(DatabaseValue::String("a".into()));
                    DatabaseView::add_filter(field, condition, [value]).1
                }
            },
        };
        let store = self.fixture.harness.store();
        store.edit::<DatabaseViewContent>(None, &edit);
    }

    fn step(&mut self) {
        // Not unsorted, filtered or searched for long, which leave little to compare.
        if self.numbers.below(4) == 0 {
            let view = self.fixture.view_state();
            if view.sorts.is_empty() {
                self.sort_by(1);
            }
            let store = self.fixture.harness.store();
            for filter in view.filters.iter() {
                store.edit::<DatabaseViewContent>(None, &DatabaseView::remove_filter(filter.id));
            }
            self.fixture.data().set_search(String::new());
        }
        match self.numbers.below(12) {
            0..5 => self.edit_cells(),
            5 => {
                let count = 1 + self.numbers.below(3);
                self.edit_rows(count);
            }
            6 => {
                let count = 56 + self.numbers.below(16);
                self.edit_rows(count);
            }
            7 | 8 => self.undo(),
            9 => self.edit_options(),
            10 => {
                let search = self.numbers.of(&["", "", "", "a"]);
                self.fixture.data().set_search(search.into());
            }
            _ => self.edit_view(),
        }
    }
}

#[test]
fn a_view_kept_through_random_edits_is_as_one_made_anew() {
    for seed in 0..3 {
        let mut edited = Edited::new(seed);
        let mut arranged = 0;
        for round in 0..30 {
            // At times two before a flush, as a frame that hears of both.
            for _ in 0..1 + edited.numbers.below(2) {
                edited.step();
            }
            edited.fixture.settle();
            let kept = edited.fixture.data();
            let scope = RootScope::new().into_scope();
            let anew = scope.run(|| ViewData::new(kept.editor()));
            anew.set_search(kept.search.get_untracked());
            edited.fixture.settle();
            let groups = kept.groups.get_untracked();
            assert_eq!(
                groups,
                anew.groups.get_untracked(),
                "seed {seed}, round {round}"
            );
            let shown: usize = groups.iter().map(|group| group.rows.len()).sum();
            arranged += usize::from(kept.sort.get_untracked().is_some() && shown > 20);
        }
        assert!(
            arranged > 5,
            "seed {seed} showed over 20 rows sorted in only {arranged} rounds, and has {} rows",
            edited.fixture.order().len()
        );
    }
}
