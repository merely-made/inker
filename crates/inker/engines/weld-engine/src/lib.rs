#![doc(html_root_url = "https://docs.rs/weld-engine/0.0.1")]

pub mod engine;
pub mod producer;
#[cfg(feature = "welding-0-15")]
pub mod welding_0_15;

pub use engine::{WELD_CHROMIUM_ENGINE_ID, WeldEngine, WeldProducerFactory};
pub use producer::{WeldFrame, WeldProducer, WeldSurface};
#[cfg(feature = "welding-0-15")]
pub use welding_0_15::{
    POPUP_TEXTURE_KIND, WeldingNativeFramePayload, WeldingPopupTexturePayload, WeldingSurface,
    into_welding_native_frame, into_welding_popup_texture, map_request_filter,
};
