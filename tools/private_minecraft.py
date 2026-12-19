"""Build a personal Octopus executable from a locally installed Minecraft Java JAR.

No assets are downloaded or written outside ignored target/private. Do not
publish or share the executable or generated texture data.
"""

import argparse
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
PRIVATE = ROOT / "target" / "private"
PNG_PREFIX = "assets/minecraft/textures/block/"
FILENAME = re.compile(r"[a-z0-9_]+\.png")
VERSION = re.compile(r"[A-Za-z0-9._+-]{1,64}")
INPUT_ENV = "OCTOPUS_PRIVATE_MINECRAFT_INPUT"
MAX_PNG_BYTES = 1024 * 1024


def verified_client(jar: Path, version_metadata: Path) -> None:
    metadata = json.loads(version_metadata.read_text(encoding="utf-8-sig"))
    client = metadata.get("downloads", {}).get("client", {})
    checksum = client.get("sha1")
    if not isinstance(checksum, str) or not re.fullmatch(r"[0-9a-f]{40}", checksum):
        raise ValueError("The adjacent launcher metadata does not describe an official client")
    with jar.open("rb") as source:
        digest = hashlib.file_digest(source, "sha1").hexdigest()
    if digest != checksum or jar.stat().st_size != client.get("size"):
        raise ValueError("The JAR does not match the launcher client's checksum or size")


def stage_textures(jar: Path, folder: Path) -> str:
    with zipfile.ZipFile(jar) as source:
        version = json.loads(source.read("version.json"))["id"]
        if not isinstance(version, str) or not VERSION.fullmatch(version):
            raise ValueError("Invalid Minecraft Java version")
        seen = set()
        total = 0
        for entry in source.infolist():
            if not entry.filename.startswith(PNG_PREFIX):
                continue
            name = entry.filename[len(PNG_PREFIX) :]
            if not FILENAME.fullmatch(name):
                continue
            total += entry.file_size
            if name in seen or entry.file_size > MAX_PNG_BYTES or total > 16 * 1024 * 1024:
                raise ValueError("Unexpected duplicate or oversized block texture")
            seen.add(name)
            with (folder / name).open("xb") as output:
                output.write(source.read(entry))
        if not seen:
            raise ValueError("No original block textures found in the client")
    (folder / "version.txt").write_text(version, encoding="ascii")
    return version


def build(input_dir: Path, target_dir: Path) -> Path:
    env = os.environ.copy()
    env[INPUT_ENV] = str(input_dir)
    result = subprocess.run(
        [
            "cargo", "build", "--offline", "--locked", "--release", "--bin", "octopus",
            "--target-dir", str(target_dir), "--message-format=json-render-diagnostics",
        ],
        cwd=ROOT,
        env=env,
        capture_output=True,
        encoding="utf-8",
        errors="replace",
    )
    if result.returncode:
        if result.stderr:
            print(result.stderr.rstrip(), file=sys.stderr)
        for line in result.stdout.splitlines():
            message = json.loads(line)
            if message.get("reason") == "compiler-message":
                print(message["message"].get("rendered") or message["message"]["message"], file=sys.stderr)
        raise RuntimeError("Private compilation failed")
    binaries = [
        Path(message["executable"]).resolve(strict=True)
        for message in map(json.loads, result.stdout.splitlines())
        if message.get("reason") == "compiler-artifact"
        and message["target"]["kind"] == ["bin"]
        and message["target"]["name"] == "octopus"
        and message.get("executable")
    ]
    if len(binaries) != 1 or not binaries[0].is_relative_to(target_dir.resolve()):
        raise RuntimeError("Cargo did not produce a single executable inside the private build directory")
    return binaries[0]


def verify(executable: Path, version: str) -> dict:
    label = subprocess.check_output([str(executable), "--version"], cwd=ROOT, encoding="utf-8")
    if not label.startswith("octopus-private "):
        raise RuntimeError("This executable is not the private edition")
    # No world is created, loaded or written by this check. No pack flag:
    # the result must verify what a normal double-click actually uses.
    info = json.loads(
        subprocess.check_output([str(executable), "--texture-info"], cwd=ROOT, encoding="utf-8")
    )
    if (
        info.get("source") != "embedded-minecraft"
        or info.get("minecraft_version") != version
        or info.get("bound_faces") != info.get("expected_faces")
        or info.get("complete_blocks", 0) * 6 != info.get("expected_faces")
        or info.get("missing_faces") != 0
        or info.get("external_faces") != 0
        or info.get("warnings") != 0
    ):
        raise RuntimeError("Minecraft default texture coverage is incomplete or an external pack is active")
    return info


def main(args=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("jar", type=Path, help="Local installed vanilla client JAR")
    parser.add_argument("--version-metadata", type=Path, help="Matching launcher JSON (defaults to adjacent)")
    options = parser.parse_args(args)
    try:
        jar = options.jar.resolve(strict=True)
        meta = options.version_metadata or jar.with_suffix(".json")
        verified_client(jar, meta)
        PRIVATE.mkdir(parents=True, exist_ok=True)
        if PRIVATE.resolve() != PRIVATE or not PRIVATE.is_relative_to(ROOT):
            raise ValueError("The private build directory is redirected outside the checkout")
        target = PRIVATE / "build"
        with tempfile.TemporaryDirectory(prefix="minecraft-input-", dir=PRIVATE) as scratch:
            stage = Path(scratch)
            version = stage_textures(jar, stage)
            executable = build(stage, target)
            info = verify(executable, version)
            release = PRIVATE / f"octopus-minecraft-{version}{executable.suffix}"
            incoming = stage / release.name
            shutil.copy2(executable, incoming)
            incoming.replace(release)
        print(json.dumps({"executable": str(release), **info}, ensure_ascii=False))
        return 0
    except (OSError, ValueError, RuntimeError, subprocess.CalledProcessError, zipfile.BadZipFile) as error:
        print(f"error: {error}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    raise SystemExit(main())
