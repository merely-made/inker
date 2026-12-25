use std::sync::Arc;

use inker::{
    A11yCapability, PresentationDeclaration, SurfaceEngine, SurfaceError, SurfaceProducer,
    SurfaceSpawnRequest,
};

use crate::producer::{WeldProducer, WeldSurface};

pub const WELD_CHROMIUM_ENGINE_ID: &str = "weld.chromium";

pub trait WeldProducerFactory: Send + Sync {
    fn build(&self, request: &SurfaceSpawnRequest) -> Result<Box<dyn WeldSurface>, SurfaceError>;
}

pub struct WeldEngine {
    declaration: PresentationDeclaration,
    factory: Arc<dyn WeldProducerFactory>,
}

impl WeldEngine {
    pub fn new(factory: Arc<dyn WeldProducerFactory>) -> Self {
        Self {
            declaration: PresentationDeclaration::surface(WELD_CHROMIUM_ENGINE_ID),
            factory,
        }
    }
}

impl SurfaceEngine for WeldEngine {
    fn engine_id(&self) -> &str {
        &self.declaration.id
    }

    fn a11y_capability(&self) -> A11yCapability {
        self.declaration.reaches.a11y
    }

    fn declaration(&self) -> PresentationDeclaration {
        self.declaration.clone()
    }

