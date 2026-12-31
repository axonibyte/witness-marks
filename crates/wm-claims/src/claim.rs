//! A design is a test suite: named assertions that re-evaluate.
//!
//! Spec §06.1. The harness carried twelve comments stating a derived number --
//! spring rates, clamp forces, margins -- each computed once in a scratch
//! script and pasted in. When the material changed from PLA to PETG, one
//! sentence into a conversation, six of the twelve went wrong at once and
//! nothing in the file knew. A comment four lines above the parameter still
//! read `2.4x under yield`.
//!
//! # The dependency set is DERIVED, not declared
//!
//! A claim names the inputs it believes it uses. That declaration is exactly
//! the thing that goes stale: somebody adds a term, the list is not updated,
//! and staleness propagation then skips the claim that most needed it --
//! silently, because an incomplete list looks like a complete one.
//!
//! So [`derived_inputs`] finds the real set by PERTURBATION: move each input
//! and see whether the claim's value moves. What the claim declares is then
//! checked against what it demonstrably reads, and a mismatch is a finding in
//! both directions -- an input used and not declared is a staleness hole, and
//! one declared and not used is a claim carrying a dependency it does not
//! have.
//!
//! The same perturbation is what [`crate::dominance`] reads for sensitivity,
//! so there is one mechanism and not two accounts of which inputs matter.

use std::collections::{BTreeMap, BTreeSet};

/// Where a number came from. Spec §08.
///
/// Ordered worst to best so that "the weakest input" is a `min`, and so that
/// a derived claim inheriting the weakest of its inputs is one comparison
/// rather than a table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Provenance {
    /// Nobody measured this and nobody cited it. The most dangerous kind,
    /// because it formats identically to the others.
    Assumed,
    /// A published figure, usually a RANGE presented as a point.
    Literature,
    /// Computed from other inputs; inherits the weakest of them.
    Derived,
    /// Someone measured it on the actual material or the actual printer.
    Measured,
}

impl Provenance {
    /// How it reads in a report. `Assumed` says so however many decimals the
    /// value carries -- that is the whole point of the type.
    pub fn label(self) -> &'static str {
        match self {
            Provenance::Assumed => "assumed",
            Provenance::Literature => "literature",
            Provenance::Derived => "derived",
            Provenance::Measured => "measured",
        }
    }
}

/// One named number and everything known about how much to trust it.
#[derive(Debug, Clone, PartialEq)]
pub struct Input {
    pub value: f64,
    pub provenance: Provenance,
    /// Half-width of the plausible range, in the value's own units. A
    /// literature figure quoted as a point has one even when nobody wrote it
    /// down: PETG's modulus is 1700-2200 MPa, so a stated 2000 carries +/-250.
    pub uncertainty: Option<f64>,
    pub source: String,
}

impl Input {
    pub fn measured(value: f64, source: impl Into<String>) -> Self {
        Input {
            value,
            provenance: Provenance::Measured,
            uncertainty: None,
            source: source.into(),
        }
    }
    pub fn literature(value: f64, half_width: f64, source: impl Into<String>) -> Self {
        Input {
            value,
            provenance: Provenance::Literature,
            uncertainty: Some(half_width),
            source: source.into(),
        }
    }
    pub fn assumed(value: f64, source: impl Into<String>) -> Self {
        Input {
            value,
            provenance: Provenance::Assumed,
            uncertainty: None,
            source: source.into(),
        }
    }
}

/// The named numbers a claim may read.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Inputs(pub BTreeMap<String, Input>);

impl Inputs {
    pub fn new() -> Self {
        Inputs(BTreeMap::new())
    }

    pub fn with(mut self, name: &str, input: Input) -> Self {
        self.0.insert(name.to_string(), input);
        self
    }

    /// REFUSES A NAME THAT IS NOT THERE rather than defaulting it.
    ///
    /// A missing input defaulting to zero makes a claim evaluate to something
    /// plausible from nothing, which is the failure mode this whole layer
    /// exists to end.
    pub fn need(&self, name: &str) -> Result<f64, String> {
        self.0
            .get(name)
            .map(|i| i.value)
            .ok_or_else(|| format!("no input named `{name}`; refusing rather than assuming one"))
    }

    pub fn get(&self, name: &str) -> Option<&Input> {
        self.0.get(name)
    }

    pub fn names(&self) -> Vec<String> {
        self.0.keys().cloned().collect()
    }

    /// The same inputs with one value moved. Used by perturbation.
    pub fn perturbed(&self, name: &str, to: f64) -> Inputs {
        let mut next = self.clone();
        if let Some(i) = next.0.get_mut(name) {
            i.value = to;
        }
        next
    }
}

