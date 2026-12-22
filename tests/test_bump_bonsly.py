import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[1]
SCRIPT = ROOT / ".github/scripts/bump-bonsly.py"


class BumpBonsly(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.cwd = Path(tmp.name)
        self.flake = self.cwd / "flake.nix"
        self.flake.write_text(
            'meloetta.url = "git+ssh://git@github.com/monzey/meloetta.git?ref=refs/tags/v1";\n'
            'other.url = "git+https://github.com/x/y?ref=refs/tags/v1";\n'
        )
        self.lock = self.cwd / "flake.lock"
        self.lock.write_text(json.dumps({"root": "root", "nodes": {
            "root": {"inputs": {"meloetta": "meloetta_2"}},
            "meloetta_2": {"original": {"ref": "refs/tags/v1"}, "locked": {"rev": "a"*40}},
            "bonsly-private": {"locked": {"rev": "private"}},
        }}))
        nix = self.cwd / "nix"
        nix.write_text("""#!/usr/bin/env python3
import json, os, sys
assert sys.argv[1:] == ["flake", "update", "meloetta"]
data = json.load(open("flake.lock"))
node = data["nodes"]["meloetta_2"]
node["original"]["ref"] = "refs/tags/v2-rc.1"
node["locked"]["rev"] = "b"*40
if os.getenv("DRIFT"):
    data["nodes"]["bonsly-private"]["locked"]["rev"] = "changed"
json.dump(data, open("flake.lock", "w"))
""")
        nix.chmod(0o755)

    def bump(self, tag="v2-rc.1", drift=""):
        return subprocess.run(
            [sys.executable, SCRIPT, tag], cwd=self.cwd,
            env=dict(os.environ, PATH=f"{self.cwd}:{os.environ['PATH']}", DRIFT=drift),
            capture_output=True, text=True,
        )

    def test_targeted_update(self):
        expected = self.flake.read_text().replace("/v1", "/v2-rc.1", 1)
        result = self.bump()
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(self.flake.read_text(), expected)
        self.assertEqual(json.loads(self.lock.read_text())["nodes"]["meloetta_2"]["locked"]["rev"], "b"*40)

    def test_rejects_drift_and_wrong_ref(self):
        self.assertNotEqual(self.bump(drift="1").returncode, 0)
        self.assertNotEqual(self.bump("v3").returncode, 0)

    def test_retry_is_idempotent(self):
        self.assertEqual(self.bump().returncode, 0)
        first = self.flake.read_bytes(), self.lock.read_bytes()
        self.assertEqual(self.bump().returncode, 0)
        self.assertEqual(first, (self.flake.read_bytes(), self.lock.read_bytes()))

    def test_invalid_tag_stops_before_nix(self):
        original = self.lock.read_bytes()
        for tag in ("", "main", "v1..2", "v1&ref=main", "v1\nother"):
            with self.subTest(tag=tag):
                self.assertNotEqual(self.bump(tag).returncode, 0)
                self.assertEqual(original, self.lock.read_bytes())

    def test_rejects_ambiguous_pin(self):
        self.flake.write_text(self.flake.read_text() * 2)
        self.assertNotEqual(self.bump().returncode, 0)


if __name__ == "__main__":
    unittest.main()
