use be_sdk_beui::BlockParent;
use be_sdk_test::HostCall;

use super::*;

#[test]
fn a_template_copied_with_no_place_is_made_in_unfiled() {
    let (mut fixture, _) = editor();
    let template = keep_a_template(&mut fixture);

    let mut fixture = picking(&fixture, filter(), BlockParent::Unfiled);
    fixture.settle();
    fixture.test.take_requests();
    more_kinds(&mut fixture);
    fixture.test.click(format!("picker.kind.{template}"));
    fixture.settle();
    let copied = fixture
        .test
        .take_requests()
        .into_iter()
        .find_map(|call| match call {
            HostCall::CopyBlocks { parent, .. } => Some(parent),
            _ => None,
        })
        .expect("choosing a template asks the host to copy it");
    assert_eq!(
        copied,
        BlockParent::Unfiled,
        "a template copied with no place chosen goes to Unfiled"
    );
}