/// A named assertion with a range, a unit and a reason.
pub struct Claim {
    pub name: String,
    /// What the author believes this reads. CHECKED, not trusted.
    pub declared_inputs: Vec<String>,
    /// Inclusive bounds the value must fall within.
    pub range: (f64, f64),
    pub unit: String,
    /// Why these bounds. Not decoration: a range without a reason cannot be
    /// re-judged when the design changes, so it becomes folklore the moment
    /// its author moves on.
    pub because: String,
    /// How the value is computed. See [`Expression`].
    pub expression: Expression,
}

/// How a claim's value is computed, and therefore WHERE the claim lives
/// (issue 60).
///
/// # Why an enum and not a closure
///
/// A `Box<dyn Fn>` would let a claim capture a provider handle and both kinds
/// would look alike. They are not alike: one needs nothing and the other
/// cannot be evaluated without speaking to the provider. The enum makes the
/// type say so, which keeps the pure path pure -- and therefore runnable
/// wherever CI runs -- while the scad path is deliberately run, the same seam
/// `t_provider_vectors.sh` and `vectors-arms.sh` already sit on.
///
/// # Why the scad form exists at all
///
/// Spec §06.1's twelve guards are derived numbers sitting in COMMENTS in the
/// harness, six of which went stale when the material changed. A Rust
/// expression is a second home for those numbers -- the defect the claims
/// layer exists to remove, not to add to. Only an expression evaluated in the
/// model's own scope can REPLACE the comment rather than duplicate it.
pub enum Expression {
    /// Evaluated in this process. Needs nothing, and perturbation over it has
    /// f64 precision -- a detectable elasticity floor near 1e-12.
    Rust(fn(&Inputs) -> Result<f64, String>),
    /// Evaluated in the MODEL's variable and function scope, through the
    /// provider's `scad_eval`, so a claim reads `spring_t` by the name the
    /// file uses.
    ///
    /// MEASURED, AND IT IS A WEAKER INSTRUMENT: `scad_eval` returns numbers at
    /// OpenSCAD's SIX SIGNIFICANT DIGITS. A perturbation is visible only when
    /// `elasticity * probe` exceeds about 1e-6, so at the project's
    /// [`PROBE_FRACTION`] of 1e-4 the detectable elasticity floor is near
    /// 1e-2 -- ten orders of magnitude coarser than the Rust path. Driven
    /// against the real harness: `can_dia` 66 -> 66.0066 moves `bore_r` to
    /// 33.6033 and is seen; 66.000066 leaves it at 33.6 and reads as unused.
    /// A dependency set derived from a scad claim is therefore a weaker claim
    /// about the world, which is why [`crate::index::Source`] records which
    /// kind it came from.
    Scad { source: String },
}

impl Expression {
    /// Whether this expression can be evaluated without a provider.
    pub fn is_pure(&self) -> bool {
        matches!(self, Expression::Rust(_))
    }
}

/// What can compute a claim's value.
///
/// REFUSING IS A VALID IMPLEMENTATION, and [`RustOnly`] is the one that does.
/// An evaluator that cannot reach the provider must say so rather than return
/// a number it guessed or a zero it defaulted -- a claim that silently
/// evaluated to nothing would pass every range containing zero.
pub trait Evaluator {
    fn eval(&self, expression: &Expression, inputs: &Inputs) -> Result<f64, String>;
}

/// The evaluator for the pure path. Refuses a scad expression by design.
pub struct RustOnly;

impl Evaluator for RustOnly {
    fn eval(&self, expression: &Expression, inputs: &Inputs) -> Result<f64, String> {
        match expression {
            Expression::Rust(f) => f(inputs),
            Expression::Scad { source } => Err(format!(
                "this claim's expression is evaluated in the model's scope \
                 ({source:?}) and this evaluator cannot reach the provider. Refusing \
                 rather than returning a value nothing computed"
            )),
        }
    }
}

impl std::fmt::Debug for Claim {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Claim")
            .field("name", &self.name)
            .field("declared_inputs", &self.declared_inputs)
            .field("range", &self.range)
            .field("unit", &self.unit)
            .finish()
    }
}

/// What a claim is doing now.
#[derive(Debug, Clone, PartialEq)]
pub enum Status {
    Pass,
    /// Outside its range, with the distance named.
    Fail {
        by: f64,
    },
    /// Could not be evaluated. Not a pass and not a failure.
    Refused(String),
}

impl Status {
    pub fn is_pass(&self) -> bool {
        matches!(self, Status::Pass)
    }
}

