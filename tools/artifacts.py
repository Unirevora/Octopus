"""Use Cargo's existing release build for local packages and deterministic QA scenes."""

import argparse
import hashlib
import importlib.util
import io
import json
import os
import re
import struct
import subprocess
import sys
import zipfile
from pathlib import Path

from project_layout import CARGO_TARGET, PACKAGES, QA, ROOT, inside, layout

FONTS = ROOT / "assets" / "fonts"
PRIVATE_ATLAS_MARKER = b"OCTOPUS_PRIVATE_MINECRAFT_TEXTURES_V1\0"
SCENES = {
    # (headless view, time, glyph mode)
    "play": ("play", "16.8", "octant"),
    "inventory": ("inventory", "16.8", "octant"),
    "stairs": ("stairs", "16.8", "octant"),
    "fixtures": ("fixtures", "16.8", "octant"),
    "command": ("command", "16.8", "octant"),
    "dawn": ("play", "6", "octant"),
    "sunset": ("play", "18.2", "octant"),
    "night": ("play", "0", "octant"),
    "braille": ("play", "16.8", "braille"),
    **{
        view: (view, "16.8", "octant")
        for view in ("title", "settings", "help", "pause", "confirm")
    },
}


def sha256(payload: bytes) -> str:
    return hashlib.sha256(payload).hexdigest()


def build_executable() -> Path:
    # Cargo reports the actual binary, including the target triple when a
    # toolchain/config specifies one. Never guess from a glob of older builds.
    child_env = os.environ.copy()
    child_env.pop("OCTOPUS_PRIVATE_MINECRAFT_INPUT", None)
    result = subprocess.run(
        [
            "cargo", "build", "--locked", "--release", "--bin", "octopus",
            "--target-dir", str(CARGO_TARGET), "--message-format=json-render-diagnostics",
        ],
        cwd=ROOT,
        env=child_env,
        stdout=subprocess.PIPE,
        encoding="utf-8",
        check=True,
    )
    binaries = [
        message["executable"]
        for message in map(json.loads, result.stdout.splitlines())
        if message.get("reason") == "compiler-artifact"
        and message["target"]["kind"] == ["bin"]
        and message["target"]["name"] == "octopus"
        and message.get("executable")
    ]
    if len(binaries) != 1:
        raise RuntimeError(f"Cargo reported {len(binaries)} Octopus executables")
    executable = Path(binaries[0]).resolve(strict=True)
    if not executable.is_relative_to(CARGO_TARGET.resolve()):
        raise RuntimeError("Cargo reported an executable outside target/cargo")
    if executable.is_relative_to(inside(ROOT / "target", "private").resolve()):
        raise RuntimeError("Refusing to package a private build")
    return executable


def windows_architecture(data: bytes) -> str:
    invalid = "The binary is not a supported Windows PE executable"
    if len(data) < 64 or data[:2] != b"MZ":
        raise ValueError(invalid)
    offset = struct.unpack_from("<I", data, 0x3C)[0]
    if data[offset : offset + 4] != b"PE\0\0" or offset + 6 > len(data):
        raise ValueError(invalid)
    machine = struct.unpack_from("<H", data, offset + 4)[0]
    architecture = {0x014C: "x86", 0x8664: "x64", 0xAA64: "arm64"}.get(machine)
    if architecture is None:
        raise ValueError(f"{invalid} (machine 0x{machine:04x})")
    return architecture


