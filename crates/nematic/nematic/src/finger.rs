use inker::{DocumentProvenance, Engine, EngineDocument, EngineError, EngineInput};

use crate::TextEngine;

pub const ENGINE_ID: &str = "nematic.finger";

pub struct FingerEngine {
    text: TextEngine,
}

impl FingerEngine {
    pub fn new() -> Self {
        Self {
            text: TextEngine::new(),
        }
    }
}

impl Default for FingerEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl Engine for FingerEngine {
    fn engine_id(&self) -> &str {
        ENGINE_ID
    }

    fn render(&self, input: &EngineInput) -> Result<EngineDocument, EngineError> {
        let mut doc = self.text.render_verbatim(input);
        if input.content_type.is_none() {
            doc.content_type = "text/x-finger".to_string();
        }
        doc.provenance = DocumentProvenance::for_engine(self.engine_id(), &input.address);
        Ok(doc)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render(body: &str) -> EngineDocument {
        FingerEngine::new()
            .render(&EngineInput::new("finger://user@host", body))
            .expect("render")
    }

    #[test]
    fn engine_id_is_stable() {
        assert_eq!(FingerEngine::new().engine_id(), "nematic.finger");
    }

    #[test]
    fn default_content_type_is_finger_specific() {
        let doc = render(
            "Login: alice              Name: Alice Example\nDirectory: /home/alice    Shell: /bin/zsh\n",
        );
        assert_eq!(doc.content_type, "text/x-finger");
        assert_eq!(doc.blocks.len(), 1);
        assert!(matches!(doc.blocks[0], inker::Block::Preformatted { .. }));
    }

    #[test]
    fn host_supplied_content_type_wins() {
        let doc = FingerEngine::new()
            .render(&EngineInput::new("finger://user@host", "x").with_content_type("text/plain"))
            .expect("render");
        assert_eq!(doc.content_type, "text/plain");
    }

    #[test]
    fn dispatches_through_inker_registry() {
        use inker::EngineRegistry;
        use inker::routing::{
            EngineRouteDecision, SurfaceContract, SurfaceContractMode, SurfaceTargetId,
        };

        let mut registry = EngineRegistry::new();
        registry.register(Box::new(FingerEngine::new()));
        let decision = EngineRouteDecision {
            engine_id: ENGINE_ID.to_string(),
            surface_contract: SurfaceContract {
                target: SurfaceTargetId::new("finger:1"),
                mode: SurfaceContractMode::CompositedTexture,
            },
        };
        let doc = registry
            .dispatch(
                &decision,
                &EngineInput::new("finger://alice@host", "Alice info"),
            )
            .expect("dispatch");
        assert_eq!(doc.content_type, "text/x-finger");
    }
}
