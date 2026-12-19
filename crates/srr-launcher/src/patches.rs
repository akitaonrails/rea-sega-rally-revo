//! Binary patches for the private runtime copy of the game, as SDK
//! `PatchSet` tables (`rea_launcher::patch`): every site is original →
//! patched bytes at an exact file offset of an exact build (SHA-256), and
//! the launcher applies them from the pristine bytes in the player's game
//! folder, all or nothing, never to an unidentified executable.
//!
//! - [`PACER`]: the stutter fix for the clean `SEGA Rally_SSE1.exe`, our
//!   clean-room implementation ([`crate::pacer`], `docs/PACER-PROVENANCE.md`;
//!   stuken/SegaRallyRevoStutterFix is credited for the idea and the
//!   problem analysis only). The result is checked against its SHA-256.
//!   The community-fixed build ([`SSE1_PACER`]) is recognised as already
//!   fixed and never patched.
//! - [`TIMER`]: with the stutter fix, the simulation thread gets a 1 ms
//!   timer (`timeBeginPeriod(1)` while it runs) and polls `Sleep(1)`, so
//!   its 16 ms beat holds on Windows too.
//! - [`VIDEO`]: a video that cannot play (the boot logos the launcher
//!   switches off) ends at once instead of waiting for a button.
//! - [`STEADY_EXPOSURE`]: returns `0.0` from `PpeSegaRally`'s scene-luminance
//!   reader (`0x50DA50`) so the hysteresis preset controller (`0x59A5A0`)
//!   stays on the course's un-dimmed lighting preset, and locks
//!   `PpeSegaRally`'s direct tone-mapping upload (`0x50B4EB`) to the course's
//!   un-dimmed range (`[edx+0x720]`) instead of `[eax+0x6c0]`
//!   (`auto_exposure = off`).
//! - The aspect sets: the renderer's 16:9 constant (`39 8E E3 3F`) in its
//!   two aspect tables becomes 21:9 or 32:9 for ultra-wide resolutions,
//!   the PCGamingWiki/WSGF hex edit at this build's own offsets.
//!
//! `docs/RESEARCH.md` explains the sites; `describe()` prints them.

use rea_launcher::identify::{self, hex32};
use rea_launcher::patch::{self, At, PatchCave, PatchError, PatchSet, PatchSite};

use crate::config::Aspect;

/// The clean `SEGA Rally_SSE1.exe` v4.0.6.0 (3,727,360 bytes).
pub const SSE1_CLEAN: [u8; 32] =
    hex32("22655a54bad6932239ade58325703bd4b5a2020376737748026443fa5aadf76e");
/// The same build with the community stutter fix (stuken's patch.py)
/// applied by the player: recognised as already fixed, never patched.
pub const SSE1_PACER: [u8; 32] =
    hex32("4c08c1deae28a329b6588138198556ac8eaded8444d0eb94a1fe2f1ad08f2520");
/// The NoDVD `SEGA Rally.exe` v4.0.6.0 of the widely mirrored full rip.
pub const MAIN_NODVD: [u8; 32] =
    hex32("ad84ecea6ac5e86e1f1a420f07595866429bba63e7c489b40661a8032ba391d7");

/// `N` bytes from hex, at compile time.
const fn hex<const N: usize>(text: &str) -> [u8; N] {
    let text = text.as_bytes();
    assert!(text.len() == 2 * N);
    const fn digit(c: u8) -> u8 {
        match c {
            b'0'..=b'9' => c - b'0',
            b'a'..=b'f' => c - b'a' + 10,
            _ => panic!("lower-case hex"),
        }
    }
    let mut out = [0; N];
    let mut i = 0;
    while i < N {
        out[i] = digit(text[2 * i]) << 4 | digit(text[2 * i + 1]);
        i += 1;
    }
    out
}

/// The stutter fix: the clean-room implementation in [`crate::pacer`].
pub use crate::pacer::PACER;

const RATIO_16_9: [u8; 4] = hex("398ee33f");
const RATIO_21_9: [u8; 4] = hex("26b41740"); // 64/27, 2560x1080
const RATIO_32_9: [u8; 4] = hex("398e6340");

/// The two 16:9 slots of the aspect tables (`.rdata`), each flanked by
/// 4:3 `AB AA AA 3F` and 16:10 `CD CC CC 3F`.
const SSE1_SLOTS: [usize; 2] = [0x2F_7C44, 0x2F_ADA8];
const MAIN_SLOTS: [usize; 2] = [0x2F_4BF4, 0x2F_7D68];

macro_rules! aspect_set {
    ($name:literal, $summary:literal, $editions:expr, $slots:expr, $ratio:expr) => {
        PatchSet {
            name: $name,
            summary: $summary,
            editions: $editions,
            sites: &[
                PatchSite {
                    at: At::Offset($slots[0]),
                    original: &RATIO_16_9,
                    patched: &$ratio,
                    note: "aspect table 1: 16:9 slot",
                },
                PatchSite {
                    at: At::Offset($slots[1]),
                    original: &RATIO_16_9,
                    patched: &$ratio,
                    note: "aspect table 2: 16:9 slot",
                },
            ],
            caves: &[],
            results: &[],
        }
    };
}

pub const ASPECT_21_SSE1: PatchSet = aspect_set!(
    "aspect 21:9",
    "21:9 screens without stretching",
    &[SSE1_CLEAN, SSE1_PACER],
    SSE1_SLOTS,
    RATIO_21_9
);
pub const ASPECT_32_SSE1: PatchSet = aspect_set!(
    "aspect 32:9",
    "32:9 screens without stretching",
    &[SSE1_CLEAN, SSE1_PACER],
    SSE1_SLOTS,
    RATIO_32_9
);
pub const ASPECT_21_MAIN: PatchSet = aspect_set!(
    "aspect 21:9",
    "21:9 screens without stretching",
    &[MAIN_NODVD],
    MAIN_SLOTS,
    RATIO_21_9
);
pub const ASPECT_32_MAIN: PatchSet = aspect_set!(
    "aspect 32:9",
    "32:9 screens without stretching",
    &[MAIN_NODVD],
    MAIN_SLOTS,
    RATIO_32_9
);

/// Where one build keeps what the borderless and keys sets touch (VAs;
/// `.text` file offset = VA - 0x400000 in both builds). `docs/RESEARCH.md`
/// ("Borderless", "Keyboard keys") has the evidence.
struct Build {
    /// `0x58E350`'s `mov ebx,1 / push 0x20 / mov [FULLSCREEN],ebx`: the
    /// device setup forces the game's "fullscreen" global to 1 before
    /// `Direct3DCreate9` (so `RunWindowed` does nothing).
    fullscreen_site: u32,
    fullscreen_global: u32,
    /// `mov edx,[REFRESH]`: the configured refresh rate, copied to
    /// `FullScreen_RefreshRateInHz` (must be 0 in a window).
    refresh_site: u32,
    refresh_global: u32,
    /// The five `push 0` (style, X, Y, width, height) and `push eax`
    /// (parent) before `CreateWindowExA("SegaClass")`, and where the push
    /// of the window name follows.
    window_site: u32,
    window_resume: u32,
    zero_reg_push: u8,
    /// IAT slot of `GetSystemMetrics`.
    get_system_metrics: u32,
    /// Zero `.text` slack past the game's last code byte.
    window_cave: u32,
    /// The input object's four key accessors (vtable `+0x24/+0x28/+0x20/
    /// +0x1C`): `movzx ecx, byte [esp+8]` loads the key code.
    key_sites: [u32; 4],
    key_cave: u32,
}

const SSE1: Build = Build {
    fullscreen_site: 0x0058_E360,
    fullscreen_global: 0x009E_0CBC,
    refresh_site: 0x0058_E3C6,
    refresh_global: 0x00A1_344C,
    window_site: 0x0055_86B7,
    window_resume: 0x0055_86BD,
    zero_reg_push: 0x53, // push ebx
    get_system_metrics: 0x0068_6298,
    window_cave: 0x0068_5200, // after the pacer's cave (0x685030..0x68510F)
    key_sites: [0x0057_8146, 0x0057_8178, 0x0057_81C3, 0x0057_8203],
    key_cave: 0x0068_5300,
};

const MAIN: Build = Build {
    fullscreen_site: 0x0058_BCB0,
    fullscreen_global: 0x009C_DCBC,
    refresh_site: 0x0058_BD16,
    refresh_global: 0x00A0_044C,
    window_site: 0x0055_6177,
    window_resume: 0x0055_617D,
    zero_reg_push: 0x57, // push edi
    get_system_metrics: 0x0068_326C,
    window_cave: 0x0068_2800,
    key_sites: [0x0057_7086, 0x0057_70B8, 0x0057_7103, 0x0057_7143],
    key_cave: 0x0068_2830,
};