def write_windows_package(
    output: Path, binary: bytes, version: str, fonts: Path, *, release: bool = False
) -> Path:
    """Keep local packages content-addressed, with stable download names for releases."""
    if not re.fullmatch(r"[0-9]+\.[0-9]+\.[0-9]+(?:[-+][a-zA-Z0-9.-]+)*", version):
        raise ValueError("Unexpected Octopus version")
    if PRIVATE_ATLAS_MARKER in binary:
        raise ValueError("A private Minecraft build cannot enter a distributable package")
    architecture = windows_architecture(binary)
    contents = {
        "OCTOPUS.exe": binary,
        "FONT-NOTICE.txt": (fonts / "NOTICE.txt").read_bytes(),
        "FONT-OFL.txt": (fonts / "OFL.txt").read_bytes(),
    }

    # Fixed entry order/time/permissions. An unchanged build + font notices
    # yields an identical ZIP using the same Python/zlib version.
    buffer = io.BytesIO()
    with zipfile.ZipFile(buffer, mode="w") as archive:
        for name, data in sorted(contents.items()):
            entry = zipfile.ZipInfo(name)
            entry.create_system = 3
            entry.external_attr = 0o100644 << 16
            archive.writestr(entry, data, compress_type=zipfile.ZIP_DEFLATED, compresslevel=6)
    packed = buffer.getvalue()
    checksum = sha256(packed)
    variant = "" if release else "-snapshot"
    stem = f"octopus-{version}{variant}-windows-{architecture}"
    path = output / f"{stem}-{checksum[:12]}"
    name = stem if release else path.name
    outputs = {
        **contents,
        f"{name}.zip": packed,
        f"{name}.zip.sha256": f"{checksum}  {name}.zip\n".encode("ascii"),
    }

    try:
        path.mkdir(parents=True)
    except FileExistsError:
        if not path.is_symlink() and path.is_dir() and all(
            (path / key).is_file()
            and not (path / key).is_symlink()
            and (path / key).read_bytes() == data
            for key, data in outputs.items()
        ):
            return path
        raise FileExistsError(f"{path} already exists with different or incomplete contents")
    for key, data in outputs.items():
        with (path / key).open("xb") as file:
            file.write(data)
    return path


def run_name(name: str) -> str:
    if not re.fullmatch(r"[a-zA-Z0-9][a-zA-Z0-9_-]{0,63}", name):
        raise ValueError("Use 1-64 letters, digits, hyphens or underscores for the run name")
    return name


def capture_scenes(args: argparse.Namespace) -> Path:
    run = run_name(args.run)
    if importlib.util.find_spec("PIL") is None:
        raise RuntimeError("Screenshot capture requires Pillow (python -m pip install Pillow)")
    if not 80 <= args.cols <= 500 or not 24 <= args.rows <= 180:
        raise ValueError("Use 80-500 columns and 24-180 rows")
    output = inside(QA, "screenshots", f"capture-{run}")
    if output.exists():
        raise FileExistsError(f"{output} already exists; choose a new --run name")
    exe = build_executable()
    output.mkdir(parents=True)
    for scene in dict.fromkeys(args.scene or ("play", "inventory", "command")):
        view, time, glyphs = SCENES[scene]
        ansi = output / f"screenshot-{scene}.ansi"
        png = output / f"screenshot-{scene}.png"
        size = ["--cols", str(args.cols), "--rows", str(args.rows)]
        subprocess.run(
            [
                str(exe), "--render-ansi", str(ansi), "--no-save", "--texture-pack", "none",
                *size, "--view", view, "--time", time, "--glyphs", glyphs, "--seed", args.seed,
            ],
            cwd=ROOT,
            check=True,
        )
        subprocess.run(
            [
                sys.executable, str(ROOT / "tools" / "ansi_to_png.py"), "-i", str(ansi),
                "-o", str(png), *size, "--font", str(FONTS / "CascadiaMonoNF-Regular.ttf"),
            ],
            cwd=ROOT,
            check=True,
        )
    return output


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    package = commands.add_parser("package", help="package the Windows executable locally")
    package.add_argument(
        "--release", action="store_true",
        help="use stable release filenames for the ZIP and checksum, without publishing",
    )
    commands.add_parser("paths", help="print the canonical generated-file locations")
    capture = commands.add_parser("capture", help="save ANSI and PNG scenes under target/artifacts/qa")
    capture.add_argument("--run", required=True, help="name of this new screenshot run")
    capture.add_argument("--scene", action="append", choices=SCENES)
    capture.add_argument("--seed", default="100")
    capture.add_argument("--cols", default=160, type=int)
    capture.add_argument("--rows", default=45, type=int)
    args = parser.parse_args()
    try:
        if args.command == "package":
            if sys.platform != "win32":
                raise RuntimeError("Run Windows packaging on Windows")
            exe = build_executable()
            version = subprocess.check_output(
                [str(exe), "--version"], cwd=ROOT, encoding="utf-8"
            ).strip()
            label, number = version.split(maxsplit=1)
            if label != "octopus":
                raise RuntimeError("Unexpected binary version output")
            print(write_windows_package(PACKAGES, exe.read_bytes(), number, FONTS, release=args.release))
        elif args.command == "paths":
            for name, path in layout().items():
                print(f"{name}={path}")
        else:
            print(capture_scenes(args))
        return 0
    except (OSError, RuntimeError, ValueError, subprocess.CalledProcessError) as error:
        print(f"error: {error}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    raise SystemExit(main())
