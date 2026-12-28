use super::*;

impl SmolwebDocument {
    #[cfg(feature = "smolweb")]
    pub fn load(
        fetcher: &impl ResourceFetcher,
        url: &str,
        theme: SmolwebTheme,
    ) -> Result<Self, String> {
        Self::load_input_with_inline_media(
            fetcher,
            url,
            None,
            theme,
            SmolwebInlineMediaPolicy::default(),
        )
    }

    #[cfg(feature = "smolweb")]
    pub fn load_with_inline_media(
        fetcher: &impl ResourceFetcher,
        url: &str,
        theme: SmolwebTheme,
        policy: SmolwebInlineMediaPolicy,
    ) -> Result<Self, String> {
        Self::load_input_with_inline_media(fetcher, url, None, theme, policy)
    }

    #[cfg(feature = "smolweb")]
    pub(crate) fn load_input_with_inline_media(
        fetcher: &impl ResourceFetcher,
        url: &str,
        fallback_content_type: Option<&str>,
        theme: SmolwebTheme,
        policy: SmolwebInlineMediaPolicy,
    ) -> Result<Self, String> {
        let response = fetcher
            .fetch_response(without_fragment(url))
            .ok_or_else(|| format!("could not load {url}"))?;
        let mut input = EngineInput::new(url, String::from_utf8_lossy(&response.bytes));
        input.content_type = response
            .content_type
            .or_else(|| fallback_content_type.map(str::to_owned));
        Ok(Self::parse_input_with_inline_media(&input, theme, policy))
    }

    #[cfg(feature = "smolweb")]
    pub fn parse(url: &str, body: &str, theme: SmolwebTheme) -> Self {
        Self::parse_input(&EngineInput::new(url, body), theme)
    }

    #[cfg(feature = "smolweb")]
    pub fn parse_input(input: &EngineInput, theme: SmolwebTheme) -> Self {
        Self::parse_input_with_inline_media(input, theme, SmolwebInlineMediaPolicy::default())
    }

    #[cfg(feature = "smolweb")]
    pub fn parse_with_inline_media(
        url: &str,
        body: &str,
        theme: SmolwebTheme,
        policy: SmolwebInlineMediaPolicy,
    ) -> Self {
        Self::parse_input_with_inline_media(&EngineInput::new(url, body), theme, policy)
    }

    #[cfg(feature = "smolweb")]
    pub fn parse_input_with_inline_media(
        input: &EngineInput,
        theme: SmolwebTheme,
        policy: SmolwebInlineMediaPolicy,
    ) -> Self {
        Self::from_lowered(lower(input), input, theme, policy)
    }

    #[cfg(any(feature = "gemtext", feature = "markdown"))]
    pub(super) fn from_lowered(
        mut document: EngineDocument,
        input: &EngineInput,
        theme: SmolwebTheme,
        policy: SmolwebInlineMediaPolicy,
    ) -> Self {
        promote_inline_image_links(&mut document, policy);
        let (style, background) = style_for_theme(&theme, &input.address, &document.content_type);
        let mut retained =
            Self::from_document_with_media_policy(document, style, background, policy);
        retained.source_content_type = input.content_type.clone();
        retained.theme = Some(theme);
        retained
    }

    pub fn from_document(
        document: EngineDocument,
        style: DocumentStyleSheet,
        background: [f32; 4],
    ) -> Self {
        Self::from_document_with_media_policy(
            document,
            style,
            background,
            SmolwebInlineMediaPolicy::default(),
        )
    }

    pub fn from_document_with_theme(document: EngineDocument, theme: SmolwebTheme) -> Self {
        let (style, background) =
            style_for_theme(&theme, &document.address, &document.content_type);
        let mut retained = Self::from_document(document, style, background);
        retained.theme = Some(theme);
        retained
    }

    pub fn from_shared_document_with_theme(
        document: Arc<EngineDocument>,
        theme: SmolwebTheme,
    ) -> Self {
        let (style, background) =
            style_for_theme(&theme, &document.address, &document.content_type);
        let mut retained = Self::from_shared_document(
            document,
            style,
            background,
            SmolwebInlineMediaPolicy::default(),
        );
        retained.theme = Some(theme);
        retained
    }

    pub(super) fn from_document_with_media_policy(
        document: EngineDocument,
        style: DocumentStyleSheet,
        background: [f32; 4],
        inline_media: SmolwebInlineMediaPolicy,
    ) -> Self {
        Self::from_shared_document(Arc::new(document), style, background, inline_media)
    }

    pub(super) fn from_shared_document(
        document: Arc<EngineDocument>,
        style: DocumentStyleSheet,
        background: [f32; 4],
        inline_media: SmolwebInlineMediaPolicy,
    ) -> Self {
        Self {
            document,
            source_content_type: None,
            content_revision: 1,
            source_complete: true,
            style,
            reading: None,
            find: Default::default(),
            pending_reading: None,
            background,
            images: HashMap::new(),
            inline_media,
            layout: None,
            fonts: Vec::new(),
            generic_fonts: Vec::new(),
            dictionaries: Vec::new(),
            size: (0, 0),
            scroll_x: 0.0,
            scroll_y: 0.0,
            presented: false,
            folds: FoldState::default(),
            focus: None,
            in_page: Vec::new(),
            pending_reveal: None,
            layout_generation: 0,
            last_render_error: None,
            theme: None,
            color_mode: ModeProfile::LIGHT,
        }
    }
}