const fn le(value: u32) -> [u8; 4] {
    value.to_le_bytes()
}

/// `E8`/`E9` + rel32 from `from` to `to`.
const fn branch(op: u8, from: u32, to: u32) -> [u8; 5] {
    let rel = le(to.wrapping_sub(from.wrapping_add(5)));
    [op, rel[0], rel[1], rel[2], rel[3]]
}

const fn fullscreen_original(b: &Build) -> [u8; 13] {
    let g = le(b.fullscreen_global);
    [
        0xBB, 1, 0, 0, 0, 0x6A, 0x20, 0x89, 0x1D, g[0], g[1], g[2], g[3],
    ]
}

/// `xor ebx,ebx / mov [FULLSCREEN],ebx / inc ebx / push 0x20 / nop nop`:
/// the global is 0 (a window), EBX is 1 again for what follows.
const fn fullscreen_patched(b: &Build) -> [u8; 13] {
    let g = le(b.fullscreen_global);
    [
        0x31, 0xDB, 0x89, 0x1D, g[0], g[1], g[2], g[3], 0x43, 0x6A, 0x20, 0x90, 0x90,
    ]
}

const fn refresh_original(b: &Build) -> [u8; 6] {
    let g = le(b.refresh_global);
    [0x8B, 0x15, g[0], g[1], g[2], g[3]]
}

/// `xor edx,edx`: refresh rate 0, as Direct3D requires for a window.
const REFRESH_PATCHED: [u8; 6] = [0x31, 0xD2, 0x90, 0x90, 0x90, 0x90];

const fn window_original(b: &Build) -> [u8; 6] {
    let z = b.zero_reg_push;
    [0x50, z, z, z, z, z]
}

const fn window_patched(b: &Build) -> [u8; 6] {
    let j = branch(0xE9, b.window_site, b.window_cave);
    [j[0], j[1], j[2], j[3], j[4], 0x90]
}

pub const WINDOW_CAVE_LEN: usize = 33;

/// The window cave: the pushes `CreateWindowExA` gets instead of zeros:
/// parent (EAX, as before), height and width of the screen
/// (`GetSystemMetrics(SM_CYSCREEN/SM_CXSCREEN)`), X = Y = 0 and
/// `WS_POPUP | WS_VISIBLE` (no border, no caption); then back.
const fn window_cave(b: &Build) -> [u8; WINDOW_CAVE_LEN] {
    let g = le(b.get_system_metrics);
    let back = branch(0xE9, b.window_cave + 28, b.window_resume);
    [
        0x50, // push eax (parent)
        0x6A, 0x01, 0xFF, 0x15, g[0], g[1], g[2], g[3], // GetSystemMetrics(SM_CYSCREEN)
        0x50, // push eax (height)
        0x6A, 0x00, 0xFF, 0x15, g[0], g[1], g[2], g[3], // GetSystemMetrics(SM_CXSCREEN)
        0x50, // push eax (width)
        0x6A, 0x00, 0x6A, 0x00, // Y, X
        0x68, 0x00, 0x00, 0x00, 0x90, // WS_POPUP | WS_VISIBLE
        back[0], back[1], back[2], back[3], back[4],
    ]
}

/// `movzx ecx, byte [esp+8]`: the key code an accessor was asked about.
const KEY_ORIGINAL: [u8; 5] = [0x0F, 0xB6, 0x4C, 0x24, 0x08];
pub const KEY_CODE_LEN: usize = 16;
/// Code then table: the table starts `KEY_CODE_LEN` bytes into the cave.
pub const KEY_CAVE_LEN: usize = KEY_CODE_LEN + 256;

/// `movzx ecx, byte [esp+0xC]` (the same argument under the return
/// address) / `movzx ecx, byte [ecx+TABLE]` / `ret`, padded with int3,
/// then the 256-byte table, identity here (the launcher writes the
/// player's keys over it: [`apply`]).
const fn key_cave(b: &Build) -> [u8; KEY_CAVE_LEN] {
    let t = le(b.key_cave + KEY_CODE_LEN as u32);
    let mut out = [0u8; KEY_CAVE_LEN];
    let code = [
        0x0F, 0xB6, 0x4C, 0x24, 0x0C, 0x0F, 0xB6, 0x89, t[0], t[1], t[2], t[3], 0xC3,
    ];
    let mut i = 0;
    while i < KEY_CODE_LEN {
        out[i] = if i < code.len() { code[i] } else { 0xCC };
        i += 1;
    }
    while i < KEY_CAVE_LEN {
        out[i] = (i - KEY_CODE_LEN) as u8;
        i += 1;
    }
    out
}

const fn key_call(b: &Build, i: usize) -> [u8; 5] {
    branch(0xE8, b.key_sites[i], b.key_cave)
}

const ZERO_WINDOW_CAVE: [u8; WINDOW_CAVE_LEN] = [0; WINDOW_CAVE_LEN];
const ZERO_KEY_CAVE: [u8; KEY_CAVE_LEN] = [0; KEY_CAVE_LEN];

macro_rules! borderless_set {
    ($build:expr, $editions:expr) => {
        PatchSet {
            name: "borderless",
            summary: "The game in a borderless window over the whole screen, no display-mode switch",
            editions: $editions,
            sites: &[
                PatchSite {
                    at: At::Va($build.fullscreen_site),
                    original: &fullscreen_original(&$build),
                    patched: &fullscreen_patched(&$build),
                    note: "device setup: the fullscreen global becomes 0 (D3DPRESENT_PARAMETERS.Windowed = 1)",
                },
                PatchSite {
                    at: At::Va($build.refresh_site),
                    original: &refresh_original(&$build),
                    patched: &REFRESH_PATCHED,
                    note: "FullScreen_RefreshRateInHz = 0 (required in a window)",
                },
                PatchSite {
                    at: At::Va($build.window_site),
                    original: &window_original(&$build),
                    patched: &window_patched(&$build),
                    note: "CreateWindowExA(\"SegaClass\"): jump to the window cave for its size and style",
                },
                PatchSite {
                    at: At::Va($build.window_cave),
                    original: &ZERO_WINDOW_CAVE,
                    patched: &window_cave(&$build),
                    note: "window cave: screen-sized WS_POPUP|WS_VISIBLE window at 0,0",
                },
            ],
            caves: &[PatchCave {
                name: "window",
                at: At::Va($build.window_cave),
                len: WINDOW_CAVE_LEN,
            }],
            results: &[],
        }
    };
}

macro_rules! keys_set {
    ($build:expr, $editions:expr) => {
        PatchSet {
            name: "keys",
            summary: "The player's keyboard keys: the game's key accessors read through a table",
            editions: $editions,
            sites: &[
                PatchSite {
                    at: At::Va($build.key_sites[0]),
                    original: &KEY_ORIGINAL,
                    patched: &key_call(&$build, 0),
                    note: "key accessor (last frame): call the key cave",
                },
                PatchSite {
                    at: At::Va($build.key_sites[1]),
                    original: &KEY_ORIGINAL,
                    patched: &key_call(&$build, 1),
                    note: "key accessor (down): call the key cave",
                },
                PatchSite {
                    at: At::Va($build.key_sites[2]),
                    original: &KEY_ORIGINAL,
                    patched: &key_call(&$build, 2),
                    note: "key accessor (just pressed): call the key cave",
                },
                PatchSite {
                    at: At::Va($build.key_sites[3]),
                    original: &KEY_ORIGINAL,
                    patched: &key_call(&$build, 3),
                    note: "key accessor (just released): call the key cave",
                },
                PatchSite {
                    at: At::Va($build.key_cave),
                    original: &ZERO_KEY_CAVE,
                    patched: &key_cave(&$build),
                    note: "key cave: ECX = table[key]; the 256-byte table follows the code",
                },
            ],
            caves: &[PatchCave {
                name: "keys",
                at: At::Va($build.key_cave),
                len: KEY_CAVE_LEN,
            }],
            results: &[],
        }
    };
}

/// Borderless and keys exist for the clean SSE1 build (with or without
/// the stutter fix) and the NoDVD build. The community-fixed SSE1 build
/// is not covered: its caves are unknown to us (never brought in).
pub const BORDERLESS_SSE1: PatchSet = borderless_set!(SSE1, &[SSE1_CLEAN]);
pub const BORDERLESS_MAIN: PatchSet = borderless_set!(MAIN, &[MAIN_NODVD]);
pub const KEYS_SSE1: PatchSet = keys_set!(SSE1, &[SSE1_CLEAN]);
pub const KEYS_MAIN: PatchSet = keys_set!(MAIN, &[MAIN_NODVD]);

