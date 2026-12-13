// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! Parsed intent is inert. The consuming host supplies authority and policy.

use std::ops::Range;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NativeDirectiveKind {
    Include { target: String },
    Evaluate { language: String },
    Guest { language: String },
}

/// Exact source range over one parsed declaration, including its delimiters.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NativeDirective {
    pub kind: NativeDirectiveKind,
    pub source: Range<usize>,
    /// The unchanged fenced body, displayed when no authorized host resolves it.
    pub fallback: String,
}

impl NativeDirectiveKind {
    pub(crate) fn code_info(&self) -> String {
        match self {
            Self::Include { target } => format!("include {target}"),
            Self::Evaluate { language } => format!("{language} eval"),
            Self::Guest { language } => format!("{language} guest"),
        }
    }
}

pub(crate) fn markdown_fence(info: &str) -> Option<NativeDirectiveKind> {
    let mut tokens = info.split_ascii_whitespace();
    let first = tokens.next()?;
    let second = tokens.next()?;
    if tokens.next().is_some() {
        return None;
    }
    match (first, second) {
        ("include", target) => Some(NativeDirectiveKind::Include {
            target: target.into(),
        }),
        (language, "eval") => Some(NativeDirectiveKind::Evaluate {
            language: language.into(),
        }),
        (language, "guest") => Some(NativeDirectiveKind::Guest {
            language: language.into(),
        }),
        _ => None,
    }
}

pub(crate) fn djot_fence(
    language: &str,
    attrs: &jotdown::Attributes<'_>,
) -> Option<NativeDirectiveKind> {
    let include = attrs.get_value("include");
    let eval = attrs.get_value("eval");
    let guest = attrs.get_value("guest");
    match (include, eval, guest) {
        (Some(target), None, None) if language.is_empty() => {
            let target = target.to_string();
            (!target.is_empty() && !target.contains(char::is_whitespace))
                .then_some(NativeDirectiveKind::Include { target })
        },
        (None, Some(value), None) if !language.is_empty() && value.to_string() == "true" => {
            Some(NativeDirectiveKind::Evaluate {
                language: language.into(),
            })
        },
        (None, None, Some(value)) if !language.is_empty() && value.to_string() == "true" => {
            Some(NativeDirectiveKind::Guest {
                language: language.into(),
            })
        },
        _ => None,
    }
}

/// Discover top-level Markdown authoring declarations without evaluating them.
pub fn markdown(source: &str) -> Vec<NativeDirective> {
    use pulldown_cmark::{CodeBlockKind, Event, Parser, Tag, TagEnd};

    let mut directives = Vec::new();
    let mut active = None::<NativeDirective>;
    let mut depth = 0;
    for (event, span) in Parser::new_ext(source, markdown_options()).into_offset_iter() {
        match event {
            Event::Start(Tag::CodeBlock(CodeBlockKind::Fenced(info))) if depth == 0 => {
                active = markdown_fence(&info).and_then(|kind| {
                    let fallback = markdown_fallback(&source[span.clone()])?.to_owned();
                    Some(NativeDirective {
                        kind,
                        source: span,
                        fallback,
                    })
                });
                depth += 1;
            },
            Event::End(TagEnd::CodeBlock) if depth == 1 => {
                if let Some(directive) = active.take() {
                    directives.push(directive);
                }
                depth -= 1;
            },
            Event::Start(_) => depth += 1,
            Event::End(_) => depth -= 1,
            _ => {},
        }
    }
    directives
}

fn markdown_fallback(fenced: &str) -> Option<&str> {
    let opening_end = fenced.find('\n')? + 1;
    let opening = fenced[..opening_end].trim_start();
    let marker = opening.chars().next()?;
    let width = opening.chars().take_while(|&ch| ch == marker).count();
    let body_and_close = fenced[opening_end..].trim_end_matches(['\r', '\n']);
    let closing_start = body_and_close.rfind('\n').map_or(0, |index| index + 1);
    let closing = body_and_close[closing_start..].trim();
    (closing.len() >= width && closing.chars().all(|ch| ch == marker))
        .then_some(&fenced[opening_end..opening_end + closing_start])
}

