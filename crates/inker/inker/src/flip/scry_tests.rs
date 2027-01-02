use super::*;
use crate::flip::api::{FieldKey, FieldValue, FormField};
use crate::surface_engine::{
    Cookie, CursorShape, FocusReason, KeyboardEvent, MouseEvent, PointerEvent, SurfaceFrame,
    SurfaceProducer, SurfaceSettings,
};

const REQUEST: WebRequestId = WebRequestId::new(7);
const PAGE: &str = "https://example.com/app";

#[derive(Default)]
struct Page {
    navigated: Option<String>,
    scripts: Vec<String>,
}

impl SurfaceProducer for Page {
    fn resize(&mut self, _: u32, _: u32) -> Result<(), SurfaceError> {
        Ok(())
    }
    fn set_offset(&mut self, _: i32, _: i32) -> Result<(), SurfaceError> {
        Ok(())
    }
    fn acquire_frame(&mut self) -> Result<Option<SurfaceFrame>, SurfaceError> {
        Ok(None)
    }
    fn send_mouse_input(&mut self, _: MouseEvent) -> Result<(), SurfaceError> {
        Ok(())
    }
    fn send_pointer_input(&mut self, _: PointerEvent) -> Result<(), SurfaceError> {
        Ok(())
    }
    fn send_keyboard_input(&mut self, _: KeyboardEvent) -> Result<(), SurfaceError> {
        Ok(())
    }
    fn move_focus(&mut self, _: FocusReason) -> Result<(), SurfaceError> {
        Ok(())
    }
    fn poll_cursor_shape(&mut self) -> Option<CursorShape> {
        None
    }
    fn apply_settings(&mut self, _: &SurfaceSettings) -> Result<(), SurfaceError> {
        Ok(())
    }
}

impl WebSurface for Page {
    fn navigate_to_url(&mut self, url: &str) -> Result<(), SurfaceError> {
        self.navigated = Some(url.to_owned());
        Ok(())
    }
    fn navigate_to_string(&mut self, _: &str) -> Result<(), SurfaceError> {
        Ok(())
    }
    fn reload(&mut self) -> Result<(), SurfaceError> {
        Ok(())
    }
    fn stop(&mut self) -> Result<(), SurfaceError> {
        Ok(())
    }
    fn go_back(&mut self) -> Result<(), SurfaceError> {
        Ok(())
    }
    fn go_forward(&mut self) -> Result<(), SurfaceError> {
        Ok(())
    }
    fn can_go_back(&self) -> bool {
        false
    }
    fn can_go_forward(&self) -> bool {
        false
    }
    fn set_cookie(&mut self, _: &Cookie) -> Result<(), SurfaceError> {
        Ok(())
    }
    fn request_script_result(&mut self, _: WebRequestId, js: &str) -> Result<(), SurfaceError> {
        self.scripts.push(js.to_owned());
        Ok(())
    }
}

fn carried() -> ScryForward {
    ScryForward::new(PortableViewState {
        url: Some(format!("{PAGE}#part")),
        scroll: (0.0, 200.0),
        form: Some(FormValues(vec![FormField {
            key: FieldKey::Name("user".into()),
            nth: 0,
            value: FieldValue::Text("a \"quoted\" </script> name".into()),
        }])),
        ..PortableViewState::default()
    })
}

fn finished(url: &str) -> NavigationEvent {
    NavigationEvent::Finished {
        url: url.into(),
        title: None,
    }
}

#[test]
fn begin_navigates_and_the_same_page_restores_once() {
    let (mut page, mut flip) = (Page::default(), carried());
    flip.begin(&mut page).unwrap();
    assert_eq!(
        page.navigated.as_deref(),
        Some("https://example.com/app#part")
    );
    for early in ["about:blank", ""] {
        let step = flip.on_navigation(&finished(early), &mut page, REQUEST);
        assert_eq!(step, RestoreStep::Waiting);
    }
    let step = flip.on_navigation(&finished(PAGE), &mut page, REQUEST);
    assert_eq!(step, RestoreStep::Restoring);
    flip.on_navigation(&finished(PAGE), &mut page, REQUEST);
    let [script] = &page.scripts[..] else {
        panic!("one script, not {}", page.scripts.len());
    };
    assert!(script.ends_with(
        r#"(...["https://example.com/app",0.0,200.0,[{"key":{"name":"user"},"nth":0,"value":{"text":"a \"quoted\" </script> name"}}]])"#
    ));

    let other = flip.on_script(WebRequestId::new(8), &Ok("{}".into()));
    assert_eq!(other, None);
    let json = r#"{"restored":1,"kept":0,"missing":0,"scrolled":true}"#;
    let report = flip.on_script(REQUEST, &Ok(json.into())).unwrap().unwrap();
    assert_eq!((report.restored, report.scrolled), (1, true));
    assert!(flip.is_done());
}

#[test]
fn another_page_gets_nothing() {
    let elsewhere = [
        "https://example.com/login",
        "https://example.com/app?next",
        "https://example.org/app",
    ];
    for landed in elsewhere {
        let (mut page, mut flip) = (Page::default(), carried());
        flip.loading();
        let step = flip.on_navigation(&finished(landed), &mut page, REQUEST);
        assert_eq!(step, RestoreStep::Elsewhere);
        assert!(page.scripts.is_empty() && flip.is_done());
    }
}

#[test]
fn a_failed_load_ends_the_flip() {
    let (mut page, mut flip) = (Page::default(), carried());
    flip.loading();
    let failed = NavigationEvent::Failed {
        url: PAGE.into(),
        reason: "offline".into(),
    };
    let step = flip.on_navigation(&failed, &mut page, REQUEST);
    assert_eq!(step, RestoreStep::Failed("offline".into()));
    assert!(page.scripts.is_empty() && flip.is_done());
}

#[test]
fn no_address_is_done_at_once() {
    let mut flip = ScryForward::new(PortableViewState::default());
    assert!(!flip.has_target());
    flip.loading();
    assert!(flip.is_done());
    flip.present(Carry::Forward(PortableViewState {
        url: Some(PAGE.into()),
        ..PortableViewState::default()
    }));
    assert!(flip.has_target() && !flip.is_done());
}
