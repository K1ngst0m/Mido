# Manual regression checks

Start with the [shared features](FEATURES.md) and the Mido commit pinned in each affected game. Group edits by the player action they change. Record the executable digest, platform, game revision, initial data digest, input and clock, expected result, observed result and evidence location. Keep ROMs, private saves, logs and captures outside public repositories.

## When to run

- Documentation, comments and copy edits require review only.
- During development run the focused check for the affected behavior once the changes are together. Reuse prior evidence until a change touches its inputs, implementation or packaging.
- Run the common release checks once on frozen candidates. Recheck only the failed or invalidated paths after a fix. A detached commit or pin change alone does not invalidate measurements of the same binary.
- Keep builds serial and use one Cargo job. Use an isolated silent audio sink for interactive tests. Collect timing on the final release candidate or to diagnose an actual performance report. Retain isolated long frames in the report without starting another tuning cycle.

## Player actions and required evidence

| Scope | Action | Evidence and failure condition |
|---|---|---|
| Startup | Open the packaged program in an empty profile and over a copy of a prior installation. Repeat from the launcher. | Correct game and profile, one focused window, playable input and a normal exit. Preserve controls, enabled mods, saves and backups across upgrade and rollback. Check Linux and Windows packages separately. |
| Steam Deck | Launch both x64 archive and AppImage from Steam Game Mode, load into play and return to Steam. | Record shortcut ID, process, actual data directory, GPU and output, loaded scene and returned focus. Record physical input separately from tapes. A private compositor cannot establish Game Mode behavior. |
| Support | Trigger a failed setup, an unsupported optional file and an interrupted isolated session. Open the log folder from outside the game. | Setup identifies the input. Desktop failure offers a local report. Interrupted sessions have no successful end marker. Inspect redaction, retention and an unwritable report root. |
| IV and Apocalypse content | Select a validated CIA, cancel a replacement, try the other game's file, remove and reselect. Check launcher slots empty and explicit CLI overrides. | The original choice survives failure. Check the active executable and mounted content, a quest, debit, reward, actual save write and cold reload. Inspect both titles independently. |
| Input | Enter Naraku before Mapper, then visit a mapped floor. Move the mouse in Free and right-drag in Classic. Attack, switch input device, open a menu and change window focus. | Confirm the observed turn and action, release, disabled areas, cursor return and no repeated attacks. Use a focused SDL window. |
| Opening | Start IV with empty data, confirm a name, finish the movie, move and reach the next interaction. | Keep frames and progress on both sides of the reported failure. Record null reads and device/version differences. |
| Audio | Compare SDL output timing against the presented gameplay with both GPU and software rendering. Adjust volume, mute, change volume while muted and resume. | Compare early and late offsets, refills and discarded samples. Check launcher persistence. PCM hashes establish guest consistency only. |
| Logic | Run [regress-pair.py](scripts/regress-pair.py) for IV and Apocalypse, and isolated Redux and Classic replays for Demonica. | Match clock, raw input and initial user trees. Compare progress, PCM, both reference screens, savedata and extdata. For persistence verify an intentional write and a new process reading it. |
| Rendering | Check movie exit, battle entry, moving menus, damage and scene changes. Compare forced hybrid rendering separately from the shipping path. | Match displayed frames and adjacent pictures. Identify differences in brightness and coverage explicitly. |
| Assets | Change locale, install a mod and HD pack, restart, disable and remove. Change a source and cold load a copied profile. | Inspect rendered text, active texture keys and recovery of the original image. A cache hit or successful import alone is inconclusive. |

Use **verified** for an observed outcome, **unconfirmed** for a report that did not reproduce, and **blocked** for a missing environment or prerequisite. Document the affected path and cause before calling an issue fixed. Keep crash, save and mount risks open until resolved.

## 2026-12-27 integration review

