//! The virtual wheel (issue #11): the SDK's in-game layer
//! (`rea_dinput.dll`) shows the game one wheel made from the player's wheel
//! and pedals, and the launcher binds it in the game's controller string
//! (`[GameController] Mapping`, owner decision 2026-12-14).
//!
//! Why the game needs it (docs/RESEARCH.md, "Wheels and pedals"): it reads
//! every control as one half of an axis, measured from the middle, so a
//! pedal that rests at one end reads pressed when released. The virtual
//! wheel's Y axis is throttle minus brake, resting in the middle with the
//! throttle towards the maximum: bound Accelerate = Y+ and Brake = Y−, each
//! pedal gets its whole travel whatever the wheel's own pedal mode.
//!
//! The game applies a `Mapping`'s bindings only to the device whose
//! instance GUID it holds, so the launcher writes the virtual wheel's GUID
//! and its bindings while the game is shown the wheel ([`mapping`]), and
//! gives the player's own mapping back when it isn't (`gamecfg`). Each
//! start decides first ([`decide`]) and tells the layer through
//! [`MODE_ENV`], so the game never sees a wheel the `Mapping` wasn't
//! written for, or the other way round.

use rea_launcher::wheel::WheelButtons;
use rea_launcher::wheel::dinput::{HEADER, Mode, Profile, Setup};
use rea_launcher::wheel::known;
use rea_launcher::wheel::rig::{self, Device};

use crate::gamecfg;

/// The layer's DLL, next to the runtime exe, which imports it
/// (`rea_dinput::import_into`) while the game is shown the wheel.
pub const DLL: &str = rea_dinput::DLL;

/// The layer's on/off for this start, in the game's environment.
pub const MODE_ENV: &str = rea_dinput::MODE_ENV;

/// The layer's log, next to its DLL, when `wheel_log` is on.
pub const LOG: &str = "rea_wheel.log";

/// The virtual wheel's instance GUID as the game's `Mapping` spells it
/// (36 characters, no braces): the layer's fixed
/// `{7265615f-7768-6565-6c00-000000000001}` (rea-launcher-dinput README,
/// "The virtual wheel"). The game parses it as a Windows GUID: `Data1`,
/// `Data2` and `Data3` from their hex text, then the eight bytes in order
/// (`0x589bf0`), and compares the 16 bytes with the device's
/// `guidInstance` (`0x66e349`).
pub const VIRTUAL_GUID: &str = "7265615f-7768-6565-6c00-000000000001";

/// The game's control numbers (`eInput` of its settings tool): each half
/// of an axis, the hat's four directions, then the buttons. The game turns
/// each axis into two 0..255 values, one per half, measured from the
/// middle of its −32767..32767 range.
pub mod input {
    /// The X axis above the middle (the virtual wheel steered right).
    pub const X_PLUS: u16 = 0;
    /// The X axis below the middle (steered left).
    pub const X_MINUS: u16 = 1;
    /// The Y axis above the middle (the virtual wheel's throttle).
    pub const Y_PLUS: u16 = 2;
    /// The Y axis below the middle (the virtual wheel's brake).
    pub const Y_MINUS: u16 = 3;
    /// Button 0.
    pub const BUTTON_0: u16 = 18;
    /// The buttons the settings tool can bind: 0..=15.
    pub const BUTTONS: u8 = 16;

    /// Button `n` (0-based).
    pub const fn button(n: u8) -> u16 {
        BUTTON_0 + n as u16
    }
}

/// The eleven actions of `Mapping`, in its order.
pub const ACTIONS: [&str; 11] = [
    "Accelerate",
    "Brake",
    "Handbrake",
    "CameraChange",
    "LookBack",
    "GearUpshift",
    "GearDownshift",
    "ToggleDriverName",
    "Start",
    "SteerLeft",
    "SteerRight",
];

/// The wheel that drives this start: its USB ids and name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Driving {
    pub vid: u16,
    pub pid: u16,
    pub name: String,
}

/// What a start decided.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Start {
    /// The game is shown the virtual wheel.
    pub shown: bool,
    /// The wheel found among the controllers plugged in (none with `on`
    /// and no wheel yet, or with `off`).
    pub wheel: Option<Driving>,
}

impl Start {
    /// The bindings the game's `Mapping` gets for this start.
    pub fn bindings(&self) -> [u16; 11] {
        bindings(self.wheel.as_ref().map(|wheel| (wheel.vid, wheel.pid)))
    }

