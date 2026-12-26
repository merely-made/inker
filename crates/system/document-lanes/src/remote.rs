use std::sync::OnceLock;
#[cfg(any(feature = "netfetch", feature = "smolweb"))]
use std::sync::{Arc, Condvar, Mutex};
#[cfg(any(feature = "netfetch", feature = "smolweb"))]
use std::time::Instant;

#[cfg(feature = "netfetch")]
use bytes::BytesMut;
#[cfg(any(feature = "netfetch", feature = "smolweb"))]
use tokio::runtime::Runtime;

use genet_host_api::{
    Destination, DocumentFetchKind, DocumentFetchResult, PageContext, ResourceFetchPolicy,
    ResourceFetchResponse, ResourceFetcher, ResourceRequest, ResourceResponse,
};

#[cfg(any(feature = "netfetch", feature = "smolweb"))]
fn runtime() -> &'static Runtime {
    static RT: OnceLock<Runtime> = OnceLock::new();
    RT.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .expect("pelt netfetch tokio runtime")
    })
}

#[cfg(feature = "netfetch")]
pub(crate) struct HttpResourceHost {
    context: netfetcher::FetchContext,
    budget: Arc<RemoteFetchBudget>,
}

#[cfg(any(feature = "netfetch", feature = "smolweb"))]
struct RemoteFetchBudget {
    policy: ResourceFetchPolicy,
    available: Mutex<usize>,
    changed: Condvar,
}

#[cfg(feature = "netfetch")]
impl HttpResourceHost {
    #[cfg(test)]
    pub(crate) fn new(policy: ResourceFetchPolicy) -> Self {
        Self::with_budget(Arc::new(RemoteFetchBudget::new(policy)))
    }

    fn with_budget(budget: Arc<RemoteFetchBudget>) -> Self {
        let mut context = netfetcher::FetchContext::permissive();
        context.cache = Arc::new(netfetcher::InMemoryHttpCache::new());
        Self::with_context(budget, context)
    }

    fn with_context(budget: Arc<RemoteFetchBudget>, context: netfetcher::FetchContext) -> Self {
        Self {
            context: context.with_redirect_limit(budget.policy.max_redirects),
            budget,
        }
    }
}

#[cfg(any(feature = "netfetch", feature = "smolweb"))]
impl RemoteFetchBudget {
    fn new(policy: ResourceFetchPolicy) -> Self {
        Self {
            policy,
            available: Mutex::new(policy.max_concurrent_fetches),
            changed: Condvar::new(),
        }
    }

    fn acquire_until(&self, deadline: Instant) -> Option<RemoteFetchPermit<'_>> {
        if self.policy.max_concurrent_fetches == 0
            || self.policy.max_response_bytes == 0
            || self.policy.timeout.is_zero()
        {
            return None;
        }
        let mut available = self.available.lock().expect("HTTP fetch permit lock");
        while *available == 0 {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return None;
            }
            let (waiting, _) = self
                .changed
                .wait_timeout(available, remaining)
                .expect("HTTP fetch permit wait");
            available = waiting;
        }
        *available -= 1;
        Some(RemoteFetchPermit { host: self })
    }
}

#[cfg(feature = "netfetch")]
impl HttpResourceHost {
    pub(crate) fn fetch_request(&self, request: &ResourceRequest) -> Option<ResourceFetchResponse> {
        self.fetch(request, shown)
    }

    fn fetch(&self, request: &ResourceRequest, facts: Facts) -> Option<ResourceFetchResponse> {
        let deadline = Instant::now().checked_add(self.budget.policy.timeout)?;
        let wire = netfetcher::Request::from_host(request)?;
        let _permit = self.budget.acquire_until(deadline)?;
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return None;
        }
        let policy = self.budget.policy;
        runtime().block_on(async move {
            if Instant::now() >= deadline {
                return None;
            }
            tokio::time::timeout_at(tokio::time::Instant::from_std(deadline), async move {
                let response = netfetcher::fetch(wire, &self.context).await;
                if response.is_network_error() {
                    return None;
                }
                let final_url = response
                    .url_list
                    .last()
                    .map(ToString::to_string)
                    .unwrap_or_else(|| request.url.clone());
                let (status, headers) = facts(&response);
                let headers = headers.to_vec();
                let content_type = headers
                    .iter()
                    .rev()
                    .find(|(name, _)| name.eq_ignore_ascii_case("content-type"))
                    .map(|(_, value)| value.clone());
                let response_type = match response.response_type {
                    netfetcher::ResponseType::Basic => "basic",
                    netfetcher::ResponseType::Cors => "cors",
                    netfetcher::ResponseType::Opaque => "opaque",
                    netfetcher::ResponseType::OpaqueRedirect => "opaqueredirect",
                    netfetcher::ResponseType::Error => "error",
                }
                .to_owned();
                let redirected = response.url_list.len() > 1;
                let referrer = Some(response.shown_referrer());
                let mut body = response.body;
                let mut bytes = BytesMut::new();
                while let Some(chunk) = body.next_chunk().await {
                    let chunk = chunk.ok()?;
                    if bytes.len().saturating_add(chunk.len()) > policy.max_response_bytes {
                        return None;
                    }
                    bytes.extend_from_slice(&chunk);
                }
                Some(ResourceFetchResponse {
                    final_url,
                    content_type,
                    bytes: bytes.to_vec(),
                    status,
                    status_text: String::new(),
                    headers,
                    response_type,
                    redirected,
                    referrer,
                })
            })
            .await
            .ok()
            .flatten()
        })
    }
}

