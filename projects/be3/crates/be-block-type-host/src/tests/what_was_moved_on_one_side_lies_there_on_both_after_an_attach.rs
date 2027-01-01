use fleet::attaching::*;

use super::*;
use crate::attach::{Arrives, Lies};

/// Since a detach files were moved and deleted on each side: each move and each deletion is made on
/// the other too, what both moved goes where it is here, and attached again nothing is left.
#[test]
fn what_was_moved_on_one_side_lies_there_on_both_after_an_attach() {
    let mut device = Attaching::new();
    let [here, there, both, filed, gone, gone_there, work, home] =
        device.elsewhere(async |online| {
            make_own(online).await;
            let work = workspace(online, "Work").await;
            let home = workspace(online, "Home").await;
            let inside = BlockParent::Block(work);
            let here = text(online, "moved here", inside).await;
            let there = text(online, "moved there", inside).await;
            let both = text(online, "moved in both", inside).await;
            let gone = text(online, "deleted here", inside).await;
            let gone_there = text(online, "deleted there", inside).await;
            list(online, work, &[here, there, both, gone, gone_there]).await;
            let mine = BlockParent::Block(my_files(online));
            let filed = text(online, "filed from mine", mine).await;
            let kept = text(online, "deleted from mine", mine).await;
            list(online, my_files(online), &[filed, kept]).await;
            [here, there, both, filed, gone, gone_there, work, home]
        });
    let detached = device.run(async |accounts| {
        let detached = accounts.detach().await.expect("the server answers");
        assert!(detached.is_ok());
        let local = &accounts.local;
        let into = |parent| BlockParent::Block(parent);
        for (block, parent) in [
            (here, into(home)),
            (both, into(my_files(local))),
            (filed, into(home)),
        ] {
            local.set_parent(block, parent).await.expect("it moves");
        }
        list(local, work, &[there, gone_there]).await;
        list(local, home, &[here, filed]).await;
        list(local, my_files(local), &[both]).await;
    });
    detached.expect("the network carries it");
    device.elsewhere(async |online| {
        for block in [there, both] {
            let moved = online.set_parent(block, BlockParent::Block(home)).await;
            moved.expect("it moves");
        }
        list(online, work, &[here, gone]).await;
        list(online, home, &[there, both]).await;
    });
    let told = device.run(async |accounts| {
        let survey = accounts.survey().await;
        let apart: Vec<_> = (survey.apart.iter())
            .map(|apart| (apart.name.clone().unwrap_or_default(), apart.lies))
            .collect();
        let told = rows(&survey);
        let attached = accounts.attach_as(&survey.rows).await;
        attached.expect("it is attached");
        // Nothing goes twice, whether it was sent yet or not.
        assert_eq!(rows(&accounts.survey().await), []);
        accounts.send().await;
        assert_eq!(rows(&accounts.survey().await), []);
        (told, apart, my_files(&accounts.online))
    });
    let (told, mut apart, mine) = told.expect("the network carries all");
    let moved = |to| Arrives::Moved {
        to: BlockParent::Block(to),
    };
    assert_eq!(
        told,
        [
            row("Home", Arrives::Changed, 1),
            row("Work", Arrives::Changed, 1),
            row("deleted from mine", Arrives::Deleted, 1),
            row("deleted here", Arrives::Deleted, 1),
            row("filed from mine", moved(home), 1),
            row("moved here", moved(home), 1),
            row("moved in both", moved(mine), 1),
        ]
    );
    apart.sort();
    assert_eq!(
        apart,
        [
            ("deleted there".to_owned(), Lies::TrashedThere),
            ("moved there".to_owned(), Lies::Elsewhere),
        ]
    );
    assert_eq!(
        device.elsewhere(files),
        [
            "Deleted/deleted from mine: deleted from mine",
            "Deleted/deleted here: deleted here",
            "Deleted/deleted there: deleted there",
            "Home",
            "Home/filed from mine: filed from mine",
            "Home/moved here: moved here",
            "Home/moved there: moved there",
            "My files",
            "My files/deleted from mine: deleted from mine (in the trash)",
            "My files/moved in both: moved in both",
            "Unfiled",
            "Work",
            "Work/deleted here: deleted here (in the trash)",
            "Work/deleted there: deleted there (in the trash)",
        ]
    );
}
