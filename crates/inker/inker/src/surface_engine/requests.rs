use std::sync::Arc;

use super::*;

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, Serialize, Deserialize)]
pub enum RequestKind {
    Page,
    Frame,
    Script,
    Style,
    Image,
    Font,
    Media,
    Data,
    Socket,
    Ping,
    Other,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct PageRequest {
    pub url: String,
    pub method: String,
    pub kind: RequestKind,
    pub page: Option<String>,
    pub asker: Option<String>,
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
pub enum RequestDecision {
    #[default]
    Allow,
    Block,
    Redirect(String),
}

type FilterFn = dyn Fn(&PageRequest) -> RequestDecision + Send + Sync;

#[derive(Clone)]
pub struct RequestFilter(Arc<FilterFn>);

impl RequestFilter {
    pub fn new(filter: impl Fn(&PageRequest) -> RequestDecision + Send + Sync + 'static) -> Self {
        Self(Arc::new(filter))
    }

    pub fn judge(&self, request: &PageRequest) -> RequestDecision {
        (self.0)(request)
    }
}

impl fmt::Debug for RequestFilter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("RequestFilter(..)")
    }
}