#[cfg(feature = "netfetch")]
type Facts = fn(&netfetcher::Response) -> (u16, &[(String, String)]);

#[cfg(feature = "netfetch")]
fn shown(response: &netfetcher::Response) -> (u16, &[(String, String)]) {
    (response.status, &response.headers)
}

#[cfg(feature = "netfetch")]
fn received(response: &netfetcher::Response) -> (u16, &[(String, String)]) {
    (response.internal_status(), response.internal_headers())
}

#[cfg(any(feature = "netfetch", feature = "smolweb"))]
struct RemoteFetchPermit<'a> {
    host: &'a RemoteFetchBudget,
}

#[cfg(any(feature = "netfetch", feature = "smolweb"))]
impl Drop for RemoteFetchPermit<'_> {
    fn drop(&mut self) {
        if let Ok(mut available) = self.host.available.lock() {
            *available += 1;
            self.host.changed.notify_one();
        }
    }
}

#[derive(Clone)]
pub struct RemoteFetcher {
    #[cfg(any(feature = "netfetch", feature = "smolweb"))]
    budget: Arc<RemoteFetchBudget>,
    #[cfg(feature = "netfetch")]
    http: Arc<HttpResourceHost>,
    #[cfg(feature = "smolweb")]
    smolweb_request_bytes: usize,
    #[cfg(feature = "smolweb")]
    smolweb_header_line_bytes: usize,
    #[cfg(feature = "smolweb")]
    trust: Option<Arc<dyn errand::TofuStore>>,
}

impl RemoteFetcher {
    pub fn new(policy: ResourceFetchPolicy) -> Self {
        #[cfg(not(any(feature = "netfetch", feature = "smolweb")))]
        let _ = policy;
        #[cfg(any(feature = "netfetch", feature = "smolweb"))]
        let budget = Arc::new(RemoteFetchBudget::new(policy));
        Self {
            #[cfg(feature = "netfetch")]
            http: Arc::new(HttpResourceHost::with_budget(Arc::clone(&budget))),
            #[cfg(any(feature = "netfetch", feature = "smolweb"))]
            budget,
            #[cfg(feature = "smolweb")]
            smolweb_request_bytes: errand::FetchOptions::default().max_request_bytes,
            #[cfg(feature = "smolweb")]
            smolweb_header_line_bytes: errand::FetchOptions::default().max_header_line_bytes,
            #[cfg(feature = "smolweb")]
            trust: None,
        }
    }

    #[cfg(feature = "netfetch")]
    pub fn with_context(mut self, context: netfetcher::FetchContext) -> Self {
        self.http = Arc::new(HttpResourceHost::with_context(
            Arc::clone(&self.budget),
            context,
        ));
        self
    }

    #[cfg(feature = "smolweb")]
    pub fn with_smolweb_request_limits(
        mut self,
        request_bytes: usize,
        header_line_bytes: usize,
    ) -> Self {
        self.smolweb_request_bytes = request_bytes;
        self.smolweb_header_line_bytes = header_line_bytes;
        self
    }

    /// Pins certificates in `store`. Without one, a fetch uses the store the
    /// host gave `errand::set_trust_store`, or pins kept in memory if there is none.
    #[cfg(feature = "smolweb")]
    pub fn with_trust_store(mut self, store: Arc<dyn errand::TofuStore>) -> Self {
        self.trust = Some(store);
        self
    }

    pub fn shared() -> Self {
        static SHARED: OnceLock<RemoteFetcher> = OnceLock::new();
        SHARED
            .get_or_init(|| Self::new(ResourceFetchPolicy::default()))
            .clone()
    }
}

impl ResourceFetcher for RemoteFetcher {
    fn max_concurrent_fetches(&self) -> usize {
        #[cfg(any(feature = "netfetch", feature = "smolweb"))]
        {
            self.budget.policy.max_concurrent_fetches
        }
        #[cfg(not(any(feature = "netfetch", feature = "smolweb")))]
        {
            0
        }
    }

    fn fetch(&self, url: &str) -> Option<Vec<u8>> {
        self.fetch_response(url).map(|response| response.bytes)
    }

