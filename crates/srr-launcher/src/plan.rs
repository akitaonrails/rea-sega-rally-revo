//! Everything one launch will do, worked out without touching the disk,
//! the registry or Wine: which executable runs, which patch sets go into
//! which executable, the `config.ini` keys, the registry values, the DXVK
//! file, `WINEDLLOVERRIDES` and the command line. `main.rs` carries the
//! plan out; the tests (and the golden snapshots in `tests/snapshots/`)
//! check it option by option.

use rea_launcher::patch::PatchSet;

use crate::config::{Aspect, DisplayMode, Quality, Settings};
use crate::display;
use crate::edition::{GameEditions, MAIN_EXE, SSE1_EXE};
use crate::gamecfg::{self, Graphics};
use crate::patches;
use crate::registry::{self, Earlier};
use crate::wheel::{self, Start};
use rea_launcher::wheel::dinput::Setup;
use rea_launcher_win32::reg::Value;

/// What the launch depends on besides the settings and the game folder.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Env {
    /// Running under Wine or Proton.
    pub wine: bool,
    /// `--linux`: srr-play or the AppImage, which bring DXVK.
    pub linux: bool,
    /// Inside gamescope.
    pub gamescope: bool,
    /// The monitor's size in pixels.
    pub screen: Option<(u32, u32)>,
    /// Native Windows has a display mode of the game's size.
    pub mode_supported: bool,
    /// The resolution an existing `config.ini` holds.
    pub config_resolution: Option<(u32, u32)>,
    /// `WINEDLLOVERRIDES` as the launcher inherited it.
    pub dll_overrides: Option<String>,
    /// The DirectX 9 DLLs the player downloaded (file names).
    pub directx: Vec<String>,
    /// The private copy as Windows spells it.
    pub runtime: String,
    /// The game's registry values from before (carried over into HKCU).
    pub earlier: Earlier,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    /// The executable that runs.
    pub launch: &'static str,
    /// For each known executable of the folder, the patch sets its private
    /// copy gets (none: the pristine bytes).
    pub patches: Vec<(&'static str, Vec<&'static PatchSet>)>,
    /// The size the game runs at.
    pub resolution: (u32, u32),
    pub aspect: Aspect,
    /// The values a new `config.ini` is seeded with.
    pub seed: ((u32, u32), Quality, bool),
    /// The `config.ini` options set in `launcher.cfg`.
    pub graphics: Graphics,
    /// The pad-vibration switch set in `launcher.cfg` (`None`: the
    /// game's own value stays).
    pub rumble: Option<bool>,
    /// What `config.ini`'s `Mapping` is for this start: the player's pad,
    /// or the virtual wheel ([`Plan::with_wheel`]).
    pub controller: gamecfg::Controller,
    /// The runtime's `rea_wheel.ini` while the game is shown the virtual
    /// wheel: the runtime exe then imports the wheel layer too.
    pub wheel_ini: Option<String>,
    /// The values under `HKCU\Software\Sega\SEGA Rally`.
    pub registry: Vec<Value>,
    /// Variables for the game process: the close hook's registry
    /// redirect.
    pub game_env: Vec<(&'static str, String)>,
    /// `dxvk.conf` in the private copy (any DXVK reads it: ours or Proton's).
    pub dxvk_conf: Option<String>,
    /// Put the bundled DXVK `d3d9.dll` into the private copy.
    pub install_dxvk: bool,
    /// `WINEDLLOVERRIDES` for the game, when it changes (kept, but Wine
    /// ignores it in a child's environment block: see `app_dlls`).
    pub dll_overrides: Option<String>,
    /// Under Wine, the DLLs that get `native,builtin` in
    /// `HKCU\Software\Wine\AppDefaults\<launch>\DllOverrides` (SDK
    /// `app_dll_overrides`; values the player set are kept).
    pub app_dlls: Vec<String>,
    /// Under Wine, our earlier per-exe overrides to take back (components
    /// off or files gone; SDK `remove_app_dll_overrides`).
    pub app_dlls_off: Vec<String>,
    /// The key table for the keys set (`None`: the manual's keys).
    pub key_table: Option<[u8; 256]>,
    pub display: display::Plan,
    /// The program and its arguments.
    pub command: Vec<String>,
    /// Ask Windows for the fast GPU (native Windows only).
    pub gpu_preference: bool,
    /// Decisions worth a line in `launcher.log`.
    pub notes: Vec<String>,
}

