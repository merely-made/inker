use inker::{
    Cookie, CursorShape, DocumentCapabilities, DragEvent, DragOperationSet, FocusReason,
    KeyboardEvent, MouseEvent, NativeTextureHandle, NavigationEvent, PhysicalPosition,
    PointerEvent, SurfaceAccessibilityActionRequest, SurfaceAccessibilityTreeId,
    SurfaceAccessibilityUpdate, SurfaceError, SurfaceFrame, SurfaceProducer, SurfaceSettings,
    SurfaceSyncHandle, SurfaceTextureFormat, WebFeatureStatus, WebFrameTransportMode, WebMessage,
    WebRequestId, WebSurface, WebSurfaceCapabilities, WebSurfaceEvent,
};

pub struct GraftFrame {
    pub texture: NativeTextureHandle,
    pub sync: SurfaceSyncHandle,
    pub width: u32,
    pub height: u32,
    pub format: SurfaceTextureFormat,
    pub resource_epoch: u64,
}

pub trait GraftSurface {
    fn resize(&mut self, width: u32, height: u32) -> Result<(), SurfaceError>;
    fn set_visible(&mut self, _visible: bool) -> Result<(), SurfaceError> {
        Err(SurfaceError::Unsupported(
            "native visibility is unavailable".into(),
        ))
    }
    fn set_scale_factor(&mut self, _scale: f32) -> Result<(), SurfaceError> {
        Err(SurfaceError::Unsupported(
            "display scale is unavailable".into(),
        ))
    }

    fn acquire_frame(&mut self) -> Result<Option<GraftFrame>, SurfaceError>;

    fn load_url(&mut self, url: &str) -> Result<(), SurfaceError>;
    fn load_html(&mut self, html: &str) -> Result<(), SurfaceError>;
    fn reload(&mut self) -> Result<(), SurfaceError>;
    fn stop(&mut self) -> Result<(), SurfaceError>;
    fn go_back(&mut self) -> Result<(), SurfaceError>;
    fn go_forward(&mut self) -> Result<(), SurfaceError>;
    fn can_go_back(&self) -> bool;
    fn can_go_forward(&self) -> bool;

    fn notify_mouse(&mut self, ev: MouseEvent) -> Result<(), SurfaceError>;
    fn notify_wheel(&mut self, event: inker::SurfaceWheelEvent) -> Result<(), SurfaceError> {
        if event.modifiers != inker::KeyboardModifiers::default() {
            return Err(SurfaceError::Unsupported(
                "modified wheel input is not wired by this host".into(),
            ));
        }
        self.notify_mouse(MouseEvent {
            position: event.position,
            button: None,
            kind: inker::MouseEventKind::ScrollPixels {
                delta_x: event.delta.0,
                delta_y: event.delta.1,
            },
        })
    }
    fn set_focus(&mut self, focused: bool) -> Result<(), SurfaceError> {
        if focused {
            self.focus(FocusReason::Programmatic)
        } else {
            Err(SurfaceError::Unsupported(
                "focus loss is not wired by this host".into(),
            ))
        }
    }

    fn notify_pointer(&mut self, ev: PointerEvent) -> Result<(), SurfaceError>;
    fn notify_drag(&mut self, ev: DragEvent) -> Result<(), SurfaceError>;
    fn finish_drag_source(
        &mut self,
        position: PhysicalPosition,
        operation: DragOperationSet,
    ) -> Result<(), SurfaceError>;
    fn notify_keyboard(&mut self, ev: KeyboardEvent) -> Result<(), SurfaceError>;
    fn accepts_ime(&self) -> bool {
        false
    }
    fn notify_ime(&mut self, _event: inker::SurfaceImeEvent) -> Result<(), SurfaceError> {
        Err(SurfaceError::Unsupported("IME is unavailable".into()))
    }
    fn focus(&mut self, reason: FocusReason) -> Result<(), SurfaceError>;

    fn poll_navigation_event(&mut self) -> Option<NavigationEvent>;
    fn poll_cursor_shape(&mut self) -> Option<CursorShape>;
    fn poll_web_message(&mut self) -> Option<WebMessage>;

    fn poll_web_event(&mut self) -> Option<WebSurfaceEvent> {
        self.poll_navigation_event()
            .map(WebSurfaceEvent::Navigation)
            .or_else(|| self.poll_web_message().map(WebSurfaceEvent::WebMessage))
    }

    fn set_accessibility_active(
        &mut self,
        _active: bool,
    ) -> Result<Option<SurfaceAccessibilityTreeId>, SurfaceError> {
        Err(SurfaceError::Unsupported(
            "native accessibility activation is not wired for this surface".into(),
        ))
    }

