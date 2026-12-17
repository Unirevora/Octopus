#!/usr/bin/env python3
"""Convert raw ANSI terminal frames into high-fidelity PNG screenshots."""

from __future__ import annotations

import argparse
import math
import os
import re
import sys
import unicodedata
from dataclasses import dataclass, field, replace
from pathlib import Path
from typing import Sequence

from PIL import Image, ImageChops, ImageDraw, ImageFont

RGB = tuple[int, int, int]

DEFAULT_FG: RGB = (204, 204, 204)
DEFAULT_BG: RGB = (0, 0, 0)
ANSI_PALETTE: tuple[RGB, ...] = (
    (0, 0, 0),
    (128, 0, 0),
    (0, 128, 0),
    (128, 128, 0),
    (0, 0, 128),
    (128, 0, 128),
    (0, 128, 128),
    (192, 192, 192),
    (128, 128, 128),
    (255, 0, 0),
    (0, 255, 0),
    (255, 255, 0),
    (0, 0, 255),
    (255, 0, 255),
    (0, 255, 255),
    (255, 255, 255),
)

TITLE_BG: RGB = (27, 31, 37)
TITLE_FG: RGB = (216, 222, 231)
TITLE_LINE: RGB = (56, 63, 74)

MAX_COLS = 2048
MAX_ROWS = 1024
MAX_IMAGE_SIDE = 32768
MAX_IMAGE_PIXELS = 100_000_000

SHADE_GLYPHS = frozenset("░▒▓")
BRAILLE_FIRST = 0x2800
BRAILLE_LAST = 0x28FF
BRAILLE_GRID_TO_BIT = (0, 3, 1, 4, 2, 5, 6, 7)
OCTANT_MASK_TO_CHAR: dict[int, str] = {
    0x00: " ", 0x01: "\U0001cea8", 0x02: "\U0001ceab", 0x04: "\U0001cd00",
    0x05: "\u2598", 0x06: "\U0001cd01", 0x07: "\U0001cd02", 0x08: "\U0001cd03",
    0x09: "\U0001cd04", 0x0A: "\u259d", 0x0B: "\U0001cd05", 0x0C: "\U0001cd06",
    0x0D: "\U0001cd07", 0x0E: "\U0001cd08", 0x0F: "\u2580", 0x10: "\U0001cd09",
    0x11: "\U0001cd0a", 0x12: "\U0001cd0b", 0x13: "\U0001cd0c", 0x15: "\U0001cd0d",
    0x16: "\U0001cd0e", 0x17: "\U0001cd0f", 0x18: "\U0001cd10", 0x19: "\U0001cd11",
    0x1A: "\U0001cd12", 0x1B: "\U0001cd13", 0x1C: "\U0001cd14", 0x1D: "\U0001cd15",
    0x1E: "\U0001cd16", 0x1F: "\U0001cd17", 0x20: "\U0001cd18", 0x21: "\U0001cd19",
    0x22: "\U0001cd1a", 0x23: "\U0001cd1b", 0x24: "\U0001cd1c", 0x25: "\U0001cd1d",
    0x26: "\U0001cd1e", 0x27: "\U0001cd1f", 0x29: "\U0001cd20", 0x2A: "\U0001cd21",
    0x2B: "\U0001cd22", 0x2C: "\U0001cd23", 0x2D: "\U0001cd24", 0x2E: "\U0001cd25",
    0x2F: "\U0001cd26", 0x30: "\U0001cd27", 0x31: "\U0001cd28", 0x32: "\U0001cd29",
    0x33: "\U0001cd2a", 0x34: "\U0001cd2b", 0x35: "\U0001cd2c", 0x36: "\U0001cd2d",
    0x37: "\U0001cd2e", 0x38: "\U0001cd2f", 0x39: "\U0001cd30", 0x3A: "\U0001cd31",
    0x3B: "\U0001cd32", 0x3C: "\U0001cd33", 0x3D: "\U0001cd34", 0x3E: "\U0001cd35",
    0x40: "\U0001cea3", 0x41: "\U0001cd36", 0x42: "\U0001cd37", 0x43: "\U0001cd38",
    0x44: "\U0001cd39", 0x45: "\U0001cd3a", 0x46: "\U0001cd3b", 0x47: "\U0001cd3c",
    0x48: "\U0001cd3d", 0x49: "\U0001cd3e", 0x4A: "\U0001cd3f", 0x4B: "\U0001cd40",
    0x4C: "\U0001cd41", 0x4D: "\U0001cd42", 0x4E: "\U0001cd43", 0x4F: "\U0001cd44",
    0x50: "\u2596", 0x51: "\U0001cd45", 0x52: "\U0001cd46", 0x53: "\U0001cd47",
    0x54: "\U0001cd48", 0x55: "\u258c", 0x56: "\U0001cd49", 0x57: "\U0001cd4a",
    0x58: "\U0001cd4b", 0x59: "\U0001cd4c", 0x5A: "\u259e", 0x5B: "\U0001cd4d",
    0x5C: "\U0001cd4e", 0x5D: "\U0001cd4f", 0x5E: "\U0001cd50", 0x5F: "\u259b",
    0x60: "\U0001cd51", 0x61: "\U0001cd52", 0x62: "\U0001cd53", 0x63: "\U0001cd54",
    0x64: "\U0001cd55", 0x65: "\U0001cd56", 0x66: "\U0001cd57", 0x67: "\U0001cd58",
    0x68: "\U0001cd59", 0x69: "\U0001cd5a", 0x6A: "\U0001cd5b", 0x6B: "\U0001cd5c",
    0x6C: "\U0001cd5d", 0x6D: "\U0001cd5e", 0x6E: "\U0001cd5f", 0x6F: "\U0001cd60",
    0x70: "\U0001cd61", 0x71: "\U0001cd62", 0x72: "\U0001cd63", 0x73: "\U0001cd64",
    0x74: "\U0001cd65", 0x75: "\U0001cd66", 0x76: "\U0001cd67", 0x77: "\U0001cd68",
    0x78: "\U0001cd69", 0x79: "\U0001cd6a", 0x7A: "\U0001cd6b", 0x7B: "\U0001cd6c",
    0x7C: "\U0001cd6d", 0x7D: "\U0001cd6e", 0x7E: "\U0001cd6f", 0x7F: "\U0001cd70",
    0x80: "\U0001cea0", 0x81: "\U0001cd71", 0x82: "\U0001cd72", 0x83: "\U0001cd73",
    0x84: "\U0001cd74", 0x85: "\U0001cd75", 0x86: "\U0001cd76", 0x87: "\U0001cd77",
    0x88: "\U0001cd78", 0x89: "\U0001cd79", 0x8A: "\U0001cd7a", 0x8B: "\U0001cd7b",
    0x8C: "\U0001cd7c", 0x8D: "\U0001cd7d", 0x8E: "\U0001cd7e", 0x8F: "\U0001cd7f",
    0x90: "\U0001cd80", 0x91: "\U0001cd81", 0x92: "\U0001cd82", 0x93: "\U0001cd83",
    0x94: "\U0001cd84", 0x95: "\U0001cd85", 0x96: "\U0001cd86", 0x97: "\U0001cd87",
    0x98: "\U0001cd88", 0x99: "\U0001cd89", 0x9A: "\U0001cd8a", 0x9B: "\U0001cd8b",
    0x9C: "\U0001cd8c", 0x9D: "\U0001cd8d", 0x9E: "\U0001cd8e", 0x9F: "\U0001cd8f",
    0xA0: "\u2597", 0xA1: "\U0001cd90", 0xA2: "\U0001cd91", 0xA3: "\U0001cd92",
    0xA4: "\U0001cd93", 0xA5: "\u259a", 0xA6: "\U0001cd94", 0xA7: "\U0001cd95",
    0xA8: "\U0001cd96", 0xA9: "\U0001cd97", 0xAA: "\u2590", 0xAB: "\U0001cd98",
    0xAC: "\U0001cd99", 0xAD: "\U0001cd9a", 0xAE: "\U0001cd9b", 0xAF: "\u259c",
    0xB0: "\U0001cd9c", 0xB1: "\U0001cd9d", 0xB2: "\U0001cd9e", 0xB3: "\U0001cd9f",
    0xB4: "\U0001cda0", 0xB5: "\U0001cda1", 0xB6: "\U0001cda2", 0xB7: "\U0001cda3",
    0xB8: "\U0001cda4", 0xB9: "\U0001cda5", 0xBA: "\U0001cda6", 0xBB: "\U0001cda7",
    0xBC: "\U0001cda8", 0xBD: "\U0001cda9", 0xBE: "\U0001cdaa", 0xBF: "\U0001cdab",
    0xC0: "\u2582", 0xC1: "\U0001cdac", 0xC2: "\U0001cdad", 0xC3: "\U0001cdae",
    0xC4: "\U0001cdaf", 0xC5: "\U0001cdb0", 0xC6: "\U0001cdb1", 0xC7: "\U0001cdb2",
    0xC8: "\U0001cdb3", 0xC9: "\U0001cdb4", 0xCA: "\U0001cdb5", 0xCB: "\U0001cdb6",
    0xCC: "\U0001cdb7", 0xCD: "\U0001cdb8", 0xCE: "\U0001cdb9", 0xCF: "\U0001cdba",
    0xD0: "\U0001cdbb", 0xD1: "\U0001cdbc", 0xD2: "\U0001cdbd", 0xD3: "\U0001cdbe",
    0xD4: "\U0001cdbf", 0xD5: "\U0001cdc0", 0xD6: "\U0001cdc1", 0xD7: "\U0001cdc2",
    0xD8: "\U0001cdc3", 0xD9: "\U0001cdc4", 0xDA: "\U0001cdc5", 0xDB: "\U0001cdc6",
    0xDC: "\U0001cdc7", 0xDD: "\U0001cdc8", 0xDE: "\U0001cdc9", 0xDF: "\U0001cdca",
    0xE0: "\U0001cdcb", 0xE1: "\U0001cdcc", 0xE2: "\U0001cdcd", 0xE3: "\U0001cdce",
    0xE4: "\U0001cdcf", 0xE5: "\U0001cdd0", 0xE6: "\U0001cdd1", 0xE7: "\U0001cdd2",
    0xE8: "\U0001cdd3", 0xE9: "\U0001cdd4", 0xEA: "\U0001cdd5", 0xEB: "\U0001cdd6",
    0xEC: "\U0001cdd7", 0xED: "\U0001cdd8", 0xEE: "\U0001cdd9", 0xEF: "\U0001cdda",
    0xF0: "\u2584", 0xF1: "\U0001cddb", 0xF2: "\U0001cddc", 0xF3: "\U0001cddd",
    0xF4: "\U0001cdde", 0xF5: "\u2599", 0xF6: "\U0001cddf", 0xF7: "\U0001cde0",
    0xF8: "\U0001cde1", 0xF9: "\U0001cde2", 0xFA: "\u259f", 0xFB: "\U0001cde3",
    0xFC: "\u2586", 0xFD: "\U0001cde4", 0xFE: "\U0001cde5", 0xFF: "\u2588",
}
OCTANT_CHAR_TO_MASK: dict[str, int] = {
    char: mask for mask, char in OCTANT_MASK_TO_CHAR.items()
}
MONO_REFERENCES = "Mgjpqy|_()[]{}09#@$%&"
CJK_REFERENCES = "国永具中"
SYNC_START_RE = re.compile(r"\x1b\[\?(?:[0-9]+;)*2026(?:;[0-9]+)*h")

