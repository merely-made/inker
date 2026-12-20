use std::ops::Range;

use super::syntax::{self, Document, Line, LineKind, Span};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AnchorDeclaration {
    pub name: String,
    pub line: usize,
    pub active: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fold {
    pub line: usize,
    pub initially_open: bool,
    pub lines: Range<usize>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Navigation {
    pub anchors: Vec<AnchorDeclaration>,
    pub folds: Vec<Fold>,
    named_headings: Vec<usize>,
}

impl Navigation {
    pub fn new(document: &Document) -> Self {
        let mut navigation = Self::default();
        let mut open: Vec<(usize, usize)> = Vec::new();
        for (index, line) in document.lines.iter().enumerate() {
            let named = is_named_heading(line);
            let less_than = is_less_than_led(line);
            let heading_depth = match line.kind {
                LineKind::Heading { depth, .. } => Some(depth),
                _ => None,
            };
            open.retain(|&(fold, depth)| {
                let stops = less_than
                    || heading_depth.is_some_and(|d| if named { d <= depth } else { d < depth });
                if stops {
                    navigation.folds[fold].lines.end = index;
                }
                !stops
            });
            if let LineKind::Heading {
                depth,
                initially_open,
                anchor,
            } = &line.kind
                && named
            {
                navigation.named_headings.push(index);
                if let Some(slug) = syntax::heading_anchor(&line.spans) {
                    navigation.anchors.push(AnchorDeclaration {
                        name: slug,
                        line: index,
                        active: anchor.is_some(),
                    });
                }
                if let Some(initially_open) = *initially_open {
                    open.push((navigation.folds.len(), *depth));
                    navigation.folds.push(Fold {
                        line: index,
                        initially_open,
                        lines: index + 1..document.lines.len(),
                    });
                }
            }
            for span in &line.spans {
                if let Span::Anchor { name, active } = span {
                    navigation.anchors.push(AnchorDeclaration {
                        name: name.clone(),
                        line: index,
                        active: *active,
                    });
                }
            }
        }
        navigation
    }

    pub fn resolve_anchor(&self, name: &str) -> Option<&AnchorDeclaration> {
        self.anchors
            .iter()
            .find(|anchor| anchor.active && anchor.name == name)
    }

    pub fn next_heading(&self, from_line: usize) -> Option<usize> {
        let next = self
            .named_headings
            .partition_point(|&line| line <= from_line);
        self.named_headings.get(next).copied()
    }
}

pub fn is_named_heading(line: &Line) -> bool {
    matches!(line.kind, LineKind::Heading { .. })
        && line
            .spans
            .iter()
            .any(|span| !matches!(span, Span::Anchor { .. }))
}

pub fn is_less_than_led(line: &Line) -> bool {
    line.kind == LineKind::Text && line.source.starts_with('<')
}

#[cfg(test)]
#[path = "navigation_tests.rs"]
mod tests;
