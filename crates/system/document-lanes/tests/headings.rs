#![cfg(feature = "gemtext")]

use document_session_api::{
    ContentReport, Coverage, DocumentIssue, DocumentSession, Heading, Inspection, InspectionField,
    InspectionLimit, SessionClick, SessionLink, SessionScrollKey,
};
use inker::{EngineInput, cue::SessionSurface, webcue::*};
use netrender::Scene;
use std::time::Duration;

use mere_document_lanes::{SmolwebDocument, SmolwebDocumentSession, SmolwebTheme};

const ADDRESS: &str = "gemini://held.test/start";
const SOURCE: &str = "# Start\n## Notes\n## Notes\n=> gemini://held.test/next Next\n";

fn input(body: &str) -> EngineInput {
    EngineInput::new(ADDRESS, body).with_content_type("text/gemini")
}

fn reader(body: &str) -> SmolwebDocumentSession {
    #[cfg(feature = "smolweb")]
    let document = SmolwebDocument::parse_input(&input(body), SmolwebTheme::Plain);
    #[cfg(not(feature = "smolweb"))]
    let document = SmolwebDocument::parse_selected(
        inker::routing::ENGINE_NEMATIC_GEMTEXT,
        &input(body),
        SmolwebTheme::Plain,
        Default::default(),
    )
    .unwrap();
    SmolwebDocumentSession::new(document, (320, 200))
}

fn replace_body(session: &mut SmolwebDocumentSession, body: &str) {
    #[cfg(feature = "smolweb")]
    session.replace_body(ADDRESS, body);
    #[cfg(not(feature = "smolweb"))]
    session
        .document_mut()
        .replace_selected(inker::routing::ENGINE_NEMATIC_GEMTEXT, &input(body))
        .unwrap();
}

#[test]
fn report_keeps_heading_order_title_and_links_before_layout() {
    let report = reader(SOURCE).inspect().unwrap();
    assert_eq!(report.title.as_deref(), Some("Start"));
    assert_eq!(report.links, ["gemini://held.test/next"]);
    assert_eq!(report.headings, ["Start", "Notes", "Notes"]);
}

const FIELD: InspectionField = InspectionField::Headings;

fn surface<F: 'static>(session: impl DocumentSession<F>) -> SessionSurface<F> {
    SessionSurface::new(
        Box::new(session),
        Scope {
            owner: 7,
            generation: 2,
        },
        "reader".into(),
        ADDRESS.into(),
        Viewport {
            width: 320,
            height: 200,
            scale: 1.0,
        },
        true,
    )
    .unwrap()
}

fn read(surface: &mut dyn Surface, id: u64) -> Result<Inspection> {
    let key = surface.request(RequestId(id), Command::Inspect(FIELD))?;
    surface.advance(Duration::ZERO).unwrap();
    let mut completion = None;
    while let Some(envelope) = surface.poll_event() {
        assert_eq!(envelope.scope, key.scope);
        if let Event::Completed { request, result } = envelope.event {
            assert_eq!(request, key);
            assert!(completion.is_none());
            completion = Some(result.map(|reply| {
                let Reply::Inspection(answer) = reply else {
                    panic!("wrong reply")
                };
                answer
            }));
        }
    }
    completion.expect("missing inspection completion")
}

fn check<F: 'static>(session: impl DocumentSession<F>, coverage: Coverage<Vec<Heading>>) {
    let revision = session.content_revision().unwrap();
    let answer = Inspection::Headings { revision, coverage };
    assert_eq!(session.inspect_field(FIELD, revision), Ok(answer.clone()));
    let mut receiver = surface(session);
    assert!(receiver.capabilities().feature(Feature::Inspect).permits());
    assert_eq!(read(&mut receiver, 1), Ok(answer));
}

fn heading(level: u8, text: &str) -> Heading {
    Heading {
        level,
        text: text.into(),
    }
}

