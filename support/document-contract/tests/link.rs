#![cfg(not(target_arch = "wasm32"))]

use document_session_api::{
    DocumentA11yAction, DocumentA11yRole, SessionEffect, SessionEngine, SessionSpawnRequest,
};
use genet_cue::{GenetSurface, HeldResources};
use genet_documents::LiverySessionEngine;
use inker::cue::SessionSurface;
use std::{sync::Arc, time::Duration};
use webcue::*;

const START: &str = "https://held.test/start";
const HTML: &str = r#"<a href="/next">Next</a>"#;
const NEXT: &str = "https://held.test/next";

fn activate(surface: &mut dyn Surface) -> Vec<SessionInputResult> {
    surface
        .request(RequestId(1), Command::SetSemantics(true))
        .unwrap();
    surface.advance(Duration::ZERO).unwrap();
    let (publication, tree) = std::iter::from_fn(|| surface.poll_event())
        .find_map(|envelope| match envelope.event {
            Event::Semantics {
                publication,
                payload: SemanticPayload::Snapshot(tree),
            } => Some((publication, tree)),
            _ => None,
        })
        .expect("semantic projection");
    while surface.poll_event().is_some() {}
    let link = tree
        .nodes()
        .iter()
        .find(|node| node.role == DocumentA11yRole::Link && node.name.as_deref() == Some("Next"))
        .expect("named link");
    assert!(link.actions.contains(&DocumentA11yAction::Click));
    let click = SemanticAction::Document {
        publication,
        action: DocumentA11yActionRequest {
            revision: tree.revision(),
            target: link.id,
            action: DocumentA11yAction::Click,
            data: None,
        },
    };
    surface.semantic_action(click.clone()).unwrap();
    let mut policy_decisions = vec![];
    let mut inputs = vec![];
    let mut retired = false;
    while let Some(envelope) = surface.poll_event() {
        match envelope.event {
            Event::SemanticsRetired(key) => {
                assert_eq!(key, publication);
                assert!(!retired);
                retired = true;
            },
            Event::DocumentInput(result) => {
                assert!(retired);
                inputs.push(result);
            },
            Event::NavigationRequested { address } => {
                assert_eq!(inputs.len(), 2);
                policy_decisions.push(address);
            },
            Event::Completed { .. } | Event::FormSubmitted(_) => panic!("unexpected action effect"),
            _ => {},
        }
    }
    assert_eq!(inputs.len(), 2);
    assert_eq!(inputs[0].effect, SessionEffect::Handled);
    assert_eq!(inputs[0].capture, Some(true));
    assert_eq!(inputs[1].effect, SessionEffect::Navigate(NEXT.into()));
    assert_eq!(inputs[1].capture, Some(false));
    assert_eq!(policy_decisions, [NEXT]);
    assert_eq!(surface.semantic_action(click), Err(Error::Stale));
    assert!(surface.poll_event().is_none());
    inputs
}

#[test]
#[ignore = "requires a native wgpu adapter"]
fn retained_link_matches_across_receivers() {
    let viewport = Viewport {
        width: 320,
        height: 200,
        scale: 1.0,
    };
    let scope = Scope {
        owner: 1,
        generation: 1,
    };
    let core = Arc::new(
        genet_render_host::RenderCore::boot(netrender::NetrenderOptions {
            tile_cache_size: Some(32),
            enable_vello: true,
            ..Default::default()
        })
        .unwrap(),
    );
    let mut genet = GenetSurface::new(
        scope,
        viewport,
        START.into(),
        HTML.into(),
        HeldResources::default(),
        core,
    )
    .unwrap();

    let session = LiverySessionEngine::new(HeldResources::default())
        .spawn(
            &SessionSpawnRequest::new(START)
                .with_body(HTML)
                .with_content_type("text/html")
                .with_viewport(viewport.width, viewport.height),
        )
        .unwrap();
    let mut inker = SessionSurface::new(
        session,
        Scope { owner: 2, ..scope },
        "livery".into(),
        START.into(),
        viewport,
        true,
    )
    .unwrap();
    inker.try_frame(viewport.width, viewport.height).unwrap();
    assert_eq!(activate(&mut genet), activate(&mut inker));
}
