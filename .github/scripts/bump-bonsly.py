"""Run from the nixos directory of a clean Bonsly checkout."""

import json
from pathlib import Path
import re
import subprocess
import sys

flake = Path("flake.nix")
lock = Path("flake.lock")
tag = sys.argv[1]
if not re.fullmatch(r"v[A-Za-z0-9._+-]*", tag):
    sys.exit("Tag de version v* invalide")
subprocess.run(["git", "check-ref-format", f"refs/tags/{tag}"], check=True)

ref = f"refs/tags/{tag}"
source = flake.read_text()
updated, count = re.subn(
    r'((?:git\+(?:ssh://(?:git@)?|https://)github\.com/|github:)monzey/meloetta'
    r'(?:\.git)?\?ref=)refs/tags/v[^"&\s]+(?=["&])',
    lambda match: match[1] + ref,
    source,
)
if count != 1:
    sys.exit("Référence Meloetta absente ou ambiguë")

before = json.loads(lock.read_text())
key = before["nodes"][before["root"]]["inputs"]["meloetta"]
flake.write_text(updated)
subprocess.run(["nix", "flake", "update", "meloetta"], check=True)

after = json.loads(lock.read_text())
target = after["nodes"][key]
if target["original"]["ref"] != ref or not target["locked"].get("rev"):
    sys.exit("Résolution Meloetta incorrecte")

# Reconstruct the only allowed diff, including the original dependency graph.
expected = before["nodes"][key]
expected["original"]["ref"] = ref
expected["locked"] = target["locked"]
if before != after or flake.read_text() != updated:
    sys.exit("Modification hors périmètre Meloetta")
