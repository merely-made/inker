use std::sync::atomic::{AtomicU64, Ordering};

pub use document_session_api::HttpDocumentResponse;

#[cfg(feature = "wire")]
pub mod wire;

pub type FetchRequestId = u64;

static NEXT_FETCH_REQUEST: AtomicU64 = AtomicU64::new(1);

pub fn next_fetch_request_id() -> FetchRequestId {
    NEXT_FETCH_REQUEST.fetch_add(1, Ordering::Relaxed)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fetched {
    pub content_type: Option<String>,
    pub content_disposition: Option<String>,
    pub bytes: Vec<u8>,
    pub body: String,
    pub http_response: Option<HttpDocumentResponse>,
}

impl Fetched {
    pub fn text(content_type: Option<String>, body: impl Into<String>) -> Self {
        let body = body.into();
        let bytes = body.as_bytes().to_vec();
        Self {
            content_type,
            content_disposition: None,
            bytes,
            body,
            http_response: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FetchFailure {
    Cancelled,
    InputRequired {
        url: String,
        prompt: String,
        sensitive: bool,
    },
    ClientCertificateRequired {
        url: String,
        prompt: String,
        code: Option<u8>,
    },
    CertificateChanged {
        url: String,
        target: String,
        pinned: String,
        seen: String,
    },
    Failed(String),
}

impl std::fmt::Display for FetchFailure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Cancelled => f.write_str("cancelled"),
            Self::InputRequired { prompt, .. } => write!(f, "input required: {prompt}"),
            Self::ClientCertificateRequired { .. } => f.write_str("client certificate required"),
            Self::CertificateChanged { target, .. } => {
                write!(f, "certificate for {target} changed")
            },
            Self::Failed(error) => f.write_str(error),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FetchOutcome {
    pub request: FetchRequestId,
    pub url: String,
    pub result: Result<Fetched, FetchFailure>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PageProgress {
    pub request: FetchRequestId,
    pub url: String,
    pub response_url: String,
    pub content_type: Option<String>,
    pub bytes: Vec<u8>,
}

pub fn is_download_response(fetched: &Fetched) -> bool {
    let attachment = fetched.content_disposition.as_deref().is_some_and(|value| {
        value
            .split(';')
            .next()
            .is_some_and(|kind| kind.trim().eq_ignore_ascii_case("attachment"))
    });
    attachment
        || fetched.content_type.as_deref().is_some_and(|value| {
            let media = media_type(value);
            !(media.starts_with("text/")
                || media == "application/xml"
                || media == "application/xhtml+xml"
                || media.ends_with("+xml")
                || media == "application/gopher-menu")
        })
}

pub fn is_streamable(content_type: Option<&str>) -> bool {
    media_type(content_type.unwrap_or("text/gemini")).starts_with("text/")
}

fn media_type(value: &str) -> String {
    value
        .split(';')
        .next()
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoadedDocument {
    pub bytes: Vec<u8>,
    pub content_type: Option<String>,
    pub body: String,
    pub effective_url: Option<String>,
    pub http_response: Option<HttpDocumentResponse>,
    pub acquired_at_ms: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LoadPhase {
    Requested,
    Streaming {
        response_url: String,
        content_type: Option<String>,
        received_bytes: usize,
    },
    Settled {
        received_bytes: usize,
    },
    Loading {
        progress_millis: Option<u16>,
    },
    Stopped {
        received_bytes: usize,
    },
}

impl LoadPhase {
    fn received_bytes(&self) -> usize {
        match self {
            Self::Streaming { received_bytes, .. }
            | Self::Settled { received_bytes }
            | Self::Stopped { received_bytes } => *received_bytes,
            Self::Requested | Self::Loading { .. } => 0,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LoadAnswer {
    Stale,
    Document,
    Download(Fetched),
    Failed(FetchFailure),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PageLoad {
    active: Option<FetchRequestId>,
    phase: Option<LoadPhase>,
    document: Option<(String, LoadedDocument)>,
    stream: Option<(String, Vec<u8>)>,
}

impl PageLoad {
    pub fn begin(&mut self, request: FetchRequestId) -> Option<FetchRequestId> {
        self.stream = None;
        self.phase = Some(LoadPhase::Requested);
        self.active.replace(request)
    }

    pub fn active_request(&self) -> Option<FetchRequestId> {
        self.active
    }

    pub fn is_active(&self, request: FetchRequestId) -> bool {
        self.active == Some(request)
    }

    pub fn finish(&mut self, request: FetchRequestId) -> bool {
        if !self.is_active(request) {
            return false;
        }
        self.active = None;
        true
    }

    pub fn settle(&mut self, request: FetchRequestId) -> bool {
        if !self.finish(request) {
            return false;
        }
        let received_bytes = self.received_bytes();
        self.phase = Some(LoadPhase::Settled { received_bytes });
        true
    }

    pub fn stop(&mut self, request: FetchRequestId) -> bool {
        if !self.finish(request) {
            return false;
        }
        let received_bytes = self.received_bytes();
        self.stream = None;
        self.phase = Some(LoadPhase::Stopped { received_bytes });
        true
    }

    pub fn stop_active(&mut self) -> Option<FetchRequestId> {
        let request = self.active?;
        self.stop(request).then_some(request)
    }

    pub fn surface_started(&mut self) {
        self.phase = Some(LoadPhase::Loading {
            progress_millis: None,
        });
    }

    pub fn surface_progress(&mut self, value: f32) {
        let progress_millis = (value.clamp(0.0, 1.0) * 1000.0).round() as u16;
        self.phase = Some(LoadPhase::Loading {
            progress_millis: Some(progress_millis),
        });
    }

    pub fn surface_settled(&mut self) {
        self.phase = Some(LoadPhase::Settled { received_bytes: 0 });
    }

    pub fn surface_stopped(&mut self) {
        self.phase = Some(LoadPhase::Stopped { received_bytes: 0 });
    }

    pub fn note_fetched(&mut self, url: String, document: LoadedDocument, received_bytes: usize) {
        self.document = Some((url, document));
        self.stream = None;
        self.phase = Some(LoadPhase::Settled { received_bytes });
    }

    pub fn note_streamed(
        &mut self,
        url: String,
        response_url: String,
        content_type: Option<String>,
        chunk: &[u8],
        now_ms: u64,
    ) -> usize {
        let stream = self.stream.get_or_insert_with(|| (url.clone(), Vec::new()));
        if stream.0 != url {
            *stream = (url.clone(), Vec::new());
        }
        stream.1.extend_from_slice(chunk);
        let bytes = stream.1.clone();
        let received_bytes = bytes.len();
        let acquired_at_ms = self.stream_acquired_at(&url).unwrap_or(now_ms);
        self.document = Some((
            url,
            LoadedDocument {
                body: String::from_utf8_lossy(&bytes).into_owned(),
                bytes,
                content_type: content_type.clone(),
                effective_url: Some(response_url.clone()),
                http_response: None,
                acquired_at_ms,
            },
        ));
        self.phase = Some(LoadPhase::Streaming {
            response_url,
            content_type,
            received_bytes,
        });
        received_bytes
    }

    pub fn accept_progress(&mut self, progress: PageProgress, now_ms: u64) -> Option<usize> {
        if !self.is_active(progress.request) || !is_streamable(progress.content_type.as_deref()) {
            return None;
        }
        Some(self.note_streamed(
            progress.url,
            progress.response_url,
            progress.content_type,
            &progress.bytes,
            now_ms,
        ))
    }

    pub fn accept_outcome(&mut self, outcome: FetchOutcome, now_ms: u64) -> LoadAnswer {
        if !self.finish(outcome.request) {
            return LoadAnswer::Stale;
        }
        match outcome.result {
            Ok(fetched) if is_download_response(&fetched) => {
                self.stream = None;
                self.phase = Some(LoadPhase::Settled {
                    received_bytes: fetched.bytes.len(),
                });
                LoadAnswer::Download(fetched)
            },
            Ok(fetched) => {
                let observed = self
                    .stream_acquired_at(&outcome.url)
                    .and_then(|_| self.fetched(&outcome.url));
                let effective_url = fetched
                    .http_response
                    .as_ref()
                    .map(|response| response.final_url().to_owned())
                    .or_else(|| observed.and_then(|previous| previous.effective_url.clone()));
                let content_type = fetched
                    .content_type
                    .or_else(|| observed.and_then(|previous| previous.content_type.clone()));
                let acquired_at_ms = self.stream_acquired_at(&outcome.url).unwrap_or(now_ms);
                let received_bytes = fetched.bytes.len();
                self.note_fetched(
                    outcome.url,
                    LoadedDocument {
                        bytes: fetched.bytes,
                        content_type,
                        body: fetched.body,
                        effective_url,
                        http_response: fetched.http_response,
                        acquired_at_ms,
                    },
                    received_bytes,
                );
                LoadAnswer::Document
            },
            Err(failure) => {
                self.fail();
                LoadAnswer::Failed(failure)
            },
        }
    }

    pub fn phase(&self) -> Option<&LoadPhase> {
        self.phase.as_ref()
    }

    pub fn in_progress(&self) -> bool {
        self.active.is_some() || matches!(self.phase, Some(LoadPhase::Loading { .. }))
    }

    pub fn fetched(&self, url: &str) -> Option<&LoadedDocument> {
        self.document
            .as_ref()
            .and_then(|(owner, document)| (owner == url).then_some(document))
    }

    pub fn document(&self) -> Option<(&str, &LoadedDocument)> {
        self.document
            .as_ref()
            .map(|(owner, document)| (owner.as_str(), document))
    }

    pub fn forget_fetched(&mut self) {
        self.document = None;
        self.stream = None;
        self.phase = None;
    }

    pub fn fail(&mut self) {
        self.stream = None;
        self.phase = None;
        self.active = None;
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }

    fn received_bytes(&self) -> usize {
        self.phase.as_ref().map_or(0, LoadPhase::received_bytes)
    }

    fn acquired_at(&self, url: &str) -> Option<u64> {
        self.fetched(url)
            .map(|document| document.acquired_at_ms)
            .filter(|observed_at| *observed_at != 0)
    }

    fn stream_acquired_at(&self, url: &str) -> Option<u64> {
        if !matches!(self.phase.as_ref(), Some(LoadPhase::Streaming { .. }))
            || !self
                .stream
                .as_ref()
                .is_some_and(|(stream_url, _)| stream_url == url)
        {
            return None;
        }
        self.acquired_at(url)
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
#[path = "acquisition_timestamp_tests.rs"]
mod acquisition_timestamp_tests;
