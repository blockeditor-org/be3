use fleet::attaching::*;

use super::*;
use crate::attach::Arrives;

/// The files of a local account are another account's, as the device went on from that one. Handed
/// over, which goes on where it was stopped, they are only the one's who attaches: where each lies
/// here, with what was changed here, and in the trash what lay there. What they take counts as the
/// second one's space.
#[test]
fn what_another_account_hands_over_is_attached_where_it_lies_here() {
    let mut device = Attaching::new();
    let long: String = (0..20_000).map(|number| number.to_string()).collect();
    let [work, plan, filed, loose, trashed] = device.elsewhere(async |online| {
        make_own(online).await;
        let work = workspace(online, "Work").await;
        let plan = text(online, "plan", BlockParent::Block(work)).await;
        write(online, plan, &long).await;
        list(online, work, &[plan]).await;
        let trashed = text(online, "trashed", BlockParent::Root).await;
        let moved = online.set_parent(trashed, BlockParent::Detached).await;
        moved.expect("it is deleted");
        let filed = text(online, "filed", BlockParent::Block(my_files(online))).await;
        list(online, my_files(online), &[filed]).await;
        let loose = text(online, "loose", BlockParent::Block(unfiled(online))).await;
        [work, plan, filed, loose, trashed]
    });
    let detached = device.run(async |accounts| {
        let detached = accounts.detach().await.expect("the server answers");
        assert!(detached.is_ok());
        write(&accounts.local, plan, "another plan").await;
    });
    detached.expect("the network carries it");

    let first = device.switch("Second");
    let blocks = [work, plan, filed, loose, trashed];
    let half = long.len() as u64 / 4;
    let told = device.run(async |accounts| {
        let second = Arc::clone(&accounts.online);
        let another = |name| row(name, Arrives::Another { of: None }, 1);
        let survey = accounts.survey().await;
        let told = ["Work", "filed", "loose", "plan", "trashed"].map(another);
        assert_eq!(rows(&survey), told);

        let cards = [&card(&first, "First"), &card(&second, "Second")];
        let offered = first.hand_over(&second, cards, &blocks).await;
        let mut offered = offered.expect("they are offered");
        offered.sort();
        let mut tops = [work, filed, loose, trashed];
        tops.sort();
        assert_eq!(offered, tops, "what lies in one goes with it");
        // It stops once it took one, and again once that was moved.
        second.accept_ownership(work).await.expect("it is taken");
        second.accept_ownership(filed).await.expect("it is taken");
        let moved = second.set_parent(filed, BlockParent::Root).await;
        moved.expect("it moves");
        let held = async |peer: &Peer<MemoryStore>| {
            let storage = peer.storage().await.expect("the server answers");
            storage.held
        };
        assert!(held(&first).await > half && held(&second).await < half);
        for _ in 0..2 {
            let taken = second.take_over(first.account(), &offered).await;
            taken.expect("they are taken");
            accounts.unlist(&first, &offered).await;
        }
        assert!(held(&first).await < half && held(&second).await > half);

        let survey = accounts.survey().await;
        let told = rows(&survey);
        // The server has it sealed again, as the first account holds the key it was sealed under.
        accounts.attach().await;
        assert_eq!(rows(&accounts.survey().await), []);
        // What is made on it here goes on that one, or it would count beside it.
        write(&accounts.local, plan, "another plan yet").await;
        accounts.attach().await;
        assert_eq!(rows(&accounts.survey().await), []);
        let online = &accounts.online;
        (told, [my_files(online), unfiled(online)])
    });
    let (told, [files_there, unfiled_there]) = told.expect("the network carries all");
    let moved = |to| Arrives::Moved {
        to: BlockParent::Block(to),
    };
    assert_eq!(
        told,
        [
            row("filed", moved(files_there), 1),
            row("loose", moved(unfiled_there), 1),
            row("plan", Arrives::Changed, 1),
        ]
    );
    assert_eq!(
        device.elsewhere(files),
        [
            "Deleted/trashed: trashed",
            "My files",
            "My files/filed: filed",
            "Unfiled",
            "Unfiled/loose: loose",
            "Work",
            "Work/plan: another plan yet",
        ]
    );
    let left = device.beside(async {
        let known = first.known_summaries(&blocks).await;
        let known = known.expect("the server answers").into_iter();
        known.map(|known| known.id).collect::<Vec<_>>()
    });
    assert_eq!(
        left,
        Vec::<Uuid>::new(),
        "the first account has none of them any more"
    );
}