/// One claim, evaluated.
#[derive(Debug, Clone, PartialEq)]
pub struct Verified {
    pub name: String,
    pub value: Option<f64>,
    pub status: Status,
    /// The inputs it DEMONSTRABLY read, found by perturbation.
    pub inputs_used: Vec<String>,
    /// The worst provenance among those inputs: what the claim is really
    /// standing on.
    pub weakest_input: Option<(String, Provenance)>,
}

/// Evaluate one claim.
pub fn verify(claim: &Claim, inputs: &Inputs) -> Verified {
    verify_with(claim, inputs, &RustOnly)
}

/// [`verify`] against a named evaluator, which is the only way a scad-sourced
/// claim can be judged (issue 60).
pub fn verify_with(claim: &Claim, inputs: &Inputs, ev: &dyn Evaluator) -> Verified {
    let value = match ev.eval(&claim.expression, inputs) {
        Ok(v) => v,
        Err(e) => {
            return Verified {
                name: claim.name.clone(),
                value: None,
                status: Status::Refused(e),
                inputs_used: Vec::new(),
                weakest_input: None,
            }
        }
    };
    if !value.is_finite() {
        return Verified {
            name: claim.name.clone(),
            value: None,
            status: Status::Refused(format!(
                "the claim evaluated to {value}, which is not a value"
            )),
            inputs_used: Vec::new(),
            weakest_input: None,
        };
    }
    // AND THE RANGE IS CHECKED TOO, not only the value (ibis's F2, extended).
    // The check above asks whether what this COMPUTED is a number; nothing
    // asked whether the bounds it was GIVEN are. A non-finite bound makes both
    // `value < lo` and `value > hi` false, so the else branch returned PASS --
    // measured: range (NaN, 5.0), (0.0, NaN) and (NaN, NaN) all passed a value
    // of 2.0, while the control range (0.0, 1.0) correctly failed it by 1.0.
    //
    // A claim whose bounds are not numbers is not a claim that passes; it is
    // one nobody can judge, which is what Status::Refused is for. This is the
    // same root as the five sort sites ibis found -- validate what you compute,
    // trust what you are handed -- and the worst-consequence instance of it,
    // because the others return a meaningless ORDER and this returned a
    // verdict.
    let (lo, hi) = claim.range;
    if !lo.is_finite() || !hi.is_finite() {
        return Verified {
            name: claim.name.clone(),
            value: Some(value),
            status: Status::Refused(format!(
                "the claim's range is ({lo}, {hi}), which is not a pair of bounds, so the                  value {value} can be neither inside it nor outside it"
            )),
            inputs_used: Vec::new(),
            weakest_input: None,
        };
    }
    let used = derived_inputs_with(claim, inputs, ev);
    let weakest = used
        .iter()
        .filter_map(|n| inputs.get(n).map(|i| (n.clone(), i.provenance)))
        .min_by_key(|(_, p)| *p);
    let status = if value < lo {
        Status::Fail { by: lo - value }
    } else if value > hi {
        Status::Fail { by: value - hi }
    } else {
        Status::Pass
    };
    Verified {
        name: claim.name.clone(),
        value: Some(value),
        status,
        inputs_used: used,
        weakest_input: weakest,
    }
}

/// How far an input is moved to see whether a claim notices, as a fraction of
/// its own value. Small enough to stay in the linear neighborhood, large
/// enough to clear floating-point noise in a chain of arithmetic.
pub const PROBE_FRACTION: f64 = 1e-4;

/// The inputs a claim DEMONSTRABLY reads, found by moving each one.
///
/// An input whose movement does not move the claim is not a dependency of it,
/// whatever the declaration says. An input that moves it IS one, whatever the
/// declaration says.
pub fn derived_inputs(claim: &Claim, inputs: &Inputs) -> Vec<String> {
    derived_inputs_with(claim, inputs, &RustOnly)
}

