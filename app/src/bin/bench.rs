//! WarpNine with a scripted driver and stage timestamps, for measuring latency.
//!
//! Built only with the `bench` feature. It is a different app from the installed one:
//! its own bundle id, log file and data profile, no keychain, no login item, and it
//! never reads or writes the installed app's directories.
//!
//! With `WARP_BENCH_SCENARIO` set it runs hidden: the window is never shown, cannot
//! take focus, and the process exits if the system activates it anyway. Without it, it
//! runs as the ordinary app (visible, typed into by hand), which is the only way to
//! record on-glass times. Either way `WARP_LATENCY_TRACE` names the file that receives
//! the timestamps; `script/bench` drives this binary and reads that file.

use std::sync::Arc;
use std::time::Duration;

use anyhow::Result;
use serde::Deserialize;
use warp::integration_testing::terminal::util::ExpectedExitStatus;
use warp::integration_testing::terminal::{
    assert_active_block_received_precmd, assert_command_executed,
    assert_single_terminal_in_tab_bootstrapped, execute_command_for_single_terminal_in_tab,
    execute_long_running_command, wait_until_bootstrapped_single_pane_for_tab,
};
use warp::integration_testing::view_getters::workspace_view;
use warp::integration_testing::workspace::assert_tab_count;
use warp::workspace::WorkspaceAction;
use warp::workspace::tab_activity::TabMarker;
use warp::workspace::tab_group::TabGroupId;
use warp::workspace::tab_settings::IdleTabsKeepRecent;
use warp_core::AppId;
use warp_core::channel::{Channel, ChannelConfig, ChannelState, OzConfig, WarpServerConfig};
use warpui::integration::{Builder, TestStep};
use warpui::latency::{self, Note};
use warpui::{App, WindowId};

fn main() -> Result<()> {
    ChannelState::set(ChannelState::new(
        Channel::Oss,
        ChannelConfig {
            app_id: AppId::new("dev", "warp", "WarpNineBench"),
            logfile_name: "warp-nine-bench.log".into(),
            server_config: WarpServerConfig::production(),
            oz_config: OzConfig::production(),
            telemetry_config: None,
            crash_reporting_config: None,
            autoupdate_config: None,
            mcp_static_config: None,
        },
    ));

    // The app starts itself again with arguments for its helper processes (the terminal
    // server, for one). Those take the ordinary entry point and are not traced.
    if std::env::args_os().len() > 1 {
        return warp::run();
    }

    latency::init();
    latency::note(Note::ProcessStart);

    // Draw for real. This binary is built on the test driver's feature, under which a
    // window gets no renderer at all unless this is set, and that holds for the visible
    // copy as much as for a driven run.
    // SAFETY: no other thread exists yet.
    unsafe { std::env::set_var("WARPUI_USE_REAL_DISPLAY_IN_INTEGRATION_TESTS", "1") };

    let Ok(scenario) = std::env::var("WARP_BENCH_SCENARIO") else {
        return warp::run();
    };

    // A driven run draws in a window nobody can see or focus.
    let (width, height) = window_size();
    warpui::platform::mac::set_bench_hidden(width, height);

    let driver = scenario_steps(&scenario)
        .into_iter()
        .fold(
            Builder::new(std::env::temp_dir())
                // The driver deletes its root directory when it finishes. Give it a fresh
                // temporary one of its own, and never let it redirect HOME.
                .use_tmp_filesystem_for_test_root_directory()
                .with_timeout(Duration::from_secs(env_u64("WARP_BENCH_TIMEOUT_SECS", 240))),
            Builder::with_step,
        )
        .build(&scenario, false);

    warp::run_integration_test(driver)
}

fn env_u64(name: &str, default: u64) -> u64 {
    std::env::var(name)
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(default)
}

/// The hidden window's size in points, from `WARP_BENCH_WINDOW=<width>x<height>`.
fn window_size() -> (f64, f64) {
    std::env::var("WARP_BENCH_WINDOW")
        .ok()
        .and_then(|value| {
            let (width, height) = value.split_once('x')?;
            Some((width.parse().ok()?, height.parse().ok()?))
        })
        .unwrap_or((1600.0, 1000.0))
}

/// Where the scenarios that take pictures put them.
fn shots_directory() -> std::path::PathBuf {
    std::path::PathBuf::from(
        std::env::var("WARP_BENCH_SHOTS").expect("this scenario needs WARP_BENCH_SHOTS"),
    )
}

