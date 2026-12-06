use std::path::PathBuf;

use string_offset::ByteOffset;
use warp_ripgrep::search::{Match as RipgrepMatch, Submatch};

use super::{GlobalSearch, GlobalSearchMatch};

// LOCAL FORK: these tests fed their matches in through a remote server search response.
// The two that covered that conversion went with the remote server. The three below
// cover submatch expansion, which local search shares, so they feed it a local match.

fn local_match(
    path: &str,
    line_number: u32,
    line_text: &str,
    submatches: Vec<(usize, usize)>,
) -> RipgrepMatch {
    RipgrepMatch {
        file_path: PathBuf::from(path),
        line_number,
        line_text: line_text.to_string(),
        submatches: submatches
            .into_iter()
            .map(|(byte_start, byte_end)| Submatch {
                byte_start: ByteOffset::from(byte_start),
                byte_end: ByteOffset::from(byte_end),
            })
            .collect(),
    }
}

fn expand(m: RipgrepMatch) -> Vec<GlobalSearchMatch> {
    GlobalSearch::expand_submatches(GlobalSearch::local_match_to_global(m))
}

#[test]
fn matches_expand_one_row_per_submatch() {
    let results = expand(local_match(
        "/repo/a.rs",
        1,
        "foo foo",
        vec![(0, 3), (4, 7)],
    ));

    assert_eq!(results.len(), 2);
    assert!(results.iter().all(|m| m.submatches.len() == 1));
}

#[test]
fn match_leading_whitespace_is_trimmed_per_submatch() {
    // Leading whitespace before the submatch is trimmed and offsets adjusted.
    let results = expand(local_match("/repo/a.rs", 1, "    foo", vec![(4, 7)]));

    assert_eq!(results.len(), 1);
    assert_eq!(results[0].line_text, "foo");
    assert_eq!(results[0].column_num, Some(5));
    assert_eq!(results[0].submatches[0].byte_start.as_usize(), 0);
    assert_eq!(results[0].submatches[0].byte_end.as_usize(), 3);
}

#[test]
fn match_column_counts_characters_not_bytes() {
    let results = expand(local_match("/repo/a.rs", 1, "€foo", vec![(3, 6)]));

    assert_eq!(results.len(), 1);
    assert_eq!(results[0].column_num, Some(2));
}
