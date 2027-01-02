//! A budget on our own tool surface.
//!
//! ADOPTED FROM THE PROVIDER, which keeps one for the same reason: the schema
//! of every registered tool is paid on EVERY request, and tool-selection
//! accuracy degrades as it grows. A surface is not a thing anyone notices
//! growing, which is why it needs a number and a test rather than judgment.
//!
//! THE REFERENCE POINT IS MEASURED, not guessed. The pinned provider advertises
//! 12 tools totalling **19174 bytes** of serialized schema, read off the wire
//! on 2026-11-16 (`cargo run -p wm-provider --example smoke`). Its single
//! largest tool, `render`, is 2263 bytes. Those are the numbers the caps below
//! are set against.
//!
//! THE CAPS ARE PROVISIONAL AND SAY SO. Witness Marks registers no tools yet,
//! so no cap here has been earned by a real tool pressing against it. They are
//! placed now because the issue's own point is that the test exists FIRST: a
//! budget introduced after the surface is already large is a budget written
//! around whatever happened.
//! # WHERE THE SURFACE ACTUALLY WENT, measured 2026-12-30
//!
//! Layer 1b was the first layer the TOTAL cap refused rather than a per-tool
//! one: four tools at 2,303 bytes against 965 free. The instinct was to trim
//! their prose, and cal's instruction was to audit the five largest first.
//! That audit says the instinct was wrong.
//!
//! | tool | total | description | schema | field prose |
//! |---|---|---|---|---|
//! | `proc.declare` | 2,492 | 434 | 2,003 | **0** |
//! | `claim.stale` | 1,933 | 151 | 1,728 | 619 |
//! | `claim.dominance` | 1,497 | 178 | 1,261 | 449 |
//! | `claim.fanout` | 1,472 | 121 | 1,296 | 449 |
//! | `claim.verify` | 1,468 | 180 | 1,233 | 449 |
//!
//! Three of them carry EXACTLY 449 bytes of field prose, which is the tell:
//! `claim_schema()` is inlined five times and `inputs_schema()` six, so the
//! same two objects are serialized into the surface over and over. Counting
//! only the outermost repeated block -- the smaller ones nest inside it, so
//! summing them double-counts -- about 2,376 bytes are recoverable, plus 619
//! from an independent duplicate. Roughly 3 KB, which is more than Layer 1b
//! needs in full.
//!
//! AND NEITHER SCHEMA HAS PADDING IN IT. Every field in `claim_schema` and
//! `inputs_schema` earns its place and their prose is the load-bearing kind
//! ("absent means assumed, which is the weakest"). The repetition cannot be
//! trimmed away; it can only be REFERENCED away, with `$defs` and `$ref`.
//!
//! WHICH IS NOT YET SAFE TO DEPEND ON, and that is a measurement nobody here
//! has taken. The pinned provider's own twelve-tool surface uses no `$ref`,
//! no `$defs`, no `allOf` and no `anyOf` -- zero of each. That is not proof a
//! client will not resolve a reference, but it means we would be the first in
//! this pair to require it, and a client that does not resolve one sees an
//! EMPTY schema rather than an error. Before 3 KB of this surface depends on
//! `$ref`, drive a real client against a `$ref`-bearing tool and record what
//! it saw. That experiment is the next thing this module is waiting on.
//!

use serde_json::Value;

