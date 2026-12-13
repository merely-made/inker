// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0
use super::*;
use inker::{KeyboardModifiers, SurfaceImeEvent, SurfaceWheelEvent};

/// A token for the live Servo process, without a reference to the old device.
#[derive(Clone)]
pub struct ServoRecoveryHandle(grafting_servo::ServoRecoveryHandle);

impl ServoGraftFactory {
    #[must_use]
    pub fn recovery_handle(&self) -> ServoRecoveryHandle {
        ServoRecoveryHandle(self.inner.recovery_handle())
    }
}

impl ServoRecoveryHandle {
    /// Reuse the profile and process, not the retired pages. After a successful
    /// rebind obtain a new handle from the returned factory.
    ///
    /// # Errors
    /// Rejects stale generations, live views, wrong threads or incompatible devices.
    pub fn rebind(
        &self,
        device: wgpu::Device,
        queue: wgpu::Queue,
    ) -> Result<ServoGraftFactory, SurfaceError> {
        self.0
            .rebind(device, queue)
            .map(|inner| ServoGraftFactory { inner })
            .map_err(map_error)
    }
}

pub(super) fn committed_text(event: SurfaceImeEvent) -> Result<String, SurfaceError> {
    match event {
        SurfaceImeEvent::Commit(text) => Ok(text),
        _ => Err(unsupported("IME preedit and composition control")),
    }
}

pub(super) fn modifiers(m: KeyboardModifiers) -> ServoModifiers {
    ServoModifiers {
        shift: m.shift,
        ctrl: m.ctrl,
        alt: m.alt,
        meta: m.meta,
    }
}

pub(super) fn wheel(event: SurfaceWheelEvent) -> (ServoMouseEvent, ServoModifiers) {
    let (dx, dy) = event.delta;
    (
        ServoMouseEvent {
            x: event.position.x,
            y: event.position.y,
            kind: ServoMouseKind::ScrollPixels { dx, dy },
        },
        modifiers(event.modifiers),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_the_final_ime_commit_inserts_text() {
        let text = "木🦦".to_string();
        assert_eq!(
            committed_text(SurfaceImeEvent::Commit(text.clone())).unwrap(),
            text
        );
        for event in [
            SurfaceImeEvent::Preedit {
                text,
                selection: None,
            },
            SurfaceImeEvent::Cancel,
            SurfaceImeEvent::Finish {
                keep_selection: false,
            },
        ] {
            assert!(matches!(
                committed_text(event),
                Err(SurfaceError::Unsupported(_))
            ));
        }
    }
    #[test]
    fn wheel_preserves_physical_delta_position_and_modifiers_for_servo() {
        let (event, modifiers) = wheel(SurfaceWheelEvent {
            position: PhysicalPosition { x: 1.25, y: 8.75 },
            delta: (0., -5.5),
            modifiers: KeyboardModifiers {
                shift: true,
                ctrl: true,
                alt: false,
                meta: true,
            },
        });
        assert_eq!((event.x, event.y), (1.25, 8.75));
        assert_eq!(
            event.kind,
            ServoMouseKind::ScrollPixels { dx: 0., dy: -5.5 }
        );
        assert!(modifiers.shift && modifiers.ctrl && modifiers.meta && !modifiers.alt);
    }
}
