#[cfg(feature = "reader")]
pub mod reader;
mod remote;
mod session;
pub mod smolweb;
pub use document_canvas::{DictionaryBlob, DictionaryBlobError, SegmenterDictionaries};
pub use genet_host_api::{ResourceFetchPolicy, ResourceFetcher};
#[cfg(feature = "reader")]
pub use reader::{
    ReaderAccessibilityLink, ReaderAccessibilitySnapshot, ReaderDocumentSession,
    ReaderSessionEngine, lower_article,
};
pub use remote::RemoteFetcher;
pub use session::SmolwebDocumentSession;
#[cfg(any(feature = "gemtext", feature = "markdown"))]
pub use session::SmolwebSessionEngine;
pub use smolweb::{
    InPageNavigation, ModeProfile, SmolwebDocument, SmolwebInlineMediaPolicy, SmolwebPalette,
    SmolwebTheme,
};
#[cfg(feature = "retained-clips")]
pub mod retained_clip;

pub mod reading_style;
pub use reading_style::{ReaderFontStyle, ReaderRole, ReaderStyles, ReadingAnchor, ReadingPreferences};
pub mod typography;
mod reading_find;
pub use typography::document_style_with_typography;

mod reading_anchor;
pub mod reading_lifecycle;

pub fn reading_excerpt(document:&inker::EngineDocument)->Option<String> {
    fn prose(block:&inker::Block)->Option<String> {
        use inker::Block;
        match block {
            Block::Paragraph{spans}=>Some(inker::inline_text(spans)),
            Block::Presented{block,..}=>prose(block),
            Block::Quote{blocks}=>blocks.iter().find_map(prose),
            Block::List{items,..}=>items.iter().flatten().find_map(prose),
            _=>None,
        }
    }
    document.blocks.iter().filter_map(prose).find(|text|!text.trim().is_empty()).map(|text|text.chars().take(280).collect())
}
