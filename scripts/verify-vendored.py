#!/usr/bin/env python3
"""Check the recorded hashes of everything vendored: Link sources, the design
kit (scripts/sync-design.py) and the adapted Tauri NSIS template."""
from pathlib import Path
import hashlib
import re
import subprocess

root = Path(__file__).resolve().parents[1]
text = (root / "VENDORED").read_text()
checked = 0
paths = []
for line in text.splitlines():
    fields = line.split()
    if len(fields) >= 2 and fields[1].startswith("sha256:"):
        path, expected = fields[0], fields[1].removeprefix("sha256:")
        paths.append(path)
        if not (root / path).is_file():
            raise SystemExit(f"Vendored file missing: {path}")
        actual = hashlib.sha256((root / path).read_bytes()).hexdigest()
        if actual != expected:
            raise SystemExit(f"Vendored file changed: {path} (refresh it with its sync step, never by hand)")
        checked += 1
# A text checkout would turn LF into CRLF on Windows and change the bytes, so
# every recorded file must be marked -text in .gitattributes.
attributes = subprocess.run(["git", "check-attr", "text", "--", *paths], cwd=root,
                            capture_output=True, text=True, check=True).stdout
converted = [line.split(": ")[0] for line in attributes.splitlines() if not line.endswith(": unset")]
if converted:
    raise SystemExit(f"Mark these -text in .gitattributes: {', '.join(converted)}")
# Every Link copy comes from the tag or commit Cargo.toml pins.
cargo_toml = (root / "Cargo.toml").read_text()
tag_match = re.search(r'arcade-link = \{[^}]*tag = "([^"]+)"', cargo_toml)
rev_match = re.search(r'arcade-link = \{[^}]*rev = "([^"]+)"', cargo_toml)
if tag_match:
    pinned = tag_match.group(1)
    tags = set(re.findall(r"^Tag: (\S+)$", text, re.M))
    if tags != {pinned}:
        raise SystemExit(f"VENDORED names Link tags {sorted(tags)}, but Cargo.toml pins {pinned}")
elif rev_match:
    pinned = rev_match.group(1)
    commits = set(re.findall(r"^Commit: (\S+)$", text, re.M))
    if commits != {pinned}:
        raise SystemExit(f"VENDORED names Link commits {sorted(commits)}, but Cargo.toml pins {pinned}")
else:
    raise SystemExit("Cargo.toml does not pin arcade-link to a tag or rev")
design = sorted(p.relative_to(root).as_posix() for p in (root / "src-ui/design").rglob("*") if p.is_file())
missing = [p for p in design if p not in text]
if missing:
    raise SystemExit(f"Not recorded in VENDORED: {', '.join(missing)}")
print(f"Verified {checked} vendored files: Link {pinned}, the design kit and the adapted Tauri NSIS template")
