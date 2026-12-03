use super::*;

fn branch(cases: &mut Cases, depth: u32) -> Branch {
    Branch {
        label: cases.word(),
        weight: Count(cases.below(9) as i64),
        under: match depth {
            0 => List::default(),
            _ => {
                List::with_ids((0..cases.below(3)).map(|_| (cases.id(), branch(cases, depth - 1))))
            }
        },
    }
}

/// Removes, inserts, reorders and relabels the items of `list`, and carries some into
/// `pocket` (and some of `pocket` in), so items move between lists too.
fn shuffled(
    cases: &mut Cases,
    list: &List<Branch>,
    pocket: &mut Vec<(ObjectId, Branch)>,
    depth: u32,
) -> List<Branch> {
    let mut items: Vec<(ObjectId, Branch)> = Vec::new();
    for item in list.iter() {
        let mut value = item.value.clone();
        if cases.chance(4) {
            continue;
        }
        if cases.chance(5) {
            pocket.push((item.id, value));
            continue;
        }
        if cases.chance(3) {
            value.label = cases.word();
        }
        if cases.chance(3) {
            value.weight = Count(cases.below(9) as i64);
        }
        value.under = shuffled(cases, &value.under, pocket, depth + 1);
        items.push((item.id, value));
    }
    for _ in 0..cases.below(3) {
        let at = cases.below(items.len() as u64 + 1) as usize;
        let made = (cases.id(), branch(cases, 1));
        items.insert(at, made);
    }
    if items.len() > 1 && cases.chance(2) {
        let from = cases.below(items.len() as u64) as usize;
        let taken = items.remove(from);
        let to = cases.below(items.len() as u64 + 1) as usize;
        items.insert(to, taken);
    }
    if depth == 0 {
        // What was carried out of a list lands in this one, at the top.
        for carried in pocket.drain(..) {
            let at = cases.below(items.len() as u64 + 1) as usize;
            items.insert(at, carried);
        }
    }
    List::with_ids(items)
}

/// Any document, made into any other its lists were changed into (items removed, inserted,
/// reordered, relabelled and carried between lists, at any depth), by the changes
/// `changes_to` gives, reads as the other.
#[test]
fn changes_to_turns_any_list_into_another() {
    let mut cases = Cases(0x9e37_79b9_7f4a_7c15);
    for _ in 0..200 {
        let root = Everything {
            items: List::with_ids((0..cases.below(4)).map(|_| (cases.id(), branch(&mut cases, 2)))),
            ..Everything::default()
        };
        let document = Document::new(&root);
        let mut pocket = Vec::new();
        let wanted = Document::new(&Everything {
            items: shuffled(&mut cases, &document.root().items, &mut pocket, 0),
            ..document.root()
        });
        assert_eq!(changed_to(&document, &wanted).root(), wanted.root());
    }
}