#[test]
fn direct_and_queued_reads_distinguish_empty_partial_and_omitted() {
    check(
        reader(SOURCE),
        Coverage::Complete(vec![
            heading(1, "Start"),
            heading(2, "Notes"),
            heading(2, "Notes"),
        ]),
    );
    check(
        reader("A paragraph\n```\n# Example\n```\n"),
        Coverage::Complete(vec![]),
    );
    let mut prefix = reader("# Start\n");
    prefix.document_mut().set_source_complete(false);
    check(
        prefix.new_appearance((100, 100)),
        Coverage::Partial(vec![heading(1, "Start")], InspectionLimit::IncompleteSource),
    );
    replace_body(&mut prefix, SOURCE);
    check(
        prefix,
        Coverage::Complete(vec![
            heading(1, "Start"),
            heading(2, "Notes"),
            heading(2, "Notes"),
        ]),
    );
    let limited = Limited(Some(4));
    assert_eq!(limited.inspect().unwrap().links.len(), 1);
    check(
        limited,
        Coverage::Unavailable(InspectionLimit::FieldNotExposed),
    );
}

#[test]
fn unsupported_binding_refuses_before_acceptance() {
    let mut receiver = surface(Limited(None));
    let reason = receiver
        .capabilities()
        .require(Feature::Inspect)
        .unwrap_err();
    assert!(matches!(reason, Error::Unsupported(_)));
    assert_eq!(
        receiver.request(RequestId(1), Command::Inspect(FIELD)),
        Err(reason)
    );
    receiver.advance(Duration::ZERO).unwrap();
    assert!(receiver.poll_event().is_none());
    receiver.request(RequestId(1), Command::Reload).unwrap();
}

#[test]
fn only_content_changes_advance_the_revision() {
    let mut session = reader(SOURCE);
    let first = session.content_revision().unwrap();
    session.try_frame(160, 100).unwrap();
    session.try_frame(320, 200).unwrap();
    assert!(session.document_mut().set_theme(SmolwebTheme::Dark));
    assert_eq!(session.content_revision(), Some(first));
    replace_body(&mut session, "# Body\n");
    let second = session.content_revision().unwrap();
    #[cfg(feature = "smolweb")]
    session.replace_input(&input("# Input\n"));
    #[cfg(not(feature = "smolweb"))]
    replace_body(&mut session, "# Input\n");
    let third = session.content_revision().unwrap();
    session.replace_document(reader("# Document\n").document().document().clone());
    let fourth = session.content_revision().unwrap();
    assert!(first < second && second < third && third < fourth);
    assert_eq!(
        session.inspect_field(FIELD, third),
        Err(DocumentIssue::ContentChanged)
    );
    check(session, Coverage::Complete(vec![heading(1, "Document")]));
}

fn replace(receiver: &mut SessionSurface<Scene>, body: &str) -> u64 {
    let session = receiver
        .as_mut()
        .as_any()
        .downcast_mut::<SmolwebDocumentSession>()
        .unwrap();
    replace_body(session, body);
    session.content_revision().unwrap()
}

#[test]
fn replacement_precedes_stale_completion_and_expires_an_already_queued_reply() {
    let mut receiver = surface(reader(SOURCE));
    let old = receiver
        .request(RequestId(1), Command::Inspect(FIELD))
        .unwrap();
    let current = replace(&mut receiver, "# New\n");
    receiver.advance(Duration::ZERO).unwrap();
    assert!(
        matches!(receiver.poll_event().unwrap().event, Event::ContentRevision(r) if r==current)
    );
    assert!(
        matches!(receiver.poll_event().unwrap().event, Event::Completed {
        request, result:Err(Error::Document(DocumentIssue::ContentChanged))
    } if request==old)
    );
    assert!(receiver.poll_event().is_none());
    let expected = Inspection::Headings {
        revision: current,
        coverage: Coverage::Complete(vec![heading(1, "New")]),
    };
    assert_eq!(read(&mut receiver, 2), Ok(expected.clone()));

    let accepted = receiver
        .request(RequestId(3), Command::Inspect(FIELD))
        .unwrap();
    receiver.advance(Duration::ZERO).unwrap();
    let newest = replace(&mut receiver, "# Later\n");
    let Event::Completed {
        request,
        result: Ok(Reply::Inspection(late)),
    } = receiver.poll_event().unwrap().event
    else {
        panic!()
    };
    assert_eq!(request, accepted);
    assert_eq!(late, expected);
    let Event::ContentRevision(active) = receiver.poll_event().unwrap().event else {
        panic!()
    };
    assert_eq!(active, newest);
    assert!(Some(late).filter(|r| r.revision() == active).is_none());
    assert!(receiver.poll_event().is_none());
    assert_eq!(
        read(&mut receiver, 4),
        Ok(Inspection::Headings {
            revision: newest,
            coverage: Coverage::Complete(vec![heading(1, "Later")])
        })
    );
}

