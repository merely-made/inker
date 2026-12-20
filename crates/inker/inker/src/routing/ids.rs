use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub type NodeKey = petgraph::graph::NodeIndex;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct RouteViewId(Uuid);

impl RouteViewId {
    pub fn from_uuid(id: Uuid) -> Self {
        Self(id)
    }

    pub fn as_uuid(self) -> Uuid {
        self.0
    }
}
