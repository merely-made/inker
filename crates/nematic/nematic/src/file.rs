use inker::{DocumentProvenance, Engine, EngineDocument, EngineError, EngineInput};

use crate::{
    DjotEngine, FeedEngine, GemtextEngine, GopherEngine, MarkdownEngine, MicronEngine, TextEngine,
};

pub const ENGINE_ID: &str = "nematic.file";

pub struct FileEngine {
    markdown: MarkdownEngine,
    gemtext: GemtextEngine,
    micron: MicronEngine,
    gopher: GopherEngine,
    feed: FeedEngine,
    djot: DjotEngine,
    text: TextEngine,
}

impl FileEngine {
    pub fn new() -> Self {
        Self {
            markdown: MarkdownEngine::new(),
            gemtext: GemtextEngine::new(),
            micron: MicronEngine::new(),
            gopher: GopherEngine::new(),
            feed: FeedEngine::new(),
            djot: DjotEngine::new(),
            text: TextEngine::new(),
        }
    }

    fn pick(&self, address: &str) -> &dyn Engine {
        match extension(address).as_deref() {
            Some("md") | Some("markdown") | Some("mkd") | Some("mdown") => &self.markdown,
            Some("gmi") | Some("gemini") => &self.gemtext,
            Some("mu") | Some("micron") => &self.micron,
            Some("gophermap") | Some("goph") => &self.gopher,
            Some("xml") | Some("rss") | Some("atom") => &self.feed,
            Some("djot") => &self.djot,
            _ => &self.text,
        }
    }
}

impl Default for FileEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl Engine for FileEngine {
    fn engine_id(&self) -> &str {
        ENGINE_ID
    }

    fn render(&self, input: &EngineInput) -> Result<EngineDocument, EngineError> {
        if inker::engine::is_retired_knot_format(&input.address, input.content_type.as_deref()) {
            return Err(EngineError::Unsupported(
                inker::engine::RETIRED_KNOT_FORMAT.into(),
            ));
        }
        let mut doc = self.pick(&input.address).render(input)?;
        let inner_kind = doc.provenance.source_kind.clone();
        doc.provenance = DocumentProvenance {
            source_kind: Some(self.engine_id().to_string()),
            canonical_uri: Some(input.address.clone()),
            fetched_at: None,
            source_label: inner_kind,
        };
        Ok(doc)
    }
}

