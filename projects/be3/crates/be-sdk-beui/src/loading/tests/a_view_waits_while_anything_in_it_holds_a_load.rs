use super::*;

#[test]
fn a_view_waits_while_anything_in_it_holds_a_load() {
    let view = Scope::new();
    let loads = Loads::default();
    let (first, second) = view.run(|| {
        provide_context(loads.clone());
        let held = || {
            let scope = Scope::detached();
            scope.run(Loads::hold);
            scope
        };
        (held(), held())
    });
    assert!(loads.loading(), "a view holding loads says it is loading");
    drop(first);
    assert!(loads.loading(), "one load still holds it");
    drop(second);
    assert!(!loads.loading(), "a view no load holds is done");
    // Only a preview waits for its children's pictures.
    for (loads, waits) in [(Loads::default(), false), (Loads::of_preview(), true)] {
        let view = Scope::new();
        view.run(|| {
            provide_context(loads.clone());
            hold_picture_while(|| true);
        });
        assert_eq!(loads.loading(), waits);
    }
    // Outside any view that counts, holding a load counts nowhere.
    Scope::new().run(Loads::hold);
}
