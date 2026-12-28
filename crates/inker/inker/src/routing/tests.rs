use super::*;

fn request(address: &str) -> EngineRouteRequest {
    EngineRouteRequest {
        workspace_id: WorkspaceRouteId::new("main"),
        view: None,
        node: None,
        address: address.to_string(),
        content_type: None,
        pinned_engine: None,
    }
}

fn request_with_content_type(address: &str, content_type: &str) -> EngineRouteRequest {
    EngineRouteRequest {
        workspace_id: WorkspaceRouteId::new("main"),
        view: None,
        node: None,
        address: address.to_string(),
        content_type: Some(content_type.to_string()),
        pinned_engine: None,
    }
}

#[test]
fn default_policy_routes_full_web_to_genet() {
    let decision = EngineRoutePolicy::default().route(&request("https://example.test"));

    assert_eq!(decision.engine_id, ENGINE_GENET_WEB);
    assert_eq!(
        decision.surface_contract.mode,
        SurfaceContractMode::CompositedTexture
    );
}

#[test]
fn default_policy_routes_gemini_to_gemtext() {
    let decision = EngineRoutePolicy::default().route(&request("gemini://example.test"));

    assert_eq!(decision.engine_id, ENGINE_NEMATIC_GEMTEXT);
}

#[test]
fn default_policy_routes_gopher_to_gopher_engine() {
    let decision = EngineRoutePolicy::default().route(&request("gopher://example.test"));

    assert_eq!(decision.engine_id, ENGINE_NEMATIC_GOPHER);
}

#[test]
fn default_policy_routes_finger_to_finger_engine() {
    let decision = EngineRoutePolicy::default().route(&request("finger://user@example.test"));

    assert_eq!(decision.engine_id, ENGINE_NEMATIC_FINGER);
}

#[test]
fn misfin_address_has_no_scheme_route_but_its_content_type_keeps_the_reader() {
    let policy = EngineRoutePolicy::default();

    let by_scheme = policy.route(&request("misfin://alice@example.test"));
    assert_eq!(by_scheme.engine_id, ENGINE_EXTERNAL_PROTOCOL);

    let by_content_type = policy.route(&request_with_content_type(
        "misfin://alice@example.test",
        "message/x-misfin",
    ));
    assert_eq!(by_content_type.engine_id, ENGINE_NEMATIC_MISFIN);
}

#[test]
fn default_policy_does_not_guess_unknown_protocols() {
    let decision = EngineRoutePolicy::default().route(&request("mailto:hello@example.test"));

    assert_eq!(decision.engine_id, ENGINE_EXTERNAL_PROTOCOL);
    assert_eq!(
        decision.surface_contract.mode,
        SurfaceContractMode::Headless
    );
}

#[test]
fn route_target_prefers_node_identity() {
    let mut request = request("https://example.test");
    request.node = Some(NodeKey::new(42));

    let decision = EngineRoutePolicy::default().route(&request);

    assert_eq!(decision.surface_contract.target.as_str(), "node:42");
}

#[test]
fn content_type_routes_markdown_regardless_of_scheme() {
    let policy = EngineRoutePolicy::default();

    let from_https = policy.route(&request_with_content_type(
        "https://example.test/post.md",
        "text/markdown",
    ));
    let from_file = policy.route(&request_with_content_type(
        "file:///home/user/notes.md",
        "text/markdown",
    ));

    assert_eq!(from_https.engine_id, ENGINE_NEMATIC_MARKDOWN);
    assert_eq!(from_file.engine_id, ENGINE_NEMATIC_MARKDOWN);
}

#[test]
fn content_type_wins_over_scheme_match() {
    let decision = EngineRoutePolicy::default().route(&request_with_content_type(
        "https://example.test/raw.txt",
        "text/plain",
    ));
    assert_eq!(decision.engine_id, ENGINE_NEMATIC_TEXT);
}

#[test]
fn content_type_with_parameters_still_matches() {
    let decision = EngineRoutePolicy::default().route(&request_with_content_type(
        "https://example.test/",
        "text/markdown; charset=utf-8",
    ));
    assert_eq!(decision.engine_id, ENGINE_NEMATIC_MARKDOWN);
}

