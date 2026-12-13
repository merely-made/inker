// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;
use std::cell::Cell;

#[test]
fn authority_and_permission_kinds_are_not_inferred_from_the_page() {
    assert_eq!(
        authority("https://user:secret@EXAMPLE.org:443/a?token=12").as_deref(),
        Some("https://example.org")
    );
    assert_eq!(authority("data:text/plain,private"), None);
    assert_eq!(authority("not an origin"), None);
    assert_eq!(
        descriptor(COREWEBVIEW2_PERMISSION_KIND_CAMERA),
        Some(PermissionDescriptor::Camera)
    );
    assert_eq!(
        descriptor(COREWEBVIEW2_PERMISSION_KIND_GEOLOCATION),
        Some(PermissionDescriptor::Geolocation)
    );
    assert_eq!(
        descriptor(COREWEBVIEW2_PERMISSION_KIND_UNKNOWN_PERMISSION),
        None
    );
    assert_eq!(descriptor(COREWEBVIEW2_PERMISSION_KIND(999)), None);
}

#[test]
fn auth_keeps_the_challenging_endpoint_without_guessing_a_proxy_or_exposing_tokens() {
    let space = protection_space(
        "https://user:secret@PROXY.test:3128/a?q=private",
        "Digest realm=\"a\\\"b\", nonce=\"sensitive\"",
    )
    .unwrap();
    assert_eq!(
        space,
        HttpProtectionSpace {
            host: "proxy.test".into(),
            origin_url: "https://proxy.test:3128".into(),
            scheme: "digest".into(),
            port: 3128,
            realm: Some("a\"b".into()),
            is_proxy: None,
        }
    );
    let space = protection_space("http://[::1]/", "NTLM token-data").unwrap();
    assert_eq!(
        (space.port, space.host.as_str(), space.realm),
        (80, "[::1]", None)
    );
    assert!(protection_space("http://example.org", "Bearer private").is_none());
    assert!(protection_space("file:///a", "Basic").is_none());
    assert!(protection_space("https://a.test", "").is_none());
}

fn completion(count: &Rc<Cell<usize>>) -> Completion {
    let count = count.clone();
    Completion(Some(Box::new(move || {
        count.set(count.get() + 1);
        Ok(())
    })))
}

fn permission_event(id: UserAgentRequestId) -> WebSurfaceEvent {
    WebSurfaceEvent::PermissionRequested(PermissionRequest {
        id,
        origin: "https://example.test".into(),
        descriptors: vec![PermissionDescriptor::Camera],
    })
}

fn permission_reply(count: &Rc<Cell<usize>>) -> Reply {
    let done = completion(count);
    Reply::Permission(Box::new(move |_| done.finish(Ok(()))))
}

#[test]
fn wrong_kind_early_and_duplicate_replies_cannot_consume_a_request() {
    let count = Rc::new(Cell::new(0));
    let mut book = Pending::default();
    let id = next_request_id().unwrap();
    book.push(id, permission_reply(&count), permission_event);
    assert!(book.take(id, |_| true).is_err());
    assert_eq!(book.poll(), Some(permission_event(id)));
    assert!(book.poll().is_none());
    assert!(
        book.take(id, |r| matches!(r, Reply::Authentication(_)))
            .is_err()
    );
    let Reply::Permission(answer) = book.take(id, |_| true).unwrap() else {
        panic!()
    };
    answer(PermissionAnswer::Grant).unwrap();
    assert!(book.take(id, |_| true).is_err());
    assert_eq!(count.get(), 1);
}

#[test]
fn navigation_retires_just_the_old_requests_and_drop_completes_new_ones() {
    let count = Rc::new(Cell::new(0));
    let queue = Queue::default();
    let id = next_request_id().unwrap();
    queue
        .borrow_mut()
        .push(id, permission_reply(&count), permission_event);
    assert_eq!(queue.borrow_mut().poll(), Some(permission_event(id)));
    let done = completion(&count);
    let reply = Reply::Authentication(Box::new(move |_| {
        drop(done);
        panic!("withdrawal must not submit credentials")
    }));
    queue
        .borrow_mut()
        .push(next_request_id().unwrap(), reply, |id| {
            WebSurfaceEvent::AuthenticationRequested(HttpAuthenticationChallenge {
                id,
                protection_space: protection_space("https://a.test", "Basic").unwrap(),
            })
        });
    withdraw(&queue);
    assert_eq!(count.get(), 2);
    let new_id = next_request_id().unwrap();
    queue
        .borrow_mut()
        .push(new_id, permission_reply(&count), permission_event);
    assert!(queue.borrow_mut().take(id, |_| true).is_err());
    assert_eq!(queue.borrow_mut().poll(), Some(permission_event(new_id)));
    assert!(queue.borrow_mut().poll().is_none());
    drop(queue);
    assert_eq!(count.get(), 3);
}

#[test]
fn a_failed_setter_still_completes_once_and_callbacks_can_reenter_after_withdrawal() {
    let count = Rc::new(Cell::new(0));
    let failure = windows::Win32::Foundation::E_INVALIDARG;
    assert_eq!(
        completion(&count)
            .finish(Err(failure.into()))
            .unwrap_err()
            .code(),
        failure
    );
    assert_eq!(count.get(), 1);
    let queue = Queue::default();
    let observer = Rc::downgrade(&queue);
    let done = Completion(Some(Box::new(move || {
        assert!(observer.upgrade().unwrap().borrow().entries.is_empty());
        Ok(())
    })));
    queue.borrow_mut().push(
        next_request_id().unwrap(),
        Reply::Permission(Box::new(move |_| done.finish(Ok(())))),
        permission_event,
    );
    withdraw(&queue);
}

#[test]
fn a_replaced_view_cannot_reuse_old_scry_or_weld_ids() {
    let count = Rc::new(Cell::new(0));
    let first = next_request_id().unwrap();
    let mut old = Pending::default();
    old.push(first, permission_reply(&count), permission_event);
    drop(old);
    let second = next_request_id().unwrap();
    let mut replacement = Pending::default();
    replacement.push(second, permission_reply(&count), permission_event);
    assert_eq!(replacement.poll(), Some(permission_event(second)));
    assert!(replacement.take(first, |_| true).is_err());
    assert!(first.get() > u64::from(u32::MAX) && second > first);
}
