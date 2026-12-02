#!/usr/bin/env python3
"""Builds `realistic_terrain.hmod` on a machine with no access to the pinned SDK.

## Why this exists

`cargo horizon-mod build` fetches the SDK (the prebuilt game + the generated API
crate) from `https://github.com/horizon-rust/horizon/releases/download`. That
repository is not visible right now, so the download 404s and no `.hmod` can be
packed — here or in CI (see `docs/KNOWN-ISSUES.md` §1).

There is a supported way around it that fetches no SDK at all. In
`crates/cargo-horizon-mod/src/sdk_fetch.rs`, `game_tree()` returns early when the
mod's `horizon-mod-api` dependency is a **path** to `crates/horizon-mod-api` of a
Cargo workspace that also contains the project. In that case the tool builds
against that tree ("Building against the game checkout …") and never touches the
releases. No checksum, signature or `sdk.json` is written or forged anywhere.

So this script:

1. clones the source tree (by default the public mirror `rdbtCVS/horizon`, whose
   `crates/horizon-mod-vocab` is what `tools/sdk_parity.py` checks the mod's API
   use against — 15/15 shapes at the time of writing);
2. copies this repository into a throwaway folder inside that tree, with exactly
   one edit: the `horizon-mod-api` dependency points at the tree;
3. runs that tree's own `cargo horizon-mod build` there;
4. copies the packed `.hmod` back here.

Nothing in the repository is modified; everything happens under `target/`.

## What it cannot fix

- **The build will fail if the pinned API and the fetched tree disagree.** That
  is the honest outcome, not a script bug: the package would be unusable in game.
  The error names the item, and `tools/sdk_parity.py` reports the same drift
  before anything is compiled.
- **The package is "exact-build-only"** unless the tree matches
  `sdk-<pin>` of `horizon-mod.toml`: without a published surface the uses table
  cannot be scanned, so `cargo horizon-mod build` prints
  "note: no uses table packed … counts as made for build … only". The launcher
  then only offers it on that exact game build.
- **The wasm-std file cannot be rebuilt** (`-Zbuild-std` on a nightly), so the
  packager may refuse the package with "missing required inputs". If it does, the
  `.hmod` genuinely cannot be produced without the SDK release — the script says
  so instead of pretending.

## Usage (Windows)

    py tools\\build_hmod.py

Options: `--tree <folder>` (use an existing checkout instead of cloning),
`--keep-temp` (do not delete the scratch folder, for diagnosing a failure),
`--ref <branch>` (default `main`), `--no-rustup` (do not install the toolchain).

Needs: Python 3.9+, `git`, and `rustup`. The Rust toolchain is installed into a
**throwaway `RUSTUP_HOME`** under `target/`, so nothing outside this repository
changes and deleting `target/` removes all of it. Set `RT_KEEP_RUST=1` to keep it
between runs (saves the download).
"""

from __future__ import annotations

import argparse
import json
import os
import re
import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
TREE_URL = "https://github.com/rdbtCVS/horizon"
TOOLCHAIN_FILE = "tools/ci/rust-version"
MANIFEST = "horizon-mod.toml"
# The path the SDK refuses to be anything but (`check_sdk_dependency`): a mod that
# ships this spelling is "portable"; any other path makes the package exact-build-only.
SDK_PATH_SHAPE = ".horizon/sdk/api/crates"


class Failed(Exception):
    """A step that cannot continue; the message is what the user reads."""


def say(text: str) -> None:
    print(text, flush=True)


def step(number: int, total: int, text: str) -> None:
    say(f"\n[{number}/{total}] {text}")


def run(command: list[str], cwd: Path, env: dict[str, str] | None = None,
        what: str = "", capture: bool = False) -> str:
    """Runs a command, returning its stdout; a failure carries its stderr."""
    if what:
        say(f"  $ {what}")
    merged = dict(os.environ)
    merged.pop("RUSTC", None)
    merged.pop("RUSTC_WRAPPER", None)
    merged.update(env or {})
    try:
        done = subprocess.run(
            command,
            cwd=str(cwd),
            env=merged,
            stdout=subprocess.PIPE if capture else None,
            stderr=subprocess.PIPE,
            text=True,
            check=False,
        )
    except FileNotFoundError:
        raise Failed(
            f"{command[0]} was not found. Install it and run this script again."
        ) from None
    if done.returncode != 0:
        tail = (done.stderr or "").strip().splitlines()[-25:]
        raise Failed("\n".join(tail) or f"{command[0]} failed with no message")
    return (done.stdout or "") if capture else ""


def has(tool: str) -> bool:
    return shutil.which(tool) is not None


def check_manifest_pin() -> str:
    """The commit `horizon-mod.toml` pins, so the report can name it."""
    text = (ROOT / MANIFEST).read_text(encoding="utf-8")
    found = re.search(r'^\s*horizon\s*=\s*"([0-9a-f]{7,40})"', text, re.MULTILINE)
    return found.group(1) if found else "?"


