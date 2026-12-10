use warpui::AppContext;

use crate::app_state::TabRowSnapshot;
use crate::context_chips::display_chip::GitLineChanges;
use crate::context_chips::{ContextChipKind, git_line_changes_from_chips};
use crate::terminal::TerminalView;

impl TerminalView {
    fn prompt_chip_value(&self, chip_kind: &ContextChipKind, ctx: &AppContext) -> Option<String> {
        self.current_prompt
            .as_ref(ctx)
            .latest_chip_value(chip_kind, ctx)
            .map(|v| v.to_string())
            .filter(|value| !value.trim().is_empty())
    }

    pub fn display_working_directory(&self, ctx: &AppContext) -> Option<String> {
        // LOCAL FORK: nothing until the shell has reported in; see
        // `directory_reported_after_bootstrap`.
        if !self.directory_reported_after_bootstrap {
            return None;
        }
        let raw = self
            .prompt_chip_value(&ContextChipKind::WorkingDirectory, ctx)
            .or_else(|| self.pwd())?;
        let session = self
            .active_block_session_id()
            .and_then(|session_id| self.sessions.as_ref(ctx).get(session_id));
        let home_dir = match session {
            Some(session) => session.home_dir().map(str::to_owned),
            // LOCAL FORK: with no session yet, the shell being started is the local one.
            // Without a home directory the path was shown in full for the moment before
            // the session registered, and shortened to `~` after it.
            None => dirs::home_dir().map(|home| home.to_string_lossy().into_owned()),
        };
        Some(warp_util::path::user_friendly_path(&raw, home_dir.as_deref()).to_string())
    }

    /// LOCAL FORK: where the tab list says this terminal is: where the shell says it is, and
    /// until the shell has reported in, where the session was started. With nothing to show
    /// in that interval, a row lost a line and its badge between the terminal being built
    /// and its shell starting, and got them back a moment later.
    pub fn tab_row_directory(&self) -> Option<String> {
        self.pwd()
            .filter(|_| self.directory_reported_after_bootstrap)
            .or_else(|| self.startup_directory())
    }

    /// LOCAL FORK: the directory this terminal's session was started in, which is its
    /// working directory until the shell reports one.
    pub fn startup_directory(&self) -> Option<String> {
        let startup_path = self.model.lock().session_startup_path();
        startup_path
            .or_else(dirs::home_dir)
            .map(|path| path.to_string_lossy().into_owned())
    }

    pub fn terminal_title_from_shell(&self) -> String {
        let model = self.model.lock();
        let fallback_title = model.shell_launch_state().display_name().to_owned();
        model
            .terminal_title()
            .filter(|title| !title.trim().is_empty())
            .unwrap_or(fallback_title)
    }

    pub fn current_git_branch(&self, ctx: &AppContext) -> Option<String> {
        self.prompt_chip_value(&ContextChipKind::ShellGitBranch, ctx)
            .or_else(|| {
                self.git_status_metadata(ctx)
                    .map(|metadata| metadata.current_branch_name.clone())
                    .filter(|branch| !branch.trim().is_empty())
            })
            .or_else(|| self.restored_tab_row.as_ref()?.git_branch.clone())
    }

    /// LOCAL FORK: the shell's title as the tab list shows it. Like
    /// [`Self::terminal_title_from_shell`], except that a restored terminal whose shell has
    /// not set a title yet answers with the one saved with its session, not with the shell's
    /// name, which the row would show for a moment and then replace.
    pub fn tab_row_shell_title(&self) -> String {
        let model = self.model.lock();
        if let Some(title) = model
            .terminal_title()
            .filter(|title| !title.trim().is_empty())
        {
            return title;
        }
        match &self.restored_tab_row {
            Some(row) => row.shell_title.clone().unwrap_or_default(),
            None => model.shell_launch_state().display_name().to_owned(),
        }
    }

    /// LOCAL FORK: draws this terminal's row in the tab list from `row` until the terminal
    /// has its own values. Called for a terminal restored from a saved session.
    pub fn set_restored_tab_row(&mut self, row: TabRowSnapshot) {
        self.restored_tab_row = Some(row);
    }

    /// LOCAL FORK: what this terminal's row in the tab list shows, to be saved with the
    /// session.
    pub fn tab_row_snapshot(&self, ctx: &AppContext) -> TabRowSnapshot {
        TabRowSnapshot {
            git_branch: self.current_git_branch(ctx),
            // A running program's title is not the one the shell will have after a
            // restore, when nothing is running.
            shell_title: (!self.is_long_running_and_user_controlled())
                .then(|| self.tab_row_shell_title()),
            last_command: self.last_completed_command_text(),
        }
    }

    pub fn last_completed_command_text(&self) -> Option<String> {
        self.last_completed_command_in_blocks().or_else(|| {
            self.restored_tab_row
                .as_ref()
                .and_then(|row| row.last_command.clone())
        })
    }

    fn last_completed_command_in_blocks(&self) -> Option<String> {
        let model = self.model.lock();
        model.block_list().blocks().iter().rev().find_map(|block| {
            if block.finished()
                && !block.is_background()
                && !block.is_static()
                && (block.bootstrap_stage().is_done() || block.is_restored())
            {
                let cmd = block.command_to_string();
                if cmd.trim().is_empty() {
                    None
                } else {
                    Some(cmd)
                }
            } else {
                None
            }
        })
    }

    pub fn terminal_title_text(&self) -> String {
        if !self.terminal_title.trim().is_empty() {
            return self.terminal_title.clone();
        }
        self.terminal_title_from_shell()
    }

    pub fn current_pull_request_url(&self, ctx: &AppContext) -> Option<String> {
        self.current_prompt
            .as_ref(ctx)
            .latest_chip_value(&ContextChipKind::GithubPullRequest, ctx)
            .map(|v| v.to_string())
            .filter(|value| !value.trim().is_empty())
    }

    pub fn current_diff_line_changes(&self, ctx: &AppContext) -> Option<GitLineChanges> {
        // Prefer the externally-updated GitRepoStatusModel (local filesystem
        // watcher or remote daemon push receiver) over parsing the raw shell
        // chip output. This matches the preference order used by the prompt
        // chip display (display.rs) and agent footer (chips.rs).
        let from_model = self
            .git_status_metadata(ctx)
            .map(|metadata| GitLineChanges::from_diff_stats(&metadata.stats_against_head));

        from_model
            .or_else(|| {
                git_line_changes_from_chips(&self.current_prompt.as_ref(ctx).agent_view_chips(ctx))
            })
            .filter(|line_changes| {
                line_changes.files_changed > 0
                    || line_changes.lines_added > 0
                    || line_changes.lines_removed > 0
            })
    }
}
