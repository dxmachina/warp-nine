//! LOCAL FORK: keeping the saved session safe.
//!
//! WarpNine once lost a whole session of tabs and groups when it could no longer read the
//! folder its database lived in and quietly started from an empty one. This module holds
//! the pieces that stop that from happening again:
//!
//! * a one-time move of the database out of Warp's app group container, which macOS treats
//!   as another app's data, into WarpNine's own state folder;
//! * a compact copy of the database on every launch, before anything is written to it,
//!   keeping the latest few and one a day for a week.

use std::collections::HashSet;
use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use chrono::{NaiveDate, NaiveDateTime};
use diesel::connection::SimpleConnection;
use diesel::sqlite::SqliteConnection;

/// The folder, beside the database, that holds the launch backups.
const BACKUPS_DIR_NAME: &str = "session-backups";

/// How a backup is named, with the local time it was taken.
const BACKUP_NAME_FORMAT: &str = "warp-%Y%m%d-%H%M%S";
const BACKUP_EXTENSION: &str = ".sqlite";

/// Backups from the most recent launches are always kept.
const KEEP_LATEST: usize = 5;

/// Beyond those, the last backup of each day is kept for this many days.
const KEEP_DAILY_FOR_DAYS: i64 = 7;

/// Left in the state folder once the old session has been brought across, so it happens
/// only once.
const BROUGHT_ACROSS_MARKER: &str = "brought-across-from-app-group.txt";

/// Left in the state folder once the user has been told the old session can't be read,
/// so they're told only once.
const TOLD_UNREADABLE_MARKER: &str = "told-app-group-unreadable.txt";

/// Where the launch backups for the database at `db_path` are kept.
pub(super) fn backups_dir(db_path: &Path) -> Option<PathBuf> {
    Some(db_path.parent()?.join(BACKUPS_DIR_NAME))
}

/// Writes a compact copy of the database behind `conn` into `backups_dir`, then removes
/// backups that are no longer needed. Returns the new backup's path.
pub(super) fn back_up(
    conn: &mut SqliteConnection,
    backups_dir: &Path,
    now: NaiveDateTime,
) -> Result<PathBuf> {
    fs::create_dir_all(backups_dir).context("Failed to create the backups folder")?;
    let name = format!("{}{BACKUP_EXTENSION}", now.format(BACKUP_NAME_FORMAT));
    let backup = backups_dir.join(&name);
    // Written under another name first, so a backup cut short never looks like a whole one.
    let partial = backups_dir.join(format!("{name}.partial"));
    remove_if_present(&partial)?;
    let partial_str = partial
        .to_str()
        .context("Backup path is not valid UTF-8")?
        .replace('\'', "''");
    conn.batch_execute(&format!("VACUUM INTO '{partial_str}'"))
        .context("Failed to copy the database")?;
    fs::rename(&partial, &backup).context("Failed to name the backup")?;

    let names = fs::read_dir(backups_dir)
        .context("Failed to list the backups folder")?
        .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
        .collect::<Vec<_>>();
    for name in backups_to_remove(&names, now.date()) {
        remove_if_present(&backups_dir.join(name))?;
    }
    Ok(backup)
}

/// Of the files named in a backups folder, the backups that are no longer needed: all but
/// the [`KEEP_LATEST`] newest and the newest of each of the last [`KEEP_DAILY_FOR_DAYS`]
/// days. Files that aren't backups are never listed.
pub(super) fn backups_to_remove(names: &[String], today: NaiveDate) -> Vec<String> {
    let mut backups = names
        .iter()
        .filter_map(|name| Some((backup_time(name)?, name)))
        .collect::<Vec<_>>();
    backups.sort_by(|(a, _), (b, _)| b.cmp(a));

    let mut days_seen = HashSet::new();
    backups
        .into_iter()
        .enumerate()
        .filter_map(|(newest_first, (time, name))| {
            let is_latest = newest_first < KEEP_LATEST;
            let is_newest_of_its_day = days_seen.insert(time.date());
            let is_this_week = (today - time.date()).num_days() < KEEP_DAILY_FOR_DAYS;
            let keep = is_latest || (is_newest_of_its_day && is_this_week);
            (!keep).then(|| name.clone())
        })
        .collect()
}

fn backup_time(name: &str) -> Option<NaiveDateTime> {
    let stem = name.strip_suffix(BACKUP_EXTENSION)?;
    NaiveDateTime::parse_from_str(stem, BACKUP_NAME_FORMAT).ok()
}

