use netrender::{Scene, SceneOp};
use paint_list_render::TranslationError;

use crate::font_table::FontTable;
use std::collections::HashMap;

use crate::paint_list::{paint_list_from_packet, paint_list_from_packet_with_images};
use crate::style::ColorVocabulary;
use crate::types::{DecodedImage, DocumentRenderPacket};

pub fn scene_from_packet(
    packet: &DocumentRenderPacket,
    fonts: &FontTable,
    colors: &ColorVocabulary,
) -> Result<Scene, TranslationError> {
    let list = paint_list_from_packet(packet, fonts, colors);
    paint_list_render::translate_paint_list(&list).map(bounded_text_draws)
}

pub fn scene_from_packet_with_images(
    packet: &DocumentRenderPacket,
    fonts: &FontTable,
    colors: &ColorVocabulary,
    images: &HashMap<String, DecodedImage>,
) -> Result<Scene, TranslationError> {
    let list = paint_list_from_packet_with_images(packet, fonts, colors, images);
    paint_list_render::translate_paint_list(&list).map(bounded_text_draws)
}

fn bounded_text_draws(mut scene: Scene) -> Scene {
    scene.ops = scene
        .ops
        .into_iter()
        .flat_map(|op| match op {
            SceneOp::GlyphRun(run) if run.glyphs.len() > 32 => run
                .glyphs
                .chunks(32)
                .map(|glyphs| {
                    let mut part = run.clone();
                    part.glyphs = glyphs.to_vec();
                    SceneOp::GlyphRun(part)
                })
                .collect::<Vec<_>>(),
            op => vec![op],
        })
        .collect();
    scene
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::layout_document;
    use crate::style_sheet::DocumentStyleSheet;
    use crate::types::Viewport;
    use inker::{Block, DocumentProvenance, DocumentTrustState, EngineDocument, InlineSpan};

    fn doc(blocks: Vec<Block>) -> EngineDocument {
        EngineDocument {
            address: "doc:netrender-test".into(),
            title: None,
            content_type: "text/plain".into(),
            lang: None,
            provenance: DocumentProvenance::default(),
            trust: DocumentTrustState::Unknown,
            diagnostics: Vec::new(),
            navigation: Default::default(),
            blocks,
        }
    }

    fn scene_for(blocks: Vec<Block>) -> Scene {
        let laid = layout_document(
            &doc(blocks),
            Viewport::new(640.0, 480.0),
            &DocumentStyleSheet::default(),
        );
        scene_from_packet(&laid.packet, &laid.fonts, &ColorVocabulary::default()).unwrap()
    }

    #[test]
    fn empty_packet_produces_empty_scene() {
        let scene = scene_for(vec![]);
        assert_eq!(scene.ops.len(), 0);
    }

    #[test]
    fn text_lowers_to_glyph_run() {
        let scene = scene_for(vec![Block::Paragraph {
            spans: vec![InlineSpan::Text("hello".into())],
        }]);
        let glyph_runs = scene
            .ops
            .iter()
            .filter(|op| matches!(op, netrender::SceneOp::GlyphRun(_)))
            .count();
        assert!(glyph_runs >= 1, "expected at least one GlyphRun op");
    }

    #[test]
    fn large_reading_draws_preserve_every_shaped_glyph_and_resource() {
        let mut style = DocumentStyleSheet::default();
        style.body_font_size = 36.0;
        let laid = layout_document(
            &doc(vec![Block::Paragraph {
                spans: vec![InlineSpan::Text(
                    "A measured reading line retains every shaped glyph. ".repeat(20),
                )],
            }]),
            Viewport::new(2200.0, 1382.0),
            &style,
        );
        let raw = paint_list_render::translate_paint_list(&paint_list_from_packet(
            &laid.packet,
            &laid.fonts,
            &style.colors,
        ))
        .unwrap();
        assert!(raw.iter_glyph_runs().any(|run| run.glyphs.len() > 32));
        let bounded = scene_from_packet(&laid.packet, &laid.fonts, &style.colors).unwrap();
        let glyphs = |scene: &Scene| {
            scene
                .iter_glyph_runs()
                .flat_map(|run| {
                    run.glyphs
                        .iter()
                        .map(move |glyph| (run.font_id, run.font_size, glyph.id, glyph.x, glyph.y))
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(
            glyphs(&raw),
            glyphs(&bounded),
            "shaping and absolute positions are unchanged"
        );
        assert_eq!(raw.fonts.len(), bounded.fonts.len());
        for (before, after) in raw.fonts.iter().zip(&bounded.fonts) {
            assert_eq!(before.index, after.index);
            assert_eq!(before.data.as_ref(), after.data.as_ref());
        }
        assert!(bounded.iter_glyph_runs().all(|run| run.glyphs.len() <= 32));
    }

    #[test]
    fn viewport_rounds_to_u32() {
        let laid = layout_document(
            &doc(vec![]),
            Viewport::new(640.4, 480.6),
            &DocumentStyleSheet::default(),
        );
        let scene =
            scene_from_packet(&laid.packet, &laid.fonts, &ColorVocabulary::default()).unwrap();
        assert_eq!(scene.viewport_width, 640);
        assert_eq!(scene.viewport_height, 481);
    }
}