    fn poll_accessibility_update(&mut self) -> Option<SurfaceAccessibilityUpdate> {
        None
    }

    fn request_accessibility_resync(&mut self) -> Result<SurfaceAccessibilityTreeId, SurfaceError> {
        Err(SurfaceError::Unsupported(
            "native accessibility resynchronization is not wired for this surface".into(),
        ))
    }

    fn send_accessibility_action(
        &mut self,
        _request: SurfaceAccessibilityActionRequest,
    ) -> Result<(), SurfaceError> {
        Err(SurfaceError::Unsupported(
            "native accessibility action delivery is not wired for this surface".into(),
        ))
    }

    fn web_capabilities(&self) -> WebSurfaceCapabilities {
        let mut caps = WebSurfaceCapabilities {
            backend_name: "graft.servo".into(),
            frame_transport: WebFrameTransportMode::ImportedTexture,
            ..WebSurfaceCapabilities::default()
        };
        caps.script.execute = WebFeatureStatus::Partial {
            detail: "Servo script execution depends on the host GraftSurface implementation".into(),
        };
        caps.script.result = WebFeatureStatus::Unsupported {
            reason: "Servo result-bearing script control is not wired through graft-engine yet"
                .into(),
        };
        caps.cookie.write = WebFeatureStatus::Unsupported {
            reason: "Servo cookie control is not wired through graft-engine yet".into(),
        };
        caps.popups = WebFeatureStatus::Partial {
            detail: "popup routing depends on Servo delegate callbacks".into(),
        };
        caps.context_menus = WebFeatureStatus::Partial {
            detail: "context menu routing depends on Servo delegate callbacks".into(),
        };
        caps.document = DocumentCapabilities {
            page_zoom: WebFeatureStatus::Partial {
                detail: "page zoom depends on the host GraftSurface implementation".into(),
            },
            page_capture: WebFeatureStatus::unsupported(
                "graft page capture is not wired to Inker's page-capture protocol",
            ),
            navigation: WebFeatureStatus::Partial {
                detail: "navigation controls depend on the host GraftSurface implementation".into(),
            },
            ..DocumentCapabilities::default()
        };
        caps.degradation_reasons.push(
            "graft-engine reports Servo-backed controls only when the host GraftSurface wires them"
                .into(),
        );
        caps
    }

    fn set_cookie(&mut self, _cookie: &Cookie) -> Result<(), SurfaceError> {
        Err(SurfaceError::Unsupported(
            "graft-engine cookie control is not wired yet".into(),
        ))
    }

    fn request_cookies_for_url(
        &mut self,
        _id: WebRequestId,
        _url: &str,
    ) -> Result<(), SurfaceError> {
        Err(SurfaceError::Unsupported(
            "graft-engine cookie reads are not wired yet".into(),
        ))
    }

    fn delete_cookie(&mut self, _cookie: &Cookie) -> Result<(), SurfaceError> {
        Err(SurfaceError::Unsupported(
            "graft-engine cookie delete is not wired yet".into(),
        ))
    }

    fn request_script_result(
        &mut self,
        _id: WebRequestId,
        _script: &str,
    ) -> Result<(), SurfaceError> {
        Err(SurfaceError::Unsupported(
            "graft-engine script result control is not wired yet".into(),
        ))
    }

    fn set_page_zoom(&mut self, _factor: f32) -> Result<inker::DocumentZoomState, SurfaceError> {
        Err(SurfaceError::Unsupported(
            "typed page zoom is not wired by this Graft host".into(),
        ))
    }
    fn apply_settings(&mut self, settings: &SurfaceSettings) -> Result<(), SurfaceError>;
}

pub struct GraftProducer {
    inner: Box<dyn GraftSurface>,
}

impl GraftProducer {
    pub fn new(inner: Box<dyn GraftSurface>) -> Self {
        Self { inner }
    }
}

impl SurfaceProducer for GraftProducer {
    fn set_visible(&mut self, visible: bool) -> Result<(), SurfaceError> {
        self.inner.set_visible(visible)
    }

    fn set_scale_factor(&mut self, scale: f32) -> Result<(), SurfaceError> {
        self.inner.set_scale_factor(scale)
    }

    fn accepts_ime(&self) -> bool {
        self.inner.accepts_ime()
    }

    fn send_ime_input(&mut self, event: inker::SurfaceImeEvent) -> Result<(), SurfaceError> {
        self.inner.notify_ime(event)
    }

    fn resize(&mut self, width: u32, height: u32) -> Result<(), SurfaceError> {
        self.inner.resize(width, height)
    }

    fn set_offset(&mut self, _x: i32, _y: i32) -> Result<(), SurfaceError> {
        Ok(())
    }

