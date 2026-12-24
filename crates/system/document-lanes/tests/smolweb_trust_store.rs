#![cfg(all(feature = "smolweb", not(target_arch = "wasm32")))]

use std::sync::Arc;

use errand::{InMemoryTofu, TofuStore};
use gemini_protocol::server::{Reply, Request, ServerConfig, acceptor, serve};
use mere_document_lanes::{RemoteFetcher, ResourceFetchPolicy, ResourceFetcher};
use tokio::runtime::Runtime;

const OLD_PIN: [u8; 32] = [7; 32];

/// A capsule whose certificate is never the one pinned as `OLD_PIN`.
fn capsule(runtime: &Runtime) -> (String, String) {
    let key = rcgen::KeyPair::generate().unwrap();
    let cert = rcgen::CertificateParams::new(vec!["localhost".into()])
        .unwrap()
        .self_signed(&key)
        .unwrap();
    let acceptor = acceptor(
        vec![cert.der().to_vec().into()],
        key.serialize_der().try_into().unwrap(),
    )
    .unwrap();
    let listener = runtime
        .block_on(tokio::net::TcpListener::bind("127.0.0.1:0"))
        .unwrap();
    let target = format!("localhost:{}", listener.local_addr().unwrap().port());
    runtime.spawn(serve(
        listener,
        acceptor,
        |_: Request| async { Reply::gemtext("hello\n") },
        ServerConfig::default(),
        std::future::pending(),
    ));
    (format!("gemini://{target}/"), target)
}

#[test]
fn a_fetch_leaves_the_hosts_installed_store_in_place() {
    let runtime = Runtime::new().unwrap();
    let (url, target) = capsule(&runtime);
    let (other, _) = capsule(&runtime);
    let saved = Arc::new(InMemoryTofu::new());
    saved.pin(&target, OLD_PIN);
    errand::set_trust_store(saved);
    assert!(matches!(
        runtime.block_on(errand::fetch(&url)),
        Err(errand::Error::CertificateChanged { .. })
    ));

    assert!(RemoteFetcher::shared().fetch(&other).is_some());
    assert!(
        RemoteFetcher::shared().fetch(&url).is_none(),
        "the fetcher honours the saved pin too"
    );

    let after = runtime.block_on(errand::fetch(&url));
    assert!(
        matches!(after, Err(errand::Error::CertificateChanged { .. })),
        "the saved pin is still consulted: {after:?}"
    );
}

#[test]
fn a_fetcher_given_a_store_pins_there_and_refuses_a_changed_certificate() {
    let runtime = Runtime::new().unwrap();
    let (url, target) = capsule(&runtime);

    let fresh = Arc::new(InMemoryTofu::new());
    let fetcher =
        RemoteFetcher::new(ResourceFetchPolicy::default()).with_trust_store(fresh.clone());
    assert!(fetcher.fetch(&url).is_some());
    assert!(fresh.fingerprint(&target).is_some());

    let stale = Arc::new(InMemoryTofu::new());
    stale.pin(&target, OLD_PIN);
    let fetcher =
        RemoteFetcher::new(ResourceFetchPolicy::default()).with_trust_store(stale.clone());
    assert!(fetcher.fetch(&url).is_none());
    assert_eq!(stale.fingerprint(&target), Some(OLD_PIN));
}
