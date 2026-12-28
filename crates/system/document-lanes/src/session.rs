use std::any::Any;

use document_session_api::{Coverage, DocumentIssue, Heading, Inspection, InspectionField, InspectionLimit};

use document_canvas::InteractionKind;
#[cfg(any(feature = "gemtext", feature = "markdown"))]
use genet_host_api::ResourceFetcher;
use inker::session_engine::{
    DocumentSession, SessionButtonState, SessionClick, SessionCursor, SessionEffect,
    SessionFocusDirection, SessionFormMethod, SessionFormSubmission, SessionKey, SessionLink,
    SessionModifiers, SessionScrollKey,
};
use inker::{DocumentCapabilities, DocumentCapabilityStatus, EngineDocument};
use netrender::Scene;

use crate::{InPageNavigation, SmolwebDocument};
#[cfg(any(feature = "gemtext", feature = "markdown"))]
use crate::{SmolwebInlineMediaPolicy, SmolwebTheme};
#[cfg(any(feature = "gemtext", feature = "markdown"))]
use inker::{SessionEngine, SessionError, SessionSpawnRequest};

fn retained_document_capabilities(_find_reason: impl Into<String>) -> DocumentCapabilities {
    DocumentCapabilities {
        find_in_page: DocumentCapabilityStatus::Supported,
        page_zoom: DocumentCapabilityStatus::unsupported(
            "smolweb sessions do not expose page zoom",
        ),
        page_capture: DocumentCapabilityStatus::unsupported(
            "retained sessions do not capture rendered pages",
        ),
        navigation: DocumentCapabilityStatus::Partial {
            detail: "the host owns document lineage, policy, and refetch".into(),
        },
    }
}

#[cfg(any(feature = "gemtext", feature = "markdown"))]
pub struct SmolwebSessionEngine<Fetch> {
    engine_id: String,
    fetcher: Fetch,
    held_only: bool,
    theme: SmolwebTheme,
    inline_media: SmolwebInlineMediaPolicy,
}

#[cfg(any(feature = "gemtext", feature = "markdown"))]
impl<Fetch> SmolwebSessionEngine<Fetch> {
    pub fn new(engine_id: impl Into<String>, fetcher: Fetch, theme: SmolwebTheme) -> Self {
        Self {
            engine_id: engine_id.into(),
            fetcher,
            held_only: !cfg!(feature = "smolweb"),
            theme,
            inline_media: SmolwebInlineMediaPolicy::default(),
        }
    }

    /// Accept only a supplied body, even if another dependency enables
    /// broad smolweb loading. Never infer a different reader after routing.
    pub fn held(engine_id: impl Into<String>, fetcher: Fetch, theme: SmolwebTheme) -> Self {
        Self {
            held_only: true,
            ..Self::new(engine_id, fetcher, theme)
        }
    }

    pub fn with_inline_media(mut self, policy: SmolwebInlineMediaPolicy) -> Self {
        self.inline_media = policy;
        self
    }
}

#[cfg(any(feature = "gemtext", feature = "markdown"))]
impl<Fetch: ResourceFetcher + Send + Sync> SessionEngine<Scene> for SmolwebSessionEngine<Fetch> {
    fn engine_id(&self) -> &str {
        &self.engine_id
    }

    fn spawn(
        &self,
        request: &SessionSpawnRequest,
    ) -> Result<Box<dyn DocumentSession<Scene>>, SessionError> {
        let source = (!self.held_only).then_some(&self.fetcher);
        let doc = match (&request.body, source) {
            (Some(body), _) => {
                let mut input = inker::EngineInput::new(&request.address, body);
                input.content_type = request.content_type.clone();
                #[cfg(feature = "smolweb")]
                if source.is_some() {
                    let doc = SmolwebDocument::parse_input_with_inline_media(
                        &input, self.theme.clone(), self.inline_media,
                    );
                    return Ok(Box::new(SmolwebDocumentSession::new(doc, request.viewport)));
                }
                SmolwebDocument::parse_selected(
                    &self.engine_id,
                    &input,
                    self.theme.clone(),
                    self.inline_media,
                )?
            },
            #[cfg(feature = "smolweb")]
            (None, Some(fetcher)) => SmolwebDocument::load_input_with_inline_media(
                fetcher,
                &request.address,
                request.content_type.as_deref(),
                self.theme.clone(),
                self.inline_media,
            )
            .map_err(SessionError::SpawnFailed)?,
            (None, _) => return Err(SessionError::Unsupported(format!(
                "{} requires a held response body", self.engine_id
            ))),
        };
        Ok(Box::new(SmolwebDocumentSession::new(doc, request.viewport)))
    }
}

pub struct SmolwebDocumentSession {
    doc: SmolwebDocument,
    viewport: (u32, u32),
    accessibility: std::cell::RefCell<crate::smolweb::AccessibilityNodeIds>,
}

