use inker::{
    Block, DocumentProvenance, DocumentTrustState, Engine, EngineDocument, EngineError,
    EngineInput, InlineSpan, inline_text,
};
use pulldown_cmark::{CodeBlockKind, Event, HeadingLevel, Parser, Tag, TagEnd};

pub const ENGINE_ID: &str = "nematic.markdown";

pub struct MarkdownEngine;

impl MarkdownEngine {
    pub fn new() -> Self {
        Self
    }
}

impl Default for MarkdownEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl Engine for MarkdownEngine {
    fn engine_id(&self) -> &str {
        ENGINE_ID
    }

    #[tracing::instrument(
        level = "debug",
        skip(self, input),
        fields(
            address = %input.address,
            body_bytes = input.body.len(),
        ),
    )]
    fn render(&self, input: &EngineInput) -> Result<EngineDocument, EngineError> {
        if inker::engine::is_retired_knot_format(&input.address, input.content_type.as_deref()) {
            return Err(EngineError::Unsupported(
                inker::engine::RETIRED_KNOT_FORMAT.into(),
            ));
        }
        let parser = Parser::new_ext(&input.body, crate::native_directives::markdown_options());
        let mut directives = crate::native_directives::markdown(&input.body)
            .into_iter()
            .peekable();
        let mut converter = Converter::default();
        for (event, span) in parser.into_offset_iter() {
            if let Event::Start(Tag::CodeBlock(CodeBlockKind::Fenced(ref info))) = event
                && crate::native_directives::markdown_fence(info).is_some()
            {
                let info = if directives
                    .peek()
                    .is_some_and(|d| d.source.start == span.start)
                {
                    directives
                        .next()
                        .expect("checked directive")
                        .kind
                        .code_info()
                } else {
                    info.split_ascii_whitespace()
                        .next()
                        .unwrap_or_default()
                        .to_owned()
                };
                converter.handle(Event::Start(Tag::CodeBlock(CodeBlockKind::Fenced(
                    info.into(),
                ))));
                continue;
            }
            converter.handle(event);
        }
        let blocks = converter.finish();
        // A standalone Markdown reader leaves guest languages as code.
        #[cfg(feature = "readers")]
        let blocks = {
            let mut blocks = blocks;
            crate::knot::expand::project_guests(&mut blocks);
            blocks
        };
        let title = first_h1_text(&blocks);
        tracing::debug!(
            block_count = blocks.len(),
            has_title = title.is_some(),
            "markdown render complete"
        );
        Ok(EngineDocument {
            address: input.address.clone(),
            title,
            content_type: input
                .content_type
                .clone()
                .unwrap_or_else(|| "text/markdown".to_string()),
            lang: None,
            provenance: DocumentProvenance::for_engine(self.engine_id(), &input.address),
            trust: DocumentTrustState::Unknown,
            diagnostics: Vec::new(),
            navigation: Default::default(),
            blocks,
        })
    }
}

#[derive(Default)]
struct Converter {
    root_blocks: Vec<Block>,
    block_stack: Vec<BlockFrame>,
    inline_stack: Vec<Vec<InlineSpan>>,
    link_stack: Vec<LinkBuilder>,
    image_depth: u32,
}

struct LinkBuilder {
    url: String,
    title: Option<String>,
}

enum BlockFrame {
    Heading {
        level: u8,
    },
    Paragraph,
    Quote {
        children: Vec<Block>,
    },
    List {
        ordered: bool,
        items: Vec<Vec<Block>>,
    },
    Item {
        children: Vec<Block>,
    },
    CodeBlock {
        language: Option<String>,
        text: String,
    },
}

