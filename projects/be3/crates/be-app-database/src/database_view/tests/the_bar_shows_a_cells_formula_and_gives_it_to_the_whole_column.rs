use super::*;
use be_sdk_beui::beui::Modifiers;

fn press(fixture: &mut Fixture, id: &str) {
    fixture.harness.click(id);
    fixture.settle();
}

fn said(fixture: &mut Fixture, field: Uuid) -> [String; 2] {
    [0, 1].map(|line| {
        fixture
            .harness
            .label(&format!("database-view.cell.{line}.{field}"))
    })
}

#[test]
fn the_bar_shows_a_cells_formula_and_gives_it_to_the_whole_column() {
    let kinds = ["Each", "Seats", "Cost"].map(|name| (name, DatabaseFieldType::Number));
    let mut fixture = editor(&kinds);
    let [each, seats, cost] = fixture.fields[..] else {
        unreachable!("there are three");
    };
    for (row, [price, count]) in [[20.0, 3.0], [35.0, 2.0]].into_iter().enumerate() {
        fixture.set(row, each, DatabaseValue::Number(price));
        fixture.set(row, seats, DatabaseValue::Number(count));
    }
    fixture.settle();

    press(&mut fixture, &format!("database-view.cell.0.{cost}"));
    press(&mut fixture, "database-view.formula.start");
    press(&mut fixture, &format!("database-view.cell.0.{each}"));
    fixture.harness.type_text("*");
    fixture.settle();
    press(&mut fixture, &format!("database-view.cell.0.{seats}"));
    assert_eq!(
        fixture.harness.label("database-view.formula"),
        "=Each*Seats"
    );
    fixture.harness.key(Key::Enter, Modifiers::NONE);
    fixture.settle();
    assert_eq!(said(&mut fixture, cost), ["60", ""]);

    fixture.harness.advance(Duration::from_secs(1));
    press(&mut fixture, &format!("database-view.cell.0.{cost}"));
    fixture.harness.snapshot_looks("a_formula_in_the_bar");
    press(&mut fixture, "database-view.cell-editor.whole-column");
    assert_eq!(said(&mut fixture, cost), ["60", "70"]);
    assert!(
        !fixture
            .harness
            .shown("database-view.cell-editor.whole-column")
    );

    // A press on it goes on typing it in the cell.
    press(&mut fixture, "database-view.formula");
    fixture.harness.type_text("/0");
    fixture.harness.key(Key::Enter, Modifiers::NONE);
    fixture.settle();
    assert_eq!(
        fixture.harness.label("database-view.formula.wrong"),
        "It divides by zero."
    );

    // A word that only begins a name is wrong once nobody types it.
    press(&mut fixture, "database-view.formula");
    fixture.harness.key(Key::A, Modifiers::CTRL);
    fixture.harness.type_text("=Seat");
    fixture.harness.key(Key::Enter, Modifiers::NONE);
    fixture.settle();
    fixture.harness.advance(Duration::from_secs(1));
    press(&mut fixture, &format!("database-view.cell.0.{cost}"));
    let wrong = fixture.harness.label("database-view.formula.wrong");
    assert!(wrong.contains("Seat"), "{wrong}");
}
