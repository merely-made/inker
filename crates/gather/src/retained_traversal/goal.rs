use eidetic::models::recall::{RecallSourceId, RetainedSourceText};
use eidetic_search::goal::{CandidateLabel, GoalAssessor, GoalRecord, GoalVerdict};
use eidetic_search::goal_model::{GoalEmbedder, ModelGoalAssessor, ModelGoalRecord};
use serde::{Deserialize, Serialize};

pub trait RetainedGoal {
    fn max_text_chars(&self) -> usize;
    fn select(&mut self, candidates: &[CandidateLabel]) -> Option<usize>;
    fn assess(&mut self, retained: &RetainedSourceText) -> Result<GoalVerdict, String>;
    fn record(&self) -> GoalRecord;
    fn model_record(&self) -> Option<ModelGoalRecord> {
        None
    }
}

impl RetainedGoal for GoalAssessor {
    fn max_text_chars(&self) -> usize {
        self.settings().max_text_chars
    }
    fn select(&mut self, candidates: &[CandidateLabel]) -> Option<usize> {
        GoalAssessor::select(self, candidates)
    }
    fn assess(&mut self, retained: &RetainedSourceText) -> Result<GoalVerdict, String> {
        GoalAssessor::assess(self, retained)
    }
    fn record(&self) -> GoalRecord {
        GoalAssessor::record(self)
    }
}

impl<E: GoalEmbedder> RetainedGoal for ModelGoalAssessor<E> {
    fn max_text_chars(&self) -> usize {
        self.s1().settings().max_text_chars
    }
    fn select(&mut self, candidates: &[CandidateLabel]) -> Option<usize> {
        ModelGoalAssessor::select(self, candidates)
    }
    fn assess(&mut self, retained: &RetainedSourceText) -> Result<GoalVerdict, String> {
        ModelGoalAssessor::assess(self, retained)
    }
    fn record(&self) -> GoalRecord {
        ModelGoalAssessor::record(self).s1
    }
    fn model_record(&self) -> Option<ModelGoalRecord> {
        Some(ModelGoalAssessor::record(self))
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SelectionTrace {
    pub candidates: Vec<RecallSourceId>,
    pub chosen: usize,
}
