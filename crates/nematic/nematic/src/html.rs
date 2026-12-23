use genet_static_dom::{StaticDocument, StaticNodeId, StaticNodeKind};
use inker::{
    Block, DocumentDiagnostic, DocumentProvenance, DocumentTrustState, Engine, EngineDocument,
    EngineError, EngineInput, InlineSpan, TableAlignment, inline_text,
};

pub const ENGINE_ID: &str = "nematic.html-fragment";

const MAX_DEPTH: usize = 512;

pub struct HtmlFragmentEngine;

impl HtmlFragmentEngine {
    pub fn new() -> Self {
        Self
    }
}

impl Default for HtmlFragmentEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl Engine for HtmlFragmentEngine {
    fn engine_id(&self) -> &str {
        ENGINE_ID
    }

    fn render(&self, input: &EngineInput) -> Result<EngineDocument, EngineError> {
        let dom = StaticDocument::parse_fragment_source(&input.body);
        let root = find_element(&dom, dom.document_node(), "body")
            .or_else(|| dom.document_element())
            .unwrap_or_else(|| dom.document_node());
        let mut converter = Converter::new(&dom);
        let blocks = converter.container_blocks(root, 0);
        let title = find_element(&dom, dom.document_node(), "title")
            .map(|node| normalized_text(&text_content(&dom, node)))
            .filter(|title| !title.is_empty())
            .or_else(|| {
                blocks.iter().find_map(|block| match block {
                    Block::Heading { level: 1, spans } => Some(inline_text(spans)),
                    _ => None,
                })
            });
        let lang = find_element(&dom, dom.document_node(), "html")
            .and_then(|node| attribute(&dom, node, "lang"))
            .map(str::to_string)
            .filter(|lang| !lang.is_empty());
        let diagnostics = (converter.removed > 0).then(|| {
            DocumentDiagnostic::DegradedRendering(format!(
                "removed {} active, styled, or unsafe HTML construct{}",
                converter.removed,
                if converter.removed == 1 { "" } else { "s" },
            ))
        });
        let flattened = converter.flattened.then(|| {
            DocumentDiagnostic::DegradedRendering(format!(
                "flattened HTML nested more than {MAX_DEPTH} levels deep to plain text"
            ))
        });

        Ok(EngineDocument {
            address: input.address.clone(),
            title,
            content_type: input
                .content_type
                .clone()
                .unwrap_or_else(|| "text/html".to_string()),
            lang,
            provenance: DocumentProvenance::for_engine(self.engine_id(), &input.address),
            trust: DocumentTrustState::Unknown,
            diagnostics: diagnostics.into_iter().chain(flattened).collect(),
            navigation: Default::default(),
            blocks,
        })
    }
}

struct Converter<'a> {
    dom: &'a StaticDocument,
    removed: usize,
    flattened: bool,
}

impl<'a> Converter<'a> {
    fn new(dom: &'a StaticDocument) -> Self {
        Self {
            dom,
            removed: 0,
            flattened: false,
        }
    }

    fn container_blocks(&mut self, node: StaticNodeId, depth: usize) -> Vec<Block> {
        let mut blocks = Vec::new();
        let mut inline = Vec::new();
        for child in self.dom.node(node).children() {
            match element_name(self.dom, *child) {
                Some(name) if is_block_element(name) => {
                    self.note_stripped_attributes(*child);
                    flush_paragraph(&mut inline, &mut blocks);
                    self.push_block(*child, name, depth + 1, &mut blocks);
                },
                _ => self.push_inline(*child, depth + 1, &mut inline),
            }
        }
        flush_paragraph(&mut inline, &mut blocks);
        blocks
    }

