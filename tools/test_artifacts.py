import io
from argparse import Namespace
import struct
import tempfile
import unittest
import zipfile
from pathlib import Path
from unittest.mock import patch

import artifacts
import project_layout


class ArtifactTests(unittest.TestCase):
    def test_layout_separates_builds_packages_qa_private_and_archive(self):
        paths = project_layout.layout()
        self.assertEqual(paths["cargo"], project_layout.ROOT / "target" / "cargo")
        self.assertEqual(paths["packages"], project_layout.ROOT / "target" / "artifacts" / "packages")
        self.assertEqual(paths["qa"], project_layout.ROOT / "target" / "artifacts" / "qa")
        self.assertEqual(paths["private"], project_layout.ROOT / "target" / "private")
        self.assertEqual(paths["archive"], project_layout.ROOT / "archive")

    def test_inside_rejects_path_traversal(self):
        with tempfile.TemporaryDirectory() as scratch:
            with self.assertRaises(ValueError):
                project_layout.inside(Path(scratch), "..", "outside")

    def test_package_is_separate_repeatable_and_license_is_included(self):
        with tempfile.TemporaryDirectory() as scratch:
            root = Path(scratch)
            font_dir = root / "fonts"
            font_dir.mkdir()
            (font_dir / "NOTICE.txt").write_bytes(b"Font copyright")
            (font_dir / "OFL.txt").write_bytes(b"Font license")
            binary = bytearray(132)
            binary[:2] = b"MZ"
            struct.pack_into("<I", binary, 0x3C, 0x70)
            binary[0x70:0x74] = bytes((80, 69, 0, 0))
            struct.pack_into("<H", binary, 0x74, 0x8664)

            out = artifacts.write_windows_package(root / "output", bytes(binary), "1.2.3", font_dir)
            self.assertEqual(out.parent, root / "output")
            self.assertIn("1.2.3-snapshot-windows-x64-", out.name)
            self.assertEqual((out / "OCTOPUS.exe").read_bytes(), binary)
            packed = (out / f"{out.name}.zip").read_bytes()
            with zipfile.ZipFile(io.BytesIO(packed)) as outer:
                self.assertEqual(set(outer.namelist()), {"OCTOPUS.exe", "FONT-NOTICE.txt", "FONT-OFL.txt"})
                self.assertEqual(outer.read("OCTOPUS.exe"), binary)
                self.assertEqual(outer.read("FONT-OFL.txt"), b"Font license")
            self.assertEqual(artifacts.write_windows_package(root / "output", bytes(binary), "1.2.3", font_dir), out)
            release = artifacts.write_windows_package(
                root / "output", bytes(binary), "1.2.3", font_dir, release=True
            )
            self.assertNotEqual(release, out)
            filename = "octopus-1.2.3-windows-x64.zip"
            self.assertEqual((release / filename).read_bytes(), packed)
            self.assertEqual(
                (release / f"{filename}.sha256").read_bytes(),
                f"{artifacts.sha256(packed)}  {filename}\n".encode("ascii"),
            )
            (out / "OCTOPUS.exe").write_bytes(b"modified file")
            with self.assertRaisesRegex(FileExistsError, "already exists"):
                artifacts.write_windows_package(root / "output", bytes(binary), "1.2.3", font_dir)
            self.assertEqual((out / "OCTOPUS.exe").read_bytes(), b"modified file")

    def test_embedded_minecraft_binary_cannot_be_packaged_even_if_renamed(self):
        with tempfile.TemporaryDirectory() as scratch:
            root = Path(scratch)
            fonts = root / "fonts"
            fonts.mkdir()
            (fonts / "NOTICE.txt").write_bytes(b"notice")
            (fonts / "OFL.txt").write_bytes(b"license")
            binary = bytearray(132)
            binary[:2] = b"MZ"
            struct.pack_into("<I", binary, 0x3C, 0x70)
            binary[0x70:0x74] = b"PE\0\0"
            struct.pack_into("<H", binary, 0x74, 0x8664)
            binary.extend(b"OCTOPUS_PRIVATE_MINECRAFT_TEXTURES_V1\0")
            with self.assertRaisesRegex(ValueError, "private"):
                artifacts.write_windows_package(root / "output", bytes(binary), "1.2.3", fonts)
            self.assertFalse((root / "output").exists())

    def test_invalid_executable_is_not_packaged_as_windows(self):
        with self.assertRaisesRegex(ValueError, "Windows PE"):
            artifacts.windows_architecture(b"not an executable")

    def test_capture_rejects_excess_columns_before_invoking_cargo(self):
        args = Namespace(run="qa-width-edge-unit-test", cols=501, rows=180)
        with (
            patch("artifacts.importlib.util.find_spec", return_value=object()),
            patch("artifacts.build_executable", side_effect=AssertionError("build reached")),
        ):
            with self.assertRaisesRegex(ValueError, "80-500 columns"):
                artifacts.capture_scenes(args)
            args.cols = 500
            with self.assertRaisesRegex(AssertionError, "build reached"):
                artifacts.capture_scenes(args)

    def test_run_name_cannot_escape_qa_directory(self):
        self.assertEqual(artifacts.run_name("december-19_ok"), "december-19_ok")
        for bad in ("", "..", "prefix/child", r"..\\child", "é", "x" * 65):
            with self.subTest(name=bad), self.assertRaises(ValueError):
                artifacts.run_name(bad)


if __name__ == "__main__":
    unittest.main()
