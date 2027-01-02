use std::collections::HashMap;

use crate::flip::api::{
    FieldKey, FieldValue, FlipDonor, FormField, FormValues, FrameHandle, LayerSet,
    PortableViewState,
};
use genet_scripted_dom::{NodeId, ScriptedDom};
use layout_dom_api::{LayoutDom, LocalName, Namespace};

pub struct GenetDonor<'a> {
    dom: &'a ScriptedDom,
    url: Option<String>,
    scroll: (f32, f32),
    visual: Option<FrameHandle>,
}

impl<'a> GenetDonor<'a> {
    pub fn new(dom: &'a ScriptedDom) -> Self {
        Self {
            dom,
            url: None,
            scroll: (0.0, 0.0),
            visual: None,
        }
    }

    pub fn with_url(mut self, url: impl Into<String>) -> Self {
        self.url = Some(url.into());
        self
    }

    pub fn with_scroll(mut self, scroll: (f32, f32)) -> Self {
        self.scroll = scroll;
        self
    }

    pub fn with_visual(mut self, frame: FrameHandle) -> Self {
        self.visual = Some(frame);
        self
    }
}

impl FlipDonor for GenetDonor<'_> {
    fn donates(&self) -> LayerSet {
        let mut set = LayerSet::FORM | LayerSet::DOM;
        if self.url.is_some() {
            set = set | LayerSet::NAV;
        }
        if self.visual.is_some() {
            set = set | LayerSet::VISUAL;
        }
        set
    }

    fn capture(&self, wanted: LayerSet) -> PortableViewState {
        let root = self.dom.document();
        let mut state = PortableViewState::default();
        if wanted.contains(LayerSet::NAV) {
            state.url = self.url.clone();
            state.scroll = self.scroll;
        }
        if wanted.contains(LayerSet::FORM) {
            state.form = Some(changed_fields(self.dom, root));
        }
        if wanted.contains(LayerSet::DOM) {
            state.dom_snapshot = Some(self.dom.outer_html(root));
        }
        if wanted.contains(LayerSet::VISUAL) {
            state.visual = self.visual;
        }
        state
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Control {
    Text,
    Check,
    Select,
}

/// The controls that differ from what the page sent. Hidden values belong to
/// the page's own session, and secrets and files are left behind.
fn changed_fields(dom: &ScriptedDom, root: NodeId) -> FormValues {
    let mut fields = Vec::new();
    let mut seen = HashMap::new();
    let mut waiting = vec![root];
    while let Some(id) = waiting.pop() {
        let children: Vec<_> = dom.dom_children(id).collect();
        waiting.extend(children.into_iter().rev());
        let (Some(control), Some(key)) = (control(dom, id), key(dom, id)) else {
            continue;
        };
        let count = seen.entry((control, key.clone())).or_insert(0);
        let nth = *count;
        *count += 1;
        if is_secret(dom, id) {
            continue;
        }
        if let Some(value) = changed_value(dom, id, control) {
            fields.push(FormField { key, nth, value });
        }
    }
    FormValues(fields)
}

fn attribute<'a>(dom: &'a ScriptedDom, id: NodeId, name: &str) -> Option<&'a str> {
    dom.attribute(id, &Namespace::from(""), &LocalName::from(name))
}

fn key(dom: &ScriptedDom, id: NodeId) -> Option<FieldKey> {
    let given = |name| attribute(dom, id, name).filter(|value| !value.is_empty());
    given("name")
        .map(|name| FieldKey::Name(name.to_owned()))
        .or_else(|| given("id").map(|id| FieldKey::Id(id.to_owned())))
}

/// `scry_restore.js` sorts controls the same way, so that `nth` agrees.
fn control(dom: &ScriptedDom, id: NodeId) -> Option<Control> {
    let name = dom.element_name(id)?;
    if name.ns != *"http://www.w3.org/1999/xhtml" {
        return None;
    }
    match name.local.as_ref() {
        "textarea" => Some(Control::Text),
        "select" => Some(Control::Select),
        "input" => match dom.input_type_for_state(id).as_str() {
            "checkbox" | "radio" => Some(Control::Check),
            "hidden" | "password" | "file" | "submit" | "button" | "reset" | "image" => None,
            _ => Some(Control::Text),
        },
        _ => None,
    }
}

fn is_secret(dom: &ScriptedDom, id: NodeId) -> bool {
    attribute(dom, id, "autocomplete").is_some_and(|tokens| {
        tokens.split_ascii_whitespace().any(|token| {
            let token = token.to_ascii_lowercase();
            token.starts_with("cc-")
                || matches!(
                    token.as_str(),
                    "one-time-code" | "current-password" | "new-password"
                )
        })
    })
}

