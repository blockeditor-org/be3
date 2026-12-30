use super::*;

#[test]
fn removing_a_holder_someone_put_something_in_meanwhile_is_refused() {
    let (plane, [tray, chest, cup]) = plane();
    let filled = after(&plane, [carried(chest, tray, 1)]);
    let removal = filled.removal(tray, &[]);

    let onto = after(&filled, [carried(cup, tray, 2), removal.clone()]);
    let deep = after(&filled, [carried(cup, chest, 2), removal.clone()]);
    let out = after(
        &filled,
        [carried(chest, ObjectId::ROOT, 7), removal.clone()],
    );
    let alone = after(&filled, [removal]);

    assert_eq!(shown(&onto), "tray@100[box@1 cup@2]");
    assert_eq!(shown(&deep), "tray@100[box@1[cup@2]]");
    assert_eq!(shown(&out), "cup@5 box@7");
    assert_eq!(shown(&alone), "cup@5");
}