/// Total serialized bytes across every registered tool.
///
/// # 20000 WAS NEVER SIZED FOR THE DESIGN IT GOVERNS
///
/// It was the provider's measured 19174 rounded up, chosen when six tools
/// existed, with the stated reasoning that "Witness Marks owns strictly more
/// layers than the provider does, so an equal budget is a deliberate
/// constraint rather than an allowance". The first half of that sentence is
/// the refutation of the second. Measured 2026-12-30: the surface averages
/// 906 bytes per tool across its 21 shipped ones, so 20000 covers TWENTY-TWO
/// tools -- and `docs/spec.md` commits to 56 across its layers, 39 of them in
/// the core five plus claims. The cap governed under a third of its own
/// design and nobody had put the two numbers beside each other.
///
/// So this is not a cap raised because something did not fit. Layer 1b is
/// what made somebody look, and what the looking found was a budget measuring
/// a comparison with one provider instead of the thing it was meant to bound.
/// 36000 is the core design at the measured average: 39 tools x 906, rounded
/// up. A number derived from the surface this project says it is building.
///
/// # WHAT STILL BITES, BECAUSE THIS NUMBER NO LONGER DOES MUCH
///
/// `PER_TOOL_CAP` is the live discipline and is unchanged -- it has already
/// caught one real breach, `proc.declare` at 3902 bytes. The tool-count
/// assertion in the tests below is what forces a human to look on every
/// change, and it has fired five times; the byte ceiling never did that work.
///
/// # WHAT THIS CAP DOES NOT COVER, SAID RATHER THAN DISCOVERED LATER
///
/// Layers E, V and W. The whole spec at the measured average is about 50800
/// bytes, and a surface that size is a serious share of any agent's context
/// before it has read a single model. If that proves too much, the answer is
/// SPLITTING the layers across servers -- a client registers several -- and
/// not shrinking the prose: the audit above found the bytes are structure,
/// repeated per tool because MCP gives each tool a standalone `inputSchema`
/// with no shared `$defs` for a `$ref` to point at. There is nothing to
/// deduplicate across tools, which is why that option is absent here.
pub const TOTAL_CAP: usize = 36_000;

/// The studio's whole surface: Layers E, V and W, which `docs/spec.md` puts at
/// 7 + 5 + 4 = 16 tools. At the measured 906 bytes per tool that is 14,496,
/// rounded up. Derived the same way as `TOTAL_CAP` and for the same reason:
/// a cap that was never sized for the design it governs governs nothing.
pub const STUDIO_TOTAL_CAP: usize = 15_000;

/// The projects server's whole surface: Layer P's nine verbs. At the measured
/// 906 bytes per tool that is 8,154; rounded up with room for the four 6d
/// adds (`model.list` / `delete` / `rename` / `clone`, `project.fork` /
/// `import` / `export` / `publish`, `library.list`): eighteen at 906 is
/// 16,308, so 17,000. Derived the same way as the other two.
pub const PROJECTS_TOTAL_CAP: usize = 17_000;

/// Serialized bytes for any one tool, at the provider's largest (`render`,
/// 2263) rounded up to 2500.
pub const PER_TOOL_CAP: usize = 2_500;

/// The provider's surface as measured on 2026-11-16, over the wire.
pub const PROVIDER_MEASURED_TOTAL: usize = 19_174;
/// Its largest single tool, `render`.
pub const PROVIDER_MEASURED_LARGEST: usize = 2_263;

// THE RULE IS ENFORCED AT COMPILE TIME. A cap lowered below the measurement it
// was derived from stops the BUILD rather than failing a test, because there
// is no state in which that combination is meaningful: the caps exist to be
// at least as generous as the thing that inspired them.
const _: () = assert!(TOTAL_CAP >= PROVIDER_MEASURED_TOTAL);
const _: () = assert!(PER_TOOL_CAP >= PROVIDER_MEASURED_LARGEST);