/// [`derived_inputs`] against a named evaluator.
///
/// THE EVALUATOR DECIDES HOW SHARP THIS IS. Over [`Expression::Rust`] the
/// comparison has f64 precision; over [`Expression::Scad`] it has OpenSCAD's
/// six significant digits, which puts the detectable elasticity floor near
/// 1e-2 at this probe. An input below that floor comes back as unread, and
/// [`crate::index::Index`] records which source a set came from for exactly
/// that reason.
pub fn derived_inputs_with(claim: &Claim, inputs: &Inputs, ev: &dyn Evaluator) -> Vec<String> {
    let base = match ev.eval(&claim.expression, inputs) {
        Ok(v) if v.is_finite() => v,
        _ => return Vec::new(),
    };
    // A ZERO-VALUED INPUT CANNOT BE PERTURBED PROPORTIONALLY, so it gets an
    // absolute step. Scaling a zero by any fraction leaves it at zero, which
    // would report every zero input as unused -- and a zero is exactly the
    // kind of value somebody passes without thinking.
    let step_for = |input: &Input| -> f64 {
        if input.value == 0.0 {
            PROBE_FRACTION
        } else {
            input.value.abs() * PROBE_FRACTION
        }
    };
    // Whether a second answer differs from a first. AN INPUT WHOSE MOVEMENT
    // MAKES THE CLAIM REFUSE IS A DEPENDENCY, and a sharp one: the claim is
    // defined only on part of that input's range. Two refusals say nothing
    // about each other, so they compare as the same answer.
    let differs = |from: &Result<f64, String>, to: &Result<f64, String>| -> bool {
        match (from, to) {
            (Ok(a), Ok(b)) if a.is_finite() && b.is_finite() => {
                (b - a).abs() > a.abs() * 1e-12 + f64::MIN_POSITIVE
            }
            (Ok(_), Err(_)) | (Err(_), Ok(_)) => true,
            _ => false,
        }
    };
    let mut used = Vec::new();
    for name in inputs.names() {
        let Some(input) = inputs.get(&name) else {
            continue;
        };
        let moved = ev.eval(
            &claim.expression,
            &inputs.perturbed(&name, input.value + step_for(input)),
        );
        if differs(&Ok(base), &moved) {
            used.push(name);
        }
    }

    // ONE INPUT AT A TIME IS BLIND TO AN INTERACTION. A claim shaped
    // (a - a0) * (b - b0), sitting at a0 and b0, does not move when a moves
    // alone -- the other factor is zero -- nor when b does, so the pass
    // above reports it as reading nothing and it lands in `Index::inert()`
    // beside the genuine constants. That is spec §10 test 5's named signal,
    // and it turned out to be a property of the probe rather than of the
    // boundary: the answer is still found by experiment on the provider's
    // answers, it just takes a joint one.
    //
    // Cheaply. Everything the pass above attributed is moved together, and
    // then everything is. If the two answers agree, the unattributed inputs
    // contributed nothing even jointly, and two evaluations settled it. If
    // they differ, each unattributed input is left out of the joint move in
    // turn: the inputs whose absence changes the answer are read, and the
    // rest are not, however many of them conspire.
    let unattributed: Vec<String> = inputs
        .names()
        .into_iter()
        .filter(|n| !used.contains(n))
        .collect();
    if !unattributed.is_empty() {
        let moved_together = |names: &[String], except: Option<&str>| -> Result<f64, String> {
            let mut probe = inputs.clone();
            for name in names {
                if Some(name.as_str()) == except {
                    continue;
                }
                if let Some(input) = inputs.get(name) {
                    probe = probe.perturbed(name, input.value + step_for(input));
                }
            }
            ev.eval(&claim.expression, &probe)
        };
        let everything = inputs.names();
        let only_attributed = moved_together(&used, None);
        let all = moved_together(&everything, None);
        if differs(&only_attributed, &all) {
            for name in unattributed {
                if differs(&all, &moved_together(&everything, Some(&name))) {
                    used.push(name);
                }
            }
        }
    }
    used.sort();
    used
}

/// What the claim says it reads against what it demonstrably reads.
#[derive(Debug, Clone, PartialEq)]
pub struct DeclarationGap {
    /// Read and not declared. A staleness hole: a change to this input would
    /// not be propagated to this claim by anything reading the declaration.
    pub undeclared: Vec<String>,
    /// Declared and not read. The claim carries a dependency it does not
    /// have, so it will be re-checked for no reason -- and, worse, somebody
    /// will believe it depends on that input.
    pub unread: Vec<String>,
}

impl DeclarationGap {
    pub fn is_clean(&self) -> bool {
        self.undeclared.is_empty() && self.unread.is_empty()
    }
}

/// Compare the declaration against the perturbation.
pub fn declaration_gap(claim: &Claim, inputs: &Inputs) -> DeclarationGap {
    declaration_gap_with(claim, inputs, &RustOnly)
}

