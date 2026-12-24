use super::*;

struct Random(u64);

impl Random {
    fn below(&mut self, end: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        ((self.0 >> 33) as usize) % end
    }
}

/// The user does something at random to what the holder shows.
fn drag(ends: &mut Ends, random: &mut Random, made: &mut u64) {
    let pick = |ends: &Ends, random: &mut Random, kind: fn(&DockNodeKind) -> bool| {
        let found: Vec<_> = (ends.holder.nodes())
            .filter(|held| kind(&held.kind))
            .cloned()
            .collect();
        (!found.is_empty()).then(|| found[random.below(found.len())].clone())
    };
    if random.below(3) == 0 {
        ends.resize(random.below(9) as f32 * 0.1);
        return;
    }
    let Some(tab) = pick(ends, random, |kind| matches!(kind, DockNodeKind::Tab(_))) else {
        return;
    };
    let mut put = Vec::new();
    let into = match random.below(3) {
        0 => {
            *made += 1;
            let id = DockNodeId::Made(*made);
            put.extend(floating(&id, *made as f32));
            id
        }
        _ => {
            let found = pick(ends, random, |kind| matches!(kind, DockNodeKind::Stack(_)));
            found.expect("a dock has a stack").id
        }
    };
    put.push(DockTreeNode {
        parent: Some(DockParent { up: 0, id: into }),
        place: DockNodePlace::At(random.below(4) as u32),
        ..tab
    });
    ends.drag(put, Vec::new());
    // A stack left empty goes, and then the window it was in.
    for _ in 0..2 {
        drop_empty(ends);
    }
}

fn drop_empty(ends: &mut Ends) {
    let holds: HashSet<DockNodeId> = (ends.holder.nodes())
        .filter_map(|held| own_parent(held).cloned())
        .collect();
    let empty = (ends.holder.nodes())
        .map(|held| held.id.clone())
        .filter(|id| matches!(id, DockNodeId::Made(_)) && !holds.contains(id))
        .collect();
    ends.drag(Vec::new(), empty);
}

#[test]
fn two_ends_changing_a_tree_at_random_come_to_the_same_one() {
    let mut overtaken = 0;
    for seed in 0..60 {
        let mut random = Random(seed);
        let mut ends = Ends::new();
        let (mut opened, mut made) = (0, 0);
        for _ in 0..120 {
            match random.below(6) {
                0 => {
                    opened += 1;
                    ends.guest.open.push(format!("panel {opened}"));
                    ends.declare();
                }
                1 if !ends.guest.open.is_empty() => {
                    let closing = random.below(ends.guest.open.len());
                    ends.guest.open.remove(closing);
                    ends.declare();
                }
                2 => _ = ends.hear_down(),
                3 => match ends.hear_up() {
                    Some(Err(DockRefusal::Overtaken)) => overtaken += 1,
                    Some(Err(why)) => panic!("seed {seed}: {why:?}"),
                    Some(Ok(())) | None => {}
                },
                _ => drag(&mut ends, &mut random, &mut made),
            }
        }
        ends.settle();
        let mut open = ends.guest.open.clone();
        open.sort();
        assert_eq!(ends.tabs(), open, "seed {seed}");
    }
    assert!(overtaken > 20, "the two ends cross: {overtaken}");
}
