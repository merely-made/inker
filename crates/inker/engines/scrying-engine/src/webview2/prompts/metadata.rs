// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;
use url::Url;

pub(super) fn descriptor(kind: COREWEBVIEW2_PERMISSION_KIND) -> Option<PermissionDescriptor> {
    use PermissionDescriptor as D;
    Some(match kind {
        COREWEBVIEW2_PERMISSION_KIND_CAMERA => D::Camera,
        COREWEBVIEW2_PERMISSION_KIND_MICROPHONE => D::Microphone,
        COREWEBVIEW2_PERMISSION_KIND_GEOLOCATION => D::Geolocation,
        COREWEBVIEW2_PERMISSION_KIND_NOTIFICATIONS => D::Notifications,
        COREWEBVIEW2_PERMISSION_KIND_CLIPBOARD_READ => D::ClipboardRead,
        COREWEBVIEW2_PERMISSION_KIND_MIDI_SYSTEM_EXCLUSIVE_MESSAGES => D::Midi { sysex: true },
        COREWEBVIEW2_PERMISSION_KIND_LOCAL_FONTS => D::LocalFonts,
        COREWEBVIEW2_PERMISSION_KIND_OTHER_SENSORS => D::Other("WebView2 sensors".into()),
        COREWEBVIEW2_PERMISSION_KIND_FILE_READ_WRITE => D::Other("WebView2 file read/write".into()),
        COREWEBVIEW2_PERMISSION_KIND_AUTOPLAY => D::Other("WebView2 autoplay".into()),
        COREWEBVIEW2_PERMISSION_KIND_MULTIPLE_AUTOMATIC_DOWNLOADS => {
            D::Other("WebView2 automatic downloads".into())
        },
        COREWEBVIEW2_PERMISSION_KIND_WINDOW_MANAGEMENT => {
            D::Other("WebView2 window management".into())
        },
        _ => return None,
    })
}

pub(super) fn authority(uri: &str) -> Option<String> {
    let url = Url::parse(uri).ok()?;
    let origin = url.origin().ascii_serialization();
    (origin != "null").then_some(origin)
}

pub(super) fn protection_space(uri: &str, challenge: &str) -> Option<HttpProtectionSpace> {
    // BasicAuthenticationRequested covers server and proxy prompts, with the
    // URI of the actual endpoint but no bit identifying the role. Never infer
    // the role from the current document or attach challenge tokens to events.
    let url = Url::parse(uri).ok()?;
    if !matches!(url.scheme(), "http" | "https") {
        return None;
    }
    let challenge = challenge.trim();
    let scheme = challenge
        .split_ascii_whitespace()
        .next()?
        .to_ascii_lowercase();
    if !matches!(scheme.as_str(), "basic" | "digest" | "ntlm" | "negotiate") {
        return None;
    }
    let parameters = challenge[scheme.len()..].trim_start();
    Some(HttpProtectionSpace {
        origin_url: url.origin().ascii_serialization(),
        host: url.host_str()?.to_owned(),
        port: url.port_or_known_default()?,
        realm: first_realm(parameters),
        scheme,
        is_proxy: None,
    })
}

// Show the explicit leading realm when present. The remainder can include a
// nonce or a token, which belongs neither in a prompt nor in a trace.
fn first_realm(parameters: &str) -> Option<String> {
    let (name, value) = parameters.split_once('=')?;
    if !name.trim().eq_ignore_ascii_case("realm") {
        return None;
    }
    let value = value.trim_start();
    let mut chars = value.strip_prefix('"')?.chars();
    let mut realm = String::new();
    loop {
        let ch = match chars.next()? {
            '"' => return Some(realm),
            '\\' => chars.next()?,
            ch => ch,
        };
        if ch.is_control() {
            return None;
        }
        realm.push(ch);
    }
}
