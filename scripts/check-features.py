#!/usr/bin/env python3
"""Check the reuse guide offline. Optionally verify the three consumer snapshots."""
import argparse
from pathlib import Path
import re
import subprocess
import sys


ROOT = Path(__file__).resolve().parents[1]
GAMES = ("Dagda", "Masakado", "Demonica")
STATES = {"Used", "Part", "Local", "Open", "Pin", "Specific", "Tool"}


def git(repo, *args):
    return subprocess.check_output(["git", "-C", repo, *args], text=True).strip()


def check_game(game, repo, guide):
    base = f"https://github.com/K1ngst0m/{game}"
    match = re.search(rf"\[{game}\]\({re.escape(base)}/tree/([a-f0-9]{{40}})\)"
                      r" \| `([a-f0-9]{7,40})`", guide)
    if not match:
        yield f"Missing game revision or engine pin for {game}"
        return
    rev, pin = match.groups()
    links = re.findall(rf"{re.escape(base)}/blob/([^/]+)/([^\s#)]+)", guide)
    if not links or any(commit != rev for commit, _ in links):
        yield f"Missing or stale {game} evidence links"
    if repo is None:
        return
    pinned = git(repo, "rev-parse", "--verify", f"{rev}:engine")
    if not pinned.startswith(pin):
        yield f"{game} snapshot does not pin {pin}"
    live = git(repo, "rev-parse", "--verify", "HEAD:engine")
    if live != pinned:
        yield f"{game} now pins {live}, review adoption before refreshing the snapshot"
    files = set(git(repo, "ls-tree", "-r", "--name-only", rev).splitlines())
    for _, path in links:
        if path not in files:
            yield f"Missing {game} evidence file {path}"


def check_table(guide, errors):
    features = 0
    adoption = False
    for number, line in enumerate(guide.splitlines(), 1):
        if not line.startswith("|"):
            adoption = False
            continue
        if line.startswith("|---"):
            continue
        cells = [cell.strip() for cell in line.strip("|").split("|")]
        if cells[1:4] == list(GAMES):
            adoption = True
        elif adoption:
            if len(cells) != 5 or not all(cells) or not set(cells[1:4]) <= STATES:
                errors.append(f"Invalid feature row on line {number}")
            features += 1
        elif len(cells) != 3:
            errors.append(f"Unexpected columns on line {number}")
    if not features:
        errors.append("Missing adoption table")
    return features


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--games", type=Path, metavar="DIR",
                        help="parent of Dagda, Masakado and Demonica checkouts with snapshot history")
    games = parser.parse_args().games
    guide = (ROOT / "FEATURES.md").read_text(encoding="utf-8")
    errors = []
    features = check_table(guide, errors)
    refs = set(re.findall(r"\]\[([^\]]+)\]", guide))
    definitions = set(re.findall(r"^\[([^\]]+)\]: https://", guide, re.M))
    for ref in sorted(refs ^ definitions):
        errors.append(f"Unmatched reference {ref}")
    links = set(re.findall(r"\]\((?!https?://|#)([^)# ]+)", guide))
    for path in sorted(links):
        if not (ROOT / path).exists():
            errors.append(f"Broken Mido link {path}")

    # Index Rust by module, host tools by entry file and vendored code by crate.
    sources = {p for d in ("src", "adapters") for p in (ROOT / d).rglob("*.rs")}
    sources.update(p for p in (ROOT / "scripts").iterdir() if p.is_file() and not p.name.startswith("."))
    sources.update(p.parent for p in (ROOT / "vendor").glob("*/Cargo.toml"))
    for path in sorted(sources):
        name = path.relative_to(ROOT).as_posix()
        if name not in links:
            errors.append(f"Missing guide entry for {name}")
    for game in GAMES:
        try:
            errors.extend(check_game(game, games / game if games else None, guide))
        except subprocess.CalledProcessError:
            errors.append(f"Cannot read the {game} checkout or snapshot history")
    if errors:
        sys.exit("\n".join(errors))
    print(f"{features} features across three games, {len(sources)} source entries covered")


if __name__ == "__main__":
    main()
