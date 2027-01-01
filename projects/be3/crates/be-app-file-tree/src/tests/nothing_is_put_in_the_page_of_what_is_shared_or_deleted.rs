use super::*;

#[test]
fn nothing_is_put_in_the_page_of_what_is_shared_or_deleted() {
    for (section, painting) in [
        (FilesSection::Shared, "shared_with_me_as_a_page"),
        (FilesSection::Deleted, "recently_deleted_as_a_page"),
    ] {
        let [plan, notes] = [(5, "Plan"), (7, "Notes")].map(|(id, name)| {
            let mut block = named_block(id, PLAIN, Uuid::from_u128(6), name);
            block.author = Some(Uuid::from_u128(9));
            match section {
                FilesSection::Deleted => block.deleted = true,
                _ => block.access = AccessLevel::View,
            }
            block
        });
        let ids = [plan.id, notes.id];
        let mut page = section_page(section, vec![plan, notes], false);
        let top = |page: &Fixture, id: Uuid| page.row(id).top();
        assert!(top(&page, ids[1]) < top(&page, ids[0]), "newest first");
        page.sort_by("kind");
        page.sort_by("name");
        assert!(top(&page, ids[1]) < top(&page, ids[0]), "Notes, then Plan");
        page.sort_by("created");
        let offered = page.test.menu_ids();
        for not in [
            "file-tree.new",
            "file-tree.sort.block-order",
            "file-tree.container.rename",
            "file-tree.container.share",
            "file-tree.container.delete",
        ] {
            assert!(!offered.iter().any(|id| id == not), "{not} in {section:?}");
        }
        page.test.snapshot(painting);

        let beneath = page.row(ids[0]).center() + Vec2::new(0.0, 140.0);
        let carried = Uuid::from_u128(11);
        for action in [DropAction::Move, DropAction::Copy, DropAction::Reference] {
            assert!(!page.arrive_from(carried, None, beneath, false, action));
        }
        page.show_as("large-icons");
        assert!(page.test.shown(&format!("file-tree.{}.row", ids[0])));
        if section == FilesSection::Deleted {
            page.choose(ids[0], "Restore");
            let asked = page.asked();
            assert!(
                matches!(&asked[..], [(id, BlockCommand::Restore { .. })] if *id == ids[0]),
                "{asked:?}"
            );
        }
    }
}
