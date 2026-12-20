use serde::{Deserialize, Serialize};
use std::sync::Arc;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DecodedImage {
    pub width: u32,
    pub height: u32,
    pub rgba8: Arc<Vec<u8>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Viewport {
    pub width: f32,
    pub height: f32,
    pub scale_factor: f32,
}

impl Viewport {
    pub fn new(width: f32, height: f32) -> Self {
        Self {
            width,
            height,
            scale_factor: 1.0,
        }
    }

    pub fn with_scale_factor(mut self, scale_factor: f32) -> Self {
        self.scale_factor = scale_factor;
        self
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Default, Serialize, Deserialize)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

impl Point {
    pub const ZERO: Self = Self { x: 0.0, y: 0.0 };

    pub fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Default, Serialize, Deserialize)]
pub struct Size {
    pub width: f32,
    pub height: f32,
}

impl Size {
    pub fn new(width: f32, height: f32) -> Self {
        Self { width, height }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Default, Serialize, Deserialize)]
pub struct Rect {
    pub origin: Point,
    pub size: Size,
}

impl Rect {
    pub fn new(origin: Point, size: Size) -> Self {
        Self { origin, size }
    }

    pub fn from_xywh(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self {
            origin: Point::new(x, y),
            size: Size::new(w, h),
        }
    }

    pub fn max_x(&self) -> f32 {
        self.origin.x + self.size.width
    }

    pub fn max_y(&self) -> f32 {
        self.origin.y + self.size.height
    }

    pub fn outline(&self, width: f32) -> [Rect; 4] {
        let width = width.min(self.size.width * 0.5).min(self.size.height * 0.5);
        let Rect { origin, size } = *self;
        [
            Rect::from_xywh(origin.x, origin.y, size.width, width),
            Rect::from_xywh(origin.x, self.max_y() - width, size.width, width),
            Rect::from_xywh(origin.x, origin.y, width, size.height),
            Rect::from_xywh(self.max_x() - width, origin.y, width, size.height),
        ]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct PositionedGlyph {
    pub glyph_id: u32,
    pub x: f32,
    pub y: f32,
    pub advance: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub struct FontFaceId(pub u32);

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GlyphRun {
    pub origin: Point,
    pub font_size: f32,
    pub font_face: FontFaceId,
    pub font_family: String,
    pub font_weight: u16,
    pub font_style: TextStyle,
    pub glyphs: Vec<PositionedGlyph>,
    pub baseline_y: f32,
    pub color: [f32; 4],
    pub background: Option<[f32; 4]>,
    pub underline: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TextStyle {
    Normal,
    Italic,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RenderedBlock {
    pub source_block_index: usize,
    pub bounds: Rect,
    pub kind: RenderedBlockKind,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum RenderedBlockKind {
    Text { glyph_runs: Vec<GlyphRun> },
    Image { url: String, alt: String },
    Rule,
    Group { children: Vec<RenderedBlock> },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct InteractionRegion {
    pub bounds: Rect,
    pub kind: InteractionKind,
    pub link_semantics: Option<LinkSemantics>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SemanticInteractionId(u64);

impl SemanticInteractionId {
    pub(crate) const fn from_lowered_ordinal(ordinal: u64) -> Self {
        Self(ordinal)
    }

    pub(crate) fn offset(self, count: usize) -> Self {
        let count = u64::try_from(count).expect("link count fits in a semantic interaction id");
        Self(
            self.0
                .checked_add(count)
                .expect("document contains too many link interactions"),
        )
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LinkSemantics {
    pub identity: SemanticInteractionId,
    pub accessible_label: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum InteractionKind {
    Link { url: String },
    Submit { target: String },
    Fold { fold: usize },
    InPage {
        block: Option<usize>,
        fragment: Option<String>,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DocumentRenderPacket {
    pub viewport: Viewport,
    pub content_bounds: Rect,
    pub blocks: Vec<RenderedBlock>,
    pub interactions: Vec<InteractionRegion>,
}

impl DocumentRenderPacket {
    pub fn window(&self, band_y: f32, band_h: f32) -> DocumentRenderPacket {
        self.window_rect(0.0, band_y, self.viewport.width, band_h)
    }

    pub fn window_rect(
        &self,
        left: f32,
        top: f32,
        width: f32,
        height: f32,
    ) -> DocumentRenderPacket {
        let right = left + width;
        let bottom = top + height;
        let blocks = self
            .blocks
            .iter()
            .filter_map(|block| window_block(block, left, top, right, bottom))
            .collect();
        let interactions = self
            .interactions
            .iter()
            .filter(|region| rect_intersects_rect(region.bounds, left, top, right, bottom))
            .map(|r| InteractionRegion {
                bounds: translate_rect(r.bounds, -left, -top),
                kind: r.kind.clone(),
                link_semantics: r.link_semantics.clone(),
            })
            .collect();
        DocumentRenderPacket {
            viewport: Viewport {
                width,
                height,
                scale_factor: self.viewport.scale_factor,
            },
            content_bounds: Rect::from_xywh(0.0, 0.0, width, height),
            blocks,
            interactions,
        }
    }

    pub fn link_at(&self, x: f32, y: f32) -> Option<&str> {
        self.interactions
            .iter()
            .rev()
            .filter(|r| rect_contains(r.bounds, x, y))
            .find_map(|r| match &r.kind {
                InteractionKind::Link { url } => Some(url.as_str()),
                InteractionKind::Submit { .. }
                | InteractionKind::Fold { .. }
                | InteractionKind::InPage { .. } => None,
            })
    }

    pub fn interaction_at(&self, x: f32, y: f32) -> Option<&InteractionKind> {
        self.interactions
            .iter()
            .rev()
            .find(|r| rect_contains(r.bounds, x, y))
            .map(|r| &r.kind)
    }

    pub fn top_level_block(&self, source_index: usize) -> Option<&RenderedBlock> {
        self.blocks
            .iter()
            .find(|block| block.source_block_index == source_index)
    }

    pub fn block_at(&self, x: f32, y: f32) -> Option<&RenderedBlock> {
        fn deepest(blocks: &[RenderedBlock], x: f32, y: f32) -> Option<&RenderedBlock> {
            blocks.iter().rev().find_map(|b| {
                if !rect_contains(b.bounds, x, y) {
                    return None;
                }
                if let RenderedBlockKind::Group { children } = &b.kind {
                    if let Some(child) = deepest(children, x, y) {
                        return Some(child);
                    }
                }
                Some(b)
            })
        }
        deepest(&self.blocks, x, y)
    }
}

fn rect_intersects_rect(r: Rect, left: f32, top: f32, right: f32, bottom: f32) -> bool {
    r.origin.x < right && r.max_x() > left && r.origin.y < bottom && r.max_y() > top
}

fn rect_contains(r: Rect, x: f32, y: f32) -> bool {
    x >= r.origin.x && x <= r.max_x() && y >= r.origin.y && y <= r.max_y()
}

fn translate_rect(r: Rect, dx: f32, dy: f32) -> Rect {
    Rect::new(Point::new(r.origin.x + dx, r.origin.y + dy), r.size)
}

fn window_block(
    block: &RenderedBlock,
    left: f32,
    top: f32,
    right: f32,
    bottom: f32,
) -> Option<RenderedBlock> {
    if !rect_intersects_rect(block.bounds, left, top, right, bottom) {
        return None;
    }
    let kind = match &block.kind {
        RenderedBlockKind::Text { glyph_runs } => RenderedBlockKind::Text {
            glyph_runs: glyph_runs
                .iter()
                .map(|run| {
                    let mut run = run.clone();
                    run.origin = Point::new(run.origin.x - left, run.origin.y - top);
                    run
                })
                .collect(),
        },
        RenderedBlockKind::Group { children } => RenderedBlockKind::Group {
            children: children
                .iter()
                .filter_map(|child| window_block(child, left, top, right, bottom))
                .collect(),
        },
        RenderedBlockKind::Image { url, alt } => RenderedBlockKind::Image {
            url: url.clone(),
            alt: alt.clone(),
        },
        RenderedBlockKind::Rule => RenderedBlockKind::Rule,
    };
    Some(RenderedBlock {
        source_block_index: block.source_block_index,
        bounds: translate_rect(block.bounds, -left, -top),
        kind,
    })
}

#[cfg(test)]
#[path = "types/window_tests.rs"]
mod window_tests;
