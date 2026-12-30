//! The guard on usefulness (PREC-02, ADR 0044): `just precision small`'s figures against the pinned
//! ones of `tools/jfl-bench/precision/small.json`, `just precision lombok`'s (PROJ-06) and `just bench-complete
//! medium-without-aspectj`'s (IDX-62) each against its own beside it.
//!
//! The figures are the same on every machine (the sample, the corpus and the JDK are pinned, and no
//! deadline can pass), so the pins are values and not a history, and a second run says nothing new. The
//! allowance of a pin is what a change may cost without a word; it is not for noise.
//!
//! - A figure worse than its pin by more than the allowance fails, and so does one that is gone.
//! - One that is worse within its allowance passes and is named, so that nobody reads green as "no worse".
//! - A better one passes and says which line to write: a pin left behind would let the next drop
//!   back to it pass unseen.
//! - A figure whose pin says `same` is not of the product but of the measurement (how much was
//!   asked): any change of it fails, as the other figures are then of something else.
//!
//! What a red one means and who may accept it: `doc/bench/README.md`, "When `precision` is red".
//!
//! Pinned by: this module's tests.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::error::{Context, Result};

/// Which way a figure gets worse.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Worse {
    /// A smaller one is worse.
    Lower,
    /// A larger one is worse.
    Higher,
    /// It measures the measurement: it stays the same.
    Changed,
}

/// One figure's pin.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pin {
    /// Its value.
    pub pin: f64,
    /// Which way it gets worse.
    pub worse: Worse,
    /// By how much it may, in its own unit.
    pub allowance: f64,
}

/// The pins, by the figure's name.
pub type Pins = BTreeMap<String, Pin>;

/// What the figures say, a line each.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Judged {
    /// What fails.
    pub failures: Vec<String>,
    /// What got worse by no more than the allowance.
    pub within: Vec<String>,
    /// What got better by more than the allowance, with the line to write.
    pub rises: Vec<String>,
}

/// Rounding's share, so that a figure exactly the allowance away passes.
const ROUNDING: f64 = 1e-6;