    fn push_block(&mut self, node: StaticNodeId, name: &str, depth: usize, out: &mut Vec<Block>) {
        if depth > MAX_DEPTH {
            let mut spans = Vec::new();
            self.push_flattened(node, &mut spans);
            flush_paragraph(&mut spans, out);
            return;
        }
        match name {
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                push_unless_empty(out, self.inline_children(node, depth), |spans| {
                    Block::Heading {
                        level: name[1..].parse().expect("heading level"),
                        spans,
                    }
                });
            },
            "p" | "figcaption" | "dt" | "dd" => {
                push_unless_empty(out, self.inline_children(node, depth), |spans| {
                    Block::Paragraph { spans }
                });
            },
            "blockquote" => {
                push_unless_empty(out, self.container_blocks(node, depth), |blocks| {
                    Block::Quote { blocks }
                });
            },
            "ul" | "ol" => {
                push_unless_empty(out, self.list_items(node, depth), |items| Block::List {
                    ordered: name == "ol",
                    items,
                });
            },
            "pre" => {
                let text = text_content(self.dom, node);
                if !text.is_empty() {
                    out.push(Block::Preformatted { text });
                }
            },
            "hr" => out.push(Block::Rule),
            "img" => self.push_image(node, out),
            "table" => self.push_table(node, depth, out),
            _ => out.extend(self.container_blocks(node, depth)),
        }
    }

    fn list_items(&mut self, node: StaticNodeId, depth: usize) -> Vec<Vec<Block>> {
        let mut items = Vec::new();
        for child in self.dom.node(node).children() {
            if element_name(self.dom, *child) == Some("li") {
                let item = self.container_blocks(*child, depth + 1);
                if !item.is_empty() {
                    items.push(item);
                }
            }
        }
        items
    }

    fn push_flattened(&mut self, node: StaticNodeId, out: &mut Vec<InlineSpan>) {
        self.flattened = true;
        push_text(
            out,
            &collect_text(self.dom, node, true, |node| self.is_dropped(node)),
        );
    }

    fn inline_children(&mut self, node: StaticNodeId, depth: usize) -> Vec<InlineSpan> {
        let mut spans = Vec::new();
        self.push_children(node, depth, &mut spans);
        trim_spans(&mut spans);
        spans
    }

    fn push_children(&mut self, node: StaticNodeId, depth: usize, out: &mut Vec<InlineSpan>) {
        for child in self.dom.node(node).children() {
            self.push_inline(*child, depth + 1, out);
        }
    }

    fn push_wrapped(
        &mut self,
        node: StaticNodeId,
        depth: usize,
        out: &mut Vec<InlineSpan>,
        wrap: impl FnOnce(Vec<InlineSpan>) -> Option<InlineSpan>,
    ) {
        let mut spans = Vec::new();
        self.push_children(node, depth, &mut spans);
        let before = plain_text(spans.first()).starts_with(' ');
        let after = plain_text(spans.last()).ends_with(' ');
        trim_spans(&mut spans);
        if before {
            push_text(out, " ");
        }
        out.extend(wrap(spans));
        if after {
            push_text(out, " ");
        }
    }

    fn push_inline(&mut self, node: StaticNodeId, depth: usize, out: &mut Vec<InlineSpan>) {
        match self.dom.node(node).kind() {
            StaticNodeKind::Text(text) => push_text(out, text),
            StaticNodeKind::Element { .. } => {
                if self.is_dropped(node) {
                    self.removed += 1;
                    return;
                }
                self.note_stripped_attributes(node);
                if depth > MAX_DEPTH {
                    self.push_flattened(node, out);
                    return;
                }
                let Some(name) = element_name(self.dom, node) else {
                    return;
                };
                match name {
                    "br" => out.push(InlineSpan::LineBreak),
                    "em" | "i" => self.push_wrapped(node, depth, out, |spans| {
                        (!spans.is_empty()).then_some(InlineSpan::Emphasis(spans))
                    }),
                    "strong" | "b" => self.push_wrapped(node, depth, out, |spans| {
                        (!spans.is_empty()).then_some(InlineSpan::Strong(spans))
                    }),
                    "code" => {
                        let text = normalized_text(&text_content(self.dom, node));
                        if !text.is_empty() {
                            out.push(InlineSpan::Code(text));
                        }
                    },
                    "a" => {
                        if let Some(url) = attribute(self.dom, node, "href").and_then(safe_url) {
                            let title = attribute(self.dom, node, "title").map(str::to_string);
                            self.push_wrapped(node, depth, out, |spans| {
                                Some(InlineSpan::Link {
                                    url,
                                    title,
                                    spans,
                                    predicate: None,
                                })
                            });
                        } else {
                            if attribute(self.dom, node, "href").is_some() {
                                self.removed += 1;
                            }
                            self.push_children(node, depth, out);
                        }
                    },
                    "img" => {
                        if let Some(alt) = attribute(self.dom, node, "alt") {
                            push_text(out, alt);
                        }
                    },
                    _ => self.push_children(node, depth, out),
                }
            },
            _ => {},
        }
    }

    fn push_image(&mut self, node: StaticNodeId, out: &mut Vec<Block>) {
        let src = match attribute(self.dom, node, "src").and_then(safe_url) {
            Some(src) => src,
            None => {
                if attribute(self.dom, node, "src").is_some() {
                    self.removed += 1;
                }
                return;
            },
        };
        out.push(Block::Image {
            url: src,
            alt: attribute(self.dom, node, "alt")
                .unwrap_or_default()
                .to_string(),
        });
    }

    fn push_table(&mut self, node: StaticNodeId, depth: usize, out: &mut Vec<Block>) {
        let mut table_rows = Vec::new();
        collect_named_descendants(self.dom, node, "tr", &mut table_rows);
        let mut header = Vec::new();
        let mut rows = Vec::new();
        for row in table_rows {
            let mut cells = Vec::new();
            let mut has_header = false;
            for child in self.dom.node(row).children() {
                match element_name(self.dom, *child) {
                    Some("th") => {
                        has_header = true;
                        cells.push(self.inline_children(*child, depth + 1));
                    },
                    Some("td") => cells.push(self.inline_children(*child, depth + 1)),
                    _ => {},
                }
            }
            if cells.is_empty() {
                continue;
            }
            if header.is_empty() && has_header {
                header = cells;
            } else {
                rows.push(cells);
            }
        }
        if header.is_empty() && rows.is_empty() {
            return;
        }
        let columns = header
            .len()
            .max(rows.iter().map(Vec::len).max().unwrap_or_default());
        out.push(Block::Table {
            alignments: vec![TableAlignment::None; columns],
            header,
            rows,
        });
    }

    fn is_dropped(&self, node: StaticNodeId) -> bool {
        element_name(self.dom, node).is_some_and(|name| {
            matches!(
                name,
                "script"
                    | "style"
                    | "iframe"
                    | "frame"
                    | "frameset"
                    | "object"
                    | "embed"
                    | "applet"
                    | "template"
                    | "form"
                    | "input"
                    | "button"
                    | "select"
                    | "option"
                    | "textarea"
                    | "meta"
                    | "link"
                    | "base"
                    | "canvas"
                    | "svg"
                    | "math"
            )
        })
    }

    fn note_stripped_attributes(&mut self, node: StaticNodeId) {
        let StaticNodeKind::Element { attrs, .. } = self.dom.node(node).kind() else {
            return;
        };
        self.removed += attrs
            .iter()
            .filter(|attr| {
                let name: &str = attr.name.local.as_ref();
                name == "style"
                    || name.starts_with("on")
                    || matches!(name, "srcdoc" | "srcset" | "integrity" | "nonce")
            })
            .count();
    }
}