/// The plan for `settings` (file and command line merged) on a game folder
/// whose executables are `editions` (at least one known: see
/// [`GameEditions::playable`]).
pub fn plan(settings: &Settings, editions: &GameEditions, env: &Env) -> Plan {
    let mut notes = Vec::new();
    let main = editions.main_known();
    let sse1 = editions.sse1_known();

    // The stutter fix: the clean SSE1 build gets it; an SSE1 build that
    // already has it runs as it is.
    let wanted = settings.effective_stutter_fix();
    let pacer = wanted && sse1.is_some_and(|e| e.pacer_fixable);
    if wanted && !pacer {
        notes.push(format!(
            "stutter fix: needs the clean {SSE1_EXE}, which is not in the game folder; \
             running unpatched"
        ));
    }
    let launch = if pacer || main.is_none() {
        SSE1_EXE
    } else {
        MAIN_EXE
    };

    // The picture: an option set in launcher.cfg is written; unset keeps
    // the game's own value (the seed only for a new config.ini).
    let effective = settings.effective_resolution(env.screen);
    let resolution = match settings.resolution {
        Some(_) => effective,
        None => env.config_resolution.unwrap_or(effective),
    };
    let graphics = Graphics {
        resolution: settings.resolution.map(|_| effective),
        quality: settings.quality,
        anti_aliasing: settings.anti_aliasing,
        vsync: settings.vsync,
    };
    let seed = (
        effective,
        settings.effective_quality(),
        settings.effective_vsync(),
    );
    let aspect = Aspect::for_resolution(resolution);
    if aspect != Aspect::Native {
        notes.push(format!(
            "aspect: {}x{} is {}; aspect fix in the private copy",
            resolution.0,
            resolution.1,
            aspect.key()
        ));
    }

    let borderless = settings.effective_display_mode() == DisplayMode::Borderless;
    let steady_exposure = !settings.effective_auto_exposure();
    let keys = settings.effective_keys();
    let key_table = (!keys.is_default()).then(|| keys.table());
    let mut patches = Vec::new();
    for (name, edition) in [(MAIN_EXE, main), (SSE1_EXE, sse1)] {
        let Some(edition) = edition else { continue };
        let mut sets: Vec<&'static PatchSet> = Vec::new();
        if name == SSE1_EXE && pacer && !edition.pacer_applied {
            sets.push(&patches::PACER);
            sets.push(&patches::TIMER);
        }
        // The boot logo videos are switched off in the runtime; the launched
        // exe must not wait for them (issue #5).
        if name == launch
            && let Some(set) = patches::video_set(edition.sha256)
        {
            sets.push(set);
        }
        if name == launch
            && let Some(set) = patches::wheel_set(edition.sha256)
        {
            sets.push(set);
        }
        if steady_exposure && name == launch {
            match patches::steady_exposure_set(edition.sha256) {
                Some(set) => sets.push(set),
                None => notes.push(format!(
                    "auto-exposure: turning it off needs the clean {SSE1_EXE}; running with the \
                     game's auto-exposure"
                )),
            }
        }
        if let Some(set) = patches::aspect_set(edition.sha256, aspect) {
            sets.push(set);
        }
        let wanted = [
            (
                borderless,
                patches::borderless_set(edition.sha256),
                "borderless",
            ),
            (
                key_table.is_some(),
                patches::keys_set(edition.sha256),
                "keys",
            ),
        ];
        for (on, set, what) in wanted {
            match (on, set) {
                (true, Some(set)) => sets.push(set),
                (true, None) if name == launch => notes.push(format!(
                    "{what}: not available for this {name} (it needs the clean SEGA Rally_SSE1.exe \
                     or the NoDVD SEGA Rally.exe); running without"
                )),
                _ => {}
            }
        }
        patches.push((name, sets));
    }
    if key_table.is_some() {
        notes.push(format!(
            "keys: {} (every other key as in the manual)",
            keys.text()
        ));
    }

    if let Some(on) = settings.rumble {
        notes.push(format!(
            "rumble: {} (the game's controller string, the pad's own settings are kept)",
            if on { "on" } else { "off" }
        ));
    }
    let registry = registry::values(settings.language.as_deref(), &env.earlier);
    let dxvk = env.linux || env.wine;
    let dxvk_conf = dxvk.then(|| gamecfg::dxvk_conf(settings.effective_frame_limit().fps()));
    let native = crate::directx::override_names(&env.directx);
    let (app_dlls, app_dlls_off) = if env.wine {
        let mut on: Vec<String> = Vec::new();
        if env.linux {
            on.push("d3d9".into());
        }
        on.extend(native.iter().cloned());
        let off = std::iter::once("d3d9".to_string())
            .chain(crate::directx::all_override_names())
            .filter(|name| !on.contains(name))
            .collect();
        (on, off)
    } else {
        (Vec::new(), Vec::new())
    };
    let dll_overrides = if dxvk {
        gamecfg::wine_overrides(env.dll_overrides.as_deref(), env.linux, &native)
    } else {
        None
    };

    let portrait = env.screen.is_some_and(|(width, height)| width < height);
    let launch_borderless = borderless
        && patches
            .iter()
            .any(|(name, sets)| *name == launch && sets.iter().any(|set| set.name == "borderless"));
    let display = display::plan(
        env.wine,
        env.gamescope,
        portrait,
        env.wine || env.mode_supported,
        launch_borderless,
    );
    // Borderless under plain Wine: the isolated desktop covers the screen
    // and the game's window covers the desktop, scaling its resolution.
    let desktop = if launch_borderless {
        env.screen
            .and_then(crate::config::landscape)
            .unwrap_or(resolution)
    } else {
        resolution
    };
    let exe = format!("{}\\{launch}", env.runtime.trim_end_matches('\\'));
    let command = match display {
        display::Plan::WineDesktop => vec![
            "explorer".to_string(),
            format!("/desktop=SegaRally,{}x{}", desktop.0, desktop.1),
            exe,
        ],
        _ => vec![exe],
    };
    Plan {
        launch,
        patches,
        resolution,
        aspect,
        seed,
        graphics,
        rumble: settings.rumble,
        controller: gamecfg::Controller::Pad {
            rumble: settings.rumble,
            fallback: None,
        },
        wheel_ini: None,
        registry,
        game_env: {
            let mut env = registry::game_env();
            env.push((wheel::MODE_ENV, wheel::mode_value(false).to_owned()));
            env
        },
        dxvk_conf,
        install_dxvk: env.linux,
        dll_overrides,
        app_dlls,
        app_dlls_off,
        key_table,
        display,
        command,
        gpu_preference: !env.wine,
        notes,
    }
}

