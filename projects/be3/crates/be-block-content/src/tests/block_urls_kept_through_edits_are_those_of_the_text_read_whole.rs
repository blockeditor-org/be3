use be_block_model::Sequence;
use uuid::Uuid;

use crate::block_url::{block_url, block_urls_in, parse_block_urls};

/// A text of URLs and pieces of them, cut and pasted anywhere: what is kept is always what is
/// found in all of it.
#[test]
fn block_urls_kept_through_edits_are_those_of_the_text_read_whole() {
    let url = block_url(
        "https://be3.pfg.pw/",
        Uuid::from_u128(1),
        Uuid::from_u128(2),
    );
    let long = format!(
        "https://a.com/{}{}",
        "x".repeat(480),
        &url["https://be3.pfg.pw/".len()..]
    );
    let spaced = format!("{url} ");
    let pieces = [
        &spaced[..],
        &spaced,
        &url[..],
        &long,
        " ",
        "(",
        "a",
        "-",
        "https://",
        "#block/",
        &url[19..60],
        "\n",
    ];
    let mut text = Sequence::from_items(format!("{url} {long}{url} {url}").into_bytes());
    let mut seed = 7_u64;
    let mut below = |bound: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed % bound.max(1) as u64) as usize
    };
    let mut most = 0;
    for step in 0..4000 {
        let len = text.len();
        let from = below(len + 1);
        let longest = if len > 6000 { 2000 } else { 9 };
        let to = (from + below(longest)).min(len);
        let op = match below(8) {
            0 => text.delete(from..to),
            1 => text.move_range(from..to, below(len + 1)),
            2 => text.replace(1, from..to, pieces[below(pieces.len())].into()),
            _ => text.insert(1, from, pieces[below(pieces.len())].into()),
        };
        if let Some(op) = op {
            text.apply(&op);
        }
        let kept = block_urls_in(&text);
        assert_eq!(kept, parse_block_urls(&text.items()), "after step {step}");
        most = most.max(kept.len());
    }
    assert!(most > 5, "the text held no more than {most} URLs at a time");
}
