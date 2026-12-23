"""Canonical paths for generated Octopus files."""

from pathlib import Path


ROOT = Path(__file__).resolve().parent.parent
TARGET = ROOT / "target"
CARGO_TARGET = TARGET / "cargo"
ARTIFACTS = TARGET / "artifacts"
PACKAGES = ARTIFACTS / "packages"
QA = ARTIFACTS / "qa"
PRIVATE = TARGET / "private"
ARCHIVE = ROOT / "archive"


def inside(root: Path, *parts: str) -> Path:
    """Return a path below *root*, refusing traversal or redirection."""

    path = root.joinpath(*parts)
    if not path.resolve().is_relative_to(root.resolve()):
        raise ValueError(f"Refusing output outside {root}: {path}")
    return path


def layout() -> dict[str, Path]:
    """Return the public generated-file layout."""

    return {
        "cargo": CARGO_TARGET,
        "packages": PACKAGES,
        "qa": QA,
        "private": PRIVATE,
        "archive": ARCHIVE,
    }
