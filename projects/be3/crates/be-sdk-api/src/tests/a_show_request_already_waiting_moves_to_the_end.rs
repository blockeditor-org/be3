use uuid::Uuid;
use crate::blocks::{OpenRequest, ShowBlock, ShowRequest};

fn shown(block: u8) -> ShowRequest {
    ShowRequest::Block(ShowBlock {
        open: OpenRequest {
            block_id: Uuid::from_bytes([block; 16]),
            block_type: Uuid::nil(),
            via: None,
            editor: None,
            at: None,
            keyboard: false,
        },
        from: None,
    })
}

#[test]
fn a_show_request_already_waiting_moves_to_the_end() {
    let mut waiting = Vec::new();
    for request in [shown(1), shown(2), shown(1), shown(1)] {
        ShowRequest::queue(&mut waiting, request);
    }
    assert_eq!(waiting, [shown(2), shown(1)]);
}
