use super::*;

use be_block_content::be_block_model::Anchor;
use be_type_checklist::ChecklistItem;

#[test]
fn a_snapshot_carries_where_removed_items_were() {
    let host = Host::default();
    let mut content = ChecklistContent::default();
    let mut removed = ObjectId::ROOT;
    for text in ["milk", "eggs", "bread"] {
        let (id, add) = Checklist::add(text);
        if text == "eggs" {
            removed = id;
        }
        content.apply(&add);
    }
    content.apply(&Checklist::remove(removed));
    host.set_block_content(HostContent::of(&content));
    let projection = LiveContent::<ChecklistContent>::new(host.clone(), None, uuid::Uuid::nil());
    projection.pump();
    let (_, insert) = Checklist::ITEMS.insert(
        ObjectId::ROOT,
        Anchor::After(removed),
        &ChecklistItem {
            text: "flour".into(),
            done: false,
        },
    );

    host.push_content_operations(vec![arrived(
        ChecklistContent::encode_operation(&insert.into()),
        false,
    )]);
    projection.pump();

    let texts = projection
        .read(|content| {
            content
                .root()
                .items
                .iter()
                .map(|item| item.text.clone())
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    assert_eq!(texts, ["milk", "flour", "bread"]);
}
