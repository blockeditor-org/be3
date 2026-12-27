use super::*;

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct Measured {
    width: f64,
    height: f64,
}

impl Root for Measured {
    const CONTENT_TYPE: Uuid = Uuid::from_u128(0x6d65_6173_7572_6564_2d66_6978_7475_0001);
}

type MeasuredContent = Document<Measured>;

fn module() -> Module {
    Module::new(vec![Registration::of::<MeasuredContent>()])
}

fn sent(sim: &mut Sim<MeasuredContent>, editor: EditorId) -> Vec<u8> {
    let sent = sim.take_received(0, editor);
    let snapshots = sent.into_iter().filter_map(|message| match message {
        ToEditor::Snapshot(snapshot) => Some(snapshot.bytes),
        _ => None,
    });
    let [snapshot] = <[Vec<u8>; 1]>::try_from(snapshots.collect::<Vec<_>>())
        .expect("an editor is sent one snapshot");
    snapshot
}

fn opened() -> (Sim<MeasuredContent>, Vec<u8>, Vec<u8>) {
    let measured = |width, height| MeasuredContent::new(&Measured { width, height }).encode();
    // The two fields in the other order, which reads the same and which this build writes in the
    // order of their ids.
    let (wide, tall) = (measured(1.5, 0.0), measured(0.0, 2.5));
    let head = [wide[0], 2 * wide[1]];
    let stored = [&head, &tall[2..], &wide[2..]].concat();
    let anew = MeasuredContent::decode(&stored)
        .expect("this build reads it")
        .encode();
    assert_eq!(anew, measured(1.5, 2.5));
    assert_ne!(stored, anew, "this build writes it otherwise");
    let mut sim = Sim::<MeasuredContent>::new(1, module);
    sim.head = Some(sim.write(stored.clone(), Vec::new()));
    sim.open(0);
    (sim, stored, anew)
}

#[test]
fn the_first_editor_is_sent_the_stored_bytes_and_the_next_what_they_hold() {
    let (mut sim, stored, anew) = opened();
    sim.attach(0, 1, true);
    sim.attach(0, 2, true);
    assert_eq!(sent(&mut sim, 1), stored);
    assert_eq!(sent(&mut sim, 2), anew, "the replica let go of the bytes");
    for editor in [1, 2] {
        assert_eq!(
            sim.mirror(0, editor).root(),
            Measured {
                width: 1.5,
                height: 2.5
            }
        );
    }

    sim.operate(0, 1, Measured::WIDTH.set(ObjectId::ROOT, &3.5).into());
    sim.settle();
    for editor in [1, 2] {
        assert_eq!(sim.mirror(0, editor).root().width, 3.5);
    }
}