/// The simulation thread (`0x5951B0`, the game's "Simulation Thread"
/// running the Clock, Keyframe and Network tasks) waits for its 16 ms beat
/// by polling `Sleep(4)`. The game never asks for a fine timer during
/// play (its only `timeBeginPeriod` belongs to video playback), and since
/// Windows 10 2004 another program's request no longer counts, so on
/// Windows each `Sleep(4)` lasts a 15.6 ms timer tick: the beat runs late
/// and doubles to 31 ms about once every 0.65 s (`docs/RUNTIME_NOTES.md`,
/// 2026-11-09). Wine's timer is always fine, which is why Linux never
/// showed it.
const SIM_THREAD: u32 = 0x0059_51B0;
/// `push ebp / mov ebp,esp / and esp,-8`: the thread's prologue.
const SIM_PROLOGUE: [u8; 6] = [0x55, 0x8B, 0xEC, 0x83, 0xE4, 0xF8];
/// `push 4` before `call [Sleep]` in the thread's wait loop.
const SIM_WAIT: u32 = 0x0059_52D7;
/// `push 0x6CBDCC` (its exit message), where the thread ends.
const SIM_EXIT: u32 = 0x0059_53CD;
const SIM_EXIT_PUSH: [u8; 5] = [0x68, 0xCC, 0xBD, 0x6C, 0x00];
/// IAT slots of `timeBeginPeriod` and `timeEndPeriod` (WINMM).
const TIME_BEGIN_PERIOD: u32 = 0x0068_62E4;
const TIME_END_PERIOD: u32 = 0x0068_62DC;
/// `.text` slack between the pacer's cave (ends 0x685110) and the window cave.
pub const TIMER_CAVE: u32 = 0x0068_5140;
pub const TIMER_CAVE_LEN: usize = 38;
/// Where the exit routine starts inside the cave.
const TIMER_END_AT: usize = 20;

const fn sim_entry_patched() -> [u8; 6] {
    let j = branch(0xE9, SIM_THREAD, TIMER_CAVE);
    [j[0], j[1], j[2], j[3], j[4], 0x90]
}

const fn sim_exit_patched() -> [u8; 5] {
    branch(0xE9, SIM_EXIT, TIMER_CAVE + TIMER_END_AT as u32)
}

/// `timeBeginPeriod(1)`, the prologue, back to the thread (19 bytes);
/// `int3`; then `timeEndPeriod(1)`, the exit push, back (18 bytes).
const fn timer_cave() -> [u8; TIMER_CAVE_LEN] {
    let b = le(TIME_BEGIN_PERIOD);
    let e = le(TIME_END_PERIOD);
    let back = branch(0xE9, TIMER_CAVE + 14, SIM_THREAD + 6);
    let end = TIMER_CAVE + TIMER_END_AT as u32;
    let out = branch(0xE9, end + 13, SIM_EXIT + 5);
    let p = SIM_PROLOGUE;
    let x = SIM_EXIT_PUSH;
    [
        0x6A, 0x01, 0xFF, 0x15, b[0], b[1], b[2], b[3], // timeBeginPeriod(1)
        p[0], p[1], p[2], p[3], p[4], p[5], // the replaced prologue
        back[0], back[1], back[2], back[3], back[4], // jmp 0x5951B6
        0xCC, 0x6A, 0x01, 0xFF, 0x15, e[0], e[1], e[2], e[3], // timeEndPeriod(1)
        x[0], x[1], x[2], x[3], x[4], // the replaced push
        out[0], out[1], out[2], out[3], out[4], // jmp 0x5953D2
    ]
}

const ZERO_TIMER_CAVE: [u8; TIMER_CAVE_LEN] = [0; TIMER_CAVE_LEN];

/// The simulation thread's 1 ms timer, part of the stutter fix (clean SSE1).
pub const TIMER: PatchSet = PatchSet {
    name: "timer",
    summary: "The simulation thread keeps its 16 ms beat on Windows: a 1 ms timer while it runs, Sleep(1) polling",
    editions: &[SSE1_CLEAN],
    sites: &[
        PatchSite {
            at: At::Va(SIM_THREAD),
            original: &SIM_PROLOGUE,
            patched: &sim_entry_patched(),
            note: "simulation thread entry: jump to the cave for timeBeginPeriod(1)",
        },
        PatchSite {
            at: At::Va(SIM_WAIT),
            original: &[0x6A, 0x04],
            patched: &[0x6A, 0x01],
            note: "simulation thread wait: Sleep(4) becomes Sleep(1)",
        },
        PatchSite {
            at: At::Va(SIM_EXIT),
            original: &SIM_EXIT_PUSH,
            patched: &sim_exit_patched(),
            note: "simulation thread exit: jump to the cave for timeEndPeriod(1)",
        },
        PatchSite {
            at: At::Va(TIMER_CAVE),
            original: &ZERO_TIMER_CAVE,
            patched: &timer_cave(),
            note: "timer cave: timeBeginPeriod(1)/timeEndPeriod(1) around the simulation thread",
        },
    ],
    caves: &[PatchCave {
        name: "timer",
        at: At::Va(TIMER_CAVE),
        len: TIMER_CAVE_LEN,
    }],
    results: &[],
};

/// The game's video player (`Sega_ML_Video_Decoder.cpp`) waits for a
/// DirectShow graph to deliver frames: `0x4DC520` polls the slot's frame
/// event for 30 ms and reports "still playing" until the renderer flags end
/// of stream (`+0x70`). A video that cannot play never gets there: on
/// Windows a missing file leaves the slot without a frame event, and under
/// Wine `IMediaControl::Run` fails (`0x80070057`) and the game ignores it.
/// The launcher switches the two boot logo videos off, so the boot stage
/// stayed black until a button skipped it (issue #5). Video slots are
/// `0x13C` bytes at `0xABF570`; `+0x12C` is the renderer, `+0x130` the frame event.
const VIDEO_WAIT: u32 = 0x004D_C54A;
/// `mov eax,[edi+0x130]` before `WaitForSingleObject(frame event, 30)`.
const VIDEO_WAIT_ORIGINAL: [u8; 6] = [0x8B, 0x87, 0x30, 0x01, 0x00, 0x00];
/// `xor eax,eax` (end of stream: return 0) and the wait's `push 0x1E`.
const VIDEO_ENDED: u32 = 0x004D_C542;
const VIDEO_WAIT_RESUME: u32 = 0x004D_C550;
/// `0x4DC780` (play slot N): after `IMediaControl::Run`,
/// `xor ecx,ecx / test eax,eax / setge cl / mov eax,ecx / ret`.
const VIDEO_RUN: u32 = 0x004D_C79D;
const VIDEO_RUN_ORIGINAL: [u8; 10] = [0x33, 0xC9, 0x85, 0xC0, 0x0F, 0x9D, 0xC1, 0x8B, 0xC1, 0xC3];
/// The renderer pointer of video slot 0 (slot N: `+ N * 0x13C`).
const VIDEO_SLOT_RENDERER: u32 = 0x00AB_F570 + 0x12C;
/// `.text` slack after the timer cave.
pub const VIDEO_CAVE: u32 = 0x0068_5170;
pub const VIDEO_CAVE_LEN: usize = 60;
/// Where the Run routine starts inside the cave.
const VIDEO_RUN_AT: usize = 20;

const fn video_wait_patched() -> [u8; 6] {
    let j = branch(0xE9, VIDEO_WAIT, VIDEO_CAVE);
    [j[0], j[1], j[2], j[3], j[4], 0x90]
}

const fn video_run_patched() -> [u8; 10] {
    let j = branch(0xE9, VIDEO_RUN, VIDEO_CAVE + VIDEO_RUN_AT as u32);
    [j[0], j[1], j[2], j[3], j[4], 0xCC, 0xCC, 0xCC, 0xCC, 0xCC]
}