struct Limited(Option<u64>);
impl DocumentSession<()> for Limited {
    fn content_revision(&self) -> Option<u64> {
        self.0
    }
    fn inspect(&self) -> Option<ContentReport> {
        Some(ContentReport {
            title: Some("Only a title".into()),
            links: vec![ADDRESS.into()],
            ..Default::default()
        })
    }
    fn frame(&mut self, _: u32, _: u32) {}
    fn scroll_by(&mut self, _: f32, _: f32) -> bool {
        false
    }
    fn scroll_for_key(&mut self, _: SessionScrollKey) -> bool {
        false
    }
    fn click_at(&mut self, _: f32, _: f32) -> SessionClick {
        unreachable!()
    }
    fn links(&self) -> Vec<SessionLink> {
        vec![]
    }
    fn as_any_ref(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

#[test]
fn reading_preserves_the_live_semantic_publication() {
    use document_session_api::{DocumentA11yAction, DocumentA11yRole};
    let mut receiver = surface(reader(SOURCE));
    receiver
        .set_viewport(Viewport {
            width: 640,
            height: 640,
            scale: 1.0,
        })
        .unwrap();
    receiver.try_frame(640, 640).unwrap();
    receiver
        .request(RequestId(1), Command::SetSemantics(true))
        .unwrap();
    receiver.advance(Duration::ZERO).unwrap();
    let mut click = None;
    while let Some(envelope) = receiver.poll_event() {
        if let Event::Semantics {
            publication,
            payload: SemanticPayload::Snapshot(tree),
        } = envelope.event
        {
            let node = tree
                .nodes()
                .iter()
                .find(|node| {
                    node.role == DocumentA11yRole::Link
                        && node.actions.contains(&DocumentA11yAction::Click)
                })
                .expect("Gemtext link");
            receiver
                .as_ref()
                .resolve_click(tree.revision(), node.id)
                .expect("link has a visible hit point before inspection");
            click = Some(SemanticAction::Document {
                publication,
                action: DocumentA11yActionRequest {
                    revision: tree.revision(),
                    target: node.id,
                    action: DocumentA11yAction::Click,
                    data: None,
                },
            });
        }
    }
    read(&mut receiver, 2).unwrap();
    receiver.semantic_action(click.unwrap()).unwrap();
    let destinations: Vec<_> = std::iter::from_fn(|| receiver.poll_event())
        .filter_map(|e| match e.event {
            Event::NavigationRequested { address } => Some(address),
            _ => None,
        })
        .collect();
    assert_eq!(destinations, ["gemini://held.test/next"]);
}

#[test]
fn finishing_a_prefix_expires_a_queued_read_even_when_text_is_unchanged() {
    let mut session = reader("# Start\n");
    session.document_mut().set_source_complete(false);
    let prefix = session.content_revision().unwrap();
    let mut receiver = surface(session);
    assert_eq!(
        read(&mut receiver, 1),
        Ok(Inspection::Headings {
            revision: prefix,
            coverage: Coverage::Partial(
                vec![heading(1, "Start")],
                InspectionLimit::IncompleteSource
            ),
        })
    );
    let key = receiver
        .request(RequestId(2), Command::Inspect(FIELD))
        .unwrap();
    let doc = receiver
        .as_mut()
        .as_any()
        .downcast_mut::<SmolwebDocumentSession>()
        .unwrap()
        .document_mut();
    doc.set_source_complete(true);
    let complete = doc.content_revision();
    assert!(complete > prefix);
    receiver.advance(Duration::ZERO).unwrap();
    assert!(
        matches!(receiver.poll_event().unwrap().event, Event::ContentRevision(r) if r == complete)
    );
    assert!(
        matches!(receiver.poll_event().unwrap().event, Event::Completed {
        request, result:Err(Error::Document(DocumentIssue::ContentChanged))
    } if request==key)
    );
    assert!(receiver.poll_event().is_none());
    assert_eq!(
        read(&mut receiver, 3),
        Ok(Inspection::Headings {
            revision: complete,
            coverage: Coverage::Complete(vec![heading(1, "Start")])
        })
    );
}
