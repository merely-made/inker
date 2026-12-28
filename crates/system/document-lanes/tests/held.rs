#![cfg(feature = "gemtext")]

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use genet_host_api::{ResourceFetchResponse, ResourceFetcher, ResourceRequest};
use inker::routing::{
    ENGINE_NEMATIC_GEMTEXT as GEMTEXT, ENGINE_NEMATIC_MARKDOWN as MARKDOWN, ReaderAvailability,
};
use inker::{
    DocumentSession, EngineInput, EngineRoutePolicy, EngineRouteRequest, SessionEngine,
    SessionError, SessionRegistry, SessionSpawnRequest,
};
use mere_document_lanes::{SmolwebDocumentSession, SmolwebSessionEngine, SmolwebTheme};
use netrender::Scene;

const ADDRESS: &str = "gemini://held.test/start";
const MARKDOWN_TYPE: &str = "Text/Markdown; charset=utf-8; lang=en";
const BODY: &str = "# Start\n\n[Open](gemini://held.test/next)\n";

struct NeverFetch;
impl ResourceFetcher for NeverFetch {
    fn fetch(&self, _: &str) -> Option<Vec<u8>> {
        panic!("held response fetched again");
    }
    fn fetch_request(&self, _: &ResourceRequest) -> Option<ResourceFetchResponse> {
        panic!("held response fetched again");
    }
}

struct Counted {
    engine: SmolwebSessionEngine<NeverFetch>,
    calls: Arc<AtomicUsize>,
}

impl SessionEngine<Scene> for Counted {
    fn engine_id(&self) -> &str {
        self.engine.engine_id()
    }

    fn spawn(
        &self,
        request: &SessionSpawnRequest,
    ) -> Result<Box<dyn DocumentSession<Scene>>, SessionError> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        self.engine.spawn(request)
    }
}

fn register(registry: &mut SessionRegistry<Scene>, id: &str) -> Arc<AtomicUsize> {
    let calls = Arc::new(AtomicUsize::new(0));
    registry.register(Box::new(Counted {
        engine: SmolwebSessionEngine::held(id, NeverFetch, SmolwebTheme::Plain),
        calls: calls.clone(),
    }));
    calls
}

#[test]
fn a_missing_or_disabled_reader_never_spawns_or_reinterprets_a_response() {
    use ReaderAvailability::*;
    let mut registry = SessionRegistry::new();
    let gemtext_calls = register(&mut registry, GEMTEXT);
    #[cfg(feature = "markdown")]
    let markdown_calls = register(&mut registry, MARKDOWN);
    let page = SessionSpawnRequest::new(ADDRESS).with_body(BODY);
    let mut current = registry.spawn(GEMTEXT, &page).unwrap();
    assert!(current.inspect().unwrap().links.is_empty());
    let held = page.with_content_type(MARKDOWN_TYPE);
    let request = EngineRouteRequest {
        address: held.address.clone(),
        content_type: held.content_type.clone(),
        workspace_id: Default::default(),
        view: None,
        node: None,
        pinned_engine: None,
    };
    let open = |enabled: bool| {
        let route = EngineRoutePolicy::default().route_response(
            &request,
            |id| {
                if !registry.contains(id) {
                    Absent
                } else if id == MARKDOWN && !enabled {
                    Disabled
                } else {
                    Available
                }
            },
            false,
        );
        let next = route
            .selected
            .as_ref()
            .map(|choice| registry.spawn(&choice.engine_id, &held).unwrap());
        (route, next)
    };
    let (route, next) = open(false);
    assert!(next.is_none());
    assert_eq!(route.skipped.len(), 1);
    assert_eq!(route.skipped[0].engine_id, MARKDOWN);
    assert_eq!(
        route.skipped[0].reason,
        if cfg!(feature = "markdown") {
            Disabled
        } else {
            Absent
        }
    );
    #[cfg(feature = "markdown")]
    assert_eq!(markdown_calls.load(Ordering::SeqCst), 0);
    let (route, next) = open(true);
    #[cfg(feature = "markdown")]
    {
        assert_eq!(route.selected.unwrap().engine_id, MARKDOWN);
        assert_eq!(markdown_calls.load(Ordering::SeqCst), 1);
        let next = next.unwrap();
        assert_eq!(next.inspect().unwrap().links, ["gemini://held.test/next"]);
        let doc = next
            .as_any_ref()
            .downcast_ref::<SmolwebDocumentSession>()
            .unwrap()
            .document()
            .document();
        assert_eq!(doc.content_type, MARKDOWN_TYPE);
        assert_eq!(doc.provenance.source_kind.as_deref(), Some(MARKDOWN));
    }
    #[cfg(not(feature = "markdown"))]
    {
        assert!(next.is_none());
        assert_eq!(route.skipped[0].reason, Absent);
        let absent = SmolwebSessionEngine::held(MARKDOWN, NeverFetch, SmolwebTheme::Plain);
        assert!(
            matches!(absent.spawn(&held), Err(SessionError::EngineNotFound(id)) if id == MARKDOWN)
        );
    }
    assert_eq!(gemtext_calls.load(Ordering::SeqCst), 1);
    current.try_frame(320, 200).unwrap();
    assert_eq!(current.inspect().unwrap().headings, ["Start"]);
}

#[test]
fn explicit_media_type_and_held_body_are_checked_before_rendering() {
    let engine = SmolwebSessionEngine::held(GEMTEXT, NeverFetch, SmolwebTheme::Plain);
    let page = SessionSpawnRequest::new(ADDRESS);
    assert!(matches!(
        engine.spawn(&page),
        Err(SessionError::Unsupported(_))
    ));
    let page = page.with_body(BODY);
    let mut session = engine.spawn(&page).unwrap();
    let current = session
        .as_any()
        .downcast_mut::<SmolwebDocumentSession>()
        .unwrap();
    let revision = current.content_revision();
    for media in [MARKDOWN_TYPE, "application/x-unknown"] {
        let wrong = page.clone().with_content_type(media);
        assert!(matches!(
            engine.spawn(&wrong),
            Err(SessionError::Unsupported(_))
        ));
        let input = EngineInput::new(ADDRESS, "# Wrong").with_content_type(media);
        assert!(
            current
                .document_mut()
                .replace_selected(GEMTEXT, &input)
                .is_err()
        );
        assert_eq!(current.content_revision(), revision);
        assert_eq!(current.inspect().unwrap().headings, ["Start"]);
    }
}