#[test]
fn unknown_content_type_falls_back_to_scheme() {
    let decision = EngineRoutePolicy::default().route(&request_with_content_type(
        "https://example.test/",
        "application/x-unknown-format",
    ));
    assert_eq!(decision.engine_id, ENGINE_GENET_WEB);
}

#[test]
fn content_type_match_is_case_insensitive() {
    let decision = EngineRoutePolicy::default().route(&request_with_content_type(
        "https://example.test/",
        "TEXT/Gemini",
    ));
    assert_eq!(decision.engine_id, ENGINE_NEMATIC_GEMTEXT);
}

#[test]
fn route_filtered_skips_rules_whose_engine_is_unavailable() {
    let policy = EngineRoutePolicy::default();
    let decision = policy.route_filtered(&request("https://example.test"), |id| {
        id == ENGINE_NEMATIC_GEMTEXT
    });
    assert_eq!(decision.engine_id, ENGINE_EXTERNAL_PROTOCOL);
}

#[test]
fn route_filtered_uses_first_available_matching_rule() {
    let policy = EngineRoutePolicy::default();
    let decision = policy.route_filtered(&request("gemini://example.test"), |id| {
        id != ENGINE_NEMATIC_GEMTEXT
    });
    assert_eq!(decision.engine_id, ENGINE_EXTERNAL_PROTOCOL);
}

#[test]
fn route_filtered_lets_content_type_rule_fall_back_to_scheme() {
    let policy = EngineRoutePolicy::default();
    let decision = policy.route_filtered(
        &request_with_content_type("https://example.test/", "text/markdown"),
        |id| id != ENGINE_NEMATIC_MARKDOWN,
    );
    assert_eq!(decision.engine_id, ENGINE_GENET_WEB);
}

#[test]
fn explicit_reader_pin_selects_reader_for_html() {
    let policy = EngineRoutePolicy::default();
    let mut request = request_with_content_type("https://example.test/story", "text/html");
    request.pinned_engine = Some(ENGINE_GENET_READER.to_string());
    let decision = policy.route_filtered(&request, |engine| {
        matches!(engine, ENGINE_GENET_LIVERY | ENGINE_GENET_READER)
    });
    assert_eq!(decision.engine_id, ENGINE_GENET_READER);
}

#[test]
fn host_from_address_strips_scheme_userinfo_and_port() {
    assert_eq!(
        host_from_address("https://example.com/path"),
        Some("example.com")
    );
    assert_eq!(
        host_from_address("https://user:pass@example.com:8080/x"),
        Some("example.com")
    );
    assert_eq!(
        host_from_address("gemini://capsule.test/"),
        Some("capsule.test")
    );
    assert_eq!(host_from_address("mailto:foo@example.com"), None);
    assert_eq!(host_from_address("about:blank"), None);
}

#[test]
fn pinned_engine_wins_over_scheme_and_content_type() {
    let policy = EngineRoutePolicy::default();
    let mut req = request_with_content_type("https://example.test/", "text/markdown");
    req.pinned_engine = Some(ENGINE_NEMATIC_TEXT.to_string());

    let decision = policy.route(&req);
    assert_eq!(decision.engine_id, ENGINE_NEMATIC_TEXT);
}

#[test]
fn pinned_engine_skipped_when_not_available() {
    let policy = EngineRoutePolicy::default();
    let mut req = request("https://example.test/");
    req.pinned_engine = Some("not.registered".to_string());

    let decision = policy.route_filtered(&req, |id| id != "not.registered");
    assert_eq!(decision.engine_id, ENGINE_GENET_WEB);
}

#[test]
fn scrying_web_pin_wins_over_default_genet_routing() {
    let policy = EngineRoutePolicy::default();
    let mut req = request("https://example.test/");
    req.pinned_engine = Some(ENGINE_SCRYING_WEB.to_string());
    let decision = policy.route(&req);
    assert_eq!(decision.engine_id, ENGINE_SCRYING_WEB);
}