impl Plan {
    /// This plan for a start that decided `start` (`wheel::decide`) with the
    /// Wheel tab's `setup` and calibration file (`calibration`): while the
    /// game is shown the virtual wheel the runtime exe imports the layer,
    /// which gets its `rea_wheel.ini` and `REA_WHEEL_MODE=on`, and
    /// `config.ini`'s `Mapping` binds the wheel (force feedback on unless
    /// its strength is 0). Otherwise the plan stays as [`plan`] made it.
    pub fn with_wheel(mut self, start: &Start, setup: &Setup, calibration: &str) -> Plan {
        if !start.shown {
            return self;
        }
        let rumble = match self.controller {
            gamecfg::Controller::Pad { rumble, .. } | gamecfg::Controller::Wheel { rumble, .. } => {
                rumble
            }
        };
        let ffb = setup.ffb.strength > 0;
        self.controller = gamecfg::Controller::Wheel {
            rumble,
            ffb,
            bindings: start.bindings(),
        };
        self.wheel_ini = Some(wheel::runtime_ini(setup, calibration));
        for (name, value) in &mut self.game_env {
            if *name == wheel::MODE_ENV {
                *value = wheel::mode_value(true).to_owned();
            }
        }
        self.notes.push(format!(
            "wheel: the game's Mapping binds the virtual wheel (steering X, accelerator Y+, \
             brake Y-, force feedback {}, steering lock {})",
            if ffb { "on" } else { "off" },
            setup.value("wheel_lock").unwrap_or_default()
        ));
        self
    }

    /// The DLLs the runtime exes import, in order: the close hook, then the
    /// wheel layer while the game is shown the virtual wheel.
    pub fn imports(&self) -> Vec<&'static str> {
        let mut dlls = vec![registry::HOOK_DLL];
        if self.wheel_ini.is_some() {
            dlls.push(wheel::DLL);
        }
        dlls
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{FrameLimit, Look};
    use crate::edition::{MAIN_NODVD_BUILD, SSE1_CLEAN_BUILD, SSE1_PACER_BUILD};

    const RIP: GameEditions = GameEditions {
        main: Some(Ok(&MAIN_NODVD_BUILD)),
        sse1: Some(Ok(&SSE1_CLEAN_BUILD)),
    };

    fn linux() -> Env {
        Env {
            wine: true,
            linux: true,
            screen: Some((3840, 2160)),
            runtime: r"C:\users\me\AppData\Local\SRRLauncher\SegaRally".into(),
            ..Env::default()
        }
    }

    fn windows() -> Env {
        Env {
            screen: Some((2560, 1440)),
            mode_supported: true,
            runtime: r"C:\Users\José\AppData\Local\SRRLauncher\SegaRally".into(),
            ..Env::default()
        }
    }

    fn file(text: &str) -> Settings {
        let (settings, warnings) = Settings::parse_file(text);
        assert!(warnings.is_empty(), "{warnings:?}");
        settings
    }

