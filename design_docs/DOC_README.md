# Inker Documentation Index

Inker turns an address into a document a host can show: it selects and
orchestrates the engine for a resource, runs the reader and smolweb lanes,
lays the result out on the document canvas, renders the smolweb and lexes text
for highlighting. It is the engine controller; Mere's engine consumes the RDF
it emits and the host decides what to keep.

## Required reading order

1. [DOC_POLICY.md](DOC_POLICY.md) — the canonical core and the Inker addendum.
2. `inker_docs/` — the engine controller (index below).
3. `nematic_docs/` — the smolweb engine and knot composition (index below).
4. `verso_docs/` — rendering surfaces and the engine flip (index below).

Entries below are copied from Mere's DOC_README. Entries whose files did not
come across in the 2026-11-07 cut are dropped.

## inker_docs/ — the engine controller

It describes `crates/inker/`: `inker`, `document-canvas`, the scrying/graft/weld
engine adapters.

### inker_docs/research/

- [web_surface_contract_assessment](inker_docs/research/2026-09-03_web_surface_contract_assessment.md)
  (the neutral `webcue`/`wgpu-cue` contract is implemented and published;
  Genet/Servo and Turnstone have bounded Metal, Vulkan, Wayland and physical
  IBus receiving evidence at their recorded sources. Other native bindings,
  physical CJK methods, human accessibility and physical device-loss gates
  retain their separate qualification. September's extraction assessment
  remains historical; Mere/Inker owns orchestration above the shared boundary.)

### inker_docs/implementation_strategy/

- [Presentation engines](inker_docs/implementation_strategy/2026-10-28_presentation_engines_plan.md) covers routing, engine changes, shared controls, the block resolver and the link activation and Gemtext inspection proofs. [Gemini Pelt](inker_docs/implementation_strategy/2026-10-28_presentation_engines_plan.md#q6-gemini-pelt) adds typed selection for held responses. **D1 to D3 ruled 2026-12-23**: Turnstone hosts the picker, the flip is library-only without its cookie carrier, and the engine adapters stay separate crates. **D4, 2027-01-02**: the flip is revived with Turnstone as its host.
- [lua_evaluator_plan](inker_docs/implementation_strategy/2026-11-21_lua_evaluator_plan.md) — **Every phase met, 2026-11-23: `script-rhai` is removed; Knot, Scenograph and Turnstone run on Lua (`lua eval`, `lua-command`, `.lua` readings); `rhai` resolves nowhere in the family; scripts are held to a 16 MiB heap through didgeridoo's bounded run (D34, D36), and Lua is timed against Rhai (Findings 35)**: Lua on didgeridoo (the piccolo fork) replaced Rhai (D1). One crate, `script-didge`, behind the `BlockEvaluator` and `ValueEngine` seams, bounded by the VM's fuel. Old `rhai` fences and `.rhai` readings are refused with a message naming the Lua form (D27). `script-rustpython` is an experiment, unpublished and outside the default build (D47, 2026-12-23).

## nematic_docs/ — the smolweb engine and knot composition

It describes `crates/nematic/` (`nematic`, `illume`).

### nematic_docs/implementation_strategy/

- [smolweb_fidelity_plan](nematic_docs/implementation_strategy/2026-10-28_smolweb_fidelity_plan.md) — **cut 2026-10-28**: WS2 trust, Micron lanes 1 and 4, Turnstone S1 to S3, fetch actor adoption and Q6 reader selection. **D1 ruled 2026-12-23**: the trust descriptor and per-call pin store are Errand's, the file store is Graphshell's, and the pin store overwrite is repaired first.
- [micron_navigation_plan](nematic_docs/implementation_strategy/2026-10-28_micron_navigation_plan.md) — **cut 2026-10-28**: A1's Turnstone half and R1; keeps its decisions.
- [polyglot_knot_design](nematic_docs/implementation_strategy/2026-05-08_polyglot_knot_design.md)
  (**retirement ruled 2026-12-12**, implementation open): historical
  format spec; carry protocol blocks, transclusion and guarded evaluation
  into native Djot and Markdown readers. The proposed shared resolver
  registry remains a capability proposal independent of the file format.

## verso_docs/ — rendering surfaces and the engine flip

It describes the engine flip, which is the `flip` module of `crates/inker/inker`
(`api`, `orchestrator`, `scry`, and the `genet-donor` feature). The docs keep
their own root because the charter is a separate argument.

### verso_docs/technical_architecture/

- [compatibility_view_charter](verso_docs/technical_architecture/2026-06-10_compatibility_view_charter.md)
  (**charter decision (Mark, 2026-06-10)**, pre-implementation: verso reborn as
  the engine-flip / compatibility-view seam — portable view-state carriers and
  the one-hop invariant, minted at the first genet→scrying flip. **Amended
  2026-12-23** by `presentation-engines D2`: no session layer. **Amended
  2027-01-02** by D4: revived, with Turnstone as its host.)
