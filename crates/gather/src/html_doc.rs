// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! Declared HTML or XHTML, parsed through Genet's static DOM.

use genet_static_dom::StaticDocument;

/// Parse `body` by its declared media type: `text/html` as HTML,
/// `application/xhtml+xml` as XML, anything else (or none) as `None`.
pub(crate) fn parse_declared_html(
    content_type: Option<&str>,
    body: &str,
) -> Option<StaticDocument> {
    let media_type = content_type?.split(';').next()?.trim();
    if media_type.eq_ignore_ascii_case("text/html") {
        Some(StaticDocument::parse(body))
    } else if media_type.eq_ignore_ascii_case("application/xhtml+xml") {
        Some(StaticDocument::parse_xml(body))
    } else {
        None
    }
}