/// The video cave (`docs/RESEARCH.md`, "Boot videos"): the wait (no
/// frame event: ended) at +0, the Run check at +20.
const fn video_cave() -> [u8; VIDEO_CAVE_LEN] {
    let w = VIDEO_WAIT_ORIGINAL;
    let jz = le(VIDEO_ENDED.wrapping_sub(VIDEO_CAVE + 14));
    let back = branch(0xE9, VIDEO_CAVE + 14, VIDEO_WAIT_RESUME);
    let r = le(VIDEO_SLOT_RENDERER);
    [
        w[0], w[1], w[2], w[3], w[4], w[5], // mov eax,[edi+0x130]
        0x85, 0xC0, // test eax,eax
        0x0F, 0x84, jz[0], jz[1], jz[2], jz[3], // jz 0x4DC542 (ended)
        back[0], back[1], back[2], back[3], back[4], // jmp 0x4DC550
        0xCC,    // int3
        0x85, 0xC0, // +20: test eax,eax (Run's HRESULT)
        0x7D, 0x1E, // jge .ok
        0x8B, 0x4C, 0x24, 0x04, // mov ecx,[esp+4] (slot)
        0x69, 0xC9, 0x3C, 0x01, 0x00, 0x00, // imul ecx,ecx,0x13C
        0x8B, 0x89, r[0], r[1], r[2], r[3], // mov ecx,[ecx+renderer]
        0x85, 0xC9, // test ecx,ecx
        0x74, 0x07, // jz .fail
        0xC7, 0x41, 0x70, 0x01, 0x00, 0x00, 0x00, // mov dword [ecx+0x70],1
        0x31, 0xC0, // .fail: xor eax,eax
        0xC3, // ret
        0xB8, 0x01, 0x00, 0x00, 0x00, // .ok: mov eax,1
        0xC3, // ret
    ]
}

const ZERO_VIDEO_CAVE: [u8; VIDEO_CAVE_LEN] = [0; VIDEO_CAVE_LEN];

/// Boot videos that cannot play end instead of waiting for a button.
pub const VIDEO: PatchSet = PatchSet {
    name: "video",
    summary: "A video that cannot play ends at once (no black screen until a button)",
    editions: &[SSE1_CLEAN],
    sites: &[
        PatchSite {
            at: At::Va(VIDEO_WAIT),
            original: &VIDEO_WAIT_ORIGINAL,
            patched: &video_wait_patched(),
            note: "video frame wait: a slot without a frame event has ended",
        },
        PatchSite {
            at: At::Va(VIDEO_RUN),
            original: &VIDEO_RUN_ORIGINAL,
            patched: &video_run_patched(),
            note: "video Run: when IMediaControl::Run fails the stream is marked ended",
        },
        PatchSite {
            at: At::Va(VIDEO_CAVE),
            original: &ZERO_VIDEO_CAVE,
            patched: &video_cave(),
            note: "video cave: the two checks",
        },
    ],
    caves: &[PatchCave {
        name: "video",
        at: At::Va(VIDEO_CAVE),
        len: VIDEO_CAVE_LEN,
    }],
    results: &[],
};

/// The video set for a build, `None` for a build without one.
pub fn video_set(build: [u8; 32]) -> Option<&'static PatchSet> {
    (build == SSE1_CLEAN).then_some(&VIDEO)
}

/// `PpeSegaRally` (`0x509F70..0x50DA80` in `SEGA Rally_SSE1.exe`) measures
/// live weighted scene luminance from an 8-bin D3D9 occlusion-query histogram
/// into `[edi+0x740]` (`0x00A2FEC0` at `0x50B24C`), feeding two auto-exposure
/// paths:
///
/// 1. Courses with a two-preset hysteresis override (`kind = 5`, handled by
///    `0x59A5A0`, such as Tropical) call `0x50DA50` (`GetSceneLuminance`, the
///    only reader of `0x00A2FEC0`) every frame. When scene luminance exceeds
///    the high threshold (`0.30` on Tropical 1, triggered by bright sky, white
///    clouds, or water glare), `0x96759C` flips to `1.0` and `0x967598` ramps
///    by `rate / 30.0` per rendered frame (`0x6FD080`) toward a darkened sun,
///    ambient, LUT, and `gvExposure` preset (`[ov+0x30]`), returning to the
///    bright preset (`[ov+0x2C]`) only below the low threshold (`0.20`).
///    Returning `0.0` (`xorps xmm0, xmm0; ret`) from `0x50DA50` snaps
///    `0x96759C` and `0x967598` to `0.0` on frame 1 and holds 100% of the
///    un-dimmed preset throughout the stage.
/// 2. `PpeSegaRally`'s direct exposure upload at `0x50B4EB` (right after
///    `mov eax,[esp+0x1c]` and `mov edx,[esp+0x3c]`) loads `[eax+0x6c0]` to
///    compute `gvExposure.y` (`[edx+0x710] + val / 20.0`) and `gvExposure.z`
///    (`[edx+0x714] + val`). Reading `[edx+0x720]` instead keeps any course
///    with a non-zero direct adaptation range at its un-dimmed baseline
///    (issue #8).
const SCENE_LUMINANCE_READER: u32 = 0x0050_DA50;
/// `mov eax, ds:0x00A30DC0`: prologue of `PpeSegaRally::GetSceneLuminance`.
const SCENE_LUMINANCE_ORIGINAL: [u8; 5] = [0xA1, 0xC0, 0x0D, 0xA3, 0x00];
/// `xorps xmm0, xmm0; ret; nop`: report `0.0f` scene luminance.
const SCENE_LUMINANCE_PATCHED: [u8; 5] = [0x0F, 0x57, 0xC0, 0xC3, 0x90];
const EXPOSURE_UPLOAD: u32 = 0x0050_B4EB;
/// `fld dword ptr [eax+0x6c0]`: the histogram-smoothed adaptation value.
const EXPOSURE_ORIGINAL: [u8; 6] = [0xD9, 0x80, 0xC0, 0x06, 0x00, 0x00];
/// `fld dword ptr [edx+0x720]`: the course's un-dimmed adaptation range.
const EXPOSURE_PATCHED: [u8; 6] = [0xD9, 0x82, 0x20, 0x07, 0x00, 0x00];

/// Steady un-dimmed 3D scene brightness (`auto_exposure = off`, clean SSE1).
pub const STEADY_EXPOSURE: PatchSet = PatchSet {
    name: "steady exposure",
    summary: "Keeps each course's un-dimmed 3D brightness instead of darkening on bright sky or clouds",
    editions: &[SSE1_CLEAN],
    sites: &[
        PatchSite {
            at: At::Va(SCENE_LUMINANCE_READER),
            original: &SCENE_LUMINANCE_ORIGINAL,
            patched: &SCENE_LUMINANCE_PATCHED,
            note: "PpeSegaRally scene-luminance reader: return 0.0 so the hysteresis preset controller stays on the un-dimmed preset",
        },
        PatchSite {
            at: At::Va(EXPOSURE_UPLOAD),
            original: &EXPOSURE_ORIGINAL,
            patched: &EXPOSURE_PATCHED,
            note: "PpeSegaRally exposure upload: read the course's un-dimmed range [edx+0x720] instead of the adapted [eax+0x6c0]",
        },
    ],
    caves: &[],
    results: &[],
};

/// The steady-exposure set for a build, `None` for a build without one.
pub fn steady_exposure_set(build: [u8; 32]) -> Option<&'static PatchSet> {
    (build == SSE1_CLEAN).then_some(&STEADY_EXPOSURE)
}

