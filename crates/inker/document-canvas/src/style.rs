use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ColorVocabulary {
    pub body_text: [f32; 4],
    pub heading_text: [f32; 4],
    pub link_text: [f32; 4],
    pub code_text: [f32; 4],
    pub badge_text: [f32; 4],
    pub rule: [f32; 4],
    pub placeholder_text: [f32; 4],
    pub placeholder_image: [f32; 4],
}

impl Default for ColorVocabulary {
    fn default() -> Self {
        Self {
            body_text: [0.05, 0.05, 0.08, 1.0],
            heading_text: [0.02, 0.02, 0.05, 1.0],
            link_text: [0.10, 0.30, 0.70, 1.0],
            code_text: [0.20, 0.05, 0.10, 1.0],
            badge_text: [0.30, 0.30, 0.40, 1.0],
            rule: [0.40, 0.40, 0.40, 1.0],
            placeholder_text: [0.05, 0.05, 0.08, 0.10],
            placeholder_image: [0.50, 0.50, 0.60, 0.20],
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct InlineStyle {
    pub italic: bool,
    pub bold: bool,
    pub monospace: bool,
    pub link: bool,
    pub underline: bool,
    pub foreground: Option<[u8; 3]>,
    pub background: Option<[u8; 3]>,
}

impl InlineStyle {
    pub const NORMAL: Self = Self {
        italic: false,
        bold: false,
        monospace: false,
        link: false,
        underline: false,
        foreground: None,
        background: None,
    };

    pub fn with_italic(mut self) -> Self {
        self.italic = true;
        self
    }

    pub fn with_bold(mut self) -> Self {
        self.bold = true;
        self
    }

    pub fn with_monospace(mut self) -> Self {
        self.monospace = true;
        self
    }

    pub fn with_link(mut self) -> Self {
        self.link = true;
        self
    }

    pub fn with_presentation(mut self, presentation: inker::InlinePresentation) -> Self {
        self.underline |= presentation.underline;
        if presentation.foreground.is_some() {
            self.foreground = presentation.foreground;
        }
        if presentation.background.is_some() {
            self.background = presentation.background;
        }
        self
    }
}
