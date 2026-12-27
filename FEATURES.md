# Reusing Mido across the three ports

Search by feature before writing a new implementation. Check both the [engine entry points](src/lib.rs) and the game's `engine/` gitlink. Follow the adapter to the runtime condition that enables it. The [next steps](#next-steps) cover incomplete integrations. The [extraction candidates](#code-still-in-the-games) cover code that lives in multiple games.

## Snapshot

Public main branches reviewed on 2026-12-27 against [Mido bb90ce1](https://github.com/K1ngst0m/Mido/commit/bb90ce1af16d963cae9291ae89890fe1dbd9a598). The game links freeze the audited code. The Mido links follow this guide. Release tags can pin different versions.

| Game at review | Mido pin | Release tag and its Mido pin at review |
|---|---|---|
| [Dagda](https://github.com/K1ngst0m/Dagda/tree/2aee4246e5f8444a6096f89097cae239844e7548) | `bb90ce1` | [v0.4.0](https://github.com/K1ngst0m/Dagda/tree/v0.4.0) · `22acf95` |
| [Masakado](https://github.com/K1ngst0m/Masakado/tree/29f38cacd10dc5072b76f95925c625ac35e7b96d) | `bb90ce1` | [v0.3.1](https://github.com/K1ngst0m/Masakado/tree/v0.3.1) · `d020a85` |
| [Demonica](https://github.com/K1ngst0m/Demonica/tree/c68505908e8a7f6893e9cada8c193503aafcecfa) | `721009a` | [v0.1.1-preview](https://github.com/K1ngst0m/Demonica/tree/v0.1.1-preview) · `721009a` |

**Used** means a production path reaches the shared implementation, sometimes behind a setting or hardware check. **Part** means only the named subset is shared. **Local** means a distinct game implementation. **Open** means the pin has an entry point with no matching call found and a plausible use worth checking. **Pin** means that version lacks the capability. **Specific** means the format, platform or design has no established need here. **Tool** indicates test or developer support. These are source findings. A call site alone establishes neither performance nor a shipped default.

## Next steps

1. **Close the version gap safely.** Demonica's [older pin](https://github.com/K1ngst0m/Mido/compare/721009a...bb90ce1) predates viewport scissoring and the Linux target check. Run adjacent-draw tests and compare clipped lists, HUD edges and transitions at multiple scales in both campaigns before an upgrade. No Demonica clipping defect was established by this review. In [the packager][sj-package], a 64-byte little-endian ELF64 header with `e_type=3` and `e_machine=183` or `0` reached the copy step under the x64 name. [Mido's x64 target check](scripts/linux_package.py) rejected both and accepted `62`. Keep tar ownership normalization. ARM64 support needs its own build and hardware checks.
2. **Measure the missing parts of frame pacing.** [Demonica][sj-desktop] calls `configure` and discards the returned `Cadence`. The presenter sleeps against `STEP`. Compare [Dagda][da-desktop] and [Masakado][ma-pacing] for phase sampling, reserve recovery and late frames. Try each change on fixed inputs with SDL and hardware audio. Preserve one input poll per tick, guest clocks, movie cadence and separate LCD samples. Track P95/P99, underruns, PCM and save equality. `prefer_ramp` alone needs the newer pin.
3. **Test the installed texture path.** [Demonica's library][sj-packs] opts into prewarm, but [mount composition][sj-art] skips the history used by [Dagda][da-textures] and [Masakado][ma-mods]. A cold eligible material may decode synchronously on first access. Compare `anticipate` before wrapping the final pack in `Arc`. Partition history by active pack and mount, including F7/F8 switches. Measure `stage_replacements` separately in Masakado and Demonica. Keep the [generated HD cache][sj-cache] independent.
4. **Fix measurement coverage before claiming wins.** Demonica bypasses its managed library on replay. Explicit `--textures` uses `Pack::open` with default rules. Reproduce the actual `Entry` rules on an isolated copy and verify `counts_in` for the user directory. A combined decode count can include DS art and font pages. Compare cold first use and warmed playback at the same frame. The paired replay and benchmark tools need a campaign-aware driver for Demonica.
5. **Test GPU composition and effects separately.** Start with the top screen on a branch. [Demonica's compositor][sj-main] requests the bottom screen between ticks and [field motion][sj-field] reads its pixels. Check presenter output without forcing capture readback. In Masakado, warming a pipeline in [IV startup][ma-engine] does not supply the layer map used by [Dagda][da-main]. Offer filters only after checking protected HUD, subtitles, movie bypass and frame budget.

## Runtime and display

| Feature and Mido entry point | Dagda | Masakado | Demonica | Boundary |
|---|---|---|---|---|
| [AOT](vendor/zakuro-aot), [ABI](vendor/recomp-abi) and [CPU](vendor/zakuro-cpu) | Used | Used | Used | Compile and execute guest code. Keep revision checks, override sites and calling conventions in each game. |
| [AOT image I/O](vendor/zakuro-aot/src/runtime.rs) · `AotImage::write_to`, `LoadedAot::read_streaming` | Open | Open | Open | All three currently compile the title at startup. Serialization exists. A safe, compatible persistent cache would require more work. |
| [System](vendor/zakuro-core), [common types](vendor/zakuro-common) and [filesystem](vendor/zakuro-fs) | Used | Used | Used | Boot, input, services, audio, archives and layered files. Games select content, DLC and data roots. |
| [GPU](vendor/zakuro-gpu) rendering, scale and interpolation | Used | Used | Used | [Device controls](vendor/zakuro-gpu/src/lib.rs) and [draw matching](vendor/zakuro-gpu/src/interpolation.rs). Keep HUD exclusions and scene detection local. |
| [Vulkan pipeline cache](vendor/zakuro-gpu/src/raster/hardware.rs) and [vertex warm-up](vendor/zakuro-gpu/src/raster/hardware/warm.rs) | Used | Used | Used | [Hardware startup](vendor/zakuro-core/src/loader.rs) activates this path with caching available. Keep title, device and driver compatibility. The vertex cache stores translation inputs. |
| [Scissor and viewport](vendor/zakuro-gpu/src/raster.rs) · [registers](vendor/zakuro-gpu/src/registers.rs) | Used | Used | Pin | Includes the last pixel and distinguishes adjacent draws. |
| [SDL startup and recovery](src/presenter.rs) · `run_with_software` | Used | Used | Used | Each main enters the renderer fallback sequence. Games decide which features need hardware. |
| [Window composition](src/presenter.rs) · `FrameTexture`, `surface`, `target` | Used | Used | Used | Shared SDL/Vulkan target and lifetime. Keep drawable layout and pointer transforms paired. |
| [Playback](src/pacing.rs) · audio, drift, present timing | Used | Used | Used | Games supply fast-forward rate, reserves and suspend policy. |
| [Cadence](src/pacing.rs) · `sampling`, `request_sample`, `recover` | Used | Used | Part | Demonica uses display setup and a fixed deadline. The other ports consume the scheduler. |
| [Deck and ARM ramp defaults](src/pacing.rs) · `prefer_ramp` | Used | Used | Pin | Demonica already uses `steam_deck` for other decisions. Ramp eligibility and fullscreen are independent. |
| [Direct transfers](vendor/zakuro-gpu/src/lib.rs) · `compose_transfers` | Used | Used | Open | Separate this opt-in from shared SDL presentation and interpolation. |
| [Anisotropic sampling](vendor/zakuro-gpu/src/lib.rs) · `enable_anisotropy` | Used | Used | Open | Check eligible dungeon surfaces, sprite edges and handheld cost before enabling. |
| [Display layers](vendor/zakuro-gpu/src/lib.rs) · `prewarm_display_layers`, `display_layers` | Used | Part | Open | Only Dagda exposes the layer controls in its launcher manifest. Mask ownership depends on each renderer. |
| [Movie readback](vendor/zakuro-gpu/src/lib.rs) · `movie_playback` | Used | Specific | Specific | [Dagda's film detector][da-film] controls the transfer. Verify a decoder path before porting it. |
| [Camera rig](src/camera.rs) and [relative mouse capture](src/camera/mouse.rs) | Used | Used | Specific | The IV games share orbit and focus handling. Grid turns in Strange Journey have different semantics. |
| [Sprite placement](src/sprites.rs) · `fit`, `scale_about` | Used | Used | Specific | IV-family overlays. Demonica composes cropped panels from two screen sources. |
| [LZ11](src/art.rs) · `decompress` | Used | Used | Part | Demonica's HD code uses it. [Its other decoder][sj-unpack] also handles LZ10 and RLE30 and rejects zero sizes. |
| [HUD sampling](src/art.rs) · `taps`, `over`, `sample_pairs` | Used | Used | Specific | Check premultiplication and pixel rounding against the intended rendering path. |
| [Host keyboard requests](vendor/zakuro-core/src/lib.rs) | Used | Part | Specific | [Masakado][ma-main] answers the applet with a fixed name. Establish whether a playable prompt reaches it before adding UI. |

## Content, language and saves

The IV games include [the framework](adapters/framework.rs) in [Dagda's mods module][da-mods] and [Masakado's packages module][ma-packages]. [Demonica][sj-packages] imports the installer and selection modules directly. `selection.rs` includes `package_menu.rs`. Looking only for `mido::` misses these calls. Masakado's `crate::mido` also names a local fusion controller.

| Feature and Mido entry point | Dagda | Masakado | Demonica | Boundary |
|---|---|---|---|---|
| [Sessions, backups and restore](src/saves.rs) | Used | Used | Used | `Session`, `backup`, `check`, `Prepared`, `publish` protect the tree. Slot parsing, previews and campaign routing stay local. |
| [File transactions](src/mods/transaction.rs) and [staging leases](src/mods/transaction/staging.rs) | Used | Used | Used | Use `Batch` to publish, promote and recover under the session lock. A worker may outlive its menu. |
| [Loose mods](vendor/zakuro-core/src/mods.rs) and [layered RomFS](vendor/zakuro-fs/src/layered.rs) | Used | Used | Used | The title loader consumes the selected roots and donors. Honor the active profile, disabled content and safe mode. |
| [Manifest, dependencies, conflicts and file claims](src/mods/mod.rs) | Used | Used | Used | `Profile`, `Manifest`, `safe_path`, `claim`. Check title capabilities before exposing a field. |
| [Controller file browser](src/mods/browser.rs) | Used | Used | Used | `Browser`, `Pick`, `read_archive`. Supply accepted extensions and destination. |
| [Package installation](adapters/install.rs), [selection](adapters/selection.rs) and [actions](adapters/package_menu.rs) | Used | Used | Used | Includes ZIP checks, catalog, review and apply. Menu layout and launcher input types stay local. |
| [Per-launch content and recovery](adapters/framework.rs) | Used | Used | Local | Demonica builds a separate image over a possible Classic donor and validates the final tree. |
| [Bundled examples](adapters/bundled.rs) | Used | Used | Local | Demonica ships an external example through its packager and rejects IV example hooks. |
| [Host menus](src/i18n.rs) and [fallback font](vendor/menu-font.ttf) | Used | Used | Used | `Catalog` supplies common labels. [Demonica's menu][sj-language] supplements the shared set. |
| [Language file collection and validation](src/mods/language.rs) | Used | Used | Used | Keep archive revisions, supported languages and locale selection with the game. |
| [MSG2 message edits](src/mods/message.rs) | Used | Used | Part | [Demonica's MBM adapter][sj-mbm] normalizes a TBB1 bank, calls `message::patch` and rebuilds aligned banks. |
| [Custom alphabet and font rasterization](src/mods/charset.rs) | Used | Used | Specific | IV Shift-JIS and A4/A8 sheets. Demonica uses the default message codec and rejects custom mod fonts. |
| [Model validation](src/mods/model.rs) and [code patches](src/mods/code.rs) | Used | Used | Specific | Demonica rejects these manifest fields. A package installer alone cannot enable them. |
| [Reward, experience and cost rules](adapters/logic.rs) | Used | Used | Local | IV hooks support revision mapping. [Demonica's multipliers][sj-boost] follow game-specific settlement rules. |
| [SDDS4G archive edits](src/mods/archive.rs) | Used | Specific | Specific | The `ARCHIVE` flag is true only in Dagda. |
| [Texture library](adapters/textures/library.rs), [import](adapters/textures/import.rs) and [tests](adapters/textures/tests.rs) | Used | Used | Used | ZIP/folder staging, categories, active entry and mount counts. Games set filtering and defaults. |
| [Texture menu](adapters/pack_menu.rs) | Used | Used | Local | Share import jobs first. [Demonica's menu][sj-texture-menu] rolls back a live mount on commit failure. |
| [Pack selection and overlays](vendor/zakuro-gpu/src/pack.rs) | Used | Used | Used | Entries, layers, per-material rules and decodes. Demonica prioritizes generated fonts over user art and user portraits over DS portraits. |
| [First-use history](src/mods/prewarm.rs) · `anticipate` | Used | Used | Open | Resolves eligible keys using `cache/texture-order.bin`. Distinguish history, material eligibility and generated file persistence. |
| [GPU upload staging](vendor/zakuro-gpu/src/raster/hardware/staging.rs) · `stage_replacements` | Used | Open | Open | A bounded head start for decoded textures. Check first-use latency and upload pressure separately. |
| [Dialogue sheet registration](vendor/zakuro-gpu/src/lib.rs) · `set_dialogue_sheets` | Used | Used | Specific | Requires the right sheet identities, locale and replacement policy. |

## Replays, diagnostics and distribution

| Feature and Mido entry point | Dagda | Masakado | Demonica | Boundary |
|---|---|---|---|---|
| [Fixed clock and HID replay](vendor/zakuro-core/src/replay.rs) · `Replay` | Tool | Tool | Tool | All three open recordings. Match the raw input path and the original starting tree. |
| [HID capture](vendor/zakuro-core/src/replay.rs) · `Recorder` | Open | Open | Tool | [Demonica's live recording][sj-main] shows where to record final input and support takeover. Keep player sessions isolated. |
| [Headless scene checkpoints](src/scene.rs) | Tool | Tool | Tool | `Scene::begin` and `finish_frame` relocate open file handles. Pair with matching disk state and allow presentation warm-up. |
| [Frame telemetry](src/metrics.rs) · `Trace`, `Tick` | Tool | Tool | Tool | `mido.tsv` tracks present intervals, work, audio reserve and drops. Monitor scanout needs separate measurement. |
| [Texture telemetry](src/metrics.rs) · `texture_summary` | Tool | Tool | Part | Demonica has directory-specific library counts but lacks the shared shutdown summary. Report both for layered measurements. |
| [Paired regressions](scripts/regress-pair.py) | Tool | Tool | Specific | IV and IVA fixture paths and clock checks. Add a separate campaign driver before using with Demonica. |
| [Replay benchmarks](scripts/replay-bench.py) and [tests](scripts/test_replay_bench.py) | Tool | Tool | Specific | Survey, select, record and compare. Freeze the sample set before A/B runs. |
| [Release build wrapper](scripts/build.sh) | Used | Used | Open | Run at the game root. Demonica uses Cargo directly for local builds. |
| [Linux x64](scripts/build-linux.sh), [container](scripts/Containerfile) and [packages](scripts/linux-packages.txt) | Used | Used | Used | Portable build with read-only inputs and a separate target directory. |
| [Windows toolchain](scripts/windows-common.sh) | Used | Used | Used | Frontends pass the program name. Keep program resources and notices with each game. |
| [SDL CMake wrapper](scripts/cmake-sdl), [buffers](scripts/sdl.cmake) and [presentation](scripts/sdl-present.cmake) | Used | Used | Used | Check the SDL version linked into the artifact when testing presentation. |
| [Linux architecture checks and packaging](scripts/linux_package.py) | Used | Used | Pin | `target`, `strip_debug`, `archive`. Validate platform and machine before assigning an artifact name. |
| [Linux ARM64](scripts/build-linux-arm64.sh) | Used | Used | Pin | Build support alone gives no evidence of release or playability on the target. |
| [Menu font subset](scripts/subset-font.py) | Tool | Tool | Part | Shared embedded subset. [Demonica's generator][sj-subset] separately emits only missing menu glyphs. |
| [Candidate CI](.github/workflows/compatibility.yml) · [Ubuntu setup](scripts/ci.sh) and [tests](scripts/test.sh) | Tool | Tool | Tool | This workflow covers x64 for all three. The ARM64 matrix covers Mido and the IV games. It substitutes the candidate for each pin. |

## Code still in the games

The first two groups contain independent implementations. Start with pure functions or shared tests, then move stateful behavior behind a small game adapter. Each comparison below identifies an observable difference to preserve.

### Small extractions

| Priority and source | Move into Mido | Keep and verify in each game |
|---|---|---|
| 1 · [Dagda startup][da-engine], [Masakado startup][ma-engine] and [Demonica startup][sj-engine] | The same sequence checks for nonempty sorted AOT entries, binds overrides and plugin state, creates [the direct library](vendor/zakuro-core/src/recompiled.rs) and rejects stale code. Share validation and binding first. | Preserve post-mod code selection, probes, hints and per-game hooks. Measure startup before considering persistence. Never load untrusted executable caches. Recheck ABI, host, compiler options, content and override identity. |
| 2 · [Dagda assets][da-assets] and [Masakado art][ma-art] | `read` and `texture` matched byte for byte in the two source files. Extract layered RomFS lookup, the 16 MiB limit, STEX header and texel length checks into `art`. | Preserve each renderer's alpha conversion, portrait names and cache. Compare mod precedence, truncation and translucent edges. |
| 3 · [Masakado bindings][ma-bind], [Demonica bindings][sj-bind] and [Dagda preferences][da-prefs] | SDL name conversion, swap-on-conflict, duplicate and unknown-key tests. The first two implement the same `assign` algorithm. | The IV action tables include Mapper. Demonica has separate map, touch peek and fast-forward keys with different X/Y positions. Check reconnect and gamepad labels. |
| 4 · [Dagda package][da-package], [Masakado package][ma-package] and [Demonica package][sj-package] | Target-specific Cargo notices, SDL license inclusion, checksums and manifest program checks. The latter two `checksum` functions have identical Python syntax trees. | Keep extra licenses, bundle contents, signing, archive ownership and executable names local. Reject wrong architecture and test extracted manifests. |
| 5 · [Dagda discovery][da-import] and [Demonica discovery][sj-import] | Citra/Azahar and Flatpak locations, SD ID traversal, path case and link handling. | Separate archive IDs, locks, slot headers and multi-file pairing. Demonica has two distinct `sj00.sav` files. Masakado's [two-slot cartridge][ma-saves] has different needs. |
| 6 · [Shared subset](scripts/subset-font.py) and [Demonica subset][sj-subset] | Source digest, codepoint checks, fontTools options and weight 550 generation. | Keep each alphabet, existing font subtraction, font naming and license output. Test without installed CJK fonts. |
| 7 · [Dagda projection][da-proj] and [Masakado projection][ma-proj] | Aspect constants, plugin state packing and tested projection math where inputs agree. | Revision-specific hook addresses, matrix sites and movie exclusions stay local. Check updated Masakado as well as base. |

### Stateful extractions

| Feature and source | Shared work | Keep and verify in each game |
|---|---|---|
| Launcher setup · [Dagda][da-setup], [Masakado][ma-setup], [Demonica][sj-setup] | All emit `wrong-input` with an input ID and publish `setup.json` in a transaction. Extract the single-line error reporting and receipt publication. | Keep title revision and optional file rules local. Test a wrong optional input, then confirm that installation, the prior receipt and saves survive a failed retry. |
| Settings and launcher · [Dagda][da-launch], [Masakado][ma-launch], [Demonica][sj-launch] | Start with a common manifest and TOML round-trip test. All use `settings.toml` and share four setting IDs, `startup`, `resolution`, `interpolation` and `volume`. IV and IVA share eleven. | [Dagda][da-prefs] flattens unknown fields. [Masakado][ma-settings] and [Demonica][sj-settings] edit documents. Preserve defaults, legacy keys, CLI precedence, Big Picture session state and both Demonica save roots. |
| Controller and window lifecycle · [Dagda][da-desktop], [Masakado][ma-desktop], [Demonica][sj-desktop] | Try a common SDL device and focus transition helper, then shared tests for dropped taps, repeated input and modal handoff. | Camera capture, right-stick actions, held actions and the first click after changing device depend on live game state. Use focused SDL windows. |
| Fast-forward · [Dagda][da-speed], [Masakado][ma-pacing], [Demonica][sj-speed] | Factor phase accumulation and tests for fractional rates and release. Share the IV games' present feedback where deadlines agree. | Dagda carries a missed draw when late. Masakado alternates at 2×. Demonica has right-stick input and audio drain. A benchmark requiring every picture cannot validate skipping. |
| [IV texture manager](adapters/pack_menu.rs) and [Demonica jobs][sj-texture-menu] | Extract progress, cancellation, worker result handoff and temporary ownership under the existing import code. | Demonica hot-loads before commit and remounts the previous art on failure. Test cancel, immediate retry, failed publication and restart. |
| [Dagda DLC][da-dlc] and [Masakado add-ons][ma-addons] | Candidate helpers for validating a selected input, remembering it and checking the resulting mount. | Title IDs, updates, expected executable and quest tables vary. Verify optional inputs one at a time. |
| [IV backup UI][ma-history] and [Demonica history][sj-history] | Share sorting, date formatting and keyboard/controller navigation tests above `saves`. | Preview metadata, recovery ordering, overwrite warnings and campaign isolation are game decisions. |

### Reuse on the next request

- **Persistent generated assets.** [Demonica's HD cache][sj-cache] is a model for versioning, checking input and output, staged publication, warm hits and repair. Extract that lifecycle when another generator needs it. Keep font shapes, masks, DS art, mappings and precedence with each game. An HD asset cache and GPU first-use history solve different problems.
- **Replay video.** [Demonica's exporter][sj-capture] combines rendered frames and guest audio. Extract the encoder pipe, temporary file cleanup and final mux when needed. Preserve each compositor's pixels and guest sample count. [Dagda's film code][da-film] plays in-game movies.
- **Launcher achievements.** [Dagda][da-ach] is the reference for SDK lifetime and eligibility. Share a transport only with another verified consumer. Game rules own event detection, save previews and unlock conditions. Replays and diagnostics must stay isolated from profiles.
- **Discord presence.** [Masakado][ma-presence] owns the public implementation at this snapshot. Reuse the IPC worker, reconnect and shutdown behavior after checking pending engine work. Keep opt-in policy, app IDs and game status text local.
- **Developer capture.** [Demonica's LCD review][sj-review] replays paired pictures through its layout. A shared fixture reader and report can help other games. Verify live inputs and presentation history separately.

## Maintaining the guide

1. Check the pin with `git ls-tree HEAD engine` in the game. Search this page, `src`, `adapters` and `vendor` before adding a parallel helper. Check for indirect imports, guards, explicit flags and fallbacks.
2. Update the feature row with its entry point and verification boundary when Mido changes. When a game adopts it, update that game's snapshot, caller links and states together. Recheck the release tag separately. A local branch or green candidate run cannot move a game pin.
3. Run `python3 scripts/check-features.py`. The [offline check](scripts/check-features.py) covers shared Rust modules, adapters, script files, vendored crates and local links. With the three named repositories under one directory, run `python3 scripts/check-features.py --games /path/to/checkouts` to check the referenced commits, source paths and current HEAD pins. Manual review still owns runtime gates and suitability.
4. Use matching private recordings, baselines and save copies. Compare each game to itself. Test Redux and Classic separately. Keep assets, saves and local paths out of the guide. Follow [the verification rules](AGENTS.md) before changing behavior.

[da-ach]: https://github.com/K1ngst0m/Dagda/blob/2aee4246e5f8444a6096f89097cae239844e7548/src/achievements.rs
[da-assets]: https://github.com/K1ngst0m/Dagda/blob/2aee4246e5f8444a6096f89097cae239844e7548/src/ui/assets.rs#L9-L56
[da-desktop]: https://github.com/K1ngst0m/Dagda/blob/2aee4246e5f8444a6096f89097cae239844e7548/src/desktop.rs
[da-dlc]: https://github.com/K1ngst0m/Dagda/blob/2aee4246e5f8444a6096f89097cae239844e7548/src/dlc.rs
[da-engine]: https://github.com/K1ngst0m/Dagda/blob/2aee4246e5f8444a6096f89097cae239844e7548/src/engine.rs
[da-film]: https://github.com/K1ngst0m/Dagda/blob/2aee4246e5f8444a6096f89097cae239844e7548/src/film.rs
[da-import]: https://github.com/K1ngst0m/Dagda/blob/2aee4246e5f8444a6096f89097cae239844e7548/src/saves/emulator.rs
[da-launch]: https://github.com/K1ngst0m/Dagda/blob/2aee4246e5f8444a6096f89097cae239844e7548/recomplauncher.json
[da-main]: https://github.com/K1ngst0m/Dagda/blob/2aee4246e5f8444a6096f89097cae239844e7548/src/main.rs
[da-mods]: https://github.com/K1ngst0m/Dagda/blob/2aee4246e5f8444a6096f89097cae239844e7548/src/mods/mod.rs
[da-package]: https://github.com/K1ngst0m/Dagda/blob/2aee4246e5f8444a6096f89097cae239844e7548/scripts/package.py
[da-prefs]: https://github.com/K1ngst0m/Dagda/blob/2aee4246e5f8444a6096f89097cae239844e7548/src/preferences.rs
[da-proj]: https://github.com/K1ngst0m/Dagda/blob/2aee4246e5f8444a6096f89097cae239844e7548/src/projection.rs
[da-setup]: https://github.com/K1ngst0m/Dagda/blob/2aee4246e5f8444a6096f89097cae239844e7548/src/setup.rs
[da-speed]: https://github.com/K1ngst0m/Dagda/blob/2aee4246e5f8444a6096f89097cae239844e7548/src/desktop/speed.rs#L94-L132
[da-textures]: https://github.com/K1ngst0m/Dagda/blob/2aee4246e5f8444a6096f89097cae239844e7548/src/mods/textures.rs#L25-L73
[ma-addons]: https://github.com/K1ngst0m/Masakado/blob/29f38cacd10dc5072b76f95925c625ac35e7b96d/src/addons.rs
[ma-art]: https://github.com/K1ngst0m/Masakado/blob/29f38cacd10dc5072b76f95925c625ac35e7b96d/src/iv_art.rs#L16-L56
[ma-bind]: https://github.com/K1ngst0m/Masakado/blob/29f38cacd10dc5072b76f95925c625ac35e7b96d/src/desktop/bindings.rs#L82-L155
[ma-desktop]: https://github.com/K1ngst0m/Masakado/blob/29f38cacd10dc5072b76f95925c625ac35e7b96d/src/desktop.rs
[ma-engine]: https://github.com/K1ngst0m/Masakado/blob/29f38cacd10dc5072b76f95925c625ac35e7b96d/src/iv.rs
[ma-history]: https://github.com/K1ngst0m/Masakado/blob/29f38cacd10dc5072b76f95925c625ac35e7b96d/src/saves/browser.rs
[ma-launch]: https://github.com/K1ngst0m/Masakado/blob/29f38cacd10dc5072b76f95925c625ac35e7b96d/recomplauncher.json
[ma-main]: https://github.com/K1ngst0m/Masakado/blob/29f38cacd10dc5072b76f95925c625ac35e7b96d/src/main.rs#L362-L366
[ma-mods]: https://github.com/K1ngst0m/Masakado/blob/29f38cacd10dc5072b76f95925c625ac35e7b96d/src/mods.rs#L441-L488
[ma-pacing]: https://github.com/K1ngst0m/Masakado/blob/29f38cacd10dc5072b76f95925c625ac35e7b96d/src/pacing.rs
[ma-package]: https://github.com/K1ngst0m/Masakado/blob/29f38cacd10dc5072b76f95925c625ac35e7b96d/scripts/package.py
[ma-packages]: https://github.com/K1ngst0m/Masakado/blob/29f38cacd10dc5072b76f95925c625ac35e7b96d/src/packages.rs
[ma-presence]: https://github.com/K1ngst0m/Masakado/blob/29f38cacd10dc5072b76f95925c625ac35e7b96d/src/presence.rs
[ma-proj]: https://github.com/K1ngst0m/Masakado/blob/29f38cacd10dc5072b76f95925c625ac35e7b96d/src/projection.rs
[ma-saves]: https://github.com/K1ngst0m/Masakado/blob/29f38cacd10dc5072b76f95925c625ac35e7b96d/src/saves.rs
[ma-settings]: https://github.com/K1ngst0m/Masakado/blob/29f38cacd10dc5072b76f95925c625ac35e7b96d/src/settings.rs
[ma-setup]: https://github.com/K1ngst0m/Masakado/blob/29f38cacd10dc5072b76f95925c625ac35e7b96d/src/setup.rs
[sj-art]: https://github.com/K1ngst0m/Demonica/blob/c68505908e8a7f6893e9cada8c193503aafcecfa/src/ds/art.rs#L182-L246
[sj-bind]: https://github.com/K1ngst0m/Demonica/blob/c68505908e8a7f6893e9cada8c193503aafcecfa/src/desktop/bindings.rs#L60-L97
[sj-boost]: https://github.com/K1ngst0m/Demonica/blob/c68505908e8a7f6893e9cada8c193503aafcecfa/src/boost.rs
[sj-cache]: https://github.com/K1ngst0m/Demonica/blob/c68505908e8a7f6893e9cada8c193503aafcecfa/src/hd_font/cache.rs
[sj-capture]: https://github.com/K1ngst0m/Demonica/blob/c68505908e8a7f6893e9cada8c193503aafcecfa/src/capture.rs
[sj-desktop]: https://github.com/K1ngst0m/Demonica/blob/c68505908e8a7f6893e9cada8c193503aafcecfa/src/desktop.rs#L108-L118
[sj-engine]: https://github.com/K1ngst0m/Demonica/blob/c68505908e8a7f6893e9cada8c193503aafcecfa/src/redux.rs
[sj-field]: https://github.com/K1ngst0m/Demonica/blob/c68505908e8a7f6893e9cada8c193503aafcecfa/src/field/motion.rs#L149-L176
[sj-history]: https://github.com/K1ngst0m/Demonica/blob/c68505908e8a7f6893e9cada8c193503aafcecfa/src/desktop/menu/history.rs
[sj-import]: https://github.com/K1ngst0m/Demonica/blob/c68505908e8a7f6893e9cada8c193503aafcecfa/src/backups/import.rs
[sj-language]: https://github.com/K1ngst0m/Demonica/blob/c68505908e8a7f6893e9cada8c193503aafcecfa/src/desktop/menu/language.rs
[sj-launch]: https://github.com/K1ngst0m/Demonica/blob/c68505908e8a7f6893e9cada8c193503aafcecfa/recomplauncher.json
[sj-main]: https://github.com/K1ngst0m/Demonica/blob/c68505908e8a7f6893e9cada8c193503aafcecfa/src/main.rs
[sj-mbm]: https://github.com/K1ngst0m/Demonica/blob/c68505908e8a7f6893e9cada8c193503aafcecfa/src/packages/mbm.rs
[sj-package]: https://github.com/K1ngst0m/Demonica/blob/c68505908e8a7f6893e9cada8c193503aafcecfa/scripts/package.py#L66-L82
[sj-packages]: https://github.com/K1ngst0m/Demonica/blob/c68505908e8a7f6893e9cada8c193503aafcecfa/src/packages.rs#L27-L66
[sj-packs]: https://github.com/K1ngst0m/Demonica/blob/c68505908e8a7f6893e9cada8c193503aafcecfa/src/packs.rs#L1-L21
[sj-review]: https://github.com/K1ngst0m/Demonica/blob/c68505908e8a7f6893e9cada8c193503aafcecfa/src/review.rs
[sj-settings]: https://github.com/K1ngst0m/Demonica/blob/c68505908e8a7f6893e9cada8c193503aafcecfa/src/settings.rs
[sj-setup]: https://github.com/K1ngst0m/Demonica/blob/c68505908e8a7f6893e9cada8c193503aafcecfa/src/setup.rs
[sj-speed]: https://github.com/K1ngst0m/Demonica/blob/c68505908e8a7f6893e9cada8c193503aafcecfa/src/desktop/speed.rs#L122-L156
[sj-subset]: https://github.com/K1ngst0m/Demonica/blob/c68505908e8a7f6893e9cada8c193503aafcecfa/scripts/subset-menu.py
[sj-texture-menu]: https://github.com/K1ngst0m/Demonica/blob/c68505908e8a7f6893e9cada8c193503aafcecfa/src/desktop/menu/textures.rs#L180-L327
[sj-unpack]: https://github.com/K1ngst0m/Demonica/blob/c68505908e8a7f6893e9cada8c193503aafcecfa/src/compression.rs