fn headings(document: &EngineDocument) -> Vec<Heading> {
    use inker::Block;
    let mut headings = Vec::new();
    let mut pending: Vec<_> = document.blocks.iter().rev().collect();
    while let Some(block) = pending.pop() {
        match block {
            Block::Heading { level, spans } => headings.push(Heading {
                level: *level,
                text: inker::inline_text(spans),
            }),
            Block::Presented { block, .. } => pending.push(block),
            Block::Quote { blocks } => pending.extend(blocks.iter().rev()),
            Block::List { items, .. } => pending.extend(items.iter().flatten().rev()),
            _ => {}
        }
    }
    headings
}

impl SmolwebDocumentSession {
    pub fn new_appearance(&self, viewport: (u32, u32)) -> Self {
        Self::new(self.doc.new_appearance(), viewport)
    }
    pub fn new(doc: SmolwebDocument, viewport: (u32, u32)) -> Self {
        Self {
            doc,
            viewport,
            accessibility: Default::default(),
        }
    }

    pub fn document(&self) -> &SmolwebDocument { &self.doc }

    pub fn document_mut(&mut self) -> &mut SmolwebDocument {
        &mut self.doc
    }

    pub fn last_render_error(&self) -> Option<&str> {
        self.doc.last_render_error()
    }

    pub fn set_source_presentation(&mut self, presentation: document_canvas::SourcePresentation) {
        self.doc.set_source_presentation(presentation);
    }

    #[cfg(feature = "smolweb")]
    pub fn replace_body(&mut self, url: &str, body: &str) {
        self.doc.replace_body(url, body);
    }

    #[cfg(feature = "smolweb")]
    pub fn replace_input(&mut self, input: &inker::EngineInput) {
        self.doc.replace_input(input);
    }

    pub fn replace_document(&mut self, document: EngineDocument) {
        self.doc.replace_document(document);
    }

    pub fn take_in_page_navigations(&mut self) -> Vec<InPageNavigation> {
        self.doc.take_in_page_navigations()
    }
}

impl DocumentSession<Scene> for SmolwebDocumentSession {
    fn document_find(&mut self, query: &inker::DocumentFindQuery) -> Result<inker::DocumentFindState, inker::SessionError> {
        Ok(self.doc.document_find(query))
    }
    fn document_find_step(&mut self, direction: inker::DocumentFindDirection) -> Result<inker::DocumentFindState, inker::SessionError> {
        Ok(self.doc.document_find_step(direction))
    }
    fn clear_document_find(&mut self) -> Result<(), inker::SessionError> {
        self.doc.clear_document_find(); Ok(())
    }

    fn document_capabilities(&self) -> DocumentCapabilities {
        retained_document_capabilities("Smolweb sessions do not expose document find")
    }

    fn frame(&mut self, width: u32, height: u32) -> Scene {
        self.viewport = (width, height);
        self.doc.frame(width, height)
    }

    fn try_frame(&mut self, width: u32, height: u32) -> Result<Scene, String> {
        self.viewport = (width, height);
        self.doc.try_frame(width, height)
    }
    fn scroll_by(&mut self, dx: f32, dy: f32) -> bool {
        self.doc.scroll_by(dx, dy)
    }
    fn scroll_at(&mut self, x: f32, y: f32, dx: f32, dy: f32) -> bool {
        self.doc.scroll_at(x, y, dx, dy)
    }
    fn scroll_for_key(&mut self, key: SessionScrollKey) -> bool {
        self.doc.scroll_for_key(key)
    }
    fn scroll_to(&mut self, y: f32) {
        self.doc.scroll_to(y);
    }
    fn click_at(&mut self, x: f32, y: f32) -> SessionClick {
        let (w, h) = self.viewport;
        self.doc.activate_at(x, y, w, h)
    }
    fn key_input(
        &mut self,
        key: SessionKey,
        state: SessionButtonState,
        _modifiers: SessionModifiers,
        _repeat: bool,
    ) -> SessionEffect {
        if state != SessionButtonState::Pressed
            || !matches!(key, SessionKey::Enter | SessionKey::Space)
        {
            return SessionEffect::Ignored;
        }
        let (w, h) = self.viewport;
        match self.doc.focused_interaction(w, h) {
            Some(kind)
                if key == SessionKey::Enter || matches!(kind, InteractionKind::Fold { .. }) =>
            {
                let click = self.doc.activate(kind);
                self.effect_for_click(click)
            },
            _ => SessionEffect::Ignored,
        }
    }
    fn focus_move(&mut self, direction: SessionFocusDirection) -> bool {
        let (w, h) = self.viewport;
        self.doc.focus_move(direction, w, h)
    }
    fn form_submission(&mut self, action: &str) -> SessionFormSubmission {
        SessionFormSubmission {
            action: action.to_owned(),
            method: SessionFormMethod::Post,
            fields: Vec::new(),
        }
    }
    fn focus_input(&mut self, focused: bool) {
        if !focused {
            self.doc.clear_focus();
        }
    }
    fn cursor_at(&self, x: f32, y: f32) -> SessionCursor {
        match self.doc.interaction_at(x, y) {
            Some(_) => SessionCursor::Pointer,
            None => SessionCursor::Default,
        }
    }
    fn links(&self) -> Vec<SessionLink> {
        self.doc
            .links()
            .into_iter()
            .map(|(url, rect)| SessionLink { url, rect })
            .collect()
    }
    fn content_height(&mut self, width: u32, height: u32) -> u32 {
        self.doc.content_height(width, height)
    }
    fn subresources(&self) -> Vec<String> {
        self.doc.subresources()
    }
    fn provide_subresource(&mut self, url: &str, bytes: &[u8]) -> bool {
        self.doc.provide_subresource(url, bytes)
    }
    fn accessibility_projection(&self) -> Option<inker::DocumentA11yProjection> {
        self.doc
            .accessibility_projection(&mut self.accessibility.borrow_mut())
    }
    fn accessibility_click_target(
        &self,
        target: inker::DocumentA11yNodeId,
    ) -> Option<inker::DocumentA11yClickTarget> {
        self.doc
            .accessibility_click_target(&self.accessibility.borrow(), target)
    }
    fn dispatch_accessibility_action(
        &mut self,
        request: &inker::DocumentA11yActionRequest,
    ) -> bool {
        self.doc
            .dispatch_accessibility_action(&self.accessibility.borrow(), request)
    }
    fn content_revision(&self) -> Option<u64> {
        Some(self.doc.content_revision())
    }

