# Mido

Before implementing a feature in Mido or a game, search [FEATURES.md](FEATURES.md) and check the game's actual `engine/` pin. Follow the caller through adapters and runtime gates. Fix common behavior once here. Check Dagda, Masakado and Demonica. Keep title-specific hooks, save formats, controls and art direction in the games. When sharing hurts fidelity, responsiveness or stability, separate the smallest affected part and record a focused comparison.

Update the guide in the same change as a new shared capability, removal or boundary change. Record the entry point, known callers, gaps and verification needed. Refresh the game snapshot after adoption lands. Run `python3 scripts/check-features.py` and use its `--games` option when checking pins. An engine change alone cannot establish adoption.

Run `scripts/test.sh` here and test the three frontends with the candidate at `engine/`. For IV and Apocalypse replay checks use `scripts/regress-pair.py --help` with private copies of each game's own recordings, saves and baseline. For Demonica check Redux and Classic separately with isolated trees and matching raw input. Never upload player data. Use real SDL windows for startup, live input for controls and target hardware for pacing.

For IV and Apocalypse performance comparisons use `scripts/replay-bench.py --help`. Freeze samples before comparing builds, keep each game’s recordings and save tree paired, and separate unpaced discovery, cold starts and warm playback.

Publish Mido first when authorized. Each game pins a tested commit independently. Prioritize all affected upgrades for shared crashes or save risks. Keep game releases separate.
