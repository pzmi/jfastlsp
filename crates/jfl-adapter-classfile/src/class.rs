//! A class file's supertypes and the names of its members (JVMS 4.1 to 4.7), its member types from `InnerClasses` (4.7.6).

use std::collections::BTreeSet;

use jfl_application::library_indexer::{Allowance, LibraryError, LibraryType, cost_of_name};

const PRIVATE: u16 = 0x0002;

/// Reads a class file from the front. `None` from any of its methods is a file that ends too soon.
struct Reader<'b> {
    bytes: &'b [u8],
    at: usize,
}

impl<'b> Reader<'b> {
    fn take(&mut self, len: usize) -> Option<&'b [u8]> {
        let end = self.at.checked_add(len)?;
        let taken = self.bytes.get(self.at..end)?;
        self.at = end;
        Some(taken)
    }

    fn u1(&mut self) -> Option<u8> {
        self.take(1)?.first().copied()
    }

    fn u2(&mut self) -> Option<u16> {
        Some(u16::from_be_bytes(self.take(2)?.try_into().ok()?))
    }

    fn u4(&mut self) -> Option<u32> {
        Some(u32::from_be_bytes(self.take(4)?.try_into().ok()?))
    }

    /// Steps over the attributes of a class or a member.
    fn skip_attributes(&mut self) -> Option<()> {
        for _ in 0..self.u2()? {
            self.take(2)?;
            let len = self.u4()?;
            self.take(usize::try_from(len).ok()?)?;
        }
        Some(())
    }
}

/// An entry of the constant pool, of the two kinds that are asked for.
#[derive(Clone, Copy)]
enum Constant<'b> {
    Utf8(&'b [u8]),
    Class(u16),
    Other,
}

/// The constant pool, by index; index 0 is nothing.
struct Pool<'b> {
    constants: Vec<Constant<'b>>,
    /// The most bytes of a name.
    longest: usize,
}

impl<'b> Pool<'b> {
    fn read(from: &mut Reader<'b>, longest: usize) -> Option<Self> {
        let count = usize::from(from.u2()?);
        // An entry takes three bytes at least, so a short file with a high count allocates no more than it could hold.
        let most = from.bytes.len().checked_div(3)?.saturating_add(1);
        let mut pool = Vec::with_capacity(count.min(most));
        pool.push(Constant::Other);
        while pool.len() < count {
            let tag = from.u1()?;
            let (constant, len) = match tag {
                1 => {
                    let len = from.u2()?;
                    (Constant::Utf8(from.take(usize::from(len))?), 0)
                }
                7 => (Constant::Class(from.u2()?), 0),
                8 | 16 | 19 | 20 => (Constant::Other, 2),
                15 => (Constant::Other, 3),
                3 | 4 | 9..=12 | 17 | 18 => (Constant::Other, 4),
                5 | 6 => (Constant::Other, 8),
                _ => return None,
            };
            from.take(len)?;
            pool.push(constant);
            if matches!(tag, 5 | 6) {
                // A `long` and a `double` take two places.
                pool.push(Constant::Other);
            }
        }
        Some(Self {
            constants: pool,
            longest,
        })
    }

    /// A name; `None` for one over the cap, which is not looked at. One that is not UTF-8 is refused: class files write a NUL and a character past U+FFFF otherwise, and no
    /// library's name has either.
    fn name(&self, at: u16) -> Option<&'b str> {
        match self.constants.get(usize::from(at))? {
            Constant::Utf8(bytes) if bytes.len() <= self.longest => {
                core::str::from_utf8(bytes).ok()
            }
            _ => None,
        }
    }

    /// Whether the constant is this text, or a class of this name.
    fn is(&self, at: u16, name: &str) -> bool {
        let text = |at: u16| self.constants.get(usize::from(at));
        match text(at) {
            Some(Constant::Class(at)) => {
                matches!(text(*at), Some(Constant::Utf8(bytes)) if *bytes == name.as_bytes())
            }
            Some(Constant::Utf8(bytes)) => *bytes == name.as_bytes(),
            _ => false,
        }
    }

    fn class(&self, at: u16) -> Option<&'b str> {
        match self.constants.get(usize::from(at))? {
            Constant::Class(name) => self.name(*name),
            _ => None,
        }
    }
}

