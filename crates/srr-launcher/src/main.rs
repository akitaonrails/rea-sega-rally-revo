#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(any(windows, test))]
mod palette;
#[cfg(any(windows, test))]
mod ui;

#[cfg(windows)]
fn main() {
    let code = match app::run() {
        Ok(code) => code,
        Err(error) => {
            app::log_line(&format!("error: {error}"));
            app::fatal(&error);
            1
        }
    };
    std::process::exit(code as i32);
}

#[cfg(not(windows))]
fn main() {
    eprintln!("SRRLauncher is a Windows program; on Linux run it with Proton, Wine, or srr-play.");
    std::process::exit(2);
}

#[cfg(windows)]
mod app {
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::process::Command;

    use rea_launcher::identify;
    use rea_launcher::ini::Owned;
    use rea_launcher::log::Log;
    use rea_launcher::wheel::dinput;
    use rea_launcher::{cfg, download, fsx, paths};
    use rea_launcher_win32::gpu::Glx;
    use rea_launcher_win32::instance::Window;
    use rea_launcher_win32::report::{self, Mode};
    use rea_launcher_win32::{disk, display as screen, gpu, http, process, wine, xinput};
    use srr_launcher::config::{self, Settings};
    use srr_launcher::edition::{self, GameEditions};
    use srr_launcher::plan::{self, Env};
    use srr_launcher::{directx, gamecfg, instance, patches, registry, runtime, wheel};

    use crate::ui;

    use runtime::DXVK_MARKER;