fn element_name(dom: &StaticDocument, node: StaticNodeId) -> Option<&str> {
    match dom.node(node).kind() {
        StaticNodeKind::Element { name, .. } => Some(name.local.as_ref()),
        _ => None,
    }
}

fn attribute<'a>(dom: &'a StaticDocument, node: StaticNodeId, wanted: &str) -> Option<&'a str> {
    match dom.node(node).kind() {
        StaticNodeKind::Element { attrs, .. } => attrs
            .iter()
            .find(|attr| &*attr.name.local == wanted)
            .map(|attr| attr.value.as_ref()),
        _ => None,
    }
}

fn find_element(dom: &StaticDocument, node: StaticNodeId, wanted: &str) -> Option<StaticNodeId> {
    let mut pending = vec![node];
    while let Some(node) = pending.pop() {
        if element_name(dom, node) == Some(wanted) {
            return Some(node);
        }
        pending.extend(dom.node(node).children().iter().rev());
    }
    None
}

fn collect_named_descendants(
    dom: &StaticDocument,
    node: StaticNodeId,
    wanted: &str,
    out: &mut Vec<StaticNodeId>,
) {
    let mut pending = Vec::new();
    pending.extend(dom.node(node).children().iter().rev());
    while let Some(node) = pending.pop() {
        if element_name(dom, node) == Some(wanted) {
            out.push(node);
        } else {
            pending.extend(dom.node(node).children().iter().rev());
        }
    }
}

fn text_content(dom: &StaticDocument, node: StaticNodeId) -> String {
    collect_text(dom, node, false, |node| {
        matches!(element_name(dom, node), Some("script" | "style" | "iframe"))
    })
}

