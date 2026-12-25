use super::*;
use crate::primitives::Frame;
use crate::reactive::*;
use crate::styled::{Detent, ModalSheet};
use crate::unstyled::{
    ScrollHandle, Sheet, SheetContent, SheetGrip, SheetGripHandle, SheetPanel, SheetRoom,
};

#[test]
fn a_modal_sheets_room_is_less_its_own_grip_not_one_of_a_sheet_inside_it() {
    let _root = crate::reactive::RootScope::new();
    let nested = create_signal(false);
    let made = StoredCell::new(None::<SheetRoom>);
    let document = build_node(move || {
        let room = SheetRoom::new();
        made.set(Some(room));
        view! {
            <ModalSheet open=true detent=Detent::Full room={room}>||
                <Frame height=300.0>
                    <List spacing=0.0>
                        <Show value={nested}>
                            <Sheet extent=200.0 rest=1.0 stops={vec![1.0]}>|_: ScrollHandle|
                                <SheetPanel>
                                    <List spacing=0.0>
                                        <SheetGrip>|_: SheetGripHandle|
                                            <Frame height=90.0 />
                                        </SheetGrip>
                                        <SheetContent>
                                            <Frame height=50.0 />
                                        </SheetContent>
                                    </List>
                                </SheetPanel>
                            </Sheet>
                        </Show>
                    </List>
                </Frame>
            </ModalSheet>
        }
    });
    let mut harness = Harness::sized(document, Vec2::new(400.0, 800.0));
    harness.settle();
    let room = made.get().expect("it is built");
    let alone = room.at(1.0);
    assert!(alone < 800.0);
    with_installed(harness.document_mut(), |_| nested.set(true));
    harness.settle();
    assert_eq!(room.at(1.0), alone);
}
