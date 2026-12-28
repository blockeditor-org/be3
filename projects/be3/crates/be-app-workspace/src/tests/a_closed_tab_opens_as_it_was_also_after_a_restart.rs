use super::*;

/// Where each block shown is.
fn lay(fixture: &Fixture) -> Vec<(Uuid, Rect)> {
    let children = fixture.test.children();
    let blocks = children.iter().filter_map(|placement| {
        let block = Uuid::from_bytes(placement.content.block_id()?);
        Some((block, placement.rect))
    });
    let mut lay: Vec<_> = blocks.collect();
    lay.sort_by_key(|(block, _)| *block);
    lay
}

/// A link in the minutes opened the budget in their tab, where it was split off to their right.
#[test]
fn a_closed_tab_opens_as_it_was_also_after_a_restart() {
    let (mut fixture, _) = profiled_sized(Some(WIDE), None);
    let places = places(&mut fixture);
    show(&mut fixture, places.minutes, None);
    follow(&mut fixture, places.minutes, places.budget);
    let edge = be_sdk_beui::beui::Pos2::new(WIDE.x - 10.0, WIDE.y / 2.0);
    fixture.drag_text("Budget", edge);
    let was = lay(&fixture);
    assert_eq!(was.len(), 2, "both are shown beside each other");
    let views = [places.minutes, places.budget].map(|block| view_of(&mut fixture, block));

    close_tab(&mut fixture, "2");
    assert!(lay(&fixture).is_empty(), "its tab closes with both");
    assert_eq!(recent(&mut fixture), [vec![places.budget, places.minutes]]);

    let kept = fixture.test.kept_view(None);
    let (mut restarted, _) = open_editor(Some(WIDE), Some(kept));
    self::places(&mut restarted);
    restarted.settle();
    for fixture in [&mut fixture, &mut restarted] {
        fixture.host.show_block(be_sdk_beui::ShowRequest {
            block_id: views[0],
            block_type: be_sdk_beui::be_block_content::VIEW_TYPE,
            via: Some(SESSION),
            editor: None,
            from: None,
        });
        fixture.settle();
        fixture.test.settle();
        assert_eq!(lay(fixture), was);
        assert_eq!(
            [places.minutes, places.budget].map(|block| view_of(fixture, block)),
            views,
            "with their views, which hold where each was scrolled to"
        );
    }
}
