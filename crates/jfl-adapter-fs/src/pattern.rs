//! One line of an ignore file as Git's `wildmatch` reads it, written as globs `ignore` reads the
//! same way (IDX-42).
//!
//! `ignore`'s globs have braces (`{A,B}.java`), which Git's have not, and differ in what a run of three
//! stars, a class that never closes or a `\` at the end means: each hid a file Git shows. So a line is
//! parsed here by Git's rules (`parse_path_pattern` in its `dir.c`, `dowild` in its `wildmatch.c`) and
//! written again with every literal escaped and every class spelled as the bytes it matches. The
//! matching stays `ignore`'s, linear in the path whatever the pattern.
//!
//! Git's own reading changed once for good between 2.32, the oldest that jfl takes at its word, and
//! 2.56, and the installed one may be of either side: a run of stars right after a plain name
//! (`lib**/x`) crossed directories until 2.52 and is one star since ([`Part::NameThenDirs`]). The old
//! reading matches all that the new one does, so a line that hides is read the new way and a `!` line
//! the old way: no Git shows a file that is hidden here.
//! Git 2.34.0 alone is not followed: there `!a/**/` also shows the files right in the directories it
//! matches, which 2.34.1 took back as a regression; to list them would undo what every other Git hides.
//!
//! With `core.ignoreCase` (IDX-43) `wildmatch` lowers each letter of the path and each plain one of the
//! pattern, but none behind a `\` or in a class: `\A` and `[A]` then match nothing, and `[!A]` anything.
//!
//! Pinned by: `tests/ignores.rs`, against the installed Git, and for both readings whatever Git that is
//! (`should_hide_only_what_every_git_hides_when_stars_follow_a_name`).

use jfl_application::source_tree::NameCase;

/// What a line of an ignore file says.
#[derive(Debug)]
pub(crate) enum Line {
    /// Nothing: blank, a comment, or a pattern no path matches.
    Nothing,
    /// The lines for `GitignoreBuilder::add_line` that together match what it matches.
    Globs(Vec<String>),
    /// A pattern that no glob here is known to match as Git does.
    Unknown,
}

/// A part of a pattern.
#[derive(Clone)]
enum Part {
    Literal(u8),
    Slash,
    /// `?`
    Any,
    /// `*`, or a longer run that crosses no directory.
    Star,
    /// A run of two stars or more that is all there is between two slashes: any directories.
    Dirs,
    /// Such a run at the end of a name with no wildcard before it. Git before 2.52 compares that name
    /// first and then reads the rest as a pattern of its own: `lib**/x` is `lib`, then `**/x`. Later ones
    /// keep the name's last character with the rest (`match_pathname`), so the run is a [`Part::Star`].
    NameThenDirs,
    /// The bytes it matches.
    Class(Box<[bool; 256]>),
}

/// Reads `line`, given without its line end. With [`NameCase::Ignored`] the globs are for a matcher that
/// ignores the case of ASCII letters.
pub(crate) fn read(line: &[u8], case: NameCase) -> Line {
    // Git reads a line as a C string.
    let line = line.split(|byte| *byte == 0).next().unwrap_or_default();
    if line.starts_with(b"#") {
        return Line::Nothing;
    }
    let line = trimmed(line);
    let (sign, pattern) = match line.strip_prefix(b"!") {
        Some(pattern) => ("!", pattern),
        None => ("", line),
    };
    let (end, pattern) = match pattern.strip_suffix(b"/") {
        Some(pattern) => ("/", pattern),
        None => ("", pattern),
    };
    // A pattern without a slash is matched with the name alone, at any depth.
    let names = !pattern.contains(&b'/');
    let pattern = pattern.strip_prefix(b"/").unwrap_or(pattern);
    let widest = !sign.is_empty();
    let readings = parts(pattern, names, widest, case).map_or_else(Vec::new, readings);
    if !readings.iter().all(|parts| matches_a_path(parts)) {
        // Behind the name of a `NameThenDirs` the old Git can match an empty name with the slash it stopped at.
        return if readings.len() > 1 {
            Line::Unknown
        } else {
            Line::Nothing
        };
    }
    if readings.is_empty() {
        return Line::Nothing;
    }
    let start = if names { "/**/" } else { "/" };
    let globs = readings.iter().map(|parts| {
        let glob = glob(parts)?;
        Some(format!("{sign}{start}{glob}{end}"))
    });
    globs
        .collect::<Option<_>>()
        .map_or(Line::Unknown, Line::Globs)
}

/// `line` without the spaces at its end; one after a `\` stays, as does everything before a `\` that
/// ends the line.
fn trimmed(line: &[u8]) -> &[u8] {
    let mut kept = 0;
    let mut bytes = line.iter().enumerate();
    while let Some((at, byte)) = bytes.next() {
        match byte {
            b' ' => {}
            b'\\' => match bytes.next() {
                Some((at, _)) => kept = at.saturating_add(1),
                None => return line,
            },
            _ => kept = at.saturating_add(1),
        }
    }
    line.get(..kept).unwrap_or(line)
}

