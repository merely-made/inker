//! Held responses are parsed by exactly the selected reader. The broad
//! loader has separate type inference and fallback rules.
use super::*;
use inker::{EngineRoutePolicy, SessionError};

fn render(reader: &dyn Engine, input: &EngineInput) -> Result<EngineDocument, SessionError> {
    let id = reader.engine_id();
    if let Some(media) = input
        .content_type
        .as_deref()
        .filter(|t| !t.trim().is_empty())
        && !EngineRoutePolicy::default()
            .rules
            .iter()
            .any(|rule| rule.engine_id == id && rule.matches_content_type(media))
    {
        return Err(SessionError::Unsupported(format!(
            "{id} cannot read {media}"
        )));
    }
    reader
        .render(input)
        .map_err(|cause| SessionError::SpawnFailed(format!("{id}: {cause}")))
}

fn lower_selected(id: &str, input: &EngineInput) -> Result<EngineDocument, SessionError> {
    match id {
        #[cfg(feature = "gemtext")]
        nematic::ENGINE_GEMTEXT => render(&nematic::GemtextEngine::new(), input),
        #[cfg(feature = "markdown")]
        nematic::ENGINE_MARKDOWN => render(&nematic::MarkdownEngine::new(), input),
        _ => Err(SessionError::EngineNotFound(id.into())),
    }
}

impl SmolwebDocument {
    /// Parse a held response without consulting the transport or changing readers.
    ///
    /// # Errors
    /// Reports a missing reader, incompatible media type or reader failure.
    pub fn parse_selected(
        id: &str,
        input: &EngineInput,
        theme: SmolwebTheme,
        policy: SmolwebInlineMediaPolicy,
    ) -> Result<Self, SessionError> {
        let document = lower_selected(id, input)?;
        Ok(Self::from_lowered(document, input, theme, policy))
    }

    /// # Errors
    /// Leaves the current revision intact if the selected reader fails.
    pub fn replace_selected(&mut self, id: &str, input: &EngineInput) -> Result<(), SessionError> {
        let mut document = lower_selected(id, input)?;
        promote_inline_image_links(&mut document, self.inline_media);
        self.replace_document(document);
        self.source_content_type = input.content_type.clone();
        Ok(())
    }
}

#[cfg(all(test, feature = "gemtext"))]
mod tests {
    use super::*;
    use inker::{DocumentDiagnostic, EngineError};

    struct Injected(Result<(), EngineError>);

    impl Engine for Injected {
        fn engine_id(&self) -> &str {
            nematic::ENGINE_GEMTEXT
        }

        fn render(&self, input: &EngineInput) -> Result<EngineDocument, EngineError> {
            self.0.clone()?;
            let mut doc = nematic::GemtextEngine::new().render(input)?;
            doc.diagnostics
                .push(DocumentDiagnostic::ParseWarning("source warning".into()));
            Ok(doc)
        }
    }

    #[test]
    fn failure_preserves_attempt_and_cause_and_warnings_remain_in_the_document() {
        let input = EngineInput::new("gemini://held.test/", "# Heading");
        let cause = EngineError::InvalidContent("injected failure".into());
        let failure = render(&Injected(Err(cause.clone())), &input).unwrap_err();
        assert!(matches!(failure, SessionError::SpawnFailed(detail)
            if detail == format!("{}: {cause}", nematic::ENGINE_GEMTEXT)));
        assert_eq!(
            render(&Injected(Ok(())), &input).unwrap().diagnostics,
            [DocumentDiagnostic::ParseWarning("source warning".into())]
        );
    }
}
