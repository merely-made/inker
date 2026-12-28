//! A host has admitted and fetched a response. Keep declarations independent
//! of live engines so a missing reader can be reported without guessing why.
use super::*;
use std::collections::HashSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReaderAvailability {
    Available,
    Disabled,
    Absent,
    /// Only a yes/no availability check was supplied.
    Unavailable,
    /// A pin or override is live but does not declare this media type.
    Incompatible,
}

impl From<bool> for ReaderAvailability {
    fn from(available: bool) -> Self {
        if available {
            Self::Available
        } else {
            Self::Unavailable
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReaderRule {
    Pin,
    ContentType,
    Host,
    Scheme,
    Fallback,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReaderSkip {
    pub engine_id: String,
    pub rule: ReaderRule,
    pub reason: ReaderAvailability,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReaderFailure {
    NoDeclaration,
    Unavailable,
    RetiredFormat,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReaderRoute {
    pub selected: Option<EngineRouteDecision>,
    pub rule: Option<ReaderRule>,
    pub skipped: Vec<ReaderSkip>,
    pub failure: Option<ReaderFailure>,
}

impl EngineRoutePolicy {
    /// Select a reader for a held response. A supplied media type requires
    /// a matching declaration even for pins. A scheme supplies a default
    /// only when the type was omitted. An external offer is never launched.
    pub fn route_response<A: Into<ReaderAvailability>>(
        &self,
        request: &EngineRouteRequest,
        mut availability: impl FnMut(&str) -> A,
        offer_fallback: bool,
    ) -> ReaderRoute {
        let media = request
            .content_type
            .as_deref()
            .filter(|t| !t.trim().is_empty());
        let scheme = address_scheme(&request.address);
        let mut route = ReaderRoute {
            selected: None,
            rule: None,
            skipped: Vec::new(),
            failure: None,
        };
        if crate::engine::is_retired_knot_format(&request.address, media) {
            route.failure = Some(ReaderFailure::RetiredFormat);
            return route;
        }

        let default_mode = SurfaceContractMode::CompositedTexture;
        let pin = request
            .pinned_engine
            .as_deref()
            .map(|id| (id, ReaderRule::Pin, default_mode));
        let by_type = self
            .rules
            .iter()
            .filter(|rule| media.is_some_and(|t| rule.matches_content_type(t)))
            .map(|rule| (rule.engine_id.as_str(), ReaderRule::ContentType, rule.mode));
        let by_host = host_from_address(&request.address).and_then(|host| {
            self.per_host_overrides
                .iter()
                .find(|(domain, _)| domain.eq_ignore_ascii_case(host))
                .map(|(_, id)| (id.as_str(), ReaderRule::Host, default_mode))
        });
        let by_scheme = self
            .rules
            .iter()
            .filter(|rule| media.is_none() && scheme.is_some_and(|s| rule.matches_scheme(s)))
            .map(|rule| (rule.engine_id.as_str(), ReaderRule::Scheme, rule.mode));
        let fallback = offer_fallback.then_some((
            self.fallback.engine_id.as_str(),
            ReaderRule::Fallback,
            self.fallback.mode,
        ));

        let mut seen = HashSet::new();
        let mut matched = false;
        for (id, rule, mode) in pin
            .into_iter()
            .chain(by_type)
            .chain(by_host)
            .chain(by_scheme)
            .chain(fallback)
        {
            if !seen.insert(id) || (id == ENGINE_EXTERNAL_PROTOCOL && !offer_fallback) {
                continue;
            }
            let external = id == ENGINE_EXTERNAL_PROTOCOL;
            let compatible = external
                || media.is_none_or(|t| {
                    self.rules
                        .iter()
                        .any(|r| r.engine_id == id && r.matches_content_type(t))
                        || (rule == ReaderRule::Fallback && self.fallback.matches_content_type(t))
                });
            matched |= compatible && !external;
            let mut reason = availability(id).into();
            if reason == ReaderAvailability::Available {
                if compatible {
                    route.selected = Some(EngineRouteDecision {
                        engine_id: id.into(),
                        surface_contract: SurfaceContract {
                            target: surface_target_for_request(request, scheme),
                            mode,
                        },
                    });
                    route.rule = Some(rule);
                    return route;
                }
                reason = ReaderAvailability::Incompatible;
            }
            route.skipped.push(ReaderSkip {
                engine_id: id.into(),
                rule,
                reason,
            });
        }
        route.failure = Some(if matched {
            ReaderFailure::Unavailable
        } else {
            ReaderFailure::NoDeclaration
        });
        route
    }
}
