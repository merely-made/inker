# nematic

With defaults off, select `gemtext` and `markdown` independently for
held documents. Use `readers` for the full non-HTML set (including Djot
and Micron). The default `html-fragment` feature includes that set.

`nematic` is the portable smolweb and lightweight-document engine family for
Genet and its hosts. Its engines lower protocol and authored formats
into Inker's `EngineDocument` model for stored, authored, and worker-shippable
content. Cambium-native projections over Errand's protocol ASTs live
separately in `cambium`'s `nematic` feature.

> **Home:** [`merely-made/genet`](https://github.com/merely-made/genet), at
> `components/nematic` (adopted 2026-07). The former standalone repository is archived
> and links here.


For fullweb rendering (CSS, JS, embedded media), mere routes through Genet
(the Servo/wgpu fork) or a system webview. **Nematic does not own an HTML
reader-mode lane** — that's Genet's future "three-head Hekate" mode
(smolweb extract / middlenet / fullweb negotiator for the same HTML input).
Nematic stays for protocols whose grammar the engine can fully parse
natively.

## Naming

*Nematic* is borrowed from liquid-crystal physics: a nematic phase has
*orientational* order without *positional* order; rod-shaped molecules all
point the same way but otherwise flow freely. Light passes through aligned
nematic crystals coherently, and that's the basis of LCDs.

If the web is a lenticular soup of pixels, then nematic is the engine that
tries to align the molecules and let the light through.

## Engines

Fifteen concrete `inker::Engine` implementations, each spec-faithful to its
source format. Use [`engines()`](src/lib.rs) to register all default engines in one
call.

| Engine | ID | Module | Notes |
| --- | --- | --- | --- |
| Markdown | `nematic.markdown` | [`markdown`](src/markdown.rs) | CommonMark via [`pulldown-cmark`] |
| Gemtext | `nematic.gemtext` | [`gemtext`](src/gemtext.rs) | Gemini's `text/gemini` line-oriented format |
| Gopher | `nematic.gopher` | [`gopher`](src/gopher.rs) | RFC 1436 menu parser; synthesised `gopher://` URLs per RFC 4266 |
| Feed | `nematic.feed` | [`feed`](src/feed.rs) | RSS 2.0 + Atom 1.0 via `quick-xml`; emits `FeedHeader` + `FeedEntry` semantic blocks |
| Text | `nematic.text` | [`text`](src/text.rs) | Plain text with paragraph splitting |
| File | `nematic.file` | [`file`](src/file.rs) | Extension-based dispatch for `file://` content (`.md`/`.gmi`/`.gophermap`/`.xml`/`.knot`/…) |
| Finger | `nematic.finger` | [`finger`](src/finger.rs) | RFC 1288 finger responses; tags `text/x-finger` |
| Djot | `nematic.djot` | [Djot reader](src/knot/djot.rs) | Native Djot |
| Scroll | `nematic.scroll` | [`scroll`](src/scroll.rs) | scroll.mozz.us body engine; delegates to gemtext or markdown by content-type |
| Spartan | `nematic.spartan` | [`spartan`](src/spartan.rs) | Spartan response bodies with gemtext or Markdown lowering |
| Titan | `nematic.titan` | [`titan`](src/titan.rs) | Titan response bodies; upload remains transport-side |
| Misfin | `nematic.misfin` | [`misfin`](src/misfin.rs) | misfin.org gemini-style mail body |
| Nex | `nematic.nex` | [`nex`](src/nex.rs) | Nex directory listings + plain text content |
| Guppy | `nematic.guppy` | [`guppy`](src/guppy.rs) | UDP-smolweb body (gemtext shape) |

All engines populate `EngineDocument.provenance` with their own engine ID
and the request address; trust state defaults to `Unknown` (the host
overrides after transport verification).

## Native authoring

Djot (`.djot`, `text/djot`) and Markdown (`.md`, `text/markdown`) have separate
readers. Nematic explicitly refuses retired `.knot` filenames and MIME types.
A Markdown document with author-written frontmatter remains a Markdown file.
Nematic renders a document view; applications save and export the exact native
source rather than reserializing this view.

## How it relates to other workspace crates

Nematic implements the engines selected by Inker routing. Its portable output
then follows Genet's engine-native document path.

```text
fetch -> Inker route -> Nematic engine -> EngineDocument
      -> document-canvas -> PaintList -> netrender / host
```

- [`inker`](https://crates.io/crates/inker) defines the engine, registry, and
  routing contracts Nematic implements.
- `document-canvas` lowers `EngineDocument` into a windowable `PaintList`.
- `genet-documents` retains the document, layout, scroll, and interaction
  state for Genet hosts.
- [`cambium`](https://crates.io/crates/cambium)'s `nematic` feature is a
  separate presentation option over Errand's native protocol ASTs.
- [`mere`](https://crates.io/crates/mere) — composes nematic into the
  product.

## Status

Pre-1.0. All fifteen registered engines are implemented and covered by the
crate's dispatch tests. HTML reader mode remains outside Nematic's current
scope.

## Fun Fact

My first idea for the crate's name was middlenet, intended to encapsulate
the smolweb and well-structured web content. This notion of a browser
that could manage whatever protocol it was offered calls to mind a quote
from the game Elden Ring:

"Heresy is not native to the world; it is but a contrivance.
All things can be conjoined."

Accordingly, another possible name was "miriel," and a fourth, "turtlepope."
All protocols *can* be conjoined?

## License

MPL-2.0 (see the repository `LICENSE`). Published versions keep the grant
they shipped with.
