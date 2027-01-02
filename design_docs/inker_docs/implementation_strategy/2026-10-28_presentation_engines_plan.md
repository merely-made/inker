# Presentation engines: routing, the flip, shared receiving and the block resolver

**Status 2027-01-01.** The offline annotation comparison uses Oxigraph
0.6 from the family fork. It expands to the same dataset without an
external request. The shared minimum is Rust 1.101.
See `mere/design_docs/mere_docs/implementation_strategy/2026-12-22_standards_scale_plan.md`,
D40, D43, D75 and D77.

**Status 2027-01-02.** [D4](#decisions) revives the flip, which D2 had
parked. [F1](#f1-a-host-that-fires-the-flip) and [F2](#f2-the-form-layer)
carry address, scroll and form values from Genet to Scry in Turnstone.
F3 to F5 are open again and not started.

**Status 2026-12-28.** [Q6, Gemini Pelt](#q6-gemini-pelt) has a typed reader
decision and a held response path. Turnstone tests the receiving host.

**Status 2026-12-26.** [Q4](#q4-retained-link-activation) compares both
retained adapters. [Q5](#q5-gemtext-heading-inspection) compares the direct
reader with its public Cue binding.

**Status:** 2026-10-28: cut from `2026-06-15_engine_picker_and_pluggability_plan.md`, `2026-06-23_genet_scrying_flipcarrier_plan.md`, `2026-10-22_shared_surface_receiving_plan.md` and `2026-06-13_polyglot_block_resolver_plan.md`, archived in `archive_docs/2026-10-28/`. The library halves are built: `EngineRoutePolicy` and `is_surface_engine` in `inker::routing`, the Graft and Weld `SurfaceEngine` impls, `inker::flip` behind the `genet-donor` feature, the page capture contract at the Inker boundary, and bounded Genet, Pelt and Graphshell shared receiving. Open: every host-facing picker phase (no host has carried them since meerkat left), a host that fires the flip, a real flip-back, concrete native browser receiving with its platform qualification, and the polyglot block resolver, which is plan-only.

**Status 2026-12-12:** R8 library adapters updated. Native host behavior, actual device replacement and physical IME remain Turnstone gates.

**Status 2026-12-23:** D1 to D3 ruled. Turnstone hosts the picker, so the host surfaces of R1 to R4 are its work under its own plans and this plan keeps their library seams. The flip is library-only: F1 to F5 are parked and its cookie carrier is to be removed. The engine adapters stay separate crates. Open questions 1 and 2 are answered. Nothing is built under these rulings yet.

**Status 2026-12-24:** D2's Inker half is done in `bed2c03`: the session layer is out of `inker::flip`. Graphshell's `cookies_flip.rs` is not yet removed, and that commit records that it breaks `mere-fetch`'s default `flip` feature until it is.

**For:** Deciding which engine presents a piece of content and what survives a change of engine. It holds the picker's unbuilt phases, the surface-engine tier (Scry, Weld, Graft), the flip between a document engine and a surface engine, the shared receiving surface through which hosts take controls and frames from either tier, and the unified resolver that would make knot blocks polyglot. The rulings that opened it: Mark's 2026-06-15 activation decision (a global default plus a per-session override), the compatibility-view charter's split (picking is inker, carrying state is the flip), and the 2026-10-22 decision that `wgpu-cue` owns neutral receiving while browser-specific host extensions stay explicit.
Not here:
- Turnstone's concrete Servo consumer, its pixel qualification and the complete Turnstone product UI migration: `turnstone/design_docs/2026-11-02_browser_surface_implementation_plan.md`, in the Turnstone repository.
- The native session store's durable, partitioned and script-integration cookie follow-ons and its flip-back SESSION import: the ranged fetch plan (`2026-09-20_ranged_fetch_plan.md`) receives the session store's open items. The import cannot start before F4 here.
- Wasmtime currency under the resolver's wasm seam (B3 sits on wasmtime 45): the workspace hygiene plan's dependency currency lanes.

Receipts from this plan's runs go to `archive_docs/<date>/`, never into this
plan (DOC_POLICY §8). Evidence that matters is a test in the repository or a
line in Findings.

## Constraints

From the engine picker plan (`archive_docs/2026-10-28/2026-06-15_engine_picker_and_pluggability_plan.md`):
- Picking an engine is inker routing; texture plumbing is scry, graft and weld with netrender compose and the constellation actors; carrying state across a swap is the flip. In-product words stay plain ("compatibility view", "flip", "open in <engine>"); `verso` and `inker` are crate names, not UI words (:44-51).
- Availability is one predicate, `is_available(id) = registry.contains(id) && enabled(id)`. An engine not in the build is not registered; one in the build but deactivated is registered, never routed to, and spawns no actor or producer (:76-80).
- Activation scope is a global default plus a per-session override. Graph scope is reserved, not built (:81).
- Two tiers: tier 1 (`Engine`, portable `EngineDocument`, wasm32-safe, always in) and tier 2 (`SurfaceEngine`, GPU `SurfaceFrame`, native only, one cargo feature per surface-engine crate) (:59-66, 82).
- An unhandled scheme keeps `host.external-protocol` as its fallback and becomes legible rather than changed. A `file://` address feeds the same routing through a content sniffer; local files are not special (:83-84).
- Activation reaping goes through the capability-gated action bus when that lands; until then it is a direct host operation with a diagnostic (:187).

From the flip plan (`archive_docs/2026-10-28/2026-06-23_genet_scrying_flipcarrier_plan.md`):
- One hop: no secondary to secondary. Primaries (genet, nematic) implement `FlipDonor`; secondaries (scry, weld, graft) implement `FlipBack` and never `FlipDonor`; every engine receives (:96-100, 171-177, 212).
- Every state layer degrades and never blocks (:104). Session is carried once, at flip time; a continuous session mirror is rejected as a tarpit (:213). The ceiling is the same page, session and place, never the same running program (:150-151, 213-214).
- Downloads stay outside the flip (:43-45).

From shared surface receiving (`archive_docs/2026-10-28/2026-10-22_shared_surface_receiving_plan.md`):
- No capability claims an operation merely because its supplier provides it. The browser binding refuses common operations it cannot represent and never upgrades native accessibility or composition support; engine and factory accessibility stays Opaque until its owner qualifies and declares a concrete capability (:28-35, 69-73; and `archive_docs/2026-10-28/2026-06-15_engine_picker_and_pluggability_plan.md:325-326`).
- Raw borrowed native handles are not promoted to move-owned shared frames without a custody proof (:31-33).
- Render polling must not wait for GPU completion; private quality observations are not consumed by the embedding host or another producer (:21-24).
- Pelt keeps acquisition, resource delivery, history and engine routing; Graphshell keeps its portable scene extension and selected-content ownership (:11-13, 75-80).
- Receiving consumers resolve one `document-session-api` source. Patch tables are not inherited, so every Git Genet receiving workspace needs the root patch (:49-51, 64-67).

From the polyglot resolver plan (`archive_docs/2026-10-28/2026-06-13_polyglot_block_resolver_plan.md`):
- Own notes resolve per setting; a received knot renders every resolvable block as inert source until explicit consent, through one gate in the registry (:172-174).
- Determinism stays for policy, not content. Scripts and queries generate content and never make trust decisions; acceptance and brokering policy stays declarative data evaluated by Rust (:175-178).
- Every spliced block carries its provenance and is never silent (:179-181).
- No native binaries for diagrams (the browser-reach rule); the wasm kind is native and desktop only, and the browser build reports it unavailable (:127-130, 157-161, 167-168).
- Shell surfacing stays gated; each kind demos in a probe first (:17-20, 190-192).
- Out of scope: a general graph query language, browser wasm (a no-JIT interpreter is separate research), shelling to native diagram binaries, the consent UI, and policy-as-script (:194-199).

## Phases

### R1. Per-host override editor and per-session toggle (picker Phase 2b)
The engine manager shipped only a global toggle. This phase is the `per_host_overrides` editor (a host text field and an engine choice) and a per-session toggle. An explicit "in build / absent" row is cosmetic. `per_host_overrides` and `route_filtered` survive in `inker::routing`; pandect keeps the `disabled_engines` settings field, which nothing outside pandect reads.
- Done when: the source states none; the deferred scope is the editor and the per-session toggle.
- Needs: a host to draw the engine manager (open question 1); session manifest wiring before per-session state persists.
- Rulings: picker decisions 1 and 2.
- From: `archive_docs/2026-10-28/2026-06-15_engine_picker_and_pluggability_plan.md:140-141, 150-152, 187`; `archive_docs/2026-10-28/2026-06-15_engine_picker_and_pluggability_plan.md:4-20`

### R2. No-handler state and local files (picker Phase 4)

For the [document contract](#q4-retained-link-activation), keep the selected
engine and any skipped candidate with the route decision in
[routing.rs](../../../crates/inker/inker/src/routing.rs). Distinguish
disabled from absent only when the host supplies registration and activation
separately. The existing boolean filter establishes only unavailability.
Test the same matching reader disabled, absent and enabled, preserving
fallback order. [Q6](#q6-gemini-pelt) exercises this with a restricted
inventory after acquisition.

Surface `engine.route_degraded` in the picker, add an "open externally" affordance, and put a `file://` content sniffer (extension and magic bytes) in front of `EngineRouteRequest.content_type`. The default policy already routes `text/html` and `application/xhtml+xml` to `genet.web` whatever the scheme, so the HTML half arrived with the Phase 0 reconcile.
- Done when: opening a local `.md` routes to nematic.markdown, a local `.html` to genet, and an unhandled scheme shows the explicit "no engine / open externally" state.
- Needs: a host (open question 1).
- Rulings: picker decisions 4 and 5.
- From: `archive_docs/2026-10-28/2026-06-15_engine_picker_and_pluggability_plan.md:172-174`; `archive_docs/2026-10-28/2026-06-15_engine_picker_and_pluggability_plan.md:83-84, 109-113`

### R3. SurfaceEngine registry fold-in and the scrying tile tails (picker Phase 5)
Phase 0 routed the pin through the policy, but surface construction still binds the concrete `PlatformWebSurfaceProducer` and so bypasses the `SurfaceEngine` registry, dropping the WebView2 handle-handoff protocol that the type-erased lane omits. `ScryingTileEngine` over a host-supplied `ProducerFactory` is the Scry tier-2 engine, and the Graft and Weld engines already implement `SurfaceEngine`. The archived scrying tile plan's tails travel with the fold-in: X2's chrome round-trip, X3's durable pin (pandect's `compat_mode` as source of truth), X4 on macOS and Linux, overlay scrollbars, the frame-arrival wake and `content_generation`, and the modular integration plan's S6 (web content through scrying). Pelt is the nearest live host; it hosts scrying surfaces.
- Done when: the source states none; it names the registry construction replacing the concrete producer bind as the Phase 5 companion to the graft and weld engines.
- Needs: a host (open question 1).
- Rulings: S50 (the picker stays active and may take the fold-in).
- From: `archive_docs/2026-10-28/2026-06-15_engine_picker_and_pluggability_plan.md:176-178, 248, 254-256`; `archive_docs/2026-10-28/2026-07-03_archived_plan_tails_plan.md:949-961`

### R4. Build tier
Feature-gate the tier-2 engine crates and prove a tier-1-only build compiles and runs, routing tier-2 schemes to the fallback. This is the wasm and PWA shape proven on the desktop build.
- Done when: a build without scry, weld and graft compiles and runs, with tier-2 schemes reaching the fallback.
- Needs: -
- Rulings: picker decision 3.
- From: `archive_docs/2026-10-28/2026-06-15_engine_picker_and_pluggability_plan.md:180, 82`

### R5. Engine profile wiring and per-session escalation
The path-resolution primitive in pandect's `engine_profile_store.rs` is called by nothing outside pandect; v0b, per-engine profile wiring, is unbuilt. The multi-graph activation plan's per-session engine-profile escalation waited on v0b, and the picker's activation scope mirrors the persona, session and graph tiering of that boundary.
- Done when: the source states none.
- Needs: open question 3.
- Rulings: picker decision 2; S54 (the engine profile boundary plan was retired and v0b parked here).
- From: `archive_docs/2026-10-28/2026-07-03_archived_plan_tails_plan.md:573-575, 1076-1079`; `archive_docs/2026-10-28/2026-06-15_engine_picker_and_pluggability_plan.md:31, 68, 81`

### R6. register-viewer harvest
The `register-viewer` declarations (accessibility, security, storage and history capabilities, not the live mime table) were found latent and unwired. The plan set them apart as a small follow-up to the routing reconcile.
- Done when: the source states none.
- Needs: a host that routes more than one content engine.
- Rulings: -
- From: `archive_docs/2026-10-28/2026-06-15_engine_picker_and_pluggability_plan.md:33, 116-118`

### R7. First engine declares page capture
Page capture P1 landed at the Inker boundary: host-minted request ids, viewport-only requests, typed PNG outputs, explicit unknown CSS facts, and a correlated hosted completion event. No engine declares capture support yet, and no existing capability was promoted.
- Done when: the source states none.
- Needs: -
- Rulings: -
- From: `archive_docs/2026-10-28/2026-06-15_engine_picker_and_pluggability_plan.md:12-15, 229-240`

### R8. Weld, Scry and Graft adapter gates

**2026-12-30: Servo Click.** Use the existing Graft action contract.
Preserve the full tree UUID and node across AccessKit versions and refuse
unsupported requests rather than dropping their data. Turnstone O7 checks
the native press and the resulting page change.

Adapter done when the surface contract preserves input units and explicit refusals, Weld exposes owned widget textures separately from new-window events, Weld and Scry carry transfer outcomes, Scry can hide a view and query the native WebView2 controller, and the Servo 0.9 adapter reports and forwards only the input it can deliver. Exercise direct and shared receiving paths; a producer call alone does not qualify Turnstone.

`SurfaceSpawnRequest::request_filter` puts each request of a page to the host before it leaves (`inker/src/surface_engine/requests.rs`). The three adapters hand it to their engine, and `WebSurfaceCapabilities::request_filter` names what that engine loads without asking: web sockets in WebView2 and CEF, a shared worker's own requests in WebView2, and in Servo the address a redirect leads to. Servo can send only pages elsewhere. The WebKit producers of `scrying` take rule lists instead and don't offer it.

Consumer gates remain separate: Weld's native supplementary-text and OS IME behavior, WebView2 search and effective zoom after settling, process-owned Servo recovery, supplier export and action support, Servo GPU synchronisation, and native Windows, macOS and Linux assistive-technology walks; the CEF-enabled Mere adapter and the combined Turnstone executable; and Windows native pixels and foreign accessibility as distinct gates. Producer build-out stays separate from the picker.
- Done when: immutable adapter source adoption with one Inker type identity passes Turnstone's real two-page input, find, zoom, permission and teardown scenarios before Turnstone removes its host bridge.
- Needs: Turnstone's lane; the selected consumer graph verified after the Knot, Redshank and Turnstone repins, in that order; broader Mere and Genet repins stay a separate decision.
- Rulings: applies `turnstone:user_agent_taxonomy D9` (retire affected pages on recovery), `D11` (child contexts), `D12` (host destination, observed transfer outcomes, source page retained), `D14` (ask each time for an ambiguous server or proxy challenge) and `D21` (filter lists in the adapters' interception hooks) in Turnstone's `design_docs/2026-11-02_user_agent_taxonomy_plan.md`.
- From: `archive_docs/2026-10-28/2026-06-15_engine_picker_and_pluggability_plan.md:186, 218-227, 274-276, 290-291, 306-316, 333-338`

### R9. Scry compositing tails
Three tails of the archived native surface compositing plan: make `start_capture`'s roughly 500 ms settle non-blocking in wgpu-scry (it blocks the UI thread on a stall restart; needs runtime verification on a demo, not a blind edit); batch the cache-flush submit per tile; and make an explicit D3D12 fence failure warn and fail the tile instead of silently falling back to implicit sync.
- Done when: the source states none.
- Needs: a host to verify against (open question 1).
- Rulings: -
- From: `archive_docs/2026-10-28/2026-07-03_archived_plan_tails_plan.md:63-68`

### F1. A host that fires the flip
Turnstone fires it (`turnstone: src/shell/page_flip.rs`). Choosing another
engine for a page, or for a whole site, emits `Effect::CarryPage` before the
old engine closes. The shell reads the Genet page there and holds the state
in memory. The next Scry surface for that node takes it; any other engine, or
closing the page, drops it. Scry loads the address itself, and the state goes
in through `request_script_result` once the same address has finished loading.
If another address opens, such as a sign-in page, nothing is put in.
- Done when: a host intercepts the genet to `scrying.web` transition, captures the donor and injects into the receiver, so the switch becomes a flip.
- Needs: open question 2.
- Rulings: -
- From: `archive_docs/2026-10-28/2026-06-23_genet_scrying_flipcarrier_plan.md:188-207`; `archive_docs/2026-10-28/2026-06-23_genet_scrying_flipcarrier_plan.md:9-21`

### F2. The FORM layer
`GenetDonor` reads the controls the person changed: text, check boxes, radio
buttons and lists. It leaves behind hidden fields (they belong to the page's
session in the other engine), passwords, card numbers, one-time codes and
chosen files. `scry_restore.js` finds each control by name or id and its place
among controls that share it, sets it, and sends `input` and `change` events.
A text or check box that already changed in the receiving page is left alone.
Fields that a page adds late are looked for during five seconds, or until the
person starts using the page. Frames and shadow trees are not read.
Genet's scripted documents (Turnstone's `scripted-webgl` feature) are not
read yet: `ScriptedDocumentSession` has no way to reach its DOM or scroll.
- Done when: the source states none; the layer must degrade and never block.
- Needs: F1.
- Rulings: -
- From: `archive_docs/2026-10-28/2026-06-23_genet_scrying_flipcarrier_plan.md:19-20, 271-274, 288`

### F3. The visual cross-fade
Layer 5: hold the donor's last frame as the receiver's first frame, and swap the tile's backing texture when the first post-navigation captured frame arrives. Not built.
- Done when: the source states none.
- Needs: F1.
- Rulings: -
- From: `archive_docs/2026-10-28/2026-06-23_genet_scrying_flipcarrier_plan.md:110, 131-132, 19-20`

### F4. Flip-back to genet
Only mock `FlipBack` impls exist. A real one extracts the lean locator (`BackState`: URL, scroll, optional form, cookies) from the scry WebView through its API and `execute_script`, then genet re-fetches the URL from the lossless root and renders it live, applies scroll and a best-effort form refill, and returns the cookies to the jar. The WebView cookie API has no read path yet (`set_cookie` is write-only), and the reverse cookie flow into the jar is unbuilt.
- Done when: the source states none beyond the re-root path above.
- Needs: F1.
- Rulings: -
- From: `archive_docs/2026-10-28/2026-06-23_genet_scrying_flipcarrier_plan.md:135-169, 208, 55-58, 146-147`

### F5. Weld and Graft flip adapters
The layering names `verso-weld` and `verso-graft` adapters, one per secondary engine. There is no record of either being built.
- Done when: the source states none.
- Needs: F1; R8.
- Rulings: -
- From: `archive_docs/2026-10-28/2026-06-23_genet_scrying_flipcarrier_plan.md:75, 81-82`

### Q1. Concrete native browser receiving
The owning native-browser phase is open although a Turnstone Servo and Metal finite receiver is claimed. Common controls move to the neutral surface while the browser adapters keep their richer extensions. Servo's capability report stays `Constructed`, and the host-import observation lives only in the external receipt, not fed back into that report. A concrete Servo zoom implementation belongs to Turnstone; the Graft seam default refuses.
- Done when: existing browser tests and focused shared receiving tests pass without losing advanced browser operations or changing the host's import obligations.
- Needs: Turnstone's browser surface plan for the consumer; R8.
- Rulings: -
- From: `archive_docs/2026-10-28/2026-10-22_shared_surface_receiving_plan.md:28-35, 106-107, 137-139, 143-144, 172-174`

### Q2. Host-device receiving beyond the claimed passes
Compile, portable and real-Metal offscreen and headed passes are claimed. Native window acceptance, physical IME, human assistive technology and physical GPU-reset qualification are not done, and the complete Turnstone product UI, Linux and Vulkan, and physical input remain separate boundaries.
- Done when: a real device receiving test proves pixels, pending and retry, two producers, input redraw, resize and device or scope replacement, with compile and portable scene tests kept separate from native window and human assistive technology acceptance.
- Needs: Q1.
- Rulings: -
- From: `archive_docs/2026-10-28/2026-10-22_shared_surface_receiving_plan.md:19-26, 102-103, 133-134, 181-182`

### Q3. Receiving upkeep
Three leftovers: the D2 audit baseline snapshot digest mismatch with 39 missing records (a supplemental judgment stands in); existing workspace Clippy warnings (the new adapter modules add none); and the root `document-session-api` patch that Git Genet receiving workspaces still need.
- Done when: the source states none.
- Needs: -
- Rulings: -
- From: `archive_docs/2026-10-28/2026-10-22_shared_surface_receiving_plan.md:66, 103-105`

### Q4. Retained link activation

Use the “Document session contract” and the first proof fixture in
`genet/design_docs/2026-08-14_web_platform_host_contract_plan.md`.
The shared dispatcher and reply changes belong to “Document operations” in
`wgpu-cue/design_docs/2026-12-04_public-engine-adapters_plan.md`.

R2 covers route diagnostics. A declaration describes what a provider offers.
Limit the live capability report to operations the installed binding can
deliver.

[SessionSurface](../../../crates/inker/inker/src/cue.rs) uses Webcue’s
shared retained click dispatcher. Keep the existing session, logical
coordinates, publication retirement and ordered event stream. Forward
document refusals intact. Leave routing, fetching and history to the host.

**Done when** a receiving test drives Genet's held HTML through a real
Livery session wrapped by `SessionSurface` and through `genet_cue::GenetSurface`.
Use a test consumer with one resolved identity each for `document-session-api`
and `webcue`. Keep the concrete engines out of Inker's normal dependencies.
Locate the link in each adapter's own publication. Compare the ordered
input effects, resolved destination and single host policy decision. Repeat
with the expired key and verify zero new input or navigation. A mock alone
cannot close this check. Record a blocked native run as open.

### Q5. Gemtext heading inspection

[SmolwebDocumentSession](../../../crates/system/document-lanes/src/session.rs)
reads the current `EngineDocument` in document order. For Gemtext, use
`Block::Heading` and `inline_text`. Keep level, text and duplicates. Leave
the title, outgoing links and painted-element outline independent. Use the
same heading walk to populate `inspect().headings` for existing callers.
A read needs neither layout nor a second parse. Preserve `EngineDocument.diagnostics`
for source and rendering warnings. Report coverage on the requested field.

In `SessionSurface`, forward the inspection command and its typed answer.
Track in-place content replacement through `replace_body`, `replace_input`
and `replace_document`. Carry an explicit completion signal from the source
owner for streamed prefixes. A prefix with more content expected can only
establish partial coverage. Resize and theme changes alone do not advance
content identity.

Exercise the following cases in `crates/system/document-lanes/tests/`
with the `smolweb` feature. Feed held `text/gemini` through the real
Nematic reader. Use a controlled limited provider for the omitted field.

| Input or condition | Expected heading read |
|---|---|
| Lines `# Start`, `## Notes`, `## Notes`, then a link | Complete, ordered levels 1, 2, 2 with both copies of Notes. Title is Start and the link remains available. |
| A paragraph and a fenced block containing `# Example` | Complete empty list. The apparent heading is literal text. |
| An explicitly incomplete prefix ending after `# Start` | Partial with Start and a reason identifying the unfinished source. |
| A provider supplying title and links only | Unavailable with the reason for the omitted field. |
| Replace content while a read is queued | The old request cannot report the new body's headings. A fresh read returns the new revision. |

**Done when** direct session reads and the public Cue request path agree
on field, revision, values, coverage and reasons. Verify one completion per
accepted request and discard a late old result after replacement. The host
can distinguish an examined empty list from an unexamined field using
only the reply, even with diagnostic logging disabled.

### Q6. Gemini Pelt

**Implemented 2026-12-28.** [`route_response`](../../../crates/inker/inker/src/routing/response.rs)
reports matching rules, skipped readers and the terminal reason. Test the
[held sessions](../../../crates/system/document-lanes/tests/held.rs) with
`cargo test -p mere-lanes --no-default-features --features gemtext --test held`
and repeat with `gemtext,markdown`. Both pass. The ordinary engine picker
keeps its existing fallback behavior.

The executable and fixture live in
`turnstone/design_docs/2026-08-03_turnstone_engine_adoption_plan.md`
under Q6. Inker answers “which reader can display this response?” after
the host has admitted the transport. The answer must work for a host
with only one reader, including when that reader is disabled.

1. Start in [routing tests](../../../crates/inker/inker/src/routing/tests.rs).
   Hold one response fixed and change the available readers. Preserve
   the matching [declaration](../../../crates/inker/inker/src/presentation/builtin.rs)
   separately from the live registry so an absent known reader can be
   distinguished from a type with no matching declaration.
2. Extend [routing](../../../crates/inker/inker/src/routing.rs) with a typed
   result that names the selected reader and matching rule, or explains
   why none can open the response. Carry skipped candidates and reasons
   in priority order through the choice, including an unavailable pin.
   Record a fallback only when offered. Stop at the winner. A match by
   both media type and scheme must not count as two attempts.
3. Preserve normal route precedence. In the restricted profile an explicit
   `text/markdown` requires a capable reader. Skip a disabled or absent
   Markdown engine without allowing the Gemini scheme to reinterpret
   those bytes as Gemtext. Allow the protocol default for an omitted
   type. A host may offer `host.external-protocol` separately. A route
   decision never launches it.
4. Check the actual [Nematic reader](../../nematic_docs/implementation_strategy/2026-10-28_smolweb_fidelity_plan.md#t2-content-type-before-scheme-turnstone-s1)
   against the decision. Compare direct and `SessionSurface` answers
   for the admitted Gemtext page. Keep the initiating session usable
   when a destination cannot open.

**Done when** tests distinguish enabled, registered but disabled, absent
from the registry, an unknown type, and a boolean-only availability check
that proves just `Unavailable`. Only report a build omission with build
evidence. Verify a skipped engine's spawn count is zero. On enabling
Markdown, route the held response once to `nematic.markdown` with its
original media type. Retain Q4 and Q5 as regression checks.

### B0. The unified block-resolver registry (polyglot P0)
Plan-only: no `BlockHandler` and no `resolve_blocks` exist, and the transclusion and evaluation passes still keep separate `BlockProvenanceMap`s. This is the spine: one `resolve_blocks(doc, registry, policy)` walk in which a tag maps to a handler of kind Render, Fetch, Eval, Query, Diagram or Wasm, with one `BlockPolicy`, uniform provenance, and one place to cap recursion depth and total work across kinds. The existing passes become handlers.
- Done when: the three existing passes run through one registry with one policy, the K1 and K2 tests pass unchanged behind the handlers, and a knot mixing a transclude fence, an eval fence and a render fence resolves in one walk with correct per-block provenance.
- Needs: -
- Rulings: -
- From: `archive_docs/2026-10-28/2026-06-13_polyglot_block_resolver_plan.md:47-83`; `archive_docs/2026-10-28/2026-06-13_polyglot_block_resolver_plan.md:4-10`

### B1. Graph and eidetic query blocks (polyglot P1)
Plan-only. `graph`, `recall` and `trail` tags resolve through a read-only `QueryHandler` holding handles to the kernel graph and the eidetic index, with a small set of named, bounded queries (`neighbors-of`, `recall`, `co-occurring-with`, `visits-in`). A richer query DSL is a later refinement and stays data-shaped.
- Done when: a `recall` block renders ranked hits from the eidetic index inline; a `graph neighbors-of` block renders the node's neighbours as links; queries are read-only and bounded; a received knot's query blocks stay inert until consent.
- Needs: B0.
- Rulings: -
- From: `archive_docs/2026-10-28/2026-06-13_polyglot_block_resolver_plan.md:85-109, 99-101`

### B2. Diagram blocks (polyglot P2)
Plan-only. `dot`, `mermaid` and `abc` tags route through a `DiagramHandler` to a renderer producing a platen swatch rather than text blocks, so the knot's output needs a `Block::Canvas`-shaped hole or a swatch-embedding seam, decided with platen. Renderers are pure Rust or wasm-deliverable. Layout is deterministic, so a swatch can cache as an engram.
- Done when: a `dot` block renders its graph as a swatch inline; the swatch embeds in the knot's rendered output through the platen seam; the renderer is wasm or pure Rust, with no native graphviz.
- Needs: B0; the platen swatch seam; open question 8.
- Rulings: -
- From: `archive_docs/2026-10-28/2026-06-13_polyglot_block_resolver_plan.md:111-136`

### B3. Wasm module blocks (polyglot P3)
Plan-only. A `wasm` tag (a named module, or an inline `wat` body) runs through a `WasmHandler` with a narrow host interface (text in, text or blocks out) and no ambient capability. The seam is now `registry::mod_loader` (`WasmModRuntime`), whose only implementation is `crates/script/document-host/src/runtime.rs` on wasmtime 45. The earlier names (`register-mod-loader`, extism) no longer exist.
- Done when: a `wasm` block runs a named module (text in, blocks out) on native, sandboxed with no ambient capability; the browser build reports the kind unavailable rather than failing.
- Needs: B0; the `registry::mod_loader` seam named above.
- Rulings: -
- From: `archive_docs/2026-10-28/2026-06-13_polyglot_block_resolver_plan.md:138-168`; `archive_docs/2026-10-28/2026-06-13_polyglot_block_resolver_plan.md:151-156`

## Decisions

Mark, 2026-12-23, answered four calls put to him together in the project chat, after two reads of this plan against Turnstone, Mere, Graphshell and Errand: "yep, accepted". The three that belong to this plan are D1 to D3. The trust store call is `smolweb-fidelity D1` and the Python call is `lua-evaluator D47`.

- **D1. Turnstone owns the picker (Mark, 2026-12-23):** Evidence: Turnstone already draws it. Its Inspector viewer rows come from the engine inventory (its engine adoption plan's E0, landed 2026-10-05); `EngineEnableSet` (`turnstone: src/engine_enablement.rs`) feeds the global setting to `route_filtered` (E3's first slice, 2026-11-20); and an engine remembered per origin, with a page override taking precedence, is ruled in `turnstone:user_agent_taxonomy D8` and built in `turnstone: src/app/origin_viewer.rs`. This plan's status of 2026-10-28 and open question 1 said no host carried the picker; that was out of date. Offered: "Turnstone owns the picker." Answer: "yep, accepted". What follows: the host surfaces of R1 to R4 are Turnstone's, under `turnstone/design_docs/2026-08-03_turnstone_engine_adoption_plan.md` (E1 to E4) and `turnstone/design_docs/2026-11-02_user_agent_taxonomy_plan.md` (O10, O13). This plan keeps what those phases ask of the library: `per_host_overrides` and `route_filtered` (R1), the `file://` content sniffer in front of `EngineRouteRequest.content_type` (R2), the `SurfaceEngine` registry (R3) and a tier-1-only build that compiles and runs (R4). Outcome: new; answers open question 1.

  Links: area Inker · draws on turnstone:user_agent_taxonomy D5, turnstone:user_agent_taxonomy D8 · plans presentation-engines R1, R2, R3, R4 · summary Turnstone draws the picker; this plan keeps the library seams R1 to R4 name.

- **D2. The flip stays library-only and its cookie carrier goes (Mark, 2026-12-23):** Evidence: no host calls `inker::flip`. `turnstone:user_agent_taxonomy D18` (2026-12-12) gives each engine one directory per Turnstone profile "without cross-engine cookie copying", which rules out the session layer the charter carries and F4's return of cookies to the jar. What is left to carry (address, scroll, form) Turnstone already keeps per node in `BrowserNodeState` (`turnstone: src/session/browser_node_state.rs`), and its viewer change closes and respawns the content (`set_viewer_override`). Offered: "`inker::flip` stays library-only, but your D18 rules out copying cookies between engines, so I'd remove the cookie-carrying code instead of parking it." Answer: "yep, accepted". What follows: F1 to F5 are parked and no host is owed. The session layer leaves `inker::flip` (`LayerSet::SESSION`, `Cookie`, `SameSite`, the `cookies` fields of `PortableViewState` and `BackState`, `GenetDonor::with_cookies` and `ScrySurface::set_cookie`), and Graphshell's `host/crates/system/fetch/src/cookies_flip.rs` goes with it. The charter carries an amendment. Done in Inker, 2026-12-24 (`bed2c03`): no cookie, `SameSite` or session layer remains in `flip/api.rs`, `genet.rs`, `orchestrator.rs` or `scry.rs`; the surface engines' own cookie API is unchanged. Not yet done: Graphshell's `cookies_flip.rs`. The commit records that `mere-fetch`'s default `flip` feature names `inker::flip::api::Cookie` there and so breaks against this Inker until it goes. Outcome: new; answers open question 2; refines the compatibility-view charter.

  Links: area Inker · draws on turnstone:user_agent_taxonomy D18 · amends compatibility-view-charter · plans presentation-engines F1, F2, F3, F4, F5 · summary inker::flip is library-only with F1 to F5 parked, and its cookie carrier is removed under Turnstone's D18.

- **D3. The engine adapters stay separate crates (Mark, 2026-12-23):** Evidence: Mere's engine split plan proposed, in its P0 crate lines, merging `graft-engine`, `scrying-engine` and `weld-engine` into `inker` as feature-gated modules. `inker` is published (0.3.0, `publish = true`), and crates.io takes no dependency that lacks a registry version, optional or not. `graft-engine` takes `grafting-servo` from git alone, and all three adapters are `publish = false`. Offered: "Keep them separate. Folding them in would stop `inker` publishing to crates.io." Answer: "yep, accepted". What follows: the three adapters stay as they are, one crate per foreign producer. Mere's P0 line still reads "Merge into `inker`"; this decision is the answer to it. Outcome: new.

  Links: area Inker · draws on mere:engine-split D21 · summary graft-engine, scrying-engine and weld-engine stay separate crates so that inker stays publishable.

- **D4. The flip is revived (Mark, 2027-01-02):** Evidence: Mark asked whether "we would essentially be able to move data between these engines in a defined manner", and whether WIT could help. Offered: "If you revive it, I'd start with Genet to Scry, carrying address, scroll and forms", with cookies left uncopied. Answer: "Agreed. Revive." What follows: F1 to F5 are no longer parked and Turnstone is the host. `turnstone:user_agent_taxonomy D18` stands, so a flipped page can arrive signed out. A "bring my login" action was mentioned and not ruled. The carried types stay Rust for now, because both engines run in Turnstone's process. They are plain records and variants, so a WIT package can describe them when an engine in another process or an extension needs them (`graphshell:stack-components D2`, `D9`). Outcome: contradicts D2's parking, by Mark's answer; the rest of D2 stands.

  Links: area Inker · draws on turnstone:user_agent_taxonomy D18 · amends presentation-engines D2 · plans presentation-engines F1, F2, F3, F4, F5 · summary The flip is revived with Turnstone as its host, first from Genet to Scry with address, scroll and form values, without cookies.

## Open questions

1. Answered 2026-12-23 (D1): Turnstone. Which host carries the picker's surfaces (the engine manager, the per-node picker, the no-handler state) and the registry fold-in, now that meerkat has gone? Pelt consumes routing and hosts scrying surfaces, and Turnstone consumes routing; the source names neither as the picker host. From: `archive_docs/2026-10-28/2026-06-15_engine_picker_and_pluggability_plan.md:16-19`; `archive_docs/2026-10-28/2026-07-03_archived_plan_tails_plan.md:960-961`
2. Answered 2027-01-02 (D4): Turnstone. (D2 had answered none for now.) Which host fires the flip? The source's options: re-home the host wiring to Turnstone or another current host, or record `inker::flip` as library-only until a host asks for it. From: `archive_docs/2026-10-28/2026-06-23_genet_scrying_flipcarrier_plan.md:204-207`
3. Two `EngineProfileBinding` types exist, pandect's scope enum and inker's `user_data_dir` struct. Rename one, declare inker's the v0b seam, or merge them? From: `archive_docs/2026-10-28/2026-07-03_archived_plan_tails_plan.md:1080-1082`
4. Two picker progress entries, the shared Weld input follow-up (2026-10-06) and the current upstream and coordinated consumer family (2026-10-07), are still marked in progress with no closing entry. Are they closed? From: `archive_docs/2026-10-28/2026-06-15_engine_picker_and_pluggability_plan.md:204, 293`
5. The render ladder tails (keyboard dispatch, interactive-region refinement, routing article `main_text` into the eidetic corpus, and a `pump()` before the scripted extract) wait on the rethink Mark called for at S50 ("render ladder needs rethinking"). Do they stay with this plan, and after what rethink? From: `archive_docs/2026-10-28/2026-07-03_archived_plan_tails_plan.md:967-973`
6. Graph activation scope is reserved, not built, and later extension classes (protocols, scripting) are meant to reuse `is_available` and the build, session and active levels. Neither has a named home. From: `archive_docs/2026-10-28/2026-06-15_engine_picker_and_pluggability_plan.md:81, 85`
7. Should the source-marker badge on spliced blocks default visible (provenance shown) or off (clean reading)? It is a setting either way, no such setting exists in nematic, and it waits for a consumer. From: `archive_docs/2026-10-28/2026-06-13_polyglot_block_resolver_plan.md:201-209`
8. Answered in part, 2026-11-23 (`lua-evaluator D1`, `D27`): the eval menu is Lua. `script-didge` on didgeridoo, the piccolo fork, holds the `BlockEvaluator`s; `script-rhai` is removed; a `rhai eval` fence is refused with a message naming the Lua form. See the 2026-12-24 finding. Still open: B2 justifies its visual hole by the smolweb fidelity plan's non-box escape hatch (bespoke regime B), which that plan has since superseded with one render path through `EngineDocument` (`Block::Menu` for gopher). Does B2 still need a `Block::Canvas`-shaped seam, and on what ground? From: `archive_docs/2026-10-28/2026-06-13_polyglot_block_resolver_plan.md:22-26, 120-126`
9. Should K3 caching generalise to query results and diagram swatches (LocalOnly engrams with a staleness mark, so an offline render shows cached content honestly), and when? From: `archive_docs/2026-10-28/2026-06-13_polyglot_block_resolver_plan.md:182-185`

## Findings

- 2027-01-02: D2's evidence said Turnstone already keeps scroll and form per node in `BrowserNodeState`. The fields exist and are saved, but nothing in Turnstone fills `scroll` or `form_draft` from a page, so an engine change lost both until F1. F2's other obstacle, an off-thread Genet document, is also gone: Turnstone holds the session and reads it directly.
- 2027-01-02: Graphshell's `cookies_flip.rs`, which D2 left to be removed, went in Graphshell `df6eaadf1`.
- 2026-12-31. The [annotation fixture](../../../crates/gather/src/eidetic_bridge/tests/json_ld.rs)
  uses Oxigraph in a development dependency. With the 0.6 API the
  iterator returns owned quads directly. The comparison matches blank
  nodes across the whole dataset and keeps the context local.
  On 2027-01-01 a fresh resolution selected oxrdf and oxjsonld at
  7c342cdc. The workspace check and 17 gather tests passed on Rust
  1.101.0, including offline expansion. The 30 Python tests passed
  separately. This does not enable Python by default.

- 2026-12-30: `graft-engine/src/servo.rs` received typed requests but
  refused every action. Servo 0.9 handles only a plain Click. Its AccessKit
  and Inker's share the UUID representation, so only the tree and node
  wrappers change. The host still enables `grafting-servo/servo` and
  supplies its ICU patches (`0a882b2` separates the feature owners).

- 2026-12-28. `EngineRouteDecision` carries the engine ID and surface
  contract. `route_filtered` evaluates content type, host and scheme
  before choosing among them. Recording callbacks alone can report
  a lower-priority candidate that never influenced the choice.

- 2026-12-24: the eval menu is Lua, not Rhai. `LuaEvaluator` (`crates/script/didge/src/lib.rs`) and `LuaCommandEvaluator` (`crates/script/didge/src/command.rs`) are the `BlockEvaluator`s, and `crates/script/rhai` is gone. `EvaluationPolicy::with_retired` (`crates/inker/inker/src/document/evaluate.rs`) makes an old `rhai eval` fence fail with a message naming `lua eval`. `script-rustpython` implements `ValueEngine` only and runs no fence (`lua-evaluator D47`). The record is `2026-11-21_lua_evaluator_plan.md`, every phase met on 2026-11-23.
- 2026-12-16. `SessionSurface::semantic_action` already sends pointer
  press and release for clicks, but maps a missing point to `Stale`.
  [Gemtext lowering](../../../crates/nematic/nematic/src/gemtext.rs)
  retains heading levels and text. `SmolwebDocumentSession::inspect`
  supplies title and outgoing links and defaults both structural lists.

- 2026-12-12: `SurfaceImeEvent::from_session` checks UTF-8 byte boundaries before converting to scalar offsets. Only native adapters convert selections to UTF-16. In `weld-engine/src/welding_0_15.rs`, keyboard text containing supplementary characters takes one whole-string commit instead of a truncating CEF character event. Composition bounds are physical pixels, not an out-of-composition caret.
- 2026-12-12: `welding_0_15/convert.rs::prepare_frame` uploads only producer-selected software paint with Welding on the supplied host device. A GPU import error cannot be retried as pixels: Welding's `import_with_transfer` checks policy and imports the supplied frame only. Popup widgets are separate typed textures that stay live until hidden. New-window requests and download events carry browser state, not widget paints or instructions to navigate the page.
- 2026-12-12: `scrying-engine/src/webview2.rs` probes Find on the owner thread. Each start owns its callback slot; steps wait for the preceding ordinal, stale completions cannot settle a replacement search, and an error is distinct from zero matches. Controller zoom returns immediate readback. These controls require a concrete Windows producer.
- 2026-12-12: The Windows Scry supplier at adapter qualification still enqueues downloads, context menus, accelerator notifications and auth diagnostics only in the compatibility queue (`scrying/src/webview2_composition_producer/{downloads,browser,input,auth_permissions}.rs`). Its ordered `poll_web_surface_event` does not receive those callbacks, and mixing polling APIs consumes other events. The typed adapter projection alone cannot qualify native download delivery. Deferred auth uses separate held arguments.
- 2026-12-12: `webview2/prompts.rs` retains only native deferrals. Navigation retires earlier holds at callback time before the new page can ask. Denial or cancellation precedes deferral, so dropping the page never grants access. Host decisions require the [non-persistent permissions interface](https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2permissionrequestedeventargs3). WebView2 [supplies the challenging URI](https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2basicauthenticationrequestedeventargs) but cannot distinguish a server from a proxy. `HttpProtectionSpace.is_proxy` therefore preserves Weld's boolean and carries `None` for WebView2; a host must never save or replay credentials for `None`.
- 2026-12-12: `graft-engine/src/servo/hosted.rs` passes physical wheel coordinates and modifiers. Servo 0.9 uses Shift to redirect vertical scroll, not for arbitrary modified mouse input. It receives only committed IME text because preedit could insert duplicate text. A recovery handle rebinds the process after view retirement, without restoring pages.

- 2026-10-28: the root lock named `netrender_device` at `d9d6e778` although Cargo loaded the path member from its parent Netrender checkout at `66b2f72e`; `--locked` metadata alone did not reject the disagreement. Both device source trees are identical. Mere `db8983943` aligns the root record without a supplier update. The isolated web event-receiving repair passed a full build before upstream `8996e935a` supplied that edge with a newer cohort; that newer web lock is preserved.
- 2026-06-15: routing decides by pinned engine, then content type, then per-host override, then scheme, then fallback; `route_filtered(is_available)` walks past an absent or deactivated engine. Routing is two-altitude: a host knows the scheme and pin at navigation time and learns the content type only after the fetch, so both passes must consult one policy. From: `archive_docs/2026-10-28/2026-06-15_engine_picker_and_pluggability_plan.md:57, 200`
- 2026-10-06: surviving routing code is consumed by Pelt (`ports/pelt/core/src/workspace.rs`), `crates/fleece/src/clip.rs`, the `mere::routing` facade (`crates/mere/src/routing.rs`) and Turnstone. The Graft and Weld engines are `crates/inker/engines/graft-engine/src/engine.rs` and `weld-engine/src/engine.rs`. From: `archive_docs/2026-10-28/2026-06-15_engine_picker_and_pluggability_plan.md:161-170, 250-256`
- 2026-10-06: Weld native lowercase input needs the character code in CHAR's `windows_key_code`; virtual A (65) inserts uppercase A even when the supplied text is lowercase a. From: `archive_docs/2026-10-28/2026-06-15_engine_picker_and_pluggability_plan.md:191-196`
- 2026-10-22: Pelt's document lane already owns the retained Genet session, admitted fonts and resources, and host history, so a second static HTML adapter would discard them. `ports/pelt/core/src/lib.rs` is the receiving owner and `ports/graphshell/src/retained_content/producer.rs` supplies the host-device texture and portable scene extension. Graphshell's texture producer uses the synchronous checked raster path and Genet's first Cue adapter assumes exclusive quality polling on its render core; neither qualifies several producers sharing one render core. From: `archive_docs/2026-10-28/2026-10-22_shared_surface_receiving_plan.md:39-48`
- 2026-10-06: `inker::flip` lives in `crates/inker/inker/src/flip/`; the forward flip carried URL, scroll and session before its host retired. From: `archive_docs/2026-10-28/2026-06-23_genet_scrying_flipcarrier_plan.md:9-21, 196-202`
- 2026-10-06: the resolver's wasm seam moved: `registry::mod_loader` (`crates/system/registry/src/mod_loader.rs`) on wasmtime 45; `RhaiEvaluator` (`crates/script/rhai/src/lib.rs`) is the only `BlockEvaluator`. The evaluator half was superseded on 2026-11-23; see the 2026-12-24 finding. From: `archive_docs/2026-10-28/2026-06-13_polyglot_block_resolver_plan.md:22-26, 151-156`

## Progress

- 2027-01-02: Genet to Scry carries the address, the scroll position and the fields
  the person changed, used by Turnstone when a page changes engine. Turnstone's
  `page_flip_scry_windows.scn` runs it in the app on Windows. Check boxes and lists
  are covered by unit tests only, because a Genet page without authored events does
  not yet toggle a check box when it is clicked. Still open: reading a scripted Genet
  page, and every other pair of engines.
- 2026-12-26. The [Q4 receiver](../../../support/document-contract/tests/link.rs)
  uses Genet engines only as test dependencies. Run
  `cargo test -p document-contract --test link -- --ignored` with a native
  wgpu adapter. On Linux both real receivers dispatched the same two inputs
  and exactly one host navigation request. Both rejected a repeated key.
  Q4 and Q5 passed again with Genet `b473e77f840` and Cue `801b16e`
  from Git. The Q4 dependency tree resolved one `document-session-api`
  0.3.1 and one `webcue` 0.4.0.
- 2026-12-26. The [Q5 checks](../../../crates/system/document-lanes/tests/headings.rs)
  passed all seven cases on Linux with
  `cargo test -p mere-lanes --features smolweb --test headings`.
  The publication check resolves a visible Gemtext link before the read,
  then uses that same action after completion.
  Each replacement installs a complete source by default. The source owner
  calls `set_source_complete(false)` on a streamed prefix before handing it
  to the reader. Finishing that prefix changes its revision even if the text
  stays the same. A new appearance retains the source coverage.

- 2026-12-16. Specified Q4 and Q5 as the first document contract proofs.
  Implementation and receiving tests remain open.

- 2026-10-28: root device lock precision is published in `db8983943`; its queued native library/viewer build passed with 721 source-aware identities, while the full default web build failed in `spareval 0.2.7` on mixed Digest trait versions. Mere `4559b860a` takes latest stable `spareval 0.2.9`, its seven exact companions and a coherent SHA-2 edge in both locks. Native query/test and full web compile-only checks pass; full tests/linking remain queued behind the storage guard. The existing web `genet-taffy` source-record split is preserved separately, with identical source trees. The [bounded receipt](../../../../../testing/mere/support/receipts/netrender-lock-20261028/receipt.json) binds each source snapshot and result.
- 2026-10-28: cut from the engine picker, flip carrier, shared surface receiving and polyglot block resolver plans; nothing new landed.
- 2026-12-12: R8 adds shared input, scale and visibility hooks, Weld software-paint and popup ownership, typed download outcomes, WebView2 find, zoom and retained user-agent requests, and Servo 0.9 commit, wheel and recovery bindings. Direct and Cue adapter tests exercise the protocol. A recording producer and a test device do not qualify native input or presentation.
- 2026-12-23: D1 to D3 ruled; nothing built. The removal of the flip's cookie carrier (D2) waited on the trust store repair; Inker's half landed 2026-12-24 (`bed2c03`).
- 2026-12-24: open question 8 and Findings brought in line with the finished Lua evaluator plan. Doc only.
- 2026-12-24: D2's Inker half landed in `bed2c03`: the flip carries no cookies. Graphshell's `cookies_flip.rs` is still to go.
- 2026-12-24: R8 adds `RequestFilter`: a host can pass, stop or redirect what a page in Weld, Scry or Graft asks for. The host that uses it is Turnstone, for its filter lists.
- 2026-12-30: R8 forwards admitted Click requests through the Servo adapter
  and tests address preservation, unsupported actions and unexpected data.

## Received from the backlog holder, 2026-10-28

Items the archived-plan-tails plan held with no owner, given this one when the active plans were cut; each is as the holder recorded it, not re-verified.

- Persisted resource settings (Pelt's `SurfaceResourcePolicy` has no serde); background-work and texture-residency budgets; independent appearances for engines other than Reader; native frame performance and background CPU unmeasured. From: `archive_docs/2026-10-28/2026-07-03_archived_plan_tails_plan.md:516-520`
- Mechanism A, the genet-side host-driven transform ask, un-parked only on a performance or correctness need; the unified document host's condition 1. From: `archive_docs/2026-10-28/2026-07-03_archived_plan_tails_plan.md:1018-1022`
