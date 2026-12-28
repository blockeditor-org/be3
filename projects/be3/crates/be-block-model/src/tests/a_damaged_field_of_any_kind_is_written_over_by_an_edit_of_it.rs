use uuid::Uuid;

use super::*;
use crate::KeptField;

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct Wall {
    title: String,
    note: Text,
    prose: RichText,
    cards: List<Card>,
    votes: Count,
    pixels: Grid<[u8; 4]>,
    points: Series<u32>,
    names: Map<u32, String>,
    seen: Latest<u32>,
}

/// `Wall` with every field but its title of another type.
#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct RuinedWall {
    title: String,
    note: u32,
    prose: String,
    cards: String,
    votes: String,
    pixels: String,
    points: String,
    names: String,
    seen: String,
}

fn ruined(by: &str) -> Document<Wall> {
    let by = by.to_owned();
    let ruined = Document::new(&RuinedWall {
        title: "wall".to_owned(),
        note: by.len() as u32,
        prose: by.clone(),
        cards: by.clone(),
        votes: by.clone(),
        pixels: by.clone(),
        points: by.clone(),
        names: by.clone(),
        seen: by,
    });
    Document::from_bytes(&ruined.to_bytes()).expect("it loads")
}

/// An edit of each damaged field, made by `client` on `wall`.
fn edits(wall: &Document<Wall>, client: u64) -> Vec<(u16, Edit)> {
    let root = ObjectId::ROOT;
    let word = format!("by {client}");
    let bytes = word.clone().into_bytes();
    let note = wall.text(root, Wall::NOTE).expect("a text");
    let prose = wall.rich(root, Wall::PROSE).expect("a rich text");
    let points = wall.series(root, Wall::POINTS).expect("a series");
    let note = note.insert(client, 0, bytes.clone()).expect("it goes in");
    let prose = (prose.text).insert(client, 0, bytes).expect("it goes in");
    let stamp = Stamp {
        time: client,
        origin: Uuid::from_u128(client.into()),
    };
    let square = Bounds::new(0, 0, 2, 2);
    vec![
        (Wall::NOTE.index(), Wall::NOTE.edit(root, note).into()),
        (Wall::PROSE.index(), Wall::PROSE.edit(root, prose).into()),
        (
            Wall::CARDS.index(),
            Wall::CARDS.insert(root, Anchor::End, &card(&word)).1.into(),
        ),
        (Wall::VOTES.index(), Wall::VOTES.add(root, 3).into()),
        (
            Wall::PIXELS.index(),
            Edit(vec![
                Wall::PIXELS.reshape(root, square),
                Wall::PIXELS.paint(root, [(1, 1, [client as u8; 4])]),
            ]),
        ),
        (
            Wall::POINTS.index(),
            (Wall::POINTS.append(root, points, &[1, 2]))
                .expect("it goes in")
                .into(),
        ),
        (
            Wall::NAMES.index(),
            Wall::NAMES.put(root, &1, Some(&word)).into(),
        ),
        (
            Wall::SEEN.index(),
            Wall::SEEN.set(root, &(client as u32), stamp).into(),
        ),
    ]
}

fn after(start: &Document<Wall>, edits: &[&Edit]) -> Document<Wall> {
    let mut document = start.clone();
    edits.iter().for_each(|edit| document.apply(edit));
    document
}

/// What is kept of the field at `field`.
fn kept(document: &Document<Wall>, field: u16) -> Option<&KeptField> {
    let kept = document.tree().object(ObjectId::ROOT)?.kept();
    kept.fields.get(&(u32::from(field) + 1))
}

fn reloaded(document: &Document<Wall>) -> Document<Wall> {
    Document::from_bytes(&document.to_bytes()).expect("it loads")
}

#[test]
fn a_damaged_field_of_any_kind_is_written_over_by_an_edit_of_it() {
    let base = ruined("words");
    let titled = Edit::from(Wall::TITLE.set(ObjectId::ROOT, &"new".to_owned()));
    let theirs = edits(&base, 2);
    for (at, (field, own)) in edits(&base, 1).iter().enumerate() {
        let field = *field;
        assert!(kept(&base, field).is_some(), "{field} is damaged");
        let written = after(&base, &[own]);
        assert_eq!(kept(&written, field), None, "{field}");
        assert_ne!(written.tree(), base.tree(), "{field}");
        let left = |id: &u16| kept(&written, *id).is_some();
        assert_eq!((1..=8).filter(left).count(), 7, "{field} alone");

        // One that loaded it since holds the same.
        let saved = reloaded(&after(&base, &[&titled]));
        assert_eq!(
            after(&saved, &[own]),
            after(&base, &[&titled, own]),
            "{field}"
        );
        assert_eq!(reloaded(&written), written, "{field}");

        // Under it, while it waits, goes an edit of another field, or of the same.
        for incoming in [&titled, &theirs[at].1] {
            let (mut confirmed, mut ahead) = (base.clone(), written.clone());
            ahead.block_refs();
            ahead.rebase(
                &mut confirmed,
                incoming,
                std::slice::from_ref(own),
                &mut Vec::new(),
            );
            assert_eq!(confirmed, after(&base, &[incoming]), "{field}");
            assert_eq!(ahead, after(&base, &[incoming, own]), "{field}");
        }
        // Its own come back takes the place of the one that waited.
        let (mut confirmed, mut ahead) = (base.clone(), written.clone());
        ahead.rebase(&mut confirmed, own, &[], &mut Vec::new());
        assert_eq!([&confirmed, &ahead], [&written; 2], "{field}");

        // Undone it is blank, not damaged again. What is stamped is never undone.
        let step = base.step(own);
        assert_eq!(step.is_none(), field == Wall::SEEN.index(), "{field}");
        if let Some(step) = step {
            let undone = after(&written, &[&step.undo()]);
            assert_eq!(kept(&undone, field), None, "{field}");
            let held = |document: &Document<Wall>| {
                document.tree().fields(ObjectId::ROOT).unwrap()[usize::from(field)].clone()
            };
            assert_eq!(held(&undone), held(&base), "{field}");
            assert_eq!(after(&undone, &[&step.redo()]), written, "{field}");
        }

        // Merged, whichever side wrote over it, that is what stands.
        let other = after(&base, &[&titled]);
        let both = after(&written, &[&titled]);
        assert_eq!(
            Document::merge(&base, &written, &other),
            (both.clone(), 0),
            "{field}"
        );
        assert_eq!(
            Document::merge(&base, &other, &written),
            (both.clone(), 0),
            "{field}"
        );
        assert_eq!(
            Document::merged_toward(&base, &other, &written),
            Ok(both),
            "{field}"
        );
    }
}