/// Four wheel and DirectInput controller fixes in the clean SSE1 build
/// (issues #11 and #14):
///
/// 1. **Race force-feedback profile scale (`0x005CF1BA`)**: the race FFB loop
///    (`0x005CF170..0x005CF55E`) reads `ds:0xB41B78[player]` (`0 -> 1.0f`,
///    `1 -> 0.6f`, `2 -> 0.0f`), a save-profile setting whose console
///    `Options -> Controller` page was stripped from the PC UI
///    (`docs/RESEARCH.md`). When a save slot holds `2`, both the Sine
///    (`0x005CF2EB`) and ConstantForce (`0x005CF4F7`) magnitudes are
///    multiplied by `0.0f` every frame regardless of `config.ini` or the
///    Wheel tab's strength. Jumping straight to `0x005CF1D1` (`1.0f`) lets
///    `config.ini`'s feedback flag (`ds:0x785B0C`) and `rea_dinput.dll`'s
///    `ffb_strength` control force feedback directly.
/// 2. **Press Any Button DirectInput GUID mismatch guard (`0x0066EB44`)**:
///    when a keyboard key (`[edi+0xD] == 1`) is pressed while any DirectInput
///    device (`[eax+0xD] == 0`) is attached, `0x0066EB44` unconditionally
///    promotes that device and calls `0x0066E250(eax)`. If the device's
///    instance GUID does not match `config.ini`'s `Mapping`, `0x0066E250`
///    returns `-1`, leaving `[esp+0x10] = -1` and crashing at `0x0066EC20`
///    (issue #14). The cave at `WHEEL_CAVE + 0` checks for `-1` and keeps the
///    pressed keyboard slot (`[esp+0x10] = 2`) when no configured DirectInput
///    mapping matches.
/// 3. **DirectInput wheel menu buttons and D-pad (`0x0066E070`)**:
///    `0x0066DF20` fills the 89-action DirectInput table at `0x007249A8` from
///    the 11 `Mapping` words at `0x00785B0E..0x00785B22`, leaving Menu Up/Down
///    (`0x00724A5C`/`0x00724A64`) unbound (`0x3E7`), Menu Confirm
///    (`0x00724A78`, slot 52) on `Accelerate` (`Y+`), and Menu Back
///    (`0x00724A98`, slot 60) on `Brake` (`Y-`), while in-race driving reads
///    separate pedal slots (`25/29` and `27/31`). Right before `rep movsd` at
///    `0x0066E070`, `WHEEL_CAVE + 32` binds Menu Up/Down/Left/Right to
///    DirectInput POV `14..17`, Menu Confirm to `Handbrake` (`ds:0x785B12`,
///    `face.a` / Cross), Menu Back to `ToggleDriverName` (`ds:0x785B1C`,
///    `face.b` / Circle), Menu X/Y to `LookBack`/`CameraChange`, and Tab
///    Left/Right to `GearDownshift`/`GearUpshift` (issue #11).
/// 4. **Periodic `Sine` vibration period in microseconds (`0x00579A73`,
///    `0x00579759`, `0x00579429`)**: every caller of the periodic `Sine`
///    road/gravel rumble effect (`0x0066E790`: `100`, `0x005CF0C6`: `100`, and
///    the 10-entry surface table at `0x005CF213..0x005CF272`: `30..160`)
///    stores the period in milliseconds (`+0x38`), and `CreateEffect`
///    (`0x00579A73`) plus both `SetParameters` paths (`0x00579759`,
///    `0x00579429`) copy `[reg+0x38]` straight into `DIPERIODIC.dwPeriod`
///    without multiplying by `1000` (`DI_MILLISECONDS`), yielding `30..160`
///    microseconds (6.25 to 33.3 kHz, faster than 1 ms USB HID polling). Two
///    12-byte helpers at `WHEEL_CAVE + 189` and `WHEEL_CAVE + 201` scale
///    `[ecx+0x38]` / `[esi+0x38]` by `1000` (`30,000..160,000` microseconds,
///    6.25 to 33.3 Hz) (issue #11).
const FFB_PROFILE_SCALE: u32 = 0x005C_F1BA;
/// `sub eax, ebp; je 0x005CF1D1` in the race FFB loop.
const FFB_PROFILE_ORIGINAL: [u8; 4] = [0x2B, 0xC5, 0x74, 0x13];
/// `jmp 0x005CF1D1; nop; nop`: always load `1.0f` (`ds:0x006CF5FC`) when FFB is on.
const FFB_PROFILE_PATCHED: [u8; 4] = [0xEB, 0x15, 0x90, 0x90];

const PRESS_ANY_PROMOTE: u32 = 0x0066_EB44;
/// `push eax; mov ebp, eax; call 0x0066E250`.
const PRESS_ANY_ORIGINAL: [u8; 8] = [0x50, 0x8B, 0xE8, 0xE8, 0x04, 0xF7, 0xFF, 0xFF];

const MENU_ACTION_COPY: u32 = 0x0066_E070;
/// `mov edx, dword ptr ds:[0x00785B24]` right before `rep movsd` into `[edx+0xC]`.
const MENU_ACTION_ORIGINAL: [u8; 6] = [0x8B, 0x15, 0x24, 0x5B, 0x78, 0x00];

const SINE_PERIOD_CREATE: u32 = 0x0057_9A73;
const SINE_PERIOD_UPDATE_A: u32 = 0x0057_9759;
const SINE_PERIOD_UPDATE_B: u32 = 0x0057_9429;
/// `mov eax, [ecx+0x38]; fstp dword ptr [esp+0x24]`.
const SINE_PERIOD_ECX_ORIGINAL: [u8; 7] = [0x8B, 0x41, 0x38, 0xD9, 0x5C, 0x24, 0x24];
/// `mov eax, [esi+0x38]; fstp dword ptr [esp+0x24]`.
const SINE_PERIOD_ESI_ORIGINAL: [u8; 7] = [0x8B, 0x46, 0x38, 0xD9, 0x5C, 0x24, 0x24];

/// `.text` slack after `KEYS_SSE1` (`0x0068_5300 + 272 = 0x0068_5410`).
pub const WHEEL_CAVE: u32 = 0x0068_5420;
pub const WHEEL_CAVE_LEN: usize = 213;
const WHEEL_MENU_AT: u32 = 32;
const WHEEL_PERIOD_ECX_AT: u32 = 189;
const WHEEL_PERIOD_ESI_AT: u32 = 201;

const fn press_any_patched() -> [u8; 8] {
    let j = branch(0xE9, PRESS_ANY_PROMOTE, WHEEL_CAVE);
    [j[0], j[1], j[2], j[3], j[4], 0x90, 0x90, 0x90]
}

const fn menu_action_patched() -> [u8; 6] {
    let j = branch(0xE9, MENU_ACTION_COPY, WHEEL_CAVE + WHEEL_MENU_AT);
    [j[0], j[1], j[2], j[3], j[4], 0x90]
}

const fn sine_period_call(site: u32, helper_at: u32) -> [u8; 7] {
    let c = branch(0xE8, site, WHEEL_CAVE + helper_at);
    [c[0], c[1], c[2], c[3], c[4], 0x90, 0x90]
}

const WHEEL_CAVE_BYTES: [u8; WHEEL_CAVE_LEN] = [
    // +0: Press Any Button DirectInput slot guard -> 0x0066EB55
    0x50, 0x50, 0xE8, 0x29, 0x8E, 0xFE, 0xFF, 0x83, 0xC4, 0x04, 0x59, 0x83, 0xF8, 0xFF, 0x74, 0x08,
    0x89, 0xCD, 0x89, 0xCF, 0x89, 0x44, 0x24, 0x10, 0xE9, 0x18, 0x97, 0xFE, 0xFF, 0xCC, 0xCC, 0xCC,
    // +32: DirectInput wheel menu buttons and POV D-pad -> 0x0066E076
    0xC7, 0x05, 0x5C, 0x4A, 0x72, 0x00, 0x0E, 0x00, 0x00, 0x00, 0xC7, 0x05, 0x64, 0x4A, 0x72, 0x00,
    0x0F, 0x00, 0x00, 0x00, 0x81, 0x3D, 0x6C, 0x4A, 0x72, 0x00, 0xE7, 0x03, 0x00, 0x00, 0x75, 0x0A,
    0xC7, 0x05, 0x6C, 0x4A, 0x72, 0x00, 0x10, 0x00, 0x00, 0x00, 0x81, 0x3D, 0x74, 0x4A, 0x72, 0x00,
    0xE7, 0x03, 0x00, 0x00, 0x75, 0x0A, 0xC7, 0x05, 0x74, 0x4A, 0x72, 0x00, 0x11, 0x00, 0x00, 0x00,
    0xA1, 0x78, 0x4A, 0x72, 0x00, 0xA3, 0x7C, 0x4A, 0x72, 0x00, 0x0F, 0xB7, 0x05, 0x12, 0x5B, 0x78,
    0x00, 0xA3, 0x78, 0x4A, 0x72, 0x00, 0x0F, 0xB7, 0x05, 0x1C, 0x5B, 0x78, 0x00, 0xA3, 0x98, 0x4A,
    0x72, 0x00, 0x0F, 0xB7, 0x05, 0x16, 0x5B, 0x78, 0x00, 0xA3, 0x80, 0x4A, 0x72, 0x00, 0x0F, 0xB7,
    0x05, 0x14, 0x5B, 0x78, 0x00, 0xA3, 0x84, 0x4A, 0x72, 0x00, 0x0F, 0xB7, 0x05, 0x1A, 0x5B, 0x78,
    0x00, 0xA3, 0x88, 0x4A, 0x72, 0x00, 0x0F, 0xB7, 0x05, 0x18, 0x5B, 0x78, 0x00, 0xA3, 0x8C, 0x4A,
    0x72, 0x00, 0x8B, 0x15, 0x24, 0x5B, 0x78, 0x00, 0xE9, 0x99, 0x8B, 0xFE, 0xFF,
    // +189: imul eax, [ecx+0x38], 1000; fstp dword ptr [esp+0x28]; ret
    0x69, 0x41, 0x38, 0xE8, 0x03, 0x00, 0x00, 0xD9, 0x5C, 0x24, 0x28, 0xC3,
    // +201: imul eax, [esi+0x38], 1000; fstp dword ptr [esp+0x28]; ret
    0x69, 0x46, 0x38, 0xE8, 0x03, 0x00, 0x00, 0xD9, 0x5C, 0x24, 0x28, 0xC3,
];

