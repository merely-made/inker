#![doc(html_root_url = "https://docs.rs/scrying-engine/0.0.1")]

pub mod engine;
pub mod producer;
pub mod translation;
#[cfg(windows)]
pub mod webview2;

pub use engine::{ProducerFactory, SCRYING_WEB_ENGINE_ID, ScryingTileEngine};
pub use producer::ScryingProducer;
pub use scrying;
pub use translation::{ScryingNativeFramePayload, into_scrying_native_frame};