def clone_tree(destination: Path, ref: str) -> None:
    """A blobless, single-branch clone: only what the build reads is fetched."""
    run(["git", "init", "--quiet", str(destination)], ROOT, what="git init")
    run(
        ["git", "-C", str(destination), "remote", "add", "origin", TREE_URL],
        ROOT,
        what=f"git remote add origin {TREE_URL}",
    )
    run(
        [
            "git", "-C", str(destination), "fetch", "--depth", "1",
            "--filter=blob:none", "origin", ref,
        ],
        ROOT,
        what=f"git fetch --depth 1 --filter=blob:none origin {ref}",
    )
    run(
        ["git", "-C", str(destination), "checkout", "--quiet", "--detach", "FETCH_HEAD"],
        ROOT,
        what="git checkout FETCH_HEAD",
    )


def make_workspace(tree: Path, scratch: Path) -> Path:
    """The tree plus this repository as a workspace member.

    The project has to be *inside* the tree: `sdk_fetch::game_tree` only returns
    the checkout when the project's path starts with the workspace root.
    """
    # Both go: an interrupted earlier run leaves the project copy inside the tree.
    for leftover in (scratch, tree / "realistic_terrain-build"):
        if leftover.exists():
            shutil.rmtree(leftover)
    project = tree / "realistic_terrain-build"
    shutil.copytree(
        ROOT,
        project,
        ignore=shutil.ignore_patterns("target", ".git", "_site", "__pycache__"),
    )

    cargo = project / "Cargo.toml"
    text = cargo.read_text(encoding="utf-8")
    pattern = re.compile(
        r'^\s*horizon-mod-api\s*=\s*\{\s*path\s*=\s*"[^"]*"\s*\}$', re.MULTILINE
    )
    if not pattern.search(text):
        raise Failed(
            "Cargo.toml no longer has the `horizon-mod-api = { path = ... }` line this "
            "script rewrites. Update tools/build_hmod.py."
        )
    replacement = (
        'horizon-mod-api = { path = "../../crates/horizon-mod-api" }\n'
        "# Rewritten by tools/build_hmod.py so cargo-horizon-mod builds against this\n"
        "# checkout (`sdk_fetch::game_tree`) instead of downloading the SDK."
    )
    cargo.write_text(pattern.sub(replacement, text, count=1), encoding="utf-8")

    workspace = tree / "Cargo.toml"
    text = workspace.read_text(encoding="utf-8")
    members = re.search(r"^members\s*=\s*\[(.*?)\]", text, re.MULTILINE | re.DOTALL)
    if members is None:
        raise Failed("the checkout's Cargo.toml has no workspace `members` list to extend")
    relative = project.relative_to(tree).as_posix()
    if f'"{relative}"' not in members.group(1):
        inside = members.group(1).rstrip()
        separator = "" if inside.endswith(",") or not inside.strip() else ","
        replacement = f'members = [{inside}{separator} "{relative}",\n]'
        text = text[: members.start()] + replacement + text[members.end():]
        workspace.write_text(text, encoding="utf-8")
    return project


def install_toolchain(tree: Path, rustup_home: Path) -> str:
    """The tree's pinned Rust, in `rustup_home`; returns its toolchain name."""
    version_file = tree / TOOLCHAIN_FILE
    if not version_file.is_file():
        raise Failed(f"the checkout has no {TOOLCHAIN_FILE}")
    pin = version_file.read_text(encoding="utf-8").strip()
    if not has("rustup"):
        raise Failed(
            "rustup is required (the checkout builds with a pinned toolchain, "
            f"{pin}). Install it from https://rustup.rs and run this script again."
        )
    env = {"RUSTUP_HOME": str(rustup_home)}
    run(
        ["rustup", "toolchain", "install", pin, "--profile", "minimal", "--no-self-update"],
        ROOT,
        env=env,
        what=f"rustup toolchain install {pin} (into target/, removable)",
    )
    return pin