impl Converter {
    fn handle(&mut self, event: Event<'_>) {
        match event {
            Event::Start(tag) => self.start_tag(tag),
            Event::End(end) => self.end_tag(end),
            Event::Text(text) => self.push_text(text.into_string()),
            Event::Code(code) => self.push_inline(InlineSpan::Code(code.into_string())),
            Event::SoftBreak => self.push_inline(InlineSpan::SoftBreak),
            Event::HardBreak => self.push_inline(InlineSpan::LineBreak),
            Event::Rule => self.attach_block(Block::Rule),
            Event::Html(_)
            | Event::InlineHtml(_)
            | Event::FootnoteReference(_)
            | Event::TaskListMarker(_)
            | Event::InlineMath(_)
            | Event::DisplayMath(_) => {},
        }
    }

    fn start_tag(&mut self, tag: Tag<'_>) {
        match tag {
            Tag::Paragraph => {
                self.block_stack.push(BlockFrame::Paragraph);
                self.inline_stack.push(Vec::new());
            },
            Tag::Heading { level, .. } => {
                let level = heading_level(level);
                self.block_stack.push(BlockFrame::Heading { level });
                self.inline_stack.push(Vec::new());
            },
            Tag::BlockQuote(_) => {
                self.block_stack.push(BlockFrame::Quote {
                    children: Vec::new(),
                });
            },
            Tag::CodeBlock(kind) => {
                let language = match kind {
                    CodeBlockKind::Indented => None,
                    CodeBlockKind::Fenced(info) => {
                        let info = info.into_string();
                        if info.is_empty() { None } else { Some(info) }
                    },
                };
                self.block_stack.push(BlockFrame::CodeBlock {
                    language,
                    text: String::new(),
                });
            },
            Tag::List(start) => {
                self.block_stack.push(BlockFrame::List {
                    ordered: start.is_some(),
                    items: Vec::new(),
                });
            },
            Tag::Item => {
                self.block_stack.push(BlockFrame::Item {
                    children: Vec::new(),
                });
                self.inline_stack.push(Vec::new());
            },
            Tag::Emphasis | Tag::Strong => {
                self.inline_stack.push(Vec::new());
            },
            Tag::Strikethrough | Tag::Superscript | Tag::Subscript => {
                self.inline_stack.push(Vec::new());
            },
            Tag::Link {
                dest_url, title, ..
            } => {
                self.link_stack.push(LinkBuilder {
                    url: dest_url.into_string(),
                    title: optional(title.into_string()),
                });
                self.inline_stack.push(Vec::new());
            },
            Tag::Image { .. } => {
                self.image_depth = self.image_depth.saturating_add(1);
                self.inline_stack.push(Vec::new());
            },
            Tag::Table(_)
            | Tag::TableHead
            | Tag::TableRow
            | Tag::TableCell
            | Tag::FootnoteDefinition(_)
            | Tag::DefinitionList
            | Tag::DefinitionListTitle
            | Tag::DefinitionListDefinition
            | Tag::HtmlBlock
            | Tag::MetadataBlock(_) => {
                self.block_stack.push(BlockFrame::Paragraph);
                self.inline_stack.push(Vec::new());
            },
        }
    }

