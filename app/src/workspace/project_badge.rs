//! LOCAL FORK: a tab's project badge in the vertical tabs panel.
//!
//! In place of the same terminal glyph on every row, a terminal tab shows two initials on
//! a colour of its own, so that a long list of projects can be told apart at a glance. Both
//! come from the tab's name, or from the folder it is in when it has none, and are stable:
//! the same name always gets the same initials and the same colour.

use pathfinder_color::ColorU;

/// The colours a badge can take: twelve hues of similar weight, far enough apart to be
/// told from their neighbours. A tab the user has coloured by hand keeps that colour instead.
pub const PROJECT_BADGE_COLORS: [ColorU; 12] = [
    ColorU {
        r: 229,
        g: 72,
        b: 77,
        a: 255,
    },
    ColorU {
        r: 247,
        g: 107,
        b: 21,
        a: 255,
    },
    ColorU {
        r: 255,
        g: 178,
        b: 36,
        a: 255,
    },
    ColorU {
        r: 153,
        g: 213,
        b: 42,
        a: 255,
    },
    ColorU {
        r: 70,
        g: 167,
        b: 88,
        a: 255,
    },
    ColorU {
        r: 18,
        g: 165,
        b: 148,
        a: 255,
    },
    ColorU {
        r: 0,
        g: 162,
        b: 199,
        a: 255,
    },
    ColorU {
        r: 62,
        g: 99,
        b: 221,
        a: 255,
    },
    ColorU {
        r: 110,
        g: 86,
        b: 207,
        a: 255,
    },
    ColorU {
        r: 171,
        g: 74,
        b: 186,
        a: 255,
    },
    ColorU {
        r: 233,
        g: 61,
        b: 130,
        a: 255,
    },
    ColorU {
        r: 161,
        g: 128,
        b: 114,
        a: 255,
    },
];

/// Up to two capital initials for `label`: the first letters of its first and last words,
/// or the first two letters of a single word. Words are runs of letters and digits.
/// `None` when the label has no letter or digit to show.
pub fn project_initials(label: &str) -> Option<String> {
    let words: Vec<&str> = label
        .split(|character: char| !character.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect();
    let initials: String = match words.as_slice() {
        [] => return None,
        [word] => word.chars().take(2).collect(),
        [first, .., last] => first.chars().take(1).chain(last.chars().take(1)).collect(),
    };
    Some(initials.to_uppercase())
}

/// Which of [`PROJECT_BADGE_COLORS`] a tab named `key` gets. Case and surrounding space
/// don't matter. The hash is FNV-1a, written out here so that it can never change between
/// builds and move every tab to a new colour.
pub fn project_color_index(key: &str) -> usize {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in key.trim().to_lowercase().bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    (hash % PROJECT_BADGE_COLORS.len() as u64) as usize
}

#[cfg(test)]
#[path = "project_badge_tests.rs"]
mod tests;
