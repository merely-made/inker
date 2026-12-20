use inker::FoldMarkers;
use serde::{Deserialize, Serialize};

use crate::style::ColorVocabulary;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FontChoice {
    InheritBody,
    InheritMono,
    Explicit(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum SizeSpec {
    Absolute(f32),
    ScaleOfBody(f32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum WrapPolicy {
    Wrap,
    NoWrap,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SourcePresentation {
    #[default]
    Respect,
    Reader,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ColorToken {
    BodyText,
    HeadingText,
    LinkText,
    CodeText,
    BadgeText,
    Rule,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SoftBreak {
    #[default]
    Reflow,
    Preserve,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum LinkAdornment {
    None,
    #[default]
    SchemeArrow,
    Glyph(String),
}

impl LinkAdornment {
    pub fn prefix_for(&self, url: &str, base_scheme: Option<&str>) -> Option<&str> {
        match self {
            LinkAdornment::None => None,
            LinkAdornment::SchemeArrow => Some(if link_is_external(url, base_scheme) {
                "\u{2192} "
            } else {
                "\u{21d2} "
            }),
            LinkAdornment::Glyph(glyph) => Some(glyph.as_str()).filter(|glyph| !glyph.is_empty()),
        }
    }
}

pub fn url_scheme(url: &str) -> Option<&str> {
    let idx = url.find(':')?;
    let scheme = &url[..idx];
    let valid_start = scheme
        .chars()
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic());
    let valid_rest = scheme
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '.' | '-'));
    if valid_start && valid_rest {
        Some(scheme)
    } else {
        None
    }
}

fn link_is_external(url: &str, base_scheme: Option<&str>) -> bool {
    match (url_scheme(url), base_scheme) {
        (None, _) => false,
        (Some(s), Some(b)) => !s.eq_ignore_ascii_case(b),
        (Some(_), None) => true,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct FocusIndicator {
    pub color: ColorToken,
    pub width: f32,
}

impl Default for FocusIndicator {
    fn default() -> Self {
        Self {
            color: ColorToken::LinkText,
            width: 2.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlockRole {
    Body,
    Heading(u8),
    Code,
    Metadata,
    Badge,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BlockStyle {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line_height_ratio: Option<f32>,
    pub family: FontChoice,
    pub weight: u16,
    pub size: SizeSpec,
    pub italic: bool,
    pub color: ColorToken,
    pub wrap: WrapPolicy,
    pub spacing_above: f32,
    pub spacing_below: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HeadingStyle {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line_height_ratio: Option<f32>,
    pub family: FontChoice,
    pub weight: u16,
    pub sizes: [f32; 6],
    pub italic: bool,
    pub color: ColorToken,
    pub wrap: WrapPolicy,
    pub spacing_above: f32,
    pub spacing_below: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RoleStyles {
    pub body: BlockStyle,
    pub heading: HeadingStyle,
    pub code: BlockStyle,
    pub metadata: BlockStyle,
    pub badge: BlockStyle,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ResolvedBlockStyle {
    pub font_size: f32,
    pub font_family: String,
    pub bold: bool,
    pub italic: bool,
    pub monospace: bool,
    pub line_height_ratio: f32,
    pub spacing_above: f32,
    pub spacing_below: f32,
    pub color: [f32; 4],
    pub wrap: WrapPolicy,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DocumentStyleSheet {
    pub body_font_size: f32,
    pub body_font_family: String,
    pub mono_font_family: String,
    pub line_height_ratio: f32,
    pub indent_per_level: f32,
    pub horizontal_padding: f32,
    pub max_content_width: Option<f32>,
    pub vertical_padding: f32,
    pub colors: ColorVocabulary,
    pub link_adornment: LinkAdornment,
    #[serde(default)]
    pub in_page_link_adornment: LinkAdornment,
    #[serde(default)]
    pub source_presentation: SourcePresentation,
    #[serde(default)]
    pub fold_markers: FoldMarkers,
    #[serde(default)]
    pub focus_indicator: FocusIndicator,
    #[serde(default)]
    pub soft_break: SoftBreak,
    pub roles: RoleStyles,
}

impl DocumentStyleSheet {
    pub fn block_spacing(&self) -> f32 {
        self.roles.body.spacing_below
    }

    pub fn heading_size(&self, level: u8) -> f32 {
        let idx = level.clamp(1, 6) as usize - 1;
        self.roles.heading.sizes[idx]
    }

    pub fn line_height(&self, font_size: f32) -> f32 {
        font_size * self.line_height_ratio
    }

    pub fn resolve(&self, role: BlockRole) -> ResolvedBlockStyle {
        match role {
            BlockRole::Heading(level) => {
                let h = &self.roles.heading;
                ResolvedBlockStyle {
                    font_size: self.heading_size(level),
                    font_family: self.family_name(&h.family),
                    bold: h.weight >= 700,
                    italic: h.italic,
                    monospace: matches!(h.family, FontChoice::InheritMono),
                    line_height_ratio: h.line_height_ratio.unwrap_or(self.line_height_ratio),
                    spacing_above: h.spacing_above,
                    spacing_below: h.spacing_below,
                    color: self.token_color(h.color),
                    wrap: h.wrap,
                }
            },
            BlockRole::Body => self.resolve_block(&self.roles.body),
            BlockRole::Code => self.resolve_block(&self.roles.code),
            BlockRole::Metadata => self.resolve_block(&self.roles.metadata),
            BlockRole::Badge => self.resolve_block(&self.roles.badge),
        }
    }

    fn resolve_block(&self, s: &BlockStyle) -> ResolvedBlockStyle {
        ResolvedBlockStyle {
            font_size: self.size_px(&s.size),
            font_family: self.family_name(&s.family),
            bold: s.weight >= 700,
            italic: s.italic,
            monospace: matches!(s.family, FontChoice::InheritMono),
            line_height_ratio: s.line_height_ratio.unwrap_or(self.line_height_ratio),
            spacing_above: s.spacing_above,
            spacing_below: s.spacing_below,
            color: self.token_color(s.color),
            wrap: s.wrap,
        }
    }

    fn size_px(&self, size: &SizeSpec) -> f32 {
        match size {
            SizeSpec::Absolute(px) => *px,
            SizeSpec::ScaleOfBody(factor) => self.body_font_size * factor,
        }
    }

    fn family_name(&self, choice: &FontChoice) -> String {
        match choice {
            FontChoice::InheritBody => self.body_font_family.clone(),
            FontChoice::InheritMono => self.mono_font_family.clone(),
            FontChoice::Explicit(name) => name.clone(),
        }
    }

    pub fn token_color(&self, token: ColorToken) -> [f32; 4] {
        match token {
            ColorToken::BodyText => self.colors.body_text,
            ColorToken::HeadingText => self.colors.heading_text,
            ColorToken::LinkText => self.colors.link_text,
            ColorToken::CodeText => self.colors.code_text,
            ColorToken::BadgeText => self.colors.badge_text,
            ColorToken::Rule => self.colors.rule,
        }
    }
}

impl Default for DocumentStyleSheet {
    fn default() -> Self {
        Self {
            body_font_size: 14.0,
            body_font_family: "system-ui".to_string(),
            mono_font_family: "monospace".to_string(),
            line_height_ratio: 1.4,
            indent_per_level: 24.0,
            horizontal_padding: 16.0,
            max_content_width: None,
            vertical_padding: 16.0,
            colors: ColorVocabulary::default(),
            link_adornment: LinkAdornment::default(),
            in_page_link_adornment: LinkAdornment::default(),
            source_presentation: SourcePresentation::Respect,
            fold_markers: FoldMarkers::default(),
            focus_indicator: FocusIndicator::default(),
            soft_break: SoftBreak::Reflow,
            roles: RoleStyles {
                body: BlockStyle {
                    line_height_ratio: None,
                    family: FontChoice::InheritBody,
                    weight: 400,
                    size: SizeSpec::ScaleOfBody(1.0),
                    italic: false,
                    color: ColorToken::BodyText,
                    wrap: WrapPolicy::Wrap,
                    spacing_above: 0.0,
                    spacing_below: 12.0,
                },
                heading: HeadingStyle {
                    line_height_ratio: None,
                    family: FontChoice::InheritBody,
                    weight: 700,
                    sizes: [28.0, 22.0, 18.0, 16.0, 14.0, 12.0],
                    italic: false,
                    color: ColorToken::HeadingText,
                    wrap: WrapPolicy::Wrap,
                    spacing_above: 16.0,
                    spacing_below: 8.0,
                },
                code: BlockStyle {
                    line_height_ratio: None,
                    family: FontChoice::InheritMono,
                    weight: 400,
                    size: SizeSpec::ScaleOfBody(1.0),
                    italic: false,
                    color: ColorToken::CodeText,
                    wrap: WrapPolicy::Wrap,
                    spacing_above: 0.0,
                    spacing_below: 12.0,
                },
                metadata: BlockStyle {
                    line_height_ratio: None,
                    family: FontChoice::InheritBody,
                    weight: 400,
                    size: SizeSpec::ScaleOfBody(1.0),
                    italic: false,
                    color: ColorToken::BodyText,
                    wrap: WrapPolicy::Wrap,
                    spacing_above: 0.0,
                    spacing_below: 6.0,
                },
                badge: BlockStyle {
                    line_height_ratio: None,
                    family: FontChoice::InheritBody,
                    weight: 400,
                    size: SizeSpec::ScaleOfBody(0.85),
                    italic: true,
                    color: ColorToken::BadgeText,
                    wrap: WrapPolicy::Wrap,
                    spacing_above: 0.0,
                    spacing_below: 6.0,
                },
            },
        }
    }
}

#[cfg(test)]
#[path = "style_sheet/tests.rs"]
mod tests;
