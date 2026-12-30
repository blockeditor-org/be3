use super::*;

#[test]
fn only_a_type_that_is_not_frozen_and_that_a_template_makes_is_early() {
    let [frozen, made, settings] = [1, 2, 3].map(Uuid::from_u128);
    let entry = |frozen| BlockTypeEntry {
        display_name: String::new(),
        color: None,
        icon: None,
        children: ChildOperations::default(),
        press: Press::default(),
        plain_file: false,
        frozen,
    };
    let template = |block_type| TemplateEntry {
        color: None,
        editor: Uuid::from_u128(10),
        template: "main".to_owned(),
        block_type,
        name: String::new(),
        icon: None,
        category: TemplateCategory::default(),
        dialog: false,
    };
    let types = [(frozen, true), (made, false), (settings, false)];
    let catalog = BlockCatalog::new(types.map(|(id, frozen)| (id, entry(frozen))))
        .with_templates([frozen, made].map(template));
    let early = [frozen, made, settings].map(|block_type| catalog.early(block_type));
    assert_eq!(early, [false, true, false]);
}
