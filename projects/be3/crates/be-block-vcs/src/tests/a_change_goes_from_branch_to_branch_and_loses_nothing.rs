use super::*;

/// Edits, deletions and moves never saved, made at random as a checkout goes between three
/// branches: back on a branch, a block not touched since it was left there reads as it did. On
/// every branch, a line typed in shows what was last typed there, and one that never was, what
/// the branch says, unless someone sorted out a conflict of the note: its text is then theirs.
#[test]
fn a_change_goes_from_branch_to_branch_and_loses_nothing() {
    for seed in 0..400u64 {
        journey(seed);
    }
}

fn journey(seed: u64) {
    let vault = vault();
    let mut state = seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ 0x5bf0_3635;
    let mut random = |below: usize| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        (state >> 33) as usize % below
    };
    let folder = Uuid::from_u128(2);
    let notes = [3, 4, 5].map(Uuid::from_u128);
    let mut start = tree([
        (ROOT, entry(None, manifest(&vault, "root"))),
        (folder, entry(Some(ROOT), manifest(&vault, "folder"))),
    ]);
    for note in notes {
        start
            .entries
            .insert(note, entry(Some(ROOT), manifest(&vault, "a\nb\nc")));
    }
    let mut branches = [start.clone(), start.clone(), start];
    for (branch, tree) in branches.iter_mut().enumerate() {
        for note in notes {
            match random(4) {
                0 => {
                    tree.entries.remove(&note);
                }
                1 => write(&vault, tree, note, &format!("a\nb{branch}\nc")),
                2 => write(&vault, tree, note, "a\nb\nsame"),
                _ => {}
            }
        }
    }
    let mut on = 0;
    let mut now = branches[0].clone();
    let mut left: BTreeMap<(usize, Uuid), Held> = BTreeMap::new();
    let mut typed: BTreeMap<(Uuid, usize), String> = BTreeMap::new();
    let mut sorted = BTreeSet::new();
    let mut told = Vec::new();
    for step in 0..24 {
        let note = notes[random(3)];
        let kept = now.entries.contains_key(&note);
        match random(6) {
            0 if kept => {
                told.push(format!("delete {note}"));
                now.entries.remove(&note);
                now.conflicts.remove(&note);
                left.retain(|(_, block), _| *block != note);
                // A branch that has it otherwise may bring it back, in conflict.
                typed.retain(|(block, _), _| *block != note);
            }
            1 | 2 if kept => {
                let line = random(3);
                if now.conflicts.contains_key(&note) {
                    sorted.insert(note);
                }
                let mut text = lines(&vault, now.entries[&note].content.as_ref().unwrap());
                text[line] = format!("typed{step}");
                told.push(format!("type {step} in {note} line {line}"));
                write(&vault, &mut now, note, &text.join("\n"));
                left.retain(|(_, block), _| *block != note);
                typed.insert((note, line), format!("typed{step}"));
            }
            3 if kept => {
                let parent = [ROOT, folder][random(2)];
                if now.entries[&note].parent != Some(parent) {
                    told.push(format!("move {note} to {parent}"));
                    now.entries.get_mut(&note).unwrap().parent = Some(parent);
                    left.retain(|(_, block), _| *block != note);
                }
            }
            4 if now.conflicts.contains_key(&note) => {
                told.push(format!("resolve {note}"));
                now.resolve(note, None);
                sorted.insert(note);
                left.retain(|(_, block), _| *block != note);
            }
            _ => {
                let to = random(3);
                if to == on {
                    continue;
                }
                told.push(format!("switch to {to}"));
                for block in notes {
                    left.insert((on, block), now.held(block));
                }
                now = switched(&vault, &branches[on], &now, &branches[to]);
                on = to;
                for block in notes {
                    if let Some(was) = left.get(&(on, block)) {
                        assert_eq!(&now.held(block), was, "seed {seed}: {told:#?}");
                    }
                }
            }
        }
        for block in notes {
            let Some(entry) = now.entries.get(&block) else {
                continue;
            };
            let text = lines(&vault, entry.content.as_ref().unwrap());
            for (line, text) in text.iter().enumerate() {
                match typed.get(&(block, line)) {
                    Some(typed) => assert!(text.contains(typed), "seed {seed}: {told:#?}\n{text}"),
                    None if sorted.contains(&block) => {}
                    None => {
                        let own = branches[on].entries.get(&block);
                        let own = own.map(|own| lines(&vault, own.content.as_ref().unwrap()));
                        assert!(
                            own.is_none_or(|own| own[line] == *text),
                            "seed {seed}: {told:#?}\n{text}"
                        );
                    }
                }
            }
        }
    }
}
