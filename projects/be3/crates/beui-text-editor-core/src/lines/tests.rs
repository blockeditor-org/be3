use super::*;

mod a_letter_leaves_the_lines_elsewhere_as_they_are_held;
mod lines_fold_as_they_did_until_one_stands_deeper_or_is_added;
mod lines_fold_the_deeper_ones_by_indentation;
mod lines_fold_the_deeper_ones_by_markdown_headings;
mod lines_kept_across_random_edits_match_lines_read_afresh;

/// Every line that folds others, with the last it folds.
fn folds(lines: &Lines) -> Vec<(usize, usize)> {
    (0..lines.count())
        .filter_map(|line| Some((line, lines.fold_end(line)?)))
        .collect()
}
