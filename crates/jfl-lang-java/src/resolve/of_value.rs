//! The members that a name behind a value may be, where the value's type is proved and the member is not (PREC-13): several
//! take the number of arguments, or a type above that no file declares, or a generator, may have one that comes first.
//!
//! **It proves nothing.** What is found here is `possible`, and likely, in place of every member of the view by the name:
//! those of the one type, that it declares or inherits, which take the number of arguments. The type itself is found as for a
//! proof ([`Resolver::prove`]), with nothing passed over.
//!
//! None is offered where another is meant as far as can be told: where the type has none that takes the arguments' number, and
//! below a type that no file declares where the cached JARs say that it has the name, or no method takes the literals
//! ([`super::fit`]).
//!
//! Pinned by: `jfl-composition`'s `tests/definitions/of_value.rs`.

use jfl_application::library_names::LibraryNames;
use jfl_application::resolver::OfValue;
use jfl_application::scope_facts::java::JavaSiteSyntax;
use jfl_domain::ReferenceSite;

use super::prove::{Above, Construct};
use super::{Member, Resolver};

impl Resolver<'_, '_> {
    /// What the name at `site` of `file`, whose text is `text`, may be behind a value whose type is proved. Asked where nothing
    /// else is known of it.
    pub(crate) fn of_value(
        &self,
        libraries: &LibraryNames,
        (file, text): (u32, &str),
        site: &ReferenceSite,
        syntax: &JavaSiteSyntax,
    ) -> Option<OfValue> {
        if self.may_lack(file) {
            return None;
        }
        let placed = self.place(file, site, syntax)?;
        let member = match placed.construct {
            Construct::MemberCallInBody => Member::Method,
            Construct::MemberNameInBody => Member::Field,
            _ => return None,
        };
        let owner = self.type_before(file, &placed, syntax, Above::Read)?;
        let name = self.file(file)?.summary.str(site.name);
        let arity = site.shape.has_arity().then_some(site.arity.0);
        let mut members = self.members(owner.hit, name, member);
        members
            .hits
            .retain(|&hit| arity.is_none_or(|arity| self.applicable(hit, arity)));
        if members.hits.is_empty() || self.cut() {
            return None;
        }
        let fits = || {
            let held = self.held_above(libraries, file, site, (owner.hit, member));
            self.fits(held, text, site, &members.hits)
        };
        if members.outside && !fits() {
            return None;
        }
        Some(OfValue {
            hits: members.hits,
            outside: members.outside,
            evidence: owner.evidence,
        })
    }
}
