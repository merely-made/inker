// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0
use super::*;

fn search() -> (Search, Completion) {
    let slot = Completion::default();
    (
        Search {
            query: DocumentFindQuery::new("needle"),
            starting: Some(slot.clone()),
            steps: VecDeque::new(),
            moving_from: None,
        },
        slot,
    )
}

#[test]
fn zoom_retains_request_and_actual_native_readback() {
    let state = zoom(9., |value| {
        assert_eq!(value, 5.);
        Ok(4.75)
    })
    .unwrap();
    assert_eq!(
        (state.requested, state.applied, state.min, state.max),
        (9., 4.75, 0.25, 5.)
    );
    for invalid in [0., -1., f32::NAN, f32::INFINITY] {
        assert!(zoom(invalid, |_| panic!("invalid request reached controller")).is_err());
        assert!(zoom(1., |_| Ok(f64::from(invalid))).is_err());
    }
}

#[test]
fn replacing_the_same_query_retires_its_completion_and_failure_is_not_zero_matches() {
    let (old, late) = search();
    drop(old);
    let (mut current, done) = search();
    late.set(Some(Ok(())));
    assert!(
        current
            .poll(|| panic!("late result"), |_| panic!("not ready"))
            .unwrap()
            .is_none()
    );
    done.set(Some(Err("aborted".into())));
    assert_eq!(
        current
            .poll(|| panic!("failed"), |_| panic!("not ready"))
            .unwrap_err(),
        "aborted"
    );
}

#[test]
fn find_dispatches_queued_steps_after_start_and_waits_for_each_new_ordinal() {
    use DocumentFindDirection::{Next, Previous};
    let (mut current, done) = search();
    current.steps.extend([Previous, Next]);
    done.set(Some(Ok(())));
    for (ordinal, expected) in [(1, Some(Previous)), (1, None), (3, Some(Next))] {
        let mut action = None;
        let state = current
            .poll(
                || Ok((3, ordinal)),
                |step| {
                    action = Some(step);
                    Ok(())
                },
            )
            .unwrap();
        assert!(state.is_none());
        assert_eq!(action, expected);
    }
    let result = current
        .poll(|| Ok((3, 1)), |_| panic!("no repeat"))
        .unwrap()
        .unwrap();
    assert_eq!(
        result,
        DocumentFindState::engine_managed(DocumentFindQuery::new("needle"), 3, Some(0), true)
    );
    assert!(
        current
            .poll(|| panic!("no idle readback"), |_| panic!("not queued"))
            .unwrap()
            .is_none()
    );
}

#[test]
fn single_or_absent_matches_complete_without_waiting_for_a_changed_ordinal() {
    for (count, ordinal, expected) in [(0, -1, None), (1, 1, Some(0))] {
        let (mut current, done) = search();
        current.steps.push_back(DocumentFindDirection::Next);
        done.set(Some(Ok(())));
        let state = current
            .poll(|| Ok((count, ordinal)), |_| panic!("no change"))
            .unwrap()
            .unwrap();
        assert_eq!(state.count, count as usize);
        assert_eq!(state.current, expected);
        assert!(state.complete);
    }
}
