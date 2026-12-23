import json
import os
from pathlib import Path
import re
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
        self.lock.write_text(json.dumps({"root": "root", "version": 7, "nodes": {
            "root": {"inputs": {"meloetta": "meloetta_2", "bonsly-private": "bonsly-private"}},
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
if os.getenv("TRANSITIVE"):
    node["inputs"] = {"nixpkgs": "nixpkgs_2"}
    data["nodes"]["nixpkgs_2"] = {
        "original": {"ref": "nixpkgs-unstable"},
        "locked": {"rev": "d"*40},
    }
if os.getenv("DRIFT") == "1":
    data["nodes"]["bonsly-private"]["locked"]["rev"] = "changed"
elif os.getenv("DRIFT") == "root":
    data["nodes"]["nixpkgs"] = {"locked": {"rev": "changed"}}
json.dump(data, open("flake.lock", "w"))
""")
        nix.chmod(0o755)

    def bump(self, tag="v2-rc.1", drift="", transitive=""):
        return subprocess.run(
            [sys.executable, SCRIPT, tag], cwd=self.cwd,
            env=dict(
                os.environ,
                PATH=f"{self.cwd}:{os.environ['PATH']}",
                DRIFT=drift,
                TRANSITIVE=transitive,
            ),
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

    def test_missing_pin_stops_before_nix(self):
        self.flake.write_text('other.url = "github:NixOS/nixpkgs/v1";\n')
        original = self.lock.read_bytes()
        self.assertNotEqual(self.bump().returncode, 0)
        self.assertEqual(original, self.lock.read_bytes())

    def test_path_pin_becomes_tag_ref(self):
        self.flake.write_text(
            '    meloetta.url = "github:monzey/meloetta/v0.0.3";\n'
            '    bonsly-private.url = "github:monzey/bonsly-private";\n'
        )
        result = self.bump()
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(
            self.flake.read_text(),
            '    meloetta.url = "github:monzey/meloetta?ref=refs/tags/v2-rc.1";\n'
            '    bonsly-private.url = "github:monzey/bonsly-private";\n',
        )

    def test_short_query_ref_is_normalized(self):
        self.flake.write_text('meloetta.url = "github:monzey/meloetta?ref=v1";\n')
        result = self.bump()
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(
            self.flake.read_text(),
            'meloetta.url = "github:monzey/meloetta?ref=refs/tags/v2-rc.1";\n',
        )

    def test_allows_meloetta_closure_only(self):
        self.lock.write_text(json.dumps({"root": "root", "version": 7, "nodes": {
            "root": {"inputs": {
                "meloetta": "meloetta_2",
                "nixpkgs": "nixpkgs",
                "comin": "comin",
                "bonsly-private": "bonsly-private",
            }},
            "meloetta_2": {
                "original": {"ref": "refs/tags/v1"},
                "locked": {"rev": "a"*40},
                "inputs": {"nixpkgs": "nixpkgs_2"},
            },
            "nixpkgs_2": {"locked": {"rev": "n"*40}},
            "nixpkgs": {"locked": {"rev": "p"*40}},
            "comin": {"inputs": {"nixpkgs": ["nixpkgs"]}, "locked": {"rev": "c"*40}},
            "bonsly-private": {"locked": {"rev": "private"}},
        }}))
        result = self.bump(transitive="1")
        self.assertEqual(result.returncode, 0, result.stderr)
        nodes = json.loads(self.lock.read_text())["nodes"]
        self.assertEqual(nodes["nixpkgs_2"]["locked"]["rev"], "d"*40)
        self.assertEqual(nodes["nixpkgs"]["locked"]["rev"], "p"*40)
        self.assertEqual(nodes["comin"]["inputs"]["nixpkgs"], ["nixpkgs"])
        self.assertEqual(nodes["bonsly-private"]["locked"]["rev"], "private")
        self.assertNotEqual(self.bump(drift="root", transitive="1").returncode, 0)

    def test_workflow_contract(self):
        workflow = (ROOT / ".github/workflows/bump-bonsly.yml").read_text()
        self.assertIn("tags: ['v*']", workflow)
        self.assertIn("workflow_dispatch:", workflow)
        self.assertIn("BONSLY_BUMP_TOKEN", workflow)
        self.assertIn("working-directory: bonsly\n", workflow)
        self.assertIn("            flake.nix\n            flake.lock\n", workflow)
        self.assertNotIn("nixos/flake.nix", workflow)
        self.assertNotIn("nixos/flake.lock", workflow)
        self.assertNotIn("gh pr merge", workflow)
        self.assertNotRegex(workflow, r"(?i)auto-merge")
        uses = re.findall(r"uses:\s*(\S+)", workflow)
        self.assertTrue(uses)
        for action in uses:
            self.assertRegex(action, r"^[\w.-]+/[\w.-]+@[0-9a-f]{40}$")
        self.assertIn(
            "peter-evans/create-pull-request@197560e40247a4a511e4a792e6dbcfbcabd37b03",
            workflow,
        )


if __name__ == "__main__":
    unittest.main()
