#!/usr/bin/env python3
"""Differential equivalence of semantic code detection against a reference commit.

Runs `tests/semantic_equivalence.rs` (the test of the working tree, copied into a temporary git
worktree of the reference commit) on both versions and compares their outputs byte for byte.
Exits 0 when they are identical, 1 with the first differing lines otherwise.

    python3 scripts/semantic-equivalence/compare.py --reference 99efa92

The reference must have `semantic::find` and `mask::mask_with` (Faz 02A onward); the commit
before the detection optimization is 99efa92. Nothing in the repository is changed: the
worktree and the outputs are under a temporary directory, removed at the end.
"""

import argparse
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

TEST = "tests/semantic_equivalence.rs"


def run_test(tree: Path, output: Path, target_dir: Path) -> None:
    env = dict(os.environ, SEMANTIC_EQUIVALENCE_OUT=str(output), CARGO_TARGET_DIR=str(target_dir))
    command = [
        "cargo", "test", "--release", "--locked", "--test", "semantic_equivalence",
        "--", "--ignored", "--exact", "semantic_equivalence_output", "--nocapture",
    ]
    result = subprocess.run(command, cwd=tree, env=env, capture_output=True, text=True)
    if result.returncode != 0:
        sys.stderr.write(result.stdout + result.stderr)
        sys.exit(f"the test failed in {tree}")
    for line in result.stdout.splitlines():
        if line.startswith("semantic equivalence:"):
            print(f"{tree.name}: {line}")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--reference", required=True, help="the commit to compare with")
    parser.add_argument("--keep", action="store_true", help="keep the temporary directory")
    args = parser.parse_args()

    repo = Path(subprocess.check_output(["git", "rev-parse", "--show-toplevel"], text=True).strip())
    reference = subprocess.check_output(
        ["git", "rev-parse", "--verify", f"{args.reference}^{{commit}}"], cwd=repo, text=True
    ).strip()
    work = Path(tempfile.mkdtemp(prefix="veylog-semantic-equivalence-"))
    old_tree = work / "reference"
    try:
        subprocess.run(
            ["git", "worktree", "add", "--quiet", "--detach", str(old_tree), reference],
            cwd=repo, check=True,
        )
        shutil.copyfile(repo / TEST, old_tree / TEST)
        new_output, old_output = work / "working-tree.txt", work / "reference.txt"
        run_test(repo, new_output, work / "target-working-tree")
        run_test(old_tree, old_output, work / "target-reference")

        new_lines = new_output.read_bytes().splitlines()
        old_lines = old_output.read_bytes().splitlines()
        differences = [
            (index, old, new)
            for index, (old, new) in enumerate(zip(old_lines, new_lines))
            if old != new
        ]
        if len(new_lines) != len(old_lines):
            print(f"different numbers of lines: reference {len(old_lines)}, working tree {len(new_lines)}")
            sys.exit(1)
        if differences:
            print(f"{len(differences)} of {len(new_lines)} texts differ; the first ones:")
            for index, old, new in differences[:5]:
                print(f"  reference    {old.decode(errors='replace')}")
                print(f"  working tree {new.decode(errors='replace')}")
            sys.exit(1)
        print(f"identical: {len(new_lines)} texts, reference {reference[:12]}")
    finally:
        subprocess.run(["git", "worktree", "remove", "--force", str(old_tree)], cwd=repo)
        if args.keep:
            print(f"kept: {work}")
        else:
            shutil.rmtree(work, ignore_errors=True)


if __name__ == "__main__":
    main()