MONO_FONT_CANDIDATES: tuple[str, ...] = (
    "CascadiaMono.ttf",
    "CascadiaMono-Regular.ttf",
    "CascadiaMonoPL.ttf",
    "CascadiaCode.ttf",
    "CascadiaCode-Regular.ttf",
    "CascadiaCodePL.ttf",
    "consola.ttf",
    "lucon.ttf",
    "DejaVuSansMono.ttf",
    "LiberationMono-Regular.ttf",
    "NotoSansMono-Regular.ttf",
    "Cousine-Regular.ttf",
    "JetBrainsMono-Regular.ttf",
    "FiraCode-Regular.otf",
    "SourceCodePro-Regular.otf",
    "UbuntuSansMono-Regular.ttf",
    "UbuntuMono-R.ttf",
    "Hack-Regular.ttf",
)

CJK_FONT_CANDIDATES: tuple[str, ...] = (
    "msyh.ttc",
    "msyh.ttf",
    "msyhbd.ttc",
    "msyhbd.ttf",
    "simhei.ttf",
    "simsun.ttc",
    "Deng.ttf",
    "NotoSansCJKsc-Regular.otf",
    "NotoSansCJKsc-Regular.ttc",
    "NotoSansCJK-Regular.ttc",
    "NotoSansSC-Regular.otf",
    "NotoSansSC-VF.ttf",
    "Noto Sans SC.ttf",
    "SourceHanSansSC-Regular.otf",
    "SourceHanSansCN-Regular.otf",
    "SourceHanSans-Regular.otf",
    "SourceHanSansCN-Normal.otf",
    "wqy-microhei.ttc",
    "wqy-zenhei.ttc",
    "PingFang.ttc",
    "STHeiti Light.ttc",
    "Arial Unicode.ttf",
)

BOLD_COMPANIONS: dict[str, tuple[str, ...]] = {
    "consola.ttf": ("consolab.ttf",),
    "consolai.ttf": ("consolab.ttf",),
    "msyh.ttc": ("msyhbd.ttc",),
    "msyh.ttf": ("msyhbd.ttf",),
    "cascadiamono.ttf": ("cascadiamono-bold.ttf",),
    "cascadiamono-regular.ttf": ("cascadiamono-bold.ttf",),
    "cascadiamonopl.ttf": ("cascadiamonopl-bold.ttf",),
    "cascadiacode.ttf": ("cascadiacode-bold.ttf",),
    "cascadiacode-regular.ttf": ("cascadiacode-bold.ttf",),
    "cascadiacodepl.ttf": ("cascadiacodepl-bold.ttf",),
}


class ToolError(Exception):
    """Error with a concise, user-facing message."""


class AnsiParseError(ToolError):
    """Malformed ANSI input."""


@dataclass(frozen=True, slots=True)
class Cell:
    ch: str = " "
    fg: RGB = DEFAULT_FG
    bg: RGB = DEFAULT_BG
    bold: bool = False
    width: int = 1
    continuation: bool = False


BLANK = Cell()


@dataclass(frozen=True, slots=True)
class Frame:
    used_cols: int
    used_rows: int
    rows: tuple[tuple[Cell, ...], ...] = ()


def _char_width(ch: str) -> int:
    if not ch:
        return 0
    if unicodedata.combining(ch) or unicodedata.category(ch) in ("Mn", "Me", "Cf"):
        return 0
    if BRAILLE_FIRST <= ord(ch) <= BRAILLE_LAST:
        return 1
    if ch in OCTANT_CHAR_TO_MASK:
        return 1
    if unicodedata.east_asian_width(ch) in ("W", "F"):
        return 2
    return 1


