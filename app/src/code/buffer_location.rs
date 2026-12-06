// Re-export from warp_util so existing app-level imports continue to work.
pub use warp_util::local_or_remote_path::LocalOrRemotePath;

// LOCAL FORK: `SyncClock`, the version vector that tracked a buffer synced with the
// remote server, lived here and went with it.