    fn acquire_frame(&mut self) -> Result<Option<SurfaceFrame>, SurfaceError> {
        Ok(self.inner.acquire_frame()?.map(|f| SurfaceFrame {
            texture: f.texture,
            sync: f.sync,
            width: f.width,
            height: f.height,
            format: f.format,
            resource_epoch: f.resource_epoch,
        }))
    }

    fn send_mouse_input(&mut self, ev: MouseEvent) -> Result<(), SurfaceError> {
        self.inner.notify_mouse(ev)
    }

    fn send_wheel_input(&mut self, event: inker::SurfaceWheelEvent) -> Result<(), SurfaceError> {
        self.inner.notify_wheel(event)
    }
    fn set_focus(&mut self, focused: bool) -> Result<(), SurfaceError> {
        self.inner.set_focus(focused)
    }

    fn send_pointer_input(&mut self, ev: PointerEvent) -> Result<(), SurfaceError> {
        self.inner.notify_pointer(ev)
    }

    fn send_drag_input(&mut self, ev: DragEvent) -> Result<(), SurfaceError> {
        self.inner.notify_drag(ev)
    }

    fn finish_drag_source(
        &mut self,
        position: PhysicalPosition,
        operation: DragOperationSet,
    ) -> Result<(), SurfaceError> {
        self.inner.finish_drag_source(position, operation)
    }

    fn send_keyboard_input(&mut self, ev: KeyboardEvent) -> Result<(), SurfaceError> {
        self.inner.notify_keyboard(ev)
    }

    fn move_focus(&mut self, reason: FocusReason) -> Result<(), SurfaceError> {
        self.inner.focus(reason)
    }

    fn poll_cursor_shape(&mut self) -> Option<CursorShape> {
        self.inner.poll_cursor_shape()
    }

    fn apply_settings(&mut self, settings: &SurfaceSettings) -> Result<(), SurfaceError> {
        self.inner.apply_settings(settings)
    }
    fn set_page_zoom(&mut self, factor: f32) -> Result<inker::DocumentZoomState, SurfaceError> {
        self.inner.set_page_zoom(factor)
    }

    fn set_accessibility_active(
        &mut self,
        active: bool,
    ) -> Result<Option<SurfaceAccessibilityTreeId>, SurfaceError> {
        self.inner.set_accessibility_active(active)
    }

    fn poll_accessibility_update(&mut self) -> Option<SurfaceAccessibilityUpdate> {
        self.inner.poll_accessibility_update()
    }

    fn request_accessibility_resync(&mut self) -> Result<SurfaceAccessibilityTreeId, SurfaceError> {
        self.inner.request_accessibility_resync()
    }

    fn send_accessibility_action(
        &mut self,
        request: SurfaceAccessibilityActionRequest,
    ) -> Result<(), SurfaceError> {
        self.inner.send_accessibility_action(request)
    }

    fn as_web_surface(&mut self) -> Option<&mut dyn WebSurface> {
        Some(self)
    }
}

impl WebSurface for GraftProducer {
    fn capabilities(&self) -> WebSurfaceCapabilities {
        self.inner.web_capabilities()
    }

    fn navigate_to_url(&mut self, url: &str) -> Result<(), SurfaceError> {
        self.inner.load_url(url)
    }

    fn navigate_to_string(&mut self, html: &str) -> Result<(), SurfaceError> {
        self.inner.load_html(html)
    }

    fn reload(&mut self) -> Result<(), SurfaceError> {
        self.inner.reload()
    }

    fn stop(&mut self) -> Result<(), SurfaceError> {
        self.inner.stop()
    }

    fn go_back(&mut self) -> Result<(), SurfaceError> {
        self.inner.go_back()
    }

    fn go_forward(&mut self) -> Result<(), SurfaceError> {
        self.inner.go_forward()
    }

    fn can_go_back(&self) -> bool {
        self.inner.can_go_back()
    }

    fn can_go_forward(&self) -> bool {
        self.inner.can_go_forward()
    }

    fn set_cookie(&mut self, cookie: &Cookie) -> Result<(), SurfaceError> {
        self.inner.set_cookie(cookie)
    }

    fn request_cookies_for_url(&mut self, id: WebRequestId, url: &str) -> Result<(), SurfaceError> {
        self.inner.request_cookies_for_url(id, url)
    }

    fn delete_cookie(&mut self, cookie: &Cookie) -> Result<(), SurfaceError> {
        self.inner.delete_cookie(cookie)
    }

    fn request_script_result(
        &mut self,
        id: WebRequestId,
        script: &str,
    ) -> Result<(), SurfaceError> {
        self.inner.request_script_result(id, script)
    }

    fn poll_web_event(&mut self) -> Option<WebSurfaceEvent> {
        self.inner.poll_web_event()
    }
}
