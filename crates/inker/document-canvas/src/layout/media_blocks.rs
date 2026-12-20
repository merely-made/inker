use super::*;

impl<'a> DocumentLayouter<'a> {
    pub(super) fn render_image(
        &mut self,
        source_index: usize,
        indent_level: u32,
        url: String,
        alt: String,
    ) -> RenderedBlock {
        let line_height = self.style.line_height(self.style.body_font_size);
        let height = line_height * 6.0;
        let origin = Point::new(self.content_left(indent_level), self.cursor_y);
        let bounds = Rect::new(
            origin,
            Size::new(
                self.available_width(indent_level),
                height + self.style.block_spacing(),
            ),
        );
        let identity = self.reserve_link_identities(1);
        self.interactions.push(InteractionRegion {
            bounds,
            kind: InteractionKind::Link { url: url.clone() },
            link_semantics: Some(LinkSemantics {
                identity,
                accessible_label: alt.clone(),
            }),
        });
        RenderedBlock {
            source_block_index: source_index,
            bounds,
            kind: RenderedBlockKind::Image { url, alt },
        }
    }

    pub(super) fn render_rule(&mut self, source_index: usize, indent_level: u32) -> RenderedBlock {
        let origin = Point::new(self.content_left(indent_level), self.cursor_y);
        let bounds = Rect::new(
            origin,
            Size::new(
                self.available_width(indent_level),
                self.style.block_spacing(),
            ),
        );
        RenderedBlock {
            source_block_index: source_index,
            bounds,
            kind: RenderedBlockKind::Rule,
        }
    }

    pub(super) fn render_feed_header(
        &mut self,
        source_index: usize,
        indent_level: u32,
        title: &str,
        subtitle: Option<&str>,
        summary: Option<&str>,
        source_url: Option<&str>,
    ) -> RenderedBlock {
        let mut composed: Vec<Block> = Vec::new();
        composed.push(Block::Heading {
            level: 1,
            spans: vec![InlineSpan::Text(title.to_string())],
        });
        if let Some(s) = subtitle {
            composed.push(Block::Heading {
                level: 2,
                spans: vec![InlineSpan::Text(s.to_string())],
            });
        }
        if let Some(s) = summary {
            composed.push(Block::Paragraph {
                spans: vec![InlineSpan::Text(s.to_string())],
            });
        }
        if let Some(url) = source_url {
            composed.push(Block::Paragraph {
                spans: vec![InlineSpan::Link {
                    url: url.to_string(),
                    title: None,
                    spans: vec![InlineSpan::Text("Open source".to_string())],
                    predicate: None,
                }],
            });
        }
        self.render_group(source_index, indent_level, &composed)
    }

    pub(super) fn render_feed_entry(
        &mut self,
        source_index: usize,
        indent_level: u32,
        title: &str,
        date: Option<&str>,
        summary: Option<&str>,
        content_address: Option<&str>,
        article_url: Option<&str>,
        source_url: Option<&str>,
    ) -> RenderedBlock {
        let mut composed: Vec<Block> = Vec::new();
        composed.push(Block::Heading {
            level: 2,
            spans: vec![InlineSpan::Text(title.to_string())],
        });
        if let Some(d) = date {
            composed.push(Block::Paragraph {
                spans: vec![InlineSpan::Emphasis(vec![InlineSpan::Text(d.to_string())])],
            });
        }
        if let Some(s) = summary {
            composed.push(Block::Paragraph {
                spans: vec![InlineSpan::Text(s.to_string())],
            });
        }
        if let Some(url) = content_address {
            composed.push(Block::Paragraph {
                spans: vec![InlineSpan::Link {
                    url: url.to_string(),
                    title: None,
                    spans: vec![InlineSpan::Text("Read here".to_string())],
                    predicate: None,
                }],
            });
        }
        if let Some(url) = article_url {
            composed.push(Block::Paragraph {
                spans: vec![InlineSpan::Link {
                    url: url.to_string(),
                    title: None,
                    spans: vec![InlineSpan::Text("Open article".to_string())],
                    predicate: None,
                }],
            });
        }
        if let Some(url) = source_url {
            composed.push(Block::Paragraph {
                spans: vec![InlineSpan::Link {
                    url: url.to_string(),
                    title: None,
                    spans: vec![InlineSpan::Text("Open source".to_string())],
                    predicate: None,
                }],
            });
        }
        self.render_group(source_index, indent_level, &composed)
    }

    pub(super) fn render_metadata_row(
        &mut self,
        source_index: usize,
        indent_level: u32,
        label: &str,
        value: &str,
    ) -> RenderedBlock {
        let spans = vec![
            InlineSpan::Strong(vec![InlineSpan::Text(format!("{label}: "))]),
            InlineSpan::Text(value.to_string()),
        ];
        let resolved = self.style.resolve(BlockRole::Metadata);
        let base = text_base_from(&resolved, self.alignment, self.style.source_presentation);
        self.render_text_block_with_spacing(
            source_index,
            indent_level,
            &spans,
            base,
            resolved.spacing_above,
            resolved.spacing_below,
        )
    }

    pub(super) fn render_badge(
        &mut self,
        source_index: usize,
        indent_level: u32,
        text: &str,
    ) -> RenderedBlock {
        let spans = vec![InlineSpan::Emphasis(vec![InlineSpan::Text(
            text.to_string(),
        )])];
        let resolved = self.style.resolve(BlockRole::Badge);
        let base = text_base_from(&resolved, self.alignment, self.style.source_presentation);
        self.render_text_block_with_spacing(
            source_index,
            indent_level,
            &spans,
            base,
            resolved.spacing_above,
            resolved.spacing_below,
        )
    }
}