/// A step that only records `text` in the trace.
fn label(text: &'static str) -> TestStep {
    TestStep::new(text).with_setup(move |_| latency::label(text))
}

/// Gaps between keys, chosen so that successive keys land at different points of a
/// 60 Hz or 120 Hz refresh interval.
const KEY_GAPS_MS: [u64; 7] = [47, 53, 59, 61, 67, 71, 73];

fn key_gap(index: u64) -> Duration {
    Duration::from_millis(KEY_GAPS_MS[index as usize % KEY_GAPS_MS.len()])
}

/// Keys typed into a program that is running in the terminal.
fn keys_to_running_program(count: u64) -> Vec<TestStep> {
    (0..count)
        .map(|index| {
            let key = char::from(b'a' + (index % 26) as u8).to_string();
            TestStep::new("key")
                .with_setup(|_| latency::label("key"))
                .with_keystrokes(&[key])
                .set_post_step_pause(key_gap(index))
        })
        .collect()
}

/// Dispatches `action` to the window's workspace, as a menu item or a click would.
fn dispatch_to_workspace(app: &mut App, window_id: WindowId, action: WorkspaceAction) {
    let workspace = workspace_view(app, window_id);
    app.update(|ctx| {
        ctx.dispatch_typed_action_for_view(window_id, workspace.id(), &action);
    });
}

/// What the `showcase` scenario sets up: read from the file `WARP_BENCH_SHOWCASE`
/// names, which `script/bench` writes along with the made-up projects it refers to.
#[derive(Deserialize)]
struct Showcase {
    tabs: Vec<ShowcaseTab>,
    /// The tab left in front.
    active: usize,
    /// The picture's file name, in the directory `WARP_BENCH_SHOTS` names.
    picture: String,
    /// Whether the Idle group is open. It starts folded.
    #[serde(default)]
    idle_expanded: bool,
}

#[derive(Deserialize)]
struct ShowcaseTab {
    name: String,
    /// Typed into the tab's shell, one after another.
    #[serde(default)]
    commands: Vec<String>,
    /// Neighbouring tabs with the same group name become one group.
    #[serde(default)]
    group: Option<String>,
    /// Whether the tab's group is folded. Read from the group's first tab.
    #[serde(default)]
    group_collapsed: bool,
    /// How many days ago the tab was last used.
    #[serde(default)]
    days_idle: i64,
    #[serde(default)]
    marker: ShowcaseMarker,
}

#[derive(Clone, Copy, Default, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
enum ShowcaseMarker {
    #[default]
    None,
    Unseen,
    Working,
    NeedsYou,
}

