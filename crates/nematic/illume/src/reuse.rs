use crate::{InjectionLexer, InjectionRegistry, Span, SyntaxKind};
use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};

pub fn full_pack() -> InjectionRegistry {
    let mut reg = crate::default_pack();
    for label in ["markdown", "md", "commonmark"] {
        reg.register(label, Box::new(MarkdownLexer));
    }
    reg
}

pub struct MarkdownLexer;

fn tag_kind(tag: &Tag) -> Option<SyntaxKind> {
    Some(match tag {
        Tag::Heading { .. } => SyntaxKind::Heading,
        Tag::Emphasis => SyntaxKind::Emphasis,
        Tag::Strong => SyntaxKind::Strong,
        Tag::Strikethrough => SyntaxKind::Strikethrough,
        Tag::Link { .. } => SyntaxKind::Link,
        Tag::Image { .. } => SyntaxKind::Image,
        Tag::CodeBlock(_) => SyntaxKind::CodeBlock,
        Tag::BlockQuote(_) => SyntaxKind::Blockquote,
        _ => return None,
    })
}

fn tag_end_tracked(end: &TagEnd) -> bool {
    matches!(
        end,
        TagEnd::Heading(_)
            | TagEnd::Emphasis
            | TagEnd::Strong
            | TagEnd::Strikethrough
            | TagEnd::Link
            | TagEnd::Image
            | TagEnd::CodeBlock
            | TagEnd::BlockQuote(_)
    )
}

impl InjectionLexer for MarkdownLexer {
    fn lex(&self, inner: &str) -> Vec<Span> {
        let mut spans = Vec::new();
        let mut stack: Vec<(SyntaxKind, usize)> = Vec::new();
        for (event, range) in Parser::new_ext(inner, Options::all()).into_offset_iter() {
            match event {
                Event::Start(tag) => {
                    if let Some(kind) = tag_kind(&tag) {
                        stack.push((kind, range.start));
                    }
                },
                Event::End(end) => {
                    if tag_end_tracked(&end) {
                        if let Some((kind, start)) = stack.pop() {
                            spans.push(Span {
                                range: start..range.end,
                                kind,
                            });
                        }
                    }
                },
                Event::Code(_) => spans.push(Span {
                    range,
                    kind: SyntaxKind::Verbatim,
                }),
                _ => {},
            }
        }
        spans
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markdown_lexer_colors_structure() {
        let src = "# H\n\n*em* **st** `code`\n\n> quote\n";
        let kinds: Vec<_> = MarkdownLexer.lex(src).into_iter().map(|s| s.kind).collect();
        assert!(kinds.contains(&SyntaxKind::Heading), "{kinds:?}");
        assert!(kinds.contains(&SyntaxKind::Emphasis), "{kinds:?}");
        assert!(kinds.contains(&SyntaxKind::Strong), "{kinds:?}");
        assert!(kinds.contains(&SyntaxKind::Verbatim), "{kinds:?}");
        assert!(kinds.contains(&SyntaxKind::Blockquote), "{kinds:?}");
    }

    #[test]
    fn full_pack_is_the_portable_pack_plus_reuse() {
        let reg = full_pack();
        assert!(reg.has("json"));
        assert!(reg.has("rust"));
        assert!(reg.has("lua"));
        assert!(reg.has("markdown"));
        assert!(reg.has("md"));
    }
}