fn changed_value(dom: &ScriptedDom, id: NodeId, control: Control) -> Option<FieldValue> {
    let state = dom.form_control_state(id).unwrap_or_default();
    match control {
        Control::Text => state
            .dirty_value
            .then(|| dom.form_control_value(id).map(FieldValue::Text))
            .flatten(),
        Control::Check => {
            // Checking one radio button unchecks the others.
            let other_radio = !state.checked && dom.input_type_for_state(id) == "radio";
            (state.dirty_checkedness && !other_radio).then_some(FieldValue::Checked(state.checked))
        },
        Control::Select => {
            let options = dom.select_options(id);
            let chosen = |&option: &NodeId| {
                dom.option_selected_state(option)
                    .is_some_and(|state| state.selected)
            };
            let sent = |&option: &NodeId| attribute(dom, option, "selected").is_some();
            // With nothing marked, a drop-down list starts on its first option.
            let unmarked = !options.iter().any(sent);
            let untouched = options
                .iter()
                .enumerate()
                .all(|(place, option)| chosen(option) == sent(option) || (unmarked && place == 0));
            (!untouched).then(|| {
                let chosen = options.iter().filter(|option| chosen(option));
                FieldValue::Selected(
                    chosen
                        .filter_map(|&option| dom.option_value(option))
                        .collect(),
                )
            })
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_donor_donates_form_and_dom_only() {
        let dom = ScriptedDom::new();
        let set = GenetDonor::new(&dom).donates();
        assert!(set.contains(LayerSet::FORM));
        assert!(set.contains(LayerSet::DOM));
        assert!(!set.contains(LayerSet::NAV));
        assert!(!set.contains(LayerSet::VISUAL));
    }

    #[test]
    fn fed_layers_widen_donates_and_fill_capture() {
        let dom = ScriptedDom::new();
        let donor = GenetDonor::new(&dom)
            .with_url("https://example.com/page")
            .with_scroll((0.0, 120.0))
            .with_visual(FrameHandle(7));

        let set = donor.donates();
        assert!(set.contains(LayerSet::NAV | LayerSet::VISUAL));

        let state = donor.capture(LayerSet::all());
        assert_eq!(state.url.as_deref(), Some("https://example.com/page"));
        assert_eq!(state.scroll, (0.0, 120.0));
        assert_eq!(state.visual, Some(FrameHandle(7)));
        assert!(state.form.is_some());
        assert!(state.dom_snapshot.is_some());
    }

    #[test]
    fn scroll_without_url_does_not_claim_nav() {
        let dom = ScriptedDom::new();
        let set = GenetDonor::new(&dom).with_scroll((10.0, 20.0)).donates();
        assert!(!set.contains(LayerSet::NAV));
    }

    fn control_named(dom: &ScriptedDom, name: &str, nth: usize) -> NodeId {
        let mut waiting = vec![dom.document()];
        let mut found = Vec::new();
        while let Some(id) = waiting.pop() {
            let children: Vec<_> = dom.dom_children(id).collect();
            waiting.extend(children.into_iter().rev());
            if dom.element_name(id).is_some() && attribute(dom, id, "name") == Some(name) {
                found.push(id);
            }
        }
        found[nth]
    }

    #[test]
    fn only_what_the_person_changed_is_carried() {
        let mut dom = ScriptedDom::from_serialized_document(
            r#"<input name="line"><input name="line"><input name="untouched" value="sent">
            <input name="token" type="hidden"><input name="word" type="password">
            <input name="card" autocomplete="billing cc-number">
            <textarea name="note"></textarea>
            <input name="news" type="checkbox" checked>
            <input name="size" type="radio" value="s" checked>
            <input name="size" type="radio" value="l">
            <select name="city"><option value="a">A<option value="b">B</select>
            <select name="same"><option>A<option>B</select>"#,
        );
        for (name, nth, value) in [
            ("line", 1, "second"),
            ("token", 0, "other session"),
            ("word", 0, "secret"),
            ("card", 0, "4111"),
            ("note", 0, "two\nlines"),
            ("city", 0, "b"),
        ] {
            let id = control_named(&dom, name, nth);
            dom.set_form_control_value(id, value).unwrap();
        }
        let news = control_named(&dom, "news", 0);
        dom.set_form_control_checked(news, false);
        let large = control_named(&dom, "size", 1);
        dom.set_form_control_checked(large, true);

        let form = GenetDonor::new(&dom).capture(LayerSet::FORM).form.unwrap();
        let field = |name: &str, nth, value| FormField {
            key: FieldKey::Name(name.into()),
            nth,
            value,
        };
        assert_eq!(
            form.0,
            [
                field("line", 1, FieldValue::Text("second".into())),
                field("note", 0, FieldValue::Text("two\nlines".into())),
                field("news", 0, FieldValue::Checked(false)),
                field("size", 1, FieldValue::Checked(true)),
                field("city", 0, FieldValue::Selected(vec!["b".into()])),
            ]
        );
    }

    #[test]
    fn layers_that_are_not_wanted_are_not_read() {
        let dom = ScriptedDom::new();
        let donor = GenetDonor::new(&dom).with_url("https://example.com/");
        let state = donor.capture(LayerSet::NAV);
        assert!(state.url.is_some() && state.form.is_none() && state.dom_snapshot.is_none());
    }
}
