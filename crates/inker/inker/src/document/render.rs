use super::{Block, EngineDocument, InlineSpan, TableAlignment, inline_text, menu_fallback_blocks};

impl EngineDocument {
    pub fn to_markdown(&self) -> String {
        let mut out = String::new();
        for block in &self.blocks {
            block.write_markdown(&mut out, 0);
        }
        out
    }

    pub fn to_gemini(&self) -> String {
        let mut out = String::new();
        for block in &self.blocks {
            block.write_gemini(&mut out);
        }
        out
    }
}

pub(super) fn table_lines(
    header: &[Vec<InlineSpan>],
    rows: &[Vec<Vec<InlineSpan>>],
) -> Vec<String> {
    let row_line = |cells: &[Vec<InlineSpan>]| {
        cells
            .iter()
            .map(|c| inline_text(c))
            .collect::<Vec<_>>()
            .join(" | ")
    };
    let mut lines = Vec::new();
    if !header.is_empty() {
        lines.push(row_line(header));
    }
    lines.extend(rows.iter().map(|r| row_line(r)));
    lines
}

fn write_markdown_table(
    alignments: &[TableAlignment],
    header: &[Vec<InlineSpan>],
    rows: &[Vec<Vec<InlineSpan>>],
    out: &mut String,
    pad: &str,
) {
    let cols = header
        .len()
        .max(rows.iter().map(Vec::len).max().unwrap_or(0));
    if cols == 0 {
        return;
    }
    let write_row = |cells: &[Vec<InlineSpan>], out: &mut String| {
        out.push_str(pad);
        out.push('|');
        for i in 0..cols {
            out.push(' ');
            if let Some(cell) = cells.get(i) {
                write_inline_markdown(cell, out);
            }
            out.push_str(" |");
        }
        out.push('\n');
    };
    write_row(header, out);
    out.push_str(pad);
    out.push('|');
    for i in 0..cols {
        out.push_str(match alignments.get(i).copied().unwrap_or_default() {
            TableAlignment::None => " --- |",
            TableAlignment::Left => " :--- |",
            TableAlignment::Center => " :---: |",
            TableAlignment::Right => " ---: |",
        });
    }
    out.push('\n');
    for row in rows {
        write_row(row, out);
    }
    out.push('\n');
}

mod blocks;

fn write_inline_markdown(spans: &[InlineSpan], out: &mut String) {
    for span in spans {
        match span {
            InlineSpan::Presented { spans, .. } | InlineSpan::InPage { spans, .. } => {
                write_inline_markdown(spans, out)
            },
            InlineSpan::Text(t) => out.push_str(t),
            InlineSpan::Code(t) => {
                out.push('`');
                out.push_str(t);
                out.push('`');
            },
            InlineSpan::Emphasis(s) => {
                out.push('*');
                write_inline_markdown(s, out);
                out.push('*');
            },
            InlineSpan::Strong(s) => {
                out.push_str("**");
                write_inline_markdown(s, out);
                out.push_str("**");
            },
            InlineSpan::Link { url, spans, .. } => {
                out.push('[');
                write_inline_markdown(spans, out);
                out.push_str("](");
                out.push_str(url);
                out.push(')');
            },
            InlineSpan::Submit { target, spans } => {
                write_inline_markdown(spans, out);
                out.push_str(" [submit: ");
                out.push_str(target);
                out.push(']');
            },
            InlineSpan::SoftBreak => out.push('\n'),
            InlineSpan::LineBreak => out.push_str("  \n"),
        }
    }
}

fn is_link_only(spans: &[InlineSpan]) -> bool {
    let mut saw_link = false;
    for span in spans {
        if !is_link_only_span(span, &mut saw_link) {
            return false;
        }
    }
    saw_link
}

fn is_link_only_span(span: &InlineSpan, saw_link: &mut bool) -> bool {
    match span {
        InlineSpan::Link { .. } => {
            *saw_link = true;
            true
        },
        InlineSpan::Text(text) => text.trim().is_empty(),
        InlineSpan::SoftBreak | InlineSpan::LineBreak => true,
        InlineSpan::Presented { spans, .. }
        | InlineSpan::Emphasis(spans)
        | InlineSpan::Strong(spans) => spans.iter().all(|span| is_link_only_span(span, saw_link)),
        _ => false,
    }
}

fn is_submit_only(spans: &[InlineSpan]) -> bool {
    let mut saw_submit = false;
    for span in spans {
        if !is_submit_only_span(span, &mut saw_submit) {
            return false;
        }
    }
    saw_submit
}

fn is_submit_only_span(span: &InlineSpan, saw_submit: &mut bool) -> bool {
    match span {
        InlineSpan::Submit { .. } => {
            *saw_submit = true;
            true
        },
        InlineSpan::Text(text) => text.trim().is_empty(),
        InlineSpan::SoftBreak | InlineSpan::LineBreak => true,
        InlineSpan::Presented { spans, .. }
        | InlineSpan::Emphasis(spans)
        | InlineSpan::Strong(spans) => spans
            .iter()
            .all(|span| is_submit_only_span(span, saw_submit)),
        _ => false,
    }
}

fn collect_link_targets(span: &InlineSpan, out: &mut Vec<(String, String)>) {
    match span {
        InlineSpan::Link { url, spans, .. } => {
            out.push((url.clone(), inline_text(spans)));
            for inner in spans {
                collect_link_targets(inner, out);
            }
        },
        InlineSpan::Presented { spans, .. }
        | InlineSpan::Emphasis(spans)
        | InlineSpan::Strong(spans)
        | InlineSpan::Submit { spans, .. } => {
            for inner in spans {
                collect_link_targets(inner, out);
            }
        },
        _ => {},
    }
}

fn collect_submit_targets(span: &InlineSpan, out: &mut Vec<(String, String)>) {
    match span {
        InlineSpan::Submit { target, spans } => {
            out.push((target.clone(), inline_text(spans)));
        },
        InlineSpan::Presented { spans, .. }
        | InlineSpan::Emphasis(spans)
        | InlineSpan::Strong(spans)
        | InlineSpan::Link { spans, .. } => {
            for inner in spans {
                collect_submit_targets(inner, out);
            }
        },
        _ => {},
    }
}

mod export;
mod html;
pub use export::GophermapContext;

#[cfg(test)]
mod tests;
