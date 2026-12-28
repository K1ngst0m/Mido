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

The [feature snapshot](FEATURES.md#snapshot) identifies the source revisions. These results describe development builds on Linux. The final Demonica menu spacing fix was checked separately. No release decision is implied by a passing route.

| Report | Observed result | Remaining risk |
|---|---|---|
| [Masakado #10](https://github.com/K1ngst0m/Masakado/issues/10) | The US update changed the executable digest from `1f98884f` to `30c2fde6`. With 18 DLC contents the White Samurai delivery and equipment survived a save and cold load. In Dagda, 32 contents were available and a new process showed Light Grimoire × 1 after the quest. Both saved trees matched their respective references. | The launcher argument checks covered empty slots, explicit files, missing or wrong-title files and conflicting options. A failed selection preserved the prior profile. The complete graphical launcher and installed upgrade paths remain unverified. |
| [Masakado #25](https://github.com/K1ngst0m/Masakado/issues/25) | Before Mapper unlock the game publishes an Actions strip while the camera is usable. Free look now recognizes the live controls. A focused SDL window under Gamescope accepted pointer motion and attack in Free, and right-drag, release and attack in Classic. | Desktop input was injected through X11. Native Wayland and physical device handoffs remain separate checks. |
| [Masakado #22](https://github.com/K1ngst0m/Masakado/issues/22) | Steam Game Mode on Galileo opened the x64 uruntime AppImage and extracted archive for each IV game. Both packages reached Naraku in IV and the 3D scene in Apocalypse at 1280 × 800 over shared Vulkan. All four returned focus to Steam. | The reported crash did not reproduce. The shortcuts used isolated profiles and recorded input. Physical controls and audible output remain unverified. |
| [Masakado #27](https://github.com/K1ngst0m/Masakado/issues/27) | A blank Linux profile accepted Flynn, completed the opening movie and reached movement and dialogue. A guest read at address zero on tick 6011 also occurs in the earlier build. It did not terminate this run. | The reported device and OS combination was unavailable. The cause of the crash is unconfirmed. |
| [Dagda #5](https://github.com/K1ngst0m/Dagda/issues/5) | **Open.** With Vulkan unavailable and software rendering at 1×, audio repeatedly ran out. In the last two sections guest work alone averaged 31 and 37 ms per tick on the restricted host. A longer queue would only postpone the failure. | This is a throttled reproduction of starvation. A fixed playback delay on the reporter's system remains unconfirmed. |

### How to interpret the audio check

The Linux run used two logical CPUs and a private Gamescope session. An isolated SDL disk device at 44.1 kHz wrote to a pipe. Only the output envelope and timestamps were retained. The 886-frame callback took about 20.1 ms. A shorter trial was excluded because the SDL disk driver truncates its sleep to integer milliseconds and consumed audio too quickly.

The three Vulkan windows had peak envelope correlations of 0.998, 0.990 and 0.996 with estimated offsets of 26, 66 and 52 ms relative to presentation timestamps. There was one refill and no discarded samples. The software run had 180 refills and discarded 1,600 sample frames. Correlation fell below 0.45 in the later windows, so no reliable lag estimate is available there. This check does not measure physical speaker latency, scanout or fast-forward recovery. Reports show the requested renderer first. An SDL upload can follow an unsuccessful shared Vulkan request. Check the effective drawing backend in the runtime log.

### Correctness and release gaps

- The IV and Apocalypse console fixtures matched their individual references for guest progress, key pictures, audio and save data. Redux and Classic were compared independently for guest execution, both LCDs, audio and saves.
- Redux wrote slot 08 on a copy of clear data and returned to the Command Room in a new process. Classic wrote slot 01 and cold-loaded Horologium B9F with Tadano, Susano-o, Vishnu and Kartikeya. Each write changed only the selected slot. Both full trees matched their own saved references and stayed unchanged during reload.
- The prior forced hybrid comparison at Apocalypse tick 1700 differed in 290,521 pixels with a maximum channel delta of 25. Switching between forced and ordinary rendering on the current paced captures changed 416 pixels with a maximum delta of 8. The two comparisons use different playback conditions. The original brightness difference remains unexplained.
- The local support checks covered redaction and retention. A panic can record a backtrace. A native abort may leave only the last completed stage.
- Windows packages, installed upgrades and rollback, the graphical launcher, physical controller switching and the complete language/mod/HD pack lifecycle still need release candidate coverage. Do not close unconfirmed crash reports based on these checks.
