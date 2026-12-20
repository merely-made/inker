use inker::{
    DocumentFindDirection, DocumentFindQuery, DocumentFindState, DocumentZoomState, SurfaceError,
    WebSurfaceEvent,
};
use scrying::PlatformWebSurfaceProducer;
use std::{cell::Cell, collections::VecDeque, rc::Rc};
use webview2_com::{
    CoTaskMemPWSTR, FindStartCompletedHandler,
    Microsoft::Web::WebView2::Win32::{
        ICoreWebView2_2, ICoreWebView2_28, ICoreWebView2Environment15, ICoreWebView2Find,
    },
};
use windows::core::Interface;

mod prompts;
pub use prompts::WebViewPrompts;

fn failure(error: windows::core::Error) -> SurfaceError {
    SurfaceError::InputFailed(format!("WebView2: {error}"))
}

pub fn set_page_zoom(
    producer: &PlatformWebSurfaceProducer,
    factor: f32,
) -> Result<DocumentZoomState, SurfaceError> {
    let controller = producer.controller();
    zoom(factor, |requested| {
        let mut effective = 0.;
        unsafe {
            controller.SetZoomFactor(requested).map_err(failure)?;
            controller.ZoomFactor(&mut effective).map_err(failure)?;
        }
        Ok(effective)
    })
}

fn zoom(
    factor: f32,
    apply: impl FnOnce(f64) -> Result<f64, SurfaceError>,
) -> Result<DocumentZoomState, SurfaceError> {
    if !factor.is_finite() || factor <= 0. {
        return Err(SurfaceError::InputFailed("invalid WebView2 zoom".into()));
    }
    let mut state = DocumentZoomState::clamped(factor, 0.25, 5.);
    state.applied = apply(f64::from(state.applied))? as f32;
    if !state.applied.is_finite() || state.applied <= 0. {
        return Err(SurfaceError::InputFailed(
            "invalid WebView2 zoom readback".into(),
        ));
    }
    Ok(state)
}

struct Native {
    environment: ICoreWebView2Environment15,
    find: ICoreWebView2Find,
}

impl Native {
    fn probe(producer: &PlatformWebSurfaceProducer) -> windows::core::Result<Self> {
        let web = producer.webview();
        unsafe {
            Ok(Self {
                environment: web.cast::<ICoreWebView2_2>()?.Environment()?.cast()?,
                find: web.cast::<ICoreWebView2_28>()?.Find()?,
            })
        }
    }

    fn start(&self, query: &DocumentFindQuery, done: Completion) -> windows::core::Result<()> {
        let term = CoTaskMemPWSTR::from(query.text.as_str());
        let callback =
            FindStartCompletedHandler::create(Box::new(move |result: windows::core::Result<()>| {
                done.set(Some(result.map_err(|error| error.to_string())));
                Ok(())
            }));
        unsafe {
            let options = self.environment.CreateFindOptions()?;
            options.SetFindTerm(*term.as_ref().as_pcwstr())?;
            options.SetIsCaseSensitive(query.match_case)?;
            options.SetShouldHighlightAllMatches(true)?;
            options.SetShouldMatchWord(false)?;
            options.SetSuppressDefaultFindDialog(true)?;
            self.find.Start(&options, &callback)
        }
    }

    fn read(&self) -> Result<(i32, i32), String> {
        let (mut count, mut ordinal) = (0, -1);
        unsafe {
            self.find
                .MatchCount(&mut count)
                .map_err(|e| e.to_string())?;
            self.find
                .ActiveMatchIndex(&mut ordinal)
                .map_err(|e| e.to_string())?;
        }
        Ok((count, ordinal))
    }

    fn step(&self, direction: DocumentFindDirection) -> Result<(), String> {
        unsafe {
            match direction {
                DocumentFindDirection::Next => self.find.FindNext(),
                DocumentFindDirection::Previous => self.find.FindPrevious(),
            }
        }
        .map_err(|e| e.to_string())
    }
}

