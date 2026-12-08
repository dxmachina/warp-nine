use std::time::Duration;

use instant::Instant;

use super::{TabActivity, TabMarker, WORKING_WINDOW};

#[test]
fn a_quiet_terminal_has_no_marker() {
    assert_eq!(
        TabActivity::default().marker(Instant::now()),
        TabMarker::None
    );
}

#[test]
fn output_shows_as_working_and_then_as_unseen() {
    let activity = TabActivity::default();
    activity.record_output();
    let now = Instant::now();
    assert_eq!(activity.marker(now), TabMarker::Working);
    assert_eq!(
        activity.marker(now + WORKING_WINDOW + Duration::from_millis(1)),
        TabMarker::Unseen
    );
}

#[test]
fn looking_at_the_tab_clears_the_marker() {
    let activity = TabActivity::default();
    activity.record_output();
    activity.record_attention_request();
    assert_eq!(activity.marker(Instant::now()), TabMarker::NeedsYou);
    activity.mark_seen();
    assert_eq!(activity.marker(Instant::now()), TabMarker::None);
}

#[test]
fn a_request_for_attention_outranks_output() {
    assert!(TabMarker::NeedsYou > TabMarker::Working);
    assert!(TabMarker::Working > TabMarker::Unseen);
    assert!(TabMarker::Unseen > TabMarker::None);
    assert!(TabMarker::NeedsYou.wants_the_user());
    assert!(TabMarker::Unseen.wants_the_user());
    assert!(!TabMarker::Working.wants_the_user());
    assert!(!TabMarker::None.wants_the_user());
}