The [feature snapshot](FEATURES.md#snapshot) identifies the source revisions. Each entry distinguishes the original symptom from what was reproduced locally. Checks ran on private save copies with isolated audio output.

| Report | Observed result | Remaining risk |
|---|---|---|
| [Masakado #10](https://github.com/K1ngst0m/Masakado/issues/10) | The US update changed the executable digest from `1f98884f` to `30c2fde6`. With 18 DLC contents the White Samurai delivery and equipment survived a save and cold load. In Dagda, 32 contents were available and a new process showed Light Grimoire × 1 after the quest. Both saved trees matched their respective references. | The launcher argument checks covered empty slots, explicit files, missing or wrong-title files and conflicting options. A failed selection preserved the prior profile. The graphical launcher mounted the same update and content counts on Play. Older US revisions and other regions require their own executable and content checks. |
| [Masakado #25](https://github.com/K1ngst0m/Masakado/issues/25) | Before Mapper unlock the game publishes an Actions strip while the camera is usable. Free look now recognizes the live controls. A focused SDL window under Gamescope accepted pointer motion and attack in Free, and right-drag, release and attack in Classic. | Desktop input was injected through X11. Native Wayland and physical device handoffs remain separate checks. |
| [Masakado #22](https://github.com/K1ngst0m/Masakado/issues/22) | Steam Game Mode on Galileo launched both x64 archives and both AppImages. After a controlled interruption of each extracted game at its first tick, its AppImage selected a separate Vulkan device, passed startup and closed normally. In fresh sessions a virtual Linux controller operated the live AppImages through Load to Naraku and the Apocalypse field. Both games returned focus to Steam and preserved the saves. | We verified recovery by interrupting a test process. The original uncontrolled crash did not reproduce. The controller check covers Linux events through SDL and the game, excluding mechanical buttons and wireless transport. |
| [Masakado #27](https://github.com/K1ngst0m/Masakado/issues/27) | A blank Linux profile accepted Flynn, completed the opening movie and reached movement and dialogue. The separate Vulkan device reached the same Actions state at tick 14500. Guest traces matched, and six corresponding pictures differed by at most one channel step. A guest read at address zero on tick 6011 also occurs in the earlier build. It did not terminate this run. | The reported device and OS combination was unavailable. The cause of the crash is unconfirmed. |
| [Dagda #5](https://github.com/K1ngst0m/Dagda/issues/5) | Software rendering at 1× on a restricted host took longer than the supplied sound lasted. Matching periods now extend short blocks on slow frames. A second guard supplies missing callback samples on demand. The same route went from 180 refills and 1,600 discarded sample frames to zero of each. | The fallback can repeat or fade a sound. It cannot make an overloaded CPU render at full speed. Hardware output latency on the reporter’s device is unconfirmed. |

### How to interpret the audio check

The Linux run used two logical CPUs and a private Gamescope session. An isolated SDL disk device at 44.1 kHz wrote to a pipe. Only the output envelope and timestamps were retained. The 886-frame callback took about 20.1 ms. A shorter trial was excluded because the SDL disk driver truncates its sleep to integer milliseconds and consumed audio too quickly.

The three Vulkan windows had peak envelope correlations of 0.998, 0.990 and 0.996 with estimated offsets of 26, 66 and 52 ms relative to presentation timestamps. There was one refill and no discarded samples. The original software run lost correlation in the last two windows (below 0.45). With recovery enabled, software correlations were 0.996, 0.978 and 0.988 with offsets of 56, 70 and 32 ms. The playback device received 295,911 extra stereo frames through the shortfall callback with zero short callbacks. The game produced the same audio trace and save tree. There were 656 late picture skips in 1,750 ticks. The measurements cover output timing at SDL, excluding scanout and physical speakers.

The 38-second recording linked in Dagda #5 contained 55 quiet spans of 40–150 ms in the 21–36 s dialogue interval (median 80 ms). Counting blocks below −60 dBFS on the isolated test route gave 107 such spans in the original software output, two with the fix and two with Vulkan. The recording uses 10 ms windows, the sink typically about 23 ms. Quiet passages can be intentional. Only the two software runs used the same inputs and playback conditions.

A second live Vulkan session measured 8.41 ms per tick while holding Left Shift, then 16.69 and 16.89 ms per tick after release. These intervals use capture file timestamps and include capture cost. The run logged no audio refills or dropped samples. The playback guard leaves fast-forward and the guest PCM generator unchanged.

### Graphical launcher

RecompLauncher ran offline on X11 with a separate library for each game. Both IV games started from the required file alone, then with the optional content, a mod, a texture pack and the payout example. A conflicting mod update preserved the installed generation. In Big Picture the in-game menu changed mute and disabled a package. The launcher read the new setting after exit and retained an unrelated future key and a remapped confirm key. Safe mode and normal relaunch used the same profile. Restoring a backup repaired deliberately changed copies of savedata and extdata, with all five IV and six Apocalypse files matching the originals.

Demonica exposed the 23 settings in its packaged manifest. The launcher applied mute, HD text and a non-default reward setting. Big Picture opened at 1440 × 900 and desktop returned to 1200 × 720 with the saved auto policy unchanged. The second launch reused the HD text cache. Selecting the DS input and switching to Classic produced the Classic campaign marker and left all 23 files in the copied Redux tree intact.

### Correctness and compatibility

- The IV and Apocalypse console fixtures matched their individual references for guest progress, key pictures, audio and save data. Redux and Classic were compared independently for guest execution, both LCDs, audio and saves.
- Redux wrote slot 08 on a copy of clear data and returned to the Command Room in a new process. Classic wrote slot 01 and cold-loaded Horologium B9F with Tadano, Susano-o, Vishnu and Kartikeya. Each write changed only the selected slot. Both full trees matched their own saved references and stayed unchanged during reload.
- At Apocalypse tick 1700 the candidate forced hybrid picture matched the preceding performance build byte for byte. The older reference and the current ordinary desktop path differed by 0.00013 channel steps on average. Forcing the hybrid path on this same candidate changed the mean absolute channel value by 0.499 steps (maximum 25). The signed shifts in R, G and B were −0.019, −0.009 and −0.070 steps. The difference was concentrated on the ordinary field frames at 1698, 1700 and 1702. The intervening interpolated frames differed by less than 0.001 steps on average. This is a local rendering difference across paths, with no appreciable global brightness shift. The precise shader operation remains undetermined.
- The local support checks covered redaction and retention. A panic can record a backtrace. A native abort may leave only the last completed stage.

### Package and profile checks

The Linux x64 archive and Windows x64 ZIP for each game were extracted into clean folders. For each campaign, the released build loaded a copied save, the candidate reopened that profile, and the released build loaded it again. The data path included spaces and non-ASCII characters. The IV games used their own inputs and clocks. Redux and Classic used separate profiles and their own campaign flags. A returning user can keep the data folder when replacing the program.

| Route | Starting version | Files compared in the copy | Recovery checkpoint |
|---|---|---:|---|
| Masakado | v0.3.1 | 5 | Naraku after Load |
| Dagda | v0.4.0 | 6 | Field after Load |
| Demonica Redux | v0.1.1-preview | 13 | Field after Load |
| Demonica Classic | v0.1.1-preview | 24 | Classic profile with the DS input |

The Linux IV installs also carried the payout example and a subset of existing texture packs across both switches. Masakado selected 18 files with 17 indexed keys and 16 decodes. Dagda selected 38 keys and decoded 26. The mod and texture libraries stayed byte-identical. At Dagda tick 950 the text and stat edges on the Chinese Load screen differed between builds. The selected slot, shown values and destination agreed. Pictures at ticks 350 and 1740 matched exactly. The Windows control without the pack and locale overrides matched at tick 1740.

All four Windows rollback routes matched the archived version’s corresponding pictures and preserved the four user trees. Starting Masakado directly with game, update and DLC arguments reported the update digest as the active code with 18 DLC contents. Dagda reported 32 in its Windows session log. The Masakado opening through tick 14500 matched the Linux trace, including the guest address-zero read and subsequent Actions state.

Linux support includes the two IV Game Mode launches described above. Windows evidence uses the packaged x64 PE executables under Proton 10 with Vulkan and private data. Native Windows, the reporter's Ally running Anatase Linux, and live online accounts were outside this run. No tag, release asset or tracker status was changed by these checks.

### Timing baseline

The earlier cold-cache Galileo captures with the same guest and GPU scheduling code measured these presentation intervals at 1280 × 800. Each route used one pass. The subsequent audio guard runs only when the guest draws in software. These numbers describe the recorded Vulkan builds and are not a fresh benchmark of the release archives.

| Route | P95 ms | P99 ms | Skips | Refills |
|---|---:|---:|---:|---:|
| Masakado | 17.07 | 18.08 | 0 | 0 |
| Dagda | 17.05 | 18.18 | 0 | 0 |
| Redux | 16.98 | 17.15 | 0 | 0 |
| Classic | 17.03 | 17.30 | 0 | 0 |

Occasional long intervals remain. The maximum per route was 33.40, 23.36, 33.75 and 40.77 ms respectively. Averages and percentiles do not rule out individual stalls.

## 2026-12-28 diagnostic reports

The three frontends use [Mido 5bfa7a5](https://github.com/K1ngst0m/Mido/commit/5bfa7a5cf1e4c1ebadc9b95b845dbf9e4eeadbc5). The Linux tests used local x64 release packages in an isolated RecompLauncher library. The public catalog and previously published binaries were outside this check.

- Enabled **Create a setup diagnostic ZIP** during Easy Setup. Each game wrote a setup archive and exposed **Open Diagnostic Reports**. The separate **Launch → Diagnostics** setting started off. Play with it on produced a new report. Switching it off and playing again left the archive set unchanged. The tests covered Redux and Classic separately and verified the copied save trees. A local handler recorded folder requests without opening a file manager.
- Masakado recorded the update and 18 DLC contents. A selected pack with HD textures off showed one installed pack and zero active keys. Enabling textures produced active keys. Dagda recorded 32 DLC contents and active texture keys. A key count alone does not establish that a specific dialogue draw used a replacement.
- Each missing game input produced a readable failure archive. Reports contained only `session.txt` and `diagnostics.json`. The tested reports excluded the fixture paths, personal test filenames and launcher token. After a forced termination of Masakado, the last completed ZIP remained readable. Its next interactive launch located the interrupted report with diagnostics disabled.
- With `--diagnose` enabled, the paired console baselines matched for Masakado (5,250 ticks) and Dagda (5,100). Redux (2,170) and Classic (3,020) matched the independent clear-data traces, PCM digests and user trees. The silent audio backend allows checks of generated samples and queue state only.
- The engine suite passed 77 tests. The game suites passed 303 in Masakado, 321 in Dagda and 241 in Demonica. Dagda's three opt-in language and timed-save desktop tests were skipped.
- The Masakado x64 Windows executable ran under Proton 10 with a private launcher data directory. Its ZIP reported the mounted update and 18 DLC contents and excluded the tested paths. This check used the launcher environment variable directly. Native Windows and the Windows launcher UI were outside this test.

### Published packages

[Masakado v0.3.2](https://github.com/K1ngst0m/Masakado/releases/tag/v0.3.2), [Dagda v0.4.1](https://github.com/K1ngst0m/Dagda/releases/tag/v0.4.1) and [Demonica v0.1.3-preview](https://github.com/K1ngst0m/Demonica/releases/tag/v0.1.3-preview) pin the same engine commit. Only the package versions changed after the diagnostic replay checks.

The final Linux x64 archives passed the isolated RecompLauncher setup and play checks with diagnostics enabled and disabled. Each AppImage contained the same game executable as the corresponding archive. All three packaged Windows x64 executables produced diagnostic ZIPs under Proton 10 with the launcher data path supplied directly. All nine packaged manifests passed schema and launch-target checks. After publication, the nine public downloads and nine checksum files matched the local files byte for byte.
