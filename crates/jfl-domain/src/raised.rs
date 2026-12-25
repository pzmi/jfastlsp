//! The version of a kept record: the id of the card that last changed what the record means.
//!
//! What is kept under a key is read again by a later build, so a change of what a reader makes of the same bytes
//! must change the key. With a number for that, two branches that both raise it write the same line: git merges the two
//! without a conflict, in any order, and two different readings then share one key. An id is never the same on two
//! branches, so the line always conflicts, and until it is resolved the two builds share no entry either.
//!
//! **To raise a version, write your card's id.** For a second raise by one card, or when the line conflicts, write the id
//! with the next number behind it (`IDX-62.2`): what is merged is read by no build so far.
//!
//! Rejected alternatives: the number with the id in a comment beside it, which conflicts too, but a raise that leaves
//! the comment merges silently and nothing sees it; a digest of the reader's own source in the key, which needs no raise at
//! all, but holds only as long as somebody lists every module the reader calls, and re-reads everything after a comment is reworded.

use core::fmt;

/// Which card last changed what is kept (module documentation): `IDX-62`, or `IDX-62.2` for its second change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RaisedBy(&'static str);

impl RaisedBy {
    /// The version that `id` raised. Called for a constant, so that an id of another shape does not compile.
    ///
    /// # Panics
    ///
    /// When `id` is not capital letters, `-` and digits, with `.` and digits behind them or nothing. In a constant
    /// that is a compile error.
    ///
    /// Pinned by: `raised::tests::should_take_an_id_only_when_it_has_the_shape_of_a_card_s`.
    #[must_use]
    pub const fn card(id: &'static str) -> Self {
        assert!(is_card(id), "a version is the id of a card, such as IDX-62");
        Self(id)
    }

    /// The id.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        self.0
    }

    /// The id in the four bytes that a fixed header has for it (FNV-1a). Two ids may share a code, so a header is
    /// the second check, behind one that holds the whole id.
    ///
    /// Pinned by: `raised::tests::should_give_another_code_when_the_id_is_another`.
    #[must_use]
    pub const fn code(self) -> u32 {
        let mut code = 0x811c_9dc5_u32;
        let mut rest = self.0.as_bytes();
        while let [byte, tail @ ..] = rest {
            code = (code ^ u32::from_le_bytes([*byte, 0, 0, 0])).wrapping_mul(0x0100_0193);
            rest = tail;
        }
        code
    }
}

/// The id.
impl fmt::Display for RaisedBy {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}

/// Whether `id` is `[A-Z]+-[0-9]+(\.[0-9]+)?`.
const fn is_card(id: &str) -> bool {
    // 1: in the letters, 2: behind the dash, 3: in the digits, 4: behind the dot, 5: in the digits behind it.
    let mut state = 0_u8;
    let mut rest = id.as_bytes();
    while let [byte, tail @ ..] = rest {
        state = match (state, *byte) {
            (0 | 1, b'A'..=b'Z') => 1,
            (1, b'-') => 2,
            (2 | 3, b'0'..=b'9') => 3,
            (3, b'.') => 4,
            (4 | 5, b'0'..=b'9') => 5,
            _ => return false,
        };
        rest = tail;
    }
    matches!(state, 3 | 5)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_take_an_id_only_when_it_has_the_shape_of_a_card_s() {
        // given
        let cases = [
            ("IDX-62", true),
            ("T-1", true),
            ("PREC-04.2", true),
            ("LSP-22.10", true),
            ("", false),
            ("10", false),
            ("IDX", false),
            ("IDX-", false),
            ("-62", false),
            ("idx-62", false),
            ("IDX-62.", false),
            ("IDX-62.2.1", false),
            ("IDX-62 ", false),
            ("IDX-6a", false),
        ];
        for (id, want) in cases {
            // when
            let taken = is_card(id);
            // then
            assert_eq!(taken, want, "{id:?}");
        }
    }

    #[test]
    fn should_give_another_code_when_the_id_is_another() {
        // given: FNV-1a's published value for "a" stands for the function, ids of one length for its use
        // when
        let codes = [
            RaisedBy("a"),
            RaisedBy::card("IDX-53"),
            RaisedBy::card("IDX-35"),
            RaisedBy::card("IDX-53.2"),
        ]
        .map(RaisedBy::code);
        // then
        assert_eq!(codes[0], 0xe40c_292c);
        assert!(codes[1] != codes[2] && codes[1] != codes[3] && codes[2] != codes[3]);
    }
}