const ZERO_WHEEL_CAVE: [u8; WHEEL_CAVE_LEN] = [0; WHEEL_CAVE_LEN];

/// Wheel force-feedback, menu-button, and DirectInput title-screen fixes (clean SSE1).
pub const WHEEL: PatchSet = PatchSet {
    name: "wheel",
    summary: "DirectInput wheels get full race force feedback, microsecond Sine rumble periods, D-pad and face-button menu controls, and safe Press Any Button fallback",
    editions: &[SSE1_CLEAN],
    sites: &[
        PatchSite {
            at: At::Va(FFB_PROFILE_SCALE),
            original: &FFB_PROFILE_ORIGINAL,
            patched: &FFB_PROFILE_PATCHED,
            note: "race FFB loop: bypass hidden save-profile multiplier 0xB41B78 so FFB strength is never muted to 0.0",
        },
        PatchSite {
            at: At::Va(PRESS_ANY_PROMOTE),
            original: &PRESS_ANY_ORIGINAL,
            patched: &press_any_patched(),
            note: "title Press Any Button: jump to wheel cave so an unconfigured DirectInput device (-1) keeps keyboard active instead of crashing",
        },
        PatchSite {
            at: At::Va(MENU_ACTION_COPY),
            original: &MENU_ACTION_ORIGINAL,
            patched: &menu_action_patched(),
            note: "DirectInput mapping table: populate POV D-pad and face-button menu actions before copying to player slot",
        },
        PatchSite {
            at: At::Va(SINE_PERIOD_CREATE),
            original: &SINE_PERIOD_ECX_ORIGINAL,
            patched: &sine_period_call(SINE_PERIOD_CREATE, WHEEL_PERIOD_ECX_AT),
            note: "CreateEffect periodic Sine: scale [ecx+0x38] period from milliseconds to microseconds (x1000)",
        },
        PatchSite {
            at: At::Va(SINE_PERIOD_UPDATE_A),
            original: &SINE_PERIOD_ESI_ORIGINAL,
            patched: &sine_period_call(SINE_PERIOD_UPDATE_A, WHEEL_PERIOD_ESI_AT),
            note: "SetParameters periodic Sine (path A): scale [esi+0x38] period from milliseconds to microseconds (x1000)",
        },
        PatchSite {
            at: At::Va(SINE_PERIOD_UPDATE_B),
            original: &SINE_PERIOD_ESI_ORIGINAL,
            patched: &sine_period_call(SINE_PERIOD_UPDATE_B, WHEEL_PERIOD_ESI_AT),
            note: "SetParameters periodic Sine (path B): scale [esi+0x38] period from milliseconds to microseconds (x1000)",
        },
        PatchSite {
            at: At::Va(WHEEL_CAVE),
            original: &ZERO_WHEEL_CAVE,
            patched: &WHEEL_CAVE_BYTES,
            note: "wheel cave: Press Any Button -1 guard (+0), DirectInput menu/POV action setup (+32), and DIPERIODIC.dwPeriod x1000 helpers (+189, +201)",
        },
    ],
    caves: &[PatchCave {
        name: "wheel",
        at: At::Va(WHEEL_CAVE),
        len: WHEEL_CAVE_LEN,
    }],
    results: &[],
};

/// The wheel and DirectInput safety set for a build, `None` for a build without one.
pub fn wheel_set(build: [u8; 32]) -> Option<&'static PatchSet> {
    (build == SSE1_CLEAN).then_some(&WHEEL)
}

/// The addresses and the two sets of a build that has them.
fn build_of(build: [u8; 32]) -> Option<(&'static Build, &'static PatchSet, &'static PatchSet)> {
    if build == SSE1_CLEAN {
        Some((&SSE1, &BORDERLESS_SSE1, &KEYS_SSE1))
    } else if build == MAIN_NODVD {
        Some((&MAIN, &BORDERLESS_MAIN, &KEYS_MAIN))
    } else {
        None
    }
}

/// File offset of the key table in a build's executable.
fn key_table_offset(build: [u8; 32]) -> Option<usize> {
    build_of(build).map(|(b, _, _)| (b.key_cave - 0x0040_0000) as usize + KEY_CODE_LEN)
}

/// The borderless set for a build, `None` for a build without one.
pub fn borderless_set(build: [u8; 32]) -> Option<&'static PatchSet> {
    build_of(build).map(|(_, set, _)| set)
}

/// The keys set for a build, `None` for a build without one.
pub fn keys_set(build: [u8; 32]) -> Option<&'static PatchSet> {
    build_of(build).map(|(_, _, set)| set)
}

/// Every set, for docs and the real-game test.
pub const ALL: [&PatchSet; 13] = [
    &PACER,
    &TIMER,
    &VIDEO,
    &WHEEL,
    &STEADY_EXPOSURE,
    &ASPECT_21_SSE1,
    &ASPECT_32_SSE1,
    &ASPECT_21_MAIN,
    &ASPECT_32_MAIN,
    &BORDERLESS_SSE1,
    &BORDERLESS_MAIN,
    &KEYS_SSE1,
    &KEYS_MAIN,
];

/// The aspect set for a build and an aspect, `None` for native aspects or
/// a build without a table.
pub fn aspect_set(build: [u8; 32], aspect: Aspect) -> Option<&'static PatchSet> {
    let main = build == MAIN_NODVD;
    let sse1 = build == SSE1_CLEAN || build == SSE1_PACER;
    match (aspect, main, sse1) {
        (Aspect::Ultra21, true, _) => Some(&ASPECT_21_MAIN),
        (Aspect::Ultra32, true, _) => Some(&ASPECT_32_MAIN),
        (Aspect::Ultra21, _, true) => Some(&ASPECT_21_SSE1),
        (Aspect::Ultra32, _, true) => Some(&ASPECT_32_SSE1),
        _ => None,
    }
}

/// The names of `sets`, for the log (`pacer + aspect 21:9`, or `none`).
pub fn names(sets: &[&PatchSet]) -> String {
    if sets.is_empty() {
        return "none".to_string();
    }
    sets.iter()
        .map(|set| set.name)
        .collect::<Vec<_>>()
        .join(" + ")
}

