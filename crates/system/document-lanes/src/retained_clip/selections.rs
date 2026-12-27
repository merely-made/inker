//! Present selected parts from the sealed inventory. No subresource
//! lookup, script evaluation, or original reader is needed to navigate them.
use super::*;
use base64::{Engine, engine::general_purpose::STANDARD};
use gather::portable_clip::{LocalClip, SelectionReading};
use inker::{DocumentAnchor, DocumentNavigation, InPageTarget};
use std::collections::HashMap;

pub(super) fn read(package: &LocalClip, policy: ClipLimits) -> eidetic::Result<Vec<Block>> {
    let payloads: HashMap<_, _> = package
        .payloads
        .iter()
        .map(|p| (p.id, p.bytes.as_slice()))
        .collect();
    let mut total = 0u64;
    let mut blocks = Vec::with_capacity(package.clip.parts.len());
    for (i, part) in package.clip.parts.iter().enumerate() {
        let bytes = *payloads
            .get(&part.manifest)
            .ok_or_else(|| eidetic::Error::new("Missing selection body"))?;
        total = total
            .checked_add(bytes.len() as u64)
            .filter(|n| *n <= policy.max_bytes)
            .ok_or_else(|| eidetic::Error::new("Expanded clip exceeds byte budget"))?;
        let mime = part.media_type.split(';').next().unwrap_or_default();
        let block = match mime {
            "text/plain" => {
                let text = std::str::from_utf8(bytes)
                    .map_err(|_| eidetic::Error::new("Invalid text selection"))?;
                Block::Paragraph {
                    spans: vec![InlineSpan::Text(text.into())],
                }
            },
            "image/png" | "image/jpeg" | "image/gif" | "image/webp" => {
                let format = image::ImageFormat::from_mime_type(mime)
                    .ok_or_else(|| eidetic::Error::new("Unknown selection image type"))?;
                let mut decoder =
                    image::ImageReader::with_format(std::io::Cursor::new(bytes), format);
                let mut limits = image::Limits::default();
                limits.max_alloc = Some(policy.max_bytes);
                decoder.limits(limits);
                decoder
                    .decode()
                    .map_err(|_| eidetic::Error::new("Invalid or oversized selection image"))?;
                Block::Image {
                    url: format!("data:{mime};base64,{}", STANDARD.encode(bytes)),
                    alt: format!("Selected image {}", i + 1),
                }
            },
            "audio/wav" | "audio/x-wav" | "audio/mpeg" | "audio/mp4" | "audio/ogg"
            | "audio/webm" | "video/mp4" | "video/webm"
                if !bytes.is_empty() =>
            {
                // Opening a segment is explicit and capability-dependent.
                // Never present a link to the original recording.
                Block::Paragraph {
                    spans: vec![InlineSpan::Link {
                        url: format!("data:{mime};base64,{}", STANDARD.encode(bytes)),
                        title: None,
                        spans: vec![InlineSpan::Text(format!(
                            "Open selected segment {} ({mime})",
                            i + 1
                        ))],
                        predicate: None,
                    }],
                }
            },
            _ => {
                return Err(eidetic::Error::new(
                    "Selection needs a readable clip representation",
                ));
            },
        };
        blocks.push(block);
    }
    Ok(blocks)
}

pub(super) fn navigation(view: &ClipView, blocks: &mut Vec<Block>) -> DocumentNavigation {
    let mut navigation = DocumentNavigation::default();
    if !matches!(view.body, ClipBody::Parts(_)) {
        return navigation;
    }
    // One heading, then one block per member, in disclosed or local order.
    for (i, part) in view.clip.parts.iter().enumerate() {
        navigation.anchors.push(DocumentAnchor {
            name: part.name.clone(),
            block: Some(i + 1),
            source_line: i + 1,
            active: true,
        });
    }
    if let Ok(reading) = SelectionReading::read(&view.clip) {
        if let Some(credit) = &view.clip.source.owner {
            blocks.push(Block::MetadataRow {
                label: "Credit".into(),
                value: credit.clone(),
            });
        }
        for link in reading.links {
            let (Some(from), Some(to)) =
                (navigation.resolve(&link.from), navigation.resolve(&link.to))
            else {
                continue;
            };
            blocks.push(Block::Paragraph {
                spans: vec![InlineSpan::InPage {
                    target: InPageTarget {
                        fragment: Some(link.to),
                        block: Some(to),
                    },
                    spans: vec![InlineSpan::Text(format!("Part {from} links to part {to}"))],
                }],
            });
        }
    }
    navigation.block_count = blocks.len();
    navigation
}
