use serde::Serialize;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LayerSet(u8);

impl LayerSet {
    pub const NAV: Self = Self(1 << 0);
    pub const FORM: Self = Self(1 << 1);
    pub const DOM: Self = Self(1 << 2);
    pub const VISUAL: Self = Self(1 << 3);

    pub const fn empty() -> Self {
        Self(0)
    }
    pub const fn all() -> Self {
        Self(0b1111)
    }
    pub const fn contains(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }
    pub const fn intersect(self, other: Self) -> Self {
        Self(self.0 & other.0)
    }
    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }
}

impl core::ops::BitOr for LayerSet {
    type Output = Self;
    fn bitor(self, rhs: Self) -> Self {
        Self(self.0 | rhs.0)
    }
}

/// What the person entered, control by control.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FormValues(pub Vec<FormField>);

/// One control the person changed. `nth` counts the controls of the same kind
/// that share the key, in document order.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct FormField {
    pub key: FieldKey,
    pub nth: u32,
    pub value: FieldValue,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FieldKey {
    Name(String),
    Id(String),
}

#[derive(Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FieldValue {
    Text(String),
    Checked(bool),
    /// The values of the selected options.
    Selected(Vec<String>),
}

/// Typed text stays out of logs.
impl core::fmt::Debug for FieldValue {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::Text(text) => write!(f, "Text({} characters)", text.chars().count()),
            Self::Checked(checked) => write!(f, "Checked({checked})"),
            Self::Selected(options) => write!(f, "Selected({} options)", options.len()),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrameHandle(pub u64);

#[derive(Clone, Debug, Default)]
pub struct PortableViewState {
    pub url: Option<String>,
    pub scroll: (f32, f32),
    pub form: Option<FormValues>,
    pub dom_snapshot: Option<String>,
    pub visual: Option<FrameHandle>,
}

#[derive(Clone, Debug, Default)]
pub struct BackState {
    pub url: String,
    pub scroll: (f32, f32),
    pub form: Option<FormValues>,
}

pub enum Carry {
    Forward(PortableViewState),
    Back(BackState),
}

pub trait FlipDonor {
    fn donates(&self) -> LayerSet;
    /// Reads only the `wanted` layers.
    fn capture(&self, wanted: LayerSet) -> PortableViewState;
}

pub trait FlipBack {
    fn extract(&self) -> BackState;
}

pub trait FlipReceiver {
    fn receives(&self) -> LayerSet;
    fn present(&mut self, carry: Carry);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layerset_intersection_is_the_carried_set() {
        let donor = LayerSet::all();
        let receiver = LayerSet::NAV | LayerSet::FORM | LayerSet::VISUAL;
        let carried = donor.intersect(receiver);
        assert!(carried.contains(LayerSet::NAV));
        assert!(carried.contains(LayerSet::FORM));
        assert!(!carried.contains(LayerSet::DOM));
    }

    #[test]
    fn typed_text_is_not_printed() {
        let field = FormField {
            key: FieldKey::Name("note".into()),
            nth: 0,
            value: FieldValue::Text("private".into()),
        };
        let shown = format!("{field:?}");
        assert!(!shown.contains("private") && shown.contains("7 characters"));
    }

    #[test]
    fn empty_and_all_bound_the_lattice() {
        assert!(LayerSet::empty().is_empty());
        assert!(LayerSet::all().contains(LayerSet::DOM));
        assert!(LayerSet::all().contains(LayerSet::VISUAL));
    }
}
