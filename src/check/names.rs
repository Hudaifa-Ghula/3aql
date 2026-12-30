//! Suggestions for misspelled names.

use crate::diagnostics::{excerpt, Diagnostic};
use crate::lexer::same_letters;
use crate::source::Span;

/// Most names compared in one check. A file with thousands of unknown names
/// gets suggestions for the first ones only, so checking stays fast.
pub const COMPARISONS: usize = 50_000;

pub fn suggest(error: Diagnostic, span: Span, similar: &str) -> Diagnostic {
    error
        .with_hint(format!("هل تقصد «{}»؟", excerpt(similar)))
        .with_replacement(span, similar)
}

/// The known name most likely meant by a misspelled one. Each comparison
/// spends one unit of `budget`.
pub fn closest<'n>(
    name: &str,
    known: impl Iterator<Item = &'n str>,
    budget: &mut usize,
) -> Option<&'n str> {
    if *budget == 0 {
        return None;
    }
    let length = name.chars().count();
    // Short names are too close to each other for a useful guess.
    let limit = match length {
        0..=2 => 0,
        3..=5 => 1,
        _ => 2,
    };
    known
        .map(|other| {
            *budget = budget.saturating_sub(1);
            let distance = if same_letters(name, other) {
                0
            } else {
                edits(name, other, limit)
            };
            (distance, other)
        })
        .filter(|(distance, _)| *distance <= limit)
        // The name breaks ties, so the suggestion never varies between runs.
        .min()
        .map(|(_, other)| other)
}

/// Insertions, deletions, replacements and neighbor swaps between two words.
/// Any result above `limit` only means "too far".
fn edits(first: &str, second: &str, limit: usize) -> usize {
    let first: Vec<char> = first.chars().collect();
    let second: Vec<char> = second.chars().collect();
    if limit == 0 || first.len().abs_diff(second.len()) > limit || first.len() > 64 {
        return limit + 1;
    }
    let mut rows = vec![vec![0; second.len() + 1]; first.len() + 1];
    for (index, row) in rows.iter_mut().enumerate() {
        row[0] = index;
    }
    rows[0] = (0..=second.len()).collect();
    for i in 1..=first.len() {
        for j in 1..=second.len() {
            let changed = usize::from(first[i - 1] != second[j - 1]);
            let mut best = (rows[i - 1][j] + 1)
                .min(rows[i][j - 1] + 1)
                .min(rows[i - 1][j - 1] + changed);
            if i > 1 && j > 1 && first[i - 1] == second[j - 2] && first[i - 2] == second[j - 1] {
                best = best.min(rows[i - 2][j - 2] + 1);
            }
            rows[i][j] = best;
        }
    }
    rows[first.len()][second.len()]
}