    fn inspect_field(
        &self,
        field: InspectionField,
        expected_revision: u64,
    ) -> Result<Inspection, DocumentIssue> {
        let revision = self.doc.content_revision();
        if revision != expected_revision {
            return Err(DocumentIssue::ContentChanged);
        }
        match field {
            InspectionField::Headings => {
                let values = headings(self.doc.document());
                let coverage = if self.doc.source_complete() {
                    Coverage::Complete(values)
                } else {
                    Coverage::Partial(values, InspectionLimit::IncompleteSource)
                };
                Ok(Inspection::Headings { revision, coverage })
            }
        }
    }

    fn inspect(&self) -> Option<inker::ContentReport> {
        Some(inker::ContentReport {
            title: self.doc.document().title.clone(),
            headings: headings(self.doc.document()).into_iter().map(|h| h.text).collect(),
            links: self
                .doc
                .document()
                .outgoing_links()
                .into_iter()
                .map(str::to_string)
                .collect(),
            ..Default::default()
        })
    }
    fn as_any_ref(&self) -> &dyn Any {
        self
    }
    fn as_any(&mut self) -> &mut dyn Any {
        self
    }
}

#[cfg(all(test, feature = "smolweb"))]
mod navigation_tests;

#[cfg(all(test, feature = "smolweb"))]
mod tests {
    use genet_host_api::ResourceFetcher;
    use inker::session_engine::{DocumentSession, SessionEngine, SessionSpawnRequest};
    use netrender::Scene;

    use super::{SmolwebDocumentSession, SmolwebSessionEngine};

    #[derive(Clone)]
    struct NoFetch;
    impl ResourceFetcher for NoFetch {
        fn fetch_request(
            &self,
            _request: &genet_host_api::ResourceRequest,
        ) -> Option<genet_host_api::ResourceFetchResponse> {
            None
        }
        fn fetch(&self, _url: &str) -> Option<Vec<u8>> {
            None
        }
    }

    fn assert_native_scroll(session: &dyn DocumentSession<Scene>) {
        let session = session
            .as_any_ref()
            .downcast_ref::<SmolwebDocumentSession>()
            .unwrap();
        let document = session.document().document();
        assert_eq!(
            document.provenance.source_label.as_deref(),
            Some("scrolltext")
        );
        assert!(
            document
                .blocks
                .iter()
                .any(|block| matches!(block, inker::Block::Heading { level: 5, .. }))
        );
        assert!(document.blocks.iter().any(|block| matches!(block,
            inker::Block::Paragraph { spans } if spans.iter().any(|span| matches!(span,
                inker::InlineSpan::Link { predicate: Some(predicate), .. } if predicate == "Citation"
            ))
        )));
    }

