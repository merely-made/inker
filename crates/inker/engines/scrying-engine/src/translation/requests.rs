use std::sync::Arc;

use inker::{PageRequest, RequestDecision, RequestFilter, RequestKind};
use scrying::RequestKind as NativeKind;

pub fn map_request_filter(filter: &RequestFilter) -> scrying::RequestFilterFn {
    let filter = filter.clone();
    Arc::new(move |request| {
        let request = PageRequest {
            url: request.url.clone(),
            method: request.method.clone(),
            kind: map_kind(request.kind),
            page: request.page.clone(),
            asker: request.asker.clone(),
        };
        match filter.judge(&request) {
            RequestDecision::Allow => scrying::RequestDecision::Allow,
            RequestDecision::Block => scrying::RequestDecision::Block,
            RequestDecision::Redirect(address) => scrying::RequestDecision::Redirect(address),
        }
    })
}

fn map_kind(kind: NativeKind) -> RequestKind {
    match kind {
        NativeKind::Page => RequestKind::Page,
        NativeKind::Frame => RequestKind::Frame,
        NativeKind::Script => RequestKind::Script,
        NativeKind::Style => RequestKind::Style,
        NativeKind::Image => RequestKind::Image,
        NativeKind::Font => RequestKind::Font,
        NativeKind::Media => RequestKind::Media,
        NativeKind::Data => RequestKind::Data,
        NativeKind::Socket => RequestKind::Socket,
        NativeKind::Ping => RequestKind::Ping,
        _ => RequestKind::Other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_native_request_reaches_the_host_and_its_answer_comes_back() {
        let filter = RequestFilter::new(|request| {
            assert_eq!(request.method, "POST");
            assert_eq!(request.kind, RequestKind::Ping);
            assert_eq!(request.page.as_deref(), Some("https://a.example/page"));
            assert_eq!(request.asker.as_deref(), Some("https://b.example"));
            match request.url.strip_suffix("?tracked") {
                Some(clean) => RequestDecision::Redirect(clean.to_owned()),
                None => RequestDecision::Block,
            }
        });
        let judge = map_request_filter(&filter);
        let mut request = scrying::PageRequest {
            url: "https://c.example/beacon?tracked".into(),
            method: "POST".into(),
            kind: NativeKind::Ping,
            page: Some("https://a.example/page".into()),
            asker: Some("https://b.example".into()),
        };
        let clean = "https://c.example/beacon".to_owned();
        let elsewhere = scrying::RequestDecision::Redirect(clean.clone());
        assert_eq!(judge(&request), elsewhere);
        request.url = clean;
        assert_eq!(judge(&request), scrying::RequestDecision::Block);
    }
}