fn collect_text(
    dom: &StaticDocument,
    node: StaticNodeId,
    spaced: bool,
    skipped: impl Fn(StaticNodeId) -> bool,
) -> String {
    let mut text = String::new();
    let mut pending = vec![Some(node)];
    while let Some(next) = pending.pop() {
        let Some(node) = next else {
            text.push(' ');
            continue;
        };
        if skipped(node) {
            continue;
        }
        if spaced && element_name(dom, node).is_some_and(separates_words) {
            text.push(' ');
            pending.push(None);
        }
        if let StaticNodeKind::Text(content) = dom.node(node).kind() {
            text.push_str(content);
        }
        pending.extend(dom.node(node).children().iter().rev().copied().map(Some));
    }
    text
}

fn separates_words(name: &str) -> bool {
    matches!(name, "br" | "caption" | "td" | "th") || is_block_element(name)
}

fn is_block_element(name: &str) -> bool {
    matches!(
        name,
        "address"
            | "article"
            | "aside"
            | "blockquote"
            | "dd"
            | "details"
            | "dialog"
            | "div"
            | "dl"
            | "dt"
            | "fieldset"
            | "figcaption"
            | "figure"
            | "footer"
            | "h1"
            | "h2"
            | "h3"
            | "h4"
            | "h5"
            | "h6"
            | "header"
            | "hgroup"
            | "hr"
            | "li"
            | "main"
            | "menu"
            | "nav"
            | "ol"
            | "p"
            | "pre"
            | "section"
            | "table"
            | "ul"
            | "img"
    )
}

fn safe_url(raw: &str) -> Option<String> {
    let value = raw.trim();
    if value.is_empty() {
        return None;
    }
    let scheme = value
        .split_once(':')
        .filter(|(prefix, _)| {
            let mut chars = prefix.chars();
            chars
                .next()
                .is_some_and(|first| first.is_ascii_alphabetic())
                && chars.all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '+' | '-' | '.'))
        })
        .map(|(scheme, _)| scheme.to_ascii_lowercase());
    match scheme.as_deref() {
        None
        | Some(
            "http" | "https" | "gemini" | "gopher" | "finger" | "spartan" | "nex" | "guppy"
            | "mailto",
        ) => Some(value.to_string()),
        _ => None,
    }
}

fn push_unless_empty<C, T>(out: &mut Vec<T>, contents: Vec<C>, wrap: impl FnOnce(Vec<C>) -> T) {
    if !contents.is_empty() {
        out.push(wrap(contents));
    }
}

fn plain_text(span: Option<&InlineSpan>) -> &str {
    match span {
        Some(InlineSpan::Text(text)) => text,
        _ => "",
    }
}

fn push_text(out: &mut Vec<InlineSpan>, raw: &str) {
    let text = collapse_whitespace(raw);
    match out.last_mut() {
        Some(InlineSpan::Text(previous)) if previous.ends_with(' ') => {
            previous.push_str(text.trim_start());
        },
        Some(InlineSpan::Text(previous)) => previous.push_str(&text),
        _ if text.is_empty() => {},
        _ => out.push(InlineSpan::Text(text)),
    }
}

fn collapse_whitespace(raw: &str) -> String {
    let mut out = String::new();
    let mut pending_space = false;
    for ch in raw.chars() {
        if ch.is_whitespace() {
            pending_space = true;
        } else {
            if pending_space {
                out.push(' ');
            }
            out.push(ch);
            pending_space = false;
        }
    }
    if pending_space {
        out.push(' ');
    }
    out
}

fn normalized_text(raw: &str) -> String {
    collapse_whitespace(raw).trim().to_string()
}

fn trim_spans(spans: &mut Vec<InlineSpan>) {
    if let Some(InlineSpan::Text(text)) = spans.first_mut() {
        *text = text.trim_start().to_string();
    }
    if let Some(InlineSpan::Text(text)) = spans.last_mut() {
        *text = text.trim_end().to_string();
    }
    spans.retain(|span| !matches!(span, InlineSpan::Text(text) if text.is_empty()));
}

fn flush_paragraph(inline: &mut Vec<InlineSpan>, blocks: &mut Vec<Block>) {
    trim_spans(inline);
    if !inline.is_empty() {
        blocks.push(Block::Paragraph {
            spans: std::mem::take(inline),
        });
    }
}

#[cfg(test)]
#[path = "html/tests.rs"]
mod tests;
