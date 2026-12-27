//! Where two lists or two texts differ, for a merge, for the edit that makes one the other, and
//! for a text replaced whole in an editor. Every device finds the same, in time bounded by the
//! lengths.

use std::collections::HashMap;
use std::hash::Hash;
use std::ops::Range;

use similar::algorithms::{Capture, Compact, DiffHook, NoFinishHook, Replace, diff_slices};
use similar::{Algorithm, DiffTag};

#[cfg(test)]
mod tests;

/// A range of the old, and that of the new which stands in its place.
pub type Region = (Range<usize>, Range<usize>);

/// The most pairs, of a place in one list and one alike in the other, that are gone through: each
/// may be held on to until all are.
const PAIRS: u64 = 1 << 20;

/// An item is common if it makes more than this many pairs for each place it is in.
const COMMON: u64 = 8;

/// The most items two lists may each hold to be compared whole whatever they hold.
pub const COMPARED_WHOLE: usize = 4096;

/// Where `new` differs from `old`, in order: each region of `old` and what `new` holds in its
/// place, with what the two share left out. They share as much as they can, but for long lists
/// with many common items (blank lines): those are looked for only between what else the two
/// share. So it takes time in proportion to the lengths, however much they differ, and no clock
/// bounds it, as two devices must find the same.
pub fn changed_regions<T: Eq + Hash>(old: &[T], new: &[T]) -> Vec<Region> {
    let (held, wanted) = between_ends(old, new);
    let from = (held.start, wanted.start);
    let (old, new) = (&old[held], &new[wanted]);
    // Each item as a number of its own, and how often each of the two lists holds it: counted in 64
    // bits, as a type module's own 32 would overflow at the pairs of 65,536 equal items.
    let mut numbers = HashMap::new();
    let mut held_by: Vec<[u64; 2]> = Vec::new();
    let [old_numbers, new_numbers] = [old, new].map(|items| {
        let numbered = items.iter().map(|item| {
            let number = *numbers.entry(item).or_insert(held_by.len());
            if number == held_by.len() {
                held_by.push([0; 2]);
            }
            number
        });
        numbered.collect::<Vec<usize>>()
    });
    for (side, items) in [&old_numbers, &new_numbers].into_iter().enumerate() {
        for number in items {
            held_by[*number][side] += 1;
        }
    }
    let regions = if let Some(algorithm) = whole_by(&held_by, old.len().max(new.len())) {
        regions_shared(algorithm, &old_numbers, &new_numbers)
    } else {
        let mut unlike = held_by.len()..;
        let [old_rare, new_rare] = [old_numbers, new_numbers].map(|mut items| {
            for number in &mut items {
                if is_common(&held_by[*number]) {
                    *number = unlike.next().expect("fewer items than numbers");
                }
            }
            items
        });
        let found = regions_shared(Algorithm::Hunt, &old_rare, &new_rare).into_iter();
        let within = found.flat_map(|(held, wanted)| {
            if held.len().max(wanted.len()) > COMPARED_WHOLE {
                return vec![(held, wanted)];
            }
            let from = (held.start, wanted.start);
            let within = changed_regions(&old[held], &new[wanted]).into_iter();
            within.map(|region| moved(region, from)).collect()
        });
        within.collect()
    };
    let regions = regions.into_iter();
    regions.map(|region| moved(region, from)).collect()
}

/// What two lists, the longer of `longest` items each held so often by the two, are compared whole
/// by: `Hunt` takes a step for each pair of places alike, `Myers` for each item and difference.
/// None if they would take too many steps by either.
fn whole_by(held_by: &[[u64; 2]], longest: usize) -> Option<Algorithm> {
    if held_by.iter().map(pairs).sum::<u64>() <= PAIRS {
        return Some(Algorithm::Hunt);
    }
    (longest <= COMPARED_WHOLE).then_some(Algorithm::Myers)
}

fn is_common(held_by: &[u64; 2]) -> bool {
    pairs(held_by) > COMMON * held_by.iter().sum::<u64>()
}

/// The pairs of places alike of an item the two lists hold so often.
fn pairs([held, wanted]: &[u64; 2]) -> u64 {
    held * wanted
}

/// What is left of two lists without what they start with and end with alike.
fn between_ends<T: Eq>(old: &[T], new: &[T]) -> Region {
    let alike = |(a, b): &(&T, &T)| a == b;
    let start = old.iter().zip(new).take_while(alike).count();
    let rest = old[start..].iter().rev().zip(new[start..].iter().rev());
    let end = rest.take_while(alike).count();
    (start..old.len() - end, start..new.len() - end)
}

