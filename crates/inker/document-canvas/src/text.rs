use std::{borrow::Cow, ops::Range};

use inker::{BlockAlignment, InlineSpan};
use parley::{
    Alignment, AlignmentOptions, FontContext, FontFamily, GenericFamily, LayoutContext, LineHeight,
    PositionedLayoutItem, StyleProperty,
};

use crate::font_table::FontInterner;
use crate::style::InlineStyle;
use crate::style_sheet::{LinkAdornment, SourcePresentation, WrapPolicy};
use crate::types::{
    GlyphRun, InteractionKind, InteractionRegion, LinkSemantics, Point, PositionedGlyph, Rect,
    SemanticInteractionId, Size, TextStyle,
};

#[derive(Clone, Debug)]
pub struct TextBaseStyle {
    pub font_size: f32,
    pub font_family: String,
    pub bold: bool,
    pub italic: bool,
    pub monospace: bool,
    pub line_height_ratio: f32,
    pub color: [f32; 4],
    pub wrap: WrapPolicy,
    pub alignment: BlockAlignment,
    pub source_presentation: SourcePresentation,
}

impl Default for TextBaseStyle {
    fn default() -> Self {
        Self {
            font_size: 14.0,
            font_family: "system-ui".to_string(),
            bold: false,
            italic: false,
            monospace: false,
            line_height_ratio: 1.4,
            color: [0.0, 0.0, 0.0, 1.0],
            wrap: WrapPolicy::Wrap,
            alignment: BlockAlignment::Start,
            source_presentation: SourcePresentation::Respect,
        }
    }
}

pub fn flatten_inline(
    spans: &[InlineSpan],
    adornment: &LinkAdornment,
    in_page_adornment: &LinkAdornment,
    base_scheme: Option<&str>,
) -> Flattened {
    let mut out = Flattened::default();
    let adornments = Adornments {
        link: adornment,
        in_page: in_page_adornment,
    };
    flatten_into(
        spans,
        InlineStyle::NORMAL,
        adornments,
        base_scheme,
        &mut out,
    );
    out
}

#[derive(Clone, Copy)]
struct Adornments<'a> {
    link: &'a LinkAdornment,
    in_page: &'a LinkAdornment,
}