    fn end_tag(&mut self, end: TagEnd) {
        match end {
            TagEnd::Paragraph => {
                let spans = self.inline_stack.pop().unwrap_or_default();
                self.block_stack.pop();
                self.attach_block(Block::Paragraph { spans });
            },
            TagEnd::Heading(_) => {
                let spans = self.inline_stack.pop().unwrap_or_default();
                let level = match self.block_stack.pop() {
                    Some(BlockFrame::Heading { level }) => level,
                    _ => 1,
                };
                self.attach_block(Block::Heading { level, spans });
            },
            TagEnd::BlockQuote(_) => {
                if let Some(BlockFrame::Quote { children }) = self.block_stack.pop() {
                    self.attach_block(Block::Quote { blocks: children });
                }
            },
            TagEnd::CodeBlock => {
                if let Some(BlockFrame::CodeBlock { language, text }) = self.block_stack.pop() {
                    self.attach_block(Block::CodeBlock { language, text });
                }
            },
            TagEnd::List(_) => {
                if let Some(BlockFrame::List { ordered, items }) = self.block_stack.pop() {
                    self.attach_block(Block::List { ordered, items });
                }
            },
            TagEnd::Item => {
                let item_spans = self.inline_stack.pop().unwrap_or_default();
                if let Some(BlockFrame::Item { mut children }) = self.block_stack.pop() {
                    if !item_spans.is_empty() {
                        children.push(Block::Paragraph { spans: item_spans });
                    }
                    if let Some(BlockFrame::List { items, .. }) = self.block_stack.last_mut() {
                        items.push(children);
                    }
                }
            },
            TagEnd::Emphasis => {
                let spans = self.inline_stack.pop().unwrap_or_default();
                self.push_inline(InlineSpan::Emphasis(spans));
            },
            TagEnd::Strong => {
                let spans = self.inline_stack.pop().unwrap_or_default();
                self.push_inline(InlineSpan::Strong(spans));
            },
            TagEnd::Strikethrough | TagEnd::Superscript | TagEnd::Subscript => {
                let spans = self.inline_stack.pop().unwrap_or_default();
                for span in spans {
                    self.push_inline(span);
                }
            },
            TagEnd::Link => {
                let spans = self.inline_stack.pop().unwrap_or_default();
                if let Some(builder) = self.link_stack.pop() {
                    self.push_inline(InlineSpan::Link {
                        url: builder.url,
                        title: builder.title,
                        spans,
                        predicate: None,
                    });
                }
            },
            TagEnd::Image => {
                let spans = self.inline_stack.pop().unwrap_or_default();
                self.image_depth = self.image_depth.saturating_sub(1);
                let alt = inline_text(&spans);
                if !alt.is_empty() {
                    self.push_inline(InlineSpan::Text(alt));
                }
            },
            TagEnd::Table
            | TagEnd::TableHead
            | TagEnd::TableRow
            | TagEnd::TableCell
            | TagEnd::FootnoteDefinition
            | TagEnd::DefinitionList
            | TagEnd::DefinitionListTitle
            | TagEnd::DefinitionListDefinition
            | TagEnd::HtmlBlock
            | TagEnd::MetadataBlock(_) => {
                self.inline_stack.pop();
                self.block_stack.pop();
            },
        }
    }

    fn push_text(&mut self, text: String) {
        if let Some(BlockFrame::CodeBlock { text: buffer, .. }) = self.block_stack.last_mut() {
            buffer.push_str(&text);
            return;
        }
        self.push_inline(InlineSpan::Text(text));
    }

    fn push_inline(&mut self, span: InlineSpan) {
        if let Some(top) = self.inline_stack.last_mut() {
            top.push(span);
            return;
        }
        tracing::warn!(
            ?span,
            block_stack_depth = self.block_stack.len(),
            "inline span dropped — no open inline frame"
        );
    }

    fn attach_block(&mut self, block: Block) {
        for frame in self.block_stack.iter_mut().rev() {
            match frame {
                BlockFrame::Quote { children } | BlockFrame::Item { children } => {
                    children.push(block);
                    return;
                },
                BlockFrame::Heading { .. }
                | BlockFrame::Paragraph
                | BlockFrame::List { .. }
                | BlockFrame::CodeBlock { .. } => {
                    continue;
                },
            }
        }
        self.root_blocks.push(block);
    }

    fn finish(self) -> Vec<Block> {
        self.root_blocks
    }
}

fn heading_level(level: HeadingLevel) -> u8 {
    match level {
        HeadingLevel::H1 => 1,
        HeadingLevel::H2 => 2,
        HeadingLevel::H3 => 3,
        HeadingLevel::H4 => 4,
        HeadingLevel::H5 => 5,
        HeadingLevel::H6 => 6,
    }
}

fn optional(value: String) -> Option<String> {
    if value.is_empty() { None } else { Some(value) }
}

fn first_h1_text(blocks: &[Block]) -> Option<String> {
    blocks.iter().find_map(|block| match block {
        Block::Heading { level: 1, spans } => {
            let text = inline_text(spans);
            if text.is_empty() { None } else { Some(text) }
        },
        _ => None,
    })
}

#[cfg(test)]
mod tests;
