use super::*;

impl SmolwebDocument {
    pub fn style_sheet(&self) -> &DocumentStyleSheet {
        &self.style
    }

    pub fn color_mode(&self) -> ModeProfile {
        self.color_mode
    }

    pub fn set_color_mode(&mut self, mode: ModeProfile) -> bool {
        if self.color_mode == mode {
            return false;
        }
        self.color_mode = mode;
        self.refresh_theme()
    }

    pub fn theme(&self) -> Option<&SmolwebTheme> {
        self.theme.as_ref()
    }

    pub fn set_theme(&mut self, theme: SmolwebTheme) -> bool {
        if self.theme.is_none() || self.theme.as_ref() == Some(&theme) {
            return false;
        }
        self.theme = Some(theme);
        self.refresh_theme();
        true
    }

    fn refresh_theme(&mut self) -> bool {
        let Some(theme) = &self.theme else {
            return false;
        };
        let (colors, background) = theme_colors(theme, &self.document.address, self.color_mode);
        if self.style.colors == colors && self.background == background {
            return false;
        }
        self.style.colors = colors;
        self.background = background;
        self.invalidate_layout();
        true
    }

    pub fn set_style_sheet(&mut self, style: DocumentStyleSheet) -> bool {
        if self.style == style {
            return false;
        }
        self.style = style;
        self.invalidate_layout();
        true
    }

    pub fn source_document(&self) -> Arc<EngineDocument> {
        self.document.clone()
    }

    pub fn new_appearance(&self) -> Self {
        let mut appearance = Self::from_shared_document(
            self.document.clone(),
            self.style.clone(),
            self.background,
            self.inline_media,
        );
        appearance.source_content_type = self.source_content_type.clone();
        appearance.source_complete = self.source_complete;
        appearance.theme = self.theme.clone();
        appearance.color_mode = self.color_mode;
        appearance.fonts = self.fonts.clone();
        appearance.generic_fonts = self.generic_fonts.clone();
        appearance.dictionaries = self.dictionaries.clone();
        appearance.images = self.images.clone();
        appearance
    }

    pub fn reading_anchor(&self) -> Option<crate::ReadingAnchor> {
        let layout = self.layout.as_ref()?;
        crate::reading_anchor::capture(
            &self.document.address,
            &layout.searchable,
            self.scroll_y,
            1.0,
        )
    }

    pub fn restore_reading_anchor(&mut self, anchor: crate::ReadingAnchor) {
        self.pending_reading = Some(anchor);
        self.invalidate_layout();
    }

    pub(super) fn retain_reading_anchor(&mut self) {
        if self.pending_reading.is_none() {
            self.pending_reading = self.reading_anchor();
        }
    }

    pub fn reading_preferences(&self) -> crate::ReadingPreferences {
        self.reading.unwrap_or_default()
    }

    pub fn set_reading_preferences(
        &mut self,
        value: crate::ReadingPreferences,
    ) -> Result<bool, String> {
        value.validate()?;
        if Some(value) == self.reading {
            return Ok(false);
        }
        self.reading = Some(value);
        self.invalidate_layout();
        Ok(true)
    }

    pub fn document_find(&mut self, query: &inker::DocumentFindQuery) -> inker::DocumentFindState {
        self.ensure_layout(self.size.0.max(1), self.size.1.max(1));
        self.find
            .replace(query.clone(), &self.layout.as_ref().unwrap().searchable);
        self.reveal_find();
        self.find.state()
    }

    pub fn document_find_step(
        &mut self,
        direction: inker::DocumentFindDirection,
    ) -> inker::DocumentFindState {
        self.ensure_layout(self.size.0.max(1), self.size.1.max(1));
        self.find.step(direction);
        self.reveal_find();
        self.find.state()
    }

    pub fn clear_document_find(&mut self) {
        self.find = Default::default();
    }

    pub(super) fn reveal_find(&mut self) {
        if let Some(y) = self.find.current_y() {
            self.scroll_y = (y - 24.0).clamp(0.0, self.max_scroll());
        }
    }

    pub fn document(&self) -> &EngineDocument {
        &self.document
    }

    pub fn set_source_presentation(&mut self, presentation: SourcePresentation) {
        if self.style.source_presentation == presentation {
            return;
        }
        self.style.source_presentation = presentation;
        self.layout = None;
        self.presented = false;
    }

