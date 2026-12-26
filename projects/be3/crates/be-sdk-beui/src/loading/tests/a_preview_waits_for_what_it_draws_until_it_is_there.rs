use super::*;

#[test]
fn a_preview_waits_for_what_it_draws_until_it_is_there() {
    let test = Scope::new();
    for (loads, waits) in [(Loads::default(), false), (Loads::of_preview(), true)] {
        let arrived = test.run(|| create_signal(false));
        let view = Scope::new();
        view.run(|| {
            provide_context(loads.clone());
            hold_picture_while(move || !arrived.get());
        });
        flush();
        assert_eq!(loads.loading(), waits, "only a preview's picture waits");
        arrived.set(true);
        flush();
        assert!(!loads.loading(), "what it draws came");
        arrived.set(false);
        flush();
        assert_eq!(loads.loading(), waits);
        drop(view);
        assert!(!loads.loading(), "a view that is gone waits for nothing");
    }
}
