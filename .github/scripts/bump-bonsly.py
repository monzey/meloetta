"""Run from the nixos directory of a clean Bonsly checkout."""

import json
from pathlib import Path
import re
import subprocess
import sys

QUERY_REF = re.compile(
    r"((?:git\+(?:ssh://(?:git@)?|https://)github\.com/|github:)monzey/meloetta"
    r"(?:\.git)?\?ref=)(?:refs/tags/)?v[^\"&\s]+(?=[\"&])"
)
PATH_REF = re.compile(r"github:monzey/meloetta/v[^\"'\s?#/]+(?=[\"'\s]|$)")


def fail(message):
    sys.exit(message)


def rewrite(source, ref):
    hits = [("query", match) for match in QUERY_REF.finditer(source)]
    hits += [("path", match) for match in PATH_REF.finditer(source)]
    if len(hits) != 1:
        fail("Référence Meloetta absente ou ambiguë")
    kind, match = hits[0]
    if kind == "query":
        replacement = match.group(1) + ref
    else:
        replacement = f"github:monzey/meloetta?ref={ref}"
    return source[: match.start()] + replacement + source[match.end() :]


def load_lock(path):
    try:
        document = json.loads(path.read_text())
    except (OSError, json.JSONDecodeError):
        fail("Résolution Meloetta incorrecte")
    nodes = document.get("nodes") if isinstance(document, dict) else None
    if not isinstance(nodes, dict) or document.get("root") not in nodes:
        fail("Résolution Meloetta incorrecte")
    return document


def resolve_input(document, spec, depth=0):
    if depth > 24:
        return None
    nodes = document["nodes"]
    if isinstance(spec, str):
        return spec if spec in nodes else None
    if not isinstance(spec, list) or not spec or not all(isinstance(part, str) for part in spec):
        return None
    current_inputs = nodes[document["root"]].get("inputs") or {}
    current = None
    for part in spec:
        current = resolve_input(document, current_inputs.get(part), depth + 1)
        if current is None:
            return None
        current_inputs = nodes[current].get("inputs") or {}
    return current


def closure(document, start):
    nodes = document["nodes"]
    seen = set()
    stack = [start]
    while stack:
        key = stack.pop()
        if not isinstance(key, str) or key in seen or key not in nodes:
            continue
        seen.add(key)
        for spec in (nodes[key].get("inputs") or {}).values():
            resolved = resolve_input(document, spec)
            if resolved and resolved not in seen:
                stack.append(resolved)
    return seen


def root_inputs(document):
    inputs = document["nodes"][document["root"]].get("inputs")
    if not isinstance(inputs, dict) or "meloetta" not in inputs:
        fail("Référence Meloetta absente ou ambiguë")
    return inputs


def assert_lock(before, after, ref):
    if {key: value for key, value in before.items() if key != "nodes"} != {
        key: value for key, value in after.items() if key != "nodes"
    }:
        fail("Modification hors périmètre Meloetta")

    before_inputs = root_inputs(before)
    after_inputs = root_inputs(after)
    if set(before_inputs) != set(after_inputs):
        fail("Modification hors périmètre Meloetta")

    protected = set()
    for name, spec in before_inputs.items():
        if name == "meloetta":
            continue
        if spec != after_inputs[name]:
            fail("Modification hors périmètre Meloetta")
        key = resolve_input(before, spec)
        if key:
            protected |= closure(before, key)
    for key in protected:
        if before["nodes"].get(key) != after["nodes"].get(key):
            fail("Modification hors périmètre Meloetta")

    old_key = resolve_input(before, before_inputs["meloetta"])
    new_key = resolve_input(after, after_inputs["meloetta"])
    if old_key is None or new_key is None:
        fail("Résolution Meloetta incorrecte")
    target = after["nodes"][new_key]
    original = target.get("original") if isinstance(target.get("original"), dict) else {}
    locked = target.get("locked") if isinstance(target.get("locked"), dict) else {}
    if original.get("ref") != ref or not locked.get("rev"):
        fail("Résolution Meloetta incorrecte")

    old_closure = closure(before, old_key)
    new_closure = closure(after, new_key)
    for key in before["nodes"]:
        if key not in after["nodes"] and (key in protected or key not in old_closure):
            fail("Modification hors périmètre Meloetta")
    for key, node in after["nodes"].items():
        if key == after["root"] or key in protected:
            continue
        if key not in new_closure and before["nodes"].get(key) != node:
            fail("Modification hors périmètre Meloetta")

    before_root = json.loads(json.dumps(before["nodes"][before["root"]]))
    after_root = json.loads(json.dumps(after["nodes"][after["root"]]))
    before_root.get("inputs", {}).pop("meloetta", None)
    after_root.get("inputs", {}).pop("meloetta", None)
    if before_root != after_root:
        fail("Modification hors périmètre Meloetta")


def main():
    if len(sys.argv) != 2:
        fail("Tag de version v* invalide")
    tag = sys.argv[1]
    if not re.fullmatch(r"v[A-Za-z0-9._+-]*", tag):
        fail("Tag de version v* invalide")
    if subprocess.run(["git", "check-ref-format", f"refs/tags/{tag}"]).returncode != 0:
        fail("Tag de version v* invalide")

    flake = Path("flake.nix")
    lock = Path("flake.lock")
    ref = f"refs/tags/{tag}"
    try:
        updated = rewrite(flake.read_text(), ref)
    except OSError:
        fail("Référence Meloetta absente ou ambiguë")
    before = load_lock(lock)
    flake.write_text(updated)
    if subprocess.run(["nix", "flake", "update", "meloetta"]).returncode != 0:
        fail("Résolution Meloetta incorrecte")
    after = load_lock(lock)
    assert_lock(before, after, ref)
    if flake.read_text() != updated:
        fail("Modification hors périmètre Meloetta")


if __name__ == "__main__":
    main()