/// `sets` applied to a pristine executable from the game folder; the
/// SDK refuses another build, a site with other bytes or a wrong result
/// hash, and nothing is returned then.
///
/// With a keys set among `sets`, `key_table` (see `keys::KeyMap::table`)
/// replaces the set's identity table.
pub fn apply(
    pristine: &[u8],
    sets: &[&PatchSet],
    key_table: Option<&[u8; 256]>,
) -> Result<Vec<u8>, PatchError> {
    let mut out = patch::apply_sets(pristine, sets)?;
    if let Some(table) = key_table
        && sets.iter().any(|set| set.name == "keys")
        && let Some(offset) = key_table_offset(identify::sha256(pristine))
    {
        let identity: [u8; 256] = std::array::from_fn(|k| k as u8);
        patch::apply(
            &mut out,
            &[patch::Site {
                name: "key table",
                offset,
                expected: &identity,
                patched: table,
            }],
        )?;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rea_launcher::patch::testing;

    /// A buffer the size of the clean build with every site's original
    /// bytes in place.
    fn synthetic(set: &PatchSet) -> Vec<u8> {
        let mut data = vec![0x90u8; 3_727_360];
        for site in set.sites {
            let At::Offset(at) = site.at else {
                unreachable!()
            };
            data[at..at + site.original.len()].copy_from_slice(site.original);
        }
        data
    }

    #[test]
    fn the_stutter_fix_is_the_clean_room_set() {
        // The shipped pacer is our clean-room implementation
        // (docs/PACER-PROVENANCE.md): clean SSE1 in, cb9a5a34…ff65 out.
        assert_eq!(PACER.name, "pacer");
        assert_eq!(PACER.editions, &[SSE1_CLEAN]);
        assert_eq!(
            PACER.results,
            &[(SSE1_CLEAN, crate::pacer::SSE1_CLEANROOM_PACER)]
        );
        assert_eq!(PACER.sites.len(), crate::pacer::SITES.len());
        // The community-fixed build is still recognised, never patched.
        assert_eq!(SSE1_PACER, crate::pacer::SSE1_COMMUNITY_PACER);
        assert!(!PACER.editions.contains(&SSE1_PACER));
    }

    #[test]
    fn every_set_passes_the_golden_checks() {
        // The pacer has VA sites and its own golden tests on a synthetic
        // PE (tests/pacer_golden.rs).
        for set in ALL.iter().filter(|set| {
            set.sites
                .iter()
                .all(|site| matches!(site.at, At::Offset(_)))
        }) {
            testing::assert_golden(set, &synthetic(set));
        }
    }

    #[test]
    fn unknown_builds_are_refused() {
        // A synthetic file is no known build: nothing is patched.
        // (The pacer's refusal of unknown builds: tests/pacer_golden.rs.)
        assert!(matches!(
            apply(&synthetic(&ASPECT_21_SSE1), &[&ASPECT_21_SSE1], None),
            Err(PatchError::UnknownEdition { .. })
        ));
        assert!(matches!(
            apply(&synthetic(&ASPECT_21_MAIN), &[&ASPECT_21_MAIN], None),
            Err(PatchError::UnknownEdition { .. })
        ));
    }

    #[test]
    fn the_aspect_set_follows_build_and_aspect() {
        assert_eq!(aspect_set(SSE1_CLEAN, Aspect::Native), None);
        assert_eq!(
            aspect_set(SSE1_CLEAN, Aspect::Ultra21),
            Some(&ASPECT_21_SSE1)
        );
        assert_eq!(
            aspect_set(SSE1_PACER, Aspect::Ultra32),
            Some(&ASPECT_32_SSE1)
        );
        assert_eq!(
            aspect_set(MAIN_NODVD, Aspect::Ultra21),
            Some(&ASPECT_21_MAIN)
        );
        assert_eq!(aspect_set([0; 32], Aspect::Ultra21), None);
        assert_eq!(names(&[&PACER, &ASPECT_21_SSE1]), "pacer + aspect 21:9");
        assert_eq!(names(&[]), "none");
    }

    /// The rel32 target of a 5-byte `E8`/`E9` at `from`.
    fn target(bytes: &[u8], from: u32) -> u32 {
        let rel = i32::from_le_bytes(bytes[1..5].try_into().unwrap());
        from.wrapping_add(5).wrapping_add(rel as u32)
    }

    #[test]
    fn the_borderless_code_returns_where_it_left() {
        for build in [&SSE1, &MAIN] {
            let jump = window_patched(build);
            assert_eq!(jump[0], 0xE9);
            assert_eq!(target(&jump, build.window_site), build.window_cave);
            // The six replaced pushes are exactly the bytes up to the resume.
            assert_eq!(build.window_resume - build.window_site, 6);
            let cave = window_cave(build);
            assert_eq!(&cave[23..28], &[0x68, 0, 0, 0, 0x90], "WS_POPUP|WS_VISIBLE");
            assert_eq!(&cave[5..9], &build.get_system_metrics.to_le_bytes());
            assert_eq!(&cave[14..18], &build.get_system_metrics.to_le_bytes());
            assert_eq!(
                target(&cave[28..], build.window_cave + 28),
                build.window_resume
            );
            // EBX ends at 1, as the original `mov ebx,1` left it.
            assert_eq!(fullscreen_patched(build)[8], 0x43);
            assert_eq!(
                &fullscreen_patched(build)[4..8],
                &build.fullscreen_global.to_le_bytes()
            );
        }
    }

    #[test]
    fn every_key_accessor_calls_the_table_lookup() {
        for build in [&SSE1, &MAIN] {
            for (i, site) in build.key_sites.iter().enumerate() {
                let call = key_call(build, i);
                assert_eq!(call[0], 0xE8);
                assert_eq!(target(&call, *site), build.key_cave);
            }
            let cave = key_cave(build);
            // movzx ecx,[esp+0xC]; movzx ecx,[ecx+TABLE]; ret
            assert_eq!(
                &cave[..8],
                &[0x0F, 0xB6, 0x4C, 0x24, 0x0C, 0x0F, 0xB6, 0x89]
            );
            let table = build.key_cave + KEY_CODE_LEN as u32;
            assert_eq!(&cave[8..12], &table.to_le_bytes());
            assert_eq!(cave[12], 0xC3);
            assert!(
                cave[KEY_CODE_LEN..]
                    .iter()
                    .enumerate()
                    .all(|(k, v)| k as u8 == *v)
            );
        }
        // The caves stay apart from each other and from the pacer's.
        let pacer = (0x0068_5030u32, 0x0068_5110u32);
        assert!(SSE1.window_cave >= pacer.1);
        const {
            assert!(SSE1.window_cave + WINDOW_CAVE_LEN as u32 <= SSE1.key_cave);
            assert!(SSE1.key_cave + KEY_CAVE_LEN as u32 <= 0x0068_6000);
            assert!(MAIN.window_cave + WINDOW_CAVE_LEN as u32 <= MAIN.key_cave);
            assert!(MAIN.key_cave + KEY_CAVE_LEN as u32 <= 0x0068_3000);
        }
        assert_eq!(key_table_offset(SSE1_CLEAN), Some(0x28_5310));
        assert_eq!(key_table_offset(MAIN_NODVD), Some(0x28_2840));
        assert_eq!(key_table_offset(SSE1_PACER), None);
    }

    #[test]
    fn the_timer_set_gives_the_simulation_thread_a_1_ms_timer() {
        // Answers Quiver/issue #6 (Windows stutter): the simulation thread
        // (0x5951B0) polls Sleep(4) for its 16 ms beat; on Windows 10 2004+
        // without the game's own timeBeginPeriod that sleep lasts 15.6 ms.
        assert_eq!(TIMER.name, "timer");
        assert_eq!(TIMER.editions, &[SSE1_CLEAN]);
        let site = |va: u32| {
            TIMER
                .sites
                .iter()
                .find(|s| s.at == At::Va(va))
                .unwrap_or_else(|| panic!("no site at {va:#x}"))
        };
        // Thread entry: the prologue jumps to the cave, which calls
        // timeBeginPeriod(1), replays the prologue and comes back.
        let entry = site(0x0059_51B0);
        assert_eq!(entry.original, &[0x55, 0x8B, 0xEC, 0x83, 0xE4, 0xF8]);
        assert_eq!(entry.patched[0], 0xE9);
        assert_eq!(entry.patched[5], 0x90);
        assert_eq!(target(entry.patched, 0x0059_51B0), TIMER_CAVE);
        let cave = site(TIMER_CAVE).patched;
        assert_eq!(cave.len(), TIMER_CAVE_LEN);
        assert_eq!(
            &cave[..8],
            &[0x6A, 0x01, 0xFF, 0x15, 0xE4, 0x62, 0x68, 0x00]
        );
        assert_eq!(&cave[8..14], &[0x55, 0x8B, 0xEC, 0x83, 0xE4, 0xF8]);
        assert_eq!(cave[14], 0xE9);
        assert_eq!(target(&cave[14..], TIMER_CAVE + 14), 0x0059_51B6);
        // The wait: Sleep(4) becomes Sleep(1).
        let wait = site(0x0059_52D7);
        assert_eq!(
            (wait.original, wait.patched),
            (&[0x6A, 0x04][..], &[0x6A, 0x01][..])
        );
        // Thread exit: timeEndPeriod(1), then the original push and back.
        let exit = site(0x0059_53CD);
        assert_eq!(exit.original, &[0x68, 0xCC, 0xBD, 0x6C, 0x00]);
        let end = target(exit.patched, 0x0059_53CD);
        let at = (end - TIMER_CAVE) as usize;
        assert_eq!(
            &cave[at..at + 8],
            &[0x6A, 0x01, 0xFF, 0x15, 0xDC, 0x62, 0x68, 0x00]
        );
        assert_eq!(&cave[at + 8..at + 13], &[0x68, 0xCC, 0xBD, 0x6C, 0x00]);
        assert_eq!(target(&cave[at + 13..], end + 13), 0x0059_53D2);
        // Between the pacer's cave and the window cave.
        const {
            assert!(TIMER_CAVE >= 0x0068_5110);
            assert!(TIMER_CAVE + TIMER_CAVE_LEN as u32 <= SSE1.window_cave);
        }
        assert!(ALL.contains(&&TIMER));
    }

    #[test]
    fn the_video_set_ends_a_boot_video_that_cannot_play() {
        // Issue #5: black until a button. The launcher switches the logo
        // videos off; the game's player then waits for frames forever.
        assert_eq!(VIDEO.name, "video");
        assert_eq!(VIDEO.editions, &[SSE1_CLEAN]);
        assert_eq!(video_set(SSE1_CLEAN), Some(&VIDEO));
        assert_eq!(video_set(SSE1_PACER), None);
        assert_eq!(video_set(MAIN_NODVD), None);
        let site = |va: u32| {
            VIDEO
                .sites
                .iter()
                .find(|s| s.at == At::Va(va))
                .unwrap_or_else(|| panic!("no site at {va:#x}"))
        };
        let cave = site(VIDEO_CAVE).patched;
        assert_eq!(cave.len(), VIDEO_CAVE_LEN);
        // The frame wait: no frame event (the file never opened) is the end.
        let wait = site(0x004D_C54A);
        assert_eq!(wait.original, &[0x8B, 0x87, 0x30, 0x01, 0x00, 0x00]);
        assert_eq!(target(wait.patched, 0x004D_C54A), VIDEO_CAVE);
        assert_eq!(
            &cave[..8],
            &[0x8B, 0x87, 0x30, 0x01, 0x00, 0x00, 0x85, 0xC0]
        );
        assert_eq!(&cave[8..10], &[0x0F, 0x84]);
        let rel = i32::from_le_bytes(cave[10..14].try_into().unwrap());
        assert_eq!((VIDEO_CAVE + 14).wrapping_add(rel as u32), 0x004D_C542);
        assert_eq!(target(&cave[14..], VIDEO_CAVE + 14), 0x004D_C550);
        // IMediaControl::Run failing marks the stream ended.
        let run = site(0x004D_C79D);
        assert_eq!(
            run.original,
            &[0x33, 0xC9, 0x85, 0xC0, 0x0F, 0x9D, 0xC1, 0x8B, 0xC1, 0xC3]
        );
        let at = target(run.patched, 0x004D_C79D);
        let off = (at - VIDEO_CAVE) as usize;
        // mov ecx,[ecx+slot.renderer]; ...; mov dword [ecx+0x70],1
        assert!(
            cave[off..]
                .windows(6)
                .any(|w| w == [0x8B, 0x89, 0x9C, 0xF6, 0xAB, 0x00])
        );
        assert!(
            cave[off..]
                .windows(7)
                .any(|w| w == [0xC7, 0x41, 0x70, 1, 0, 0, 0])
        );
        // After the timer cave, before the window cave.
        const {
            assert!(VIDEO_CAVE >= TIMER_CAVE + TIMER_CAVE_LEN as u32);
            assert!(VIDEO_CAVE + VIDEO_CAVE_LEN as u32 <= SSE1.window_cave);
        }
        assert!(ALL.contains(&&VIDEO));
    }

    #[test]
    fn the_steady_exposure_set_locks_the_undimmed_course_range() {
        assert_eq!(STEADY_EXPOSURE.name, "steady exposure");
        assert_eq!(STEADY_EXPOSURE.editions, &[SSE1_CLEAN]);
        assert_eq!(steady_exposure_set(SSE1_CLEAN), Some(&STEADY_EXPOSURE));
        assert_eq!(steady_exposure_set(SSE1_PACER), None);
        assert_eq!(steady_exposure_set(MAIN_NODVD), None);
        assert_eq!(STEADY_EXPOSURE.sites.len(), 2);
        let reader = &STEADY_EXPOSURE.sites[0];
        assert_eq!(reader.at, At::Va(0x0050_DA50));
        assert_eq!(reader.original, &[0xA1, 0xC0, 0x0D, 0xA3, 0x00]);
        assert_eq!(reader.patched, &[0x0F, 0x57, 0xC0, 0xC3, 0x90]);
        let upload = &STEADY_EXPOSURE.sites[1];
        assert_eq!(upload.at, At::Va(0x0050_B4EB));
        assert_eq!(upload.original, &[0xD9, 0x80, 0xC0, 0x06, 0x00, 0x00]);
        assert_eq!(upload.patched, &[0xD9, 0x82, 0x20, 0x07, 0x00, 0x00]);
        assert!(STEADY_EXPOSURE.caves.is_empty());
        assert!(ALL.contains(&&STEADY_EXPOSURE));
    }

    #[test]
    fn the_wheel_set_guards_title_input_ffb_and_menu_buttons() {
        assert_eq!(WHEEL.name, "wheel");
        assert_eq!(WHEEL.editions, &[SSE1_CLEAN]);
        assert_eq!(wheel_set(SSE1_CLEAN), Some(&WHEEL));
        assert_eq!(wheel_set(SSE1_PACER), None);
        assert_eq!(wheel_set(MAIN_NODVD), None);
        let site = |va: u32| {
            WHEEL
                .sites
                .iter()
                .find(|s| s.at == At::Va(va))
                .unwrap_or_else(|| panic!("no site at {va:#x}"))
        };
        let ffb = site(0x005C_F1BA);
        assert_eq!(ffb.original, &[0x2B, 0xC5, 0x74, 0x13]);
        assert_eq!(ffb.patched, &[0xEB, 0x15, 0x90, 0x90]);
        let press_any = site(0x0066_EB44);
        assert_eq!(target(press_any.patched, 0x0066_EB44), WHEEL_CAVE);
        let menu = site(0x0066_E070);
        assert_eq!(
            target(menu.patched, 0x0066_E070),
            WHEEL_CAVE + WHEEL_MENU_AT
        );
        let period_create = site(0x0057_9A73);
        assert_eq!(
            period_create.original,
            &[0x8B, 0x41, 0x38, 0xD9, 0x5C, 0x24, 0x24]
        );
        assert_eq!(period_create.patched[0], 0xE8);
        assert_eq!(&period_create.patched[5..], &[0x90, 0x90]);
        assert_eq!(target(period_create.patched, 0x0057_9A73), WHEEL_CAVE + 189);
        for va in [0x0057_9429, 0x0057_9759] {
            let period_update = site(va);
            assert_eq!(
                period_update.original,
                &[0x8B, 0x46, 0x38, 0xD9, 0x5C, 0x24, 0x24]
            );
            assert_eq!(period_update.patched[0], 0xE8);
            assert_eq!(&period_update.patched[5..], &[0x90, 0x90]);
            assert_eq!(target(period_update.patched, va), WHEEL_CAVE + 201);
        }
        let cave = site(WHEEL_CAVE).patched;
        assert_eq!(cave.len(), WHEEL_CAVE_LEN);
        assert_eq!(target(&cave[2..], WHEEL_CAVE + 2), 0x0066_E250);
        assert_eq!(target(&cave[24..], WHEEL_CAVE + 24), 0x0066_EB55);
        assert_eq!(target(&cave[184..189], WHEEL_CAVE + 184), 0x0066_E076);
        assert_eq!(
            &cave[189..201],
            &[
                0x69, 0x41, 0x38, 0xE8, 0x03, 0x00, 0x00, 0xD9, 0x5C, 0x24, 0x28, 0xC3
            ]
        );
        assert_eq!(
            &cave[201..213],
            &[
                0x69, 0x46, 0x38, 0xE8, 0x03, 0x00, 0x00, 0xD9, 0x5C, 0x24, 0x28, 0xC3
            ]
        );
        const {
            assert!(WHEEL_CAVE >= SSE1.key_cave + KEY_CAVE_LEN as u32);
            assert!(WHEEL_CAVE + WHEEL_CAVE_LEN as u32 <= 0x0068_6000);
        }
        assert!(ALL.contains(&&WHEEL));
    }

    #[test]
    fn the_site_table_describes_itself() {
        let rows = patch::describe(&ASPECT_21_SSE1, None).unwrap();
        let table = patch::to_markdown(&rows);
        assert!(
            table.contains("2F7C44") || table.contains("2f7c44"),
            "{table}"
        );
    }

    /// Every set on the real game when `SRR_GAME_DIR` names its folder
    /// (never committed): `SRR_GAME_DIR=... cargo test real_game -- --ignored`.
    #[test]
    #[ignore]
    fn real_game() {
        // The two ratios share their sites, so they are checked apart.
        testing::assert_real_game("SRR_GAME_DIR", &[&PACER, &ASPECT_21_SSE1, &ASPECT_21_MAIN]);
        testing::assert_real_game("SRR_GAME_DIR", &[&ASPECT_32_SSE1, &ASPECT_32_MAIN]);
        // Borderless, wheel, and keys together with the pacer and an aspect set.
        testing::assert_real_game(
            "SRR_GAME_DIR",
            &[
                &PACER,
                &TIMER,
                &VIDEO,
                &WHEEL,
                &STEADY_EXPOSURE,
                &ASPECT_21_SSE1,
                &BORDERLESS_SSE1,
                &KEYS_SSE1,
                &ASPECT_21_MAIN,
                &BORDERLESS_MAIN,
                &KEYS_MAIN,
            ],
        );
    }
}