fn extension(address: &str) -> Option<String> {
    let without_scheme = address.split_once("://").map(|(_, p)| p).unwrap_or(address);
    let path = without_scheme
        .split(['?', '#'])
        .next()
        .unwrap_or(without_scheme)
        .trim_end_matches('/');

    let last_segment = path.rsplit('/').next()?;
    let dot_idx = last_segment.rfind('.')?;
    if dot_idx == 0 {
        return None;
    }
    let ext = &last_segment[dot_idx + 1..];
    if ext.is_empty() {
        None
    } else {
        Some(ext.to_ascii_lowercase())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use inker::Block;

    fn render(address: &str, body: &str) -> EngineDocument {
        FileEngine::new()
            .render(&EngineInput::new(address, body))
            .expect("render")
    }

    #[test]
    fn engine_id_is_stable() {
        assert_eq!(FileEngine::new().engine_id(), "nematic.file");
    }

    #[test]
    fn md_extension_dispatches_to_markdown() {
        let doc = render("file:///home/user/notes.md", "# Hello\n\ntext");
        assert_eq!(doc.title.as_deref(), Some("Hello"));
        assert_eq!(doc.content_type, "text/markdown");
    }

    #[test]
    fn native_file_routes_and_retired_names_are_distinct() {
        let frontmatter = "---\ntitle: Author metadata\n---\n\n# Heading\n";
        assert_eq!(
            render("file:///notes.md", frontmatter).content_type,
            "text/markdown"
        );
        assert_eq!(
            render("file:///notes.djot", "# Heading\n").content_type,
            "text/djot"
        );
        let file = FileEngine::new();
        let old_name = EngineInput::new("file:///notes.KNOT?open#here", frontmatter);
        let mut old_media = EngineInput::new("file:///notes.md", frontmatter);
        old_media.content_type = Some("Text/Vnd.Knot; charset=UTF-8".into());
        for input in [old_name, old_media] {
            assert_eq!(
                file.render(&input).unwrap_err(),
                EngineError::Unsupported(inker::engine::RETIRED_KNOT_FORMAT.into())
            );
        }
    }

    #[test]
    fn micron_extension_keeps_foreign_source_engine_provenance() {
        let doc = render("file:///site/page.mu", ">Hello\nA \u{60}!bold\u{60}! word");
        assert_eq!(doc.title.as_deref(), Some("Hello"));
        assert_eq!(
            doc.provenance.source_label.as_deref(),
            Some(crate::ENGINE_MICRON)
        );
        assert_eq!(doc.provenance.source_kind.as_deref(), Some(ENGINE_ID));
    }

    #[test]
    fn gmi_extension_dispatches_to_gemtext() {
        let doc = render(
            "file:///home/user/page.gmi",
            "# Hi\n\n=> https://t.test/ here",
        );
        assert_eq!(doc.title.as_deref(), Some("Hi"));
        assert_eq!(doc.content_type, "text/gemini");
        assert_eq!(doc.outgoing_links(), vec!["https://t.test/"]);
    }

    #[test]
    fn xml_extension_dispatches_to_feed() {
        let body =
            r#"<?xml version="1.0"?><rss version="2.0"><channel><title>X</title></channel></rss>"#;
        let doc = render("file:///feeds/weekly.xml", body);
        assert_eq!(doc.title.as_deref(), Some("X"));
    }

    #[test]
    fn unknown_extension_falls_back_to_text() {
        let doc = render(
            "file:///home/user/notes.unknown",
            "first line\n\nsecond paragraph",
        );
        assert_eq!(doc.content_type, "text/plain");
        assert_eq!(doc.blocks.len(), 2);
    }

    #[test]
    fn no_extension_falls_back_to_text() {
        let doc = render("file:///home/user/Makefile", "all:\n\techo hi\n");
        assert_eq!(doc.content_type, "text/plain");
    }

    #[test]
    fn extension_extraction_handles_query_strings() {
        let doc = render("file:///foo/page.md?a=1&b=2", "# Title\n");
        assert_eq!(doc.title.as_deref(), Some("Title"));
    }

    #[test]
    fn extension_match_is_case_insensitive() {
        let doc = render("file:///Notes.MD", "# Hello\n");
        assert_eq!(doc.title.as_deref(), Some("Hello"));
    }

    #[test]
    fn hidden_files_have_no_extension() {
        assert_eq!(extension("file:///proj/.gitignore"), None);
    }

    #[test]
    fn dispatches_through_inker_registry() {
        use inker::EngineRegistry;
        use inker::routing::{
            EngineRouteDecision, SurfaceContract, SurfaceContractMode, SurfaceTargetId,
        };

        let mut registry = EngineRegistry::new();
        registry.register(Box::new(FileEngine::new()));
        let decision = EngineRouteDecision {
            engine_id: ENGINE_ID.to_string(),
            surface_contract: SurfaceContract {
                target: SurfaceTargetId::new("file:1"),
                mode: SurfaceContractMode::CompositedTexture,
            },
        };
        let doc = registry
            .dispatch(
                &decision,
                &EngineInput::new("file:///docs/readme.md", "# Readme\n\nbody"),
            )
            .expect("dispatch");
        assert_eq!(doc.title.as_deref(), Some("Readme"));
        assert!(matches!(
            doc.blocks.first(),
            Some(Block::Heading { level: 1, .. })
        ));
    }

    #[test]
    fn end_to_end_via_default_policy_routes_file_scheme() {
        use crate::engines;
        use inker::EngineRegistry;
        use inker::routing::{EngineRoutePolicy, EngineRouteRequest, WorkspaceRouteId};

        let policy = EngineRoutePolicy::default();
        let request = EngineRouteRequest {
            workspace_id: WorkspaceRouteId::new("main"),
            view: None,
            node: None,
            address: "file:///home/user/notes.md".to_string(),
            content_type: None,
            pinned_engine: None,
        };
        let decision = policy.route(&request);
        assert_eq!(decision.engine_id, ENGINE_ID);

        let mut registry = EngineRegistry::new();
        for engine in engines() {
            registry.register(engine);
        }
        let doc = registry
            .dispatch(
                &decision,
                &EngineInput::new("file:///home/user/notes.md", "# Title\n\ntext"),
            )
            .expect("dispatch");
        assert_eq!(doc.title.as_deref(), Some("Title"));
    }
}