    #[tracing::instrument(level = "debug", skip(self, request), fields(url = %request.url))]
    fn spawn(
        &self,
        request: &SurfaceSpawnRequest,
    ) -> Result<Box<dyn SurfaceProducer>, SurfaceError> {
        let surface = self.factory.build(request).map_err(|err| {
            tracing::warn!(?err, "weld producer factory failed");
            err
        })?;
        Ok(Box::new(WeldProducer::new(surface)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use inker::{
        CapabilityStatus, CursorShape, DocumentCapabilities, DragEvent, DragOperationSet,
        EngineProfileBinding, FocusReason, KeyboardEvent, MouseEvent, PhysicalPosition,
        PointerEvent, SurfaceEngineRegistry, SurfaceSettings, WebSurfaceEvent,
        routing::{EngineRouteDecision, SurfaceContract, SurfaceContractMode, SurfaceTargetId},
    };

    use crate::producer::WeldFrame;

    struct StubSurface;

    impl WeldSurface for StubSurface {
        fn resize(&mut self, _: u32, _: u32) -> Result<(), SurfaceError> {
            Ok(())
        }
        fn acquire_frame(&mut self) -> Result<Option<WeldFrame>, SurfaceError> {
            Ok(None)
        }
        fn load_url(&mut self, _: &str) -> Result<(), SurfaceError> {
            Ok(())
        }
        fn load_html(&mut self, _: &str) -> Result<(), SurfaceError> {
            Ok(())
        }
        fn reload(&mut self) -> Result<(), SurfaceError> {
            Ok(())
        }
        fn stop(&mut self) -> Result<(), SurfaceError> {
            Ok(())
        }
        fn go_back(&mut self) -> Result<(), SurfaceError> {
            Ok(())
        }
        fn go_forward(&mut self) -> Result<(), SurfaceError> {
            Ok(())
        }
        fn can_go_back(&self) -> bool {
            false
        }
        fn can_go_forward(&self) -> bool {
            false
        }
        fn notify_mouse(&mut self, _: MouseEvent) -> Result<(), SurfaceError> {
            Ok(())
        }
        fn notify_pointer(&mut self, _: PointerEvent) -> Result<(), SurfaceError> {
            Ok(())
        }
        fn notify_drag(&mut self, _: DragEvent) -> Result<(), SurfaceError> {
            Ok(())
        }
        fn finish_drag_source(
            &mut self,
            _: PhysicalPosition,
            _: DragOperationSet,
        ) -> Result<(), SurfaceError> {
            Ok(())
        }
        fn notify_keyboard(&mut self, _: KeyboardEvent) -> Result<(), SurfaceError> {
            Ok(())
        }
        fn focus(&mut self, _: FocusReason) -> Result<(), SurfaceError> {
            Ok(())
        }
        fn poll_cursor_shape(&mut self) -> Option<CursorShape> {
            None
        }
        fn poll_web_event(&mut self) -> Option<WebSurfaceEvent> {
            None
        }
        fn web_capabilities(&self) -> inker::WebSurfaceCapabilities {
            inker::WebSurfaceCapabilities {
                backend_name: "stub.weld".into(),
                frame_transport: inker::WebFrameTransportMode::Unsupported,
                document: DocumentCapabilities::default(),
                ..Default::default()
            }
        }
        fn apply_settings(&mut self, _: &SurfaceSettings) -> Result<(), SurfaceError> {
            Ok(())
        }
    }

    struct StubFactory;
    impl WeldProducerFactory for StubFactory {
        fn build(&self, _: &SurfaceSpawnRequest) -> Result<Box<dyn WeldSurface>, SurfaceError> {
            Ok(Box::new(StubSurface))
        }
    }

    struct FailFactory;
    impl WeldProducerFactory for FailFactory {
        fn build(&self, _: &SurfaceSpawnRequest) -> Result<Box<dyn WeldSurface>, SurfaceError> {
            Err(SurfaceError::SpawnFailed("no host context".into()))
        }
    }

    fn stub_request() -> SurfaceSpawnRequest {
        SurfaceSpawnRequest {
            url: "https://example.com".into(),
            width: 800,
            height: 600,
            profile: EngineProfileBinding {
                user_data_dir: "/tmp/test-profile".into(),
            },
            fence_handle: None,
            request_filter: None,
        }
    }

    fn decision() -> EngineRouteDecision {
        EngineRouteDecision {
            engine_id: WELD_CHROMIUM_ENGINE_ID.to_string(),
            surface_contract: SurfaceContract {
                target: SurfaceTargetId::new("tile:1"),
                mode: SurfaceContractMode::CompositedTexture,
            },
        }
    }

    #[test]
    fn registers_and_spawns_through_registry() {
        let mut reg = SurfaceEngineRegistry::new();
        reg.register(Box::new(WeldEngine::new(Arc::new(StubFactory))));
        assert!(reg.contains(WELD_CHROMIUM_ENGINE_ID));

        let mut producer = reg
            .spawn(&decision(), &stub_request())
            .ok()
            .expect("spawn ok");
        match producer.acquire_frame() {
            Ok(opt) => assert!(opt.is_none()),
            Err(err) => panic!("unexpected acquire_frame err: {err:?}"),
        }
    }

    #[test]
    fn weld_stub_does_not_claim_document_controls() {
        let caps = StubSurface.web_capabilities().document;
        assert!(matches!(
            caps.find_in_page,
            CapabilityStatus::Unsupported { .. }
        ));
        assert!(matches!(
            caps.page_zoom,
            CapabilityStatus::Unsupported { .. }
        ));
        assert!(matches!(
            caps.page_capture,
            CapabilityStatus::Unsupported { .. }
        ));
        assert!(matches!(
            caps.navigation,
            CapabilityStatus::Unsupported { .. }
        ));
    }

    #[test]
    fn declaration_names_the_engine_and_presents_nothing_by_default() {
        let engine = WeldEngine::new(Arc::new(StubFactory));
        let declaration = engine.declaration();
        assert_eq!(declaration.id, WELD_CHROMIUM_ENGINE_ID);
        assert_eq!(engine.engine_id(), declaration.id);
        assert_eq!(declaration.reaches.a11y, engine.a11y_capability());
        assert!(declaration.presents_nothing());
    }

    #[test]
    fn factory_failure_surfaces_as_spawn_failed() {
        let engine = WeldEngine::new(Arc::new(FailFactory));
        let result = engine.spawn(&stub_request());
        assert!(matches!(result, Err(SurfaceError::SpawnFailed(_))));
    }
}
