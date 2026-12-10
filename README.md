# WarpNine

A personal fork of [Warp](https://github.com/warpdotdev/warp) with the account
system, coding agent, and cloud backend removed. The app bundle drops from 857 MB to
78 MB. There is no sign-in and no telemetry.

Not affiliated with or endorsed by Warp Dev, Inc.

## Download

| | For | Size | Minimum OS |
|---|---|---|---|
| **[WarpNine-arm64.dmg](https://github.com/dxmachina/warp-nine/releases/latest/download/WarpNine-arm64.dmg)** | Apple Silicon | 32 MB | macOS 11.0 |
| **[WarpNine-x86_64.dmg](https://github.com/dxmachina/warp-nine/releases/latest/download/WarpNine-x86_64.dmg)** | Intel | 35 MB | macOS 10.14 |
| **[WarpNineSetup.exe](https://github.com/dxmachina/warp-nine/releases/latest/download/WarpNineSetup.exe)** | Windows x64 | 33 MB | Windows 10 |

Open the image and drag WarpNine to Applications. The build is Developer ID signed
and notarized, so it opens without a Gatekeeper prompt. To verify a download, run
`spctl -a -vvv -t exec /Volumes/WarpNine/WarpNine.app` and check for
`source=Notarized Developer ID`. Per-build checksums are on the
[release page](https://github.com/dxmachina/warp-nine/releases/latest).

The Windows installer is built from the same commit as the disk images. It is not
code-signed, so SmartScreen warns on first run (More info, then Run anyway); its
SHA-256 is on the release page. It installs per-user by default (a dialog offers
all-users) and has only been exercised on one Windows 11 machine.

## What it is

Warp's terminal: blocks and the block list, themes, Warpify shell integration, local
completions (496 command specs), workflows, keybindings, settings, the code editor
without syntax highlighting, and secret detection in terminal output.

Sign-in, the agent, Warp Drive, shared sessions, the SSH remote server, settings
sync, notifications, and onboarding are deleted rather than disabled.

## What was added

Five things for keeping a long list of vertical tabs usable. The badges and the Idle
group can be turned off in the panel's settings popup or from the Command Palette.

- **Open folder in Finder** (Explorer on Windows). A tab's context menu, and
  `alt-cmd-R` for the active tab, open the session's working directory in the file
  manager.
- **Project badges.** A terminal tab shows the initials of its name, or of its
  folder if it has no name, on a colour derived from that, in place of the terminal
  icon every tab used to share. A colour picked by hand wins. A collapsed group
  shows its members' colours as a block of small squares at the end of its header,
  and its chevron points right.
- **Idle group.** A tab not used for a while (8 hours by default) folds into a
  collapsed Idle group at the bottom of the list. The most recently used tabs (8 by
  default) always stay out, so a night away does not fold everything. Pinned tabs,
  grouped tabs, and tabs with something to report stay out too. Using an idle tab
  puts it back where it was. A tab's last use is saved with the session, and so is
  whether the group was folded.
- **Activity markers.** A dot on a background tab's icon: a ring while a command is
  producing output, a solid dot for output not yet seen, and a yellow dot when a
  program rang the bell or sent a notification.
- **A list that holds still at launch.** Restored tabs are drawn at their final
  size, badge and text from the first frame, from what was saved with the session,
  instead of growing and changing as each terminal is built. Collapsed groups stay
  collapsed across restarts.

The app also has its own icon, a block cursor trailing three streaks, in place of
upstream's glyph. Its source is the Icon Composer document in
`app/channels/oss/icon/AppIcon.icon`.

## Limitations

- Nobody supports this build. It is signed so that it opens cleanly, not because
  anyone stands behind it.
- Whole subsystems are deleted, so rebasing on upstream gets harder over time.
- macOS is the primary platform. Both architectures build, but only arm64 is used
  daily. The Intel build has been verified as far as a notarized launch under
  Rosetta and has never run on Intel hardware. Windows x64 builds from the same
  commit and runs on one Windows 11 machine, but is unsigned and much less
  exercised; the Explorer entry is untried there. Linux code is present but unexercised.
- Telemetry and crash reporting are compiled out and verified in the logs, but this
  is one person's fork and has not been audited.

## Size

| | Stock Warp | WarpNine |
|---|---|---|
| App bundle | 857 MB | **78 MB** arm64 / 84 MB Intel |
| Disk image | n/a | 31 MB arm64 / 34 MB Intel |
| Architectures | one fat binary | two single-arch builds |
| `__text` (code) | 126 MB | 33 MB |
| `__const` (data) | 167 MB | 41 MB |
| Unwinding tables | 25 MB | 0.2 MB |
| `__LINKEDIT` (symbols) | ~75 MB | 0.4 MB |
| Login wall | yes | no |
| Telemetry | yes | no |
| Dock tile plugin | 4.4 MB, universal | removed |

Measured at `4e8698693`. The lever table below was measured at `3cb1ec862`;
excisions between the two commits account for about 2 MB, because deleting
call-path code removes lines rather than bytes. Dependencies dominate the binary.

The agent is not the main cost. Attributing symbol sizes in the stock binary to
their source modules puts the whole agent tree (`warp::ai` and the `ai`, `rmcp`,
`candle`, `tantivy`, `computer_use`, `input_classifier`, `tokenizers` crates) at
about 22 MB of a 395 MB arm64 slice. What actually cost the megabytes:

| Lever | Saved | Change |
|---|---|---|
| No fat binary | 426 MB | one default flipped; each image carries one slice |
| `debug = 0` + `strip = "symbols"` | ~90 MB | upstream keeps line tables for Sentry |
| Dropped 34 tree-sitter grammars | 51 MB | `arborium` features |
| Excluded onboarding imagery | 47 MB | `rust-embed` inlined 57 MB of PNGs uncompressed |
| `opt-level = "s"` | 26 MB | release defaults to `3`, which optimizes for speed |
| `panic = "abort"` | 25 MB | removes `__eh_frame` / `__gcc_except_tab` |
| Dropped the ONNX classifier | 17.5 MB | `bert_tiny_v3.onnx`, embedded to route shell-vs-agent input |
| Dropped 663 PowerShell specs | 5 MB | unreachable on macOS |

The onboarding imagery came from `crates/warp_assets`, which embeds
`app/assets/async` verbatim and uncompressed; the WASM and headless-CLI builds
already excluded it and the GUI build did not. The tree-sitter grammars served the
code editor and the agent's codebase indexer rather than the terminal, whose input
highlighting uses the completer's shell tokenizer.

Configuration alone would not have done this. Warp's cargo features are runtime
flags rather than compile gates: `app/src/features.rs` maps them onto
`FeatureFlag::set_enabled()` booleans, and `agent_mode` is a `#[cfg(feature = ...)]`
gate once in the tree. Turning a feature off usually hides UI while still compiling
it in. Most of the reduction above is build-profile and asset changes, which delete
no application code.

## Latency

Measured in the app on an M3 Max, `180d00cce` against `303272b45`, alternating the
two builds run by run. Times run to frame submission rather than to light on the
display, which an off-screen benchmark window cannot see. Most runs shared the
machine with an unrelated heavy job, which inflates the absolute times more than
the comparison.

| | Before | After |
|---|---|---|
| Restore a 32-pane, 22-tab session to its prompt | 3.7 s | 0.6 s |
| Launch to prompt, nothing to restore | 1.6 s | 0.87 s |
| Enter to next prompt, zsh without rc files | 111 ms | 11 ms |
| Enter to next prompt, zsh with oh-my-zsh | 134 ms | 35 ms |
| New tab to prompt, zsh without rc files | 414 ms | 134 ms |
| Keystroke to echo in `cat`, median / p90 | 3.7 / 17 ms | 1.6 / 8 ms |
| Keystroke to first echo in a full-screen program, median | 11.5 ms | 1.7 ms |
| Keystroke to settled redraw in a full-screen program | 27 ms | 15 ms |

Throughput is unchanged within noise (`cat` of 40 MB).

Most of the per-command cost was Warp's zsh integration. Its preexec and precmd
hooks escaped and hex-encoded every value they report by forking `sed`, `tr`, and
`od`, and looked up the git branch with two more forks and two `git` runs: about
nine processes per command, even for `true`. They now use parameter expansion and
`printf -v` and read the branch from `HEAD`, so an ordinary checkout starts no
processes at all, and every message they send is unchanged. The bash integration
still forks.

Restore built every tab's terminals before the first frame, and each re-parsed saved
output that wrapped every styled cell in its own escape sequence and reset (about
35 bytes per truecolor cell). Output is now saved with one style per run, older
output is compacted the first time it is restored, and background tabs are built
after the first frame, nearest first, once input has been idle for half a second.

Echo lost a frame in two places. Every key written to the PTY cleared the block
selection, even an empty one, and that redraw took the display's next refresh ahead
of the program's reply. PTY wakeups were also throttled to 60 Hz, which held back
the second half of a reply sent as an echo and then a redraw. Output that keeps
coming is still throttled to 60 wakeups a second.

Launch also no longer runs the login shell to read `PATH`, opens a read-only SQLite
connection per pane that nothing read, enumerates system fonts twice, or compiles 25
regexes for a command allowlist left over from the agent's settings.

### Measured again, 5 December 2026

With `script/bench` (see [Benchmarking](#benchmarking)), which records a timestamp at
each stage from the key event to the frame's command buffer. Same machine, again
sharing it with other work; medians, with the 90th percentile after the slash.

| | |
|---|---|
| Keystroke to echo frame in `cat` | 0.8 / 1.4 ms |
| Keystroke to frame at the prompt (the input editor) | 1.3 / 2.5 ms |
| Keystroke to first echo, then to the settled redraw, in a program that answers in two parts | 0.7 ms, then 12 ms |
| Enter to next prompt, own zsh configuration | 14 / 20 ms |
| New tab to prompt, zsh without rc files | 81 / 130 ms |
| Launch to prompt, nothing to restore | 0.36 s |
| Launch to prompt, a saved session of 45 shells | 0.45 to 0.70 s |
| `cat` of 40 MB | 10 s |

A key typed into a running program costs about 0.2 ms to reach the PTY and about
0.5 ms to lay out, paint and encode the frame that shows its echo. What is left
between a key and the screen is the display: frames are presented on the refresh, so
the first change after a pause is drawn at once and anything that follows within the
same refresh waits for the next one. That is the 12 ms above, and most of the 14 ms
after Enter (zsh itself takes 4 of them). Both displays this was measured on run at
60 Hz.

Launching into a saved session costs about 2 ms for each block restored in the front
tab before the first frame: 0.32 s to the first frame with 57 blocks there, 0.56 s
with 149. Bulk output is slow at about 4 MB/s, with the reader getting 1 KB from the
PTY at a time and the window redrawing about 13 times a second while it runs; the
main thread is idle for nearly all of it. Neither has been profiled yet.

Writing a log line for every dispatched action (one per keystroke, and nine tenths of
the log) made no measurable difference to any of these. Those lines are now debug
detail.

## What was removed

| | LOC | |
|---|---|---|
| The agent | ~220K | `app/src/ai` and the `ai`, `mcp`, `computer_use`, `input_classifier` crates, plus its settings pages, menu entries, toasts, account menu, and notification inbox |
| The SSH remote server | ~28.9K | `crates/remote_server` and `app/src/remote_server`: the helper binary installed on an SSH host from `app.warp.dev/download/cli`, its proxy and daemon launch modes, the install prompt and its setting, and the remote file tree, buffers, code review, global search and codebase index built on it |
| The cloud object write path | ~20.6K | the sync queue, live GraphQL mutations, thirteen `UpdateManager` methods |
| Shared sessions | ~19.1K | the collaborative terminal: `wss://sessions.app.warp.dev`, Reader / Executor / Full roles, CRDT-shared input, the `warp://shared_session/{id}` URI host |
| The onboarding crate | ~16.9K | guided tutorial, callout view, keybinding builder, HOA flow, Oz and OpenWarp launch modals |
| Warp Essentials | 3.4K | `app/src/resource_center`: tips, changelog feed, Docs/Slack/Feedback links |
| Sign-in | | the login wall, and the startup Keychain read that raised an OS prompt on every freshly signed build |
| Telemetry and crash reporting | | hard-off in `settings/privacy.rs`; upstream's force flag and `AgentModeAnalytics` override are ignored |
| The dock tile plugin | | 4.4 MB, shipped universal regardless of target arch, wrote `/tmp/warp_docktile_<timestamp>.log` on every init |
| Referral and changelog menu items | | one rendered as `<NO DESCRIPTION>` because its label lookup no longer resolved |
| Update checks | | off for the OSS channel, which has no update server; the app still asked `app.warp.dev` for a version at launch, for each window, and on every activation (about 3,300 failed requests in nine days) |
| The local HTTP server | | not started in the OSS build; it bound port 9282 on every launch so warp.dev pages could detect the install |

Several were already unreachable. Trash, Untrash, permanent delete, the notebook
edit baton, and drive sharing all sat behind a
`let Some(server_id) = ... else { return; }` that a locally created object cannot
satisfy, so those buttons were enabled and did nothing. Onboarding was unreachable
by three separate mechanisms while still being a default feature.

## What remains

SSH sessions use the wrapper-only warpification path. The types that carried a
remote location stay: `LocalOrRemotePath::Remote` is still matched in 19 files (the
file tree, working directories, code review, global search), but a session no
longer has a host id to build one from.

Notebooks cannot be separated. `app/src/notebooks/editor` is 14,340 of the
subsystem's 21,638 lines and is the application's rich-text editor, imported across
`code_review/` and `code/editor/`, so removing notebooks would take the in-app git
diff review with it.

`warp_server_client` (3,009 lines) and `warp_server_auth` (1,344) stay. They were
named as part of the cloud-object excision but are not gated on it: they back API
key management and crash reporting.

[`EXCISION_MANIFEST.md`](EXCISION_MANIFEST.md) records what each pass removed and
what it broke. `script/fork_separability` predicts removal cascades, but its
name-frequency signal once predicted a 24-file cascade for a type with no external
users.

## Building

Needs the pinned toolchain from `rust-toolchain.toml` (1.92.0). Homebrew's Rust
ignores the pin.

```bash
rustup toolchain install 1.92.0
cargo install cargo-bundle --git=https://github.com/burtonageo/cargo-bundle \
  --rev ae4c76e92c08774bf54ff077b1c52e3d1cd6c16d
cargo install --locked cargo-about@0.8.4

export PATH="$HOME/.cargo/bin:$PATH"
./script/macos/bundle --channel oss
# -> target/aarch64-apple-darwin/release-lto/bundle/osx/WarpNine.app
```

`script/release` produces a signed and notarized build instead. It checks both
credentials before the build, then mounts the finished image, copies the app out,
applies the quarantine attribute a browser would set, and confirms that copy still
validates.

```bash
./script/release                 # arm64
./script/release --arch x86_64   # Intel, cross-built; smoke test needs Rosetta
./script/release --arch both     # both, each fully verified before the next starts
./script/release --signed-only   # skip notarization
```

Images land in `target/release-lto/bundle/osx` named for their architecture. That
directory is not per-target, so the loose `.app` beside them is whichever built
last. The app each image was built from stays under
`target/<rust-target>/release-lto/bundle/osx/`.

To check a local build:

```bash
BUNDLE=target/aarch64-apple-darwin/release-lto/bundle/osx/WarpNine.app
codesign --verify --strict "$BUNDLE"
lipo -archs "$BUNDLE/Contents/MacOS/warp-nine"   # arm64
```

**Minimum macOS: 11.0 arm64, 10.14 Intel.** `.cargo/config.toml` sets
`MACOSX_DEPLOYMENT_TARGET = "10.14"`, which `crates/warpui/build.rs` also pins the
Metal AIR bytecode to. It cannot apply on arm64, where Rust's floor is 11.0 because
Big Sur is the first release supporting Apple Silicon. Nothing sets
`LSMinimumSystemVersion`, so the Mach-O load command is the only gate, and neither
floor has been tested below the machine that builds them.

Four things that have cost time:

- Xcode 27 ships without the Metal toolchain, and `crates/warpui/build.rs` panics
  without it, because it compiles the shaders with `xcrun metal`. Install it with
  `xcodebuild -downloadComponent MetalToolchain`.

- `cargo-about` is required. It generates `THIRD_PARTY_LICENSES.txt` in a step that
  runs before signing, and when it was missing the script aborted there and never
  signed, leaving the linker's ad-hoc signature over unsealed resources, which macOS
  reads as corrupt rather than unsigned. `prepare_bundled_resources` now warns and
  continues.
- Builds are slow. `lto = "fat"` with `codegen-units = 1` optimizes the whole program
  as one largely single-threaded unit, so tens of minutes is normal. Use
  `lto = "thin"` in `[profile.release-lto]` to iterate.
- `target/` grows without bound, because cargo never collects superseded artifacts
  and every rebuild of the `warp` lib crate leaves a ~600 MB `.rlib`. Use
  `cargo-sweep`.

`./script/bootstrap` works but installs tooling this fork does not need (Docker,
gcloud, PowerShell, Sentry CLI).

### Benchmarking

`script/bench` builds and drives a copy of the app that can run beside the installed
one: its own bundle id, log file and data profile, a window that is never shown and
cannot take focus, and a guard that ends the run if the system activates it anyway.

```bash
script/bench build                    # target/bench/WarpNineBench.app, about 8 minutes
script/bench run cat                  # keystrokes into `cat`, stage by stage
script/bench run enter --shell user   # Enter to next prompt, with your own zsh
script/bench run restore              # launch from a copy of the installed app's session
script/bench run launch --runs 6 \
    --variant before:bin=target/bench/bin/base --variant after   # alternate two builds
script/bench visible                  # a visible copy to type into; reports on-glass times
script/bench visible --check          # show it for 6 seconds without focus; did it draw?
script/bench run tabpanel \
    --variant shot:WARP_BENCH_WINDOW=900x760   # pictures of the hidden window's tab panel
script/bench run tabrestore \
    --variant shot:WARP_BENCH_WINDOW=900x760   # the panel while a saved session is restored
```

The `tabpanel` and `tabrestore` scenarios write PNGs to `target/bench/results/shots/`,
which is how a change to the interface can be looked at without showing a window.
`tabrestore` saves a session of twelve tabs, starts again from it, and takes twenty
pictures about a quarter of a second apart while the background tabs are built. Every
picture should be the same: a restored tab's row is drawn from the branch, title and
last command saved with the session until its terminal has its own.

The copy is the `warp-nine-bench` binary, built only with the `bench` cargo feature;
the timestamps come from `crates/warpui_core/src/latency.rs`, which compiles to
nothing without `latency_trace`. A scripted run stops at frame submission, because a
window that is never composited has no presentation time. It is built on the
integration-test driver, whose `integration_tests` feature changes some behaviour
(notably one background thread instead of one per core); `bench` puts back what
affects timing, but check `cfg(feature = "integration_tests")` before trusting a new
number. Do not compile anything while a run is being timed.

### Windows

Needs the same pinned toolchain, plus MSVC (Visual Studio Build Tools or any
edition with the C++ workload), LLVM (for `libclang`, used by bindgen), protoc,
CMake, and Inno Setup for the installer. NASM is not needed if
`AWS_LC_SYS_PREBUILT_NASM=1` is set. With those on `PATH` (and `LIBCLANG_PATH`
pointing at LLVM's `bin`):

```powershell
.\script\windows\bundle.ps1 -CHANNEL oss
# -> script\windows\Output\WarpNineSetup.exe
```

For a release, add `-RELEASE_TAG <tag>`: without it the binary's version
resource and About read `v0`.

The binary lands in `target\x86_64-pc-windows-msvc\rlto\warp-nine.exe`. To run it
from there rather than installing, copy `conpty.dll`, `dxcompiler.dll`,
`dxil.dll`, and `OpenConsole.exe` in from `app\assets\windows\x64`; the
build script puts them in `target\rlto` instead because it does not account for
`--target` (noted in the manifest). The installer stages them from the assets
directory and is unaffected. The 663 PowerShell cmdlet completion specs removed
from the macOS build are compiled in on Windows only.

`.\script\windows\bootstrap.ps1` installs the dependency list above via winget
but also wants gcloud; this fork does not need it.

## Layout

`main` is the fork. `master` mirrors upstream for rebasing.

```bash
git remote add upstream https://github.com/warpdotdev/warp.git
git fetch upstream && git rebase upstream/master
```

## License

Unchanged from upstream: [AGPL v3](LICENSE-AGPL), except `warpui` and `warpui_core`,
which are [MIT](LICENSE-MIT). Both texts ship inside the app bundle at
`Contents/Resources`. Upstream's copyright notices are preserved in the bundle
metadata and the About page, with this fork credited alongside.

`crates/warp_command_signatures` and `crates/warp_completion_metadata` are vendored
from [warpdotdev/command-signatures](https://github.com/warpdotdev/command-signatures)
at `29cd61c3` with the PowerShell specs removed. `rust-embed`'s `folder` and
`exclude` attributes are compile-time literals, so a subtree cannot be excluded from
outside the crate.