    fn sets(plan: &Plan, exe: &str) -> Vec<&'static str> {
        plan.patches
            .iter()
            .find(|(name, _)| *name == exe)
            .map(|(_, sets)| sets.iter().map(|set| set.name).collect())
            .unwrap_or_default()
    }

    #[test]
    fn stutter_fix_on_runs_the_patched_sse1_build() {
        let plan = plan(&file("stutter_fix = on\n"), &RIP, &linux());
        assert_eq!(plan.launch, SSE1_EXE);
        // The stutter fix brings the simulation thread's 1 ms timer.
        assert_eq!(sets(&plan, SSE1_EXE), ["pacer", "timer", "video", "wheel"]);
        assert_eq!(sets(&plan, MAIN_EXE), Vec::<&str>::new());
        assert!(plan.notes.is_empty());
    }

    #[test]
    fn stutter_fix_off_runs_the_main_build_unpatched() {
        let plan = plan(&file("stutter_fix = off\n"), &RIP, &linux());
        assert_eq!(plan.launch, MAIN_EXE);
        assert!(plan.patches.iter().all(|(_, sets)| sets.is_empty()));
    }

    #[test]
    fn the_launched_clean_sse1_build_ends_boot_videos_that_cannot_play() {
        // Issue #5: the stutter fix off, with only the clean SSE1 build, it
        // is still the launched exe and still gets the video fix.
        let sse1_only = GameEditions {
            main: None,
            sse1: Some(Ok(&SSE1_CLEAN_BUILD)),
        };
        let plan = plan(&file("stutter_fix = off\n"), &sse1_only, &windows());
        assert_eq!(plan.launch, SSE1_EXE);
        assert_eq!(sets(&plan, SSE1_EXE), ["video", "wheel"]);
        // Not launched: left alone.
        let plan = super::plan(&file("stutter_fix = off\n"), &RIP, &windows());
        assert_eq!(sets(&plan, SSE1_EXE), Vec::<&str>::new());
    }

    #[test]
    fn stutter_fix_without_the_clean_build_says_so() {
        let nodvd = GameEditions {
            main: Some(Ok(&MAIN_NODVD_BUILD)),
            sse1: None,
        };
        let plan = plan(&Settings::default(), &nodvd, &linux());
        assert_eq!(plan.launch, MAIN_EXE);
        assert!(plan.notes[0].contains("running unpatched"));
        // An SSE1 build that already has the fix runs as it is.
        let fixed = GameEditions {
            main: None,
            sse1: Some(Ok(&SSE1_PACER_BUILD)),
        };
        let plan = super::plan(&Settings::default(), &fixed, &linux());
        assert_eq!(plan.launch, SSE1_EXE);
        assert_eq!(sets(&plan, SSE1_EXE), Vec::<&str>::new());
        // An unknown SSE1 next to a known main build is never patched.
        let odd = GameEditions {
            main: Some(Ok(&MAIN_NODVD_BUILD)),
            sse1: Some(Err([7; 32])),
        };
        let plan = super::plan(&Settings::default(), &odd, &linux());
        assert_eq!(plan.patches.len(), 1);
        assert_eq!(plan.launch, MAIN_EXE);
    }

    #[test]
    fn resolution_reaches_config_ini_the_desktop_and_the_aspect_fix() {
        let plan = plan(&file("resolution = 3440x1440\n"), &RIP, &linux());
        assert_eq!(plan.graphics.resolution, Some((3440, 1440)));
        assert_eq!(plan.aspect, Aspect::Ultra21);
        assert_eq!(
            sets(&plan, SSE1_EXE),
            ["pacer", "timer", "video", "wheel", "aspect 21:9"]
        );
        assert_eq!(sets(&plan, MAIN_EXE), ["aspect 21:9"]);
        assert_eq!(plan.command[1], "/desktop=SegaRally,3440x1440");
        let plan = super::plan(&file("resolution = 5120x1440\n"), &RIP, &linux());
        assert_eq!(sets(&plan, MAIN_EXE), ["aspect 32:9"]);
        // auto: the screen's size, written.
        let plan = super::plan(&file("resolution = auto\n"), &RIP, &linux());
        assert_eq!(plan.graphics.resolution, Some((3840, 2160)));
        assert_eq!(plan.aspect, Aspect::Native);
        // unset: config.ini's own value stays and is what runs.
        let env = Env {
            config_resolution: Some((2560, 1080)),
            ..linux()
        };
        let plan = super::plan(&Settings::default(), &RIP, &env);
        assert_eq!(plan.graphics.resolution, None);
        assert_eq!(plan.resolution, (2560, 1080));
        assert_eq!(plan.aspect, Aspect::Ultra21);
        assert_eq!(plan.seed.0, (3840, 2160));
    }

    #[test]
    fn quality_and_vsync_reach_config_ini_only_when_set() {
        let plan = plan(&file("quality = ultra\nvsync = off\n"), &RIP, &linux());
        assert_eq!(plan.graphics.quality, Some(Quality::Ultra));
        assert_eq!(plan.graphics.vsync, Some(false));
        assert_eq!(plan.seed.1, Quality::Ultra);
        let plan = super::plan(&Settings::default(), &RIP, &linux());
        assert_eq!(plan.graphics, Graphics::default());
        assert_eq!(plan.seed, ((3840, 2160), Quality::High, true));
    }

    #[test]
    fn frame_limit_reaches_dxvk_conf_under_dxvk_only() {
        let plan = plan(&file("frame_limit = 120\n"), &RIP, &linux());
        assert_eq!(plan.dxvk_conf.as_deref(), Some("d3d9.maxFrameRate = 120\n"));
        let plan = super::plan(&file("frame_limit = off\n"), &RIP, &linux());
        assert!(
            plan.dxvk_conf
                .as_deref()
                .unwrap()
                .starts_with("# no frame limit")
        );
        let plan = super::plan(&file("frame_limit = 120\n"), &RIP, &windows());
        assert_eq!(plan.dxvk_conf, None);
        assert_eq!(
            Settings::default().effective_frame_limit(),
            FrameLimit::Fps60
        );
    }

    #[test]
    fn language_reaches_the_games_key_through_the_redirect() {
        use rea_launcher_win32::reg::{Data, When};
        let language = |plan: &Plan| {
            let value = plan.registry.iter().find(|v| v.name == "language").unwrap();
            (value.data.clone(), value.when)
        };
        let plan = plan(&file("language = polish\n"), &RIP, &windows());
        assert_eq!(
            language(&plan),
            (Data::String("Polish".into()), When::Always)
        );
        // Unset: the player's earlier value fills a missing one.
        let env = Env {
            earlier: Earlier {
                language: Some("Spanish".into()),
                sku: None,
            },
            ..windows()
        };
        let plan = super::plan(&Settings::default(), &RIP, &env);
        assert_eq!(
            language(&plan),
            (Data::String("Spanish".into()), When::IfMissing)
        );
        // Windows and Wine alike: the game reads its HKLM key from HKCU.
        for env in [windows(), linux()] {
            let plan = super::plan(&Settings::default(), &RIP, &env);
            let mut env = registry::game_env();
            env.push((wheel::MODE_ENV, "off".to_owned()));
            assert_eq!(plan.game_env, env);
        }
    }

    #[test]
    fn a_look_from_the_command_line_reaches_the_game() {
        let cli = Settings::parse_args(["--look", "original"].map(String::from)).unwrap();
        let settings = file("quality = ultra\nresolution = 3840x2160\n").merged(cli.settings);
        let plan = plan(&settings, &RIP, &linux());
        assert_eq!(plan.graphics.resolution, Some((1280, 720)));
        assert_eq!(plan.graphics.quality, Some(Quality::Normal));
        assert_eq!(plan.graphics.vsync, Some(true));
        assert_eq!(settings.look, Some(Look::Original));
    }

    #[test]
    fn wine_overrides_carry_dxvk_and_the_directx_files() {
        let env = Env {
            dll_overrides: Some("mscoree,mshtml=".into()),
            directx: vec!["d3dx9_35.dll".into()],
            ..linux()
        };
        let plan = plan(&Settings::default(), &RIP, &env);
        assert_eq!(
            plan.dll_overrides.as_deref(),
            Some("d3d9,d3dx9_35=n,b;mscoree,mshtml=")
        );
        assert!(plan.install_dxvk);
        // Proton running the launcher directly: no DXVK of ours.
        let proton = Env {
            linux: false,
            ..env.clone()
        };
        let plan = super::plan(&Settings::default(), &RIP, &proton);
        assert_eq!(
            plan.dll_overrides.as_deref(),
            Some("d3dx9_35=n,b;mscoree,mshtml=")
        );
        assert!(!plan.install_dxvk);
        // Native Windows: no Wine environment at all.
        let plan = super::plan(&Settings::default(), &RIP, &windows());
        assert_eq!(plan.dll_overrides, None);
        assert!(plan.gpu_preference);
    }

    #[test]
    fn wine_gets_per_exe_dll_overrides_for_what_we_bundle() {
        // SDK v0.3.3: Wine ignores WINEDLLOVERRIDES in the game's
        // environment block, so the bundled DLLs go into the registry
        // (AppDefaults\<exe>\DllOverrides, native,builtin).
        let env = Env {
            directx: vec!["d3dx9_35.dll".into(), "D3DCompiler_43.dll".into()],
            ..linux()
        };
        let plan = plan(&Settings::default(), &RIP, &env);
        assert_eq!(plan.app_dlls, ["d3d9", "d3dx9_35", "d3dcompiler_43"]);
        // Everything else we could have written earlier is taken back
        // (only values still equal to ours are removed).
        assert!(plan.app_dlls_off.contains(&"d3dx9_24".to_string()));
        assert!(plan.app_dlls_off.contains(&"d3dcompiler_42".to_string()));
        assert!(!plan.app_dlls_off.contains(&"d3dx9_35".to_string()));
        assert!(!plan.app_dlls_off.contains(&"d3d9".to_string()));
        // Proton without --linux: no DXVK of ours, so d3d9 is taken back.
        let proton = Env {
            linux: false,
            directx: vec![],
            ..env
        };
        let plan = super::plan(&Settings::default(), &RIP, &proton);
        assert!(plan.app_dlls.is_empty());
        assert!(plan.app_dlls_off.contains(&"d3d9".to_string()));
        assert!(plan.app_dlls_off.contains(&"d3dx9_35".to_string()));
        // Native Windows: no registry overrides at all.
        let plan = super::plan(&Settings::default(), &RIP, &windows());
        assert!(plan.app_dlls.is_empty() && plan.app_dlls_off.is_empty());
    }

    #[test]
    fn the_display_follows_the_host() {
        let plan = plan(&Settings::default(), &RIP, &linux());
        assert_eq!(plan.display, display::Plan::WineDesktop);
        assert_eq!(plan.command[0], "explorer");
        let gamescope = Env {
            gamescope: true,
            ..linux()
        };
        let plan = super::plan(&Settings::default(), &RIP, &gamescope);
        assert_eq!(plan.display, display::Plan::Fullscreen);
        assert_eq!(plan.command.len(), 1);
        let unsupported = Env {
            mode_supported: false,
            ..windows()
        };
        let plan = super::plan(&Settings::default(), &RIP, &unsupported);
        assert_eq!(plan.display, display::Plan::WarnUnsupportedMode);
    }

    /// Every option, from its flag to what it changes; a new option
    /// without a case here fails.
    /// A Logitech G29 as DirectInput lists it, pedals resting.
    fn g29() -> rea_launcher::wheel::rig::Device {
        use rea_launcher::wheel::{DeviceId, DeviceState, Kind};
        let state = DeviceState {
            axes: vec![0, 32_767, 32_767, 0, 0, 32_767, 0, 0],
            buttons: vec![false; 25],
        };
        rea_launcher::wheel::rig::Device {
            id: DeviceId {
                name: "Logitech G29 Driving Force Racing Wheel USB".into(),
                vid: 0x046d,
                pid: 0xc24f,
                guid: "{g29}".into(),
            },
            kind: Kind::Wheel,
            axes: 8,
            buttons: 25,
            ffb: true,
            initial: state.clone(),
            state,
        }
    }

    /// The runtime's `rea_wheel.ini` of a plan (`""` without the wheel).
    fn layer(plan: &Plan) -> &str {
        plan.wheel_ini.as_deref().unwrap_or_default()
    }

    #[test]
    fn the_wheel_binds_the_games_mapping_and_imports_the_layer() {
        let settings = Settings::default();
        let shown = wheel::decide(&settings.wheel, "", || vec![g29()]);
        let plan = super::plan(&settings, &RIP, &linux()).with_wheel(&shown, &settings.wheel, "");
        assert_eq!(plan.imports(), [registry::HOOK_DLL, wheel::DLL]);
        assert!(plan.game_env.contains(&(wheel::MODE_ENV, "on".to_owned())));
        assert!(layer(&plan).contains("mode = auto"), "{}", layer(&plan));
        assert!(
            layer(&plan).contains("lock = 270"),
            "the SDK's default lock"
        );
        match &plan.controller {
            gamecfg::Controller::Wheel {
                rumble,
                ffb,
                bindings,
            } => {
                assert_eq!((*rumble, *ffb), (None, true));
                assert_eq!(*bindings, wheel::bindings(Some((0x046d, 0xc24f))));
            }
            other => panic!("{other:?}"),
        }
        assert!(
            plan.notes
                .iter()
                .any(|n| n.starts_with("wheel: the game's Mapping"))
        );
        // The rumble option still writes the vibration field on the wheel.
        let rumble = file("rumble = off\n");
        let plan = super::plan(&rumble, &RIP, &linux()).with_wheel(&shown, &rumble.wheel, "");
        assert!(matches!(
            plan.controller,
            gamecfg::Controller::Wheel {
                rumble: Some(false),
                ..
            }
        ));
        // No wheel plugged in, auto: the plan is the plain one.
        let none = wheel::decide(&settings.wheel, "", Vec::new);
        let plain = super::plan(&settings, &RIP, &linux());
        assert_eq!(plain.clone().with_wheel(&none, &settings.wheel, ""), plain);
    }

    #[test]
    fn every_option_reaches_what_it_changes() {
        type Check = fn(&Plan, &Settings) -> bool;
        let cases: &[(&str, &[&str], Check)] = &[
            ("game", &["--game", r"D:\Jogos d'Ação"], |_, s| {
                s.game.as_deref() == Some(std::path::Path::new(r"D:\Jogos d'Ação"))
            }),
            ("runtime", &["--runtime", r"E:\SRR"], |_, s| {
                s.runtime.as_deref() == Some(std::path::Path::new(r"E:\SRR"))
            }),
            ("look", &["--look", "steam-deck"], |p, _| {
                p.graphics.resolution == Some((1280, 800))
            }),
            ("resolution", &["--resolution", "2560x1080"], |p, _| {
                p.graphics.resolution == Some((2560, 1080))
                    && p.command[1] == "/desktop=SegaRally,2560x1080"
                    && p.aspect == Aspect::Ultra21
            }),
            ("quality", &["--quality", "normal"], |p, _| {
                p.graphics.quality == Some(Quality::Normal)
            }),
            ("anti_aliasing", &["--anti-aliasing", "4x"], |p, _| {
                p.graphics.anti_aliasing == Some(crate::config::AntiAliasing::X4)
            }),
            ("vsync", &["--vsync", "off"], |p, _| {
                p.graphics.vsync == Some(false)
            }),
            ("auto_exposure", &["--auto-exposure", "off"], |p, _| {
                let sse1 = p
                    .patches
                    .iter()
                    .find(|(name, _)| *name == SSE1_EXE)
                    .unwrap();
                sse1.1.iter().any(|set| set.name == "steady exposure")
            }),
            ("frame_limit", &["--frame-limit", "off"], |p, _| {
                p.dxvk_conf.as_deref() == Some("# no frame limit (managed by SRRLauncher)\n")
            }),
            ("stutter_fix", &["--stutter-fix", "off"], |p, _| {
                p.launch == MAIN_EXE
            }),
            ("rumble", &["--rumble", "off"], |p, _| {
                p.rumble == Some(false)
                    && p.notes.iter().any(|note| note.starts_with("rumble: off"))
            }),
            ("display_mode", &["--display-mode", "borderless"], |p, _| {
                let sse1 = p
                    .patches
                    .iter()
                    .find(|(name, _)| *name == SSE1_EXE)
                    .unwrap();
                sse1.1.iter().any(|set| set.name == "borderless")
                    && p.command[1] == "/desktop=SegaRally,3840x2160"
            }),
            ("keys", &["--keys", "accelerate=up"], |p, _| {
                let sse1 = p
                    .patches
                    .iter()
                    .find(|(name, _)| *name == SSE1_EXE)
                    .unwrap();
                sse1.1.iter().any(|set| set.name == "keys")
                    && p.key_table.is_some_and(|table| table[0x1E] == 0xC8)
                    && p.notes.iter().any(|note| {
                        note == "keys: accelerate=up (every other key as in the manual)"
                    })
            }),
            // The Wheel tab, with a G29 plugged in (auto shows the wheel):
            // each reaches the layer's file, the game's environment or the
            // game's Mapping.
            ("wheel", &["--wheel", "off"], |p, _| {
                p.wheel_ini.is_none()
                    && matches!(p.controller, gamecfg::Controller::Pad { .. })
                    && p.game_env.contains(&(wheel::MODE_ENV, "off".to_owned()))
                    && p.imports() == [registry::HOOK_DLL]
            }),
            (
                "wheel_device",
                &["--wheel-device", "{a1b2c3d4-0000-0000-0000-000000000001}"],
                |p, _| layer(p).contains("device = {a1b2c3d4-0000-0000-0000-000000000001}"),
            ),
            (
                "wheel_pedals",
                &["--wheel-pedals", "{a1b2c3d4-0000-0000-0000-000000000002}"],
                |p, _| layer(p).contains("pedals = {a1b2c3d4-0000-0000-0000-000000000002}"),
            ),
            ("wheel_lock", &["--wheel-lock", "900"], |p, _| {
                layer(p).contains("lock = 900")
            }),
            ("wheel_deadzone", &["--wheel-deadzone", "4"], |p, _| {
                layer(p).contains("deadzone = 4")
            }),
            ("wheel_curve", &["--wheel-curve", "40"], |p, _| {
                layer(p).contains("linearity = 40")
            }),
            (
                "wheel_invert_throttle",
                &["--wheel-invert-throttle", "on"],
                |p, _| layer(p).contains("invert_accel = on"),
            ),
            (
                "wheel_invert_brake",
                &["--wheel-invert-brake", "on"],
                |p, _| layer(p).contains("invert_brake = on"),
            ),
            ("wheel_ffb", &["--wheel-ffb", "0"], |p, _| {
                layer(p).contains("ffb_strength = 0")
                    && matches!(p.controller, gamecfg::Controller::Wheel { ffb: false, .. })
            }),
            ("wheel_ffb_invert", &["--wheel-ffb-invert", "on"], |p, _| {
                layer(p).contains("ffb_invert = on")
            }),
            ("wheel_log", &["--wheel-log", "on"], |p, _| {
                layer(p).contains("log = on")
            }),
            ("language", &["--language", "german"], |p, _| {
                p.registry.iter().any(|v| {
                    v.name == "language"
                        && v.data == rea_launcher_win32::reg::Data::String("German".into())
                        && v.when == rea_launcher_win32::reg::When::Always
                })
            }),
        ];
        for option in rea_launcher::cfg::spec::active(crate::config::OPTIONS) {
            assert!(
                cases.iter().any(|(key, _, _)| *key == option.key),
                "no end-to-end case for {}",
                option.key
            );
        }
        // A start with a G29 plugged in: the plan the launcher carries out.
        let start = |settings: &Settings| {
            let wheel = wheel::decide(&settings.wheel, "", || vec![g29()]);
            super::plan(settings, &RIP, &linux()).with_wheel(&wheel, &settings.wheel, "")
        };
        let base = start(&Settings::default());
        assert!(base.wheel_ini.is_some(), "auto shows the wheel with a G29");
        for (key, args, check) in cases {
            let cli = Settings::parse_args(args.iter().map(|a| a.to_string())).unwrap();
            let settings = Settings::default().merged(cli.settings);
            let plan = start(&settings);
            assert!(check(&plan, &settings), "{key}: {plan:#?}");
            assert!(
                !check(&base, &Settings::default()),
                "{key} holds by default"
            );
        }
    }
    #[test]
    fn borderless_scales_the_game_to_the_screen() {
        let settings = file("display_mode = borderless\nresolution = 1280x720\n");
        // Plain Wine: the isolated desktop covers the screen, the game keeps
        // its resolution (scaled up by its window).
        let plan = plan(&settings, &RIP, &linux());
        assert_eq!(plan.command[1], "/desktop=SegaRally,3840x2160");
        assert_eq!(plan.resolution, (1280, 720));
        assert_eq!(
            sets(&plan, SSE1_EXE),
            ["pacer", "timer", "video", "wheel", "borderless"]
        );
        // Native Windows: no mode needed, so no warning about one.
        let mut env = windows();
        env.mode_supported = false;
        let plan = super::plan(&settings, &RIP, &env);
        assert_eq!(plan.display, display::Plan::Borderless);
        // gamescope: the game's window inside it.
        let mut env = linux();
        env.gamescope = true;
        assert_eq!(
            super::plan(&settings, &RIP, &env).display,
            display::Plan::Borderless
        );
        // Fullscreen (the default) keeps the desktop at the game's size.
        let plan = super::plan(&file("resolution = 1280x720\n"), &RIP, &linux());
        assert_eq!(plan.command[1], "/desktop=SegaRally,1280x720");
        assert_eq!(sets(&plan, SSE1_EXE), ["pacer", "timer", "video", "wheel"]);
    }

    #[test]
    fn keys_patch_both_builds_and_only_when_moved() {
        let plan = plan(&file("keys = brake=down\n"), &RIP, &linux());
        assert_eq!(
            sets(&plan, SSE1_EXE),
            ["pacer", "timer", "video", "wheel", "keys"]
        );
        assert_eq!(sets(&plan, MAIN_EXE), ["keys"]);
        assert_eq!(plan.key_table.unwrap()[0x2C], 0xD0);
        // The manual's keys said out loud: no patch.
        let plan = super::plan(&file("keys = accelerate=a\n"), &RIP, &linux());
        assert_eq!(plan.key_table, None);
        assert_eq!(sets(&plan, MAIN_EXE), Vec::<&str>::new());
    }

    #[test]
    fn a_build_without_the_sets_runs_without_them() {
        // The community-fixed SSE1 build: no borderless or keys set.
        let editions = GameEditions {
            main: None,
            sse1: Some(Ok(&SSE1_PACER_BUILD)),
        };
        let settings = file("display_mode = borderless\nkeys = accelerate=up\n");
        let plan = plan(&settings, &editions, &linux());
        assert_eq!(sets(&plan, SSE1_EXE), Vec::<&str>::new());
        assert_eq!(plan.display, display::Plan::WineDesktop);
        assert!(
            plan.notes
                .iter()
                .any(|n| n.starts_with("borderless: not available"))
        );
        assert!(
            plan.notes
                .iter()
                .any(|n| n.starts_with("keys: not available"))
        );
    }

    #[test]
    fn auto_exposure_off_patches_launched_clean_sse1_and_notes_when_unavailable() {
        let off = file("auto_exposure = off\n");
        let plan = plan(&off, &RIP, &linux());
        assert_eq!(plan.launch, SSE1_EXE);
        assert_eq!(
            sets(&plan, SSE1_EXE),
            ["pacer", "timer", "video", "wheel", "steady exposure"]
        );
        assert_eq!(sets(&plan, MAIN_EXE), Vec::<&str>::new());
        assert!(plan.notes.is_empty());

        // SSE1-only folder with stutter_fix = off still launches clean SSE1.
        let sse1_only = GameEditions {
            main: None,
            sse1: Some(Ok(&SSE1_CLEAN_BUILD)),
        };
        let plan = super::plan(
            &file("stutter_fix = off\nauto_exposure = off\n"),
            &sse1_only,
            &windows(),
        );
        assert_eq!(plan.launch, SSE1_EXE);
        assert_eq!(sets(&plan, SSE1_EXE), ["video", "wheel", "steady exposure"]);

        // Two-exe folder with stutter_fix = off launches NoDVD SEGA Rally.exe.
        let plan = super::plan(
            &file("stutter_fix = off\nauto_exposure = off\n"),
            &RIP,
            &windows(),
        );
        assert_eq!(plan.launch, MAIN_EXE);
        assert_eq!(sets(&plan, MAIN_EXE), Vec::<&str>::new());
        assert_eq!(sets(&plan, SSE1_EXE), Vec::<&str>::new());
        assert!(
            plan.notes
                .iter()
                .any(|n| n.starts_with("auto-exposure: turning it off needs"))
        );

        // Pre-patched community SSE1 build runs unpatched with a note.
        let prepatched = GameEditions {
            main: None,
            sse1: Some(Ok(&SSE1_PACER_BUILD)),
        };
        let plan = super::plan(&off, &prepatched, &linux());
        assert_eq!(plan.launch, SSE1_EXE);
        assert_eq!(sets(&plan, SSE1_EXE), Vec::<&str>::new());
        assert!(
            plan.notes
                .iter()
                .any(|n| n.starts_with("auto-exposure: turning it off needs"))
        );
    }
}
