#![doc(html_root_url = "https://docs.rs/nematic/0.1.0")]

#[cfg(feature = "readers")]
pub mod feed;
#[cfg(feature = "readers")]
pub mod file;
#[cfg(feature = "readers")]
pub mod finger;
#[cfg(feature = "gemtext")]
pub mod gemtext;
#[cfg(feature = "readers")]
pub mod gopher;
#[cfg(feature = "readers")]
pub mod guppy;
#[cfg(feature = "html-fragment")]
pub mod html;
#[cfg(feature = "readers")]
pub mod knot;

#[cfg(feature = "markdown")]
pub mod markdown;
#[cfg(feature = "readers")]
pub mod micron;
#[cfg(feature = "readers")]
pub mod misfin;
#[cfg(feature = "markdown")]
pub mod native_directives;
#[cfg(feature = "readers")]
pub mod nex;
#[cfg(feature = "readers")]
pub mod scroll;
#[cfg(feature = "readers")]
pub mod spartan;
#[cfg(feature = "readers")]
pub mod text;
#[cfg(feature = "readers")]
pub mod titan;

#[cfg(feature = "readers")]
pub use feed::{ENGINE_ID as ENGINE_FEED, FeedEngine};
#[cfg(feature = "readers")]
pub use file::{ENGINE_ID as ENGINE_FILE, FileEngine};
#[cfg(feature = "readers")]
pub use finger::{ENGINE_ID as ENGINE_FINGER, FingerEngine};
#[cfg(feature = "gemtext")]
pub use gemtext::{ENGINE_ID as ENGINE_GEMTEXT, GemtextEngine};
#[cfg(feature = "readers")]
pub use gopher::{ENGINE_ID as ENGINE_GOPHER, GopherEngine};
#[cfg(feature = "readers")]
pub use guppy::{ENGINE_ID as ENGINE_GUPPY, GuppyEngine};
#[cfg(feature = "html-fragment")]
pub use html::{ENGINE_ID as ENGINE_HTML, HtmlFragmentEngine};
#[cfg(feature = "readers")]
pub use knot::djot::{DjotKnotEngine, DjotKnotEngine as DjotEngine, ENGINE_ID as ENGINE_DJOT};
#[cfg(feature = "markdown")]
pub use markdown::{ENGINE_ID as ENGINE_MARKDOWN, MarkdownEngine};
#[cfg(feature = "readers")]
pub use micron::{ENGINE_ID as ENGINE_MICRON_SUBSET, MicronSubsetEngine};
#[cfg(feature = "readers")]
pub use micron::{ENGINE_MICRON, MicronEngine};
#[cfg(feature = "readers")]
pub use misfin::{ENGINE_ID as ENGINE_MISFIN, MisfinEngine};
#[cfg(feature = "readers")]
pub use nex::{ENGINE_ID as ENGINE_NEX, NexEngine};
#[cfg(feature = "readers")]
pub use scroll::{ENGINE_ID as ENGINE_SCROLL, ScrollEngine};
#[cfg(feature = "readers")]
pub use spartan::{ENGINE_ID as ENGINE_SPARTAN, SpartanEngine};
#[cfg(feature = "readers")]
pub use text::{ENGINE_ID as ENGINE_TEXT, TextEngine};
#[cfg(feature = "readers")]
pub use titan::{ENGINE_ID as ENGINE_TITAN, TitanEngine};

use inker::Engine;

pub fn engines() -> Vec<Box<dyn Engine>> {
    #[cfg(feature = "readers")]
    let engines: Vec<Box<dyn Engine>> = vec![
        Box::new(MarkdownEngine::new()),
        Box::new(MicronSubsetEngine::new()),
        Box::new(MicronEngine::new()),
        Box::new(GemtextEngine::new()),
        Box::new(GopherEngine::new()),
        Box::new(FeedEngine::new()),
        Box::new(TextEngine::new()),
        Box::new(FileEngine::new()),
        Box::new(FingerEngine::new()),
        Box::new(DjotEngine::new()),
        Box::new(ScrollEngine::new()),
        Box::new(SpartanEngine::new()),
        Box::new(TitanEngine::new()),
        Box::new(MisfinEngine::new()),
        Box::new(NexEngine::new()),
        Box::new(GuppyEngine::new()),
        #[cfg(feature = "html-fragment")]
        Box::new(HtmlFragmentEngine::new()),
    ];
    #[cfg(not(feature = "readers"))]
    let engines: Vec<Box<dyn Engine>> = vec![
        #[cfg(feature = "markdown")]
        Box::new(MarkdownEngine::new()),
        #[cfg(feature = "gemtext")]
        Box::new(GemtextEngine::new()),
    ];
    engines
}

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

