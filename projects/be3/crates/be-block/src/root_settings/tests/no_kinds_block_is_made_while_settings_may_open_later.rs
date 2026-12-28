use super::*;

/// A settings block that may open later may name a kind's block that the one that opens doesn't:
/// none is made till then. One gone for good is not waited for.
#[test]
fn no_kinds_block_is_made_while_settings_may_open_later() {
    let made = |unopened| {
        let [first, second] = [1, 2].map(Uuid::from_u128);
        let held = vec![
            (first, Err(unopened)),
            (second, Ok(Some(Settings::default()))),
        ];
        let graph = Several(RefCell::new(held));
        let mut setting = RootSetting::<crate::DisplaySettingsContent>::default();
        let block = setting.ensure(&graph, Uuid::from_u128(3));
        assert_eq!(block.is_some(), graph.0.borrow().len() == 3);
        block.is_some()
    };
    assert!(!made(Unopened::ForNow));
    assert!(made(Unopened::ForGood));
}
