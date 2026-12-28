# Mido

Shared engine for [Masakado](https://github.com/K1ngst0m/Masakado) (Shin Megami Tensei IV), [Dagda](https://github.com/K1ngst0m/Dagda) (Shin Megami Tensei IV: Apocalypse) and [Demonica](https://github.com/K1ngst0m/Demonica) (Shin Megami Tensei: Strange Journey Redux).

Download the game from its own repository. Each port ships Mido at an independently tested commit in `engine/`. Game data is not included.

Before adding a feature, check the [reuse guide and adoption table](FEATURES.md) for shared code, existing callers and gaps. Run `python3 scripts/check-features.py` to check the guide and `./scripts/test.sh` to test Mido.