def build(project: Path, scratch: Path, pin: str, rustup_home: Path,
          tool_directory: Path) -> tuple[int, str]:
    """`cargo horizon-mod build` from that tree; returns (exit code, output)."""
    command = ["rustup", "run", pin, "cargo", "horizon-mod", "build"]
    say(f"  $ {' '.join(command)}")
    env = dict(os.environ)
    env["PATH"] = os.pathsep.join(
        [str(tool_directory), env.get("PATH", "")]
    )
    env.pop("RUSTC", None)
    env.pop("RUSTC_WRAPPER", None)
    env["RUSTUP_HOME"] = str(rustup_home)
    env["CARGO_TARGET_DIR"] = str(scratch / "cargo-target")
    try:
        done = subprocess.run(
            command,
            cwd=str(project),
            env=env,
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
            text=True,
            check=False,
        )
    except FileNotFoundError:
        raise Failed("rustup disappeared between steps") from None
    output = done.stdout or ""
    for line in output.splitlines():
        say(f"  | {line}")
    return done.returncode, output


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(description="Build realistic_terrain.hmod without the SDK release.")
    parser.add_argument("--tree", help="an existing checkout of the Horizon source tree")
    parser.add_argument("--ref", default="main", help="branch of the mirror to clone (default main)")
    parser.add_argument("--keep-temp", action="store_true", help="keep the scratch folder")
    args = parser.parse_args(argv)

    total = 6
    pin = check_manifest_pin()
    scratch = ROOT / "target" / "hmod-build"
    rustup_home = ROOT / "target" / "rustup-home"

    say("realistic_terrain -> .hmod, without the pinned SDK release")
    say(f"  repository: {ROOT}")
    say(f"  pinned build: {pin}")

    try:
        step(1, total, "Checking the tools this needs")
        for tool in ("git", "cargo"):
            if not has(tool):
                raise Failed(f"{tool} is not on PATH")
        say(f"  python {sys.version.split()[0]}, git {run(['git', '--version'], ROOT, capture=True).strip()}")

        step(2, total, "Getting the source tree (this is the SDK, built from source)")
        tree = Path(args.tree).resolve() if args.tree else scratch / "horizon"
        if args.tree:
            if not (tree / "crates" / "horizon-mod-api").is_dir():
                raise Failed(f"{tree} is not a Horizon checkout (no crates/horizon-mod-api)")
            say(f"  using {tree}")
        else:
            clone_tree(tree, args.ref)
            say(f"  cloned {TREE_URL} ({args.ref}) into {tree}")

        # Before anything is added to that workspace: `cargo install` inside a
        # checkout with a member that does not exist yet fails on that member.
        tool_directory = scratch / "tool" / "bin"
        install_toolchain(tree, rustup_home)
        if not has("cargo-horizon-mod"):
            say("  cargo-horizon-mod is not installed; building it from that tree")
            pinned_rust = (tree / TOOLCHAIN_FILE).read_text(encoding="utf-8").strip()
            run(
                ["rustup", "run", pinned_rust, "cargo", "install",
                 "--path", str(tree / "crates" / "cargo-horizon-mod"),
                 "--locked", "--root", str(scratch / "tool")],
                ROOT,
                env={"RUSTUP_HOME": str(rustup_home)},
                what="cargo install --path <tree>/crates/cargo-horizon-mod --locked",
            )
            say(f"  installed into {tool_directory}")

        step(3, total, "Checking the API this mod uses against that tree")
        if not (ROOT / "tools" / "sdk_parity.py").is_file():
            say("  (tools/sdk_parity.py is missing; skipping the check)")
        else:
            run(
                [sys.executable, str(ROOT / "tools" / "sdk_parity.py"), "--pin", str(tree)],
                ROOT,
                what="python3 tools/sdk_parity.py --pin <tree>",
            )

        step(4, total, "Building the project against the tree (no SDK download)")
        project = make_workspace(tree, scratch)
        say(f"  scratch workspace: {project}")
        pin_rust = (tree / TOOLCHAIN_FILE).read_text(encoding="utf-8").strip()

        step(5, total, "Packing the .hmod")
        code, output = build(project, scratch, pin_rust, rustup_home, tool_directory)

        step(6, total, "Collecting the result")
        packed = project / "target" / "horizon-mod" / "realistic_terrain.hmod"
        exact_only = "no uses table packed" in output
        if code != 0 or not packed.is_file():
            say("\nThe build did not produce a package.")
            if "missing required inputs" in output:
                say(
                    "  It is the wasm standard library: the packager refuses a package whose\n"
                    "  slices lack it, and it can only be built with the SDK release\n"
                    "  (`-Zbuild-std`, a nightly). That release is what is unreachable, so the\n"
                    "  .hmod genuinely cannot be produced today — see docs/KNOWN-ISSUES.md §1."
                )
            else:
                say(
                    "  The output above is the reason. If it names an API item, the tree and\n"
                    "  the pin disagree: run tools/sdk_parity.py --pin <tree> --strict and fix\n"
                    "  src/ (or wait for the pinned release). Otherwise open an issue with the\n"
                    "  output."
                )
            if not args.keep_temp:
                say(f"  (the scratch folder is kept at {scratch} for this run)")
            return 1

        destination = ROOT / "target" / "horizon-mod" / "realistic_terrain.hmod"
        destination.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(packed, destination)
        size = destination.stat().st_size
        say(f"\n  OK: {destination}")
        say(f"      {size} bytes ({size / 1024 / 1024:.1f} MiB)")
        if exact_only:
            say(
                "      exact-build-only: no uses table was packed (no published surface to\n"
                f"      scan against), so the launcher offers it on build {pin} only."
            )
        else:
            say("      carries a uses table: portable across Nightlies while the API holds.")
        if not args.keep_temp and not os.environ.get("RT_KEEP_RUST"):
            say(f"      (the tree and toolchain stay in {scratch} and {rustup_home})")
        say("\n  Next: copy it into the launcher's mods folder, or see docs/KNOWN-ISSUES.md §2.")
        return 0
    except Failed as error:
        say(f"\nStopped: {error}")
        return 1
    finally:
        if args.keep_temp:
            say(f"\n(kept {scratch})")


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
