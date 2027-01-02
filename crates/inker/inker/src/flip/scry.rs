use serde::Deserialize;

use crate::flip::api::{Carry, FlipReceiver, FormValues, LayerSet, PortableViewState};
use crate::surface_engine::{NavigationEvent, SurfaceError, WebRequestId, WebSurface};

const RESTORE: &str = include_str!("scry_restore.js");

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Phase {
    Pending,
    Navigating,
    Restoring(WebRequestId),
    Done,
}

/// Puts a carried page state into a system web view once the same page has loaded.
#[derive(Debug)]
pub struct ScryForward {
    url: Option<String>,
    scroll: (f32, f32),
    form: FormValues,
    phase: Phase,
}

/// What the page took at the first try. It goes on looking for late fields after that.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct RestoreReport {
    pub restored: u32,
    /// Fields that already had a new value in the receiving page.
    pub kept: u32,
    pub missing: u32,
    pub scrolled: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RestoreStep {
    Waiting,
    Restoring,
    /// The web view loaded another address, such as a sign-in page.
    Elsewhere,
    Failed(String),
}

impl ScryForward {
    pub const RECEIVES: LayerSet = LayerSet::NAV.union(LayerSet::FORM);

    pub fn new(state: PortableViewState) -> Self {
        Self {
            url: state.url,
            scroll: state.scroll,
            form: state.form.unwrap_or_default(),
            phase: Phase::Pending,
        }
    }

    pub fn has_target(&self) -> bool {
        self.url.is_some()
    }

    ///
    /// # Errors
    /// When the surface refuses the address.
    pub fn begin(&mut self, surface: &mut dyn WebSurface) -> Result<(), SurfaceError> {
        if self.phase == Phase::Pending
            && let Some(url) = &self.url
        {
            surface.navigate_to_url(url)?;
        }
        self.loading();
        Ok(())
    }

    /// For a surface that was spawned with the address and is already loading it.
    pub fn loading(&mut self) {
        if self.phase == Phase::Pending {
            self.phase = if self.url.is_some() {
                Phase::Navigating
            } else {
                Phase::Done
            };
        }
    }

    pub fn on_navigation(
        &mut self,
        event: &NavigationEvent,
        surface: &mut dyn WebSurface,
        request: WebRequestId,
    ) -> RestoreStep {
        if self.phase != Phase::Navigating {
            return RestoreStep::Waiting;
        }
        match event {
            NavigationEvent::Finished { url, .. }
                if url.is_empty() || url.starts_with("about:") =>
            {
                RestoreStep::Waiting
            },
            NavigationEvent::Finished { url, .. } => {
                self.phase = Phase::Done;
                let Some(script) = self.restore_script(url) else {
                    return RestoreStep::Elsewhere;
                };
                match surface.request_script_result(request, &script) {
                    Ok(()) => {
                        self.phase = Phase::Restoring(request);
                        RestoreStep::Restoring
                    },
                    Err(error) => RestoreStep::Failed(error.to_string()),
                }
            },
            NavigationEvent::Failed { reason, .. } => {
                self.phase = Phase::Done;
                RestoreStep::Failed(reason.clone())
            },
            NavigationEvent::Started { .. } | NavigationEvent::Committed { .. } => {
                RestoreStep::Waiting
            },
        }
    }

    /// `None` when the result answers another request.
    pub fn on_script(
        &mut self,
        id: WebRequestId,
        result: &Result<String, SurfaceError>,
    ) -> Option<Result<RestoreReport, String>> {
        if self.phase != Phase::Restoring(id) {
            return None;
        }
        self.phase = Phase::Done;
        Some(match result {
            Ok(json) => serde_json::from_str(json).map_err(|error| error.to_string()),
            Err(error) => Err(error.to_string()),
        })
    }

    pub fn is_done(&self) -> bool {
        self.phase == Phase::Done
    }

    fn restore_script(&self, landed: &str) -> Option<String> {
        let page = without_fragment(self.url.as_deref()?);
        if without_fragment(landed) != page {
            return None;
        }
        let args = serde_json::to_string(&(page, self.scroll.0, self.scroll.1, &self.form.0));
        let args = args.expect("strings and numbers serialize");
        Some(format!("{}(...{args})", RESTORE.trim_end()))
    }
}

fn without_fragment(url: &str) -> &str {
    url.split_once('#').map_or(url, |(page, _)| page)
}

impl FlipReceiver for ScryForward {
    fn receives(&self) -> LayerSet {
        Self::RECEIVES
    }

    fn present(&mut self, carry: Carry) {
        if let Carry::Forward(state) = carry {
            *self = ScryForward::new(state);
        }
    }
}

#[cfg(test)]
#[path = "scry_tests.rs"]
mod tests;