/// The steps of the `showcase` scenario, after the first tab is at its prompt.
fn showcase_steps() -> Vec<TestStep> {
    let path = std::env::var("WARP_BENCH_SHOWCASE")
        .expect("the showcase scenario needs WARP_BENCH_SHOWCASE");
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("could not read {path}: {error}"));
    let showcase: Arc<Showcase> = Arc::new(
        serde_json::from_str(&text)
            .unwrap_or_else(|error| panic!("{path} is not a showcase description: {error}")),
    );
    let mut steps = Vec::new();

    for index in 1..showcase.tabs.len() {
        steps.push(
            TestStep::new("new tab")
                .with_action(|app, window_id, _| {
                    dispatch_to_workspace(app, window_id, WorkspaceAction::AddDefaultTab);
                })
                .set_timeout(Duration::from_secs(20))
                .add_named_assertion("the tab exists", assert_tab_count(index + 1))
                .add_named_assertion("new tab is at its prompt", move |app, window_id| {
                    assert_single_terminal_in_tab_bootstrapped(app, window_id, index)
                })
                .set_post_step_pause(Duration::from_millis(200)),
        );
    }

    for (index, tab) in showcase.tabs.iter().enumerate() {
        if tab.commands.is_empty() {
            continue;
        }
        steps.push(
            TestStep::new("go to a tab")
                .with_action(move |app, window_id, _| {
                    dispatch_to_workspace(app, window_id, WorkspaceAction::ActivateTab(index));
                })
                .set_post_step_pause(Duration::from_millis(300)),
        );
        for command in &tab.commands {
            steps.push(
                TestStep::new("run a command in it")
                    .with_typed_characters(&[command.as_str()])
                    .with_keystrokes(&["enter"])
                    .set_post_step_pause(Duration::from_millis(800)),
            );
        }
    }

    let arrangement = showcase.clone();
    steps.push(
        TestStep::new("name the tabs, make the groups, age the idle tabs")
            .with_action(move |app, window_id, _| {
                let workspace = workspace_view(app, window_id);
                for (index, tab) in arrangement.tabs.iter().enumerate() {
                    dispatch_to_workspace(app, window_id, WorkspaceAction::ActivateTab(index));
                    dispatch_to_workspace(
                        app,
                        window_id,
                        WorkspaceAction::SetActiveTabName(tab.name.clone()),
                    );
                }
                // A group is made from its first tab and takes the tabs after it that name
                // the same group. They are already next to each other, so no tab moves.
                let mut folded = Vec::new();
                let mut current: Option<(&str, TabGroupId)> = None;
                for (index, tab) in arrangement.tabs.iter().enumerate() {
                    let Some(name) = tab.group.as_deref() else {
                        current = None;
                        continue;
                    };
                    if let Some((_, group_id)) = current.filter(|(open, _)| *open == name) {
                        dispatch_to_workspace(
                            app,
                            window_id,
                            WorkspaceAction::MoveTabToGroup {
                                tab_index: index,
                                group_id,
                            },
                        );
                        continue;
                    }
                    dispatch_to_workspace(
                        app,
                        window_id,
                        WorkspaceAction::NewTabGroupFromTab(index),
                    );
                    let Some(group_id) =
                        workspace.read(app, |workspace, _| workspace.tab_group_id(index))
                    else {
                        panic!("tab {index} should be in the group just made from it");
                    };
                    workspace.update(app, |workspace, ctx| {
                        workspace.set_tab_group_name(group_id, name.to_owned(), ctx);
                    });
                    if tab.group_collapsed {
                        folded.push(group_id);
                    }
                    current = Some((name, group_id));
                }
                dispatch_to_workspace(
                    app,
                    window_id,
                    WorkspaceAction::ActivateTab(arrangement.active),
                );
                for group_id in folded {
                    dispatch_to_workspace(
                        app,
                        window_id,
                        WorkspaceAction::ToggleTabGroupCollapsed(group_id),
                    );
                }
                dispatch_to_workspace(app, window_id, WorkspaceAction::OpenVerticalTabsPanel);
                if arrangement.idle_expanded {
                    dispatch_to_workspace(app, window_id, WorkspaceAction::ToggleIdleTabsCollapsed);
                }
                let now = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(0, |elapsed| elapsed.as_secs() as i64);
                workspace.update(app, |workspace, ctx| {
                    for (index, tab) in arrangement.tabs.iter().enumerate() {
                        if tab.days_idle > 0 {
                            let age = tab.days_idle * 24 * 60 * 60;
                            workspace.set_tab_last_used_at(index, now - age);
                        }
                        // Output that will have gone quiet by the time of the picture.
                        match tab.marker {
                            ShowcaseMarker::Unseen => {
                                workspace.record_tab_activity(index, TabMarker::Working, ctx)
                            }
                            ShowcaseMarker::NeedsYou => {
                                workspace.record_tab_activity(index, TabMarker::NeedsYou, ctx)
                            }
                            ShowcaseMarker::None | ShowcaseMarker::Working => {}
                        }
                    }
                    ctx.notify();
                });
            })
            // Long enough for the output recorded above to count as quiet.
            .set_post_step_pause(Duration::from_millis(3600)),
    );

    let working = showcase.clone();
    steps.push(
        TestStep::new("output in the tabs that are working now")
            .with_action(move |app, window_id, _| {
                workspace_view(app, window_id).update(app, |workspace, ctx| {
                    for (index, tab) in working.tabs.iter().enumerate() {
                        if tab.marker == ShowcaseMarker::Working {
                            workspace.record_tab_activity(index, TabMarker::Working, ctx);
                        }
                    }
                    ctx.notify();
                });
            })
            .set_post_step_pause(Duration::from_millis(300)),
    );
    steps.push(
        TestStep::new("picture: the showcase")
            .with_take_screenshot(
                shots_directory()
                    .join(&showcase.picture)
                    .to_string_lossy()
                    .into_owned(),
            )
            .set_post_step_pause(Duration::from_millis(300)),
    );
    steps
}

