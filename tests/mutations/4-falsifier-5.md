# Spec §10 test 5, the cheapest experiment, run

`docs/falsification-plan.md` named the one piece of the plan that could be
done at once: construct a claim with a deliberate interaction term and confirm
it lands in `Index::inert()`, because `derived_inputs` moves one input at a
time and `(a - a0) * (b - b0)` at its roots moves for neither alone.

## What happened

It did land there. The recorded mutant below is the single-input pass by
itself -- the code as it stood -- and under it the constructed claim is inert
beside the genuine constants, which is the test's own named signal.

Then the probe was extended rather than the boundary moved. Everything the
single pass attributed is moved together, then everything is; if those two
answers agree the unattributed inputs did nothing even jointly, and two
evaluations settled it. If they differ, each unattributed input is left out
of the joint move in turn, and the ones whose absence changes the answer are
read. A three-way term and a bystander are separated this way too, and so is
the mixed shape where one input is read alone and two only together.

Nothing behind the provider's answers was needed. Test 5 stands unfired for
the second time, and for the second time the signal reported was a property
of the instrument, not of the boundary.

## The mutants

| mutant | what it falsifies |
| --- | --- |
| `claims-interaction-unread` | the joint probe skipped: the interaction claim goes back to reading nothing, and the cell that constructs it dies |
