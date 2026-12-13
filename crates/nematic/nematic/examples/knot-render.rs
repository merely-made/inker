// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! Render native Djot or Markdown into smolweb or plain text.

use inker::{
    Engine, EngineInput, Fetched, GophermapContext, TransclusionPolicy, resolve_transclusions,
};
use nematic::{DjotEngine, FileEngine, GemtextEngine, MarkdownEngine, TextEngine};
use std::path::Path;

fn main() {
    if let Err(message) = run() {
        eprintln!("{message}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let usage = "usage: knot-render <file.djot|file.md> --as gemtext|gophermap|markdown|text|djot \
                 [--resolve] [--host <host>] [--port <port>]";

    let mut file = None;
    let mut format = "gemtext".to_string();
    let mut resolve = false;
    let mut host = "localhost".to_string();
    let mut port: u16 = 70;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--as" => {
                i += 1;
                format = args.get(i).cloned().ok_or("--as needs a format")?;
            },
            "--resolve" => resolve = true,
            "--host" => {
                i += 1;
                host = args.get(i).cloned().ok_or("--host needs a value")?;
            },
            "--port" => {
                i += 1;
                port = args
                    .get(i)
                    .and_then(|p| p.parse().ok())
                    .ok_or("--port needs a number")?;
            },
            other if file.is_none() => file = Some(other.to_string()),
            other => return Err(format!("unknown argument: {other}\n{usage}")),
        }
        i += 1;
    }
    let file = file.ok_or(usage)?;
    if inker::engine::is_retired_knot_format(&file, None) {
        return Err(inker::engine::RETIRED_KNOT_FORMAT.into());
    }
    let body = std::fs::read_to_string(&file).map_err(|e| format!("read {file}: {e}"))?;

    let mut document = render_native(&file, &body)?;

    if resolve {
        let base = Path::new(&file)
            .parent()
            .unwrap_or_else(|| Path::new("."))
            .to_path_buf();
        let mut fetch = |url: &str| -> Result<Fetched, String> {
            let rel = url
                .strip_prefix("file://")
                .ok_or_else(|| format!("only file:// resolves in the bin (got {url})"))?;
            let path = base.join(rel);
            let body = std::fs::read_to_string(&path)
                .map_err(|e| format!("read {}: {e}", path.display()))?;
            Ok(Fetched {
                content_type: content_type_by_extension(rel),
                body,
            })
        };
        let mut render = |input: &EngineInput| -> Result<inker::EngineDocument, String> {
            let engine: Box<dyn Engine> = match input.content_type.as_deref() {
                Some("text/gemini") => Box::new(GemtextEngine::new()),
                Some("text/markdown") => Box::new(MarkdownEngine::new()),
                Some("text/djot") => Box::new(DjotEngine::new()),
                _ => Box::new(TextEngine::new()),
            };
            engine.render(input).map_err(|e| format!("{e:?}"))
        };
        let policy = TransclusionPolicy::for_own_notes(vec!["file".to_string()], 2);
        let outcome = resolve_transclusions(&mut document, &mut fetch, &mut render, &policy);
        for (url, reason) in &outcome.denied {
            eprintln!("denied  {url}: {reason}");
        }
        for (url, error) in &outcome.failed {
            eprintln!("failed  {url}: {error}");
        }
        eprintln!("resolved {} transclusion(s)", outcome.resolved);
    }

    let out = match format.as_str() {
        "gemtext" => document.to_gemini(),
        "gophermap" => document.to_gophermap(&GophermapContext { host, port }),
        "markdown" => document.to_markdown(),
        "text" => document.to_text(),
        "djot" => nematic::knot::djot::blocks_to_djot(&document.blocks),
        other => return Err(format!("unknown format: {other}\n{usage}")),
    };
    print!("{out}");
    Ok(())
}

fn content_type_by_extension(path: &str) -> Option<String> {
    let ext = path.rsplit('.').next()?;
    let ct = match ext {
        "gmi" | "gemini" => "text/gemini",
        "md" | "markdown" => "text/markdown",
        "djot" => "text/djot",
        "txt" => "text/plain",
        _ => return None,
    };
    Some(ct.to_string())
}

fn render_native(address: &str, body: &str) -> Result<inker::EngineDocument, String> {
    FileEngine::new()
        .render(&EngineInput::new(address, body))
        .map_err(|error| error.to_string())
}
