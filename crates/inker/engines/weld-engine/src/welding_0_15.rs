// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0.

//! Direct, version-pinned adapter for Welding 0.15.
//!
//! Runtime initialization, subprocess dispatch, profiles, producer creation,
//! and native-frame import caches remain host policy in [`crate::WeldProducerFactory`].

use inker::{
    Cookie as InkerCookie, CookieAttributeCapabilities, CookieCapabilities,
    CursorShape as InkerCursorShape, DataTransferItem, DocumentCapabilities, DocumentFindDirection,
    DocumentFindQuery, DocumentFindState, DragDropCapabilities, DragEvent as InkerDragEvent,
    DragOperationSet, DragPhase, FocusReason, HttpAuthenticationAnswer,
    HttpAuthenticationChallenge, HttpProtectionSpace, KeyboardEvent, KeyboardModifiers,
    MouseButton as InkerMouseButton, MouseEvent as InkerMouseEvent, MouseEventKind,
    NativeTextureHandle, NavigationEvent, OwnedSurfaceFrame, PermissionAnswer,
    PermissionDescriptor, PermissionRequest, PhysicalPosition, PointerButtons, PointerEvent,
    PointerInputCapabilities, PointerPhase, PointerType, SameSite as InkerSameSite,
    ScriptCapabilities, SurfaceError, SurfaceFrame, SurfaceSettings, SurfaceTextureFormat,
    UserAgentRequestId, WebFeatureStatus, WebFrameTransportMode, WebMessage, WebRequestId,
    WebSurfaceCapabilities, WebSurfaceEvent,
};
use welding_0_15::{
    BrowserFeatureStatus, CefSurfaceConfig, CefSurfaceEvent, CefSurfaceMode, CefSurfaceProducer,
    ContactDevice, Cookie as WeldingCookie, CursorShape as WeldingCursorShape, DragEventKind,
    DragFile, DragInput, DragOperations, DragPayload, EventModifiers, FocusDirection,
    HostWgpuContext, ImportedTexture, KeyEvent, KeyEventKind, MouseAction,
    MouseButton as WeldingMouseButton, MouseEvent as WeldingMouseEvent, NativeFrame,
    NativeFramePixelFormat, PermissionKind, PopupRect, SameSite as WeldingSameSite, TouchInput,
    TouchPhase, WeldError,
};

use crate::{WeldFrame, WeldSurface};

/// Welding's owned native frame, retained intact until the host imports it.
pub struct WeldingNativeFramePayload {
    frame: NativeFrame,
}

impl WeldingNativeFramePayload {
    fn new(frame: NativeFrame) -> Self {
        Self { frame }
    }

    pub fn into_native_frame(self) -> NativeFrame {
        self.frame
    }
}

impl std::fmt::Debug for WeldingNativeFramePayload {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("WeldingNativeFramePayload")
            .field("kind", &self.frame.kind())
            .finish()
    }
}

impl OwnedSurfaceFrame for WeldingNativeFramePayload {
    fn payload_kind(&self) -> &'static str {
        "welding-0.15.native-frame"
    }

    fn into_any(self: Box<Self>) -> Box<dyn std::any::Any> {
        self
    }
}

/// Recover Welding's owned native frame for the host's selected importer.
///
/// # Errors
/// A mismatched payload returns the complete surface frame so its ownership
/// obligation remains intact.
pub fn into_welding_native_frame(frame: SurfaceFrame) -> Result<NativeFrame, SurfaceFrame> {
    let SurfaceFrame {
        texture,
        sync,
        width,
        height,
        format,
        resource_epoch,
    } = frame;
    match texture.into_owned_payload::<WeldingNativeFramePayload>() {
        Ok(payload) => Ok(payload.into_native_frame()),
        Err(texture) => Err(SurfaceFrame {
            texture,
            sync,
            width,
            height,
            format,
            resource_epoch,
        }),
    }
}

/// Welding's imported popup-widget texture, already on the host's device.
pub struct WeldingPopupTexturePayload {
    texture: ImportedTexture,
}

impl WeldingPopupTexturePayload {
    pub fn into_imported_texture(self) -> ImportedTexture {
        self.texture
    }
}

impl std::fmt::Debug for WeldingPopupTexturePayload {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("WeldingPopupTexturePayload")
            .field("generation", &self.texture.generation)
            .finish()
    }
}

impl OwnedSurfaceFrame for WeldingPopupTexturePayload {
    fn payload_kind(&self) -> &'static str {
        POPUP_TEXTURE_KIND
    }

    fn into_any(self: Box<Self>) -> Box<dyn std::any::Any> {
        self
    }
}

/// Payload kind of a popup frame from [`WeldingSurface`].
pub const POPUP_TEXTURE_KIND: &str = "welding-0.15.popup-texture";

