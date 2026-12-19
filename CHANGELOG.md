# Changelog

## Unreleased

## v0.8.2 - 2026-12-19

### Fixed

- **In-race steering-wheel force feedback (`rea_dinput.dll` + `patches::WHEEL`)**:
  fixed three stacked bugs that left wheels such as the Logitech G29 stuck on
  their weak desktop centring spring with no race forces even though the
  launcher's Wheel tab FFB tester worked:
  1. `SEGA Rally_SSE1.exe` probes `IDirectInputDevice8A::SetCooperativeLevel`
     with a null `HWND` and `DISCL_EXCLUSIVE | DISCL_BACKGROUND` inside a C++
     static initializer (`0x005774D6`) before `WinMain` creates the game
     window. `rea_dinput.dll` (`rea-launcher-sdk` `v0.17.1`) now returns
     `E_HANDLE` (`0x80070006`) for null or invalid exclusive/foreground window
     handles, matching native DirectInput 8 so the game releases the early
     probe and re-opens the wheel with its real window handle in exclusive
     force-feedback mode (`DIPROP_AUTOCENTER = 0`).
  2. The game creates its `ConstantForce` (`0x0066E83F`) and `Sine`
     (`0x0066E779`) effects with `DIEFFECT.dwDuration = 0` before calling
     `Start(INFINITE, 0)` and updating them each frame with
     `DIEP_TYPESPECIFICPARAMS | DIEP_DIRECTION`. `rea_dinput.dll` (`v0.17.1`)
     now maps zero-duration effects to `INFINITE` on the physical wheel and
     omits `DIEP_ENVELOPE` on envelope-less direction updates so drivers such
     as Logitech G HUB keep both effects active throughout the race.
  3. `patches::WHEEL` now scales the periodic `Sine` road and gravel vibration
     period (`30..160` ms) by `1000` into DirectInput microseconds
     (`30,000..160,000` µs, `6.25..33.3` Hz) at `0x00579A73`, `0x00579759`, and
     `0x00579429` instead of passing `30..160` µs
     ([#11](https://github.com/akitaonrails/rea-sega-rally-revo/issues/11)).

### Changed

- Updated `rea-launcher-sdk` to `v0.17.1`.

## v0.8.1 - 2026-12-19

### Added

- **Retail v1.0 DVD detection**: when pointed at an unpatched retail DVD
  install (`SEGA Rally.exe` `1fbfd4c8...` or `SEGA Rally_SSE1.exe`
  `53996215...`), the launcher now explains that the folder is v1.0 and asks
  for Sega's official v4.06 update patch
  ([#11](https://github.com/akitaonrails/rea-sega-rally-revo/issues/11)).
- **LAN multiplayer instructions**: documented the game's built-in
  **Multiplayer -> LAN** mode and its required firewall ports (`UDP 50000`
  discovery broadcast and `UDP 3074` session traffic) in `README.md`
  ([#13](https://github.com/akitaonrails/rea-sega-rally-revo/issues/13)).

### Fixed

- **Windows 11 OneDrive `Documents` and `Press Any Button` crash**: the
  launcher now resolves `Documents` and `Public Documents` through the
  Windows Shell known-folder API (`rea-launcher-sdk` v0.16.0, carrying over
  any `config.ini` an earlier release wrote under `%USERPROFILE%\Documents`)
  so OneDrive Known Folder Move no longer leaves the game reading a
  different `config.ini`. In addition, `patches::WHEEL` guards the title
  screen's `Press Any Button` handler (`0x0066EB44`) so pressing a keyboard
  key while an unconfigured DirectInput controller is plugged in no longer
  crashes at `0x0066EC20`
  ([#14](https://github.com/akitaonrails/rea-sega-rally-revo/issues/14)).
- **Steering-wheel force feedback and menu navigation (`patches::WHEEL`)**:
  bypassed the hidden save-profile FFB multiplier (`0x005CF1BA`,
  `ds:0xB41B78`) that could mute race force feedback to `0.0` with no PC UI
  to re-enable it, and bound the wheel's D-pad (`POV 14..17`), face buttons
  (Confirm on Cross/A, Back on Circle/B), and paddles (menu tabs) in the
  DirectInput menu table (`0x0066E070`) while keeping pedals on throttle and
  brake in races
  ([#11](https://github.com/akitaonrails/rea-sega-rally-revo/issues/11)).

### Changed

- Updated `rea-launcher-sdk` to `v0.16.0` (Logitech RS50 `046d:c276`
  support, Logitech dual-clutch rim pedal selection, and Windows known-folder
  resolution).

## v0.8.0 - 2026-12-14

### Added

- **Steering wheels (Wheel tab, `wheel*` options / `--wheel*`)**: the
  private copy of the game loads the SDK's `rea_dinput.dll`, which shows
  the game one wheel, "rea wheel", made from your wheel and your pedals
  (pedals on their own USB too), with a steering lock (270° by default),
  deadzone, curve, pedal inversion and calibration, force-feedback
  strength and direction, and a log. With **Wheel support** on Auto (the
  default) it does this when a wheel is plugged in as you press Play; On
  always, Off never
  ([#11](https://github.com/akitaonrails/rea-sega-rally-revo/issues/11)).
- While the game sees that wheel, the launcher writes its controls into
  `config.ini`'s `[GameController] Mapping`: the wheel's GUID, steering
  on the wheel, accelerator and brake on the pedals, gears on the
  paddles, and handbrake, camera, look back, driver names and pause on
  buttons chosen for Logitech, Fanatec or other wheels; the game's force
  feedback follows the strength (0 turns it off). Before the first such
  write it keeps `config.ini.srr-backup` next to the file (never
  replaced), and a start without the wheel puts the player's own line
  back. Owner decision 2026-12-14.

### Changed

- Updated rea-launcher-sdk from v0.7.0 to v0.15.0 (the wheel layer and
  Wheel tab; nothing else changes for players).
- The zip and the AppImage carry `rea_dinput.dll` beside
  `rea_close_hook.dll`; both are built by `packaging/build-dlls.sh`.

## v0.7.0 - 2026-12-14

### Added

- **Auto-exposure toggle (`auto_exposure` / `--auto-exposure`, Picture:
  Auto-exposure)**: setting `auto_exposure = off` patches the private copy of
  the clean `SEGA Rally_SSE1.exe` (`patches::STEADY_EXPOSURE`) so
  `PpeSegaRally`'s 8-bin occlusion-query luminance histogram no longer triggers
  the hysteresis preset controller (`0x59A5A0`) or shifts direct tone-mapping
  exposure, keeping bright sky and white clouds from darkening the 3D track and
  cockpit on courses such as Tropical
  ([#8](https://github.com/akitaonrails/rea-sega-rally-revo/issues/8)).
  Default remains `on` (the 2007 look).

### Changed

- Updated bundled Linux DXVK (`x32/d3d9.dll`) from `v3.2` to `v3.2.1`, a bug-fix release (a D3D9 regression that broke some games' launchers, a shader-compiler lock-up, a Turnip crash workaround) ([#12](https://github.com/akitaonrails/rea-sega-rally-revo/issues/12)). Linux runtimes made with v3.2 get the new `d3d9.dll` at the next start.
- The unknown-edition issue form says where to find the SHA-256 (the
  window's message, `SRRLauncher --check` and launcher.log, or
  `certutil`/`sha256sum`) and to keep other text out of that field
  ([#11](https://github.com/akitaonrails/rea-sega-rally-revo/issues/11)).
- `docs/RESEARCH.md` records how the game reads wheels and pedals
  ([#11](https://github.com/akitaonrails/rea-sega-rally-revo/issues/11)).

## v0.6.4 - 2026-12-04

### Changed

- Updated bundled Linux DXVK (`x32/d3d9.dll`) from `v3.1.1` to `v3.2` ([#10](https://github.com/akitaonrails/rea-sega-rally-revo/issues/10)).

## v0.6.3 - 2026-11-26

### Added

- **Anti-aliasing (MSAA) option (`anti_aliasing` / `--anti-aliasing` / `--msaa`)**:
  added `Off`, `2x MSAA`, `4x MSAA`, and `8x MSAA` choices in the Picture tab
  and CLI/config, writing `AntiAliasingLevel`, `MultisampleType`, and
  `MultisampleQuality` to `config.ini` when set (and preserving manual edits
  when unset) (#7).

## v0.6.2 - 2026-11-21

### Changed

- Replaced placeholder launcher icon with custom high-contrast 256×256 SEGA Rally Revo jungle-mud artwork for Windows executable and Linux AppImage shortcuts.

## v0.6.1 - 2026-11-10

- Updated rea-launcher-sdk to v0.7.0, which now adds `rea_close_hook.dll`
  to both game exes itself; the launcher's own workaround for their stale
  import binding is gone. Nothing changes for players: the private copies
  of the exes take the hook import as before.

## v0.6.0 - 2026-11-10

- **Your language choice now works on Windows without administrator
  rights.** The game reads its language from `HKLM`, which a launcher
  without admin rights can't write; Windows put the launcher's value in
  the VirtualStore instead, and this game never reads that. So the
  Language option was ignored on Windows and the game stayed in English.
  The launcher now keeps the game's settings in
  `HKCU\Software\Sega\SEGA Rally`, checks that they were saved, and the
  private copies of the game's exes load `rea_close_hook.dll` (new in the
  zip and the AppImage, next to `SRRLauncher.exe`), which points the game
  there. A language an earlier release saved is carried over on the
  first start. `--check` now says "Not ready to play" when the DLL is
  missing or the settings can't be saved. The unused `installdir` value is
  no longer written. Same path under Linux.
- Updated rea-launcher-sdk to v0.6.0.

## v0.5.1 - 2026-11-09

- **Steadier frame pacing on Windows** (Quiver player feedback, issue #6):
  the game's simulation thread waits for its 16 ms beat with `Sleep(4)`,
  and since Windows 10 2004 that sleep lasts a whole 15.6 ms timer tick
  unless the game asks for a finer timer, which it never does in play. The
  beat then ran on a 15.6 ms grid and doubled to 31 ms about every 0.65 s:
  a hitch roughly once a second, which the stutter fix alone could not
  remove (Wine's timer is always fine, so Linux never showed it). With the
  stutter fix, the private copy now holds a 1 ms timer while the
  simulation thread runs and polls `Sleep(1)`: measured, the beat stays
  within 15.1–17.2 ms and no frame shows a keyframe more than 17 ms old
  (Windows timing emulated: 62 such frames a minute before, 0 after).
  The launcher log reads `patches pacer + timer + video`.
- **No black screen until a button press at startup** (issue #5): the
  launcher switches the two boot logo videos off, and the game's video
  player then waited forever for frames that never came, until a button
  skipped it. A video that cannot play now ends at once, so the title
  screen comes up by itself. Clean `SEGA Rally_SSE1.exe` (the default
  with the stutter fix); the NoDVD `SEGA Rally.exe` still needs one press.

## v0.5.0 - 2026-11-09

- **Your own keyboard keys** (issue #1): the new `keys` option (Controls:
  Keyboard keys) moves any of the game's eleven keyboard actions to
  another key, e.g. `accelerate=up, brake=down, steer_left=left,
  steer_right=right`. The private copy's key lookups read through a
  table, so keys you don't move, and the menus, work as before. Clean
  `SEGA Rally_SSE1.exe` and NoDVD `SEGA Rally.exe`.
- **Borderless display mode** (issue #4): `display_mode = borderless`
  (Picture: Display mode) runs the game in a borderless window that
  covers the screen instead of its exclusive fullscreen: no display-mode
  switch, quick Alt+Tab, a smaller resolution scaled up. The game forced
  fullscreen in code (it never read `RunWindowed`); the private copy now
  asks Direct3D for a window and creates it screen-sized without borders.
  Under Linux the Wine desktop covers the screen in this mode.

## v0.4.2 - 2026-11-07

- **The AppImage's bundled Wine is 11.21, which fixes the startup crash on
  machines that cannot reserve ~64 GiB of address space** (16 GB handhelds
  such as the Legion Go S, and anything with a tighter commit limit):
  Wine 11.20 sized its page-protection table from an unhonoured
  `MAP_FIXED_NOREPLACE` probe, reserved ~64 GiB per process, and
  dereferenced the resulting NULL table — SIGSEGV in `ntdll.so+0x787c9`
  before the launcher ran (issue #3). 11.21 reserves ~8 GiB.
- Packaging now fails when the bundled Wine dies at startup or reserves
  more than 32 GiB (`packaging/tests/wine-startup.sh`, run by CI on the
  built AppImage): this class of bug cannot ship unnoticed again.

## v0.4.1 - 2026-11-06

- **DirectX 9 download now includes `xinput1_3.dll` (`APR2007_xinput_x86.cab`)
  and highlights missing DLLs on Windows.** `SEGA Rally.exe` and
  `SEGA Rally_SSE1.exe` statically link both `d3dx9_35.dll` and
  `XINPUT1_3.dll`, neither of which ships on a clean Windows 10 or 11
  installation. The DirectX 9 downloader now unpacks `xinput1_3.dll`
  alongside `d3dx9_*.dll` and `D3DCompiler_*.dll`, and on Windows the
  settings window shows a clear warning when either DLL is missing from the
  system and the launcher's DirectX folder.
- **Fatal Windows startup exit codes (`0xC0000135` `STATUS_DLL_NOT_FOUND`
  and crashes) are now reported** instead of exiting silently.

## v0.4.0 - 2026-11-05

- Added: `rumble` (`--rumble on|off`, Controls: Pad rumble) — turn the
  game's pad vibration off (or back on). Writes the vibration field of the
  game's own controller string; the pad, its GUID and bindings are kept
  (issue #2). The Controls tab's old blanket "keep force feedback off"
  warning is replaced by the switch.

## v0.3.3 - 2026-11-05

- Updated rea-launcher-sdk to v0.4.3.
- **`SRRLauncher.exe` now says what it is.** It carries its name, version,
  publisher and the launcher's icon (in Explorer's Properties too), so
  antivirus programs are less likely to flag it as an unknown program.

## v0.3.2 - 2026-11-03

From a test of the Windows build on a native Windows 10 by an outside
tester (rea-launcher-sdk#1).

- Updated rea-launcher-sdk to v0.4.2.
- **A typo on the command line no longer waits for OK.** An unknown
  option or a bad value (`--bogus-flag`, `--look invalid`) started from
  PowerShell opened a message box and the launcher waited until you
  pressed OK. It now prints the problem and the list of options to the
  terminal (a message box only when there is no terminal to see it) and
  exits with code 2, like the other rea launchers; it used to exit 1.
  `--settings` with other options counts as such a typo too.
- **`--setup` and `--check` with the settings window open say so.**
  `--setup` used to bring the window forward and exit 0 without doing
  anything; `--check` ran next to the window. Both now say "The Sega
  Rally Revo launcher window is open. Use it there, or close it and try
  again." and exit with code 5, like `--download-directx`. They are also
  refused while the game runs.
- The README says how to start the unsigned launcher past Windows'
  SmartScreen ("Windows protected your PC": More info, Run anyway), and
  lists every registry entry the launcher writes, including the
  high-performance GPU choice for the game on Windows, with how to remove
  it.
- A weekly check tells the maintainers when DXVK has a new release.

## v0.3.1 - 2026-11-03

- **The README lists the game's keyboard keys.** They come from the game's
  manual. The game has no menu to change them, and neither does the
  settings tool that came with it; changing keys is tracked in issue #1.

## v0.3.0 - 2026-11-03

- Updated rea-launcher-sdk to v0.4.1.
- **The settings window opens on the very first start under Wine.** On a
  new Wine prefix the window could stay invisible until the next start;
  the launcher now restarts itself once, right away, so it draws.
- **The game can't be started twice from the same copy.** If the launcher
  was closed or killed while the game kept running, the next start copied
  files over the running game and started a second one. It now says the
  game is already running and stops (exit code 5).
- **A second start only finds this launcher's window.** It looked for any
  window named "Sega Rally Revo", which a folder of that name open in
  Explorer could match too.
- **Errors under srr-play and Proton reach you.** Whether a message box is
  shown now follows the rule all rea launchers share: a game started by
  srr-play, the AppImage or Proton shows its errors in a box, while
  srr-play's own `--check` and settings runs leave the reporting to
  srr-play. A second `srr-play --play` while the game runs now exits with
  5 instead of 0.
- The stutter fix's "why is this greyed out" note now shows once, under
  its buttons, also for pad players who can't hover: "This folder has no
  clean SEGA Rally_SSE1.exe, so the game runs without the stutter fix."
- The README says plainly that the launcher runs the clean and no-DVD
  builds as they are and can't and won't remove DRM.

## v0.2.0 - 2026-11-02

- **The stutter fix is now our own clean-room implementation.** It was
  written from a specification of what the fix must do and the game's own
  code, without stuken's `patch.py` (which has no licence); stuken is
  credited for finding the bugs and showing the way. Besides the single
  pacer thread, the race clock now follows the real time of every frame
  at any frame limit (measured: within 1 ms on 99.9 % of frames at 60,
  120 fps and uncapped, never backwards). A `SEGA Rally_SSE1.exe` you
  patched yourself with stuken's fix is still recognised and run as it
  is. See `docs/PACER-PROVENANCE.md`.
- **No more "Player Progress Data Corrupt" / "Local Leaderboard Corrupt"
  on a first start.** The launcher created empty save and leaderboard
  files, which the game reported as corrupt; it now lets the game make
  them. Empty files left by an earlier release are removed at the next
  launch (the game recreates them); a save the game wrote is never
  touched.
- **Polish menus work.** Polish needs the registry's `sku` set to `polish`;
  the launcher wrote `Europe`, so `language = Polish` showed English menus
  (seen in the game). Choosing another language sets `Europe` again; with
  no language set, your own `sku` is kept.
- Updated rea-launcher-sdk to v0.3.3.
- **Bundled DLLs really load under Wine and Proton.** Wine ignores
  `WINEDLLOVERRIDES` set for the game by the launcher, so DXVK's `d3d9.dll`
  only loaded thanks to Wine's defaults and the downloaded DirectX 9 files
  were never used. The launcher now writes them as per-game overrides in
  the Wine registry (`AppDefaults\<game exe>\DllOverrides`, `native,builtin`);
  a value you set there yourself is kept, and its own values are taken
  back when the files go.
- Options also take `--flag=value` (`--vsync=on`), and a flag spelled with
  an underscore works too (`--stutter_fix off`, `--frame_limit 60`), as
  the keys are spelled in `launcher.cfg`. Switches such as `--no-window`
  refuse a value.
- **Errors reach the player under Wine and Proton.** An error that stops
  the launcher (wrong game folder, unknown game version, a failed setup)
  now always shows a message box when you started it, and is printed too,
  so `srr-play`'s `launcher.log` keeps it. Before, under Wine it only went
  to the log. `--no-window` runs from a script still get no message box.
- `--download-directx` while the settings window is open says "The
  launcher window is open; use its Download button" and exits with code 5.
  It used to bring the window forward and exit 0, which a script read as
  a finished download.
- DirectX 9 files already in the private copy are not written again at
  each launch. If they cannot be put there (a full disk, a locked file),
  `launcher.log` gets a warning and the game starts without them instead
  of the launcher refusing to play.
- The DirectX 9 row and `--download-directx` say that Microsoft's DirectX
  End-User Runtime licence applies, with a link to Microsoft's page for
  the package. The launcher unpacks the files without running Microsoft's
  installer, which is where Microsoft shows that licence.
- While the DirectX 9 files download or unpack, Play waits (the button
  says why), and closing the window asks first: a second close cancels the
  download, and the next one picks up where it stopped. Before, Play or
  closing cut the download off half way.
- **One launcher at a time.** Starting the launcher again while its window
  is open brings that window forward. While the game is running from it,
  a second start says so and doesn't start another game (exit code 5).
  `--check` still runs alongside.
- The DirectX 9 download shows its unpacking progress too (the SDK's
  downloader unpacks it now). The files now live in
  `directx\directx_Jun2010_redist\`. **If you used an unreleased build and
  downloaded them already, press Download again** (or run
  `--download-directx`): the old `directx\d3dx9\` folder is no longer read
  and can be deleted.
- The old `aspect` and `fullscreen` settings are now ignored without
  complaint, from `launcher.cfg` and on the command line.
  Saving from the window turns those lines into comments.
- `--help` lists the switches in the same column as the options.
- The Picture and Play tabs draw frame limit, language, quality and vsync
  with the SDK's option rows. Each description now sits under its row, and
  a screen reader hears why a disabled row is disabled.
- The game folder field is named "Game folder" for screen readers. The
  example path is now its description.
- CI: the SDK's lld and import checks replace `tests/imports.rs`, the
  x86_64 Windows target links with lld too, and a weekly workflow opens a
  pull request when a new SDK version is out.
- Issue forms: a **Bug report** form (test reports that everything works
  are welcome there too) and an **Unknown edition** form replace the test
  report. The message for an unknown game version links the Unknown
  edition form, and a link sends shared-code bugs to rea-launcher-sdk.
- `CLAUDE.md` and `AGENTS.md` point to the SDK's standards instead of
  repeating them. The stutter fix's clean-room rewrite is recorded as an
  owner decision.

- Golden snapshots (`crates/srr-launcher/tests/snapshots/`) of `--help`,
  the `launcher.cfg` template, and what each look and three option
  combinations write, so an SDK upgrade cannot change behaviour silently.
- Docs: the README covers the v0.2 options (one table for window, file and
  command line), the DirectX 9 download instead of winetricks, an
  Uninstall section that says where saves live and to back them up first
  (the old "Start over" deleted the Wine prefix with them), Building with
  the Wine tests, deny and the golden snapshots, Contributing (game
  issues here, shared code at rea-launcher-sdk) and Credits.
  `AGENTS.md` points to the SDK's standards and playbooks and records the
  owner's decisions; `docs/RESEARCH.md` records the community fixes'
  licences, the DirectX licence evidence, the trouble spots and the
  platform matrix; `docs/CONTRIBUTIONS.md` carries the drafts for
  PCGamingWiki and upstream.
- Packaging: DXVK and its licence are pins in `packaging/third-party.txt`
  (SDK `pins.sh`), with this repository's `thirdparty` release as the
  fallback; `.github/workflows/mirror.yml` fills that release.
  `packaging/dxvk.txt` is gone.
- The test-report template asks for the executables' SHA-256 lines from
  `launcher.log`.
- Settings window messages say how to fix the problem: a path that is no
  folder points at Browse…, a settings file that cannot be saved names
  it.
- **`srr-play` no longer runs winetricks.** It used to install `d3dx9`,
  `directplay` and `d3dcompiler_47` into the prefix when winetricks
  happened to be installed (a silent, unrequested download). Wine's own
  DirectX 9 pieces were enough in our runs, including the recorded race,
  which ran without winetricks; the DirectX 9 files are the window's
  Download button now. `SRR_WINETRICKS` is gone. Prefixes that already
  have them keep them.
- **One option table for the window, `launcher.cfg` and the command
  line.** `--help`, the first-run `launcher.cfg` and the window's labels
  and descriptions come from it, and a test fails if the window and the
  command line drift apart. Every option now has a plain one-line
  description in the window and the template.
  - Keys are spelled with underscores: `frame_limit`, `stutter_fix`. Files
    with the old `frame-limit` / `stutter-fix` keep working (and the flags
    are the same); saving from the window writes the new names and turns
    the old lines into comments.
  - The window writes `on`/`off` (it wrote `true`/`false`, which are still
    read).
  - New `--look modern|steam-deck|original|custom`: sets the look's
    resolution, quality and vsync for one run (other flags still win).
  - `--resolution auto` (and `resolution = auto`) uses the screen's size.
  - Error messages name the flag, the value and what it takes.
- **The aspect choice is gone; the aspect follows the resolution.** The
  16:9 and 16:10 chips changed nothing (the game picks between them from
  the resolution), and 21:9/32:9 only made sense with an ultra-wide
  resolution. Now an ultra-wide resolution gets the aspect fix by
  itself, and the Picture tab says what the game will run at. An old
  `aspect = …` line and `--aspect` are ignored (see "The old `aspect` and
  `fullscreen` settings" above). If you had forced 16:9 on an ultra-wide
  resolution, the picture is now unstretched instead.
- **The Picture tab** is regrouped (Screen: resolution and what it means;
  Detail: quality and vsync), with a description under each control.
- **Patches only go into identified executables.** The stutter fix and
  the ultra-wide aspect fix are site tables for the exact builds (SDK
  `PatchSet`), applied from the game folder's untouched executable every
  launch. Before, the aspect tables were found by a byte pattern in any
  executable, including unknown ones. An unknown executable is never
  patched; the error (and the window) show its SHA-256 and the issue link
  to report it, with launcher.log attached.
- **`config.ini` keeps your in-game choices.** A missing file is still
  seeded complete. After that only the keys of options set in
  `launcher.cfg` are written (resolution, quality, vsync) and recorded;
  when one goes back to unset, its key is restored only if it still
  holds the launcher's value. Earlier releases rewrote all 25 `[Graphics]`
  keys every launch. The menu language is written to the registry only
  when `language` is set (English stays a default for a missing value).
- **`--check`, `--help` and errors print to the terminal** the launcher
  was started from (a message box only when there is none). `--check`
  exits with 1 when the folder cannot be played. `launcher.log` records
  each executable's SHA-256, the patch sets applied with the result's
  hash, and DXVK's hash.
- **Microsoft DirectX 9 files: one button.** The Play tab has a Download
  button (and `--download-directx`) that fetches Microsoft's DirectX
  End-User Runtime (June 2010) from download.microsoft.com, pinned by
  SHA-256, only when you press it; the D3DX9 and D3DCompiler DLLs go next
  to the game in the private copy (never over a file of yours) and Wine
  is told to use them. Windows 10/11 lack these files; under Wine the
  built-in ones were enough in our runs. Remove takes them out again.
- The photo's credit lines sit on a solid band (no small text over the
  picture).
- **Updated rea-launcher-sdk to v0.2.0.** The settings window's control
  borders are lighter (`#5475a1` instead of `#1f4a84`) so they reach the
  3:1 contrast that WCAG asks of controls; text selection in fields keeps
  the half-strength orange. Windows-target tests also run under Wine in
  CI. `linux/tests/*.sh` load `srr-play` through the SDK's test
  convention (`REA_FUNCTIONS_ONLY=1 REA_PLAY_HERE=…`); the old
  `SRR_PLAY_FUNCTIONS_ONLY` hook is gone.
- **Built on the shared rea-launcher-sdk v0.1.0.** The launcher's
  generic code (runtime copy, config editing, Win32 helpers, the settings
  window's widgets, the Linux helper's session handling, AppImage
  packaging and CI) now comes from the SDK the five rea launchers share;
  what you see and set stays the same. Small differences:
  - `launcher.log` starts afresh once it passes 1 MiB.
  - Settings window: a row of choices is one stop for the d-pad
    (left/right changes the value), focused controls show a ring, and
    the Browse/Test rumble labels are white on the orange outline.
  - `launcher.cfg`: a `#key =` line in the file becomes the setting
    instead of a new line at the end; a file saved by Notepad in ANSI is
    read instead of being treated as missing.
  - Native Windows without admin rights: the game's registry values go to
    the 32-bit VirtualStore location (`WOW6432Node`), and only when HKLM
    is refused; the screen size is the monitor's real resolution.
  - `srr-play`: the `GPU:` line shows only when something starts; the old
    test-only `SRR_ICD_DIR`/`SRR_SYSFS` variables are gone.
  - The AppImage also carries the README, licences and changelog.
- **Controller behaviour change on Linux.** The controller bridge now
  really disables Wine's raw hidraw/evdev devices. `srr-play` used to
  write `Disable Hidraw`/`Disable Input` (with a space), names Wine never
  reads, so every earlier release ran with those devices enabled. It now
  writes `DisableHidraw`/`DisableInput` (the documented design, and the
  values the OutRun 2006 launcher was tested with), only when absent, and
  `SRRLauncher.exe` seeds the same values itself, so it also works when
  Proton runs the launcher directly. Not yet checked with a real pad. If
  your pad stops working or appears twice, switch them back off (the
  launcher keeps values that already exist):

  ```sh
WINEPREFIX=~/.local/share/srr-launcher/prefix wine reg add \
  'HKLM\System\CurrentControlSet\Services\winebus' /v DisableHidraw /t REG_DWORD /d 0 /f
WINEPREFIX=~/.local/share/srr-launcher/prefix wine reg add \
  'HKLM\System\CurrentControlSet\Services\winebus' /v DisableInput /t REG_DWORD /d 0 /f
  ```

  For Steam's Proton, run the same with `WINEPREFIX` set to the game's
  `compatdata/<appid>/pfx`.
- `srr-play` no longer pins the NVIDIA Vulkan driver on hosts with a
  leftover NVIDIA ICD but no NVIDIA GPU (that left DXVK with no device). It
  also finds ICDs in `/etc/vulkan/icd.d`, sets `VK_DRIVER_FILES` next to the
  deprecated `VK_ICD_FILENAMES`, and keeps a `VK_DRIVER_FILES` you set.
- `srr-play` owns its game session: the lock records pid and start time
  (a reused pid no longer reads as "already running"), `stop` signals only
  that session's process group before shutting down the prefix's Wine
  server, and a stray game process no longer blocks a start. The launcher
  path is passed to the generated `inner.sh` as an argument, so a folder
  name with a quote can no longer break or inject into it. Ctrl+C on a
  waiting launch (the AppImage) waits for the session's own cleanup, and a
  lock left by v0.1.x (pid only) with a live pid still reads as running,
  so upgrading mid-session does not start a second game.
- The GitHub test-report template was copied from the DiRT launcher; it now
  asks about Sega Rally Revo (`SRRLauncher`, `srr-play`, which executable).
- Look cards: Custom now stays selected when clicked (it used to jump back
  to the preset the values matched), and on a Steam Deck the Steam Deck
  look is recommended, picked on first run and shown as selected (it
  showed as Modern, whose values are the same at 1280×800). The
  "Recommended" badge follows the screen instead of always marking Modern.
  The window also saves the chosen look (`look = …` in `launcher.cfg`, read
  only by the window), so on a Deck a saved Modern reopens as Modern; a
  hand edit that no longer matches the preset shows as Custom.
- `config.ini`: a `[Graphics]` key written with spaces or another case
  (`HorizontalResolution = 1280`) is now updated in place instead of being
  left alone with a second copy appended; duplicates an earlier version
  appended are removed. Comments, unknown keys, CRLF line endings, and the
  `[Audio]`/`[GameController]` sections are kept, and the file is replaced
  atomically (no half-written file after a crash).
- A `config.ini` that could not be read as UTF-8 (a controller name in
  another encoding) or not at all was replaced by a fresh seed, losing the
  player's `[Audio]` and `[GameController]` sections. Only a missing file
  is seeded now; an unreadable one is left alone, and the file is edited
  byte for byte, so names in any encoding survive. A UTF-8 byte-order mark
  no longer hides `[Graphics]` on the first line, and is kept.
- On Windows, replacing `config.ini` retries for half a second when
  antivirus or OneDrive briefly holds the file.
- The stutter fix checks its result against the known patched SHA-256
  before writing the private exe, and refuses (writing nothing) on a
  mismatch.
- The runtime folder is refused inside the game folder even before it
  exists or when reached through `..` or a symlink (the nearest existing
  parent is resolved). A drive that cannot be canonicalized (Windows RAM
  disks, `subst` drives, some network shares) is compared lexically
  instead of stopping the launch.
- Syncing the game folder never overwrites the launcher's own runtime
  files: `dxvk.conf` and the launcher's bookkeeping always, and `d3d9.dll`
  while the launcher manages DXVK (Linux, or its marker is present). On
  native Windows a `d3d9.dll` of your own (ReShade, dgVoodoo, DXVK for
  Windows) is still copied and kept up to date, and is restored when you
  come back to Windows after a Linux run.
- With the bundled DXVK (srr-play, AppImage) the game starts with
  `WINEDLLOVERRIDES` carrying `d3d9=n,b` first, so a `d3d9=b` elsewhere in
  the environment (also spelled `d3d9.dll`, in any case) cannot swap DXVK
  for Wine's own d3d9; every other rule you set is kept. Wine is also recognised from `WINEPREFIX`,
  `WINELOADER` or `STEAM_COMPAT_DATA_PATH` when a Wine build hides
  `wine_get_version`.
- The settings window's first-run defaults (the recommended look) apply
  only when `launcher.cfg` is missing or blank; a saved file that happens
  to match the template is read as the player's settings.
- CI builds and tests with `--locked`; the DXVK licence is fetched from the
  pinned v3.1.1 commit and checked against its SHA-256, the DXVK folder is
  derived from `packaging/dxvk.txt` instead of hard-coded, and releases
  carry a `SHA256SUMS` file.
- Under Wine with a raised DPI (`winecfg` 144 or 192) the settings window
  came out 2.25× or 3× its size on a 4K screen, taller than the screen.
  Wine's own DPI scale is now divided out of the window's starting zoom.
- Disabled choice chips (stutter fix without the clean exe or before a
  folder is chosen, frame limit on native Windows) still outline the saved
  value and say why on hover.

## v0.1.1 - 2026-11-02

Fixes from an audit of every option against its wiring, tests and docs:

- Ultra-wide aspect (21:9, 32:9) no longer breaks the stutter fix from the
  second launch on. The patched aspect tables changed the exe's hash, so
  the launcher refused its own copy. Auto picks 21:9 on 3440×1440 screens,
  so ultra-wide users hit this with default settings.
- The settings window's gamepad buttons now do what the window says: d-pad
  moves, A changes a setting, LB/RB switch tabs, Start plays (A used to
  start the game and the bumpers did nothing).
- The frame limit now applies under any Wine or Proton, including Steam
  starting `SRRLauncher.exe` directly. On native Windows, which has no DXVK,
  the buttons are disabled with an explanation.
- Removed the Fullscreen option: the game ignores windowed mode, and turning
  it off under Wine skipped the isolated Wine desktop that prevents the
  multi-monitor crash. `--fullscreen` is now an unknown option; old
  `fullscreen` keys in `launcher.cfg` are ignored.
- `language` in `launcher.cfg` is validated like `--language`.
- The window no longer saves the stutter fix as off when the chosen folder
  lacks the clean exe.
- `--settings` reports other options instead of ignoring them.
- Look cards no longer promise a 60 fps cap the presets do not set; the
  rumble test and aspect texts say what they actually do.
- Normal and Ultra quality were run on the real game for the first time
  (both render at 4K).
- New README: what the launcher fixes, install, first run, every option
  across the window, `launcher.cfg` and the command line, and screenshots
  of each tab.
- Removed dead code (an unused key list, an unused config reader in
  `srr-play`).

## v0.1.0 - 2026-11-01

First release. A plug-and-play launcher for the user's own Sega Rally Revo
(PC v4.0.6.0) with the whole fix stack wired in:

- Recognized editions by exact SHA-256 (clean `SEGA Rally_SSE1.exe` and
  the full-rip NoDVD `SEGA Rally.exe`); unknown executables rejected.
- Community pacer/stutter fix reimplemented in Rust and applied to the
  private SSE1 copy (byte-verified, golden-tested, idempotent).
- Aspect-table patching for 21:9 and 32:9; 16:9 and 16:10 native.
- config.ini writer replacing the unreliable-under-Wine .NET launcher,
  preserving the player's controller sections; saved-game layout and
  registry seeding; bootup logo videos disabled in the private copy.
- DXVK 3.1.1 installed into the private copy with a `d3d9.maxFrameRate`
  limit (60 default, 120/Off optional).
- egui settings window (SEGA navy + Revo orange) with Look presets,
  timing options, language, and full pad navigation; gamepad rumble test;
  force-feedback crash warning.
- `srr-play` Linux wrapper: private Wine prefix, winebus controller bridge
  seeding, optional winetricks bootstrap, NVIDIA Vulkan ICD pinning on
  hybrid-GPU hosts, isolated Wine desktop (no gamescope), single-instance
  guard, stop/status.
- AppImage packaging with pinned portable Wine 11.20 WoW64; CI builds,
  tests, lints, and publishes Windows zip + AppImage.

Fixed before release, found by the first real runs (see
`docs/RUNTIME_NOTES.md`):

- The Windows exe is linked with LLD; GNU ld left five `kernel32`
  imports unresolved and the launcher crashed on its first Win32 call. CI
  now checks every import of the built exe.
- The stutter fix recognizes the clean SSE1 copy (it refused every launch).
- Bootup logo videos stay disabled after the first launch.
- The settings tabs scroll instead of running into the footer.
- `srr-play` ignores zombie game processes, and says why when the settings
  window closes without starting the game.
- The AppImage runtime is pinned to type2-runtime 20251108 instead of the
  rolling `continuous` build.