    /// For `launcher.log`.
    pub fn describe(&self, setup: &Setup) -> String {
        let seen = if self.shown { "sees" } else { "doesn't see" };
        let wheel = match &self.wheel {
            Some(wheel) => format!(
                " ({}, {:04x}:{:04x})",
                wheel.name.trim(),
                wheel.vid,
                wheel.pid
            ),
            None if self.shown => " (no wheel plugged in yet)".to_owned(),
            None => String::new(),
        };
        format!(
            "wheel support {}: the game {seen} the virtual wheel{wheel}",
            setup.mode.key()
        )
    }
}

/// Whether the game is shown the virtual wheel, and which wheel drives:
/// `off` never lists the controllers; `on` shows it always; `auto` shows
/// it with a wheel among the controllers `attached` lists (the rule the
/// layer applies too, `rig::shows_virtual_wheel`). `calibration` is the
/// Wheel tab's file (a pinned wheel model counts first).
pub fn decide(setup: &Setup, calibration: &str, attached: impl FnOnce() -> Vec<Device>) -> Start {
    if setup.mode == Mode::Off {
        return Start::default();
    }
    let devices = attached();
    let shown = rig::shows_virtual_wheel(setup, &devices);
    let profile = Profile::from_cfg(calibration);
    let wheel = shown
        .then(|| rig::pick(&devices, setup, profile.as_ref()))
        .flatten()
        .map(|rig| {
            let id = &devices[rig.wheel].id;
            Driving {
                vid: id.vid,
                pid: id.pid,
                name: id.name.clone(),
            }
        });
    Start { shown, wheel }
}

/// The runtime copy of a game exe (`bytes`: the player's, patched, with the
/// close hook) with the layer in its import table too, so Windows loads it
/// with the game. Unchanged when the import is already there.
pub fn with_layer(bytes: &[u8]) -> Result<Vec<u8>, String> {
    rea_dinput::import_into(bytes)
        .map_err(|error| format!("{DLL} can't be added to its import table ({error})"))
}

/// [`MODE_ENV`]'s value: the launcher's decision, so the layer never
/// shows a wheel the `Mapping` wasn't written for.
pub fn mode_value(shown: bool) -> &'static str {
    if shown { "on" } else { "off" }
}

/// The runtime's `rea_wheel.ini`: this start's `setup` and the
/// calibration file's text (`""`: none yet, the layer guesses one).
pub fn runtime_ini(setup: &Setup, calibration: &str) -> String {
    rig::save("", setup, Profile::from_cfg(calibration).as_ref(), HEADER)
}

/// The bindings for a wheel (`None`: no wheel plugged in yet): steering on
/// X, the pedals on the two halves of Y, the shift paddles of the known
/// wheel table on the gears (`known::GENERIC_PADDLES` for a wheel it
/// doesn't list), and the rim's face buttons (`WheelButtons`) on the
/// handbrake, the cameras, the driver names and Start. A button already
/// taken goes to the next one the action can use, else the lowest free.
pub fn bindings(wheel: Option<(u16, u16)>) -> [u16; 11] {
    let (up, down) = wheel
        .and_then(|(vid, pid)| known::lookup(vid, pid))
        .and_then(|row| row.paddles)
        .unwrap_or(known::GENERIC_PADDLES);
    let face = wheel.map_or(WheelButtons::GENERIC, |(vid, pid)| {
        WheelButtons::for_device(vid, pid)
    });
    let mut used: Vec<u8> = vec![up, down];
    let mut take = |prefer: &[u8]| -> u16 {
        let free = |b: &u8| *b < input::BUTTONS && !used.contains(b);
        let button = prefer
            .iter()
            .copied()
            .find(free)
            .or_else(|| (0..input::BUTTONS).find(free))
            .unwrap_or(0);
        used.push(button);
        input::button(button)
    };
    let handbrake = take(&[face.a, face.b, face.x, face.y]);
    let camera = take(&[face.y, face.x, face.b]);
    let look_back = take(&[face.x, face.b, face.y]);
    let driver_names = take(&[face.b, face.back]);
    let start = take(&[face.start, face.back]);
    [
        input::Y_PLUS,
        input::Y_MINUS,
        handbrake,
        camera,
        look_back,
        input::button(up.min(input::BUTTONS - 1)),
        input::button(down.min(input::BUTTONS - 1)),
        driver_names,
        start,
        input::X_MINUS,
        input::X_PLUS,
    ]
}

