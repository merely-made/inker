use crate::traversal::{
    ContentObservation, ContentRef, GoalDecision, TraversalCandidate, TraversalGoal,
    TraversalPolicy, TraversalReport, TraversalStop, run_traversal,
};
use eidetic::models::recall::{RecallSourceId, RecallSourceKind, RetainedSourceText};
use eidetic_search::goal::{CandidateLabel, GoalAssessor, GoalRecord, GoalSettings, GoalVerdict};
use eidetic_search::goal_model::ModelGoalRecord;
use serde::{Deserialize, Serialize};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;

mod goal;
pub use goal::{RetainedGoal, SelectionTrace};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RetainedLink {
    pub source: RecallSourceId,
    pub version: Option<String>,
    pub label: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RetainedObservation {
    pub text: RetainedSourceText,
    pub links: Vec<RetainedLink>,
}

pub trait RetainedProvider {
    fn retained(
        &mut self,
        source: &RecallSourceId,
        version: Option<&str>,
    ) -> Option<RetainedObservation>;
}

impl<F> RetainedProvider for F
where
    F: FnMut(&RecallSourceId, Option<&str>) -> Option<RetainedObservation>,
{
    fn retained(
        &mut self,
        source: &RecallSourceId,
        version: Option<&str>,
    ) -> Option<RetainedObservation> {
        self(source, version)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RetainedSeed {
    pub source: RecallSourceId,
    pub version: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RetainedLimits {
    pub max_requests: usize,
    pub max_bytes: usize,
}

impl Default for RetainedLimits {
    fn default() -> Self {
        Self {
            max_requests: 50,
            max_bytes: 4 * 1024 * 1024,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RetainedFailure {
    Missing,
    VersionMismatch { requested: String, retained: String },
    SourceMismatch,
    Oversized,
    ByteBudget { needed: usize, remaining: usize },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RetainedStop {
    Exhausted,
    NodeBudget,
    RequestBudget,
    ByteBudget,
    Cancelled,
    GoalSatisfied,
    SelectionStopped,
    InvalidSelection,
}

impl From<TraversalStop> for RetainedStop {
    fn from(stop: TraversalStop) -> Self {
        match stop {
            TraversalStop::Exhausted => Self::Exhausted,
            TraversalStop::NodeBudget => Self::NodeBudget,
            TraversalStop::Cancelled => Self::Cancelled,
            TraversalStop::GoalSatisfied => Self::GoalSatisfied,
            TraversalStop::SelectionStopped => Self::SelectionStopped,
            TraversalStop::InvalidSelection => Self::InvalidSelection,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct RetainedTraversalReport {
    pub traversal: TraversalReport<RetainedSourceText, RetainedFailure>,
    pub goal: GoalRecord,
    pub model: Option<ModelGoalRecord>,
    pub selections: Vec<SelectionTrace>,
    pub stop: RetainedStop,
    pub requests: usize,
    pub bytes: usize,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct OmissionCounts {
    pub depth: usize,
    pub fanout: usize,
    pub pending: usize,
    pub duplicates: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct VisitReceipt {
    pub source: RecallSourceId,
    pub requested_version: Option<String>,
    pub retained_version: String,
    pub text_hash: eidetic::Hash,
    pub bytes: usize,
    pub depth: u32,
    pub verdict: GoalVerdict,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FailureReceipt {
    pub source: RecallSourceId,
    pub requested_version: Option<String>,
    pub depth: u32,
    pub failure: RetainedFailure,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RetainedTraversalReceipt {
    pub stop: RetainedStop,
    pub requests: usize,
    pub bytes: usize,
    pub visits: Vec<VisitReceipt>,
    pub failures: Vec<FailureReceipt>,
    pub omissions: OmissionCounts,
    pub goal: GoalRecord,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<ModelGoalRecord>,
}

impl RetainedTraversalReport {
    pub fn receipt(&self) -> RetainedTraversalReceipt {
        let source_of = |reference: &ContentRef| {
            recall_source(reference).unwrap_or_else(|| undecodable(reference))
        };
        let omissions = self.traversal.omissions;
        RetainedTraversalReceipt {
            stop: self.stop,
            requests: self.requests,
            bytes: self.bytes,
            visits: self
                .traversal
                .visits
                .iter()
                .map(|visit| {
                    let text = &visit.observation.content;
                    VisitReceipt {
                        source: source_of(&visit.candidate.reference),
                        requested_version: visit.candidate.reference.version.clone(),
                        retained_version: text.version.clone(),
                        text_hash: eidetic::Hash::of(text.text.as_bytes()),
                        bytes: retained_bytes(text),
                        depth: visit.candidate.depth,
                        verdict: verdict_of(visit.goal),
                    }
                })
                .collect(),
            failures: self
                .traversal
                .failures
                .iter()
                .map(|failure| FailureReceipt {
                    source: source_of(&failure.candidate.reference),
                    requested_version: failure.candidate.reference.version.clone(),
                    depth: failure.candidate.depth,
                    failure: failure.error.clone(),
                })
                .collect(),
            omissions: OmissionCounts {
                depth: omissions.depth,
                fanout: omissions.fanout,
                pending: omissions.pending,
                duplicates: omissions.duplicates,
            },
            goal: self.goal.clone(),
            model: self.model.clone(),
        }
    }
}

pub fn content_ref(source: &RecallSourceId, version: Option<&str>) -> ContentRef {
    let kind = serde_json::to_value(&source.kind).unwrap_or(serde_json::Value::Null);
    ContentRef {
        source_id: serde_json::json!([kind, source.owner]).to_string(),
        node_id: serde_json::json!([source.source, source.node]).to_string(),
        version: version.map(str::to_owned),
    }
}

pub fn recall_source(reference: &ContentRef) -> Option<RecallSourceId> {
    let (kind, owner): (RecallSourceKind, Option<String>) =
        serde_json::from_str(&reference.source_id).ok()?;
    let (source, node): (String, Option<String>) = serde_json::from_str(&reference.node_id).ok()?;
    Some(RecallSourceId {
        kind,
        owner,
        source,
        node,
    })
}

fn undecodable(reference: &ContentRef) -> RecallSourceId {
    RecallSourceId {
        kind: RecallSourceKind::Fleece,
        owner: Some(reference.source_id.clone()),
        source: reference.node_id.clone(),
        node: None,
    }
}

fn retained_bytes(text: &RetainedSourceText) -> usize {
    text.text.len() + text.title.as_ref().map_or(0, String::len)
}

fn verdict_of(decision: GoalDecision) -> GoalVerdict {
    match decision {
        GoalDecision::Continue => GoalVerdict::Continue,
        GoalDecision::Match => GoalVerdict::Match,
        GoalDecision::Satisfied => GoalVerdict::Satisfied,
    }
}

fn decision_of(verdict: GoalVerdict) -> GoalDecision {
    match verdict {
        GoalVerdict::Continue => GoalDecision::Continue,
        GoalVerdict::Match => GoalDecision::Match,
        GoalVerdict::Satisfied => GoalDecision::Satisfied,
    }
}

struct Run<'a, P, G> {
    provider: RefCell<&'a mut P>,
    assessor: RefCell<G>,
    trace: RefCell<Vec<SelectionTrace>>,
    labels: RefCell<HashMap<ContentRef, String>>,
    limits: RetainedLimits,
    max_text_chars: usize,
    requests: Cell<usize>,
    bytes: Cell<usize>,
    just_observed: Cell<bool>,
    refused_for_bytes: Cell<bool>,
    cause: Cell<Option<RetainedStop>>,
}

impl<P: RetainedProvider, G: RetainedGoal> Run<'_, P, G> {
    fn observe(
        &self,
        reference: &ContentRef,
    ) -> Result<ContentObservation<RetainedSourceText>, RetainedFailure> {
        self.requests.set(self.requests.get() + 1);
        self.just_observed.set(true);
        let source = recall_source(reference).ok_or(RetainedFailure::Missing)?;
        let found = self
            .provider
            .borrow_mut()
            .retained(&source, reference.version.as_deref())
            .ok_or(RetainedFailure::Missing)?;
        let text = found.text;
        if text.source != source {
            return Err(RetainedFailure::SourceMismatch);
        }
        if let Some(requested) = &reference.version
            && *requested != text.version
        {
            return Err(RetainedFailure::VersionMismatch {
                requested: requested.clone(),
                retained: text.version.clone(),
            });
        }
        let chars =
            text.text.chars().count() + text.title.as_ref().map_or(0, |t| t.chars().count());
        if chars > self.max_text_chars {
            return Err(RetainedFailure::Oversized);
        }
        let needed = retained_bytes(&text);
        let remaining = self.limits.max_bytes.saturating_sub(self.bytes.get());
        if needed > remaining {
            self.refused_for_bytes.set(true);
            return Err(RetainedFailure::ByteBudget { needed, remaining });
        }
        self.bytes.set(self.bytes.get() + needed);
        let mut links = Vec::with_capacity(found.links.len());
        for link in found.links {
            let target = content_ref(&link.source, link.version.as_deref());
            if let Some(label) = link.label {
                self.labels
                    .borrow_mut()
                    .entry(target.clone())
                    .or_insert(label);
            }
            links.push(target);
        }
        Ok(ContentObservation {
            observation_id: format!("retained:{}", eidetic::Hash::of(text.text.as_bytes())),
            content: text,
            links,
        })
    }

    fn select(&self, candidates: &[TraversalCandidate]) -> Option<usize> {
        let labels = self.labels.borrow();
        let labelled: Vec<CandidateLabel> = candidates
            .iter()
            .map(|candidate| CandidateLabel {
                source: recall_source(&candidate.reference)
                    .unwrap_or_else(|| undecodable(&candidate.reference)),
                label: labels.get(&candidate.reference).cloned(),
            })
            .collect();
        let chosen = self.assessor.borrow_mut().select(&labelled)?;
        self.trace.borrow_mut().push(SelectionTrace {
            candidates: labelled.into_iter().map(|c| c.source).collect(),
            chosen,
        });
        Some(chosen)
    }

    fn assess(&self, observation: &ContentObservation<RetainedSourceText>) -> GoalDecision {
        self.assessor
            .borrow_mut()
            .assess(&observation.content)
            .map_or(GoalDecision::Continue, decision_of)
    }

    fn should_stop(&self, host_cancelled: bool) -> bool {
        let after_lookup = self.just_observed.replace(false);
        let hit = if host_cancelled {
            Some(RetainedStop::Cancelled)
        } else if self.refused_for_bytes.get() {
            Some(RetainedStop::ByteBudget)
        } else if after_lookup {
            None
        } else if self.requests.get() >= self.limits.max_requests {
            Some(RetainedStop::RequestBudget)
        } else if self.bytes.get() >= self.limits.max_bytes {
            Some(RetainedStop::ByteBudget)
        } else {
            None
        };
        if hit.is_some() {
            self.cause.set(hit);
        }
        hit.is_some()
    }
}

pub fn run_retained_traversal(
    provider: &mut impl RetainedProvider,
    seeds: impl IntoIterator<Item = RetainedSeed>,
    goal: &str,
    settings: GoalSettings,
    policy: TraversalPolicy,
    limits: RetainedLimits,
    cancelled: impl FnMut() -> bool,
) -> Result<RetainedTraversalReport, String> {
    let assessor = GoalAssessor::new(goal, settings)?;
    Ok(run_retained_traversal_with(provider, seeds, goal, assessor, policy, limits, cancelled).0)
}

pub fn run_retained_traversal_with<G: RetainedGoal>(
    provider: &mut impl RetainedProvider,
    seeds: impl IntoIterator<Item = RetainedSeed>,
    goal: &str,
    assessor: G,
    policy: TraversalPolicy,
    limits: RetainedLimits,
    mut cancelled: impl FnMut() -> bool,
) -> (RetainedTraversalReport, G) {
    let run = Run {
        max_text_chars: assessor.max_text_chars(),
        assessor: RefCell::new(assessor),
        trace: RefCell::new(Vec::new()),
        provider: RefCell::new(provider),
        labels: RefCell::new(HashMap::new()),
        limits,
        requests: Cell::new(0),
        bytes: Cell::new(0),
        just_observed: Cell::new(false),
        refused_for_bytes: Cell::new(false),
        cause: Cell::new(None),
    };
    let goal_text = TraversalGoal {
        query: goal.to_owned(),
    };
    let traversal = run_traversal(
        seeds
            .into_iter()
            .map(|seed| content_ref(&seed.source, seed.version.as_deref())),
        &goal_text,
        policy,
        |reference| run.observe(reference),
        |_, candidates| run.select(candidates),
        |_, observation| run.assess(observation),
        || run.should_stop(cancelled()),
    );
    let stop = match traversal.stop {
        TraversalStop::Cancelled => run.cause.get().unwrap_or(RetainedStop::Cancelled),
        other => other.into(),
    };
    let (requests, bytes) = (run.requests.get(), run.bytes.get());
    let selections = run.trace.into_inner();
    let assessor = run.assessor.into_inner();
    let report = RetainedTraversalReport {
        traversal,
        goal: assessor.record(),
        model: assessor.model_record(),
        selections,
        stop,
        requests,
        bytes,
    };
    (report, assessor)
}

#[cfg(test)]
mod tests;
