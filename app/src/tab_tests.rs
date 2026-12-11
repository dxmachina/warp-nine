use std::collections::HashMap;

use super::{
    IdleTabExemptions, IdleTabInfo, TabStep, idle_tab_indices, tab_group_menu_entry_flags,
    tab_step_target,
};
use crate::workspace::tab_group::{TabGroup, TabGroupId};

/// Build a `tab_groups` map containing exactly the given group ids.
fn groups(ids: &[TabGroupId]) -> HashMap<TabGroupId, TabGroup> {
    ids.iter()
        .map(|id| {
            let mut group = TabGroup::new();
            group.id = *id;
            (*id, group)
        })
        .collect()
}

// GH-13073: a tab that is the sole member of its group must NOT be offered
// "New group with tab" (it would just recreate an identical single-tab group);
// it offers "Remove from group" instead.
#[test]
fn sole_member_of_group_hides_new_group_and_offers_remove() {
    let gid = TabGroupId::new();
    let (show_new_group, _show_move_to_group, show_remove_from_group) =
        tab_group_menu_entry_flags(Some(gid), &groups(&[gid]), /* is_only_member */ true);

    assert!(
        !show_new_group,
        "the sole member of a group should not offer 'New group with tab'"
    );
    assert!(
        show_remove_from_group,
        "a tab in a group should offer 'Remove from group'"
    );
}

// GH-13073 follow-up: a tab that shares a group with siblings SHOULD still be
// offered "New group with tab" so it can be pulled out into its own new group
// (à la Chrome), and it offers "Remove from group" as well.
#[test]
fn grouped_tab_with_siblings_offers_new_group_and_remove() {
    let gid = TabGroupId::new();
    let (show_new_group, _show_move_to_group, show_remove_from_group) =
        tab_group_menu_entry_flags(Some(gid), &groups(&[gid]), /* is_only_member */ false);

    assert!(
        show_new_group,
        "a grouped tab with siblings should still offer 'New group with tab'"
    );
    assert!(
        show_remove_from_group,
        "a grouped tab should offer 'Remove from group'"
    );
}

// An ungrouped tab always offers "New group with tab" and never offers
// "Remove from group". `is_only_member` is irrelevant when ungrouped.
#[test]
fn ungrouped_tab_offers_new_group_and_hides_remove() {
    let (show_new_group, _show_move_to_group, show_remove_from_group) =
        tab_group_menu_entry_flags(None, &HashMap::new(), /* is_only_member */ false);

    assert!(
        show_new_group,
        "an ungrouped tab should offer 'New group with tab'"
    );
    assert!(
        !show_remove_from_group,
        "an ungrouped tab should not offer 'Remove from group'"
    );
}

// "Move to group" should only appear when a group other than the tab's own
// exists — for both grouped and ungrouped tabs.
#[test]
fn move_to_group_only_shown_when_other_groups_exist() {
    let own = TabGroupId::new();
    let other = TabGroupId::new();

    // Grouped tab whose group is the only one: no other groups to move to.
    let (_n, move_only_own, _r) = tab_group_menu_entry_flags(Some(own), &groups(&[own]), true);
    assert!(!move_only_own);

    // Grouped tab with another group present: offer "Move to group".
    let (_n, move_with_other, _r) =
        tab_group_menu_entry_flags(Some(own), &groups(&[own, other]), true);
    assert!(move_with_other);

    // Ungrouped tab with an existing group: offer "Move to group".
    let (_n, move_ungrouped, _r) = tab_group_menu_entry_flags(None, &groups(&[other]), false);
    assert!(move_ungrouped);
}

const HOUR: i64 = 60 * 60;

/// Tab groups are named by small numbers in these tests.
type Tab = IdleTabInfo<u32>;

fn unexempt(last_used_at: i64) -> Tab {
    exempt(last_used_at, IdleTabExemptions::default())
}

fn exempt(last_used_at: i64, exemptions: IdleTabExemptions) -> Tab {
    IdleTabInfo {
        last_used_at,
        exemptions,
        group: None,
    }
}

fn grouped(group: u32, tab: Tab) -> Tab {
    IdleTabInfo {
        group: Some(group),
        ..tab
    }
}

#[test]
fn a_tab_goes_idle_only_after_the_threshold() {
    let tabs = [unexempt(1_000)];
    assert_eq!(idle_tab_indices(&tabs, 1_000, HOUR, 0), Vec::<usize>::new());
    assert_eq!(
        idle_tab_indices(&tabs, 1_000 + HOUR - 1, HOUR, 0),
        Vec::<usize>::new()
    );
    assert_eq!(idle_tab_indices(&tabs, 1_000 + HOUR, HOUR, 0), vec![0]);
    // A clock that went backwards must not make a tab idle.
    assert_eq!(
        idle_tab_indices(&[unexempt(5_000)], 1_000, HOUR, 0),
        Vec::<usize>::new()
    );
}

#[test]
fn exempt_tabs_never_go_idle() {
    let now = 10 * 24 * HOUR;
    for exemptions in [
        IdleTabExemptions {
            is_active: true,
            ..Default::default()
        },
        IdleTabExemptions {
            is_pinned: true,
            ..Default::default()
        },
        IdleTabExemptions {
            wants_the_user: true,
            ..Default::default()
        },
    ] {
        assert_eq!(
            idle_tab_indices(&[exempt(0, exemptions)], now, HOUR, 0),
            Vec::<usize>::new()
        );
    }
    assert_eq!(idle_tab_indices(&[unexempt(0)], now, HOUR, 0), vec![0]);
}

