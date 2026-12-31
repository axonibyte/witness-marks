# Layer W on the wire — workflow, on the studio

Four tools beside Layer V on `witness-marks-studio`: `project.parts`,
`project.stale`, `job.start`, `job.status`. The studio's tripwire moves from
five to nine.

## What is grounded, and what is said instead of discovered

`project.parts` wraps the parts logic `wm-provider` already carried for the
harness's hand-maintained export loop: declared names, `show_<name>` flags,
supplied module names, in that order, each part saying which route found it.
An empty list comes with a warning naming the three routes, because an empty
list is what was found and not a model with no parts.

`project.stale` has only one grounded source for "what was derived from this
model, and from which bytes": what THIS server did. The provider publishes no
manifest of its exports and the core has no export tool, so `exports` is
null and the description says so rather than letting a caller find out. The
journal is appended by Layer V (every ok render, with the envelope's
provenance) and Layer 5 (every verified claim, hashing the model's bytes
itself because a claim's answer carries no envelope). An entry is stale when
its hash is not the model's hash now; a model with nothing recorded is said
so, and an empty journal is named as a restarted server. Unknown is not
current -- `wm-provider::project`'s rule, kept.

The journal compares exactly the envelope's `model_hash`, which is why the
model-hash fix (bb882ec) landed first: until then that hash was the hash of
the model's PATH, and `project.stale` would have called every edited model
current.

`job.start` and `job.status` are the one piece with no prior art to wrap.
A job runs one tool of either server on a thread with a provider of its own
(the provider handle is thread-local). A tool nobody owns is refused at
start, `job.*` cannot be a job, the oldest finished jobs are pruned past 64
and running ones never are, and an unknown id is refused rather than
reported running.

## A test-suite finding, twice

Both the journal and the job table began as bare statics. The suite runs in
parallel: the prune test filled the table past the bound and evicted another
test's finished job; a view test's render landed in the journal between one
stale test's `clear()` and its read. Both became types with one global
instance, and the tests that need isolation own theirs. The production code
did not change; the tests stopped lying about what they had measured.

## The mutants

| mutant | what it falsifies |
| --- | --- |
| `stale-empty-journal-reads-current` | an empty journal answering with no warning, which reads as a current project |
| `stale-edited-model-reads-current` | the hash comparison inverted: an edited model's artifacts reported current |
| `job-unknown-id-answers-running` | an id nobody started reported as running |
| `job-start-accepts-job-tools` | `job.start` starting itself |
| `jobs-prune-never-drops` | the finished-job bound never enforced |
| `parts-empty-list-silent` | an empty parts list with nothing said about the three routes |
| `journal-records-refusals` | a refused answer journaled as a derived artifact |

Seven recorded, seven killed, each by the cell named in its `expect-fail`.