#[derive(Clone, Debug, Default)]
pub struct Flattened {
    pub text: String,
    pub styles: Vec<(Range<usize>, InlineStyle)>,
    pub links: Vec<LinkAnnotation>,
    pub submissions: Vec<(Range<usize>, String)>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LinkAnnotation {
    pub range: Range<usize>,
    pub kind: InteractionKind,
    pub accessible_label: String,
}

fn flatten_into(
    spans: &[InlineSpan],
    inherited: InlineStyle,
    adornments: Adornments<'_>,
    base_scheme: Option<&str>,
    out: &mut Flattened,
) {
    for span in spans {
        match span {
            InlineSpan::Presented {
                presentation,
                spans,
            } => {
                flatten_into(
                    spans,
                    inherited.with_presentation(*presentation),
                    adornments,
                    base_scheme,
                    out,
                );
            },
            InlineSpan::Text(t) => {
                let start = out.text.len();
                out.text.push_str(t);
                let end = out.text.len();
                if start < end {
                    out.styles.push((start..end, inherited));
                }
            },
            InlineSpan::Code(t) => {
                let start = out.text.len();
                out.text.push_str(t);
                let end = out.text.len();
                if start < end {
                    out.styles.push((start..end, inherited.with_monospace()));
                }
            },
            InlineSpan::Emphasis(inner) => {
                flatten_into(inner, inherited.with_italic(), adornments, base_scheme, out);
            },
            InlineSpan::Strong(inner) => {
                flatten_into(inner, inherited.with_bold(), adornments, base_scheme, out);
            },
            InlineSpan::Link {
                url, spans: inner, ..
            } => flatten_link(
                InteractionKind::Link { url: url.clone() },
                adornments.link.prefix_for(url, base_scheme),
                inner,
                inherited,
                adornments,
                base_scheme,
                out,
            ),
            InlineSpan::Submit {
                target,
                spans: inner,
            } => {
                let start = out.text.len();
                flatten_into(inner, inherited.with_link(), adornments, base_scheme, out);
                let end = out.text.len();
                if start < end {
                    out.submissions.push((start..end, target.clone()));
                }
            },
            InlineSpan::InPage {
                target,
                spans: inner,
            } => flatten_link(
                InteractionKind::InPage {
                    block: target.block,
                    fragment: target.fragment.clone(),
                },
                adornments.in_page.prefix_for("#", base_scheme),
                inner,
                inherited,
                adornments,
                base_scheme,
                out,
            ),
            InlineSpan::SoftBreak => {
                out.text.push(' ');
            },
            InlineSpan::LineBreak => {
                out.text.push('\n');
            },
        }
    }
}

fn flatten_link(
    kind: InteractionKind,
    prefix: Option<&str>,
    inner: &[InlineSpan],
    inherited: InlineStyle,
    adornments: Adornments<'_>,
    base_scheme: Option<&str>,
    out: &mut Flattened,
) {
    let link_start = out.text.len();
    if let Some(prefix) = prefix {
        out.text.push_str(prefix);
        out.styles
            .push((link_start..out.text.len(), inherited.with_link()));
    }
    let label_start = out.text.len();
    flatten_into(inner, inherited.with_link(), adornments, base_scheme, out);
    let link_end = out.text.len();
    if link_start < link_end {
        out.links.push(LinkAnnotation {
            range: link_start..link_end,
            kind,
            accessible_label: out.text[label_start..link_end].to_string(),
        });
    }
}

#[derive(Clone, Debug)]
pub struct LaidOutText {
    pub searchable: SearchableText,
    pub glyph_runs: Vec<GlyphRun>,
    pub total_size: Size,
    pub interactions: Vec<InteractionRegion>,
}

#[derive(Clone, Debug, Default)]
pub struct SearchableText {
    pub text: String,
    pub clusters: Vec<(Range<usize>, Rect)>,
}

pub struct LayoutEnvironment {
    pub font_cx: FontContext,
    pub layout_cx: LayoutContext<InlineStyle>,
}

impl Default for LayoutEnvironment {
    fn default() -> Self {
        Self {
            font_cx: FontContext::new(),
            layout_cx: LayoutContext::new(),
        }
    }
}

impl LayoutEnvironment {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_resolver<R: crate::font::FontResolver>(resolver: &R) -> Self {
        let mut env = Self::default();
        resolver.register_with_parley(&mut env.font_cx);
        env
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GenericFontError {
    InvalidGeneric,
    InvalidFont,
}

pub fn register_generic_fonts(
    env: &mut LayoutEnvironment,
    fonts: &[(String, Vec<u8>)],
) -> Result<usize, GenericFontError> {
    if fonts.is_empty() {
        return Ok(0);
    }
    let mut validation = LayoutEnvironment::new();
    register_generic_fonts_inner(&mut validation, fonts)?;
    register_generic_fonts_inner(env, fonts)
}

fn register_generic_fonts_inner(
    env: &mut LayoutEnvironment,
    fonts: &[(String, Vec<u8>)],
) -> Result<usize, GenericFontError> {
    let mut count = 0;
    for (name, bytes) in fonts {
        let generic = match name.as_str() {
            "sans-serif" => GenericFamily::SansSerif,
            "serif" => GenericFamily::Serif,
            "monospace" => GenericFamily::Monospace,
            "system-ui" => GenericFamily::SystemUi,
            _ => return Err(GenericFontError::InvalidGeneric),
        };
        let mut families = env.font_cx.collection.register_fonts(
            parley::fontique::Blob::new(std::sync::Arc::new(bytes.clone())),
            None,
        );
        if families.is_empty() {
            return Err(GenericFontError::InvalidFont);
        }
        families.sort_by_key(|(id, _)| {
            env.font_cx
                .collection
                .family_name(*id)
                .unwrap_or("")
                .to_owned()
        });
        count += families.len();
        env.font_cx
            .collection
            .set_generic_families(generic, families.into_iter().map(|(id, _)| id));
    }
    Ok(count)
}

pub fn layout_text_block(
    env: &mut LayoutEnvironment,
    flattened: &Flattened,
    base: &TextBaseStyle,
    link_color: [f32; 4],
    code_color: [f32; 4],
    available_width: f32,
    origin: Point,
    fonts: &mut FontInterner,
) -> LaidOutText {
    layout_text_block_with_link_identity_base(
        env,
        flattened,
        base,
        link_color,
        code_color,
        available_width,
        origin,
        fonts,
        SemanticInteractionId::from_lowered_ordinal(1),
    )
}

fn rgb(color: [u8; 3]) -> [f32; 4] {
    [
        color[0] as f32 / 255.0,
        color[1] as f32 / 255.0,
        color[2] as f32 / 255.0,
        1.0,
    ]
}

fn family_label_from_brush(brush: InlineStyle, base: &TextBaseStyle) -> String {
    if (brush.monospace && !base.monospace)
        || (base.monospace && matches!(base.font_family.as_str(), "" | "system-ui" | "monospace"))
    {
        "monospace".to_string()
    } else {
        base.font_family.clone()
    }
}

#[cfg(test)]
#[path = "text/tests.rs"]
mod tests;

#[path = "text/layout.rs"]
mod layout;

pub(crate) use layout::layout_text_block_with_link_identity_base;