#[test]
fn the_most_recently_used_tabs_stay_out_after_a_night_away() {
    // Five tabs, all last used more than eight hours ago, at different times.
    let now = 100 * HOUR;
    let tabs = [
        unexempt(now - 30 * HOUR),
        unexempt(now - 10 * HOUR),
        unexempt(now - 50 * HOUR),
        unexempt(now - 12 * HOUR),
        unexempt(now - 20 * HOUR),
    ];
    assert_eq!(
        idle_tab_indices(&tabs, now, 8 * HOUR, 0),
        vec![0, 1, 2, 3, 4]
    );
    // Keeping two: the ones used 10 and 12 hours ago stay.
    assert_eq!(idle_tab_indices(&tabs, now, 8 * HOUR, 2), vec![0, 2, 4]);
    // Keeping more than there are leaves none idle.
    assert_eq!(
        idle_tab_indices(&tabs, now, 8 * HOUR, 9),
        Vec::<usize>::new()
    );
}

#[test]
fn exempt_tabs_do_not_use_up_the_recent_places() {
    let now = 100 * HOUR;
    let active = IdleTabExemptions {
        is_active: true,
        ..Default::default()
    };
    // The active tab is the most recently used, and does not count towards the one kept.
    let tabs = [
        exempt(now, active),
        unexempt(now - 10 * HOUR),
        unexempt(now - 20 * HOUR),
    ];
    assert_eq!(idle_tab_indices(&tabs, now, 8 * HOUR, 1), vec![2]);
}

#[test]
fn a_group_goes_idle_only_when_all_its_tabs_have() {
    let now = 100 * HOUR;
    let tabs = [
        unexempt(now - 20 * HOUR),
        grouped(1, unexempt(now - 30 * HOUR)),
        grouped(1, unexempt(now - 40 * HOUR)),
        unexempt(now - 50 * HOUR),
    ];
    assert_eq!(idle_tab_indices(&tabs, now, 8 * HOUR, 0), vec![0, 1, 2, 3]);

    // One member used an hour ago keeps the whole group out.
    let mut recent_member = tabs;
    recent_member[2].last_used_at = now - HOUR;
    assert_eq!(
        idle_tab_indices(&recent_member, now, 8 * HOUR, 0),
        vec![0, 3]
    );
}

#[test]
fn one_exempt_tab_keeps_its_group_out() {
    let now = 100 * HOUR;
    for exemptions in [
        IdleTabExemptions {
            is_active: true,
            ..Default::default()
        },
        IdleTabExemptions {
            is_pinned: true,
            ..Default::default()
        },
        IdleTabExemptions {
            wants_the_user: true,
            ..Default::default()
        },
    ] {
        let tabs = [
            grouped(1, unexempt(now - 30 * HOUR)),
            grouped(1, exempt(now - 30 * HOUR, exemptions)),
            grouped(2, unexempt(now - 30 * HOUR)),
        ];
        assert_eq!(idle_tab_indices(&tabs, now, 8 * HOUR, 0), vec![2]);
    }
}

#[test]
fn a_group_takes_one_recent_place_dated_by_its_latest_tab() {
    let now = 100 * HOUR;
    let tabs = [
        unexempt(now - 12 * HOUR),
        // Used 10 hours ago through its second member, so it is the most recent unit.
        grouped(1, unexempt(now - 50 * HOUR)),
        grouped(1, unexempt(now - 10 * HOUR)),
        grouped(1, unexempt(now - 60 * HOUR)),
        unexempt(now - 20 * HOUR),
    ];
    // Keeping one keeps all three of the group's tabs.
    assert_eq!(idle_tab_indices(&tabs, now, 8 * HOUR, 1), vec![0, 4]);
    // Keeping two keeps the group and the tab used 12 hours ago.
    assert_eq!(idle_tab_indices(&tabs, now, 8 * HOUR, 2), vec![4]);
}

#[test]
fn stepping_through_tabs_follows_the_drawn_order_and_wraps() {
    // Tabs 1 and 3 are idle, so they are drawn last.
    let drawn_order = [0, 2, 4, 1, 3];
    let anywhere = |_: usize| true;
    assert_eq!(
        tab_step_target(&drawn_order, 2, TabStep::Next, anywhere),
        Some(4)
    );
    assert_eq!(
        tab_step_target(&drawn_order, 4, TabStep::Next, anywhere),
        Some(1)
    );
    assert_eq!(
        tab_step_target(&drawn_order, 3, TabStep::Next, anywhere),
        Some(0)
    );
    assert_eq!(
        tab_step_target(&drawn_order, 0, TabStep::Previous, anywhere),
        Some(3)
    );
}

#[test]
fn stepping_through_tabs_passes_over_folded_ones() {
    let drawn_order = [0, 1, 2, 3, 4];
    // Tabs 1 and 2 are in a folded group.
    let unfolded = |tab_index: usize| !matches!(tab_index, 1 | 2);
    assert_eq!(
        tab_step_target(&drawn_order, 0, TabStep::Next, unfolded),
        Some(3)
    );
    assert_eq!(
        tab_step_target(&drawn_order, 3, TabStep::Previous, unfolded),
        Some(0)
    );
    // From inside the folded group, to the nearest tab outside it either way.
    assert_eq!(
        tab_step_target(&drawn_order, 1, TabStep::Next, unfolded),
        Some(3)
    );
    assert_eq!(
        tab_step_target(&drawn_order, 2, TabStep::Previous, unfolded),
        Some(0)
    );
    // Nothing else to stop at.
    assert_eq!(
        tab_step_target(&drawn_order, 0, TabStep::Next, |tab_index| tab_index == 0),
        None
    );
    assert_eq!(tab_step_target(&[0], 0, TabStep::Next, |_| true), None);
}