    fn home() -> PathBuf {
        std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir)
            .join("SRRLauncher")
    }

    /// Where the DirectX 9 files are kept after the player downloads them.
    pub fn directx_root() -> PathBuf {
        home().join("directx")
    }

    pub fn log_line(line: &str) {
        Log::new(home().join("launcher.log")).line(line);
    }

    const TITLE: &str = "Sega Rally Revo launcher";

    /// Who may see this run's messages: the SDK's rule
    /// (`report::audience`) for this command line (`config::run_kind`).
    /// Under Wine a game run started with `--no-window` (srr-play, the
    /// AppImage, Proton) has a player watching; `--settings --linux` and
    /// `--check --linux` report through srr-play instead.
    fn mode() -> Mode {
        let args: Vec<String> = std::env::args().skip(1).collect();
        report::audience(config::run_kind(&args)).mode()
    }

    /// An error the launcher stops on: a dialog when a person may be
    /// watching, and stdout, which `srr-play` and Proton keep in a log.
    pub fn fatal(text: &str) {
        report::fatal(TITLE, text, mode());
    }

    /// A message while preparing to play (another launcher is running).
    fn play_note(text: &str) {
        report::note(TITLE, text, mode(), true);
    }

    /// Output of a command (`--help`, `--check`, `--download-directx`):
    /// the terminal, or a dialog when nobody sees it.
    fn command(text: &str) {
        report::note(TITLE, text, mode(), false);
    }

    fn settings_path() -> PathBuf {
        let portable = std::env::current_exe()
            .ok()
            .and_then(|path| path.parent().map(|dir| dir.join(config::FILE_NAME)));
        match portable {
            Some(path) if path.is_file() => path,
            _ => home().join(config::FILE_NAME),
        }
    }

    fn find_game(settings: &Settings) -> Result<PathBuf, String> {
        if let Some(game) = &settings.game {
            return Ok(game.clone());
        }
        if let Some(dir) = launcher_dir()
            && (dir.join(edition::MAIN_EXE).is_file() || dir.join(edition::SSE1_EXE).is_file())
        {
            return Ok(dir);
        }
        Err(format!(
            "Choose the folder containing {} or {}, or run:\n\nSRRLauncher --game <folder>",
            edition::MAIN_EXE,
            edition::SSE1_EXE
        ))
    }

    fn launcher_dir() -> Option<PathBuf> {
        std::env::current_exe()
            .ok()?
            .parent()
            .map(Path::to_path_buf)
    }

    /// Copy the bundled DXVK d3d9.dll next to the runtime exe (Linux only).
    fn configure_dxvk(runtime: &Path, linux: bool) -> Result<(), String> {
        let marker = runtime.join(DXVK_MARKER);
        let destination = runtime.join("d3d9.dll");
        if !linux {
            if marker.is_file() {
                let _ = fsx::remove(&destination);
                let _ = fsx::remove(&marker);
            }
            return Ok(());
        }
        let source = launcher_dir()
            .map(|dir| dir.join("linux").join("d3d9.dll"))
            .ok_or("cannot locate the launcher folder")?;
        if !source.is_file() {
            return Err(format!(
                "DXVK is missing: {}. Keep the linux folder next to SRRLauncher.exe.",
                source.display()
            ));
        }
        let same = fs::read(&source)
            .ok()
            .zip(fs::read(&destination).ok())
            .is_some_and(|(a, b)| a == b);
        if !same {
            fsx::install_copy(&source, &destination)
                .map_err(|error| format!("cannot install DXVK into the runtime: {error}"))?;
        }
        fsx::install(&marker, b"d3d9.dll is managed by SRRLauncher\n")
            .map_err(|error| error.to_string())?;
        log_line(&format!(
            "dxvk: d3d9.dll installed (SHA-256 {})",
            identify::sha256_file(&destination)
                .map(|digest| identify::hex(&digest))
                .unwrap_or_else(|_| "unreadable".into())
        ));
        Ok(())
    }

    /// A DLL shipped next to the launcher (the zip, the AppImage).
    fn bundled_dll(name: &str) -> Option<PathBuf> {
        launcher_dir()
            .map(|dir| dir.join(name))
            .filter(|path| path.is_file())
    }

    /// The close hook DLL next to the launcher.
    fn hook_dll() -> Option<PathBuf> {
        bundled_dll(registry::HOOK_DLL)
    }

    /// What the game loses without the close hook DLL.
    const HOOK_NEEDED: &str = "the game reads its language through it";

    /// What the game loses without the wheel layer DLL.
    const LAYER_NEEDED: &str =
        "the game sees your wheel through it (or set Wheel support to Off to play without it)";

    /// The message for a shipped DLL missing next to the launcher.
    fn dll_missing(name: &str, what: &str) -> String {
        format!(
            "{name} is missing. Keep it next to SRRLauncher.exe (it comes in the same zip): {what}."
        )
    }

    /// Puts a shipped DLL (`name`) next to the runtime exes, which import
    /// it; `what` says what the game loses without it.
    fn install_dll(runtime: &Path, name: &str, what: &str) -> Result<(), String> {
        let source = bundled_dll(name).ok_or_else(|| dll_missing(name, what))?;
        let target = runtime.join(name);
        if fs::read(&source).ok() != fs::read(&target).ok() {
            fsx::install_copy(&source, &target)
                .map_err(|error| format!("cannot copy {name}: {error}"))?;
        }
        Ok(())
    }

    /// The Wheel tab's pedal calibration, beside `launcher.cfg`.
    fn calibration_path() -> PathBuf {
        settings_path().with_file_name(dinput::FILE)
    }

    /// Whether this start shows the game the virtual wheel (logged), with
    /// the pedal calibration it was decided with ("" for none).
    fn wheel_start(setup: &dinput::Setup) -> (wheel::Start, String) {
        let calibration = fs::read_to_string(calibration_path()).unwrap_or_default();
        let start = wheel::decide(setup, &calibration, rea_launcher_win32::dinput::list);
        log_line(&start.describe(setup));
        (start, calibration)
    }

    /// `--download-directx`: the window's DirectX download without the
    /// window, logging progress every 10 percent.
    fn download_directx() -> Result<u32, String> {
        let pin = directx::pin();
        let root = directx_root();
        if download::installed(&pin, &root).is_some() {
            let note = directx::already_note();
            log_line(&note);
            command(&note);
            return Ok(0);
        }
        let job = std::sync::Arc::new(download::Job::default());
        let worker = job.clone();
        let handle = std::thread::spawn(move || {
            let fetch = http::WinHttp::new(concat!("SRRLauncher/", env!("CARGO_PKG_VERSION")));
            directx::install(&pin, &root, &disk::free_space, &fetch, &worker)
        });
        let mut logged = None;
        while !handle.is_finished() {
            if let download::Phase::Downloading { done, total } = job.phase() {
                let tenth = done * 10 / total.max(1);
                if logged != Some(tenth) {
                    log_line(&format!("directx: downloading {}%", tenth * 10));
                    logged = Some(tenth);
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(200));
        }
        let dir = handle
            .join()
            .map_err(|_| "the download stopped unexpectedly".to_string())??;
        let note = directx::done_note(directx::dlls(&dir).len(), &dir);
        log_line(&note);
        command(&note);
        Ok(0)
    }

    const WINDOW_CLOSED: u32 = 3;
    const WINDOW_UNAVAILABLE: u32 = 4;

    pub fn run() -> Result<u32, String> {
        log_line(concat!("SRRLauncher ", env!("CARGO_PKG_VERSION")));
        let settings_path = settings_path();
        // Validated up front, so a typo is reported even when the window
        // opens instead of playing.
        let args: Vec<String> = std::env::args().skip(1).collect();
        let cli = match config::command_line(&args) {
            Ok(cli) => cli,
            Err(help @ config::Stop::Help(_)) => {
                command(help.text());
                return Ok(0);
            }
            // A typo is printed like a command, never a play run's modal
            // box a script would wait on, and exits 2 (SDK v0.4.2).
            Err(bad) => {
                let text = bad.text();
                log_line(&format!("error: {}", text.lines().next().unwrap_or(text)));
                let mode = report::audience(report::Run::bad_command_line(&args)).mode();
                report::fatal(TITLE, text, mode);
                return Ok(report::BAD_COMMAND_LINE as u32);
            }
        };
        // One launcher at a time, held until the game exits (`_held` lives
        // to the end of `run`), `--check` included: a second start brings
        // the window forward, or refuses an action or Play with exit 5.
        let mut _held = match rea_launcher_win32::instance::single(instance::NAME) {
            Ok(guard) => Some(guard),
            Err(running) => {
                let action = instance::is_action(&cli.switches);
                let second = running.second_start(action, Window::Own(instance::WINDOW_TITLE));
                log_line(second.log_line());
                match instance::message(second, &cli.switches) {
                    // An action's outcome goes where its output goes.
                    Some(message) if action => command(&message),
                    Some(message) => play_note(&message),
                    None => {}
                }
                return Ok(second.exit_code() as u32);
            }
        };
        let settings_only = cli.has("--settings");
        let linux = cli.has("--linux");
        let no_window = cli.has("--no-window");
        let check_only = cli.has("--check");
        let setup_only = cli.has("--setup");
        if cli.has("--download-directx") {
            return download_directx();
        }
        // Before any window or game: the settings window's pad navigation
        // and the game both read XInput through Wine's bus.
        if wine::is_wine() {
            match wine::seed_winebus(&gamecfg::WINEBUS_VALUES) {
                Ok(true) => log_line(
                    "wine: controller bridge seeded (winebus: SDL mapped, hidraw/evdev off)",
                ),
                Ok(false) => {}
                Err(error) => log_line(&format!("warning: {error}")),
            }
        }
        let wants_window =
            settings_only || (!cli.options_given() && !no_window && !check_only && !setup_only);
        if wants_window {
            // On a fresh Wine prefix the window draws only through GLX,
            // which takes effect in a new process: the SDK runs this
            // launcher once more (the instance goes with it) and we exit
            // with that run's code.
            match gpu::prefer_glx_or_restart(_held.take()) {
                Glx::Restarted { exit_code } => {
                    log_line(&format!(
                        "Wine settings window: OpenGL through GLX (UseEGL=N); \
                         the restarted launcher exited with {exit_code}"
                    ));
                    return Ok(exit_code);
                }
                Glx::Ready {
                    instance: guard,
                    warning,
                } => {
                    _held = guard;
                    if let Some(warning) = warning {
                        log_line(&format!("warning: {warning}"));
                    }
                }
            }
            let saved = cfg::read_file(&settings_path).ok().flatten();
            match ui::show(&settings_path, &directx_root(), saved.as_deref(), linux) {
                Ok(ui::Outcome::Play) => {
                    log_line("settings window: play");
                    if settings_only {
                        return Ok(0);
                    }
                }
                Ok(ui::Outcome::Closed) => {
                    log_line("settings window: closed");
                    return Ok(if settings_only { WINDOW_CLOSED } else { 0 });
                }
                Err(error) => {
                    log_line(&format!("settings window unavailable: {error}"));
                    if settings_only {
                        return Ok(WINDOW_UNAVAILABLE);
                    }
                }
            }
        }

        let existing = cfg::read_file(&settings_path).ok().flatten();
        let template = config::template();
        let file_text = existing.as_deref().unwrap_or(&template);
        let (saved, warnings) = Settings::parse_file(file_text);
        for warning in warnings {
            log_line(&format!("warning: {warning}"));
        }
        let settings = saved.clone().merged(cli.settings.clone());
        let game = find_game(&settings)?;

        let read_exe = |dir: &Path, name: &str| fs::read(dir.join(name)).ok();
        let main_bytes = read_exe(&game, edition::MAIN_EXE);
        let sse1_bytes = read_exe(&game, edition::SSE1_EXE);
        let editions = GameEditions::from_bytes(main_bytes.as_deref(), sse1_bytes.as_deref());
        for (name, found) in [
            (edition::MAIN_EXE, editions.main),
            (edition::SSE1_EXE, editions.sse1),
        ] {
            match found {
                Some(Ok(known)) => log_line(&format!(
                    "{name}: {} (SHA-256 {})",
                    known.name,
                    identify::hex(&known.sha256)
                )),
                Some(Err(digest)) => log_line(&format!(
                    "{name}: unknown build, SHA-256 {}; never patched",
                    identify::hex(&digest)
                )),
                None => log_line(&format!("{name}: not in the game folder")),
            }
        }
        if !editions.playable() {
            return Err(editions.refusal());
        }
        log_line(&format!("game: {}", game.display()));
        if check_only {
            // Ready only when the game will see its language: the DLL and
            // its import, the redirect rule, and the HKCU values read back.
            let known: Vec<(&str, &[u8])> = [
                (edition::MAIN_EXE, editions.main_known(), &main_bytes),
                (edition::SSE1_EXE, editions.sse1_known(), &sse1_bytes),
            ]
            .into_iter()
            .filter_map(|(name, known, bytes)| Some((name, known.and(bytes.as_deref())?)))
            .collect();
            let mut problems = registry::hook_problems(hook_dll().is_some(), &known);
            // The wheel layer, when this start would show the game the wheel.
            let (start, _) = wheel_start(&settings.wheel);
            if start.shown {
                if bundled_dll(wheel::DLL).is_none() {
                    problems.push(dll_missing(wheel::DLL, LAYER_NEEDED));
                }
                for (name, bytes) in &known {
                    if let Err(error) = wheel::with_layer(bytes) {
                        problems.push(format!("{name}: {error}."));
                    }
                }
            }
            let values = registry::values(settings.language.as_deref(), &registry::earlier());
            if let Err(text) = registry::write(&values) {
                problems.push(text);
            }
            if !problems.is_empty() {
                return Err(format!("Not ready to play.\n\n{}", problems.join("\n\n")));
            }
            command(&format!(
                "Ready to play.\n\nGame folder: {}\n{}\nThe game's language: HKCU\\{}",
                game.display(),
                editions.names().join("\n"),
                registry::USER_KEY
            ));
            return Ok(0);
        }

        let runtime_dir = settings
            .runtime
            .clone()
            .unwrap_or_else(|| home().join("SegaRally"));
        paths::check_separate(&game, &runtime_dir)?;
        // The game from this copy may outlive its launcher (killed, or back
        // early from the isolated Wine desktop): never sync over it or
        // start a second one.
        let running: Vec<u32> = [edition::MAIN_EXE, edition::SSE1_EXE]
            .iter()
            .flat_map(|exe| process::find_running(&runtime_dir.join(exe)))
            .collect();
        if let Some(refused) = instance::before_play(&running) {
            log_line(&format!(
                "{} (the game from {} runs: process {running:?})",
                refused.log_line(),
                runtime_dir.display()
            ));
            if let Some(message) = instance::message(refused, &cli.switches) {
                play_note(&message);
            }
            return Ok(refused.exit_code() as u32);
        }
        if !linux {
            // Back on native Windows after a Linux run: drop our DXVK first,
            // so the sync brings the player's own d3d9.dll (if any) back.
            configure_dxvk(&runtime_dir, false)?;
        }
        let report_sync = runtime::sync(&game, &runtime_dir, linux)
            .map_err(|error| format!("cannot prepare {}: {error}", runtime_dir.display()))?;
        for warning in &report_sync.warnings {
            log_line(&format!("warning: {warning}"));
        }
        log_line(&format!(
            "runtime: {} ({} files copied)",
            runtime_dir.display(),
            report_sync.brought
        ));
        let renamed = runtime::disable_bootup_videos(&runtime_dir);
        if renamed > 0 {
            log_line(&format!(
                "disabled {renamed} bootup logo video(s) in the runtime"
            ));
        }

        // The DirectX 9 files the player downloaded, if any.
        let directx_dir = download::installed(&directx::pin(), &directx_root());
        let directx_files = directx::for_launch(&game, &runtime_dir, directx_dir.as_deref());
        for line in &directx_files.log {
            log_line(line);
        }

        // The game's own configuration, written to the real Windows Documents
        // and Public Documents known folders (issue #14: OneDrive Known Folder
        // Move redirects Documents away from %USERPROFILE%\Documents).
        let documents_dir = rea_launcher_win32::known_folder::documents()
            .ok_or("cannot locate the Documents folder")?;
        let public_documents_dir = rea_launcher_win32::known_folder::public_documents()
            .unwrap_or_else(|| documents_dir.clone());
        let documents = gamecfg::documents_paths_from_dirs(&documents_dir, &public_documents_dir);
        let config_path = documents.saved_games.join("config.ini");
        let config_read = match fs::read(&config_path) {
            Ok(bytes) => Ok(bytes),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
                match rea_launcher_win32::known_folder::legacy_documents() {
                    Some(legacy) if legacy != documents_dir => {
                        let legacy_cfg = legacy
                            .join("SEGA Rally")
                            .join("Saved Games")
                            .join("config.ini");
                        fs::read(&legacy_cfg).or(Err(err))
                    }
                    _ => Err(err),
                }
            }
            Err(err) => Err(err),
        };
        let screen = screen::screen_size();
        let wine = wine::is_wine();
        let env = Env {
            wine,
            linux,
            gamescope: std::env::var_os("GAMESCOPE_WAYLAND_DISPLAY").is_some(),
            screen,
            mode_supported: true,
            config_resolution: config_read
                .as_ref()
                .ok()
                .and_then(|bytes| gamecfg::resolution_in(bytes)),
            dll_overrides: std::env::var("WINEDLLOVERRIDES").ok(),
            directx: directx_files.dlls.clone(),
            runtime: runtime_dir.display().to_string(),
            earlier: registry::earlier(),
        };
        let mut plan = plan::plan(&settings, &editions, &env);
        if !wine && !screen::mode_supported(plan.resolution.0, plan.resolution.1) {
            plan = plan::plan(
                &settings,
                &editions,
                &Env {
                    mode_supported: false,
                    ..env
                },
            );
        }
        // Right before the start: does the game see the virtual wheel? The
        // layer, its file and config.ini's Mapping follow this one decision.
        let (start, calibration) = wheel_start(&settings.wheel);
        let plan = plan.with_wheel(&start, &settings.wheel, &calibration);
        for note in &plan.notes {
            log_line(note);
        }

        // Patches: from the game folder's pristine bytes into the private
        // copy, every launch, so a choice switched off needs no restore.
        for (name, sets) in &plan.patches {
            let pristine = if *name == edition::MAIN_EXE {
                main_bytes.as_deref()
            } else {
                sse1_bytes.as_deref()
            }
            .ok_or("a game executable disappeared")?;
            let patched = patches::apply(pristine, sets, plan.key_table.as_ref())
                .map_err(|error| format!("{name}: {} refused: {error}", patches::names(sets)))?;
            // Last, so the patch sets see the game's own layout.
            let patched =
                registry::with_hook(&patched).map_err(|error| format!("{name}: {error}"))?;
            // While the game is shown the virtual wheel, the layer too.
            let patched = if plan.wheel_ini.is_some() {
                wheel::with_layer(&patched).map_err(|error| format!("{name}: {error}"))?
            } else {
                patched
            };
            let target = runtime_dir.join(name);
            if fs::read(&target).ok().as_deref() != Some(&patched[..]) {
                fsx::install(&target, &patched)
                    .map_err(|error| format!("cannot write the private copy of {name}: {error}"))?;
            }
            log_line(&format!(
                "{name}: patches {}, imports {} (SHA-256 {})",
                patches::names(sets),
                plan.imports().join(", "),
                identify::hex(&identify::sha256(&patched))
            ));
        }
        // The wheel layer and its settings, before config.ini binds the
        // wheel: a missing DLL stops here, with the player's file untouched.
        if let Some(ini) = &plan.wheel_ini {
            install_dll(&runtime_dir, wheel::DLL, LAYER_NEEDED)?;
            fsx::install(&runtime_dir.join(dinput::FILE), ini)
                .map_err(|error| format!("cannot write {}: {error}", dinput::FILE))?;
        }
        log_line(&format!("launch executable: {}", plan.launch));
        match plan.display {
            srr_launcher::display::Plan::Fullscreen => {}
            srr_launcher::display::Plan::WineDesktop => log_line(&format!(
                "display: an isolated Wine desktop ({}), the game at {}x{}",
                plan.command.get(1).map_or("", String::as_str),
                plan.resolution.0,
                plan.resolution.1
            )),
            srr_launcher::display::Plan::Borderless => log_line(&format!(
                "display: borderless, the game at {}x{} scaled to the screen",
                plan.resolution.0, plan.resolution.1
            )),
            srr_launcher::display::Plan::WarnPortrait => log_line(
                "warning: the current monitor is portrait; the game's fullscreen switch may fail",
            ),
            srr_launcher::display::Plan::WarnUnsupportedMode => log_line(&format!(
                "warning: the monitor has no {}x{} mode; the game's fullscreen switch may fail",
                plan.resolution.0, plan.resolution.1
            )),
        }

        gamecfg::prepare_documents(&documents)?;
        let removed = gamecfg::remove_old_seeds(&documents);
        if removed > 0 {
            log_line(&format!(
                "saves: removed {removed} empty save file(s) left by an earlier release; \
                 the game creates them"
            ));
        }
        // Earlier releases built config.ini at `config.ini.srr-tmp`.
        if let Err(error) =
            fsx::remove_stale_temps_here(&documents.saved_games, &[gamecfg::OLD_TEMP_SUFFIX])
        {
            log_line(&format!("warning: {error}"));
        }
        let owned_path = runtime_dir.join(runtime::CONFIG_OWNED);
        let mut owned = Owned::load(&owned_path).unwrap_or_default();
        let seeded = config_read.is_err();
        let before = config_read.as_ref().ok().cloned();
        // The player's own Mapping from the backup, for a file that still
        // binds the virtual wheel when nothing records it (owner decision
        // 2026-12-14: the wheel's Mapping, the player's file backed up).
        let backup_path = gamecfg::backup_path(&config_path);
        let controller = match &plan.controller {
            gamecfg::Controller::Pad { rumble, .. } => gamecfg::Controller::Pad {
                rumble: *rumble,
                fallback: fs::read(&backup_path)
                    .ok()
                    .and_then(|bytes| gamecfg::backup_mapping(&bytes)),
            },
            wheel => wheel.clone(),
        };
        match gamecfg::next_config_for(
            config_read,
            plan.seed,
            &plan.graphics,
            &controller,
            &mut owned,
        ) {
            Ok((bytes, edit)) => {
                if let Some(gamecfg::MappingEdit::Wheel { changed: true }) = edit {
                    match gamecfg::backup(&config_path, before.as_deref()) {
                        Ok(Some(path)) => {
                            log_line(&format!("config.ini: backed up to {}", path.display()))
                        }
                        Ok(None) => {}
                        Err(error) => {
                            return Err(format!(
                                "cannot back up {} before writing the wheel's controls: {error}",
                                config_path.display()
                            ));
                        }
                    }
                }
                fsx::write_atomic(&config_path, bytes)
                    .map_err(|error| format!("cannot write {}: {error}", config_path.display()))?;
                owned
                    .save(&owned_path)
                    .map_err(|error| format!("cannot save {}: {error}", owned_path.display()))?;
                let edit = edit.map_or(String::new(), |edit| format!("; {}", edit.describe()));
                log_line(&format!(
                    "config.ini: {} ({}x{}; set in launcher.cfg: {:?}{edit})",
                    if seeded { "seeded" } else { "updated" },
                    plan.resolution.0,
                    plan.resolution.1,
                    plan.graphics
                ));
            }
            Err(error) => log_line(&format!(
                "warning: cannot read {} ({error}); left unchanged",
                config_path.display()
            )),
        }

        install_dll(&runtime_dir, registry::HOOK_DLL, HOOK_NEEDED)?;
        registry::write(&plan.registry)?;
        log_line(&format!(
            "registry: HKCU\\{} {}, read back; the game reads it there ({})",
            registry::USER_KEY,
            registry::describe(&plan.registry),
            plan.game_env
                .iter()
                .map(|(name, value)| format!("{name}={value}"))
                .collect::<Vec<_>>()
                .join(" ")
        ));

        if plan.install_dxvk {
            configure_dxvk(&runtime_dir, true)?;
        }
        if let Some(conf) = &plan.dxvk_conf {
            fsx::install(&runtime_dir.join("dxvk.conf"), conf)
                .map_err(|error| format!("cannot write dxvk.conf: {error}"))?;
            log_line(&format!("dxvk.conf: {}", conf.trim()));
        }

        if existing.is_none() || saved.game.as_ref() != Some(&game) {
            let text = config::set_key(file_text, "game", &game.display().to_string());
            fsx::write_atomic(&settings_path, text)
                .map_err(|error| format!("cannot save {}: {error}", settings_path.display()))?;
        }
        if plan.gpu_preference {
            match gpu::prefer_fast_gpu(&runtime_dir.join(plan.launch)) {
                Ok(true) => log_line("Windows high-performance GPU preference set"),
                Ok(false) => {}
                Err(error) => log_line(&format!("warning: {error}")),
            }
        }
        if setup_only {
            log_line("setup complete");
            return Ok(0);
        }

        let mut command = Command::new(&plan.command[0]);
        command.args(&plan.command[1..]);
        for (name, value) in &plan.game_env {
            command.env(name, value);
        }
        if let Some(overrides) = &plan.dll_overrides {
            log_line(&format!("wine: DLL overrides {overrides}"));
            command.env("WINEDLLOVERRIDES", overrides);
        }
        // Wine ignores WINEDLLOVERRIDES in a child's environment block
        // (SDK v0.3.3): the bundled DLLs go into the game's per-exe
        // registry overrides; values the player set are kept.
        if wine {
            use rea_launcher_win32::wine::{self as winereg, DllMode};
            let on: Vec<(&str, DllMode)> = plan
                .app_dlls
                .iter()
                .map(|dll| (dll.as_str(), DllMode::NativeThenBuiltin))
                .collect();
            let off: Vec<(&str, DllMode)> = plan
                .app_dlls_off
                .iter()
                .map(|dll| (dll.as_str(), DllMode::NativeThenBuiltin))
                .collect();
            match winereg::remove_app_dll_overrides(plan.launch, &off) {
                Ok(removed) if !removed.is_empty() => log_line(&format!(
                    "wine: per-exe DLL overrides removed for {}: {}",
                    plan.launch,
                    removed.join(",")
                )),
                Ok(_) => {}
                Err(error) => log_line(&format!("warning: {error}")),
            }
            match winereg::app_dll_overrides(plan.launch, &on) {
                Ok(applied) => {
                    if !on.is_empty() {
                        log_line(&format!(
                            "wine: per-exe DLL overrides for {} (native,builtin): written {:?}, already ours {:?}, same value, not ours (kept) {:?}, the player's kept {:?}",
                            plan.launch,
                            applied.written,
                            applied.ours,
                            applied.matching,
                            applied.player
                        ));
                    }
                }
                Err(error) => log_line(&format!("warning: {error}")),
            }
        }
        let status = command
            .current_dir(&runtime_dir)
            .status()
            .map_err(|error| format!("cannot start {}: {error}", plan.command.join(" ")))?;
        xinput::stop_rumble();
        let code = status.code().unwrap_or(1) as u32;
        log_line(&format!("game exited with {code} (0x{code:08X})"));
        if code >= 0xC000_0000 {
            let detail = if code == 0xC000_0135 {
                "a required DLL (such as d3dx9_35.dll or xinput1_3.dll) was not found. \
                 Open the launcher and click Download under Microsoft DirectX 9 files, \
                 or run: SRRLauncher --download-directx"
            } else {
                "a Windows startup error or crash occurred"
            };
            let msg = format!(
                "{} exited with error 0x{code:08X} ({detail}).\n\nSee {} for details.",
                plan.launch,
                home().join("launcher.log").display()
            );
            fatal(&msg);
        }
        Ok(code)
    }
}
