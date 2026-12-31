//! Small archives with changes to what their headers say.

use jfl_testkit::contracts::library_indexer::{ClassFile, Member};
use jfl_testkit::fixtures::jar::{Entry, class, jar};

use super::Rng;

/// The types of the small archives and the one field of each.
const ONE_FIELD: [(&str, &[Member]); 4] = [
    (
        "p/A",
        &[Member {
            name: "a",
            private: false,
        }],
    ),
    (
        "p/B",
        &[Member {
            name: "b",
            private: false,
        }],
    ),
    (
        "p/C",
        &[Member {
            name: "c",
            private: false,
        }],
    ),
    (
        "p/D",
        &[Member {
            name: "d",
            private: false,
        }],
    ),
];

/// A small archive with one to three changes to what its headers say, its class files `p/A`, `p/B`, … of one field each.
pub(crate) fn changed_archive(seed: u64) -> Vec<u8> {
    let mut rng = Rng(seed);
    let entry = |rng: &mut Rng, at: usize| {
        let (name, fields) = ONE_FIELD[at];
        let bytes = class(&ClassFile {
            entry: "",
            name,
            supertypes: &["java/lang/Object"],
            fields,
            methods: &[],
            types: &[],
        });
        let deflated =
            (rng.below(2) == 0).then(|| miniz_oxide::deflate::compress_to_vec(&bytes, 6));
        Entry {
            deflated,
            ..Entry::new(&format!("{name}.class"), bytes)
        }
    };
    let count = rng.below(4).saturating_add(1);
    let entries: Vec<Entry> = (0..count).map(|at| entry(&mut rng, at)).collect();
    let mut bytes = jar(&entries);
    // Where each header begins, and how long it is without its name.
    let mut headers = Vec::new();
    for (mark, len) in [
        (b"PK\x01\x02", 46),
        (b"PK\x03\x04", 30),
        (b"PK\x05\x06", 22),
    ] {
        let marks = bytes
            .windows(4)
            .enumerate()
            .filter(|(_, four)| four == mark);
        headers.extend(marks.map(|(at, _)| (at, len)));
    }
    for _ in 0..=rng.below(3) {
        let (header, len) = rng.of(&headers);
        let at = header
            .saturating_add(rng.below(len))
            .min(bytes.len().saturating_sub(2));
        match rng.below(8) {
            0..=2 => bytes[at] = u8::try_from(rng.below(64)).unwrap(),
            3 => bytes[at] ^= 1 << rng.below(8),
            4 => bytes[at] = bytes[at].wrapping_add(1),
            5 => bytes[at] = bytes[at].wrapping_sub(1),
            // What another header of the kind says there, or what stands anywhere else.
            6 => {
                let kind: Vec<_> = (headers.iter())
                    .filter(|other| other.1 == len)
                    .copied()
                    .collect();
                let other = rng.of(&kind).0.saturating_add(at.saturating_sub(header));
                let two = [
                    bytes[other],
                    bytes[other.saturating_add(1).min(bytes.len().saturating_sub(1))],
                ];
                bytes[at..at.saturating_add(2)].copy_from_slice(&two);
            }
            // The name behind the header.
            _ => {
                let at = header.saturating_add(len).saturating_add(rng.below(9));
                if let Some(byte) = bytes.get_mut(at) {
                    *byte = rng.of(b"/.pABCD\\");
                }
            }
        }
    }
    match rng.below(8) {
        // What stands before the archive, and what follows it.
        0 => drop(bytes.splice(..0, *b"#!/bin/sh\n")),
        1 => bytes.extend(b"\0\0"),
        2 => {
            let at = bytes.len().saturating_sub(2);
            bytes[at] = 5;
            bytes.extend(b"notes");
        }
        _ => {}
    }
    bytes
}