#[test]
fn per_host_override_wins_over_scheme_rule() {
    let mut policy = EngineRoutePolicy::default();
    policy.per_host_overrides.insert(
        "docs.example.com".to_string(),
        ENGINE_NEMATIC_MARKDOWN.to_string(),
    );

    let decision = policy.route(&request("https://docs.example.com/page"));
    assert_eq!(decision.engine_id, ENGINE_NEMATIC_MARKDOWN);

    let other = policy.route(&request("https://example.test/"));
    assert_eq!(other.engine_id, ENGINE_GENET_WEB);
}

#[test]
fn per_host_override_loses_to_content_type_rule() {
    let mut policy = EngineRoutePolicy::default();
    policy
        .per_host_overrides
        .insert("blog.test".to_string(), ENGINE_NEMATIC_TEXT.to_string());

    let decision = policy.route(&request_with_content_type(
        "https://blog.test/post",
        "text/markdown",
    ));
    assert_eq!(decision.engine_id, ENGINE_NEMATIC_MARKDOWN);
}

#[test]
fn per_host_override_skipped_when_engine_not_available() {
    let mut policy = EngineRoutePolicy::default();
    policy
        .per_host_overrides
        .insert("blog.test".to_string(), "not.registered".to_string());

    let decision =
        policy.route_filtered(&request("https://blog.test/"), |id| id != "not.registered");
    assert_eq!(decision.engine_id, ENGINE_GENET_WEB);
}

#[test]
fn per_host_override_match_is_case_insensitive() {
    let mut policy = EngineRoutePolicy::default();
    policy
        .per_host_overrides
        .insert("Blog.Test".to_string(), ENGINE_NEMATIC_TEXT.to_string());

    let decision = policy.route(&request("https://blog.test/post"));
    assert_eq!(decision.engine_id, ENGINE_NEMATIC_TEXT);
}

#[test]
fn genet_rungs_classify_and_round_trip() {
    assert_eq!(genet_rung(ENGINE_GENET_WEB), Some(GenetRung::Static));
    assert_eq!(genet_rung(ENGINE_GENET_LIVERY), Some(GenetRung::Static));
    assert_eq!(genet_rung(ENGINE_GENET_SCRIPTED), Some(GenetRung::Scripted));
    assert_eq!(
        genet_rung(ENGINE_GENET_SCRIPTED_NOVA),
        Some(GenetRung::Scripted)
    );
    for rung in GenetRung::ALL {
        assert_eq!(genet_rung(rung.engine_id()), Some(rung));
    }
    assert_eq!(genet_rung(ENGINE_SCRYING_WEB), None);
    assert_eq!(genet_rung(ENGINE_NEMATIC_GEMTEXT), None);
    assert!(is_genet_rung(ENGINE_GENET_WEB) && !is_genet_rung(ENGINE_SCRYING_WEB));
}

#[test]
fn registered_livery_pin_selects_the_alternate_static_rung() {
    let mut req = request("https://example.com/");
    req.pinned_engine = Some(ENGINE_GENET_LIVERY.to_string());

    let decision = EngineRoutePolicy::default().route_filtered(&req, |id| {
        matches!(id, ENGINE_GENET_WEB | ENGINE_GENET_LIVERY)
    });

    assert_eq!(decision.engine_id, ENGINE_GENET_LIVERY);
    assert_eq!(genet_rung(&decision.engine_id), Some(GenetRung::Static));
}

#[test]
fn genet_rungs_order_by_capability() {
    assert!(GenetRung::Static < GenetRung::Interactive);
    assert!(GenetRung::Interactive < GenetRung::Scripted);
    assert!(GenetRung::Scripted < GenetRung::FullWeb);
    assert_eq!(GenetRung::ALL[0], GenetRung::Static);
}

#[test]
fn unregistered_higher_rung_pin_falls_back_to_static() {
    let mut req = request("https://example.com/app");
    req.pinned_engine = Some(ENGINE_GENET_SCRIPTED.to_string());
    let decision = EngineRoutePolicy::default().route_filtered(&req, |id| id == ENGINE_GENET_WEB);
    assert_eq!(decision.engine_id, ENGINE_GENET_WEB);
}

