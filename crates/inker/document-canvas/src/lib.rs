#![doc(html_root_url = "https://docs.rs/document-canvas/0.0.1")]

pub mod font;
pub mod font_table;
pub mod layout;
pub mod paint_list;
pub mod style;
pub mod style_sheet;
pub mod text;
pub mod types;

#[cfg(feature = "netrender")]
pub mod netrender_backend;

pub use font::{FontResolver, NoFontResolver};
pub use font_table::FontTable;
pub use layout::{LaidOutDocument, layout_document, layout_document_with_folds};
pub use paint_list::{InkerPaintList, paint_list_from_packet, paint_list_from_packet_with_images};
pub use parley::segmenter_dictionaries::{
    DictionaryBlob, DictionaryBlobError, SegmenterDictionaries,
};
pub use style::{ColorVocabulary, InlineStyle};
pub use style_sheet::{
    BlockRole, BlockStyle, ColorToken, DocumentStyleSheet, FocusIndicator, FontChoice,
    HeadingStyle, LinkAdornment, ResolvedBlockStyle, RoleStyles, SizeSpec, SoftBreak,
    SourcePresentation, WrapPolicy,
};
pub use types::{
    DecodedImage, DocumentRenderPacket, FontFaceId, GlyphRun, InteractionKind, InteractionRegion,
    LinkSemantics, Point, PositionedGlyph, Rect, RenderedBlock, RenderedBlockKind,
    SemanticInteractionId, Size, TextStyle, Viewport,
};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

pub const STAGE: &str = "pre-alpha";
