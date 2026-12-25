use super::*;

/// No one copy carries what two frames showed.
#[test]
fn a_move_meeting_other_damage_is_painted_where_it_landed() {
    let strip = Region::from(Rect::from_min_size(Pos2::new(0.0, 20.0), vec2(40.0, 10.0)));
    let from = Rect::from_min_size(Pos2::new(0.0, 10.0), vec2(40.0, 20.0));
    let moved = Damage::Moved {
        region: strip,
        from,
        by: vec2(0.0, -10.0),
    };
    let landed = strip.union(from.translate(vec2(0.0, -10.0)).into());

    assert_eq!(moved.union(None), moved);
    assert_eq!(
        moved.union(Some(Damage::Region(strip))),
        Damage::Region(landed)
    );
    assert_eq!(Damage::Everything.union(Some(moved)), Damage::Everything);
}