def _xterm256(index: int) -> RGB:
    if index < 16:
        return ANSI_PALETTE[index]
    if index < 232:
        value = index - 16
        levels = (0, 95, 135, 175, 215, 255)
        return levels[value // 36], levels[(value // 6) % 6], levels[value % 6]
    level = 8 + (index - 232) * 10
    return level, level, level


class AnsiParser:
    """Small terminal screen model sufficient for full-frame ANSI captures."""

    def __init__(self, text: str, sync_mode: bool) -> None:
        self.text = text
        self.length = len(text)
        self.sync_mode = sync_mode
        self.grid: list[list[Cell]] = []
        self.row = 0
        self.col = 0
        self.fg = DEFAULT_FG
        self.bg = DEFAULT_BG
        self.bold = False
        self.saved_cursor: tuple[int, int] | None = None
        self.sync_active = False
        self.non_sync_started = False
        self.dirty = False
        self.frames: list[Frame] = []

    def parse(self) -> list[Frame]:
        i = 0
        while i < self.length:
            ch = self.text[i]
            if ch == "\x1b":
                i = self._escape(i)
            elif ch == "\r":
                self.col = 0
                i += 1
            elif ch == "\n":
                if self.row + 1 >= MAX_ROWS:
                    raise AnsiParseError(
                        f"cursor moved beyond the supported {MAX_ROWS}-row limit"
                    )
                self.row += 1
                i += 1
            elif ch == "\b":
                self.col = max(0, self.col - 1)
                i += 1
            elif ch == "\t":
                self.col = min(MAX_COLS - 1, (self.col // 8 + 1) * 8)
                i += 1
            elif ord(ch) < 0x20 or ord(ch) == 0x7F:
                i += 1
            else:
                self._write(ch)
                i += 1

        if self.sync_mode:
            if self.sync_active:
                self._snapshot()
            elif self.dirty:
                self._snapshot()
        else:
            if self.non_sync_started or self.dirty:
                self._snapshot()

        if not self.frames:
            self.frames.append(Frame(0, 0, ()))
        return self.frames

    def _escape(self, start: int) -> int:
        if start + 1 >= self.length:
            raise AnsiParseError(f"unterminated escape sequence at character {start + 1}")

        nxt = self.text[start + 1]
        if nxt == "[":
            j = start + 2
            param_start = j
            while j < self.length and 0x30 <= ord(self.text[j]) <= 0x3F:
                j += 1
            params = self.text[param_start:j]
            intermediate_start = j
            while j < self.length and 0x20 <= ord(self.text[j]) <= 0x2F:
                j += 1
            intermediates = self.text[intermediate_start:j]
            if j >= self.length:
                raise AnsiParseError(
                    f"unterminated CSI sequence at character {start + 1}"
                )
            final = self.text[j]
            if not 0x40 <= ord(final) <= 0x7E:
                raise AnsiParseError(
                    f"invalid CSI sequence at character {start + 1}"
                )
            self._csi(params, intermediates, final, start + 1)
            return j + 1

        if nxt in "]P_^X":
            end = self._string_terminator(start + 2)
            if end < 0:
                kind = "OSC" if nxt == "]" else "control string"
                raise AnsiParseError(
                    f"unterminated {kind} sequence at character {start + 1}"
                )
            return end

        if nxt in "()*+-./#% ":
            if start + 2 >= self.length:
                raise AnsiParseError(
                    f"unterminated escape sequence at character {start + 1}"
                )
            return start + 3

        if nxt == "7":
            self.saved_cursor = (self.row, self.col)
        elif nxt == "8" and self.saved_cursor is not None:
            self.row = min(self.saved_cursor[0], MAX_ROWS - 1)
            self.col = min(self.saved_cursor[1], MAX_COLS - 1)
        return start + 2

    def _string_terminator(self, start: int) -> int:
        j = start
        while j < self.length:
            ch = self.text[j]
            if ch == "\x07":
                return j + 1
            if ch == "\x1b" and j + 1 < self.length and self.text[j + 1] == "\\":
                return j + 2
            j += 1
        return -1

    def _csi(self, params: str, intermediates: str, final: str, position: int) -> None:
        if params.startswith("?"):
            if not intermediates and final in "hl":
                self._private_mode(params[1:], final)
            return
        if params[:1] in (">", "<", "="):
            return
        if intermediates:
            return
        if final == "m":
            self._apply_sgr(params, position)
            return

        values = self._parse_values(params, position)

        if final in "Hf":
            row = self._movement_value(values, 0, 1)
            col = self._movement_value(values, 1, 1)
            if not self.sync_mode and row == 1 and col == 1:
                if self.dirty:
                    self._snapshot()
                self.non_sync_started = True
            self.row = min(row - 1, MAX_ROWS - 1)
            self.col = min(col - 1, MAX_COLS - 1)
        elif final == "G":
            col = self._movement_value(values, 0, 1)
            self.col = min(col - 1, MAX_COLS - 1)
        elif final == "d":
            row = self._movement_value(values, 0, 1)
            self.row = min(row - 1, MAX_ROWS - 1)
        elif final == "A":
            amount = self._movement_value(values, 0, 1)
            self.row = max(0, self.row - amount)
        elif final == "B":
            amount = self._movement_value(values, 0, 1)
            self.row = min(MAX_ROWS - 1, self.row + amount)
        elif final == "C":
            amount = self._movement_value(values, 0, 1)
            self.col = min(MAX_COLS - 1, self.col + amount)
        elif final == "D":
            amount = self._movement_value(values, 0, 1)
            self.col = max(0, self.col - amount)
        elif final == "E":
            amount = self._movement_value(values, 0, 1)
            self.row = min(MAX_ROWS - 1, self.row + amount)
            self.col = 0
        elif final == "F":
            amount = self._movement_value(values, 0, 1)
            self.row = max(0, self.row - amount)
            self.col = 0
        elif final == "J":
            mode = values[0] if values and values[0] is not None else 0
            self._erase_display(mode)
        elif final == "K":
            mode = values[0] if values and values[0] is not None else 0
            self._erase_line(mode)
        elif final == "s":
            self.saved_cursor = (self.row, self.col)
        elif final == "u" and self.saved_cursor is not None:
            self.row = min(self.saved_cursor[0], MAX_ROWS - 1)
            self.col = min(self.saved_cursor[1], MAX_COLS - 1)

    def _private_mode(self, body: str, final: str) -> None:
        modes: list[int] = []
        for part in body.split(";"):
            if part.isdigit():
                modes.append(int(part))
        if 2026 not in modes:
            return
        if final == "h":
            if self.sync_active or self.dirty:
                self._snapshot()
            self.sync_active = True
        elif final == "l" and self.sync_active:
            self._snapshot()
            self.sync_active = False

    @staticmethod
    def _parse_values(params: str, position: int) -> list[int | None]:
        if not params:
            return []
        values: list[int | None] = []
        for token in params.split(";"):
            if token == "":
                values.append(None)
            elif token.isdigit():
                values.append(int(token))
            else:
                raise AnsiParseError(
                    f"invalid CSI parameter {token!r} at character {position}"
                )
        return values

    @staticmethod
    def _movement_value(values: Sequence[int | None], index: int, default: int) -> int:
        if index < len(values):
            value = values[index]
            if value is not None and value > 0:
                return value
        return default

    @staticmethod
    def _byte_component(token: str, label: str, position: int) -> int:
        if not token.isdigit():
            raise AnsiParseError(
                f"invalid SGR {label} component {token!r} at character {position}"
            )
        value = int(token)
        if not 0 <= value <= 255:
            raise AnsiParseError(
                f"SGR {label} component {value} is outside 0..255 at character {position}"
            )
        return value

    def _colon_color(self, parts: Sequence[str], position: int) -> RGB:
        if len(parts) < 2 or not parts[1].isdigit():
            raise AnsiParseError(
                f"invalid SGR extended color at character {position}"
            )
        mode = int(parts[1])
        if mode == 2:
            if len(parts) >= 6:
                components = parts[3:6]
            elif len(parts) == 5:
                components = parts[2:5]
            else:
                raise AnsiParseError(
                    f"incomplete SGR truecolor at character {position}"
                )
            return (
                self._byte_component(components[0], "red", position),
                self._byte_component(components[1], "green", position),
                self._byte_component(components[2], "blue", position),
            )
        if mode == 5:
            if len(parts) < 3:
                raise AnsiParseError(
                    f"incomplete SGR palette color at character {position}"
                )
            index = self._byte_component(parts[2], "palette index", position)
            return _xterm256(index)
        raise AnsiParseError(
            f"unsupported SGR color mode {mode} at character {position}"
        )

    def _apply_sgr(self, raw: str, position: int) -> None:
        tokens = raw.split(";") if raw else ["0"]
        i = 0
        while i < len(tokens):
            token = tokens[i]
            i += 1
            if token == "":
                code = 0
            elif ":" in token:
                parts = token.split(":")
                if not parts[0].isdigit():
                    raise AnsiParseError(
                        f"invalid SGR parameter {token!r} at character {position}"
                    )
                code = int(parts[0])
                if code in (38, 48):
                    color = self._colon_color(parts, position)
                    if code == 38:
                        self.fg = color
                    else:
                        self.bg = color
                    continue
                self._apply_sgr_code(code)
                continue
            elif token.isdigit():
                code = int(token)
            else:
                raise AnsiParseError(
                    f"invalid SGR parameter {token!r} at character {position}"
                )

            if code in (38, 48):
                if i >= len(tokens) or not tokens[i].isdigit():
                    raise AnsiParseError(
                        f"incomplete SGR extended color at character {position}"
                    )
                mode = int(tokens[i])
                i += 1
                if mode == 2:
                    if i + 2 >= len(tokens):
                        raise AnsiParseError(
                            f"incomplete SGR truecolor at character {position}"
                        )
                    color = (
                        self._byte_component(tokens[i], "red", position),
                        self._byte_component(tokens[i + 1], "green", position),
                        self._byte_component(tokens[i + 2], "blue", position),
                    )
                    i += 3
                elif mode == 5:
                    if i >= len(tokens):
                        raise AnsiParseError(
                            f"incomplete SGR palette color at character {position}"
                        )
                    index = self._byte_component(
                        tokens[i], "palette index", position
                    )
                    i += 1
                    color = _xterm256(index)
                else:
                    raise AnsiParseError(
                        f"unsupported SGR color mode {mode} at character {position}"
                    )
                if code == 38:
                    self.fg = color
                else:
                    self.bg = color
            else:
                self._apply_sgr_code(code)

    def _apply_sgr_code(self, code: int) -> None:
        if code == 0:
            self.fg = DEFAULT_FG
            self.bg = DEFAULT_BG
            self.bold = False
        elif code == 1:
            self.bold = True
        elif code == 22:
            self.bold = False
        elif 30 <= code <= 37:
            self.fg = ANSI_PALETTE[code - 30]
        elif 90 <= code <= 97:
            self.fg = ANSI_PALETTE[8 + code - 90]
        elif code == 39:
            self.fg = DEFAULT_FG
        elif 40 <= code <= 47:
            self.bg = ANSI_PALETTE[code - 40]
        elif 100 <= code <= 107:
            self.bg = ANSI_PALETTE[8 + code - 100]
        elif code == 49:
            self.bg = DEFAULT_BG

    def _write(self, ch: str) -> None:
        width = _char_width(ch)
        if width == 0:
            if self.col <= 0 or self.row >= len(self.grid):
                return
            row = self.grid[self.row]
            target = self.col - 1
            if target >= len(row):
                return
            if row[target].continuation and target > 0:
                target -= 1
            row[target] = replace(row[target], ch=row[target].ch + ch)
            self.dirty = True
            return

        width = 2 if width == 2 else 1
        if self.row >= MAX_ROWS or self.col + width > MAX_COLS:
            raise AnsiParseError(
                f"frame exceeds the supported {MAX_COLS}x{MAX_ROWS} cell limit"
            )
        while len(self.grid) <= self.row:
            self.grid.append([])
        row = self.grid[self.row]
        needed = self.col + width
        if len(row) < needed:
            row.extend([BLANK] * (needed - len(row)))

        for c in range(self.col, self.col + width):
            cell = row[c]
            if cell.continuation:
                lead = c - 1
                while lead >= 0 and row[lead].continuation:
                    lead -= 1
                if lead >= 0 and row[lead].width == 2:
                    row[lead] = BLANK
            elif cell.width == 2 and c + 1 < len(row) and row[c + 1].continuation:
                row[c + 1] = BLANK

        row[self.col] = Cell(ch, self.fg, self.bg, self.bold, width, False)
        if width == 2:
            row[self.col + 1] = Cell(
                " ", self.fg, self.bg, self.bold, 1, True
            )
        self.col += width
        self.dirty = True

    def _erase_segment(self, row_index: int, start: int, end: int | None) -> bool:
        if row_index >= len(self.grid):
            return False
        row = self.grid[row_index]
        if not row:
            return False
        if end is None:
            end = len(row)
        start = max(0, min(start, len(row)))
        end = max(0, min(end, len(row)))
        changed = False
        for c in range(start, end):
            cell = row[c]
            if cell == BLANK:
                continue
            if cell.continuation:
                lead = c - 1
                while lead >= 0 and row[lead].continuation:
                    lead -= 1
                if lead >= 0 and row[lead] != BLANK:
                    row[lead] = BLANK
                row[c] = BLANK
            else:
                row[c] = BLANK
                if (
                    cell.width == 2
                    and c + 1 < len(row)
                    and row[c + 1].continuation
                ):
                    row[c + 1] = BLANK
            changed = True
        return changed

    def _erase_line(self, mode: int) -> None:
        if self.row >= len(self.grid):
            return
        length = len(self.grid[self.row])
        if mode == 0:
            start, end = self.col, length
        elif mode == 1:
            start, end = 0, self.col + 1
        elif mode == 2:
            start, end = 0, length
        else:
            return
        if self._erase_segment(self.row, start, end):
            self.dirty = True

    def _erase_display(self, mode: int) -> None:
        if mode in (2, 3):
            if not self.sync_mode and self.dirty:
                self._snapshot()
            self.grid.clear()
            self.dirty = False
            return
        changed = False
        if mode == 0:
            for r in range(self.row, len(self.grid)):
                start = self.col if r == self.row else 0
                if self._erase_segment(r, start, None):
                    changed = True
        elif mode == 1:
            for r in range(0, min(self.row + 1, len(self.grid))):
                end = self.col + 1 if r == self.row else None
                if self._erase_segment(r, 0, end):
                    changed = True
        if changed:
            self.dirty = True

    def _snapshot(self) -> None:
        used_cols = 0
        used_rows = 0
        for r, row in enumerate(self.grid):
            for c, cell in enumerate(row):
                if cell == BLANK:
                    continue
                used_rows = max(used_rows, r + 1)
                end = c + (2 if cell.width == 2 and not cell.continuation else 1)
                used_cols = max(used_cols, end)

        if used_cols and used_rows:
            rows: list[tuple[Cell, ...]] = []
            for r in range(used_rows):
                source = self.grid[r] if r < len(self.grid) else []
                rows.append(
                    tuple(
                        source[c] if c < len(source) else BLANK
                        for c in range(used_cols)
                    )
                )
            self.frames.append(Frame(used_cols, used_rows, tuple(rows)))
        else:
            self.frames.append(Frame(0, 0, ()))
        self.dirty = False


def parse_ansi(data: bytes | str) -> list[Frame]:
    """Parse all terminal frames from a UTF-8 ANSI byte stream."""
    if isinstance(data, bytes):
        try:
            text = data.decode("utf-8-sig")
        except UnicodeDecodeError as exc:
            raise AnsiParseError(
                f"input is not valid UTF-8 (byte {exc.start}: {exc.reason})"
            ) from exc
    else:
        text = data.removeprefix("\ufeff")
    if not text:
        raise AnsiParseError("input is empty")
    return AnsiParser(text, bool(SYNC_START_RE.search(text))).parse()


@dataclass(frozen=True, slots=True)
class FontSelection:
    mono: Path
    mono_bold: Path | None
    cjk: Path | None
    cjk_bold: Path | None


def _font_roots() -> list[Path]:
    roots: list[Path] = []
    if os.name == "nt":
        windir = os.environ.get("WINDIR") or os.environ.get("SystemRoot") or r"C:\Windows"
        roots.append(Path(windir) / "Fonts")
        local = os.environ.get("LOCALAPPDATA")
        if local:
            roots.append(Path(local) / "Microsoft" / "Windows" / "Fonts")
    else:
        home = Path.home()
        roots.extend(
            (
                Path("/usr/share/fonts"),
                Path("/usr/local/share/fonts"),
                home / ".local" / "share" / "fonts",
                home / ".fonts",
                Path("/Library/Fonts"),
                Path("/System/Library/Fonts"),
                home / "Library" / "Fonts",
            )
        )
    unique: list[Path] = []
    seen: set[str] = set()
    for root in roots:
        key = _path_key(root)
        if key not in seen:
            seen.add(key)
            unique.append(root)
    return unique


def _path_key(path: Path) -> str:
    try:
        return os.path.normcase(str(path.resolve()))
    except OSError:
        return os.path.normcase(str(path))


def _font_inventory(roots: Sequence[Path]) -> list[Path]:
    files: list[Path] = []
    seen: set[str] = set()
    for root in roots:
        if not root.is_dir():
            continue
        root_depth = len(root.resolve().parts)
        for dirpath, dirnames, filenames in os.walk(root, onerror=lambda _: None):
            current = Path(dirpath)
            try:
                depth = len(current.resolve().parts) - root_depth
            except OSError:
                depth = 0
            if depth >= 3:
                dirnames[:] = []
            else:
                dirnames.sort()
            for name in sorted(filenames):
                if name.lower().endswith((".ttf", ".otf", ".ttc")):
                    path = current / name
                    key = _path_key(path)
                    if key not in seen:
                        seen.add(key)
                        files.append(path)
    return files


def _mask_signature(font: ImageFont.FreeTypeFont, text: str) -> tuple[tuple[int, int], bytes]:
    mask = font.getmask(text)
    return tuple(mask.size), bytes(mask)


def _can_load_font(path: Path) -> bool:
    try:
        ImageFont.truetype(str(path), 16)
        return True
    except Exception:
        return False


def _can_load_cjk_font(path: Path) -> bool:
    try:
        font = ImageFont.truetype(str(path), 16)
        return _mask_signature(font, "中") != _mask_signature(font, "\uffff")
    except Exception:
        return False


def _first_named_font(
    names: Sequence[str],
    by_name: dict[str, list[Path]],
    validator,
) -> Path | None:
    for name in names:
        for path in by_name.get(name.lower(), ()):
            if validator(path):
                return path
    return None


def _fallback_mono_candidates(files: Sequence[Path]) -> list[Path]:
    terms = (
        "mono",
        "consol",
        "cascadia",
        "courier",
        "fixed",
        "hack-",
        "menlo",
        "monaco",
        "inconsolata",
        "sourcecode",
    )
    ranked: list[tuple[int, int, str, Path]] = []
    for path in files:
        name = path.name.lower()
        if not any(term in name for term in terms):
            continue
        if any(
            weight in name
            for weight in ("bold", "italic", "oblique", "light", "thin", "black", "heavy", "semibold")
        ):
            continue
        regular = "regular" in name or name in (
            "consola.ttf",
            "lucon.ttf",
            "cascadiamono.ttf",
            "cascadiacode.ttf",
        )
        weight_rank = 0 if regular else (2 if "medium" in name else 1)
        family_rank = (
            0
            if "cascadia" in name
            else 1
            if "consol" in name
            else 2
            if any(term in name for term in ("jetbrains", "firacode", "hack", "sourcecode"))
            else 3
        )
        ranked.append((weight_rank, family_rank, name, path))
    ranked.sort(key=lambda item: (item[0], item[1], item[2]))
    return [item[3] for item in ranked]


def _fallback_cjk_candidates(files: Sequence[Path]) -> list[Path]:
    pattern = re.compile(
        r"(cjk|yahei|msyh|simhei|simsun|deng|source\s*han|"
        r"noto\s*sans\s*(sc|cjk)|notosans(sc|cjk)|wqy|pingfang|heiti|songti|sarasa)",
        re.IGNORECASE,
    )
    ranked: list[tuple[int, int, str, Path]] = []
    for path in files:
        name = path.name.lower()
        if not pattern.search(name):
            continue
        if any(
            weight in name
            for weight in ("bold", "italic", "oblique", "light", "thin", "black", "heavy", "semibold")
        ):
            continue
        serif = "serif" in name or "song" in name or "sun" in name
        regular = "regular" in name or "normal" in name or name in (
            "msyh.ttc",
            "msyh.ttf",
            "simhei.ttf",
            "simsun.ttc",
            "deng.ttf",
        )
        weight_rank = 0 if regular else (2 if "medium" in name else 1)
        ranked.append((2 if serif else 0, weight_rank, name, path))
    ranked.sort(key=lambda item: (item[0], item[1], item[2]))
    return [item[3] for item in ranked]


def _find_bold_variant(
    path: Path,
    folder_maps: dict[str, dict[str, Path]],
    validator,
) -> Path | None:
    low_name = path.name.lower()
    if "bold" in low_name:
        return path
    candidates = list(BOLD_COMPANIONS.get(low_name, ()))
    if "regular" in low_name:
        candidates.append(low_name.replace("regular", "bold"))
    if "medium" in low_name:
        candidates.append(low_name.replace("medium", "bold"))
    stem = path.stem.lower()
    suffix = path.suffix.lower()
    styled = ("bold", "italic", "oblique", "light", "thin", "black", "heavy", "semibold")
    if not any(token in stem for token in styled):
        candidates.append(f"{stem}-bold{suffix}")

    folder_map = folder_maps.get(_path_key(path.parent), {})
    seen: set[str] = set()
    for candidate in candidates:
        if candidate in seen:
            continue
        seen.add(candidate)
        found = folder_map.get(candidate)
        if found is not None and validator(found):
            return found
    return None


def _load_override(raw: str, label: str, require_cjk: bool) -> Path:
    path = Path(raw).expanduser()
    if not path.exists():
        raise ToolError(f"{label} not found: {path}")
    if not path.is_file():
        raise ToolError(f"{label} is not a file: {path}")
    try:
        font = ImageFont.truetype(str(path), 16)
        if require_cjk and _mask_signature(font, "中") == _mask_signature(font, "\uffff"):
            raise ToolError(f"{label} does not contain Chinese glyphs: {path}")
    except ToolError:
        raise
    except Exception as exc:
        raise ToolError(f"cannot load {label.lower()} {path}: {exc}") from exc
    return path


def discover_fonts(
    mono_override: str | None = None,
    cjk_override: str | None = None,
) -> FontSelection:
    """Locate monospace and CJK fonts, including regular/bold companions."""
    files = _font_inventory(_font_roots())
    by_name: dict[str, list[Path]] = {}
    folder_maps: dict[str, dict[str, Path]] = {}
    for path in files:
        by_name.setdefault(path.name.lower(), []).append(path)
        folder_maps.setdefault(_path_key(path.parent), {})[path.name.lower()] = path

    if mono_override:
        mono = _load_override(mono_override, "monospace font", False)
    else:
        mono = _first_named_font(MONO_FONT_CANDIDATES, by_name, _can_load_font)
        if mono is None:
            for candidate in _fallback_mono_candidates(files):
                if _can_load_font(candidate):
                    mono = candidate
                    break
        if mono is None:
            raise ToolError(
                "no usable monospace font was found; pass --font PATH"
            )

    if cjk_override:
        cjk: Path | None = _load_override(cjk_override, "CJK font", True)
    else:
        cjk = _first_named_font(CJK_FONT_CANDIDATES, by_name, _can_load_cjk_font)
        if cjk is None:
            for candidate in _fallback_cjk_candidates(files):
                if _can_load_cjk_font(candidate):
                    cjk = candidate
                    break

    mono_bold = _find_bold_variant(mono, folder_maps, _can_load_font)
    cjk_bold = (
        _find_bold_variant(cjk, folder_maps, _can_load_font)
        if cjk is not None
        else None
    )
    return FontSelection(mono, mono_bold, cjk, cjk_bold)


@dataclass(slots=True)
class Face:
    font: ImageFont.FreeTypeFont
    baseline: int
    fake_bold: bool
    bold_offset: int
    missing_signature: tuple[tuple[int, int], bytes]
    support_cache: dict[str, bool] = field(default_factory=dict)

    def supports(self, text: str) -> bool:
        cached = self.support_cache.get(text)
        if cached is not None:
            return cached
        supported = _mask_signature(self.font, text) != self.missing_signature
        self.support_cache[text] = supported
        return supported


def _fit_font(
    path: Path,
    desired_size: int,
    max_width: int,
    max_height: int,
    reference: str,
    probes: Sequence[str],
) -> tuple[int, ImageFont.FreeTypeFont]:
    size = max(1, desired_size)
    while True:
        font = ImageFont.truetype(str(path), size)
        bbox = font.getbbox(reference, anchor="ls")
        ink_height = bbox[3] - bbox[1] if bbox else 0
        advance = max(font.getlength(probe) for probe in probes)
        if size == 1 or (ink_height <= max_height and advance <= max_width + 0.01):
            return size, font
        size -= 1


def _tight_glyph_mask(
    font: ImageFont.FreeTypeFont,
    text: str,
    bbox: tuple[int, int, int, int],
) -> Image.Image:
    width = max(1, bbox[2] - bbox[0])
    height = max(1, bbox[3] - bbox[1])
    raw = Image.new("L", (width, height), 0)
    ImageDraw.Draw(raw).text(
        (-bbox[0], -bbox[1]), text, font=font, fill=255, anchor="ls"
    )
    return raw


class TerminalRenderer:
    """Render parsed cells as exact cell tiles with cached font masks."""

    def __init__(
        self,
        selection: FontSelection,
        cols: int,
        rows: int,
        cell_width: int,
        cell_height: int,
        font_size: int,
    ) -> None:
        self.selection = selection
        self.cols = cols
        self.rows = rows
        self.cell_w = cell_width
        self.cell_h = cell_height
        self._glyph_cache: dict[tuple[str, int, bool], Image.Image] = {}
        self._braille_masks_cache: tuple[Image.Image, ...] | None = None

        max_text_height = max(1, cell_height - (2 if cell_height >= 8 else 0))
        self.mono_size, mono_font = _fit_font(
            selection.mono,
            font_size,
            cell_width,
            max_text_height,
            MONO_REFERENCES,
            ("M", "0"),
        )
        self.mono_faces = self._build_faces(
            selection.mono,
            mono_font,
            selection.mono_bold,
            self.mono_size,
            MONO_REFERENCES,
        )

        self.cjk_size = 0
        self.cjk_faces: dict[bool, Face] | None = None
        if selection.cjk is not None:
            self.cjk_size, cjk_font = _fit_font(
                selection.cjk,
                font_size,
                cell_width * 2,
                max_text_height,
                CJK_REFERENCES,
                ("国",),
            )
            self.cjk_faces = self._build_faces(
                selection.cjk,
                cjk_font,
                selection.cjk_bold,
                self.cjk_size,
                CJK_REFERENCES,
            )

    def _make_face(
        self,
        font: ImageFont.FreeTypeFont,
        reference: str,
        fake_bold: bool,
        bold_offset: int,
    ) -> Face:
        bbox = font.getbbox(reference, anchor="ls")
        if bbox:
            baseline = math.floor(
                (self.cell_h - (bbox[3] - bbox[1])) / 2 - bbox[1] + 0.5
            )
        else:
            baseline = math.floor(self.cell_h * 0.75)
        return Face(
            font=font,
            baseline=baseline,
            fake_bold=fake_bold,
            bold_offset=bold_offset,
            missing_signature=_mask_signature(font, "\uffff"),
        )

    def _build_faces(
        self,
        regular_path: Path,
        regular_font: ImageFont.FreeTypeFont,
        bold_path: Path | None,
        size: int,
        reference: str,
    ) -> dict[bool, Face]:
        faces = {
            False: self._make_face(regular_font, reference, False, 0),
        }
        if bold_path is not None and bold_path != regular_path:
            try:
                bold_font = ImageFont.truetype(str(bold_path), size)
            except Exception:
                bold_font = None
            if bold_font is not None:
                faces[True] = self._make_face(bold_font, reference, False, 0)
                return faces
        if bold_path is not None and bold_path == regular_path:
            faces[True] = self._make_face(regular_font, reference, False, 0)
        else:
            faces[True] = self._make_face(
                regular_font, reference, True, max(1, size // 16)
            )
        return faces

    def _select_face(self, text: str, width: int, bold: bool) -> Face:
        mono = self.mono_faces[bold]
        if width == 2:
            if self.cjk_faces is not None:
                cjk = self.cjk_faces[bold]
                if cjk.supports(text):
                    return cjk
                if mono.supports(text):
                    return mono
                return cjk
            return mono
        if mono.supports(text):
            return mono
        if self.cjk_faces is not None:
            cjk = self.cjk_faces[bold]
            if cjk.supports(text):
                return cjk
        return mono

    def _build_mask(self, face: Face, text: str, width: int) -> Image.Image:
        font = face.font
        tile_w = self.cell_w * width
        tile_h = self.cell_h
        bbox = font.getbbox(text, anchor="ls")
        if not bbox or bbox[2] <= bbox[0] or bbox[3] <= bbox[1]:
            return Image.new("L", (tile_w, tile_h), 0)

        if width == 1 and text in SHADE_GLYPHS and face.supports(text):
            raw = _tight_glyph_mask(font, text, bbox)
            tile = raw.resize((tile_w, tile_h), Image.Resampling.LANCZOS)
        else:
            advance = font.getlength(text)
            draw_x = math.floor((tile_w - advance) / 2 + 0.5)
            left = draw_x + bbox[0]
            top = face.baseline + bbox[1]
            right = draw_x + bbox[2]
            bottom = face.baseline + bbox[3]
            if left >= 0 and top >= 0 and right <= tile_w and bottom <= tile_h:
                tile = Image.new("L", (tile_w, tile_h), 0)
                ImageDraw.Draw(tile).text(
                    (draw_x, face.baseline),
                    text,
                    font=font,
                    fill=255,
                    anchor="ls",
                )
            else:
                raw = _tight_glyph_mask(font, text, bbox)
                scale = min(tile_w / raw.width, tile_h / raw.height)
                new_w = max(1, min(tile_w, int(round(raw.width * scale))))
                new_h = max(1, min(tile_h, int(round(raw.height * scale))))
                resized = (
                    raw.resize((new_w, new_h), Image.Resampling.LANCZOS)
                    if (new_w, new_h) != raw.size
                    else raw
                )
                tile = Image.new("L", (tile_w, tile_h), 0)
                tile.paste(
                    resized,
                    ((tile_w - new_w) // 2, (tile_h - new_h) // 2),
                )

        if face.fake_bold:
            offset = min(face.bold_offset, max(1, tile_w // 4))
            shifted = Image.new("L", (tile_w, tile_h), 0)
            shifted.paste(tile.crop((0, 0, tile_w - offset, tile_h)), (offset, 0))
            tile = ImageChops.lighter(tile, shifted)
        return tile

    def _mask_for(self, text: str, width: int, bold: bool) -> Image.Image:
        key = (text, width, bold)
        cached = self._glyph_cache.get(key)
        if cached is not None:
            return cached
        face = self._select_face(text, width, bold)
        mask = self._build_mask(face, text, width)
        self._glyph_cache[key] = mask
        return mask

    def _get_braille_masks(self) -> tuple[Image.Image, ...]:
        if self._braille_masks_cache is None:
            self._braille_masks_cache = _make_braille_masks(
                self.cell_w, self.cell_h
            )
        return self._braille_masks_cache

    def render(self, frame: Frame) -> Image.Image:
        canvas = Image.new(
            "RGB",
            (self.cols * self.cell_w, self.rows * self.cell_h),
            DEFAULT_BG,
        )
        draw = ImageDraw.Draw(canvas)

        for r in range(self.rows):
            cells = frame.rows[r] if r < len(frame.rows) else ()
            y = r * self.cell_h
            for c in range(self.cols):
                cell = cells[c] if c < len(cells) else BLANK
                if cell.bg != DEFAULT_BG:
                    x = c * self.cell_w
                    draw.rectangle(
                        (x, y, x + self.cell_w - 1, y + self.cell_h - 1),
                        fill=cell.bg,
                    )

        for r in range(self.rows):
            cells = frame.rows[r] if r < len(frame.rows) else ()
            y = r * self.cell_h
            bottom = y + self.cell_h - 1
            for c in range(self.cols):
                cell = cells[c] if c < len(cells) else BLANK
                if cell.continuation or not cell.ch:
                    continue
                x = c * self.cell_w
                right = x + self.cell_w - 1
                block_mask = OCTANT_CHAR_TO_MASK.get(cell.ch)
                if block_mask == 0:
                    continue
                if block_mask == 0xFF:
                    draw.rectangle((x, y, right, bottom), fill=cell.fg)
                elif block_mask is not None:
                    _draw_octant_cell(
                        draw,
                        x,
                        y,
                        self.cell_w,
                        self.cell_h,
                        cell.fg,
                        cell.bg,
                        block_mask,
                    )
                elif len(cell.ch) == 1 and BRAILLE_FIRST <= ord(cell.ch) <= BRAILLE_LAST:
                    pattern = ord(cell.ch) - BRAILLE_FIRST
                    if pattern:
                        masks = self._get_braille_masks()
                        for grid_index, braille_bit in enumerate(BRAILLE_GRID_TO_BIT):
                            if pattern & (1 << braille_bit):
                                canvas.paste(cell.fg, (x, y), masks[grid_index])
                else:
                    width = cell.width if cell.width in (1, 2) else 1
                    mask = self._mask_for(cell.ch, width, cell.bold)
                    tile_w = self.cell_w * width
                    if x + tile_w <= canvas.width:
                        canvas.paste(cell.fg, (x, y), mask)
                    else:
                        visible = canvas.width - x
                        if visible > 0:
                            clipped = mask.crop((0, 0, visible, self.cell_h))
                            canvas.paste(cell.fg, (x, y), clipped)
        return canvas


def _grid_2x4_rects(
    x: int,
    y: int,
    cell_w: int,
    cell_h: int,
) -> tuple[tuple[int, int, int, int], ...]:
    """Return eight row-major half-open (x0, y0, x1, y1) 2x4 subcell rectangles."""
    x_split = x + cell_w // 2
    rects: list[tuple[int, int, int, int]] = []
    for row in range(4):
        y0 = y + (row * cell_h) // 4
        y1 = y + ((row + 1) * cell_h) // 4
        rects.append((x, y0, x_split, y1))
        rects.append((x_split, y0, x + cell_w, y1))
    return tuple(rects)


def _draw_octant_cell(
    draw: ImageDraw.ImageDraw,
    x: int,
    y: int,
    cell_w: int,
    cell_h: int,
    fg: RGB,
    bg: RGB,
    mask: int,
) -> None:
    """Draw a 2x4 block cell; bit = row * 2 + col with rows top-to-bottom.

    Columns split at x + cell_w // 2. Row boundaries are y + (row * cell_h) // 4
    for row 0..4, so all eight rectangles are disjoint and cover the exact cell.
    """
    for bit, (x0, y0, x1, y1) in enumerate(_grid_2x4_rects(x, y, cell_w, cell_h)):
        if x0 >= x1 or y0 >= y1:
            continue
        draw.rectangle(
            (x0, y0, x1 - 1, y1 - 1),
            fill=fg if mask & (1 << bit) else bg,
        )


def _make_braille_masks(cell_w: int, cell_h: int) -> tuple[Image.Image, ...]:
    """Build 8x-supersampled dot masks, one per row-major 2x4 subcell.

    Dots are centered in each subcell with radius 0.29 * min(sub_w, sub_h).
    Pixels nearest the center stay fully opaque so tiny dots render crisply.
    """
    scale = 8
    masks: list[Image.Image] = []
    for x0, y0, x1, y1 in _grid_2x4_rects(0, 0, cell_w, cell_h):
        mask = Image.new("L", (cell_w, cell_h), 0)
        sub_w = x1 - x0
        sub_h = y1 - y0
        if sub_w > 0 and sub_h > 0:
            radius = min(sub_w, sub_h) * 0.29
            cx = (x0 + x1) * 0.5 * scale
            cy = (y0 + y1) * 0.5 * scale
            rad = radius * scale
            left = math.ceil(cx - rad - 0.5)
            right = math.floor(cx + rad - 0.5)
            top = math.ceil(cy - rad - 0.5)
            bottom = math.floor(cy + rad - 0.5)
            if left <= right and top <= bottom:
                high = Image.new("L", (cell_w * scale, cell_h * scale), 0)
                ImageDraw.Draw(high).ellipse(
                    (left, top, right, bottom), fill=255
                )
                mask = high.resize(
                    (cell_w, cell_h), Image.Resampling.BOX
                )
            center_xs = {x0 + (sub_w - 1) // 2, x0 + sub_w // 2}
            center_ys = {y0 + (sub_h - 1) // 2, y0 + sub_h // 2}
            for px in center_xs:
                for py in center_ys:
                    mask.putpixel((px, py), 255)
        masks.append(mask)
    return tuple(masks)


def _title_height(cell_height: int, title: str | None) -> int:
    if not title:
        return 0
    return max(22, min(36, cell_height + 4))


def _render_title_bar(
    width: int,
    height: int,
    title: str,
    selection: FontSelection,
) -> Image.Image:
    bar = Image.new("RGB", (width, height), TITLE_BG)
    draw = ImageDraw.Draw(bar)
    if height >= 2:
        draw.line((0, height - 1, width - 1, height - 1), fill=TITLE_LINE)
    if width <= 0 or not title:
        return bar

    size = max(8, min(14, height - 10))
    mono = ImageFont.truetype(str(selection.mono), size)
    cjk = (
        ImageFont.truetype(str(selection.cjk), size)
        if selection.cjk is not None
        else None
    )

    def face_data(font: ImageFont.FreeTypeFont, reference: str):
        bbox = font.getbbox(reference, anchor="ls")
        if bbox:
            baseline = math.floor(
                (height - (bbox[3] - bbox[1])) / 2 - bbox[1] + 0.5
            )
        else:
            baseline = math.floor(height * 0.75)
        return font, _mask_signature(font, "\uffff"), baseline

    mono_data = face_data(mono, "Ag")
    cjk_data = face_data(cjk, "国中") if cjk is not None else None
    x = 10.0
    for ch in title:
        if ch in "\r\n":
            break
        if ord(ch) < 0x20 or ord(ch) == 0x7F:
            continue
        prefer_cjk = _char_width(ch) == 2 and cjk_data is not None
        primary = cjk_data if prefer_cjk else mono_data
        secondary = mono_data if prefer_cjk else cjk_data
        font, missing, baseline = primary
        if secondary is not None and _mask_signature(font, ch) == missing:
            sfont, smissing, sbaseline = secondary
            if _mask_signature(sfont, ch) != smissing:
                font, baseline = sfont, sbaseline
        advance = font.getlength(ch)
        if x > 10.0 and x + advance > width - 6:
            break
        draw.text((x, baseline), ch, font=font, fill=TITLE_FG, anchor="ls")
        x += advance
    return bar


def _rounded_mask(width: int, height: int, radius: int) -> Image.Image:
    pixels = width * height
    scale = 4 if pixels <= 4_000_000 else 2 if pixels <= 16_000_000 else 1
    if scale == 1:
        mask = Image.new("L", (width, height), 0)
        ImageDraw.Draw(mask).rounded_rectangle(
            (0, 0, width - 1, height - 1), radius=radius, fill=255
        )
        return mask
    high = Image.new("L", (width * scale, height * scale), 0)
    ImageDraw.Draw(high).rounded_rectangle(
        (0, 0, width * scale - 1, height * scale - 1),
        radius=radius * scale,
        fill=255,
    )
    return high.resize((width, height), Image.Resampling.LANCZOS)


def _compose_image(
    inner: Image.Image,
    title: str | None,
    selection: FontSelection,
    cell_height: int,
    padding: int,
    radius: int,
) -> Image.Image:
    title_h = _title_height(cell_height, title)
    if title_h:
        bar = _render_title_bar(inner.width, title_h, title or "", selection)
        terminal = Image.new("RGB", (inner.width, title_h + inner.height), DEFAULT_BG)
        terminal.paste(bar, (0, 0))
        terminal.paste(inner, (0, title_h))
    else:
        terminal = inner

    out_w = terminal.width + padding * 2
    out_h = terminal.height + padding * 2
    if radius <= 0:
        image = Image.new("RGB", (out_w, out_h), DEFAULT_BG)
        image.paste(terminal, (padding, padding))
        return image

    image = Image.new("RGBA", (out_w, out_h), (0, 0, 0, 0))
    actual_radius = min(radius, terminal.width // 2, terminal.height // 2)
    if actual_radius <= 0:
        image.paste(terminal.convert("RGBA"), (padding, padding))
        return image
    mask = _rounded_mask(terminal.width, terminal.height, actual_radius)
    layer = terminal.convert("RGBA")
    layer.putalpha(mask)
    image.paste(layer, (padding, padding))
    return image


def _validate_cli(args: argparse.Namespace) -> None:
    if args.cols is not None and args.cols < 1:
        raise ToolError("--cols must be a positive integer")
    if args.rows is not None and args.rows < 1:
        raise ToolError("--rows must be a positive integer")
    if args.cell_width < 1:
        raise ToolError("--cell-width must be at least 1")
    if args.cell_height < 2:
        raise ToolError("--cell-height must be at least 2")
    if args.font_size < 1:
        raise ToolError("--font-size must be a positive integer")
    if args.padding < 0:
        raise ToolError("--padding must be non-negative")
    if args.rounded is not None and args.rounded < 0:
        raise ToolError("--rounded radius must be non-negative")


def _read_input(source: str) -> bytes:
    if source == "-":
        stream = getattr(sys.stdin, "buffer", None)
        if stream is not None:
            data = stream.read()
        else:
            text = sys.stdin.read()
            data = text.encode("utf-8")
    else:
        path = Path(source).expanduser()
        if not path.exists():
            raise ToolError(f"input file not found: {path}")
        if not path.is_file():
            raise ToolError(f"input path is not a file: {path}")
        try:
            data = path.read_bytes()
        except OSError as exc:
            raise ToolError(f"cannot read input {path}: {exc}") from exc
    if not data:
        raise ToolError("input is empty")
    return data


def _resolve_geometry(args: argparse.Namespace, frames: Sequence[Frame]) -> tuple[int, int]:
    if args.auto:
        max_cols = max((frame.used_cols for frame in frames), default=0)
        max_rows = max((frame.used_rows for frame in frames), default=0)
        cols = max(1, max_cols, args.cols or 0)
        rows = max(1, max_rows, args.rows or 0)
        return cols, rows
    cols = args.cols if args.cols is not None else 140
    rows = args.rows if args.rows is not None else 42
    return cols, rows


def _save_png(image: Image.Image, path: Path) -> None:
    try:
        if path.parent and not path.parent.exists():
            path.parent.mkdir(parents=True, exist_ok=True)
        image.save(path, format="PNG")
    except (OSError, ValueError) as exc:
        raise ToolError(f"cannot write output {path}: {exc}") from exc


def _frame_output_paths(output: str, count: int) -> list[Path]:
    base = Path(output).expanduser()
    suffix = base.suffix or ".png"
    stem = base.stem if base.suffix else base.name
    digits = max(2, len(str(count)))
    return [
        base.parent / f"{stem}-{index:0{digits}d}{suffix}"
        for index in range(1, count + 1)
    ]


def _run(args: argparse.Namespace) -> int:
    _validate_cli(args)
    raw = _read_input(args.input)
    frames = parse_ansi(raw)
    cols, rows = _resolve_geometry(args, frames)

    selection = discover_fonts(args.font, args.cjk_font)
    if selection.cjk is None:
        print(
            "warning: no CJK font found; wide characters fall back to the monospace font",
            file=sys.stderr,
        )

    title_h = _title_height(args.cell_height, args.title)
    inner_w = cols * args.cell_width
    inner_h = rows * args.cell_height
    out_w = inner_w + args.padding * 2
    out_h = inner_h + title_h + args.padding * 2
    if (
        out_w > MAX_IMAGE_SIDE
        or out_h > MAX_IMAGE_SIDE
        or out_w * out_h > MAX_IMAGE_PIXELS
    ):
        raise ToolError(
            f"output image would be too large ({out_w}x{out_h} pixels); "
            "reduce --cols, --rows, or cell size"
        )

    if any(frame.used_cols > cols or frame.used_rows > rows for frame in frames):
        print(
            f"warning: frame content exceeds {cols}x{rows} and is cropped",
            file=sys.stderr,
        )

    renderer = TerminalRenderer(
        selection,
        cols,
        rows,
        args.cell_width,
        args.cell_height,
        args.font_size,
    )
    radius = args.rounded or 0
    if args.all_frames:
        outputs = _frame_output_paths(args.output, len(frames))
        selected = list(frames)
    else:
        outputs = [Path(args.output).expanduser()]
        selected = [frames[-1]]

    for frame, path in zip(selected, outputs):
        inner = renderer.render(frame)
        image = _compose_image(
            inner,
            args.title,
            selection,
            args.cell_height,
            args.padding,
            radius,
        )
        _save_png(image, path)
    return 0


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(
        description=(
            "Convert a UTF-8 raw ANSI terminal frame stream (commonly containing "
            "truecolor 2x4 octant-block or Braille dot-matrix graphics) into a crisp PNG screenshot. "
            "By default only the last frame is rendered; with --all-frames, "
            "frames are written as OUT-01.png, OUT-02.png, ..."
        )
    )
    parser.add_argument(
        "-i", "--input", required=True, help="ANSI frame file, or '-' for stdin"
    )
    parser.add_argument("-o", "--output", required=True, help="Output PNG path")
    parser.add_argument(
        "--cols",
        type=int,
        default=None,
        help="Terminal columns (default: 140; with --auto, used as a minimum)",
    )
    parser.add_argument(
        "--rows",
        type=int,
        default=None,
        help="Terminal rows (default: 42; with --auto, used as a minimum)",
    )
    parser.add_argument(
        "--auto",
        action="store_true",
        help="Size the output from the largest parsed frame instead of 140x42",
    )
    parser.add_argument(
        "--font", default=None, help="Monospace font path (regular weight)"
    )
    parser.add_argument("--cjk-font", default=None, help="CJK font path")
    parser.add_argument(
        "--cell-width", type=int, default=10, help="Cell width in pixels (default: 10)"
    )
    parser.add_argument(
        "--cell-height",
        type=int,
        default=20,
        help="Cell height in pixels (default: 20)",
    )
    parser.add_argument(
        "--font-size",
        type=int,
        default=16,
        help="Preferred font size in pixels; shrinks to fit the cell (default: 16)",
    )
    parser.add_argument(
        "--padding",
        type=int,
        default=0,
        help="Padding around the terminal in pixels (default: 0)",
    )
    parser.add_argument(
        "--rounded",
        nargs="?",
        const=12,
        default=None,
        type=int,
        metavar="RADIUS",
        help=(
            "Round the terminal window corners (default radius: 12 when given "
            "without a value); produces transparent RGBA corners"
        ),
    )
    parser.add_argument(
        "--all-frames",
        action="store_true",
        help="Write every parsed frame as OUT-01.png, OUT-02.png, ...",
    )
    parser.add_argument(
        "--title",
        default=None,
        metavar="TEXT",
        help="Add a slim title bar with TEXT above the terminal",
    )
    return parser


def main(argv: Sequence[str] | None = None) -> int:
    parser = build_parser()
    args = parser.parse_args(argv)
    try:
        return _run(args)
    except ToolError as exc:
        print(f"error: {exc}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    raise SystemExit(main())