/// The game's `Mapping` for the virtual wheel, from the one in `config.ini`
/// (`current`; the tool's defaults when it is missing or not the known
/// 100-character v0001 format): its version and layout fields kept, the
/// pad-vibration field set when the `rumble` option is (`vibration`), then
/// the virtual wheel's GUID, its force feedback switch (`ffb`: the game
/// makes DirectInput effects only when it is `0001`, `0x66e744`) and the
/// eleven bindings.
pub fn mapping(
    current: Option<&str>,
    vibration: Option<bool>,
    ffb: bool,
    bindings: &[u16; 11],
) -> String {
    let mut out = current
        .map(str::trim)
        .filter(|value| gamecfg::is_known_mapping(value))
        .unwrap_or(gamecfg::SEED_MAPPING)
        .to_owned();
    if let Some(on) = vibration {
        out.replace_range(gamecfg::VIBRATION_RANGE, switch(on));
    }
    out.replace_range(gamecfg::GUID_RANGE, VIRTUAL_GUID);
    out.replace_range(gamecfg::FEEDBACK_RANGE, switch(ffb));
    let bound: String = bindings.iter().map(|b| format!("{b:04X}")).collect();
    out.replace_range(gamecfg::BINDINGS_RANGE, &bound);
    out
}

/// A `Mapping` switch field.
fn switch(on: bool) -> &'static str {
    if on { "0001" } else { "0000" }
}

/// Whether a `Mapping` binds the virtual wheel (the launcher's, from an
/// earlier start).
pub fn binds_virtual_wheel(value: &str) -> bool {
    value
        .trim()
        .get(gamecfg::GUID_RANGE)
        .is_some_and(|guid| guid.eq_ignore_ascii_case(VIRTUAL_GUID))
}

#[cfg(test)]
mod tests {
    use super::*;
    use rea_launcher::wheel::{DeviceId, DeviceState, Kind};

    fn device(kind: Kind, vid: u16, pid: u16) -> Device {
        let state = DeviceState {
            axes: vec![0; 8],
            buttons: vec![false; 12],
        };
        Device {
            id: DeviceId {
                name: "Logitech G29 Driving Force Racing Wheel".into(),
                vid,
                pid,
                guid: "{a}".into(),
            },
            kind,
            axes: 8,
            buttons: 12,
            ffb: kind == Kind::Wheel,
            initial: state.clone(),
            state,
        }
    }

    fn setup(mode: Mode) -> Setup {
        Setup {
            mode,
            ..Setup::default()
        }
    }

    const G29: (u16, u16) = (0x046d, 0xc24f);

    #[test]
    fn auto_shows_the_wheel_only_with_a_wheel_attached() {
        let g29 = || vec![device(Kind::Wheel, G29.0, G29.1)];
        let start = decide(&setup(Mode::Auto), "", g29);
        assert!(start.shown);
        assert_eq!(start.wheel.as_ref().map(|w| (w.vid, w.pid)), Some(G29));
        let pad = || vec![device(Kind::Pad, 0x045e, 0x028e)];
        assert_eq!(decide(&setup(Mode::Auto), "", pad), Start::default());
        assert_eq!(decide(&setup(Mode::Auto), "", Vec::new), Start::default());
    }

    #[test]
    fn on_shows_it_without_a_wheel_and_off_never_lists() {
        let start = decide(&setup(Mode::On), "", Vec::new);
        assert_eq!(
            start,
            Start {
                shown: true,
                wheel: None
            }
        );
        let unlisted = || -> Vec<Device> { panic!("listed") };
        assert_eq!(decide(&setup(Mode::Off), "", unlisted), Start::default());
        assert_eq!((mode_value(true), mode_value(false)), ("on", "off"));
    }

    #[test]
    fn the_runtime_file_has_this_starts_setup_and_the_calibration() {
        let g29 = device(Kind::Wheel, G29.0, G29.1);
        let profile = Profile::guess(g29.id, &g29.initial, None);
        let calibration = profile.to_cfg("# mine\n", "");
        let start = setup(Mode::On);
        let text = runtime_ini(&start, &calibration);
        assert!(text.starts_with(&format!("# {HEADER}\n")), "{text}");
        assert_eq!(Setup::from_cfg(&text), start);
        assert_eq!(Profile::from_cfg(&text), Some(profile), "{text}");
        assert_eq!(Profile::from_cfg(&runtime_ini(&start, "")), None);
    }