/// Adds what the class file `bytes` says to `out`, the cost of each name taken first; `None` when it is broken, is not of the
/// type `name` or has a name of more than `longest` bytes, and `out` then has a part of it.
pub(crate) fn read_into(
    bytes: &[u8],
    of: (&str, usize),
    out: &mut LibraryType,
    left: &mut Allowance,
) -> Result<Option<()>, LibraryError> {
    let mut spent = None;
    let read = names(bytes, of, out, &mut |name, names| {
        if !names.contains(name) {
            spent = left.take_names(cost_of_name(name)).err();
            if spent.is_some() {
                return None;
            }
            names.insert(name.into());
        }
        Some(())
    });
    spent.map_or(Ok(read), Err)
}

/// Goes over the class file and gives each name to `keep`, with the set that it belongs in; `None` ends it.
fn names(
    bytes: &[u8],
    (name, longest): (&str, usize),
    out: &mut LibraryType,
    keep: &mut impl FnMut(&str, &mut BTreeSet<Box<str>>) -> Option<()>,
) -> Option<()> {
    let mut from = Reader { bytes, at: 0 };
    if from.u4()? != 0xCAFE_BABE {
        return None;
    }
    // The version: what is read here has been the same since the first.
    from.take(4)?;
    let pool = Pool::read(&mut from, longest)?;
    from.take(2)?;
    if pool.class(from.u2()?)? != name {
        return None;
    }
    let superclass = from.u2()?;
    // `Object` has none.
    if superclass != 0 {
        keep(pool.class(superclass)?, &mut out.supertypes)?;
    }
    for _ in 0..from.u2()? {
        keep(pool.class(from.u2()?)?, &mut out.supertypes)?;
    }
    for (names, mut private) in [
        (&mut out.fields, Some(&mut out.private_fields)),
        (&mut out.methods, None),
    ] {
        for _ in 0..from.u2()? {
            let access = from.u2()?;
            let name = pool.name(from.u2()?)?;
            from.take(2)?;
            from.skip_attributes()?;
            // `<init>` and `<clinit>` are no names that a call writes.
            if access & PRIVATE == 0 {
                if !name.starts_with('<') {
                    keep(name, names)?;
                }
            } else if let Some(private) = &mut private {
                keep(name, private)?;
            }
        }
    }
    for _ in 0..from.u2()? {
        let attribute = from.u2()?;
        let len = usize::try_from(from.u4()?).ok()?;
        let mut within = Reader {
            bytes: from.take(len)?,
            at: 0,
        };
        if pool.is(attribute, "InnerClasses") {
            member_types(&mut within, &pool, name, out, keep)?;
        }
    }
    (from.at == bytes.len()).then_some(())
}

/// The member types of the class `of`. The attribute has every nested class that the file names: those of other classes, and
/// local and anonymous ones, which have no class around them or no name.
fn member_types<'b>(
    from: &mut Reader<'b>,
    pool: &Pool<'b>,
    of: &str,
    out: &mut LibraryType,
    keep: &mut impl FnMut(&str, &mut BTreeSet<Box<str>>) -> Option<()>,
) -> Option<()> {
    for _ in 0..from.u2()? {
        from.take(2)?;
        let (outer, name, access) = (from.u2()?, from.u2()?, from.u2()?);
        if outer == 0 || name == 0 || !pool.is(outer, of) {
            continue;
        }
        let names = if access & PRIVATE == 0 {
            &mut out.member_types
        } else {
            &mut out.private_types
        };
        keep(pool.name(name)?, names)?;
    }
    (from.at == from.bytes.len()).then_some(())
}