/// Where the two differ when they share as much as they can. Of two items that changed places
/// either algorithm keeps the first in the old, which Hunt's does when taken from the new.
fn regions_shared(algorithm: Algorithm, old: &[usize], new: &[usize]) -> Vec<Region> {
    let from_new = algorithm == Algorithm::Hunt;
    let (from, to) = if from_new { (new, old) } else { (old, new) };
    let mut found = Capture::new();
    let Ok(()) = diff_slices(algorithm, &mut found, from, to);
    // Tidied, each change slides to where it joins another, for which every other is moved in
    // memory: so some at a time.
    let mut tidied = Replace::new(Capture::new());
    for some in found.ops().chunks(COMPARED_WHOLE) {
        let mut tidying = Compact::new(NoFinishHook::new(&mut tidied), from, to);
        for operation in some {
            let Ok(()) = operation.apply_to_hook(&mut tidying);
        }
        let Ok(()) = tidying.finish();
    }
    let Ok(()) = tidied.finish();
    let operations = tidied.into_inner().into_ops().into_iter();
    let regions = operations.filter_map(|operation| {
        let (tag, from, to) = operation.as_tag_tuple();
        let region = if from_new { (to, from) } else { (from, to) };
        (tag != DiffTag::Equal).then_some(region)
    });
    regions.collect()
}

/// A region found within what starts at `from`.
fn moved((old, new): Region, from: (usize, usize)) -> Region {
    (
        old.start + from.0..old.end + from.0,
        new.start + from.1..new.end + from.1,
    )
}

/// Regions with fewer than this many items alike between them are near each other (`joined`).
const NEAR: usize = 8;

/// `regions` with those near each other as one, for a replacement of each: a word changed in a
/// few places is one replacement, not one per letter.
pub fn joined(regions: Vec<Region>) -> Vec<Region> {
    let mut joined: Vec<Region> = Vec::new();
    for (old, new) in regions {
        match joined.last_mut() {
            Some(last) if old.start < last.0.end + NEAR => {
                last.0.end = old.end;
                last.1.end = new.end;
            }
            _ => joined.push((old, new)),
        }
    }
    joined
}

/// The most bytes in each of two texts to be compared a character at a time (`text_regions`).
const COMPARED_BY_CHARACTER: usize = 256;

/// Where two texts differ: whole lines that one of them lacks, within those both have others of
/// whole words, and so whole characters, so that no line's end is taken for that of another.
/// Longer runs of other words are other text between how they start and end alike.
pub fn text_regions(old: &[u8], new: &[u8]) -> Vec<Region> {
    let ends_line = |a: &u8, _: &u8| *a != b'\n';
    pieces_changed(old, new, ends_line, changed_regions, |held, wanted| {
        let within = pieces_changed(
            held,
            wanted,
            in_one_word,
            changed_regions,
            |held, wanted| {
                let regions = match held.len().max(wanted.len()) <= COMPARED_BY_CHARACTER {
                    true => changed_regions,
                    false => |held: &[&[u8]], wanted: &[&[u8]]| vec![between_ends(held, wanted)],
                };
                pieces_changed(held, wanted, in_one_character, regions, whole)
            },
        );
        // Lines alike in no more than how the last ends are other lines.
        match within.as_slice() {
            [(a, b)] if (a.start, b.start) == (0, 0) && held[a.end..] == *b"\n" => {
                whole(held, wanted)
            }
            _ => within,
        }
    })
}

/// All of one text in place of all of the other.
fn whole(old: &[u8], new: &[u8]) -> Vec<Region> {
    vec![(0..old.len(), 0..new.len())]
}

/// Whether `b` goes on the character `a`, before it, is in.
fn in_one_character(_: &u8, b: &u8) -> bool {
    b & 0xC0 == 0x80
}

/// Whether `b` goes on the word `a`, before it, is in: up to and with the space after it, and each
/// character that is not ASCII, some of which are in no spaced words, a word of its own.
fn in_one_word(a: &u8, b: &u8) -> bool {
    in_one_character(a, b) || !a.is_ascii_whitespace() && a.is_ascii() && b.is_ascii()
}

/// Where two texts differ, taken in pieces of the bytes `together` says go together, as `regions`
/// finds: whole pieces that one of them lacks, and what `within` finds in those both have others
/// of.
fn pieces_changed<'a>(
    old: &'a [u8],
    new: &'a [u8],
    together: fn(&u8, &u8) -> bool,
    regions: fn(&[&'a [u8]], &[&'a [u8]]) -> Vec<Region>,
    within: impl Fn(&'a [u8], &'a [u8]) -> Vec<Region>,
) -> Vec<Region> {
    let pieces = |text| <[u8]>::chunk_by(text, together).collect::<Vec<&[u8]>>();
    let (old_pieces, new_pieces) = (pieces(old), pieces(new));
    let (old_starts, new_starts) = (starts(&old_pieces), starts(&new_pieces));
    let mut found = Vec::new();
    for (held, wanted) in regions(&old_pieces, &new_pieces) {
        let held = old_starts[held.start]..old_starts[held.end];
        let wanted = new_starts[wanted.start]..new_starts[wanted.end];
        if held.is_empty() || wanted.is_empty() {
            found.push((held, wanted));
            continue;
        }
        let from = (held.start, wanted.start);
        let within = within(&old[held], &new[wanted]).into_iter();
        found.extend(within.map(|region| moved(region, from)));
    }
    found
}

/// Where each piece starts, and the last ends.
fn starts(pieces: &[&[u8]]) -> Vec<usize> {
    let mut at = 0;
    let ends = pieces.iter().map(|piece| {
        at += piece.len();
        at
    });
    std::iter::once(0).chain(ends).collect()
}