#[test]
fn held_response_distinguishes_disabled_absent_unknown_and_boolean_only() {
    use ReaderAvailability::*;
    let policy = EngineRoutePolicy::default();
    let mut page = request_with_content_type("gemini://example.test/", "Text/Markdown; lang=en");
    for reason in [Absent, Disabled, Unavailable] {
        let route = policy.route_response(
            &page,
            |id| {
                assert_eq!(id, ENGINE_NEMATIC_MARKDOWN);
                reason
            },
            false,
        );
        assert_eq!(route.selected, None);
        assert_eq!(route.failure, Some(ReaderFailure::Unavailable));
        assert_eq!(
            route.skipped,
            [ReaderSkip {
                engine_id: ENGINE_NEMATIC_MARKDOWN.into(),
                rule: ReaderRule::ContentType,
                reason,
            }]
        );
    }
    let route = policy.route_response(&page, |_| false, false);
    assert_eq!(route.skipped[0].reason, Unavailable);
    let route = policy.route_response(&page, |_| true, false);
    assert_eq!(route.selected.unwrap().engine_id, ENGINE_NEMATIC_MARKDOWN);
    assert_eq!(route.rule, Some(ReaderRule::ContentType));
    assert!(route.skipped.is_empty());
    page.content_type = Some("application/x-unknown".into());
    let route = policy.route_response(&page, |_| true, false);
    assert_eq!(route.failure, Some(ReaderFailure::NoDeclaration));
    assert!(route.skipped.is_empty());
    assert!(route.selected.is_none());
    page.content_type = None;
    let route = policy.route_response(&page, |_| true, false);
    assert_eq!(route.selected.unwrap().engine_id, ENGINE_NEMATIC_GEMTEXT);
    assert_eq!(route.rule, Some(ReaderRule::Scheme));
}

#[test]
fn held_response_visits_each_engine_once_and_requires_an_explicit_fallback() {
    use ReaderAvailability::*;
    let mut policy = EngineRoutePolicy::default();
    let mut page = request_with_content_type("gemini://example.test/", "text/gemini");
    page.pinned_engine = Some("custom".into());
    policy
        .per_host_overrides
        .insert("example.test".into(), ENGINE_NEMATIC_GEMTEXT.into());
    let mut seen = vec![];
    let route = policy.route_response(
        &page,
        |id| {
            seen.push(id.to_owned());
            match id {
                "custom" => Absent,
                ENGINE_NEMATIC_GEMTEXT => Disabled,
                ENGINE_EXTERNAL_PROTOCOL => Available,
                _ => unreachable!(),
            }
        },
        true,
    );
    assert_eq!(
        seen,
        ["custom", ENGINE_NEMATIC_GEMTEXT, ENGINE_EXTERNAL_PROTOCOL]
    );
    assert_eq!(
        route.skipped,
        [
            ReaderSkip {
                engine_id: "custom".into(),
                rule: ReaderRule::Pin,
                reason: Absent
            },
            ReaderSkip {
                engine_id: ENGINE_NEMATIC_GEMTEXT.into(),
                rule: ReaderRule::ContentType,
                reason: Disabled
            }
        ]
    );
    assert_eq!(route.rule, Some(ReaderRule::Fallback));
    assert_eq!(route.selected.unwrap().engine_id, ENGINE_EXTERNAL_PROTOCOL);
    page.pinned_engine = Some(ENGINE_NEMATIC_GEMTEXT.into());
    let route = policy.route_response(
        &page,
        |id| {
            assert_eq!(id, ENGINE_NEMATIC_GEMTEXT);
            Available
        },
        true,
    );
    assert_eq!(route.rule, Some(ReaderRule::Pin));
    page.content_type = Some("text/markdown".into());
    let route = policy.route_response(&page, |_| Available, false);
    assert_eq!(route.skipped[0].reason, Incompatible);
    assert_eq!(route.selected.unwrap().engine_id, ENGINE_NEMATIC_MARKDOWN);
}

#[test]
fn held_response_checks_host_before_scheme_and_stops_at_winner() {
    let mut policy = EngineRoutePolicy::default();
    policy
        .per_host_overrides
        .insert("example.test".into(), "custom".into());
    let page = request("gemini://example.test/");
    let route = policy.route_response(
        &page,
        |id| {
            assert_eq!(id, "custom");
            true
        },
        true,
    );
    assert_eq!(route.rule, Some(ReaderRule::Host));
    assert!(route.failure.is_none());
}
