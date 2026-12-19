# Contributing findings back

Drafts of what this launcher found that the wider community could use
(SDK `docs/playbooks/contribute-back.md`). **The owner reviews and posts;
agents only draft.** Nothing here has been posted. Post a draft only after
the owner approves it by number, then record the link and date in its
status. Before posting a PCGamingWiki draft, check the live page again,
fill in `{{Refcheck|user=…}}`, and check each hex edit on a copy of the
exact executable named (same SHA-256). Never attach game files.

Copied from the SDK's `docs/CONTRIBUTIONS.md` (prepared 2026-11-02), with
this repository's updates noted.

| # | Finding | Target | Status |
| --- | --- | --- | --- |
| R1 | stuken's SegaRallyRevoStutterFix fixes the 16/17 ms jitter and the Championship stage-2 stutter | PCGW *Sega Rally Revo*, Frame rate | **ready** |
| R2 | ultra-wide aspect-table offsets for the clean `SEGA Rally_SSE1.exe` v4.0.6.0 | PCGW Ultra-widescreen | needs verification (no 21:9 screen tested) |
| R3 | Sega Rally Revo under Wine: saved-game layout, Wine desktop on multi-monitor hosts, slow logo videos, DXVK on hybrid GPUs | PCGW Linux note | **ready**, with the update below |
| R4 | disable automatic 3D scene dimming (histogram auto-exposure) in clean `SEGA Rally_SSE1.exe` v4.0.6.0 | PCGW *Sega Rally Revo*, Video | **ready** (verified headless in game, 2026-12-11); not posted |
| R5 | unmute DirectInput wheel force feedback, convert `Sine` rumble periods from ms to µs, populate wheel D-pad/face menu buttons, and fix Press Any Button crash with unconfigured DirectInput devices in clean `SEGA Rally_SSE1.exe` v4.0.6.0 | PCGW *Sega Rally Revo*, Input | draft, pending real-wheel confirmation (issue #11) |
| U1 | ask stuken to add a licence to SegaRallyRevoStutterFix | upstream issue | draft, owner to decide |

## Ready drafts

### R1 — Sega Rally Revo: name the stutter fix

Page: <https://www.pcgamingwiki.com/wiki/Sega_Rally_Revo>. The current
"Enable high frame rate" fixbox names no tool, and the only community
workaround elsewhere is a 0.96 Cheat Engine speedhack. Draft:

```wikitext
{{Fixbox|description=Use SegaRallyRevoStutterFix|ref=<ref>{{Refcheck|user=OWNER|date=2026-11-02|comment=Applied to SEGA Rally_SSE1.exe v4.0.6.0; result matches the fix's reference hash; races driven on Wine 11.20 + DXVK.}}</ref>|fix=
{{ii}} Fixes the frame drop/duplicate every ~26 frames (the race clock advances in whole milliseconds, 16/17 ms) and the extra stutter from stage 2 of Championship (a second pacer thread).
{{ii}} Only for the clean {{file|SEGA Rally_SSE1.exe}} (3,727,360 bytes, MD5 <code>4e71704338c6d7f3ef57ea81fe5b015d</code>); launch the game through that file afterwards.
# Download [https://github.com/stuken/SegaRallyRevoStutterFix SegaRallyRevoStutterFix] and follow its instructions.
}}
```

Notes: this is stuken's work. Our part is confirming that it applies to the
widely mirrored v4.0.6.0 SSE1 build (SHA-256
`22655a54bad6932239ade58325703bd4b5a2020376737748026443fa5aadf76e`) and
reproduces the reference result
(`4c08c1deae28a329b6588138198556ac8eaded8444d0eb94a1fe2f1ad08f2520`). In-race
frame pacing was not measured; the owner's race recording is the
gameplay evidence. Also mention, as `{{ii}}` or in the note, that DXVK's
`d3d9.maxFrameRate = 60` is the usual extra guard under Linux.
Martijnsx/Sega-Rally-Revo-Frame-Pacing-Fix targets a different build
(3,700,786 bytes) and should not be suggested for this one.

### R3 — Sega Rally Revo under Wine (PCGW Linux note)

The retail AppDB entry is rated Garbage (Wine 3.0.3). Our verified runs
used DXVK, so they are not AppDB material. A plain-Wine retest (no DXVK) is
needed for an AppDB report. Text for a PCGW Linux note (do not mention the
copy's origin, and describe the disc check only in general terms):

> Wine 11.20 (WoW64) + DXVK 3.1.1 d3d9: plays (races driven with an XInput
> pad). Needed:
> - the June 2010 DirectX runtime pieces `winetricks d3dx9 directplay`
>   (a main-menu access violation otherwise);
> - `Documents\SEGA Rally\Saved Games\config.ini` written by hand, because
>   the .NET `SEGARallyLauncher.exe` is unreliable under Wine;
> - the saved-game layout `Saved Games\SEGA Rally.dat` and
>   `Public Documents\SEGA Rally\Shared Data\Rank Table\SR_RANKTABLES.DAT`,
>   or the main menu crashes;
> - on multi-monitor hosts with a high-refresh monitor, a Wine virtual
>   desktop, because the game ignores `RunWindowed=1` and its exclusive
>   mode change fails.
>
> The startup logo videos (`Bootup/video/Rally/*.wmv`) take very long under
> Wine's GStreamer path, and renaming them skips them. On hybrid
> laptops/desktops DXVK may pick the iGPU and show black frames, so force
> the discrete GPU's Vulkan ICD.

Caveat: the saved-game crash may be specific to installs that never ran
the original installer/launcher. Phrase it as "if …".

**Update (2026-11-02, this repository):** the d3dx9/directplay bullet is
doubtful. The owner's first AppImage run and the recorded race used a fresh
prefix without winetricks and reached a race, so with Wine 11.20 the
built-in DLLs sufficed; the crash may have been the missing saved-game
layout. Drop that bullet, or phrase it as "if the main menu still crashes
after creating the saved-game files, install d3dx9 (winetricks)".

### R4: Sega Rally Revo: disable automatic scene dimming

Page: <https://www.pcgamingwiki.com/wiki/Sega_Rally_Revo>, Video section. On bright courses such as Tropical, the game's 8-bin Direct3D 9 occlusion-query luminance histogram (`PpeSegaRally`, `0x509F70..0x50DA80`) feeds a two-preset hysteresis controller (`0x59A5A0`) that darkens the 3D lighting, LUT row, and exposure whenever bright sky or white clouds push scene luminance past `0.30`, stepping at `1/30` per rendered frame while the 2D HUD stays at full brightness. Draft:

```wikitext
{{Fixbox|description=Disable automatic scene dimming (auto-exposure)|ref=<ref>{{Refcheck|user=OWNER|date=2026-12-11|comment=Verified on Tropical 1 with clean SEGA Rally_SSE1.exe v4.0.6.0 under Wine 11.21 + DXVK 3.2.}}</ref>|fix=
{{ii}} Keeps each course's un-dimmed 3D brightness instead of darkening the track and sky when bright clouds or water glare fill the view.
{{ii}} Only for the clean {{file|SEGA Rally_SSE1.exe}} v4.0.6.0 (3,727,360 bytes, SHA-256 <code>22655a54bad6932239ade58325703bd4b5a2020376737748026443fa5aadf76e</code>).
# Back up {{file|SEGA Rally_SSE1.exe}} and open it in a hex editor.
# At file offset '''10DA50''' (VA <code>0x0050DA50</code>), replace <code>A1 C0 0D A3 00</code> with <code>0F 57 C0 C3 90</code>.
# At file offset '''10B4EB''' (VA <code>0x0050B4EB</code>), replace <code>D9 80 C0 06 00 00</code> with <code>D9 82 20 07 00 00</code>.
}}
```

Notes: `0x0050DA50` (`PpeSegaRally::GetSceneLuminance`, the sole reader of `[PpeSegaRally+0x740]` at `0x00A2FEC0`) is called every frame by `0x59A5A0` to blend between a course's un-dimmed preset (`[ov+0x2C]`) and darkened glare preset (`[ov+0x30]`); returning `0.0f` (`xorps xmm0, xmm0; ret; nop`) keeps `0x967598` and `0x96759C` at `0.0` (100% un-dimmed preset) from frame 1 onward. `0x0050B4EB` (`fld dword ptr [eax+0x6c0]` -> `fld dword ptr [edx+0x720]`) locks `PpeSegaRally`'s direct range-smoothing upload to `[edx+0x720]` as well.

## After verification

### R2 — Sega Rally Revo ultra-wide, clean SSE1 build

PCGW sends ultra-wide players to Widescreen Fixer, and WSGF's method
searches `39 8E E3 3F`. For `SEGA Rally_SSE1.exe` v4.0.6.0 (SHA-256
`22655a54…a5aadf76e`), the two 16:9 slots are at file offsets **2F7C44**
and **2FADA8** (each `39 8E E3 3F`, flanked by 4:3 `AB AA AA 3F` and 16:10
`CD CC CC 3F`). Replace both with the target ratio: 21:9 (64/27 =
2560x1080) `26 B4 17 40`; 3440x1440 `8E E3 18 40`; 32:9 `39 8E 63 40`.
Needed: a 21:9 test. The reference host is 16:9 and the ultra-wide path
was only unit-tested. Do not post offsets for `SEGA Rally.exe` from our
copy: it is a NoDVD build.

The offsets above are now also this launcher's `patches::ASPECT_21_SSE1` /
`ASPECT_32_SSE1` tables (and `ASPECT_*_MAIN` for the NoDVD build, which is
never posted); `patch::describe` prints them.

### R5: Sega Rally Revo: DirectInput wheel force feedback, menu controls, and title-screen crash fix

Page: <https://www.pcgamingwiki.com/wiki/Sega_Rally_Revo>, Input section. In the clean `SEGA Rally_SSE1.exe` v4.0.6.0 (`22655a54bad6932239ade58325703bd4b5a2020376737748026443fa5aadf76e`), four DirectInput engine defects affect wheels and controllers:

1. **Hidden profile FFB multiplier (`0x005CF1B0`)**: the race force-feedback loop (`0x005CF170..0x005CF55E`) scales both Sine (`0x005CF2EB`) and ConstantForce (`0x005CF4F7`) magnitudes by `ds:0xB41B78[player]` (`0 -> 1.0f`, `1 -> 0.6f`, `2 -> 0.0f`). Because Sega removed the console `Options -> Controller` page from the PC port, a save profile holding `2` silently mutes wheel force feedback to `0.0f` even when `config.ini` enables feedback. Replacing `2B C5 74 13` at file offset **1CF1BA** (`VA 0x005CF1BA`) with `EB 15 90 90` loads `1.0f` whenever `config.ini` has force feedback enabled.
2. **Press Any Button crash on unconfigured DirectInput device (`0x0066EB44`)**: pressing a keyboard key at the title screen while any DirectInput controller whose GUID does not match `config.ini`'s `[GameController] Mapping` is connected causes `0x0066E250` to return `-1`, crashing at `0x0066EC20`. `patches::WHEEL` hooks `0x0066EB44` into `.text` cave `0x00685420` so a `-1` result leaves the pressed keyboard slot active.
3. **Wheel menu navigation and selection (`0x0066E070`)**: `0x0066DF20` leaves Menu Up/Down (`0x00724A5C`/`0x00724A64`) unbound (`0x3E7`) and puts Menu Confirm (`0x00724A78`, slot 52) and Menu Back (`0x00724A98`, slot 60) on the throttle/brake half-axes instead of face buttons. `patches::WHEEL` hooks `0x0066E070` into `0x00685440` to bind Menu Up/Down/Left/Right to DirectInput POV `14..17`, Menu Confirm to `Handbrake` (`ds:0x785B12`), Menu Back to `ToggleDriverName` (`ds:0x785B1C`), Menu X/Y to `LookBack`/`CameraChange`, and Tab Left/Right to `GearDownshift`/`GearUpshift`.
4. **Periodic `Sine` vibration period in milliseconds instead of microseconds (`0x00579A73`, `0x00579759`, `0x00579429`)**: the road and gravel rumble effects pass periods `30..160` in milliseconds, and `CreateEffect` (`0x179A73`) plus both `SetParameters` paths (`0x179759`, `0x179429`) copy `[reg+0x38]` directly into `DIPERIODIC.dwPeriod` without multiplying by `1000` (`DI_MILLISECONDS`), producing `30..160` microsecond periods (6.25 to 33.3 kHz). `patches::WHEEL` calls helpers at `0x006854DD` and `0x006854E9` (`imul eax, [reg+0x38], 1000`) so the wheel receives `30,000..160,000` microseconds (6.25 to 33.3 Hz). (Note: the game also creates `ConstantForce` and `Sine` with `DIEFFECT.dwDuration = 0`, which `rea_dinput.dll` `v0.17.1` maps to `INFINITE`.)

Needed before posting to PCGamingWiki: confirmation on a physical DirectInput wheel (issue #11).

## Upstream

### U1 — stuken/SegaRallyRevoStutterFix: a licence

The repository has no licence file, and this launcher reimplements the fix
with the same cave machine code. Draft issue (owner to decide whether to
post it, or to replace the caves with independently written code):

> **Title:** Licence for the stutter fix?
>
> Thanks for SegaRallyRevoStutterFix: it fixed both stutter bugs on the
> v4.0.6.0 SSE1 build for us. The Sega Rally Revo launcher
> (github.com/akitaonrails/rea-sega-rally-revo) applies the same fix to a
> private copy of the player's game (it reproduces your reference SHA-256
> `4c08c1de…f1ad08f2520`), and credits you. The repository has no licence
> yet; would you add one (MIT, for example) so others can reuse the patch
> bytes with clear terms? If you'd rather we didn't ship them, say so and
> we will change course.
