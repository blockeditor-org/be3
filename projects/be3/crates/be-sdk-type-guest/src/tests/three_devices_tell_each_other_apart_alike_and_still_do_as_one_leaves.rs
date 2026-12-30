use super::*;

const LOOKING: Uuid = Uuid::from_u128(0xc0);

/// The seat `device` tells each of the others by.
fn seats(sim: &Sim<CounterContent>, device: usize) -> BTreeMap<ClientId, u32> {
    let peers = sim.editors[&(device, 1)].presence().iter();
    peers.map(|peer| (peer.client, peer.seat)).collect()
}

#[test]
fn three_devices_tell_each_other_apart_alike_and_still_do_as_one_leaves() {
    let mut sim = Sim::<CounterContent>::new(3, counter_module);
    for device in 0..3 {
        sim.open(device);
        sim.attach(device, 1, true);
        sim.send_from_editor(
            device,
            1,
            FromEditor::ShowPresence {
                kind: LOOKING,
                value: Some(Vec::new()),
            },
        );
        sim.settle();
    }
    let clients: Vec<ClientId> = sim.devices.iter().map(|device| device.client).collect();
    let all: BTreeMap<ClientId, u32> = clients.iter().copied().zip(0..).collect();
    for device in 0..3 {
        let mut others = all.clone();
        others.remove(&clients[device]);
        assert_eq!(seats(&sim, device), others, "to device {device}");
    }

    sim.crash(0);
    assert_eq!(seats(&sim, 1), BTreeMap::from([(clients[2], 2)]));
    assert_eq!(seats(&sim, 2), BTreeMap::from([(clients[1], 1)]));
}
