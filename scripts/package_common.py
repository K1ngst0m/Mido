"""Host package notices and SHA-256 sidecars for the three frontends."""
import hashlib
import json
from pathlib import Path
import subprocess


def notices(root, tree, target, extra=()):
    cargo = json.loads(subprocess.check_output([
        "cargo", "metadata", "--locked", "--format-version", "1",
        "--filter-platform", target, "--features", "bundled-sdl"
    ], cwd=root))
    with (tree / "NOTICES.txt").open("w", encoding="utf-8") as out:
        print((root / "engine/vendor/zakuro-gpu/shaders/NOTICES.txt").read_text(), file=out)
        print((root / "engine/vendor/LICENSE-menu-font").read_text(), file=out)
        for text in extra:
            print(text, file=out)
        for pkg in sorted(cargo["packages"], key=lambda p: (p["name"], p["version"])):
            if not pkg["source"]:
                continue
            print(pkg["name"], pkg["version"], pkg["license"] or "", file=out)
            if pkg["source"].startswith("registry+"):
                print(f"https://crates.io/api/v1/crates/{pkg['name']}/{pkg['version']}/download", file=out)
            home = Path(pkg["manifest_path"]).parent
            for file in sorted(home.iterdir()):
                if file.is_file() and file.name.upper().startswith(("LICENSE", "LICENCE", "COPYING", "NOTICE")):
                    print(file.name, file.read_text(errors="replace"), file=out)
            if pkg["name"] == "sdl3-src":
                print((home / "SDL/LICENSE.txt").read_text(), file=out)


def checksum(path):
    with path.open("rb") as stream:
        h = hashlib.sha256()
        for chunk in iter(lambda: stream.read(1024 * 1024), b""):
            h.update(chunk)
        sha = h.hexdigest()
    line = f"{sha}  {path.name}\n"
    path.with_suffix(path.suffix + ".sha256").write_text(line)
    print(line, end="")