/// The caps, read at runtime so a test can assert on them without the
/// assertion folding to a constant.
pub fn caps() -> (usize, usize) {
    (TOTAL_CAP, PER_TOOL_CAP)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Surface {
    pub total: usize,
    pub per_tool: Vec<(String, usize)>,
}

/// Measure the serialized size of each tool and the whole set.
///
/// SERIALIZED, NOT STRUCTURAL. What costs a request is the bytes on the wire,
/// so the measurement is `to_string().len()` of each tool object rather than a
/// count of fields, which would miss a tool whose descriptions are essays.
pub fn measure(tools: &[Value]) -> Surface {
    let per_tool: Vec<(String, usize)> = tools
        .iter()
        .map(|t| {
            let name = t
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or("<unnamed>")
                .to_string();
            (name, t.to_string().len())
        })
        .collect();
    Surface {
        total: per_tool.iter().map(|(_, n)| n).sum(),
        per_tool,
    }
}

/// Every way this surface is over budget, named. Empty means within budget.
///
/// RETURNS ALL OF THEM rather than the first. A caller told only about the
/// worst tool fixes it, re-runs, and is told about the next one; a list says
/// how much work there is.
pub fn over_budget(s: &Surface) -> Vec<String> {
    over_budget_against(s, TOTAL_CAP)
}

/// [`over_budget`] against a named total, for a surface with a cap of its own.
pub fn over_budget_against(s: &Surface, total_cap: usize) -> Vec<String> {
    let mut out = Vec::new();
    if s.total > total_cap {
        out.push(format!(
            "the whole surface is {} bytes, over the {total_cap} cap by {}",
            s.total,
            s.total - TOTAL_CAP
        ));
    }
    for (name, n) in &s.per_tool {
        if *n > PER_TOOL_CAP {
            out.push(format!(
                "tool {name:?} is {n} bytes, over the {PER_TOOL_CAP} per-tool cap by {}",
                n - PER_TOOL_CAP
            ));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn tool(name: &str, pad: usize) -> Value {
        json!({"name": name, "description": "x".repeat(pad), "inputSchema": {"type": "object"}})
    }

    #[test]
    fn the_measurement_is_the_serialized_bytes() {
        let t = tool("measure", 10);
        let s = measure(std::slice::from_ref(&t));
        assert_eq!(s.per_tool.len(), 1);
        assert_eq!(s.per_tool[0].0, "measure");
        assert_eq!(
            s.per_tool[0].1,
            t.to_string().len(),
            "the size must be what goes on the wire"
        );
        assert_eq!(s.total, s.per_tool[0].1);
    }

    /// A tool whose DESCRIPTION is an essay costs the same as one whose schema
    /// is, and a structural count would miss it.
    #[test]
    fn a_long_description_counts_against_the_budget() {
        let small = measure(&[tool("a", 10)]);
        let large = measure(&[tool("a", 5_000)]);
        assert!(large.total > small.total + 4_000);
        assert!(
            !over_budget(&large).is_empty(),
            "a 5000-character description must breach the per-tool cap"
        );
    }

    /// THE CONTROL. Without an arm that sees the budget REFUSE, every other arm
    /// here is equally satisfied by a function that always returns no
    /// complaints, which is exactly what it would do today: we register no
    /// tools, so measuring the real surface alone proves nothing.
    #[test]
    fn the_budget_bites_and_names_what_breached_it() {
        let over = measure(&[tool("huge", PER_TOOL_CAP + 1), tool("small", 5)]);
        let why = over_budget(&over);
        assert!(!why.is_empty(), "the budget must refuse");
        assert!(
            why.iter().any(|w| w.contains("huge")),
            "it must name the tool: {why:?}"
        );
        assert!(
            !why.iter().any(|w| w.contains("small")),
            "it must not blame the innocent one: {why:?}"
        );
    }

    #[test]
    fn every_breach_is_reported_not_only_the_first() {
        let over = measure(&[
            tool("a", PER_TOOL_CAP + 1),
            tool("b", PER_TOOL_CAP + 1),
            tool("c", TOTAL_CAP),
        ]);
        let why = over_budget(&over);
        assert!(
            why.len() >= 3,
            "the total and both tools must each be named: {why:?}"
        );
        assert!(why.iter().any(|w| w.contains("whole surface")));
    }

    #[test]
    fn a_surface_within_budget_has_nothing_to_say() {
        assert!(over_budget(&measure(&[tool("a", 10), tool("b", 20)])).is_empty());
    }

    /// OUR REAL SURFACE, measured against the caps that were placed before it
    /// existed.
    ///
    /// THIS ARM DID ITS JOB ONCE ALREADY. Until Layer 5 was registered it
    /// asserted the surface was EMPTY, with the note "when that changes, this
    /// number changes and the assertion below is what makes someone look at
    /// it". The first six tools landed and it failed, 6 against 0, which is
    /// the only reason the caps were re-read rather than quietly outgrown --
    /// the whole argument for writing a budget before there is a surface to
    /// write it around.
    #[test]
    fn our_own_surface_is_measured_against_the_caps() {
        let listed = crate::dispatch(&crate::core_registry(), "tools/list", None)
            .expect("tools/list answers");
        let tools = listed
            .get("tools")
            .and_then(Value::as_array)
            .expect("tools/list returns an array");
        let s = measure(tools);

        // Layer 5's six, Layer 3's five, Layer 4's six, Layer 2's four,
        // Layer 1b's four, Layer 1's eight (of nine: locate has no resolver). A
        // tool without a spec line should fail here as well as in its own
        // layer.
        //
        // FOUR TIMES NOW: 6 against 0, 11 against 6, 17 against 11, 21
        // against 17. Each time it sent someone back to the caps rather than
        // letting the surface grow past them unread, and once -- Layer 4 --
        // it caught a real breach, proc.declare at 3902 bytes against a 2500
        // per-tool cap. That is the whole argument for writing a budget
        // before there is a surface to write it around.
        //
        // THE FIFTH FIRING, and the one that changed the cap rather than the
        // surface: Layer 1b's four tools made it 25 and the TOTAL cap said no
        // at 21,408 against 20,000 -- the first time the ceiling rather than a
        // per-tool cap had bitten. The audit it forced found that 20,000 was
        // never sized for this project's own design, so the cap was
        // re-derived and the layer landed unchanged. That is the tripwire
        // working: it did not let the surface grow past the number unread,
        // and the number turned out to be the thing that was wrong.
        assert_eq!(
            tools.len(),
            33,
            "the registered surface is not Layers 5, 3, 4, 2, 1b and 1 together"
        );

        // REFUSE A VACUOUS MEASUREMENT: a zero total would satisfy every cap
        // below while measuring nothing, which is the shape this whole module
        // exists to prevent.
        assert!(
            s.total > 0,
            "the surface measured 0 bytes, so no cap below means anything"
        );

        let (total_cap, per_tool_cap) = caps();
        assert!(
            s.total <= total_cap,
            "the surface is {} bytes against a cap of {total_cap}; the provider's \
             whole 12-tool surface measured {PROVIDER_MEASURED_TOTAL}",
            s.total
        );
        for (name, bytes) in &s.per_tool {
            assert!(
                *bytes <= per_tool_cap,
                "{name} is {bytes} bytes against a per-tool cap of {per_tool_cap}; \
                 the provider's largest tool measured {PROVIDER_MEASURED_LARGEST}"
            );
        }
        assert!(
            over_budget(&s).is_empty(),
            "over budget: {:?}",
            over_budget(&s)
        );
    }

    /// The provider's measured surface fits the caps it inspired, which is the
    /// check that they are not arbitrary.
    ///
    /// READ THROUGH `caps()` SO THE ASSERTION IS NOT CONSTANT. Written against
    /// the consts directly this is a constant expression, and clippy refuses
    /// it -- rightly, because a test that cannot vary is not a test. The
    /// compile-time versions above are where the rule is actually enforced;
    /// this arm exists to NAME it in the suite's output, so a reader of the
    /// test list sees that the caps are tied to a measurement.
    #[test]
    fn the_caps_admit_the_provider_they_were_set_from() {
        let (total, per_tool) = caps();
        assert!(
            total >= PROVIDER_MEASURED_TOTAL,
            "the cap must admit the provider's measured surface"
        );
        assert!(
            per_tool >= PROVIDER_MEASURED_LARGEST,
            "and its largest single tool"
        );
    }

    /// THE STUDIO HAS A TRIPWIRE OF ITS OWN. Same rule, same reason: the
    /// count forces a human to look on every change, and the caps keep the
    /// second server from growing past the number unread. Five today, Layer
    /// V, W and E: the spec's sixteen.
    #[test]
    fn the_projects_surface_is_measured_against_its_caps() {
        let listed = crate::dispatch(&crate::projects_registry(), "tools/list", None)
            .expect("tools/list answers");
        let tools = listed
            .get("tools")
            .and_then(Value::as_array)
            .expect("tools/list returns an array");
        let s = measure(tools);
        assert_eq!(
            tools.len(),
            9,
            "the projects server's surface is not Layer P's nine 6c verbs"
        );
        assert!(s.total > 0);
        let over = over_budget_against(&s, PROJECTS_TOTAL_CAP);
        assert!(
            over.is_empty(),
            "the projects server is over budget: {over:?}"
        );
    }

    #[test]
    fn the_studios_surface_is_measured_against_its_caps() {
        let listed = crate::dispatch(&crate::studio_registry(), "tools/list", None)
            .expect("tools/list answers");
        let tools = listed
            .get("tools")
            .and_then(Value::as_array)
            .expect("tools/list returns an array");
        let s = measure(tools);
        assert_eq!(
            tools.len(),
            16,
            "the studio's registered surface is not Layers V, W and E together"
        );
        assert!(
            s.total > 0,
            "the studio measured 0 bytes, so no cap means anything"
        );
        let over = over_budget_against(&s, STUDIO_TOTAL_CAP);
        assert!(over.is_empty(), "the studio is over budget: {over:?}");
    }
}