    #[test]
    fn pedals_take_the_two_halves_of_y_and_steering_the_two_of_x() {
        for wheel in [
            None,
            Some(G29),
            Some((0x0eb7, 0x0020)),
            Some((0x1234, 0x5678)),
        ] {
            let b = bindings(wheel);
            assert_eq!((b[0], b[1]), (input::Y_PLUS, input::Y_MINUS), "{wheel:?}");
            assert_eq!((b[9], b[10]), (input::X_MINUS, input::X_PLUS), "{wheel:?}");
            // Every button action has a button of its own, 0..=15.
            let buttons = [b[2], b[3], b[4], b[5], b[6], b[7], b[8]];
            for (i, button) in buttons.iter().enumerate() {
                assert!((18..34).contains(button), "{wheel:?}: {button}");
                assert!(!buttons[..i].contains(button), "{wheel:?}: {buttons:?}");
            }
        }
    }

    #[test]
    fn a_logitech_wheel_shifts_with_its_paddles_and_pauses_with_start() {
        // G29: paddles 4 (up) and 5 (down), Start 9 (`known`).
        let b = bindings(Some(G29));
        assert_eq!((b[5], b[6]), (input::button(4), input::button(5)));
        assert_eq!(b[8], input::button(9));
        assert_eq!(b[2], input::button(0), "handbrake");
        // A Fanatec base's paddles are 0 and 1: the handbrake moves on.
        let fanatec = bindings(Some((0x0eb7, 0x0020)));
        assert_eq!(
            (fanatec[5], fanatec[6]),
            (input::button(0), input::button(1))
        );
        assert_eq!(fanatec[2], input::button(3));
        assert_eq!(fanatec[8], input::button(9));
    }

    /// The real format, character for character: the game's settings tool's
    /// seed and a player's pad mapping, read as the game reads them
    /// (`0x589cd0`: 4-hex words, the GUID at 16..52, the force feedback
    /// switch at 52..56, eleven bindings from 56).
    #[test]
    fn the_wheel_mapping_round_trips_through_the_games_format() {
        let player = "0001000100000000\
                      6f1d2b61-d5a0-11cf-bfc7-444553540000\
                      0001\
                      000E000F001200130014000200030017001800010000";
        assert_eq!(player.len(), gamecfg::MAPPING_LEN);
        let b = bindings(Some(G29));
        let wheel = mapping(Some(player), None, true, &b);
        assert_eq!(wheel.len(), gamecfg::MAPPING_LEN);
        assert!(gamecfg::is_known_mapping(&wheel), "{wheel}");
        // Version, the constant, layout and the vibration field: the player's.
        assert_eq!(&wheel[..16], "0001000100000000");
        assert_eq!(&wheel[16..52], VIRTUAL_GUID);
        assert_eq!(&wheel[52..56], "0001");
        let parsed = gamecfg::parse_mapping(&wheel).unwrap();
        assert_eq!(parsed.bindings, b);
        assert_eq!(
            parsed.guid,
            [
                0x5f, 0x61, 0x65, 0x72, 0x68, 0x77, 0x65, 0x65, 0x6c, 0x00, 0, 0, 0, 0, 0, 1
            ],
            "the bytes of the layer's GUID {{7265615f-7768-6565-6c00-000000000001}}"
        );
        assert!(parsed.feedback && !parsed.vibration);
        assert!(binds_virtual_wheel(&wheel) && !binds_virtual_wheel(player));
        // Force feedback off, rumble on, from a missing value: the tool's seed.
        let off = mapping(None, Some(true), false, &b);
        assert_eq!(&off[..16], &gamecfg::SEED_MAPPING[..16]);
        assert_eq!(&off[52..56], "0000");
        assert_eq!(gamecfg::parse_mapping(&off).unwrap().bindings, b);
        // A value in another format is not built on.
        assert_eq!(
            mapping(Some("NA"), None, true, &b)[..16],
            gamecfg::SEED_MAPPING[..16]
        );
        // Idempotent.
        assert_eq!(mapping(Some(&wheel), None, true, &b), wheel);
    }

    #[test]
    fn the_log_line_names_the_wheel() {
        let start = decide(&setup(Mode::Auto), "", || {
            vec![device(Kind::Wheel, G29.0, G29.1)]
        });
        assert_eq!(
            start.describe(&setup(Mode::Auto)),
            "wheel support auto: the game sees the virtual wheel \
             (Logitech G29 Driving Force Racing Wheel, 046d:c24f)"
        );
        assert_eq!(
            Start::default().describe(&setup(Mode::Off)),
            "wheel support off: the game doesn't see the virtual wheel"
        );
    }
}
