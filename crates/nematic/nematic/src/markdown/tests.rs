// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

use super::*;

fn render(body: &str) -> EngineDocument {
    MarkdownEngine::new()
        .render(&EngineInput::new("md:test", body))
        .expect("render")
}

#[test]
fn engine_id_is_stable() {
    assert_eq!(MarkdownEngine::new().engine_id(), "nematic.markdown");
}

#[test]
fn h1_becomes_document_title() {
    let doc = render("# Hello, world\n\nbody text");
    assert_eq!(doc.title.as_deref(), Some("Hello, world"));
    assert_eq!(doc.content_type, "text/markdown");
}

#[test]
fn paragraph_with_emphasis_and_link() {
    let doc = render("see *the* [docs](https://mere.test/) please");
    let para = doc.blocks.first().expect("one block");
    let Block::Paragraph { spans } = para else {
        panic!("expected paragraph, got {para:?}");
    };
    // see + emphasis(the) + " " + link("docs") + " please"
    assert!(spans.iter().any(|s| matches!(s, InlineSpan::Emphasis(_))));
    assert!(
        spans
            .iter()
            .any(|s| matches!(s, InlineSpan::Link { url, .. } if url == "https://mere.test/"))
    );
}

#[test]
fn outgoing_links_walks_paragraph_and_quote() {
    let doc =
        render("[a](https://a.test/)\n\n> [b](https://b.test/) and [c](https://c.test/)\n");
    assert_eq!(
        doc.outgoing_links(),
        vec!["https://a.test/", "https://b.test/", "https://c.test/"]
    );
}

#[test]
fn fenced_code_block_preserves_language_and_text() {
    let doc = render("```rust\nfn main() {}\n```\n");
    let Block::CodeBlock { language, text } = &doc.blocks[0] else {
        panic!("expected code block, got {:?}", doc.blocks[0]);
    };
    assert_eq!(language.as_deref(), Some("rust"));
    assert_eq!(text, "fn main() {}\n");
}

#[test]
fn unordered_list_with_two_items() {
    let doc = render("- one\n- two\n");
    let Block::List { ordered, items } = &doc.blocks[0] else {
        panic!("expected list, got {:?}", doc.blocks[0]);
    };
    assert!(!ordered);
    assert_eq!(items.len(), 2);
}

#[test]
fn ordered_list_marks_ordered() {
    let doc = render("1. first\n2. second\n");
    let Block::List { ordered, items } = &doc.blocks[0] else {
        panic!("expected list, got {:?}", doc.blocks[0]);
    };
    assert!(ordered);
    assert_eq!(items.len(), 2);
}

#[test]
fn tight_list_items_carry_paragraph_content() {
    // pulldown-cmark emits Text events directly under Item (no enclosing
    // Tag::Paragraph) for tight lists; the converter must capture them.
    let doc = render("- one\n- two with `code`\n");
    let Block::List { items, .. } = &doc.blocks[0] else {
        panic!("expected list, got {:?}", doc.blocks[0]);
    };
    let Block::Paragraph { spans } = &items[0][0] else {
        panic!(
            "expected first item to wrap a Paragraph, got {:?}",
            items[0]
        );
    };
    assert_eq!(inline_text(spans), "one");
    let Block::Paragraph { spans } = &items[1][0] else {
        panic!(
            "expected second item to wrap a Paragraph, got {:?}",
            items[1]
        );
    };
    assert!(
        spans
            .iter()
            .any(|s| matches!(s, InlineSpan::Code(c) if c == "code"))
    );
}

#[test]
fn loose_list_items_preserve_paragraph_blocks() {
    let doc = render("- one\n\n- two\n");
    let Block::List { items, .. } = &doc.blocks[0] else {
        panic!("expected list, got {:?}", doc.blocks[0]);
    };
    assert_eq!(items.len(), 2);
    for (i, item) in items.iter().enumerate() {
        assert_eq!(item.len(), 1, "item {i} should carry exactly one block");
        assert!(
            matches!(item[0], Block::Paragraph { .. }),
            "item {i} should wrap a Paragraph"
        );
    }
}

#[test]
fn nested_quote_preserves_inner_paragraph() {
    let doc = render("> outer\n>\n> > nested\n");
    let Block::Quote { blocks } = &doc.blocks[0] else {
        panic!("expected quote, got {:?}", doc.blocks[0]);
    };
    assert!(blocks.iter().any(|b| matches!(b, Block::Quote { .. })));
}

#[test]
fn rule_emits_block() {
    let doc = render("hello\n\n---\n\nworld\n");
    assert!(doc.blocks.iter().any(|b| matches!(b, Block::Rule)));
}

#[test]
fn image_alt_text_preserved_as_plain_text() {
    let doc = render("see ![an example](https://mere.test/x.png) here\n");
    let Block::Paragraph { spans } = &doc.blocks[0] else {
        panic!("expected paragraph");
    };
    let combined = inline_text(spans);
    assert!(combined.contains("an example"));
    assert!(!combined.contains("https://mere.test/x.png"));
}

#[test]
fn dispatches_through_inker_registry() {
    use inker::EngineRegistry;
    use inker::routing::{
        EngineRouteDecision, SurfaceContract, SurfaceContractMode, SurfaceTargetId,
    };

    let mut registry = EngineRegistry::new();
    registry.register(Box::new(MarkdownEngine::new()));
    let decision = EngineRouteDecision {
        engine_id: ENGINE_ID.to_string(),
        surface_contract: SurfaceContract {
            target: SurfaceTargetId::new("doc:1"),
            mode: SurfaceContractMode::CompositedTexture,
        },
    };
    let doc = registry
        .dispatch(&decision, &EngineInput::new("md:doc-1", "# Title\n\ntext"))
        .expect("dispatch");
    assert_eq!(doc.title.as_deref(), Some("Title"));
}