/// The parts of `pattern`, matching what it does in some Git (`widest`) or in every one; `None` when it
/// can match nothing: a class or an escape that does not end, or an escaped capital where case is
/// ignored.
fn parts(pattern: &[u8], names: bool, widest: bool, case: NameCase) -> Option<Vec<Part>> {
    let mut parts = Vec::new();
    let mut rest = pattern;
    let mut plain = true;
    while let Some((byte, after)) = rest.split_first() {
        rest = after;
        match byte {
            b'/' => parts.push(Part::Slash),
            b'?' => parts.push(Part::Any),
            b'\\' => {
                let (byte, after) = after.split_first()?;
                rest = after;
                parts.push(match byte {
                    b'/' => Part::Slash,
                    b'A'..=b'Z' if case == NameCase::Ignored => return None,
                    byte => Part::Literal(*byte),
                });
            }
            b'[' => {
                let (set, after) = class(after, case)?;
                rest = after;
                parts.push(Part::Class(Box::new(set)));
            }
            b'*' => {
                while let Some(after) = rest.strip_prefix(b"*") {
                    rest = after;
                }
                let long = rest.len() < after.len();
                let whole = matches!(parts.last(), None | Some(Part::Slash));
                let escaped = rest.starts_with(b"\\/");
                let ends = rest.is_empty() || rest.starts_with(b"/") || escaped;
                if names || !long || !ends || !(whole || plain && widest) {
                    parts.push(Part::Star);
                } else if escaped {
                    // Only a bare slash after the run may stand for no directory at all.
                    parts.extend([Part::Star, Part::Slash, Part::Dirs]);
                } else if whole {
                    parts.push(Part::Dirs);
                } else {
                    parts.push(Part::NameThenDirs);
                }
            }
            byte => parts.push(Part::Literal(*byte)),
        }
        plain &= !matches!(byte, b'?' | b'*' | b'[' | b'\\');
    }
    Some(parts)
}

/// The patterns without a [`Part::NameThenDirs`] that together match what `parts` do.
fn readings(parts: Vec<Part>) -> Vec<Vec<Part>> {
    let mut halves = parts.splitn(2, |part| matches!(part, Part::NameThenDirs));
    let (Some(name), Some(mut rest)) = (halves.next(), halves.next()) else {
        return vec![parts];
    };
    // `lib**/**/x` says no more than `lib**/x`.
    while let [Part::Slash, Part::Dirs, below @ ..] = rest {
        rest = below;
    }
    // The name goes on up to a slash and any directories follow it, or none do.
    let dirs = [name, &[Part::Star, Part::Slash, Part::Dirs], rest].concat();
    let none = match rest.split_first() {
        Some((_, below)) => [name, below].concat(),
        None => [name, &[Part::Star]].concat(),
    };
    vec![dirs, none]
}

/// Whether a path can match: none has an empty name in it.
fn matches_a_path(parts: &[Part]) -> bool {
    let mut names = parts.split(|part| matches!(part, Part::Slash));
    names.all(|name| !name.is_empty())
}

/// The bytes the class matches that `after` holds the rest of, behind its `[`, and what follows it.
/// `None` when it does not end or names no known class of characters: Git then matches nothing. The
/// same steps as `dowild`'s.
fn class(after: &[u8], case: NameCase) -> Option<([bool; 256], &[u8])> {
    let ignored = case == NameCase::Ignored;
    let mut set = [false; 256];
    let mut add = |from: u8, to: u8| {
        for byte in from..=to {
            if let Some(member) = set.get_mut(usize::from(byte)) {
                *member = true;
            }
        }
    };
    let negated = matches!(after.first(), Some(b'!' | b'^'));
    let mut rest = after.get(usize::from(negated)..)?;
    // The byte a `-` makes a range from, if one may.
    let mut from = None;
    loop {
        let (byte, tail) = rest.split_first()?;
        rest = tail;
        from = match (byte, from) {
            (b'\\', _) => {
                let (byte, tail) = rest.split_first()?;
                rest = tail;
                add(*byte, *byte);
                Some(*byte)
            }
            (b'-', Some(from)) if rest.first().is_some_and(|next| *next != b']') => {
                let (mut to, mut tail) = rest.split_first()?;
                if *to == b'\\' {
                    (to, tail) = tail.split_first()?;
                }
                rest = tail;
                add(from, *to);
                if ignored {
                    // A small letter is in the range when its capital is.
                    (from..=*to)
                        .filter(u8::is_ascii_uppercase)
                        .map(|byte| byte.to_ascii_lowercase())
                        .for_each(|byte| add(byte, byte));
                }
                None
            }
            (b'[', _) if rest.starts_with(b":") => {
                let name = rest.get(1..)?;
                let end = name.iter().position(|byte| *byte == b']')?;
                match name.get(..end)?.strip_suffix(b":") {
                    Some(class) => {
                        let class = match class {
                            b"upper" if ignored => b"alpha",
                            class => class,
                        };
                        let holds = named(class)?;
                        (0..=0x7f).filter(holds).for_each(|byte| add(byte, byte));
                        rest = name.get(end.checked_add(1)?..)?;
                        None
                    }
                    None => {
                        add(b'[', b'[');
                        Some(b'[')
                    }
                }
            }
            (byte, _) => {
                add(*byte, *byte);
                Some(*byte)
            }
        };
        if let Some(tail) = rest.strip_prefix(b"]") {
            rest = tail;
            break;
        }
    }
    if ignored {
        // Git asks with the small letter only.
        for capital in b'A'..=b'Z' {
            let small = set.get(usize::from(capital.to_ascii_lowercase())).copied();
            if let (Some(member), Some(small)) = (set.get_mut(usize::from(capital)), small) {
                *member = small;
            }
        }
    }
    for (byte, member) in set.iter_mut().enumerate() {
        *member = *member != negated && byte != 0 && byte != usize::from(b'/');
    }
    set.contains(&true).then_some((set, rest))
}

