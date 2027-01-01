use super::*;
use be_sdk_beui::be_block_content::{BlockContent as _, NAME};
use be_sdk_beui::{BlockInfo, BlockParent, NamedBlock, Search, SearchResults};

const COSTS: Uuid = Uuid::from_u128(0xdb_1003);

/// A table that a formula names for the first time is not there as it is typed: the cell is set
/// once it is.
#[test]
fn a_formula_reads_another_table() {
    let (mut harness, fields) = table(&[("Sum", DatabaseFieldType::Number)]);
    harness.click(cell(0, fields[0]));
    harness.type_text("=sum(Costs.Each)");
    harness.key(Key::Enter, Modifiers::NONE);
    harness.run();
    assert_eq!(said(&harness), "");

    let mut costs = DatabaseContent::default();
    let (each, edit) = Database::add_field("Each", DatabaseFieldType::Number);
    costs.apply(&edit);
    for (row, number) in [2.0, 5.0].into_iter().enumerate() {
        let number = Some(DatabaseValue::Number(number).into());
        let edit = Database::set_cell(&costs, Made::default(), row, each, number);
        costs.apply(&edit);
    }
    harness.hold(Some(COSTS), costs);
    let mut info = BlockInfo::new(COSTS, DatabaseContent::CONTENT_TYPE, BlockParent::Root);
    info.metadata.insert(&NAME, &"Costs".to_owned());
    harness.store().add_block(info);
    let found = NamedBlock {
        block_id: COSTS,
        block_type: DatabaseContent::CONTENT_TYPE,
        name: "Costs".into(),
        parent: None,
        folders: Vec::new(),
        can_edit: true,
    };
    let search = Search {
        text: "Costs".into(),
        types: vec![DatabaseContent::CONTENT_TYPE],
        most: 20,
        ..Search::default()
    };
    let results = SearchResults {
        names: vec![found],
        ..SearchResults::default()
    };
    harness.host().set_search(search, results);
    harness.run();
    assert_eq!(shown(&mut harness, &fields, 1), "7");

    let costs = harness.content::<DatabaseContent>(Some(COSTS));
    let number = Some(DatabaseValue::Number(10.0).into());
    let edit = Database::set_cell(&costs, Made::default(), 0, each, number);
    harness.edit::<DatabaseContent>(Some(COSTS), &edit);
    harness.run();
    assert_eq!(harness.accessible_description(&cell(0, fields[0])), None);
    assert_eq!(shown(&mut harness, &fields, 1), "15");
}
