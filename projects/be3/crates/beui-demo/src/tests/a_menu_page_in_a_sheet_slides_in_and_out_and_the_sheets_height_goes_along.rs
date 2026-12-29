use super::*;

const FRAMES: usize = 400;

/// The page's left edge and the sheet's top, frame by frame until both rest or the page is gone.
fn moves(test: &mut DocumentTest) -> Vec<(f32, f32)> {
    let mut seen = Vec::new();
    for _ in 0..FRAMES {
        let top = test.rect_of("sheet.handle").top();
        // On its way out it takes no presses, so it is not `shown`.
        let page = test.document().find_test_id(PAGE);
        let page = page.and_then(|page| test.document().node_rect(page));
        let Some(page) = page.map(|page| page.left()) else {
            return seen;
        };
        let rests = seen.len() > 3 && seen[seen.len() - 3..].iter().all(|at| *at == (page, top));
        if rests {
            return seen;
        }
        seen.push((page, top));
        test.frame(Vec::new());
    }
    panic!("still moving: {seen:?}");
}

const PAGE: &str = "demo.new.location.back";

/// The most the sheet's top goes from one frame to the next.
fn longest_step(moves: &[(f32, f32)]) -> f32 {
    moves
        .windows(2)
        .map(|pair| (pair[1].1 - pair[0].1).abs())
        .fold(0.0, f32::max)
}

/// The page comes in from the right over the list and leaves to there, the sheet's top on its way
/// between the two heights meanwhile, and the keyboard is on the page and then on its row again.
#[test]
fn a_menu_page_in_a_sheet_slides_in_and_out_and_the_sheets_height_goes_along() {
    let mut test = menu_in_a_sheet();
    let menu_top = test.rect_of("sheet.handle").top();
    let row = test.rect_of("demo.new.location").left();

    tap_on(&mut test, "demo.new.location");
    assert!(
        focused(&test, "demo.new.folder.1"),
        "the keyboard is on the page from the start"
    );
    let come = moves(&mut test);
    let (rest, page_top) = *come.last().expect("the page is there");
    assert_eq!(rest, row, "the page rests where the list was");
    assert!(come[0].0 > 100.0, "it starts from the right: {come:?}");
    assert!(
        come.windows(2).all(|pair| pair[1].0 <= pair[0].0),
        "and only comes nearer: {come:?}"
    );
    let far = (page_top - menu_top).abs();
    assert!(
        far > 20.0,
        "the two differ in height: {menu_top}, {page_top}"
    );
    assert!(
        longest_step(&come) < far * 0.5,
        "the sheet's height goes along: {come:?}"
    );

    tap_on(&mut test, PAGE);
    let left = moves(&mut test);
    assert!(left.len() > 3, "it takes a while to leave: {left:?}");
    assert!(
        left.windows(2).all(|pair| pair[1].0 >= pair[0].0),
        "and goes to the right: {left:?}"
    );
    assert!(
        longest_step(&left) < far * 0.5,
        "the sheet's height goes back along: {left:?}"
    );
    test.settle();
    assert_eq!(test.rect_of("sheet.handle").top(), menu_top);
    assert_eq!(test.rect_of("demo.new.location").left(), row);
    assert!(
        focused(&test, "demo.new.location"),
        "the keyboard is back on the row"
    );
}
