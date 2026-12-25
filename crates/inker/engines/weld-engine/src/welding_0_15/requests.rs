use inker::{PageRequest, RequestDecision, RequestFilter, RequestKind};
use welding_0_15::RequestKind as NativeKind;

pub fn map_request_filter(filter: &RequestFilter) -> welding_0_15::RequestFilter {
    let filter = filter.clone();
    welding_0_15::RequestFilter::new(move |request| {
        let request = PageRequest {
            url: request.url.clone(),
            method: request.method.clone(),
            kind: map_kind(request.kind),
            page: request.page.clone(),
            asker: request.asker.clone(),
        };
        match filter.judge(&request) {
            RequestDecision::Allow => welding_0_15::RequestDecision::Allow,
            RequestDecision::Block => welding_0_15::RequestDecision::Block,
            RequestDecision::Redirect(address) => welding_0_15::RequestDecision::Redirect(address),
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