/// Recover the imported popup texture.
///
/// # Errors
/// A mismatched payload returns the frame intact.
pub fn into_welding_popup_texture(frame: SurfaceFrame) -> Result<ImportedTexture, SurfaceFrame> {
    let SurfaceFrame {
        texture,
        sync,
        width,
        height,
        format,
        resource_epoch,
    } = frame;
    match texture.into_owned_payload::<WeldingPopupTexturePayload>() {
        Ok(payload) => Ok(payload.into_imported_texture()),
        Err(texture) => Err(SurfaceFrame {
            texture,
            sync,
            width,
            height,
            format,
            resource_epoch,
        }),
    }
}

fn map_rect(rect: PopupRect) -> inker::SurfaceRect {
    inker::SurfaceRect {
        x: rect.x,
        y: rect.y,
        width: rect.width,
        height: rect.height,
    }
}

/// Thin direct adapter over a host-constructed Welding producer.
pub struct WeldingSurface {
    producer: Box<dyn CefSurfaceProducer>,
    /// Popup paints and supplier-selected software frames use the host device.
    host: Option<HostWgpuContext>,
    accepts_ime: bool,
    active_find_query: Option<DocumentFindQuery>,
    configured_background_color: [u8; 4],
    capabilities: WebSurfaceCapabilities,
}

impl WeldingSurface {
    /// Bind a host-constructed producer with the exact config used to create it.
    ///
    /// The config is required because Welding reports build support while
    /// Inker reports instance capability. The host remains responsible for
    /// constructing both objects from the same policy decision.
    pub fn new(producer: Box<dyn CefSurfaceProducer>, config: &CefSurfaceConfig) -> Self {
        let native = producer.capabilities();
        let accepts_ime = native.accelerated_paint_available || native.cpu_paint_available;
        let capabilities = map_capabilities(native, producer.surface_mode(), config);
        let configured_background_color = match config.background_color {
            Some([red, green, blue]) => [red, green, blue, 255],
            None => [0, 0, 0, 0],
        };
        Self {
            producer,
            host: None,
            accepts_ime,
            active_find_query: None,
            configured_background_color,
            capabilities,
        }
    }

    /// Bind the device for popup widgets and native software paints. Without
    /// it, widgets are unavailable and the host receives CPU frames unchanged.
    pub fn with_popup_host(mut self, host: HostWgpuContext) -> Self {
        self.host = Some(host);
        if matches!(self.capabilities.popups, WebFeatureStatus::Partial { .. }) {
            self.capabilities.popups = WebFeatureStatus::Partial {
                detail: "popup-widget textures are exposed; new-window requests are reported, \
                         not opened"
                    .into(),
            };
        }
        self
    }

    pub fn into_inner(self) -> Box<dyn CefSurfaceProducer> {
        self.producer
    }
}

impl WeldSurface for WeldingSurface {
    fn resize(&mut self, width: u32, height: u32) -> Result<(), SurfaceError> {
        self.producer
            .resize(dpi::PhysicalSize::new(width, height))
            .map_err(map_error)
    }

    fn acquire_frame(&mut self) -> Result<Option<WeldFrame>, SurfaceError> {
        // acquire_native_frame() drops transfer errors as "no new paint".
        let Some(native) = self
            .producer
            .try_acquire_native_frame()
            .map_err(map_error)?
        else {
            return Ok(None);
        };
        let (frame, transport) =
            prepare_frame(native, self.host.as_ref(), self.producer.frame_transfer())?;
        self.capabilities.frame_transport = transport;
        Ok(Some(map_native_frame(frame)))
    }

    fn load_url(&mut self, url: &str) -> Result<(), SurfaceError> {
        self.producer.navigate_to_url(url).map_err(map_error)
    }

    fn load_html(&mut self, html: &str) -> Result<(), SurfaceError> {
        self.producer
            .navigate_to_string(html, "text/html")
            .map_err(map_error)
    }

    fn reload(&mut self) -> Result<(), SurfaceError> {
        self.producer.reload().map_err(map_error)
    }

    fn stop(&mut self) -> Result<(), SurfaceError> {
        self.producer.stop().map_err(map_error)
    }

    fn go_back(&mut self) -> Result<(), SurfaceError> {
        self.producer.go_back().map_err(map_error)
    }

    fn go_forward(&mut self) -> Result<(), SurfaceError> {
        self.producer.go_forward().map_err(map_error)
    }

    fn can_go_back(&self) -> bool {
        self.producer.can_go_back()
    }

    fn can_go_forward(&self) -> bool {
        self.producer.can_go_forward()
    }

    fn document_find(
        &mut self,
        query: &DocumentFindQuery,
        direction: DocumentFindDirection,
        find_next: bool,
    ) -> Result<(), SurfaceError> {
        self.producer
            .find(
                &query.text,
                matches!(direction, DocumentFindDirection::Next),
                query.match_case,
                find_next,
            )
            .map_err(map_error)?;
        self.active_find_query = Some(query.clone());
        Ok(())
    }

