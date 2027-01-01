use be_block_graph::Access;
use fleet::attaching::*;

use super::*;
use crate::attach::{Arrives, NotAttached, Shared};

/// A file that is there under another account is told apart by what this account may do with it,
/// and nothing goes while there is one it may not edit, or no room.
#[test]
fn another_accounts_file_stops_an_attach_and_a_shared_one_is_named() {
    let mut device = Attaching::new();
    let bob = device.another("Bob");
    let [hidden, viewed, edited] = [(); 3].map(|()| Uuid::now_v7());
    let account = device.elsewhere(async |online| {
        for (block, name) in [(hidden, "hidden"), (viewed, "viewed"), (edited, "edited")] {
            text_as(&bob, block, name, BlockParent::Root).await;
        }
        befriend(&bob, online).await;
        for (block, access) in [(viewed, Access::View), (edited, Access::Edit)] {
            let identity = online.keys().identity().identity();
            let shared = bob.share(block, online.account(), access, &identity);
            shared.await.expect("it is shared");
        }
        online.account()
    });
    let bobs = Some(bob.account());
    assert_ne!(Some(account), bobs);
    let attached = device.run(async |accounts| {
        let local = &accounts.local;
        text_as(local, edited, "edited", BlockParent::Root).await;
        let own = text(local, "own", BlockParent::Root).await;
        let mut survey = accounts.survey().await;
        assert_eq!(
            rows(&survey),
            [
                row("edited", Arrives::Changed, 1),
                row("own", Arrives::Workspace, 1),
            ]
        );
        let shared = Shared {
            block: edited,
            name: Some("edited".to_owned()),
            owner: bobs,
        };
        let told = survey.rows.iter().find(|row| row.block == Some(edited));
        assert_eq!(told.expect("it is told").shared, Some(shared));
        survey.room = Some(3);
        assert!(survey.lacks() > 0 && survey.stopped());

        let local = &accounts.local;
        text_as(local, viewed, "viewed", BlockParent::Root).await;
        text_as(local, hidden, "hidden", BlockParent::Root).await;
        let refused = accounts.attach_as(&survey.rows).await;
        assert!(matches!(refused, Err(NotAttached::Changed)), "{refused:?}");
        let survey = accounts.survey().await;
        let told = rows(&survey);
        for another in [
            row("viewed", Arrives::Another { of: bobs }, 1),
            row("hidden", Arrives::Another { of: None }, 1),
        ] {
            assert!(told.contains(&another), "{told:?}");
        }
        let refused = accounts.attach_as(&survey.rows).await;
        assert!(matches!(refused, Err(NotAttached::Stopped)), "{refused:?}");
        assert_eq!(accounts.online.outbox_front(9), []);
        own
    });
    let own = attached.expect("the network carries all");
    device.elsewhere(async |online| {
        assert_eq!(online.ids_taken(&[own, hidden]).await.unwrap(), [hidden]);
    });
}