    fn fetch_response(&self, url: &str) -> Option<ResourceResponse> {
        #[cfg(feature = "smolweb")]
        if url
            .split_once("://")
            .and_then(|(scheme, _)| errand::Scheme::parse(scheme))
            .is_some()
        {
            return smolweb_get_response(
                url,
                &self.budget,
                self.smolweb_request_bytes,
                self.smolweb_header_line_bytes,
                self.trust.clone(),
            );
        }
        self.fetch_request(&ResourceRequest::plain_get(url))
            .and_then(found)
    }

    fn fetch_for_page(
        &self,
        url: &str,
        destination: Destination,
        page: &PageContext,
    ) -> Option<ResourceResponse> {
        #[cfg(feature = "netfetch")]
        if is_http(url) {
            return self
                .http
                .fetch(&page.request(url, destination), received)
                .and_then(found);
        }
        let _ = (destination, page);
        self.fetch_response(url)
    }

    fn fetch_request(&self, request: &ResourceRequest) -> Option<ResourceFetchResponse> {
        #[cfg(feature = "netfetch")]
        if is_http(&request.url) {
            return self.http.fetch_request(request);
        }
        let _ = request;
        None
    }

    fn fetch_document(
        &self,
        request: &ResourceRequest,
        kind: DocumentFetchKind,
    ) -> DocumentFetchResult {
        #[cfg(feature = "netfetch")]
        if is_http(&request.url) {
            let response = match kind {
                DocumentFetchKind::TopLevel => self
                    .http
                    .fetch_request(request)
                    .filter(|response| (200..300).contains(&response.status)),
                DocumentFetchKind::Iframe => self.http.fetch_request(&ResourceRequest {
                    destination: Destination::Iframe,
                    ..request.clone()
                }),
            };
            return response.map_or(DocumentFetchResult::Failed, DocumentFetchResult::Response);
        }
        let _ = (request, kind);
        DocumentFetchResult::Unsupported
    }
}

#[cfg(feature = "netfetch")]
fn is_http(url: &str) -> bool {
    url.starts_with("http://") || url.starts_with("https://")
}

fn found(response: ResourceFetchResponse) -> Option<ResourceResponse> {
    (200..300)
        .contains(&response.status)
        .then(|| response.into_legacy_response())
}

#[cfg(feature = "smolweb")]
fn smolweb_get_response(
    url: &str,
    budget: &RemoteFetchBudget,
    request_bytes: usize,
    header_line_bytes: usize,
    trust: Option<Arc<dyn errand::TofuStore>>,
) -> Option<ResourceResponse> {
    let parsed = url::Url::parse(url).ok()?;
    if parsed.scheme() == "titan" || (parsed.scheme() == "spartan" && parsed.query().is_some()) {
        return None;
    }
    let deadline = Instant::now().checked_add(budget.policy.timeout)?;
    let _permit = budget.acquire_until(deadline)?;
    let remaining = deadline.saturating_duration_since(Instant::now());
    if remaining.is_zero() {
        return None;
    }
    let trust = trust
        .or_else(errand::trust_store)
        .unwrap_or_else(session_trust_store);
    runtime().block_on(async move {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return None;
        }
        let options = errand::FetchOptions {
            timeout: remaining,
            max_request_bytes: request_bytes,
            max_header_line_bytes: header_line_bytes,
            max_body_bytes: budget.policy.max_response_bytes,
        };
        match tokio::time::timeout_at(
            tokio::time::Instant::from_std(deadline),
            errand::fetch_url_with_trust(&parsed, None, &options, trust),
        )
        .await
        .ok()?
        {
            Ok(resp) if resp.status == errand::Status::Success => {
                let content_type = match errand::Scheme::parse(parsed.scheme()) {
                    Some(errand::Scheme::Finger) => Some("text/x-finger".to_string()),
                    Some(errand::Scheme::Nex) => Some("application/x-nex".to_string()),
                    Some(errand::Scheme::Guppy) => Some("application/x-guppy".to_string()),
                    Some(errand::Scheme::Titan) => Some("application/x-titan".to_string()),
                    _ => resp.mime().map(|_| resp.meta.clone()),
                };
                Some(ResourceResponse {
                    final_url: url.to_owned(),
                    content_type,
                    bytes: resp.body,
                })
            },
            _ => None,
        }
    })
}

#[cfg(feature = "smolweb")]
fn session_trust_store() -> Arc<dyn errand::TofuStore> {
    static STORE: OnceLock<Arc<errand::InMemoryTofu>> = OnceLock::new();
    STORE.get_or_init(Arc::default).clone()
}

#[cfg(all(test, feature = "netfetch"))]
#[path = "remote/tests.rs"]
mod tests;

#[cfg(all(test, feature = "smolweb", not(target_arch = "wasm32")))]
#[path = "remote_client_limits_tests.rs"]
mod client_limits_tests;

#[cfg(all(test, feature = "smolweb"))]
#[path = "remote/smolweb_tests.rs"]
mod smolweb_tests;
