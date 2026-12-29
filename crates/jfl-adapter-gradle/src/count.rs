//! The bounds of a model, counted over its bytes before anything is built from them.
//!
//! One pass over the whole text, so a bound holds within an array as it does between two: what a
//! list may hold is not known until its end, and a check after each would come too late. JSON's
//! structure is all in single ASCII bytes, so the pass needs no parser; text that is not JSON gets
//! some count, and the parser refuses it.

use jfl_application::{Bound, ModelRefused};

/// The most a model may hold, as a whole.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bounds {
    /// Bytes of the file.
    pub bytes: usize,
    /// Values: each comma and each opening bracket.
    pub values: usize,
    /// Strings that are values. Member names are not counted: none is kept.
    pub strings: usize,
    /// Characters of one string, an escape as one.
    pub string_bytes: usize,
}

/// The bounds in use. A model with the counts of the large corpus repository (949 compile tasks,
/// 1,237 JARs, 19,022 inputs, and a made-up class path of 250 entries for each task) has 5.6 MB,
/// 60,450 strings and 335,631 values: read in 35 ms and held in 15 MB on the development machine
/// (PROJ-01), so a build several times that size passes. A text at
/// the bounds themselves took 0.13 s and 76 MB at most, on the blocking pool.
pub const BOUNDS: Bounds = Bounds {
    bytes: 32 * 1024 * 1024,
    values: 3_000_000,
    strings: 400_000,
    string_bytes: 4096,
};

/// Refuses `text` when it holds more than `bounds`, whether or not it is JSON.
///
/// Pinned by: `count::tests`.
pub fn check(text: &[u8], bounds: &Bounds) -> Result<(), ModelRefused> {
    let over = |bound| Err(ModelRefused::TooMuch(bound));
    if text.len() > bounds.bytes {
        return over(Bound::Bytes);
    }
    let (mut values, mut strings) = (0_usize, 0_usize);
    // A string that ended: a value, unless a colon follows.
    let mut ended = false;
    let mut bytes = text.iter();
    while let Some(&byte) = bytes.next() {
        if byte.is_ascii_whitespace() {
            continue;
        }
        if core::mem::take(&mut ended) && byte != b':' {
            strings = strings.saturating_add(1);
            if strings > bounds.strings {
                return over(Bound::Strings);
            }
        }
        match byte {
            b',' | b'[' | b'{' => {
                values = values.saturating_add(1);
                if values > bounds.values {
                    return over(Bound::Values);
                }
            }
            b'"' => {
                let mut len = 0_usize;
                while let Some(&inside) = bytes.next() {
                    match inside {
                        b'"' => break,
                        b'\\' => {
                            bytes.next();
                        }
                        _ => {}
                    }
                    len = len.saturating_add(1);
                    if len > bounds.string_bytes {
                        return over(Bound::StringBytes);
                    }
                }
                ended = true;
            }
            _ => {}
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const SMALL: Bounds = Bounds {
        bytes: 60,
        values: 4,
        strings: 2,
        string_bytes: 5,
    };

    #[test]
    fn should_accept_a_text_when_it_is_at_every_bound() {
        // given
        let text = br#"{"a":["12345","\"\\\"\\\""],"b":3}"#;

        // when
        let checked = check(text, &SMALL);

        // then
        assert_eq!(checked, Ok(()));
    }

    #[test]
    fn should_refuse_a_text_when_it_is_over_one_bound() {
        // given
        let cases: [(&[u8], Bound); 5] = [
            (&[b' '; 61], Bound::Bytes),
            (b"[1,2,3,4,5", Bound::Values),
            (b"[[[[[", Bound::Values),
            (br#"["a","b","c"]"#, Bound::Strings),
            (br#"["123456"#, Bound::StringBytes),
        ];

        for (text, bound) in cases {
            // when
            let checked = check(text, &SMALL);

            // then
            assert_eq!(checked, Err(ModelRefused::TooMuch(bound)));
        }
    }

    #[test]
    fn should_not_count_what_stands_in_a_string_when_it_looks_like_structure() {
        // given
        let text = br#"["[,[,", "\",\"["]"#;

        // when
        let checked = check(text, &SMALL);

        // then
        assert_eq!(checked, Ok(()));
    }
}