/// [`declaration_gap`] against a named evaluator.
pub fn declaration_gap_with(claim: &Claim, inputs: &Inputs, ev: &dyn Evaluator) -> DeclarationGap {
    let used: BTreeSet<String> = derived_inputs_with(claim, inputs, ev).into_iter().collect();
    let declared: BTreeSet<String> = claim.declared_inputs.iter().cloned().collect();
    DeclarationGap {
        undeclared: used.difference(&declared).cloned().collect(),
        unread: declared.difference(&used).cloned().collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rust_expression_is_pure_and_a_scad_one_is_not() {
        fn one(_: &Inputs) -> Result<f64, String> {
            Ok(1.0)
        }
        assert!(Expression::Rust(one).is_pure());
        assert!(!Expression::Scad {
            source: "wall * 2".into()
        }
        .is_pure());
    }

    /// THE TYPE SAYS A SCAD CLAIM NEEDS A PROVIDER, and this is the arm that
    /// makes that load-bearing rather than documentary. RustOnly refuses; it
    /// does not return a zero, which would pass every range containing zero.
    #[test]
    fn the_pure_evaluator_refuses_a_scad_expression_rather_than_defaulting_it() {
        let c = Claim {
            name: "clamp_force".into(),
            declared_inputs: vec!["spring_pre".into()],
            range: (2.0, 5.0),
            unit: "N".into(),
            because: "below 2 the blade lifts; above 5 the clip creeps".into(),
            expression: Expression::Scad {
                source: "clamp_force".into(),
            },
        };
        let inputs = Inputs::new().with("spring_pre", Input::measured(1.0, "the model"));
        let v = verify(&c, &inputs);
        match v.status {
            Status::Refused(ref why) => {
                assert!(why.contains("cannot reach the provider"), "{why}");
                assert!(
                    why.contains("clamp_force"),
                    "the refusal names the expression: {why}"
                );
            }
            other => panic!("a scad claim must be refused by RustOnly, got {other:?}"),
        }
        // AND IT CARRIES NO VALUE. A refused claim with a number in it would
        // be read as a measurement by anything downstream.
        assert!(v.value.is_none());
        assert!(v.inputs_used.is_empty());
    }

    #[test]
    fn a_scad_claim_derives_no_inputs_under_the_pure_evaluator() {
        // Not an empty answer about the world -- an empty answer about what
        // this evaluator could see. index::Index records the source for
        // exactly this reason.
        let c = Claim {
            name: "x".into(),
            declared_inputs: vec!["a".into()],
            range: (0.0, 10.0),
            unit: "mm".into(),
            because: "a test".into(),
            expression: Expression::Scad {
                source: "a * 2".into(),
            },
        };
        let inputs = Inputs::new().with("a", Input::measured(1.0, "the model"));
        assert!(derived_inputs(&c, &inputs).is_empty());
    }

    /// A SUBSTITUTE EVALUATOR IS ENOUGH TO DRIVE THE SCAD PATH WITHOUT A
    /// PROVIDER, which is what keeps this arm in CI. It answers the way
    /// scad_eval does -- including the SIX-SIGNIFICANT-DIGIT rounding, which
    /// is the whole reason the scad path is a weaker instrument.
    #[test]
    fn six_significant_digits_put_a_floor_under_what_perturbation_can_see() {
        struct SixDigits;
        impl Evaluator for SixDigits {
            fn eval(&self, e: &Expression, i: &Inputs) -> Result<f64, String> {
                let raw = match e {
                    Expression::Rust(f) => f(i)?,
                    // bore_r = can_dia/2 + can_clearance, the real harness relation
                    Expression::Scad { .. } => i.need("can_dia")? / 2.0 + i.need("can_clear")?,
                };
                // OpenSCAD's own rounding, applied the way the provider does.
                let digits = 6i32 - 1 - raw.abs().log10().floor() as i32;
                let scale = 10f64.powi(digits);
                Ok((raw * scale).round() / scale)
            }
        }
        let c = Claim {
            name: "bore_r".into(),
            declared_inputs: vec!["can_dia".into(), "can_clear".into()],
            range: (0.0, 1000.0),
            unit: "mm".into(),
            because: "the bore must clear the can".into(),
            expression: Expression::Scad {
                source: "bore_r".into(),
            },
        };
        // can_dia drives bore_r with elasticity ~0.98 -- far above the floor,
        // so the ordinary probe sees it.
        let normal = Inputs::new()
            .with("can_dia", Input::measured(66.0, "the model"))
            .with("can_clear", Input::measured(0.6, "the model"));
        let seen = derived_inputs_with(&c, &normal, &SixDigits);
        assert!(seen.contains(&"can_dia".to_string()), "{seen:?}");

        // AND THE FLOOR IS REAL: an input whose elasticity is below ~1e-2
        // moves the rounded value not at all, so it reads as unread. Measured
        // against the live provider too: can_dia 66 -> 66.000066 leaves
        // bore_r at 33.6.
        let tiny = Inputs::new()
            .with("can_dia", Input::measured(66.0, "the model"))
            .with("can_clear", Input::measured(1.0e-7, "a whisper"));
        let seen2 = derived_inputs_with(&c, &tiny, &SixDigits);
        assert!(
            !seen2.contains(&"can_clear".to_string()),
            "an input below the six-digit floor must read as unread, not as absent from the \
             model: {seen2:?}"
        );
    }
    /// SPEC §10 TEST 5's SIGNAL, as a unit test rather than a plan item.
    /// docs/falsification-plan.md names this the cheapest of the four
    /// experiments and recommends it first; this is it.
    ///
    /// THE LIMIT, MEASURED. `derived_inputs` perturbs ONE INPUT AT A TIME, so
    /// it reports what a claim reads AT THIS POINT, not what it depends on in
    /// general. A claim taking the tighter of two constraints -- which is what
    /// a clearance claim does -- depends on both and is moved by only one of
    /// them at any given point. The other reads as unused.
    ///
    /// This is pinned rather than fixed because the fix is a choice the
    /// project has not made: joint perturbation costs 2^n evaluations, and
    /// declaring the dependency instead is what `declaration_gap` already
    /// compares against. What must not happen is this limit going unrecorded,
    /// because staleness propagation reads `inputs_used` and would not
    /// re-check the claim when the OTHER constraint moved.
    #[test]
    fn a_claim_reading_the_tighter_of_two_constraints_reports_only_the_active_one() {
        fn tighter(i: &Inputs) -> Result<f64, String> {
            Ok(i.need("thread_clear")?.min(i.need("can_clear")?))
        }
        let c = Claim {
            name: "tighter_of_two".into(),
            declared_inputs: vec!["thread_clear".into(), "can_clear".into()],
            range: (0.0, 10.0),
            unit: "mm".into(),
            because: "the assembly is limited by whichever clearance is smaller".into(),
            expression: Expression::Rust(tighter),
        };
        let at = Inputs::new()
            .with("thread_clear", Input::measured(0.35, "the model"))
            .with("can_clear", Input::measured(0.60, "the model"));

        // Perturbation sees only the active constraint.
        assert_eq!(derived_inputs(&c, &at), vec!["thread_clear".to_string()]);

        // AND THE OTHER ONE DEMONSTRABLY MATTERS, which is what makes this a
        // limit and not a correct answer: moving the input perturbation called
        // unused changes the claim's value.
        let moved = Inputs::new()
            .with("thread_clear", Input::measured(0.35, "the model"))
            .with("can_clear", Input::measured(0.10, "the model"));
        let before = RustOnly.eval(&c.expression, &at).expect("evaluates");
        let after = RustOnly.eval(&c.expression, &moved).expect("evaluates");
        assert_ne!(
            before, after,
            "can_clear moved the value it was reported not to reach"
        );

        // SO THE DECLARATION IS THE STRONGER STATEMENT HERE, and the gap says
        // so: `can_clear` is declared and not read, which reads as a stale
        // declaration and is actually the honest one.
        let gap = declaration_gap(&c, &at);
        assert_eq!(gap.unread, vec!["can_clear".to_string()]);
        assert!(gap.undeclared.is_empty());
    }

    use wm_mech::{Beam, End};

    /// THE HARNESS CLAIM, from spec §06.1. The blade clip's clamp force must
    /// sit in [2.0, 5.0] N: below 2 the blade lifts while cutting, above 5
    /// the clip is hard to seat and creeps under permanent load.
    fn clip_clamps() -> Claim {
        Claim {
            name: "clip_clamps".into(),
            declared_inputs: vec!["E".into(), "spring_t".into(), "spring_pre".into()],
            range: (2.0, 5.0),
            unit: "N".into(),
            because: "below 2 N the blade lifts while cutting; above 5 N the clip is hard \
                      to seat and creeps under permanent load"
                .into(),
            expression: Expression::Rust(|i| {
                let beam = Beam {
                    e_mpa: i.need("E")?,
                    l_mm: 8.9,
                    w_mm: 10.0,
                    t_mm: i.need("spring_t")?,
                    end: End::Cantilever,
                };
                Ok(beam.at(i.need("spring_pre")?)?.force)
            }),
        }
    }

    fn pla() -> Inputs {
        Inputs::new()
            .with("E", Input::literature(3500.0, 250.0, "PLA datasheet"))
            .with("spring_t", Input::measured(0.9, "calipers"))
            .with("spring_pre", Input::measured(0.350, "the model"))
            // AN INPUT NOTHING READS, present on purpose: the perturbation
            // must not report it as a dependency just because it is nearby.
            .with("bed_temp", Input::assumed(60.0, "the slicer profile"))
    }

    #[test]
    fn the_harness_claim_passes_in_pla_at_the_logged_figure() {
        let v = verify(&clip_clamps(), &pla());
        assert_eq!(v.status, Status::Pass);
        let f = v.value.expect("a value");
        assert!((f - 3.17).abs() < 0.01, "spec §06 says 3.17 N, got {f}");
    }

    /// THE PERTURBATION FINDS THE REAL SET, and `bed_temp` is not in it even
    /// though it sits in the same input table.
    #[test]
    fn the_inputs_actually_read_are_found_by_moving_them() {
        let v = verify(&clip_clamps(), &pla());
        assert_eq!(
            v.inputs_used,
            vec![
                "E".to_string(),
                "spring_pre".to_string(),
                "spring_t".to_string()
            ]
        );
        assert!(
            !v.inputs_used.contains(&"bed_temp".to_string()),
            "bed_temp is in the table and is not read"
        );
    }

    /// THE DECLARATION IS CHECKED, and a correct one comes back clean.
    #[test]
    fn a_declaration_matching_what_is_read_is_clean() {
        assert!(declaration_gap(&clip_clamps(), &pla()).is_clean());
    }

    /// AN UNDECLARED INPUT IS A STALENESS HOLE: a change to it would not
    /// reach this claim through anything reading the declaration.
    #[test]
    fn an_input_read_but_not_declared_is_named() {
        let mut c = clip_clamps();
        c.declared_inputs = vec!["spring_t".into(), "spring_pre".into()];
        let gap = declaration_gap(&c, &pla());
        assert_eq!(gap.undeclared, vec!["E".to_string()]);
        assert!(gap.unread.is_empty());
        assert!(!gap.is_clean());
    }

    /// AND ONE DECLARED BUT NOT READ is named too, in the other direction.
    #[test]
    fn an_input_declared_but_not_read_is_named() {
        let mut c = clip_clamps();
        c.declared_inputs.push("bed_temp".into());
        let gap = declaration_gap(&c, &pla());
        assert_eq!(gap.unread, vec!["bed_temp".to_string()]);
        assert!(gap.undeclared.is_empty());
    }

    /// THE WEAKEST INPUT IS WHAT THE CLAIM STANDS ON. Two measured values and
    /// one literature value make it a literature claim, and `E` is named.
    #[test]
    fn the_weakest_input_among_those_read_is_reported() {
        let v = verify(&clip_clamps(), &pla());
        assert_eq!(
            v.weakest_input,
            Some(("E".to_string(), Provenance::Literature))
        );
    }

    /// AND AN UNREAD ASSUMED INPUT DOES NOT DRAG IT DOWN. `bed_temp` is
    /// assumed and in the table; it is not what this claim stands on.
    #[test]
    fn an_assumed_input_the_claim_does_not_read_does_not_weaken_it() {
        let v = verify(&clip_clamps(), &pla());
        assert_ne!(
            v.weakest_input.as_ref().map(|(n, _)| n.as_str()),
            Some("bed_temp")
        );
    }

    /// A MISSING INPUT IS A REFUSAL, not a zero. A claim that evaluates to
    /// something plausible from nothing is the failure this layer ends.
    #[test]
    fn a_missing_input_refuses_rather_than_defaulting() {
        let thin = Inputs::new().with("E", Input::measured(3500.0, "x"));
        let v = verify(&clip_clamps(), &thin);
        match v.status {
            Status::Refused(e) => assert!(e.contains("spring_t"), "{e}"),
            other => panic!("expected a refusal, got {other:?}"),
        }
        assert_eq!(v.value, None, "a refusal carries no value");
    }

    /// A refusal is NOT a failure: they call for different actions, and
    /// collapsing them makes an unmeasurable claim look like a broken design.
    #[test]
    fn a_refusal_is_not_a_failure() {
        let thin = Inputs::new();
        let v = verify(&clip_clamps(), &thin);
        assert!(!v.status.is_pass());
        assert!(!matches!(v.status, Status::Fail { .. }));
    }

    /// OUT OF RANGE NAMES THE DISTANCE, because "it fails" and "it fails by
    /// 0.19 N" lead to different decisions.
    #[test]
    fn a_value_below_the_range_names_how_far_below() {
        let petg = pla().with("E", Input::literature(2000.0, 250.0, "PETG datasheet"));
        let v = verify(&clip_clamps(), &petg);
        match v.status {
            Status::Fail { by } => assert!((by - (2.0 - 1.81)).abs() < 0.01, "got {by}"),
            other => panic!("1.81 N is below [2.0, 5.0]; got {other:?}"),
        }
    }

    /// A ZERO-VALUED INPUT IS STILL PERTURBED. Scaling zero by a fraction
    /// leaves zero, which would report every zero input as unused -- and a
    /// zero is exactly what somebody passes without thinking.
    #[test]
    fn an_input_sitting_at_zero_is_still_found_to_be_read() {
        let c = Claim {
            name: "offset".into(),
            declared_inputs: vec!["z".into()],
            range: (-1.0, 1.0),
            unit: "mm".into(),
            because: "test".into(),
            expression: Expression::Rust(|i| Ok(i.need("z")? + 0.5)),
        };
        let inputs = Inputs::new().with("z", Input::measured(0.0, "the model"));
        assert_eq!(derived_inputs(&c, &inputs), vec!["z".to_string()]);
    }

    /// AN INPUT WHOSE MOVEMENT MAKES THE CLAIM REFUSE is a dependency, and a
    /// sharp one: the claim is defined only on part of that input's range.
    #[test]
    fn an_input_that_breaks_the_claim_when_moved_counts_as_read() {
        let c = Claim {
            name: "sharp".into(),
            declared_inputs: vec!["t".into()],
            range: (0.0, 100.0),
            unit: "x".into(),
            because: "test".into(),
            expression: Expression::Rust(|i| {
                let t = i.need("t")?;
                if t > 1.0 {
                    return Err("t past its domain".into());
                }
                Ok(t)
            }),
        };
        let inputs = Inputs::new().with("t", Input::measured(1.0, "the model"));
        assert_eq!(derived_inputs(&c, &inputs), vec!["t".to_string()]);
    }

    /// Provenance orders worst-first so the weakest is a `min`, and `assumed`
    /// says so however many decimals the value carries.
    #[test]
    fn provenance_orders_worst_first_and_labels_itself() {
        assert!(Provenance::Assumed < Provenance::Literature);
        assert!(Provenance::Literature < Provenance::Derived);
        assert!(Provenance::Derived < Provenance::Measured);
        assert_eq!(Provenance::Assumed.label(), "assumed");
    }

    /// THE WORST-CONSEQUENCE INSTANCE OF IBIS'S F2, and the reason it is worth
    /// its own cell: the five sort sites returned a meaningless ORDER, and this
    /// one returned a VERDICT. A non-finite bound makes both `value < lo` and
    /// `value > hi` false, so the else branch answered PASS.
    ///
    /// MEASURED BEFORE THE FIX: ranges (NaN, 5.0), (0.0, NaN) and (NaN, NaN)
    /// all returned Pass for a value of 2.0, while the control range (0.0, 1.0)
    /// correctly returned Fail { by: 1.0 } -- so the comparison worked and the
    /// NaN simply fell through it.
    #[test]
    fn a_claim_whose_range_is_not_a_pair_of_bounds_is_refused_not_passed() {
        fn t_of(i: &Inputs) -> Result<f64, String> {
            i.get("t")
                .map(|x| x.value)
                .ok_or_else(|| "no t".to_string())
        }
        let inputs = Inputs::new().with("t", Input::measured(2.0, "calipers"));
        let probe = |range: (f64, f64)| Claim {
            name: "probe".into(),
            declared_inputs: vec!["t".into()],
            range,
            unit: "mm".into(),
            because: "a probe".into(),
            expression: Expression::Rust(t_of),
        };
        for range in [
            (f64::NAN, 5.0),
            (0.0, f64::NAN),
            (f64::NAN, f64::NAN),
            (f64::INFINITY, 5.0),
        ] {
            let v = verify(&probe(range), &inputs);
            match v.status {
                Status::Refused(ref why) => assert!(
                    why.contains("bounds"),
                    "refused without naming the bounds: {why}"
                ),
                other => panic!("range {range:?} answered {other:?} instead of refusing"),
            }
        }
        // CONTROLS, both directions, or the above passes against a verify that
        // refuses every claim: a finite range still passes AND still fails.
        assert!(
            matches!(verify(&probe((0.0, 5.0)), &inputs).status, Status::Pass),
            "a value inside a finite range no longer passes"
        );
        assert!(
            matches!(
                verify(&probe((0.0, 1.0)), &inputs).status,
                Status::Fail { .. }
            ),
            "a value outside a finite range no longer fails"
        );
    }
}