    pub fn source_presentation(&self) -> SourcePresentation {
        self.style.source_presentation
    }

    #[cfg(feature = "smolweb")]
    pub fn replace_body(&mut self, url: &str, body: &str) {
        let mut input = EngineInput::new(url, body);
        if url == self.document.address {
            input.content_type = self.source_content_type.clone();
        }
        self.replace_input(&input);
    }

    #[cfg(feature = "smolweb")]
    pub fn replace_input(&mut self, input: &EngineInput) {
        let mut document = lower(input);
        promote_inline_image_links(&mut document, self.inline_media);
        self.replace_document(document);
        self.source_content_type = input.content_type.clone();
    }

    pub fn content_revision(&self) -> u64 {
        self.content_revision
    }

    pub fn source_complete(&self) -> bool {
        self.source_complete
    }

    pub fn set_source_complete(&mut self, complete: bool) {
        if self.source_complete != complete {
            self.advance_content_revision();
            self.source_complete = complete;
        }
    }

    fn advance_content_revision(&mut self) {
        self.content_revision = self.content_revision
            .checked_add(1)
            .expect("document content revision exhausted");
    }

    pub fn replace_document(&mut self, document: EngineDocument) {
        self.advance_content_revision();
        self.source_complete = true;
        self.pending_reading = if document.address == self.document.address {
            self.reading_anchor()
        } else {
            None
        };
        self.source_content_type = None;
        if document.address == self.document.address {
            self.folds.reconcile(&document.navigation);
        } else {
            self.folds = FoldState::default();
            self.focus = None;
        }
        let retained_images: HashSet<_> = image_urls(&document.blocks).into_iter().collect();
        self.images
            .retain(|url, _| retained_images.contains(url.as_str()));
        self.find = Default::default();
        self.document = Arc::new(document);
        self.pending_reveal = None;
        self.layout = None;
        self.invalidate_layout();
    }

    pub(super) fn invalidate_layout(&mut self) {
        self.retain_reading_anchor();
        self.layout = None;
        self.presented = false;
    }

    pub fn set_font_family(&mut self, family: &str) {
        self.style.mono_font_family = format!("monospace, {family}");
        self.style.body_font_family =
            if FIXED_WIDTH_MENU_TYPES.contains(&self.document.content_type.as_str()) {
                self.style.mono_font_family.clone()
            } else {
                format!("{family}, sans-serif, monospace")
            };
        self.layout = None;
        self.presented = false;
    }

    pub fn set_fonts(&mut self, fonts: Vec<Vec<u8>>) {
        if self.fonts != fonts {
            self.fonts = fonts;
            self.layout = None;
            self.presented = false;
        }
    }

    pub fn set_generic_fonts(
        &mut self,
        fonts: Vec<(String, Vec<u8>)>,
    ) -> Result<bool, document_canvas::text::GenericFontError> {
        if self.generic_fonts == fonts {
            return Ok(false);
        }
        let mut validation = document_canvas::text::LayoutEnvironment::new();
        document_canvas::text::register_generic_fonts(&mut validation, &fonts)?;
        self.generic_fonts = fonts;
        self.layout = None;
        self.presented = false;
        Ok(true)
    }

    pub fn set_segmenter_dictionaries(&mut self, dictionaries: Vec<DictionaryBlob>) {
        let brought = dictionaries
            .iter()
            .fold(SegmenterDictionaries::default(), |held, blob| {
                let carried = blob.dictionaries();
                SegmenterDictionaries {
                    southeast_asian: held.southeast_asian || carried.southeast_asian,
                    chinese_japanese: held.chinese_japanese || carried.chinese_japanese,
                }
            });
        let wanted = self.wanted_segmenter_dictionaries();
        self.dictionaries = dictionaries;
        if (wanted.southeast_asian && brought.southeast_asian)
            || (wanted.chinese_japanese && brought.chinese_japanese)
        {
            self.layout = None;
            self.presented = false;
        }
    }

    pub fn wanted_segmenter_dictionaries(&self) -> SegmenterDictionaries {
        self.layout
            .as_ref()
            .map(|layout| layout.wanted_dictionaries)
            .unwrap_or_default()
    }
}