/// Holds `figures` to `pins`.
///
/// # Errors
///
/// When there is no pin, or a figure without one: a guard of nothing, or a figure nobody holds.
pub fn judge(pins: &Pins, figures: &BTreeMap<String, f64>) -> Result<Judged> {
    if pins.is_empty() {
        return Err(crate::error::BenchError::new("precision: no pins"));
    }
    if let Some(name) = figures.keys().find(|name| !pins.contains_key(*name)) {
        return Err(crate::error::BenchError::new(format!(
            "precision: {name} has no pin"
        )));
    }
    let mut out = Judged::default();
    for (name, held) in pins {
        let Some(value) = figures.get(name) else {
            out.failures.push(format!("{name}: no value"));
            continue;
        };
        let drop = match held.worse {
            Worse::Lower => held.pin - value,
            Worse::Higher => value - held.pin,
            Worse::Changed => (value - held.pin).abs(),
        };
        let allowed = held.allowance + ROUNDING;
        if held.worse == Worse::Changed && drop > allowed {
            out.failures.push(format!(
                "{name}: {} was {}: the measurement changed, not only the product",
                value, held.pin
            ));
        } else if drop > allowed {
            out.failures.push(format!(
                "{name}: {value}, worse than its pin {} by more than {}",
                held.pin, held.allowance
            ));
        } else if drop > ROUNDING {
            out.within
                .push(format!("{name}: {value}, pinned at {}", held.pin));
        } else if -drop > allowed {
            let moved = Pin {
                pin: *value,
                ..held.clone()
            };
            out.rises.push(format!(
                "\"{name}\": {}",
                serde_json::to_string(&moved).context("encode a pin")?
            ));
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pins() -> Pins {
        serde_json::from_str(
            r#"{
              "asked": {"pin": 100.0, "worse": "changed", "allowance": 0.0},
              "proved": {"pin": 40.0, "worse": "lower", "allowance": 0.5},
              "wrong": {"pin": 2.0, "worse": "higher", "allowance": 0.5},
              "never": {"pin": 0.0, "worse": "higher", "allowance": 0.0}
            }"#,
        )
        .unwrap()
    }

    fn figures(asked: f64, proved: f64, wrong: f64, never: f64) -> BTreeMap<String, f64> {
        [
            ("asked", asked),
            ("proved", proved),
            ("wrong", wrong),
            ("never", never),
        ]
        .map(|(name, value)| (name.to_string(), value))
        .into()
    }

    #[test]
    fn should_pass_and_name_what_is_worse_when_every_figure_is_within_its_allowance() {
        // given
        let edges = [
            (figures(100.0, 40.0, 2.0, 0.0), &[][..]),
            (
                figures(100.0, 39.5, 2.5, 0.0),
                &["proved: 39.5, pinned at 40", "wrong: 2.5, pinned at 2"],
            ),
            (figures(100.0, 40.5, 1.5, 0.0), &[]),
        ];
        for (figures, within) in edges {
            // when
            let judged = judge(&pins(), &figures).unwrap();
            // then
            assert_eq!(judged.within, within, "{figures:?}");
            assert!(
                judged.failures.is_empty(),
                "{figures:?}: {:?}",
                judged.failures
            );
            assert!(judged.rises.is_empty(), "{figures:?}: {:?}", judged.rises);
        }
    }

    #[test]
    fn should_fail_when_any_one_figure_is_worse_by_more_than_its_allowance() {
        // given
        let worse = [
            ("asked", figures(99.0, 40.0, 2.0, 0.0)),
            ("asked", figures(101.0, 40.0, 2.0, 0.0)),
            ("proved", figures(100.0, 39.49, 2.0, 0.0)),
            ("wrong", figures(100.0, 40.0, 2.51, 0.0)),
            ("never", figures(100.0, 40.0, 2.0, 1.0)),
        ];
        for (name, figures) in worse {
            // when
            let judged = judge(&pins(), &figures).unwrap();
            // then
            assert_eq!(judged.failures.len(), 1, "{judged:?}");
            assert!(judged.failures[0].starts_with(name), "{judged:?}");
            assert_eq!(judged.rises, Vec::<String>::new());
        }
    }

    #[test]
    fn should_give_the_pin_to_write_when_a_figure_got_better() {
        // given
        let figures = figures(100.0, 47.25, 1.0, 0.0);
        // when
        let judged = judge(&pins(), &figures).unwrap();
        // then
        assert_eq!(judged.failures, Vec::<String>::new());
        assert_eq!(
            judged.rises,
            [
                r#""proved": {"pin":47.25,"worse":"lower","allowance":0.5}"#,
                r#""wrong": {"pin":1.0,"worse":"higher","allowance":0.5}"#,
            ]
        );
    }

    #[test]
    fn should_refuse_to_pass_when_a_figure_or_its_pin_is_missing() {
        // given
        let mut gone = figures(100.0, 40.0, 2.0, 0.0);
        gone.remove("proved");
        let mut unheld = pins();
        unheld.remove("never");
        // when
        let without_a_value = judge(&pins(), &gone).unwrap();
        let without_a_pin = judge(&unheld, &figures(100.0, 40.0, 2.0, 0.0));
        let without_pins = judge(&Pins::new(), &BTreeMap::new());
        // then
        assert_eq!(without_a_value.failures, ["proved: no value"]);
        assert!(without_a_pin.unwrap_err().to_string().contains("never"));
        assert!(without_pins.is_err());
    }

    #[test]
    fn should_hold_what_must_never_be_at_zero_when_the_committed_pins_are_read() {
        // given
        let small = (
            include_str!("../precision/small.json"),
            &[
                "asked",
                "uses_judged",
                "uses_unbound",
                "uses_importing_several",
            ][..],
        );
        let lombok = (
            include_str!("../precision/lombok.json"),
            &[
                "asked",
                "uses_judged",
                "uses_generated",
                "uses_otherwise_without_lombok",
                "uses_judged_with_lombok_only",
                "exact_judged_with_lombok_only",
                "uses_of_generated_constructors",
                "generated_constructors_proved",
                "generated_constructors_in_references",
                "names_taken_away",
                "uses_unbound",
                "uses_importing_several",
                "exact_at_unbound_uses",
            ][..],
        );
        for (text, of_the_measurement) in [small, lombok] {
            // when
            let pins: Pins = serde_json::from_str(text).unwrap();
            // then
            for name in ["wrong_proofs", "false_complete"] {
                let held = &pins[name];
                assert_eq!((held.pin, held.allowance), (0.0, 0.0), "{name}");
                assert_eq!(held.worse, Worse::Higher, "{name}");
            }
            // the names in imports, which every other proof rests on: a fall there is told by its name
            assert!(pins["imports_proved"].pin > 0.0);
            assert_eq!(pins["imports_proved"].worse, Worse::Lower);
            for name in of_the_measurement {
                assert_eq!(pins[*name].worse, Worse::Changed, "{name}");
            }
        }
        // when: what only the run with Lombok has
        let pins: Pins = serde_json::from_str(lombok.0).unwrap();
        // then: a proof that nobody has seen, and an answer that says it is whole where no file has the declaration
        for name in ["exact_not_known", "definitions_complete_at_generated"] {
            let held = &pins[name];
            assert_eq!((held.pin, held.allowance), (0.0, 0.0), "{name}");
            assert_eq!(held.worse, Worse::Higher, "{name}");
        }
        // when: the larger codebase's
        let text = include_str!("../precision/medium-without-aspectj.json");
        let pins: Pins = serde_json::from_str(text).unwrap();
        // then
        assert_eq!((pins["missed"].pin, pins["missed"].allowance), (0.0, 0.0));
        for name in ["asked_of_methods", "asked_of_fields"] {
            assert_eq!(pins[name].worse, Worse::Changed, "{name}");
        }
    }
}