pub const STAGE: &str = "pre-alpha";

#[cfg(all(test, not(feature = "readers")))]
#[test]
fn narrow_inventory_contains_only_requested_readers() {
    let engines = engines();
    let ids: Vec<_> = engines.iter().map(|reader| reader.engine_id()).collect();
    let expected: &[&str] = &[
        #[cfg(feature = "markdown")]
        ENGINE_MARKDOWN,
        #[cfg(feature = "gemtext")]
        ENGINE_GEMTEXT,
    ];
    assert_eq!(ids, expected);
}

#[cfg(all(test, feature = "readers"))]
mod tests {
    use super::*;
    use inker::routing::{
        EngineRouteDecision, SurfaceContract, SurfaceContractMode, SurfaceTargetId,
    };
    use inker::{EngineInput, EngineRegistry};

    fn decision(engine_id: &str) -> EngineRouteDecision {
        EngineRouteDecision {
            engine_id: engine_id.to_string(),
            surface_contract: SurfaceContract {
                target: SurfaceTargetId::new("test:1"),
                mode: SurfaceContractMode::Headless,
            },
        }
    }

    #[test]
    fn engines_helper_registers_all_default_engines() {
        let mut registry = EngineRegistry::new();
        for engine in engines() {
            registry.register(engine);
        }
        let mut ids: Vec<&str> = registry.engine_ids().collect();
        ids.sort();
        let mut expected = vec![
            ENGINE_FEED,
            ENGINE_FILE,
            ENGINE_FINGER,
            ENGINE_GEMTEXT,
            ENGINE_GOPHER,
            ENGINE_GUPPY,
            ENGINE_DJOT,
            ENGINE_MARKDOWN,
            ENGINE_MICRON_SUBSET,
            ENGINE_MICRON,
            ENGINE_MISFIN,
            ENGINE_NEX,
            ENGINE_SCROLL,
            ENGINE_SPARTAN,
            ENGINE_TEXT,
            ENGINE_TITAN,
        ];
        #[cfg(feature = "html-fragment")]
        expected.push(ENGINE_HTML);
        expected.sort();
        assert_eq!(ids, expected);
    }

    #[test]
    fn end_to_end_routing_with_default_policy_dispatches_to_gemtext() {
        use inker::routing::{EngineRoutePolicy, EngineRouteRequest, WorkspaceRouteId};

        let policy = EngineRoutePolicy::default();
        let request = EngineRouteRequest {
            workspace_id: WorkspaceRouteId::new("main"),
            view: None,
            node: None,
            address: "gemini://capsule.test/".to_string(),
            content_type: None,
            pinned_engine: None,
        };
        let decision = policy.route(&request);

        let mut registry = EngineRegistry::new();
        for engine in engines() {
            registry.register(engine);
        }

        let doc = registry
            .dispatch(
                &decision,
                &EngineInput::new("gemini://capsule.test/", "# Hello\n\ntext"),
            )
            .expect("dispatch");
        assert_eq!(doc.title.as_deref(), Some("Hello"));
        assert_eq!(decision.engine_id, ENGINE_GEMTEXT);
    }

    #[test]
    fn engines_helper_can_dispatch_each_id() {
        let mut registry = EngineRegistry::new();
        for engine in engines() {
            registry.register(engine);
        }
        let mut ids = vec![
            ENGINE_MARKDOWN,
            ENGINE_MICRON_SUBSET,
            ENGINE_MICRON,
            ENGINE_GEMTEXT,
            ENGINE_GOPHER,
            ENGINE_TEXT,
            ENGINE_FILE,
            ENGINE_FINGER,
            ENGINE_SCROLL,
            ENGINE_MISFIN,
            ENGINE_GUPPY,
        ];
        #[cfg(feature = "html-fragment")]
        ids.push(ENGINE_HTML);
        for id in ids {
            let result = registry.dispatch(&decision(id), &EngineInput::new("a:b", "hi"));
            assert!(result.is_ok(), "dispatch for {id} failed: {result:?}");
        }
        let result = registry.dispatch(
            &decision(ENGINE_FEED),
            &EngineInput::new(
                "feed:1",
                r#"<?xml version="1.0"?><rss version="2.0"><channel/></rss>"#,
            ),
        );
        assert!(
            result.is_ok(),
            "dispatch for {ENGINE_FEED} failed: {result:?}"
        );
    }
}
