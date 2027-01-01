use super::*;

/// Everything that is added shows by group with its count and size, and what stays or lies elsewhere
/// is told of. The groups that say what the person has to know of are open.
#[test]
fn what_attaching_adds_is_told_by_group() {
    let mb = 1_000_000;
    let rows = vec![
        AttachedRow {
            there: Some(There::SameName),
            ..row("Garden", Arrives::Workspace, 214, 96 * mb)
        },
        AttachedRow {
            there: Some(There::In(Some("Work".to_owned()))),
            ..row("Minutes", Arrives::Added, 1, 4_000)
        },
        row("My files", Arrives::MyFiles, 38, 12 * mb),
        row("Recipes", Arrives::Changed, 1, 40_000),
        row("Budget", Arrives::Changed, 1, 9_000),
        AttachedRow {
            shared: Some(SharedIn {
                name: Some("Holiday".to_owned()),
                by: SharedBy::Contact("Robin".to_owned()),
            }),
            ..row("Packing list", Arrives::Added, 1, 2_000)
        },
        AttachedRow {
            shared: Some(SharedIn {
                name: None,
                by: SharedBy::You,
            }),
            ..row("Holiday plans", Arrives::Changed, 1, 22_000)
        },
        row("Scan 2019", Arrives::Stays(NotCarried::Damaged), 1, 0),
        row("Drawing", Arrives::Stays(NotCarried::Newer), 1, 0),
        row("Rent", Arrives::Stays(NotCarried::Forged), 1, 0),
        row("Diary", Arrives::Stays(NotCarried::SetAside), 1, 0),
        AttachedRow {
            there: Some(There::In(Some("Work".to_owned()))),
            ..row("Agenda", Arrives::Moved, 1, 0)
        },
        row("Guest list", Arrives::Back, 1, 5_000),
        row("Old list", Arrives::Deleted, 1, 3_000),
    ];
    let apart = vec![ApartRow {
        name: Some("Receipts".to_owned()),
        lies: Lies::TrashedThere,
    }];
    let compared = Compared {
        rows,
        apart,
        lacks: 0,
    };
    let looks = [
        ("light", Theme::LIGHT),
        ("dark", Theme::DARK),
        ("e_paper", Theme::EPAPER),
    ];
    let page = attach_page(from_laptop(Comparing::Done(compared)), 0, Vec::new());
    paintings_in("what_attaching_adds_is_told_by_group", &looks, page);
}