type Completion = Rc<Cell<Option<Result<(), String>>>>;

struct Search {
    query: DocumentFindQuery,
    starting: Option<Completion>,
    steps: VecDeque<DocumentFindDirection>,
    moving_from: Option<(i32, i32)>,
}

impl Search {
    fn poll(
        &mut self,
        read: impl FnOnce() -> Result<(i32, i32), String>,
        step: impl FnOnce(DocumentFindDirection) -> Result<(), String>,
    ) -> Result<Option<DocumentFindState>, String> {
        if let Some(slot) = &self.starting {
            let Some(result) = slot.take() else {
                return Ok(None);
            };
            result?;
            self.starting = None;
        } else if self.steps.is_empty() && self.moving_from.is_none() {
            return Ok(None);
        }
        let (count, ordinal) = read()?;
        if self.moving_from == Some((count, ordinal)) {
            return Ok(None);
        }
        self.moving_from = None;
        if count > 1
            && let Some(next) = self.steps.pop_front()
        {
            step(next)?;
            self.moving_from = Some((count, ordinal));
            return Ok(None);
        }
        self.steps.clear();
        let count =
            usize::try_from(count).map_err(|_| "negative WebView2 match count".to_string())?;
        let current = usize::try_from(ordinal).ok().and_then(|n| n.checked_sub(1));
        Ok(Some(DocumentFindState::engine_managed(
            self.query.clone(),
            count,
            current,
            true,
        )))
    }
}

pub struct WebViewFind {
    native: Result<Native, String>,
    active: Option<Search>,
}

impl WebViewFind {
    #[must_use]
    pub fn new(producer: &PlatformWebSurfaceProducer) -> Self {
        Self {
            native: Native::probe(producer).map_err(|error| error.to_string()),
            active: None,
        }
    }

    #[must_use]
    pub fn available(&self) -> bool {
        self.native.is_ok()
    }

    pub fn request(
        &mut self,
        query: &DocumentFindQuery,
        direction: DocumentFindDirection,
        find_next: bool,
    ) -> Result<(), SurfaceError> {
        if query.text.is_empty() || query.text.contains('\0') {
            return Err(SurfaceError::InputFailed(
                "empty or NUL-containing find text".into(),
            ));
        }
        if find_next
            && let Some(active) = &mut self.active
            && active.query == *query
        {
            active.steps.push_back(direction);
            return Ok(());
        }
        self.clear()?;
        let native = self
            .native
            .as_ref()
            .map_err(|reason| SurfaceError::Unsupported(format!("WebView2 Find: {reason}")))?;
        let done = Completion::default();
        native.start(query, done.clone()).map_err(failure)?;
        self.active = Some(Search {
            query: query.clone(),
            starting: Some(done),
            steps: (direction == DocumentFindDirection::Previous)
                .then_some(direction)
                .into_iter()
                .collect(),
            moving_from: None,
        });
        Ok(())
    }

    pub fn clear(&mut self) -> Result<(), SurfaceError> {
        if self.active.take().is_some()
            && let Ok(native) = &self.native
        {
            unsafe { native.find.Stop() }.map_err(failure)?;
        }
        Ok(())
    }

    pub fn poll(&mut self) -> Option<WebSurfaceEvent> {
        let active = self.active.as_mut()?;
        let native = self.native.as_ref().ok()?;
        match active.poll(|| native.read(), |direction| native.step(direction)) {
            Ok(state) => state.map(WebSurfaceEvent::DocumentFindChanged),
            Err(reason) => {
                let query = active.query.clone();
                let _ = self.clear();
                Some(WebSurfaceEvent::DocumentFindFailed { query, reason })
            },
        }
    }
}

impl Drop for WebViewFind {
    fn drop(&mut self) {
        let _ = self.clear();
    }
}

#[cfg(test)]
mod tests;
