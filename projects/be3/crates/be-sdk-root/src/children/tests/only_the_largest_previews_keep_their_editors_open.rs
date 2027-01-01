use super::*;
use most_open::MOST_OPEN;

#[test]
fn only_the_largest_previews_keep_their_editors_open() {
    let ms = Duration::from_millis;
    let count = MOST_OPEN as u64 + 2;
    let mut children: Vec<Child> = (1..=count).map(queued).collect();
    let open = |children: &[Child]| -> Vec<u64> {
        let open = children
            .iter()
            .filter(|child| child.editor.rank.open() == Some(true));
        open.map(|child| child.placement.child.0).collect()
    };
    // As few as may be open are so at once.
    for child in &children[..MOST_OPEN] {
        most_open::placed(child, Some(1000.0), ms(0));
    }
    most_open::choose(ms(0));
    let first: Vec<u64> = (1..=MOST_OPEN as u64).collect();
    assert_eq!(open(&children), first);

    // With more, which are is chosen once the view rests: one about as large takes no place.
    most_open::placed(&children[MOST_OPEN], Some(1100.0), ms(10));
    most_open::placed(&children[MOST_OPEN + 1], Some(2000.0), ms(20));
    most_open::choose(ms(30));
    assert_eq!(open(&children), first);
    assert!(children[MOST_OPEN].editor.rank.waits());
    assert!(
        thumbnails::start_next(ms(30)).is_some(),
        "a small one has its turn"
    );
    let rests = ms(20) + drawn_at::RESTS;
    assert_eq!(most_open::next(), Some(rests));
    let before = crate::changes::changes();
    most_open::due(rests);
    assert!(crate::changes::changes() > before, "a settle chooses");
    assert_eq!(most_open::next(), None);
    most_open::choose(rests);
    let mut now = first.clone();
    now[MOST_OPEN - 1] = count;
    assert_eq!(open(&children), now);

    // One its placer keeps at hand past its view gives way to one that shows, and one that goes
    // leaves its place.
    children[0].placement.clip = rect((500.0, 500.0), (600.0, 600.0));
    most_open::placed(&children[0], Some(1000.0), rests);
    most_open::placed(&children[count as usize - 1], None, rests);
    most_open::choose(rests + ms(10));
    now.pop();
    assert_eq!(open(&children), now, "chosen as the view rests");
    most_open::choose(rests + drawn_at::RESTS);
    let shown: Vec<u64> = (2..=MOST_OPEN as u64 + 1).collect();
    assert_eq!(open(&children), shown);

    // Those there are no more need no choice.
    children.truncate(3);
    most_open::choose(rests * 3);
    assert_eq!(open(&children), [1, 2, 3]);
}
