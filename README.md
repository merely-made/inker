# Inker

Inker is the experimental document-routing and smolweb-rendering layer of the
Merely stack. Given an address, it selects and drives a document or webview
engine, runs the reader and smolweb lanes (Gemini, Gopher, Spartan, Scroll,
Markdown, Djot, feeds), lays out documents into portable render packets, lexes
text for syntax highlighting, and extracts structured links and JSON-LD blocks
for a host to pass into [Mere](https://github.com/merely-made/mere).

## Workspace

| Path | Package | Role |
| --- | --- | --- |
| `crates/inker/inker` | `inker` | Per-address engine selection, orchestration, multiplexing, and live engine flipping |
| `crates/inker/document-canvas` | `document-canvas` | Parley layout of an Inker document into portable render packets |
| `crates/inker/engines/scrying-engine` | `scrying-engine` | Surface engine adapter over [`wgpu-scry`](https://github.com/merely-made/wgpu-scry) |
| `crates/inker/engines/graft-engine` | `graft-engine` | Surface engine adapter over [`wgpu-graft`](https://github.com/merely-made/wgpu-graft) (Servo) |
| `crates/inker/engines/weld-engine` | `weld-engine` | Surface engine adapter over [`wgpu-weld`](https://github.com/merely-made/wgpu-weld) (CEF) |
| `crates/nematic/nematic` | `nematic` | Smolweb document rendering engine |
| `crates/nematic/illume` | `illume` | Wasm-safe lexer and highlighter (Djot, Markdown reuse-lexer, injected languages) |
| `crates/system/document-lanes` | `mere-lanes` | Reader and smolweb sessions, reading types, palettes, and remote fetcher |
| `crates/system/page-load` | `mere-pageload` | Sans-I/O page-load state machine and fetch vocabulary |
| `crates/gather` | `mere-gather` | Bounded traversal, clipping, and capture over supplied documents |
| `crates/script/didge` | `script-didge` | Sandboxed Lua block evaluator, value engine, and command batches on Didgeridoo |
| `crates/script/rustpython` | `script-rustpython` | Sandboxed Python `ValueEngine` for document rules on the fuel-bounded RustPython fork |

## Boundaries

Split from [Mere](https://github.com/merely-made/mere) on 2026-11-07 with git
history preserved. Inker has zero dependencies back into `mere.git`; `mere-lanes`
and `script-didge` take `tinct` and `hest` from
[Graphshell](https://github.com/merely-made/graphshell)'s contract root. Design
documents live in [`design_docs/DOC_README.md`](design_docs/DOC_README.md).

## Build and check

```sh
cargo check --workspace --all-targets
cargo test --workspace
```

Builds on stable Rust (`rust-toolchain.toml`, MSRV 1.97.1). `Cargo.lock` is
untracked (`house resolved show <commit>`); enable commit hooks with
`prek install` and run `prek run --all-files`.

## License

MPL-2.0 ([`LICENSE`](LICENSE) and [`LICENSES.md`](LICENSES.md)).

---

*This readme is periodically refreshed with an automated workflow. I edit as needed but take it with a grain of salt!*
