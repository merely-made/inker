pub use fleece_extract::*;

#[cfg(any(feature = "article", feature = "page-links"))]
mod html_doc;

#[cfg(feature = "article")]
mod article;
#[cfg(feature = "article")]
pub use article::{article_from_html, page_text_from_html};

#[cfg(feature = "clip")]
pub mod clip;
#[cfg(all(feature = "crawl", not(target_arch = "wasm32")))]
pub mod crawl;
#[cfg(feature = "eidetic-bridge")]
pub mod eidetic_bridge;
#[cfg(feature = "page-links")]
pub mod page_links;
#[cfg(feature = "portable-clip")]
pub mod portable_clip;
#[cfg(feature = "retained-traversal")]
pub mod retained_traversal;
pub mod traversal;

#[cfg(feature = "eidetic-bridge")]
pub use eidetic_bridge::{
    CaptureIdentity, ExternalWebResource, FLEECE_ANNOTATION_SCHEMA_REF, FleeceAnnotationRecord,
    FleeceExtractionRecord, WebAnnotationEnvelope, WebAnnotationTarget,
    bootstrap_fleece_annotation_schema, load_fleece_annotation, save_fleece_annotation,
};