    fn clear_document_find(&mut self) -> Result<(), SurfaceError> {
        self.producer.stop_finding(true).map_err(map_error)?;
        self.active_find_query = None;
        Ok(())
    }

    fn notify_mouse(&mut self, event: InkerMouseEvent) -> Result<(), SurfaceError> {
        self.producer
            .send_mouse_input(map_mouse(event)?)
            .map_err(map_error)
    }

    fn notify_wheel(&mut self, event: inker::SurfaceWheelEvent) -> Result<(), SurfaceError> {
        let modifiers = map_modifiers(event.modifiers);
        let mut mapped = map_mouse(InkerMouseEvent {
            position: event.position,
            button: None,
            kind: MouseEventKind::ScrollPixels {
                delta_x: event.delta.0,
                delta_y: event.delta.1,
            },
        })?;
        mapped.modifiers = modifiers;
        self.producer.send_mouse_input(mapped).map_err(map_error)
    }

    fn notify_pointer(&mut self, event: PointerEvent) -> Result<(), SurfaceError> {
        if event.pointer_type == PointerType::Mouse {
            return self
                .producer
                .send_mouse_input(map_mouse_pointer(event)?)
                .map_err(map_error);
        }
        self.producer
            .send_touch_input(map_pointer(event)?)
            .map_err(map_error)
    }

    fn notify_drag(&mut self, event: InkerDragEvent) -> Result<(), SurfaceError> {
        self.producer
            .send_drag_input(map_drag(event))
            .map_err(map_error)
    }

    fn finish_drag_source(
        &mut self,
        position: PhysicalPosition,
        operation: DragOperationSet,
    ) -> Result<(), SurfaceError> {
        self.producer
            .finish_drag_source(
                position.x as i32,
                position.y as i32,
                map_drag_operations(operation),
            )
            .map_err(map_error)
    }

    fn notify_keyboard(&mut self, event: KeyboardEvent) -> Result<(), SurfaceError> {
        self.producer
            .send_keyboard_input(map_keyboard(event.clone()))
            .map_err(map_error)?;
        if event.pressed {
            let text = event.text.as_deref().unwrap_or("");
            // Welding's CHAR bridge casts a Rust char to one CEF char16.
            // Preserve supplementary scalars and their surrounding sequence
            // as one committed string rather than sending truncated CHARs.
            if text.chars().any(|ch| ch.len_utf16() > 1) {
                return self.producer.ime_commit_text(text).map_err(map_error);
            }
            for character in text.chars() {
                self.producer
                    .send_keyboard_input(map_character(&event, character))
                    .map_err(map_error)?;
            }
        }
        Ok(())
    }

    fn focus(&mut self, reason: FocusReason) -> Result<(), SurfaceError> {
        let direction = match reason {
            FocusReason::Tab => FocusDirection::Forward,
            FocusReason::ShiftTab => FocusDirection::Backward,
            // Welding's direction is retained for host vocabulary parity, but
            // CEF's set_focus call only consumes the focused boolean.
            FocusReason::Mouse | FocusReason::Programmatic => FocusDirection::Forward,
        };
        self.producer.move_focus(direction).map_err(map_error)
    }

    fn accepts_ime(&self) -> bool {
        self.accepts_ime
    }

    fn notify_ime(&mut self, event: inker::SurfaceImeEvent) -> Result<(), SurfaceError> {
        match event {
            inker::SurfaceImeEvent::Preedit { text, selection } => {
                // Welding 0.15 passes both endpoints unmodified to cef_range_t.
                let range = inker::SurfaceImeEvent::preedit_utf16(&text, selection)?;
                self.producer.ime_set_composition(&text, range)
            },
            inker::SurfaceImeEvent::Commit(text) => self.producer.ime_commit_text(&text),
            inker::SurfaceImeEvent::Finish { keep_selection } => {
                self.producer.ime_finish_composing(keep_selection)
            },
            inker::SurfaceImeEvent::Cancel => self.producer.ime_cancel_composition(),
        }
        .map_err(map_error)
    }

    fn poll_ime_composition(&mut self) -> Option<inker::SurfaceImeComposition> {
        self.producer
            .poll_ime_composition()
            .map(|composition| inker::SurfaceImeComposition {
                bounds: map_rect(composition.bounds),
                selection: (composition.selection_start, composition.selection_end),
            })
    }

    fn set_scale_factor(&mut self, scale: f32) -> Result<(), SurfaceError> {
        if !scale.is_finite() || scale <= 0.0 {
            return Err(SurfaceError::InputFailed(format!(
                "display scale {scale} is not a positive number"
            )));
        }
        self.producer.set_scale_factor(scale).map_err(map_error)
    }

