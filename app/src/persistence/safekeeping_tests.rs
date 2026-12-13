use std::fs;
use std::path::Path;

use chrono::{NaiveDate, NaiveDateTime};
use diesel::Connection;
use diesel::connection::SimpleConnection;
use diesel::sqlite::SqliteConnection;

use super::{BringAcross, back_up, backups_to_remove, bring_across_legacy_session};

fn at(day: u32, hour: u32) -> NaiveDateTime {
    NaiveDate::from_ymd_opt(2026, 12, day)
        .and_then(|date| date.and_hms_opt(hour, 0, 0))
        .expect("valid time")
}

fn backup_name(day: u32, hour: u32) -> String {
    format!("{}.sqlite", at(day, hour).format("warp-%Y%m%d-%H%M%S"))
}

/// Makes a database at `path` holding one row with `value`.
fn database_with(path: &Path, value: &str) {
    let mut conn = SqliteConnection::establish(path.to_str().expect("utf-8 path"))
        .expect("database should open");
    conn.batch_execute(&format!(
        "PRAGMA journal_mode=WAL; CREATE TABLE t (v TEXT); INSERT INTO t VALUES ('{value}');"
    ))
    .expect("database should be written");
}

fn value_in(path: &Path) -> String {
    #[derive(diesel::QueryableByName)]
    struct Row {
        #[diesel(sql_type = diesel::sql_types::Text)]
        v: String,
    }
    let mut conn = SqliteConnection::establish(path.to_str().expect("utf-8 path"))
        .expect("database should open");
    diesel::RunQueryDsl::get_result::<Row>(diesel::sql_query("SELECT v FROM t"), &mut conn)
        .expect("row should be there")
        .v
}

#[test]
fn the_latest_backups_are_always_kept() {
    let names = (1..=5)
        .map(|hour| backup_name(13, hour))
        .collect::<Vec<_>>();
    assert!(backups_to_remove(&names, at(13, 0).date()).is_empty());
}

#[test]
fn older_backups_keep_only_the_last_of_each_day_for_a_week() {
    let mut names = (10..=15)
        .map(|hour| backup_name(13, hour))
        .collect::<Vec<_>>();
    names.extend([
        backup_name(12, 9),
        backup_name(12, 18),
        backup_name(7, 18),
        backup_name(6, 18),
        "notes.txt".to_owned(),
        format!("{}.partial", backup_name(5, 1)),
    ]);
    let mut removed = backups_to_remove(&names, at(13, 0).date());
    removed.sort();
    assert_eq!(
        removed,
        vec![
            backup_name(6, 18),
            backup_name(12, 9),
            // The sixth newest today: not among the latest five, nor the day's last.
            backup_name(13, 10),
        ]
    );
}

#[test]
fn a_backup_is_a_whole_copy_and_old_ones_are_pruned() {
    let dir = tempfile::tempdir().expect("tempdir");
    let db_path = dir.path().join("warp.sqlite");
    database_with(&db_path, "tabs");
    let backups = dir.path().join("session-backups");
    fs::create_dir_all(&backups).expect("backups folder");
    let stale = backups.join(backup_name(1, 9));
    fs::write(&stale, "old").expect("stale backup");

    let mut conn = SqliteConnection::establish(db_path.to_str().expect("utf-8 path"))
        .expect("database should open");
    let mut made = Vec::new();
    for hour in 10..=15 {
        made.push(back_up(&mut conn, &backups, at(13, hour)).expect("backup should be made"));
    }

    assert_eq!(value_in(made.last().expect("a backup")), "tabs");
    assert!(!stale.exists(), "a backup over a week old goes");
    assert!(!made[0].exists(), "the sixth newest of today goes");
    assert!(made[1..].iter().all(|path| path.exists()));
}

#[test]
fn the_old_session_is_brought_across_once_and_the_one_in_the_way_set_aside() {
    let dir = tempfile::tempdir().expect("tempdir");
    let legacy_dir = dir.path().join("group/dev.warp.WarpNine");
    let state_dir = dir.path().join("state");
    fs::create_dir_all(&legacy_dir).expect("legacy folder");
    fs::create_dir_all(&state_dir).expect("state folder");
    database_with(&legacy_dir.join("warp.sqlite"), "old session");
    let db_path = state_dir.join("warp.sqlite");
    database_with(&db_path, "empty session");

    let outcome = bring_across_legacy_session(&legacy_dir, &db_path, at(13, 9))
        .expect("bringing across should work");
    let BringAcross::BroughtAcross {
        set_aside: Some(set_aside),
    } = outcome
    else {
        panic!("expected the database in the way to be set aside, got {outcome:?}");
    };
    assert_eq!(value_in(&db_path), "old session");
    assert_eq!(value_in(&set_aside), "empty session");
    assert_eq!(value_in(&legacy_dir.join("warp.sqlite")), "old session");

    assert_eq!(
        bring_across_legacy_session(&legacy_dir, &db_path, at(13, 10))
            .expect("second launch should work"),
        BringAcross::AlreadyDone
    );
}

#[test]
fn nothing_happens_without_an_old_session() {
    let dir = tempfile::tempdir().expect("tempdir");
    let db_path = dir.path().join("state/warp.sqlite");
    assert_eq!(
        bring_across_legacy_session(&dir.path().join("missing"), &db_path, at(13, 9))
            .expect("should work"),
        BringAcross::NothingToDo
    );
    assert!(!db_path.exists());
}

#[cfg(unix)]
#[test]
fn an_unreadable_old_session_is_reported_once_and_nothing_is_moved() {
    use std::os::unix::fs::PermissionsExt;

    let dir = tempfile::tempdir().expect("tempdir");
    let legacy_dir = dir.path().join("group");
    let state_dir = dir.path().join("state");
    fs::create_dir_all(&legacy_dir).expect("legacy folder");
    fs::create_dir_all(&state_dir).expect("state folder");
    database_with(&legacy_dir.join("warp.sqlite"), "old session");
    let db_path = state_dir.join("warp.sqlite");
    database_with(&db_path, "current session");
    fs::set_permissions(&legacy_dir, fs::Permissions::from_mode(0o000)).expect("lock folder");

    let first = bring_across_legacy_session(&legacy_dir, &db_path, at(13, 9));
    let second = bring_across_legacy_session(&legacy_dir, &db_path, at(13, 10));
    fs::set_permissions(&legacy_dir, fs::Permissions::from_mode(0o755)).expect("unlock folder");

    assert_eq!(
        first.expect("should work"),
        BringAcross::Unreadable { first_time: true }
    );
    assert_eq!(
        second.expect("should work"),
        BringAcross::Unreadable { first_time: false }
    );
    assert_eq!(value_in(&db_path), "current session");

    // Once it can be read, it is brought across after all.
    assert!(matches!(
        bring_across_legacy_session(&legacy_dir, &db_path, at(13, 11)).expect("should work"),
        BringAcross::BroughtAcross { set_aside: Some(_) }
    ));
    assert_eq!(value_in(&db_path), "old session");
}
