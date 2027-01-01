use fleet::attaching::*;

use super::*;
use crate::attach::{Arrives, Lies};

/// Of the files that were deleted there since a detach, those changed here come back to where they
/// lay, and so does what something new was made in; the others stay in the trash.
#[test]
fn what_was_deleted_there_comes_back_where_it_was_changed_here() {
    let mut device = Attaching::new();
    let [work, plan, left, mine, loose, old, in_old, other] = device.elsewhere(async |online| {
        make_own(online).await;
        let work = workspace(online, "Work").await;
        let plan = text(online, "plan", BlockParent::Block(work)).await;
        let left = text(online, "left", BlockParent::Block(work)).await;
        list(online, work, &[plan, left]).await;
        let mine = text(online, "mine", BlockParent::Block(my_files(online))).await;
        list(online, my_files(online), &[mine]).await;
        let loose = text(online, "loose", BlockParent::Block(unfiled(online))).await;
        let old = workspace(online, "Old").await;
        let in_old = text(online, "in old", BlockParent::Block(old)).await;
        list(online, old, &[in_old]).await;
        let other = workspace(online, "Other").await;
        let in_other = text(online, "in other", BlockParent::Block(other)).await;
        list(online, other, &[in_other]).await;
        [work, plan, left, mine, loose, old, in_old, other]
    });
    let detached = device.run(async |accounts| {
        let detached = accounts.detach().await.expect("the server answers");
        assert!(detached.is_ok());
        let local = &accounts.local;
        for block in [plan, mine, loose] {
            write(local, block, "changed here").await;
        }
        text(local, "new", BlockParent::Block(in_old)).await;
    });
    detached.expect("the network carries it");
    device.elsewhere(async |online| {
        list(online, work, &[]).await;
        list(online, my_files(online), &[]).await;
        for block in [loose, old, other] {
            let deleted = online.set_parent(block, BlockParent::Detached).await;
            deleted.expect("it is deleted");
        }
    });
    let told = device.run(async |accounts| {
        let survey = accounts.survey().await;
        let apart: Vec<_> = (survey.apart.iter())
            .map(|apart| (apart.block, apart.lies))
            .collect();
        let told = rows(&survey);
        let attached = accounts.attach_as(&survey.rows).await;
        attached.expect("it is attached");
        // Nothing goes twice, whether it was sent yet or not.
        assert_eq!(rows(&accounts.survey().await), []);
        accounts.send().await;
        assert_eq!(rows(&accounts.survey().await), []);
        let online = &accounts.online;
        (told, apart, [my_files(online), unfiled(online)])
    });
    let (told, mut apart, [files_there, unfiled_there]) = told.expect("the network carries all");
    let back = |to| Arrives::Back {
        to: BlockParent::Block(to),
    };
    assert_eq!(
        told,
        [
            row(
                "Old",
                Arrives::Back {
                    to: BlockParent::Root
                },
                1
            ),
            row("loose", back(unfiled_there), 1),
            row("mine", back(files_there), 1),
            row("new", Arrives::Added { inside: in_old }, 1),
            row("plan", back(work), 1),
        ]
    );
    apart.sort();
    let mut stay = [(left, Lies::TrashedThere), (other, Lies::TrashedThere)];
    stay.sort();
    assert_eq!(apart, stay);
    assert_eq!(
        device.elsewhere(files),
        [
            "Deleted/Other",
            "Deleted/Other/in other: in other",
            "Deleted/left: left",
            "My files",
            "My files/mine: changed here",
            "Old",
            "Old/in old/new: new",
            "Old/in old: in old",
            "Unfiled",
            "Unfiled/loose: changed here",
            "Work",
            "Work/left: left (in the trash)",
            "Work/plan: changed here",
        ]
    );
}
