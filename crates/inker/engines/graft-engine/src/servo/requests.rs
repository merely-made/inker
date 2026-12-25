use grafting_servo::RequestKind as NativeKind;
use inker::{PageRequest, RequestDecision, RequestFilter, RequestKind};

use super::grafting_servo;

pub(super) fn map_request_filter(filter: &RequestFilter) -> grafting_servo::RequestFilter {
    let filter = filter.clone();
    grafting_servo::RequestFilter::new(move |request| {
        let request = PageRequest {
            url: request.url.clone(),
            method: request.method.clone(),
            kind: map_kind(request.kind),
            page: request.page.clone(),
            asker: request.asker.clone(),
        };
        match filter.judge(&request) {
            RequestDecision::Allow => grafting_servo::RequestDecision::Allow,
            RequestDecision::Block => grafting_servo::RequestDecision::Block,
            RequestDecision::Redirect(address) => {
                grafting_servo::RequestDecision::Redirect(address)
            },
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
