# WarpNine

A personal fork of [Warp](https://github.com/warpdotdev/warp) with the account
system, coding agent, and cloud backend removed. 857 MB to 79 MB. No sign-in, no
telemetry.

Not affiliated with or endorsed by Warp Dev, Inc.

## Download

| | For | Size | Minimum OS |
|---|---|---|---|
| **[WarpNine-arm64.dmg](https://github.com/dxmachina/warp-nine/releases/latest/download/WarpNine-arm64.dmg)** | Apple Silicon | 32 MB | macOS 11.0 |
| **[WarpNine-x86_64.dmg](https://github.com/dxmachina/warp-nine/releases/latest/download/WarpNine-x86_64.dmg)** | Intel Mac | 35 MB | macOS 10.14 |
| **[WarpNineSetup.exe](https://github.com/dxmachina/warp-nine/releases/latest/download/WarpNineSetup.exe)** | Windows x64 | 33 MB | Windows 10 |

The disk images are Developer ID signed and notarized. The Windows installer is not
code-signed, so SmartScreen warns on first run (More info, then Run anyway); it
installs per-user by default. Checksums are on the
[release page](https://github.com/dxmachina/warp-nine/releases/latest).

## What it is

Warp's terminal: blocks, themes, Warpify shell integration, local completions (496
command specs), workflows, keybindings, settings, the code editor (without syntax
highlighting), and secret detection.

Sign-in, the agent, Warp Drive, shared sessions, the SSH remote server, settings
sync, notifications, and onboarding are deleted, not disabled.

## What was added

- **Its own app icon**: a block cursor trailing three streaks, amber on dark brown.
  Source: `app/channels/oss/icon/AppIcon.icon`.
- **Project badges** on vertical tabs: the tab's initials on a colour derived from
  its name, so a project always gets the same badge. Collapsed groups show their
  members' colours as small squares.
- **Activity markers**: a ring while a background tab is producing output, a solid
  dot for unseen output, yellow for a bell or notification.
- **Idle group**: tabs unused for 8 hours fold into a collapsed group at the bottom.
  The 8 most recent, pinned and grouped tabs stay out. Both numbers are adjustable.
- **Open folder in Finder / Explorer** from a tab's context menu or `alt-cmd-R`.
- **A steady tab list at launch**: restored tabs are drawn at their final size and
  text from the first frame, and collapsed groups stay collapsed.

Badges and the Idle group can be turned off in the panel's settings or the Command
Palette.

## Limitations

- Nobody supports this. It is signed so it opens cleanly, not because anyone stands
  behind it.
- Whole subsystems are deleted, so rebasing on upstream gets harder over time.
- arm64 macOS is the only build used daily. The Intel build has only run under
  Rosetta. Windows runs on one Windows 11 machine and is unsigned. Linux is
  unexercised.
- Telemetry and crash reporting are compiled out and verified in the logs, but this
  has not been audited.

## Size

| | Stock Warp | WarpNine |
|---|---|---|
| App bundle | 857 MB | 78 MB arm64 / 84 MB Intel |
| `__text` (code) | 126 MB | 33 MB |
| `__const` (data) | 167 MB | 41 MB |
| Unwinding tables | 25 MB | 0.2 MB |
| `__LINKEDIT` (symbols) | ~75 MB | 0.4 MB |

Measured at `4e8698693`; the app icon has since added about 1.8 MB and the SSH
removal taken off about 1 MB. The agent was not the main cost (about 22 MB of a
395 MB arm64 slice). What was:

| Change | Saved |
|---|---|
| One architecture per image instead of a fat binary | 426 MB |
| `debug = 0`, `strip = "symbols"` | ~90 MB |
| 34 unused tree-sitter grammars dropped | 51 MB |
| Onboarding imagery no longer embedded uncompressed | 47 MB |
| `opt-level = "s"` | 26 MB |
| `panic = "abort"` | 25 MB |
| ONNX input classifier dropped | 17.5 MB |
| 663 PowerShell completion specs dropped (macOS only) | 5 MB |

Most of this is build profile and assets. Warp's cargo features are mostly runtime
flags (`app/src/features.rs`), so turning one off hides UI but still compiles it in.

## Latency

Measured with `script/bench` on an M3 Max, 5 December 2026. Median / 90th
percentile, to frame submission.

| | |
|---|---|
| Keystroke to echo in `cat` | 0.8 / 1.4 ms |
| Keystroke at the prompt | 1.3 / 2.5 ms |
| Enter to next prompt, own zsh config | 14 / 20 ms |
| New tab to prompt, zsh without rc files | 81 / 130 ms |
| Launch to prompt, nothing to restore | 0.36 s |
| Launch to prompt, 45 saved shells | 0.45 to 0.70 s |
| `cat` of 40 MB | 10 s |

The October work (`180d00cce` to `303272b45`) took restoring a 22-tab session from
3.7 s to 0.6 s and Enter-to-prompt in plain zsh from 111 ms to 11 ms. The fixes:

- The zsh hooks forked about nine processes per command (`sed`, `tr`, `od`, `git`);
  they now use parameter expansion and read the branch from `HEAD`. Bash still forks.
- Restore built every tab before the first frame and re-parsed bloated saved output.
  Output is now saved compactly and background tabs are built after the first frame.
- Echo lost a frame to a needless selection-clearing redraw and to 60 Hz PTY wakeup
  throttling.
- Launch no longer runs a login shell for `PATH`, enumerates fonts twice, or opens
  unused SQLite connections.

Still slow and unprofiled: restoring costs about 2 ms per block in the front tab,
and bulk output runs at about 4 MB/s.

## What was removed

| | Lines | |
|---|---|---|
| The agent | ~220K | `app/src/ai`, the `ai`, `mcp`, `computer_use`, `input_classifier` crates, and their UI |
| SSH remote server | ~29K | the helper binary installed on SSH hosts from `app.warp.dev` |
| Cloud object writes | ~21K | sync queue, GraphQL mutations |
| Shared sessions | ~19K | the collaborative terminal on `sessions.app.warp.dev` |
| Onboarding | ~17K | tutorial, callouts, launch modals |
| Warp Essentials | 3.4K | tips, changelog feed, feedback links |
| Sign-in | | the login wall and its Keychain prompt |
| Telemetry, crash reporting | | hard-off in `settings/privacy.rs` |
| Dock tile plugin | | 4.4 MB, logged to `/tmp` on every launch |
| Update checks | | ~3,300 failed requests to `app.warp.dev` in nine days |
| Local HTTP server | | bound port 9282 so warp.dev could detect the install |

Notebooks stay: their editor is the app's rich-text editor, used by code review.
`warp_server_client` and `warp_server_auth` stay for API keys.
[`EXCISION_MANIFEST.md`](EXCISION_MANIFEST.md) records each pass.

## Building

### macOS

Needs the toolchain pinned in `rust-toolchain.toml` (1.92.0; Homebrew's Rust ignores
the pin) and Xcode's Metal toolchain (`xcodebuild -downloadComponent MetalToolchain`).

```bash
rustup toolchain install 1.92.0
cargo install cargo-bundle --git=https://github.com/burtonageo/cargo-bundle \
  --rev ae4c76e92c08774bf54ff077b1c52e3d1cd6c16d
cargo install --locked cargo-about@0.8.4

./script/macos/bundle --channel oss
# -> target/aarch64-apple-darwin/release-lto/bundle/osx/WarpNine.app

./script/release --arch both     # signed, notarized, verified images
./script/release --signed-only   # skip notarization
```

Images land in `target/release-lto/bundle/osx`. Fat LTO makes builds take tens of
minutes; use `lto = "thin"` to iterate. `target/` grows without bound; use
`cargo-sweep`.

The minimum OS (11.0 arm64, 10.14 Intel) comes from `MACOSX_DEPLOYMENT_TARGET` in
`.cargo/config.toml` and is untested below the build machine.

### Windows

Needs the same toolchain plus MSVC, LLVM (set `LIBCLANG_PATH` to its `bin`), protoc,
CMake, and Inno Setup. Set `AWS_LC_SYS_PREBUILT_NASM=1` to skip NASM.

```powershell
.\script\windows\bundle.ps1 -CHANNEL oss -RELEASE_TAG <tag>
# -> script\windows\Output\WarpNineSetup.exe
```

Without `-RELEASE_TAG` the version reads `v0`. To run
`target\x86_64-pc-windows-msvc\rlto\warp-nine.exe` without installing, copy
`conpty.dll`, `dxcompiler.dll`, `dxil.dll` and `OpenConsole.exe` next to it from
`app\assets\windows\x64`.

### Benchmarking

`script/bench` builds a copy of the app with its own bundle id and data that runs
hidden beside the installed one.

```bash
script/bench build              # target/bench/WarpNineBench.app
script/bench run cat            # keystrokes into cat, stage by stage
script/bench run restore        # launch from a copy of your session
script/bench run tabpanel \
    --variant shot:WARP_BENCH_WINDOW=900x760   # screenshots of the tab panel
```

Timestamps come from `crates/warpui_core/src/latency.rs`, which compiles to nothing
without the `latency_trace` feature. Don't compile anything during a timed run.

## Upstream

`main` is the fork; `master` mirrors upstream.

```bash
git remote add upstream https://github.com/warpdotdev/warp.git
git fetch upstream && git rebase upstream/master
```

## License

Unchanged from upstream: [AGPL v3](LICENSE-AGPL), except `warpui` and `warpui_core`,
which are [MIT](LICENSE-MIT). Upstream's copyright notices are kept in the bundle and
the About page. `crates/warp_command_signatures` and
`crates/warp_completion_metadata` are vendored from
[warpdotdev/command-signatures](https://github.com/warpdotdev/command-signatures) at
`29cd61c3`, minus the PowerShell specs.
