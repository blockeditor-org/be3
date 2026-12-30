use super::*;

#[test]
fn a_new_one_is_made_of_the_files_its_type_reads() {
    assert_eq!(
        be_sdk_test::files_made_of::<GameModuleRoot>(),
        crate::game_module::root::filter()
    );
}
