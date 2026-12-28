#!/usr/bin/env python3
"""Rebuild the embedded menu fallback with fonttools 4.69.1.

Pass the original variable font as the only argument. Its OFL is in vendor/LICENSE-menu-font.
https://github.com/google/fonts/tree/a85815a42757630ce188fdad368c2dfc444d4773/ofl/notosanssc
"""
from pathlib import Path
import sys
from menu_font import build

root = Path(__file__).resolve().parents[1]
chars = {ord(c) for c in (root / "src/i18n.rs").read_text(encoding="utf-8") if not c.isascii()}
build(Path(sys.argv[1]), chars, root / "vendor/menu-font.ttf", "Dagda")
print(f"Included {len(chars)} non-ASCII menu characters")