    #[test]
    fn supplied_scroll_body_and_mime_win_without_fetching() {
        struct PanicFetch;
        impl ResourceFetcher for PanicFetch {
            fn fetch(&self, _: &str) -> Option<Vec<u8>> {
                panic!("supplied bodies must never fetch")
            }
            fn fetch_request(
                &self,
                _: &genet_host_api::ResourceRequest,
            ) -> Option<genet_host_api::ResourceFetchResponse> {
                panic!("supplied bodies must never fetch")
            }
        }
        let engine =
            SmolwebSessionEngine::new("nematic.scroll", PanicFetch, crate::SmolwebTheme::Plain);
        let request = SessionSpawnRequest::new("scroll://source.test/page")
            .with_body("##### Native fifth level\n=> /record Cited [Citation]\n")
            .with_content_type("Text/Scroll; charset=utf-8;lang=fr");
        let session = engine.spawn(&request).unwrap();
        assert_native_scroll(session.as_ref());
        let empty = engine
            .spawn(
                &SessionSpawnRequest::new("scroll://source.test/page")
                    .with_body("")
                    .with_content_type("text/plain"),
            )
            .unwrap();
        assert!(empty.inspect().unwrap().title.is_none());
    }

    #[test]
    fn bodyless_spawn_uses_response_mime_before_a_request_hint() {
        struct ResponseFetch(Option<&'static str>);
        impl ResourceFetcher for ResponseFetch {
            fn fetch(&self, _: &str) -> Option<Vec<u8>> {
                panic!("use the response seam")
            }
            fn fetch_request(
                &self,
                _: &genet_host_api::ResourceRequest,
            ) -> Option<genet_host_api::ResourceFetchResponse> {
                None
            }
            fn fetch_response(&self, url: &str) -> Option<genet_host_api::ResourceResponse> {
                assert_eq!(url, "scroll://source.test/page");
                Some(genet_host_api::ResourceResponse {
                    final_url: url.to_owned(),
                    content_type: self.0.map(str::to_owned),
                    bytes: b"##### Loaded fifth level\n=> /record Cited [Citation]\n".to_vec(),
                })
            }
        }
        let engine = SmolwebSessionEngine::new(
            "nematic.scroll",
            ResponseFetch(Some("text/scroll;lang=fr")),
            crate::SmolwebTheme::Plain,
        );
        let session = engine
            .spawn(
                &SessionSpawnRequest::new("scroll://source.test/page#anchor")
                    .with_content_type("text/plain"),
            )
            .unwrap();
        assert_native_scroll(session.as_ref());
        let held = session
            .as_any_ref()
            .downcast_ref::<SmolwebDocumentSession>()
            .unwrap();
        assert_eq!(
            held.document().document().address,
            "scroll://source.test/page#anchor"
        );
        let engine = SmolwebSessionEngine::new(
            "nematic.scroll",
            ResponseFetch(None),
            crate::SmolwebTheme::Plain,
        );
        let session = engine
            .spawn(
                &SessionSpawnRequest::new("scroll://source.test/page")
                    .with_content_type("text/scroll"),
            )
            .unwrap();
        assert_native_scroll(session.as_ref());
    }

    #[test]
    fn smolweb_session_body_route_requests_and_accepts_inline_images() {
        let image = image::RgbaImage::from_pixel(2, 1, image::Rgba([0, 128, 255, 255]));
        let mut image_bytes = Vec::new();
        image
            .write_to(
                &mut std::io::Cursor::new(&mut image_bytes),
                image::ImageFormat::Png,
            )
            .expect("encode PNG fixture");
        let engine = SmolwebSessionEngine::new(
            inker::routing::ENGINE_NEMATIC_GEMTEXT,
            NoFetch,
            crate::SmolwebTheme::Plain,
        )
        .with_inline_media(crate::SmolwebInlineMediaPolicy::images());
        let request = SessionSpawnRequest::new("gemini://x.test/docs/index.gmi")
            .with_body("=> picture.png Picture\n")
            .with_viewport(320, 240);
        let mut session = engine.spawn(&request).expect("smolweb session spawns");

        assert_eq!(session.subresources(), ["gemini://x.test/docs/picture.png"]);
        assert!(session.provide_subresource("gemini://x.test/docs/picture.png", &image_bytes));
        let scene = session.frame(320, 240);
        assert!(
            scene
                .ops
                .iter()
                .any(|operation| matches!(operation, netrender::SceneOp::Image(_)))
        );
        assert!(session.subresources().is_empty());
        assert_eq!(session.links()[0].url, "gemini://x.test/docs/picture.png");
    }

    #[test]
    fn session_exposes_the_reader_source_presentation_override() {
        let document = crate::SmolwebDocument::parse(
            "file:///guide.mu",
            "`F123source color",
            crate::SmolwebTheme::Plain,
        );
        let mut session = SmolwebDocumentSession::new(document, (320, 240));
        session.set_source_presentation(document_canvas::SourcePresentation::Reader);
        assert_eq!(
            session.document_mut().source_presentation(),
            document_canvas::SourcePresentation::Reader
        );
    }
}