/// The ASCII characters of the class `[:name:]`, as Git's own `ctype` has them.
fn named(name: &[u8]) -> Option<fn(&u8) -> bool> {
    Some(match name {
        b"alnum" => u8::is_ascii_alphanumeric,
        b"alpha" => u8::is_ascii_alphabetic,
        b"blank" => |byte| matches!(byte, b' ' | b'\t'),
        b"cntrl" => u8::is_ascii_control,
        b"digit" => u8::is_ascii_digit,
        b"graph" => u8::is_ascii_graphic,
        b"lower" => u8::is_ascii_lowercase,
        b"print" => |byte| matches!(byte, b' '..=b'~'),
        b"punct" => u8::is_ascii_punctuation,
        b"space" => |byte| matches!(byte, b' ' | b'\t' | b'\n' | b'\r'),
        b"upper" => u8::is_ascii_uppercase,
        b"xdigit" => u8::is_ascii_hexdigit,
        _ => return None,
    })
}

/// The glob that matches what `parts` do; `None` when it cannot be written.
fn glob(parts: &[Part]) -> Option<String> {
    let mut text = Vec::new();
    for part in parts {
        match part {
            Part::Literal(byte) => literal(*byte, &mut text),
            Part::Slash => text.push(b'/'),
            Part::Any => text.push(b'?'),
            Part::Star => text.push(b'*'),
            Part::Dirs => text.extend(b"**"),
            Part::Class(set) => spell(set, &mut text)?,
            Part::NameThenDirs => return None,
        }
    }
    String::from_utf8(text).ok()
}

/// Writes `byte` so that it stands for itself.
fn literal(byte: u8, text: &mut Vec<u8>) {
    match byte {
        // `add_line` takes a `\` before the last slash for that slash's escape.
        b'\\' => text.extend(b"[\\]"),
        byte if byte.is_ascii() && !byte.is_ascii_alphanumeric() => text.extend([b'\\', byte]),
        byte => text.push(byte),
    }
}

/// Writes the class of the bytes in `set`; `None` for one no glob spells: some of the bytes of
/// characters outside ASCII, or `!` and `^` alone.
fn spell(set: &[bool; 256], text: &mut Vec<u8>) -> Option<()> {
    let (ascii, others) = set.split_at_checked(0x80)?;
    let negated = others.contains(&true);
    if negated && others.contains(&false) {
        return None;
    }
    let members: Vec<u8> = (1..0x80)
        .zip(ascii.iter().skip(1))
        .filter(|(byte, member)| **member != negated && *byte != b'/')
        .map(|(byte, _)| byte)
        .collect();
    match members.as_slice() {
        [] => {
            text.push(b'?');
            return Some(());
        }
        [byte] if !negated => {
            literal(*byte, text);
            return Some(());
        }
        [b'!', b'^'] if !negated => return None,
        _ => {}
    }
    text.extend(if negated { b"[!".as_slice() } else { b"[" });
    // A `]` stands for itself first, a `-` first or last, a `!` and a `^` anywhere but first.
    let (marks, plain): (Vec<u8>, Vec<u8>) = members
        .into_iter()
        .partition(|byte| matches!(byte, b']' | b'-' | b'!' | b'^'));
    let mark = |byte: u8| marks.contains(&byte).then_some(byte);
    let dash_first = plain.is_empty() && mark(b']').is_none();
    text.extend(mark(b']'));
    text.extend(mark(b'-').filter(|_| dash_first));
    for run in plain.chunk_by(|a, b| a.checked_add(1) == Some(*b)) {
        match run {
            [first, _, .., last] => text.extend([*first, b'-', *last]),
            run => text.extend(run),
        }
    }
    text.extend(mark(b'!'));
    text.extend(mark(b'^'));
    text.extend(mark(b'-').filter(|_| !dash_first));
    text.push(b']');
    Some(())
}