/// What [`bring_across_legacy_session`] did.
#[derive(Debug, PartialEq)]
pub(super) enum BringAcross {
    /// There was no old session to bring across.
    NothingToDo,
    /// The old session was brought across on an earlier launch.
    AlreadyDone,
    /// The old session is now the database at the new path. A database that was already
    /// there has been moved to `set_aside`.
    BroughtAcross { set_aside: Option<PathBuf> },
    /// The old session's folder can't be read. `first_time` is whether this is the first
    /// launch to find that out.
    Unreadable { first_time: bool },
}

/// Copies the database (and its write-ahead log) from `legacy_dir` to `db_path`, once.
///
/// The old copy is only read, never changed. A database already at `db_path` is moved
/// aside beside it rather than deleted.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub(super) fn bring_across_legacy_session(
    legacy_dir: &Path,
    db_path: &Path,
    now: NaiveDateTime,
) -> Result<BringAcross> {
    let state_dir = db_path
        .parent()
        .context("Database path should have a parent")?;
    if state_dir.join(BROUGHT_ACROSS_MARKER).exists() {
        return Ok(BringAcross::AlreadyDone);
    }
    let file_name = db_path
        .file_name()
        .context("Database path should name a file")?;
    let legacy_db = legacy_dir.join(file_name);

    // Opening it, rather than only looking it up, also finds out whether it can be read.
    match fs::File::open(&legacy_db) {
        Ok(_) => {}
        Err(err) if err.kind() == io::ErrorKind::NotFound => {
            return Ok(BringAcross::NothingToDo);
        }
        Err(_) => {
            let told = state_dir.join(TOLD_UNREADABLE_MARKER);
            let first_time = !told.exists();
            if first_time {
                fs::create_dir_all(state_dir)?;
                fs::write(
                    &told,
                    format!("{}: could not read {}\n", now, legacy_db.display()),
                )?;
            }
            return Ok(BringAcross::Unreadable { first_time });
        }
    }

    fs::create_dir_all(state_dir).context("Failed to create the state folder")?;
    let incoming = with_suffix(db_path, ".incoming");
    remove_database_files(&incoming)?;
    if let Err(err) = copy_database_files(&legacy_db, &incoming) {
        remove_database_files(&incoming)?;
        return Err(err);
    }

    let set_aside = if database_files(db_path).iter().any(|path| path.exists()) {
        let set_aside = state_dir.join(format!(
            "warp-set-aside-{}.sqlite",
            now.format("%Y%m%d-%H%M%S")
        ));
        move_database_files(db_path, &set_aside)?;
        Some(set_aside)
    } else {
        None
    };
    move_database_files(&incoming, db_path)?;

    let mut note = format!(
        "{now}: brought the session across from {}. That copy was left as it was.\n",
        legacy_dir.display()
    );
    if let Some(set_aside) = &set_aside {
        note.push_str(&format!(
            "The database that was here before is now {}.\n",
            set_aside.display()
        ));
    }
    fs::write(state_dir.join(BROUGHT_ACROSS_MARKER), note)
        .context("Failed to note that the session was brought across")?;
    Ok(BringAcross::BroughtAcross { set_aside })
}

/// A database's own file and the two SQLite keeps beside it.
fn database_files(db_path: &Path) -> [PathBuf; 3] {
    [
        db_path.to_owned(),
        with_suffix(db_path, "-wal"),
        with_suffix(db_path, "-shm"),
    ]
}

/// Copies the database file and its write-ahead log, if any. The shared-memory file is
/// left behind; SQLite rebuilds it.
fn copy_database_files(from: &Path, to: &Path) -> Result<()> {
    fs::copy(from, to).context("Failed to copy the old database")?;
    let from_wal = with_suffix(from, "-wal");
    if from_wal.exists() {
        fs::copy(&from_wal, with_suffix(to, "-wal"))
            .context("Failed to copy the old database's log")?;
    }
    Ok(())
}

fn move_database_files(from: &Path, to: &Path) -> Result<()> {
    for (from, to) in database_files(from).into_iter().zip(database_files(to)) {
        match fs::rename(&from, &to) {
            Ok(()) => {}
            Err(err) if err.kind() == io::ErrorKind::NotFound => {}
            Err(err) => {
                return Err(err).with_context(|| format!("Failed to move {}", from.display()));
            }
        }
    }
    Ok(())
}

fn remove_database_files(db_path: &Path) -> Result<()> {
    for path in database_files(db_path) {
        remove_if_present(&path)?;
    }
    Ok(())
}

fn remove_if_present(path: &Path) -> Result<()> {
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(err) => Err(err).with_context(|| format!("Failed to remove {}", path.display())),
    }
}

fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = OsString::from(path.as_os_str());
    name.push(suffix);
    PathBuf::from(name)
}

#[cfg(test)]
#[path = "safekeeping_tests.rs"]
mod tests;