fn scenario_steps(scenario: &str) -> Vec<TestStep> {
    let count = env_u64("WARP_BENCH_COUNT", 100);
    if scenario == "restore" {
        // Start from a saved session. Which tab is in front is not known here, so give
        // the app `count` seconds to bring it to its prompt; the trace has the times.
        return vec![
            label("restoring").set_post_step_pause(Duration::from_secs(count)),
            label("done").set_post_step_pause(Duration::from_millis(600)),
        ];
    }
    if scenario == "tabrestore" {
        // Start from the session the `tabsave` scenario left, and picture the vertical
        // tabs panel while the background tabs' terminals are built: the rows should look
        // the same in the first picture as in the last.
        let shots = shots_directory();
        let mut steps = vec![label("restoring").with_action(|app, window_id, _| {
            dispatch_to_workspace(app, window_id, WorkspaceAction::OpenVerticalTabsPanel);
        })];
        for index in 0..20 {
            let path = shots.join(format!("restore-{index:02}.png"));
            steps.push(
                TestStep::new("picture: restoring")
                    .with_take_screenshot(path.to_string_lossy().into_owned())
                    .set_post_step_pause(Duration::from_millis(220)),
            );
        }
        steps.push(label("done").set_post_step_pause(Duration::from_millis(600)));
        return steps;
    }
    let mut steps = vec![
        wait_until_bootstrapped_single_pane_for_tab(0),
        label("ready"),
    ];

    match scenario {
        // Start to prompt; the trace already has everything.
        "launch" => {}

        // Enter to the next prompt, with a builtin that does nothing.
        "enter" => {
            for index in 0..count {
                let command = format!(": {index}");
                steps.push(
                    TestStep::new("type command")
                        .with_typed_characters(&[&command])
                        .set_post_step_pause(Duration::from_millis(40)),
                );
                steps.push(
                    TestStep::new("enter")
                        .with_setup(|_| latency::label("enter"))
                        .with_keystrokes(&["enter"])
                        .add_named_assertion("command ran", assert_command_executed(0, 0, command))
                        .add_named_assertion(
                            "next prompt",
                            assert_active_block_received_precmd(0, 0),
                        )
                        .set_post_step_pause(Duration::from_millis(60)),
                );
            }
        }

        // A key typed into `cat`: the tty echoes it straight back.
        "cat" => {
            steps.push(execute_long_running_command(0, "cat".to_owned()));
            steps.push(label("settle").set_post_step_pause(Duration::from_millis(500)));
            steps.extend(keys_to_running_program(count));
        }

        // A key typed into a raw-mode program that answers in two parts, an echo and
        // then a redraw. `WARP_BENCH_HELPER` is the command line that starts it.
        "raw" => {
            let helper = std::env::var("WARP_BENCH_HELPER")
                .expect("the raw scenario needs WARP_BENCH_HELPER");
            steps.push(execute_long_running_command(0, helper));
            steps.push(label("settle").set_post_step_pause(Duration::from_millis(1500)));
            steps.extend(keys_to_running_program(count));
        }

        // A new tab, to its prompt.
        "newtab" => {
            for index in 0..count as usize {
                steps.push(
                    // Cmd-T is a menu shortcut, which a synthetic key does not reach, so
                    // the tab is opened by the action the menu item dispatches.
                    TestStep::new("new tab")
                        .with_action(|app, window_id, _| {
                            let workspace = workspace_view(app, window_id);
                            latency::label("newtab");
                            app.update(|ctx| {
                                ctx.dispatch_typed_action_for_view(
                                    window_id,
                                    workspace.id(),
                                    &WorkspaceAction::AddDefaultTab,
                                );
                            });
                        })
                        .set_timeout(Duration::from_secs(20))
                        .add_named_assertion("the tab exists", assert_tab_count(index + 2))
                        .add_named_assertion("new tab is at its prompt", move |app, window_id| {
                            assert_single_terminal_in_tab_bootstrapped(app, window_id, index + 1)
                        })
                        .set_post_step_pause(Duration::from_millis(400)),
                );
            }
        }

        // Characters typed at the prompt, into the input editor.
        "input" => {
            let text = "git log --oneline --graph --decorate origin/main..HEAD -- app/src";
            for index in 0..count {
                let position = index as usize % (text.len() + 1);
                if position == text.len() {
                    // End of the line: clear it and start again.
                    steps.push(
                        TestStep::new("clear line")
                            .with_keystrokes(&["ctrl-c"])
                            .set_post_step_pause(Duration::from_millis(300)),
                    );
                    continue;
                }
                let character = &text[position..position + 1];
                steps.push(
                    TestStep::new("input")
                        .with_setup(|_| latency::label("input"))
                        .with_typed_characters(&[character])
                        .set_post_step_pause(key_gap(index)),
                );
            }
        }

        // `cat` of a large file, to its last byte. `WARP_BENCH_FILE` is the file.
        "throughput" => {
            let file = std::env::var("WARP_BENCH_FILE")
                .expect("the throughput scenario needs WARP_BENCH_FILE");
            for _ in 0..count {
                steps.push(label("throughput"));
                steps.push(
                    execute_command_for_single_terminal_in_tab(
                        0,
                        format!("cat {file}"),
                        ExpectedExitStatus::Success,
                        (),
                    )
                    .set_timeout(Duration::from_secs(120)),
                );
            }
        }

        // Not a measurement: named tabs in the vertical tabs panel, some of them backdated
        // so that they are idle, with a picture of the window at each stage. The pictures
        // go to the directory `WARP_BENCH_SHOTS` names.
        "tabpanel" => {
            let shots = shots_directory();
            let shot = move |name: &str| shots.join(name).to_string_lossy().into_owned();
            const NAMES: [&str; 7] = [
                "WARP",
                "PITCHY",
                "SONORE",
                "EXPRESSION",
                "THEORY",
                "MEDIA",
                "SITE",
            ];
            for index in 1..NAMES.len() {
                steps.push(
                    TestStep::new("new tab")
                        .with_action(|app, window_id, _| {
                            dispatch_to_workspace(app, window_id, WorkspaceAction::AddDefaultTab);
                        })
                        .set_timeout(Duration::from_secs(20))
                        .add_named_assertion("the tab exists", assert_tab_count(index + 1))
                        .add_named_assertion("new tab is at its prompt", move |app, window_id| {
                            assert_single_terminal_in_tab_bootstrapped(app, window_id, index)
                        })
                        .set_post_step_pause(Duration::from_millis(200)),
                );
            }
            steps.push(
                TestStep::new("name the tabs and age four of them")
                    .with_action(|app, window_id, _| {
                        for (index, name) in NAMES.into_iter().enumerate() {
                            dispatch_to_workspace(
                                app,
                                window_id,
                                WorkspaceAction::ActivateTab(index),
                            );
                            dispatch_to_workspace(
                                app,
                                window_id,
                                WorkspaceAction::SetActiveTabName(name.to_owned()),
                            );
                        }
                        dispatch_to_workspace(app, window_id, WorkspaceAction::ActivateTab(0));
                        dispatch_to_workspace(
                            app,
                            window_id,
                            WorkspaceAction::OpenVerticalTabsPanel,
                        );
                        // Tabs 3 to 6 were last used one to four days ago. With no recent
                        // tabs kept, all four are idle.
                        dispatch_to_workspace(
                            app,
                            window_id,
                            WorkspaceAction::SetIdleTabsKeepRecent(IdleTabsKeepRecent::None),
                        );
                        let now = std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .map_or(0, |elapsed| elapsed.as_secs() as i64);
                        workspace_view(app, window_id).update(app, |workspace, ctx| {
                            for (days, index) in (3..NAMES.len()).enumerate() {
                                let age = (days as i64 + 1) * 24 * 60 * 60;
                                workspace.set_tab_last_used_at(index, now - age);
                            }
                            // Output in tab 1 now, which will have gone quiet by the time
                            // the markers are pictured.
                            workspace.record_tab_activity(1, TabMarker::Working, ctx);
                            ctx.notify();
                        });
                    })
                    .set_post_step_pause(Duration::from_millis(500)),
            );
            steps.push(
                TestStep::new("picture: Idle group collapsed")
                    .with_take_screenshot(shot("idle-collapsed.png"))
                    .set_post_step_pause(Duration::from_millis(300)),
            );
            steps.push(
                TestStep::new("expand the Idle group")
                    .with_action(|app, window_id, _| {
                        dispatch_to_workspace(
                            app,
                            window_id,
                            WorkspaceAction::ToggleIdleTabsCollapsed,
                        );
                    })
                    .set_post_step_pause(Duration::from_millis(300)),
            );
            steps.push(
                TestStep::new("picture: Idle group expanded")
                    .with_take_screenshot(shot("idle-expanded.png"))
                    .set_post_step_pause(Duration::from_millis(300)),
            );
            steps.push(
                TestStep::new("markers: tab 2 working, tab 5 asking for attention")
                    .with_action(|app, window_id, _| {
                        workspace_view(app, window_id).update(app, |workspace, ctx| {
                            workspace.record_tab_activity(2, TabMarker::Working, ctx);
                            workspace.record_tab_activity(5, TabMarker::NeedsYou, ctx);
                            ctx.notify();
                        });
                    })
                    // Long enough for tab 1's output, recorded earlier, to count as quiet.
                    .set_post_step_pause(Duration::from_millis(2600)),
            );
            steps.push(
                TestStep::new("refresh tab 2's output")
                    .with_action(|app, window_id, _| {
                        workspace_view(app, window_id).update(app, |workspace, ctx| {
                            workspace.record_tab_activity(2, TabMarker::Working, ctx);
                            ctx.notify();
                        });
                    })
                    .set_post_step_pause(Duration::from_millis(200)),
            );
            steps.push(
                TestStep::new("picture: markers")
                    .with_take_screenshot(shot("markers.png"))
                    .set_post_step_pause(Duration::from_millis(300)),
            );
            steps.push(
                TestStep::new("keep the four most recent tabs")
                    .with_action(|app, window_id, _| {
                        dispatch_to_workspace(
                            app,
                            window_id,
                            WorkspaceAction::SetIdleTabsKeepRecent(IdleTabsKeepRecent::Four),
                        );
                    })
                    .set_post_step_pause(Duration::from_millis(300)),
            );
            steps.push(
                TestStep::new("picture: four recent tabs kept")
                    .with_take_screenshot(shot("keep-recent.png"))
                    .set_post_step_pause(Duration::from_millis(300)),
            );
            steps.push(
                TestStep::new("group the first three tabs and collapse the group")
                    .with_action(|app, window_id, _| {
                        dispatch_to_workspace(
                            app,
                            window_id,
                            WorkspaceAction::NewTabGroupFromTab(0),
                        );
                        let workspace = workspace_view(app, window_id);
                        let Some(group_id) =
                            workspace.read(app, |workspace, _| workspace.tab_group_id(0))
                        else {
                            panic!("the first tab should be in the group just made from it");
                        };
                        for tab_index in 1..3 {
                            dispatch_to_workspace(
                                app,
                                window_id,
                                WorkspaceAction::MoveTabToGroup {
                                    tab_index,
                                    group_id,
                                },
                            );
                        }
                        dispatch_to_workspace(
                            app,
                            window_id,
                            WorkspaceAction::ToggleTabGroupCollapsed(group_id),
                        );
                        // The Idle group was expanded earlier; fold it again. With no recent
                        // tabs kept, the aged tabs are back in it.
                        dispatch_to_workspace(
                            app,
                            window_id,
                            WorkspaceAction::ToggleIdleTabsCollapsed,
                        );
                        dispatch_to_workspace(
                            app,
                            window_id,
                            WorkspaceAction::SetIdleTabsKeepRecent(IdleTabsKeepRecent::None),
                        );
                    })
                    .set_post_step_pause(Duration::from_millis(300)),
            );
            steps.push(
                TestStep::new("picture: a collapsed group and the collapsed Idle group")
                    .with_take_screenshot(shot("groups-collapsed.png"))
                    .set_post_step_pause(Duration::from_millis(300)),
            );
            steps.push(
                TestStep::new("use an idle tab, open the panel's settings")
                    .with_action(|app, window_id, _| {
                        dispatch_to_workspace(app, window_id, WorkspaceAction::ActivateTab(4));
                        dispatch_to_workspace(
                            app,
                            window_id,
                            WorkspaceAction::ToggleVerticalTabsSettingsPopup,
                        );
                    })
                    .set_post_step_pause(Duration::from_millis(300)),
            );
            steps.push(
                TestStep::new("picture: one tab used again, settings open")
                    .with_take_screenshot(shot("idle-promoted-settings.png"))
                    .set_post_step_pause(Duration::from_millis(300)),
            );
        }

        // Not a measurement: leaves a saved session of twelve tabs for `tabrestore`. Most
        // are named, as a real list is; four are in the directory `WARP_BENCH_DIR` names,
        // so that their rows have a branch to show, one of them unnamed, so that its title
        // is its last command; and three are in a collapsed group.
        "tabsave" => {
            const TAB_COUNT: usize = 12;
            const NAMES: [&str; 9] = [
                "WARP",
                "PITCHY",
                "SONORE",
                "EXPRESSION",
                "THEORY",
                "MEDIA",
                "SITE",
                "NOTES",
                "SCRATCH",
            ];
            let directory =
                std::env::var("WARP_BENCH_DIR").expect("the tabsave scenario needs WARP_BENCH_DIR");
            for index in 1..TAB_COUNT {
                steps.push(
                    TestStep::new("new tab")
                        .with_action(|app, window_id, _| {
                            dispatch_to_workspace(app, window_id, WorkspaceAction::AddDefaultTab);
                        })
                        .set_timeout(Duration::from_secs(20))
                        .add_named_assertion("the tab exists", assert_tab_count(index + 1))
                        .add_named_assertion("new tab is at its prompt", move |app, window_id| {
                            assert_single_terminal_in_tab_bootstrapped(app, window_id, index)
                        })
                        .set_post_step_pause(Duration::from_millis(200)),
                );
            }
            for index in [1, 2, 3, 9] {
                let command = format!("cd {directory}");
                steps.push(
                    TestStep::new("go to a tab")
                        .with_action(move |app, window_id, _| {
                            dispatch_to_workspace(
                                app,
                                window_id,
                                WorkspaceAction::ActivateTab(index),
                            );
                        })
                        .set_post_step_pause(Duration::from_millis(300)),
                );
                steps.push(
                    TestStep::new("change its directory")
                        .with_typed_characters(&[&command])
                        .with_keystrokes(&["enter"])
                        .set_post_step_pause(Duration::from_millis(700)),
                );
            }
            steps.push(
                TestStep::new("name the tabs, open the panel")
                    .with_action(|app, window_id, _| {
                        for (index, name) in NAMES.into_iter().enumerate() {
                            dispatch_to_workspace(
                                app,
                                window_id,
                                WorkspaceAction::ActivateTab(index),
                            );
                            dispatch_to_workspace(
                                app,
                                window_id,
                                WorkspaceAction::SetActiveTabName(name.to_owned()),
                            );
                        }
                        // A collapsed group away from the active tab, which a restore
                        // should bring back collapsed.
                        dispatch_to_workspace(
                            app,
                            window_id,
                            WorkspaceAction::NewTabGroupFromTab(5),
                        );
                        let workspace = workspace_view(app, window_id);
                        let Some(group_id) =
                            workspace.read(app, |workspace, _| workspace.tab_group_id(5))
                        else {
                            panic!("the sixth tab should be in the group just made from it");
                        };
                        for tab_index in 6..8 {
                            dispatch_to_workspace(
                                app,
                                window_id,
                                WorkspaceAction::MoveTabToGroup {
                                    tab_index,
                                    group_id,
                                },
                            );
                        }
                        dispatch_to_workspace(
                            app,
                            window_id,
                            WorkspaceAction::ToggleTabGroupCollapsed(group_id),
                        );
                        dispatch_to_workspace(app, window_id, WorkspaceAction::ActivateTab(0));
                        dispatch_to_workspace(
                            app,
                            window_id,
                            WorkspaceAction::OpenVerticalTabsPanel,
                        );
                    })
                    // Long enough for the session to be written.
                    .set_post_step_pause(Duration::from_secs(3)),
            );
        }

        // Not a measurement: the picture in the README. Made-up projects in named tabs,
        // some of them in groups, some idle, some with markers, as the file
        // `WARP_BENCH_SHOWCASE` names describes them.
        "showcase" => steps.extend(showcase_steps()),

        other => panic!("unknown WARP_BENCH_SCENARIO {other:?}"),
    }

    // Leave time for the last frames and for the trace to reach its file.
    steps.push(label("done").set_post_step_pause(Duration::from_millis(600)));
    steps
}