    fn set_visible(&mut self, visible: bool) -> Result<(), SurfaceError> {
        self.producer.set_visible(visible).map_err(map_error)
    }

    fn acquire_popup(&mut self) -> Result<Option<inker::SurfacePopupFrame>, SurfaceError> {
        let Some(host) = &self.host else {
            return Ok(None);
        };
        let Some(popup) = self.producer.acquire_popup(host).map_err(map_error)? else {
            return Ok(None);
        };
        let rect = map_rect(popup.rect);
        let texture = popup.texture;
        let format = map_texture_format(texture.format);
        Ok(Some(inker::SurfacePopupFrame {
            frame: SurfaceFrame {
                width: texture.size.width,
                height: texture.size.height,
                format,
                resource_epoch: texture.generation,
                sync: inker::SurfaceSyncHandle::None,
                texture: NativeTextureHandle::OwnedPayload(Box::new(WeldingPopupTexturePayload {
                    texture,
                })),
            },
            rect,
        }))
    }

    fn popup_rect(&self) -> Option<inker::SurfaceRect> {
        self.host.as_ref()?;
        self.producer.popup_rect().map(map_rect)
    }

    fn poll_cursor_shape(&mut self) -> Option<InkerCursorShape> {
        self.producer.poll_cursor_shape().map(map_cursor)
    }

    fn poll_web_event(&mut self) -> Option<WebSurfaceEvent> {
        self.producer
            .poll_web_event()
            .map(|event| map_event(event, self.active_find_query.as_ref()))
    }

    fn web_capabilities(&self) -> WebSurfaceCapabilities {
        self.capabilities.clone()
    }

    fn set_cookie(&mut self, cookie: &InkerCookie) -> Result<(), SurfaceError> {
        let url = cookie_url(cookie)?;
        self.producer
            .set_cookie(&url, &map_cookie(cookie))
            .map_err(map_error)
    }

    fn request_cookies_for_url(&mut self, id: WebRequestId, url: &str) -> Result<(), SurfaceError> {
        self.producer
            .request_cookies(welding_0_15::WebRequestId::new(id.get()), Some(url))
            .map_err(map_error)
    }

    fn delete_cookie(&mut self, cookie: &InkerCookie) -> Result<(), SurfaceError> {
        let url = cookie_url(cookie)?;
        self.producer
            .delete_cookies(Some(&url), Some(&cookie.name))
            .map_err(map_error)
    }

    fn answer_permission(
        &mut self,
        id: UserAgentRequestId,
        answer: PermissionAnswer,
    ) -> Result<(), SurfaceError> {
        let id = u32::try_from(id.get())
            .map_err(|_| SurfaceError::InputFailed("Welding permission id exceeds u32".into()))?;
        match answer {
            PermissionAnswer::Grant => self.producer.grant_permission(id),
            PermissionAnswer::Deny | PermissionAnswer::Dismiss => self.producer.deny_permission(id),
        }
        .map_err(map_error)
    }

    fn answer_http_authentication(
        &mut self,
        id: UserAgentRequestId,
        answer: &HttpAuthenticationAnswer,
    ) -> Result<(), SurfaceError> {
        let id = u32::try_from(id.get())
            .map_err(|_| SurfaceError::InputFailed("Welding auth id exceeds u32".into()))?;
        match answer {
            HttpAuthenticationAnswer::Credentials(credentials) => {
                self.producer
                    .answer_auth(id, &credentials.username, &credentials.password)
            },
            HttpAuthenticationAnswer::Cancel => self.producer.cancel_auth(id),
        }
        .map_err(map_error)
    }

    fn request_script_result(
        &mut self,
        id: WebRequestId,
        script: &str,
    ) -> Result<(), SurfaceError> {
        self.producer
            .request_script_result(welding_0_15::WebRequestId::new(id.get()), script)
            .map_err(map_error)
    }

    fn apply_settings(&mut self, settings: &SurfaceSettings) -> Result<(), SurfaceError> {
        if settings.background_color != self.configured_background_color {
            return Err(SurfaceError::Unsupported(
                "Welding background color is construction-time host policy".into(),
            ));
        }
        if settings.dev_tools {
            return Err(SurfaceError::Unsupported(
                "Welding DevTools protocol subscription is construction-time host policy".into(),
            ));
        }
        let level = if settings.zoom_factor > 0.0 {
            settings.zoom_factor.ln() / 1.2_f64.ln()
        } else {
            return Err(SurfaceError::InputFailed(
                "zoom factor must be positive".into(),
            ));
        };
        self.producer.set_zoom_level(level).map_err(map_error)
    }
}

mod convert;
pub use convert::*;

mod events;
pub use events::*;

#[cfg(test)]
mod tests;