pub(crate) fn markdown_options() -> pulldown_cmark::Options {
    pulldown_cmark::Options::ENABLE_YAML_STYLE_METADATA_BLOCKS
}

/// Discover top-level Djot authoring declarations without evaluating them.
pub fn djot(source: &str) -> Vec<NativeDirective> {
    use jotdown::{Container, Event, Parser};

    let mut directives = Vec::new();
    let mut active = None::<(NativeDirectiveKind, Range<usize>)>;
    let mut depth = 0;
    for (event, span) in Parser::new(source).into_offset_iter() {
        match event {
            Event::Start(Container::CodeBlock { language }, attrs) if depth == 0 => {
                active = djot_fence(&language, &attrs).map(|kind| (kind, span));
                depth += 1;
            },
            Event::End(Container::CodeBlock { .. }) if depth == 1 => {
                if let Some((kind, opening)) = active.take()
                    && !span.is_empty()
                {
                    directives.push(NativeDirective {
                        kind,
                        source: opening.start..span.end,
                        fallback: source[opening.end..span.start].to_owned(),
                    });
                }
                depth -= 1;
            },
            Event::Start(Container::Document | Container::Section { .. }, _)
            | Event::End(Container::Document | Container::Section { .. }) => {},
            Event::Start(..) => depth += 1,
            Event::End(_) => depth -= 1,
            _ => {},
        }
    }
    directives
}

#[cfg(test)]
mod tests {
    use super::*;
    use inker::{Block, Engine, EngineInput};

    #[test]
    fn both_native_readers_find_directives_and_leave_examples_inert() {
        let prefix = "# Café\r\n\r\n```lua\r\nexample\r\n```\r\n\r\n";
        let djot_body = concat!(
            "{include=\"file://fixture/part.md\"}\r\n```\r\nfallback\r\n```\r\n\r\n",
            "{eval=\"true\"}\r\n```lua\r\nreturn 42\r\n```\r\n\r\n",
            "{guest=\"true\"}\r\n```lua\r\nbody\r\n```\r\n",
        );
        let markdown_body = concat!(
            "```include file://fixture/part.md\r\nfallback\r\n```\r\n\r\n",
            "```lua eval\r\nreturn 42\r\n```\r\n\r\n",
            "```lua guest\r\nbody\r\n```\r\n",
        );
        let djot_engine = crate::DjotEngine::new();
        let markdown_engine = crate::MarkdownEngine::new();
        for (address, body, parse, engine) in [
            (
                "copy.djot",
                djot_body,
                djot as fn(&str) -> Vec<NativeDirective>,
                &djot_engine as &dyn Engine,
            ),
            (
                "copy.md",
                markdown_body,
                markdown,
                &markdown_engine as &dyn Engine,
            ),
        ] {
            let source = format!("{prefix}{body}");
            let directives = parse(&source);
            assert_eq!(directives.len(), 3, "{address}: {directives:?}");
            assert_eq!(directives[0].source.start, prefix.len());
            assert_eq!(directives[0].fallback, "fallback\r\n", "{address}");
            assert_eq!(
                directives[0].kind,
                NativeDirectiveKind::Include {
                    target: "file://fixture/part.md".into()
                }
            );
            assert_eq!(
                directives[1].kind,
                NativeDirectiveKind::Evaluate {
                    language: "lua".into()
                }
            );
            assert_eq!(
                directives[2].kind,
                NativeDirectiveKind::Guest {
                    language: "lua".into()
                }
            );

            let document = engine.render(&EngineInput::new(address, source)).unwrap();
            let languages: Vec<_> = document
                .blocks
                .iter()
                .filter_map(|block| match block {
                    Block::CodeBlock { language, .. } => language.as_deref(),
                    _ => None,
                })
                .collect();
            assert_eq!(
                languages,
                [
                    "lua",
                    "include file://fixture/part.md",
                    "lua eval",
                    "lua guest"
                ]
            );
        }
    }
}
