pub type Rgb = [u8; 3];

const DEFAULT_FG: Rgb = [255, 255, 255];
const DEFAULT_BG: Rgb = [0, 0, 0];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Style {
    pub fg: Rgb,
    pub bg: Option<Rgb>,
    pub bold: bool,
}

impl Style {
    pub const fn fg(rgb: Rgb) -> Self {
        Self {
            fg: rgb,
            bg: None,
            bold: false,
        }
    }

    pub const fn fg_bold(rgb: Rgb) -> Self {
        Self {
            fg: rgb,
            bg: None,
            bold: true,
        }
    }

    pub const fn with_bg(self, bg: Rgb) -> Self {
        Self {
            fg: self.fg,
            bg: Some(bg),
            bold: self.bold,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cell {
    pub ch: char,
    pub fg: Rgb,
    pub bg: Rgb,
    pub cont: bool,
    pub wide: bool,
    pub bold: bool,
}

const EMPTY_CELL: Cell = Cell {
    ch: ' ',
    fg: DEFAULT_FG,
    bg: DEFAULT_BG,
    cont: false,
    wide: false,
    bold: false,
};

pub struct Canvas {
    pub width: usize,
    pub height: usize,
    pub cells: Vec<Cell>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrameKind {
    Full,
    Diff,
    Unchanged,
}

#[derive(Clone, Copy, Debug)]
pub struct FrameReport {
    pub kind: FrameKind,
    pub bytes: usize,
    pub changed_cells: usize,
    pub visible_cells: usize,
    pub full_cost: usize,
    pub diff_cost: usize,
    pub sgr_bytes: usize,
    pub cursor_bytes: usize,
    pub glyph_bytes: usize,
}

#[derive(Clone, Copy, Debug, Default)]
struct ByteParts {
    sgr: usize,
    cursor: usize,
    glyph: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ActiveStyle {
    fg: Option<Rgb>,
    bg: Option<Rgb>,
    bold: bool,
}

impl ActiveStyle {
    const INITIAL: Self = Self {
        fg: None,
        bg: None,
        bold: false,
    };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct CursorPos {
    row: usize,
    col: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CursorMove {
    None,
    Cr,
    Back,
    Lf,
    NextLine,
    Cuf(usize),
    Cub(usize),
    Cuu(usize),
    Cud(usize),
    Cha(usize),
    Vpa(usize),
    Cup { row: usize, col: usize },
}

pub struct FrameEncoder {
    previous: Vec<Cell>,
    width: usize,
    height: usize,
    style: ActiveStyle,
    cursor: Option<CursorPos>,
}

impl FrameEncoder {
    pub fn new() -> Self {
        Self {
            previous: Vec::new(),
            width: 0,
            height: 0,
            style: ActiveStyle::INITIAL,
            cursor: None,
        }
    }

    pub fn encode(&mut self, canvas: &Canvas, clear: bool, out: &mut Vec<u8>) -> FrameReport {
        out.clear();
        let width = canvas.width;
        let height = canvas.height;
        let total = width.saturating_mul(height);
        let size_changed =
            self.width != width || self.height != height || self.previous.len() != total;
        if size_changed || clear {
            let visible_cells = count_visible(&canvas.cells);
            let start_style = if clear {
                ActiveStyle::INITIAL
            } else {
                self.style
            };
            let (bytes, final_style, parts) = encode_full(canvas, clear, start_style, out);
            self.style = final_style;
            self.cursor = Some(final_cursor(width, height));
            self.remember(canvas);
            return FrameReport {
                kind: FrameKind::Full,
                bytes,
                changed_cells: visible_cells,
                visible_cells,
                full_cost: bytes,
                diff_cost: usize::MAX,
                sgr_bytes: parts.sgr,
                cursor_bytes: parts.cursor,
                glyph_bytes: parts.glyph,
            };
        }
        let visible_cells = count_visible(&canvas.cells);
        out.extend_from_slice(b"\x1b[?2026h");
        let diff_start = out.len();
        let (changed_cells, diff_style, diff_cursor, full_inner, parts) =
            walk_diff_and_estimate_full(canvas, &self.previous, self.style, self.cursor, out);
        let inner_bytes = out.len() - diff_start;
        if changed_cells == 0 {
            out.clear();
            return FrameReport {
                kind: FrameKind::Unchanged,
                bytes: 0,
                changed_cells: 0,
                visible_cells,
                full_cost: 19 + full_inner,
                diff_cost: 0,
                sgr_bytes: 0,
                cursor_bytes: 0,
                glyph_bytes: 0,
            };
        }
        out.extend_from_slice(b"\x1b[?2026l");
        let diff_cost = 16 + inner_bytes;
        debug_assert_eq!(out.len(), diff_cost);
        let full_cost = 19 + full_inner;
        if diff_cost < full_cost {
            self.style = diff_style;
            self.cursor = diff_cursor;
            self.remember(canvas);
            return FrameReport {
                kind: FrameKind::Diff,
                bytes: diff_cost,
                changed_cells,
                visible_cells,
                full_cost,
                diff_cost,
                sgr_bytes: parts.sgr,
                cursor_bytes: parts.cursor,
                glyph_bytes: parts.glyph,
            };
        }

        let (full_bytes, final_style, parts) = encode_full(canvas, false, self.style, out);
        debug_assert_eq!(full_bytes, full_cost);
        self.style = final_style;
        self.cursor = Some(final_cursor(width, height));
        self.remember(canvas);
        FrameReport {
            kind: FrameKind::Full,
            bytes: full_bytes,
            changed_cells,
            visible_cells,
            full_cost: full_bytes,
            diff_cost,
            sgr_bytes: parts.sgr,
            cursor_bytes: parts.cursor,
            glyph_bytes: parts.glyph,
        }
    }

    fn remember(&mut self, canvas: &Canvas) {
        self.width = canvas.width;
        self.height = canvas.height;
        self.previous.clear();
        self.previous.extend_from_slice(&canvas.cells);
    }
}

impl Default for FrameEncoder {
    fn default() -> Self {
        Self::new()
    }
}

fn final_cursor(width: usize, height: usize) -> CursorPos {
    if height == 0 {
        return CursorPos { row: 0, col: 0 };
    }
    CursorPos {
        row: height - 1,
        col: if width > 0 { width } else { 0 },
    }
}

fn count_visible(cells: &[Cell]) -> usize {
    cells.iter().filter(|cell| !cell.cont).count()
}

fn cell_changed(cells: &[Cell], previous: &[Cell], idx: usize, width: usize, x: usize) -> bool {
    let cell = cells[idx];
    cell != previous[idx] || (cell.wide && x + 1 < width && cells[idx + 1] != previous[idx + 1])
}

struct ByteWriter<'a> {
    out: &'a mut Vec<u8>,
    parts: ByteParts,
}

impl<'a> ByteWriter<'a> {
    fn new(out: &'a mut Vec<u8>) -> Self {
        Self {
            out,
            parts: ByteParts::default(),
        }
    }

    #[inline]
    fn extend(&mut self, bytes: &[u8]) {
        self.out.extend_from_slice(bytes);
    }

    #[inline]
    fn glyph(&mut self, ch: char) {
        let code = ch as u32;
        if code < 0x80 {
            self.out.push(code as u8);
            self.parts.glyph += 1;
            return;
        }
        let mut buffer = [0u8; 4];
        let encoded = ch.encode_utf8(&mut buffer);
        let bytes = encoded.as_bytes();
        self.out.extend_from_slice(bytes);
        self.parts.glyph += bytes.len();
    }

    fn sgr_delta(&mut self, active: &mut ActiveStyle, cell: &Cell) {
        self.sgr_values(active, cell.fg, cell.bg, cell.bold);
    }

    fn sgr_values(&mut self, active: &mut ActiveStyle, fg: Rgb, bg: Rgb, bold: bool) {
        let fg_changed = active.fg != Some(fg);
        let bg_changed = active.bg != Some(bg);
        let bold_changed = active.bold != bold;
        if fg_changed || bg_changed || bold_changed {
            let mut buffer = [0u8; 64];
            let mut len = 0usize;
            buffer[len] = 0x1b;
            buffer[len + 1] = b'[';
            len += 2;
            let mut parts = 0usize;
            if fg_changed {
                buffer[len..len + 5].copy_from_slice(b"38;2;");
                len += 5;
                append_rgb_params(&mut buffer, &mut len, fg);
                parts += 1;
            }
            if bg_changed {
                if parts > 0 {
                    buffer[len] = b';';
                    len += 1;
                }
                buffer[len..len + 5].copy_from_slice(b"48;2;");
                len += 5;
                append_rgb_params(&mut buffer, &mut len, bg);
                parts += 1;
            }
            if bold_changed {
                if parts > 0 {
                    buffer[len] = b';';
                    len += 1;
                }
                if bold {
                    buffer[len] = b'1';
                    len += 1;
                } else {
                    buffer[len] = b'2';
                    buffer[len + 1] = b'2';
                    len += 2;
                }
            }
            buffer[len] = b'm';
            len += 1;
            self.out.extend_from_slice(&buffer[..len]);
            self.parts.sgr += len;
        }
        active.fg = Some(fg);
        active.bg = Some(bg);
        active.bold = bold;
    }

    fn cursor_move(&mut self, plan: CursorMove) {
        let mut buffer = [0u8; 32];
        let mut len = 0usize;
        match plan {
            CursorMove::None => return,
            CursorMove::Cr => {
                buffer[0] = b'\r';
                len = 1;
            }
            CursorMove::Back => {
                buffer[0] = 0x08;
                len = 1;
            }
            CursorMove::Lf => {
                buffer[0] = b'\n';
                len = 1;
            }
            CursorMove::NextLine => {
                buffer[0] = b'\r';
                buffer[1] = b'\n';
                len = 2;
            }
            CursorMove::Cuf(distance) => {
                buffer[len] = 0x1b;
                buffer[len + 1] = b'[';
                len += 2;
                if distance > 1 {
                    append_usize(&mut buffer, &mut len, distance);
                }
                buffer[len] = b'C';
                len += 1;
            }
            CursorMove::Cub(distance) => {
                buffer[len] = 0x1b;
                buffer[len + 1] = b'[';
                len += 2;
                if distance > 1 {
                    append_usize(&mut buffer, &mut len, distance);
                }
                buffer[len] = b'D';
                len += 1;
            }
            CursorMove::Cuu(distance) => {
                buffer[len] = 0x1b;
                buffer[len + 1] = b'[';
                len += 2;
                if distance > 1 {
                    append_usize(&mut buffer, &mut len, distance);
                }
                buffer[len] = b'A';
                len += 1;
            }
            CursorMove::Cud(distance) => {
                buffer[len] = 0x1b;
                buffer[len + 1] = b'[';
                len += 2;
                if distance > 1 {
                    append_usize(&mut buffer, &mut len, distance);
                }
                buffer[len] = b'B';
                len += 1;
            }
            CursorMove::Cha(col) => {
                buffer[len..len + 2].copy_from_slice(b"\x1b[");
                len += 2;
                append_usize(&mut buffer, &mut len, col + 1);
                buffer[len] = b'G';
                len += 1;
            }
            CursorMove::Vpa(row) => {
                buffer[len..len + 2].copy_from_slice(b"\x1b[");
                len += 2;
                append_usize(&mut buffer, &mut len, row + 1);
                buffer[len] = b'd';
                len += 1;
            }
            CursorMove::Cup { row, col } => {
                buffer[len..len + 2].copy_from_slice(b"\x1b[");
                len += 2;
                if row == 0 && col == 0 {
                    buffer[len..len + 1].copy_from_slice(b"H");
                    len += 1;
                } else if col == 0 {
                    append_usize(&mut buffer, &mut len, row + 1);
                    buffer[len] = b'H';
                    len += 1;
                } else {
                    append_usize(&mut buffer, &mut len, row + 1);
                    buffer[len] = b';';
                    len += 1;
                    append_usize(&mut buffer, &mut len, col + 1);
                    buffer[len] = b'H';
                    len += 1;
                }
            }
        }
        self.out.extend_from_slice(&buffer[..len]);
        self.parts.cursor += len;
    }
}

fn append_u8(buffer: &mut [u8], len: &mut usize, value: u8) {
    if value >= 100 {
        buffer[*len] = b'0' + value / 100;
        buffer[*len + 1] = b'0' + (value / 10) % 10;
        buffer[*len + 2] = b'0' + value % 10;
        *len += 3;
    } else if value >= 10 {
        buffer[*len] = b'0' + value / 10;
        buffer[*len + 1] = b'0' + value % 10;
        *len += 2;
    } else {
        buffer[*len] = b'0' + value;
        *len += 1;
    }
}

fn append_rgb_params(buffer: &mut [u8], len: &mut usize, rgb: Rgb) {
    append_u8(buffer, len, rgb[0]);
    buffer[*len] = b';';
    *len += 1;
    append_u8(buffer, len, rgb[1]);
    buffer[*len] = b';';
    *len += 1;
    append_u8(buffer, len, rgb[2]);
}

fn append_usize(buffer: &mut [u8], len: &mut usize, value: usize) {
    let mut digits = [0u8; 20];
    let mut index = digits.len();
    let mut value = value;
    loop {
        index -= 1;
        digits[index] = b'0' + (value % 10) as u8;
        value /= 10;
        if value == 0 {
            break;
        }
    }
    let count = digits.len() - index;
    buffer[*len..*len + count].copy_from_slice(&digits[index..]);
    *len += count;
}

fn emit_full_cells(
    cells: &[Cell],
    width: usize,
    height: usize,
    mut active: ActiveStyle,
    out: &mut ByteWriter,
) -> ActiveStyle {
    for y in 0..height {
        let row = y * width;
        for x in 0..width {
            let cell = &cells[row + x];
            if cell.cont {
                continue;
            }
            out.sgr_delta(&mut active, cell);
            out.glyph(cell.ch);
        }
        if y + 1 < height {
            out.extend(b"\r\n");
        }
    }
    active
}

fn encode_full(
    canvas: &Canvas,
    clear: bool,
    start_style: ActiveStyle,
    out: &mut Vec<u8>,
) -> (usize, ActiveStyle, ByteParts) {
    out.clear();
    out.extend_from_slice(b"\x1b[?2026h");
    if clear {
        out.extend_from_slice(b"\x1b[0m\x1b[2J");
    }
    out.extend_from_slice(b"\x1b[H");
    let (final_style, parts) = {
        let mut writer = ByteWriter::new(out);
        let style = emit_full_cells(
            &canvas.cells,
            canvas.width,
            canvas.height,
            start_style,
            &mut writer,
        );
        (style, writer.parts)
    };
    out.extend_from_slice(b"\x1b[?2026l");
    (out.len(), final_style, parts)
}

fn decimal_digits_u8(value: u8) -> usize {
    if value >= 100 {
        3
    } else if value >= 10 {
        2
    } else {
        1
    }
}

fn sgr_values_len(active: ActiveStyle, fg: Rgb, bg: Rgb, bold: bool) -> usize {
    let mut parts = 0usize;
    let mut len = 0usize;
    if active.fg != Some(fg) {
        parts += 1;
        len += 7 + decimal_digits_u8(fg[0]) + decimal_digits_u8(fg[1]) + decimal_digits_u8(fg[2]);
    }
    if active.bg != Some(bg) {
        parts += 1;
        len += 7 + decimal_digits_u8(bg[0]) + decimal_digits_u8(bg[1]) + decimal_digits_u8(bg[2]);
    }
    if active.bold != bold {
        parts += 1;
        len += if bold { 1 } else { 2 };
    }
    if parts == 0 {
        0
    } else {
        3 + len + parts - 1
    }
}

#[inline]
fn sgr_delta_len(active: ActiveStyle, cell: &Cell) -> usize {
    sgr_values_len(active, cell.fg, cell.bg, cell.bold)
}

fn digits_usize_len(value: usize) -> usize {
    if value < 10 {
        1
    } else if value < 100 {
        2
    } else if value < 1_000 {
        3
    } else if value < 10_000 {
        4
    } else {
        5
    }
}

#[inline]
fn cursor_move_len(plan: CursorMove) -> usize {
    match plan {
        CursorMove::None => 0,
        CursorMove::Cr | CursorMove::Back | CursorMove::Lf => 1,
        CursorMove::NextLine => 2,
        CursorMove::Cuf(distance)
        | CursorMove::Cub(distance)
        | CursorMove::Cuu(distance)
        | CursorMove::Cud(distance) => {
            if distance == 1 {
                3
            } else {
                3 + digits_usize_len(distance)
            }
        }
        CursorMove::Cha(col) => 3 + digits_usize_len(col + 1),
        CursorMove::Vpa(row) => 3 + digits_usize_len(row + 1),
        CursorMove::Cup { row, col } => {
            if row == 0 && col == 0 {
                3
            } else if col == 0 {
                3 + digits_usize_len(row + 1)
            } else {
                4 + digits_usize_len(row + 1) + digits_usize_len(col + 1)
            }
        }
    }
}

fn choose_move(from: Option<CursorPos>, width: usize, row: usize, col: usize) -> CursorMove {
    let Some(from) = from else {
        return CursorMove::Cup { row, col };
    };
    if from.row == row && from.col == col {
        return CursorMove::None;
    }
    if from.col == width && row == from.row + 1 && col == 0 {
        return CursorMove::None;
    }
    let mut best = CursorMove::Cup { row, col };
    let mut best_len = cursor_move_len(best);
    let mut consider = |plan: CursorMove| {
        let length = cursor_move_len(plan);
        if length < best_len {
            best = plan;
            best_len = length;
        }
    };
    if from.row == row {
        if col == 0 && from.col != 0 {
            consider(CursorMove::Cr);
        }
        if from.col < width && from.col > 0 {
            if col + 1 == from.col {
                consider(CursorMove::Back);
            } else if col < from.col {
                consider(CursorMove::Cub(from.col - col));
            }
            if col > from.col {
                consider(CursorMove::Cuf(col - from.col));
            }
        }
        consider(CursorMove::Cha(col));
    } else {
        if col == 0 && row == from.row + 1 {
            if from.col == 0 {
                consider(CursorMove::Lf);
            } else {
                consider(CursorMove::NextLine);
            }
        }
        if from.col == col && from.col < width {
            if row > from.row {
                consider(CursorMove::Cud(row - from.row));
            } else {
                consider(CursorMove::Cuu(from.row - row));
            }
            consider(CursorMove::Vpa(row));
        }
    }
    best
}

fn walk_diff_and_estimate_full(
    canvas: &Canvas,
    previous: &[Cell],
    initial_style: ActiveStyle,
    initial_cursor: Option<CursorPos>,
    out: &mut Vec<u8>,
) -> (usize, ActiveStyle, Option<CursorPos>, usize, ByteParts) {
    let mut writer = ByteWriter::new(out);
    let mut active = initial_style;
    let mut full_active = initial_style;
    let mut full_bytes = 0usize;
    let mut cursor = initial_cursor;
    let mut changed_cells = 0usize;
    let width = canvas.width;
    let height = canvas.height;
    for y in 0..height {
        let row = y * width;
        let mut x = 0usize;
        let mut in_run = false;
        while x < width {
            let idx = row + x;
            let cell = canvas.cells[idx];
            if cell.cont {
                x += 1;
                continue;
            }
            full_bytes += sgr_delta_len(full_active, &cell);
            full_active.fg = Some(cell.fg);
            full_active.bg = Some(cell.bg);
            full_active.bold = cell.bold;
            full_bytes += cell.ch.len_utf8();
            let span = if cell.wide { 2 } else { 1 };
            if !cell_changed(&canvas.cells, previous, idx, width, x) {
                in_run = false;
                x += span;
                continue;
            }
            if !in_run {
                writer.cursor_move(choose_move(cursor, width, y, x));
                in_run = true;
            }
            writer.sgr_delta(&mut active, &cell);
            writer.glyph(cell.ch);
            changed_cells += 1;
            let next_col = x + span;
            cursor = Some(CursorPos {
                row: y,
                col: if next_col >= width { width } else { next_col },
            });
            x = next_col;
        }
        if y + 1 < height {
            full_bytes += 2;
        }
    }
    (changed_cells, active, cursor, full_bytes, writer.parts)
}

impl Canvas {
    pub fn new(width: usize, height: usize) -> Self {
        let len = width
            .checked_mul(height)
            .expect("canvas dimensions overflow");
        Self {
            width,
            height,
            cells: vec![EMPTY_CELL; len],
        }
    }

    pub fn set_cell(&mut self, x: i32, y: i32, ch: char, style: Style) {
        if !self.in_bounds(x, y) {
            return;
        }
        let width = char_width(ch);
        if width == 0 {
            return;
        }

        let px = x as usize;
        let py = y as usize;
        let idx = py * self.width + px;
        let bg = style.bg.unwrap_or(self.cells[idx].bg);

        if width == 2 {
            if px + 1 >= self.width {
                return;
            }
            self.detach_at(px, py);
            self.detach_at(px + 1, py);
            self.cells[idx] = Cell {
                ch,
                fg: style.fg,
                bg,
                cont: false,
                wide: true,
                bold: style.bold,
            };
            self.cells[idx + 1] = Cell {
                ch: ' ',
                fg: style.fg,
                bg,
                cont: true,
                wide: false,
                bold: style.bold,
            };
        } else {
            self.detach_at(px, py);
            self.cells[idx] = Cell {
                ch,
                fg: style.fg,
                bg,
                cont: false,
                wide: false,
                bold: style.bold,
            };
        }
    }

    /// Writes one world pixel per half-cell: top pixel as foreground, bottom as background.
    pub fn put_halfblock(&mut self, x: i32, y: i32, top: Rgb, bottom: Rgb) {
        self.set_cell(x, y, '▀', Style::fg(top).with_bg(bottom));
    }

    /// Writes text at `(x, y)`. Newlines move to `y + 1` at the original `x`.
    /// Returns the cursor x after the final character, excluding that character.
    pub fn put_text(&mut self, x: i32, y: i32, text: &str, style: Style) -> i32 {
        let start_x = x;
        let mut cx = x;
        let mut cy = y;

        for ch in text.chars() {
            if ch == '\n' {
                cy = cy.saturating_add(1);
                cx = start_x;
                continue;
            }

            let width = char_width(ch);
            if width == 0 {
                continue;
            }

            if cy >= 0
                && (cy as usize) < self.height
                && cx >= 0
                && (cx as i64) + (width as i64) <= self.width as i64
            {
                self.set_cell(cx, cy, ch, style);
            }
            cx = cx.saturating_add(width as i32);
        }

        cx
    }

    pub fn fill_rect(&mut self, x: i32, y: i32, w: i32, h: i32, bg: Rgb) {
        self.fill_rect_styled(x, y, w, h, Style::fg(DEFAULT_FG).with_bg(bg));
    }

    pub fn fill_rect_styled(&mut self, x: i32, y: i32, w: i32, h: i32, style: Style) {
        let Some((x0, y0, x1, y1)) = self.clipped_rect(x, y, w, h) else {
            return;
        };

        for py in y0..y1 {
            for px in x0..x1 {
                self.set_cell(px as i32, py as i32, ' ', style);
            }
        }
    }

    /// Centers a single line horizontally and returns its starting x.
    pub fn put_centered(&mut self, y: i32, text: &str, style: Style) -> i32 {
        let text_width = Self::text_width(text);
        let x = (self.width.saturating_sub(text_width) / 2) as i32;
        self.put_text(x, y, text, style);
        x
    }

    /// Blends each half-block pixel toward `tint` by `amount`, then multiplies by `factor`.
    /// Non-half-block cells only have their background adjusted.
    #[allow(clippy::too_many_arguments)]
    pub fn shade_rect_pixels(
        &mut self,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        factor: f32,
        tint: Rgb,
        amount: f32,
    ) {
        let Some((x0, y0, x1, y1)) = self.clipped_rect(x, y, w, h) else {
            return;
        };

        for py in y0..y1 {
            let row = py * self.width;
            for px in x0..x1 {
                let cell = &mut self.cells[row + px];
                if is_halfblock(cell) {
                    cell.fg = shade_color(cell.fg, factor, tint, amount);
                    cell.bg = shade_color(cell.bg, factor, tint, amount);
                } else {
                    cell.bg = shade_color(cell.bg, factor, tint, amount);
                }
            }
        }
    }

    /// Returns the average of the two pixels for a half-block, otherwise the background.
    #[allow(dead_code)]
    pub fn cell_color(&self, x: i32, y: i32) -> Rgb {
        if !self.in_bounds(x, y) {
            return DEFAULT_BG;
        }
        let cell = &self.cells[y as usize * self.width + x as usize];
        if is_halfblock(cell) {
            [
                average_channel(cell.fg[0], cell.bg[0]),
                average_channel(cell.fg[1], cell.bg[1]),
                average_channel(cell.fg[2], cell.bg[2]),
            ]
        } else {
            cell.bg
        }
    }

    pub fn to_ansi(&self, synchronized: bool) -> String {
        let cell_count = self.width.saturating_mul(self.height);
        let capacity = cell_count
            .saturating_mul(48)
            .saturating_add(self.height.saturating_mul(2))
            .saturating_add(48);
        let mut out = String::with_capacity(capacity);
        self.write_ansi(&mut out, synchronized);
        out
    }

    pub fn write_ansi(&self, out: &mut String, synchronized: bool) {
        out.clear();
        if synchronized {
            out.push_str("\x1b[?2026h");
        }
        out.push_str("\x1b[H");

        let mut active: Option<(Rgb, Rgb, bool)> = None;
        for y in 0..self.height {
            let row = y * self.width;
            for x in 0..self.width {
                let cell = &self.cells[row + x];
                if cell.cont {
                    continue;
                }

                let style = (cell.fg, cell.bg, cell.bold);
                if active != Some(style) {
                    push_sgr(out, cell.fg, cell.bg, cell.bold);
                    active = Some(style);
                }
                out.push(cell.ch);
            }
            if y + 1 < self.height {
                out.push_str("\r\n");
            }
        }

        if synchronized {
            out.push_str("\x1b[?2026l");
        }
        out.push_str("\x1b[0m");
    }

    pub fn text_width(text: &str) -> usize {
        text.chars().map(char_width).sum()
    }

    #[inline]
    fn in_bounds(&self, x: i32, y: i32) -> bool {
        x >= 0 && y >= 0 && (x as usize) < self.width && (y as usize) < self.height
    }

    fn clipped_rect(&self, x: i32, y: i32, w: i32, h: i32) -> Option<(usize, usize, usize, usize)> {
        if w <= 0 || h <= 0 || self.width == 0 || self.height == 0 {
            return None;
        }
        let x0 = (x as i64).max(0);
        let y0 = (y as i64).max(0);
        let x1 = (x as i64 + w as i64).min(self.width as i64);
        let y1 = (y as i64 + h as i64).min(self.height as i64);
        if x0 >= x1 || y0 >= y1 {
            None
        } else {
            Some((x0 as usize, y0 as usize, x1 as usize, y1 as usize))
        }
    }

    fn blank_at(&mut self, x: usize, y: usize) {
        let cell = &mut self.cells[y * self.width + x];
        cell.ch = ' ';
        cell.cont = false;
        cell.wide = false;
    }

    fn detach_at(&mut self, x: usize, y: usize) {
        let cell = self.cells[y * self.width + x];
        if cell.cont && x > 0 {
            self.blank_at(x - 1, y);
        }
        if cell.wide && x + 1 < self.width {
            self.blank_at(x + 1, y);
        }
    }
}

pub fn spans_width(spans: &[(&str, Style)]) -> i32 {
    spans
        .iter()
        .map(|(text, _)| Canvas::text_width(text) as i32)
        .sum()
}

pub fn draw_spans(canvas: &mut Canvas, x: i32, y: i32, spans: &[(&str, Style)]) -> i32 {
    let mut cx = x;
    for (text, style) in spans {
        cx = canvas.put_text(cx, y, text, *style);
    }
    cx
}

#[inline]
fn is_halfblock(cell: &Cell) -> bool {
    let code = cell.ch as u32;
    !cell.cont
        && !cell.wide
        && (matches!(
            cell.ch,
            '▀' | '▄'
                | '█'
                | '▌'
                | '▐'
                | '▁'
                | '▂'
                | '▃'
                | '▅'
                | '▆'
                | '▇'
                | '▉'
                | '▊'
                | '▋'
                | '▍'
                | '▎'
                | '▏'
                | '▔'
                | '▕'
                | '▘'
                | '▝'
                | '▖'
                | '▗'
                | '▚'
                | '▞'
                | '▛'
                | '▜'
                | '▙'
                | '▟'
        ) || (0x1CC00..=0x1CEFF).contains(&code)
            || (0x1FB00..=0x1FB3B).contains(&code)
            || (0x2800..=0x28FF).contains(&code))
}

#[inline]
#[allow(dead_code)]
fn average_channel(a: u8, b: u8) -> u8 {
    ((a as u16 + b as u16) / 2) as u8
}

fn shade_color(color: Rgb, factor: f32, tint: Rgb, amount: f32) -> Rgb {
    let t = if amount.is_nan() {
        0.0
    } else {
        amount.clamp(0.0, 1.0)
    };
    let f = if factor.is_nan() || factor < 0.0 {
        0.0
    } else {
        factor
    };
    let channel = |value: u8, target: u8| -> u8 {
        let blended = value as f32 + (target as f32 - value as f32) * t;
        (blended * f).round().clamp(0.0, 255.0) as u8
    };
    [
        channel(color[0], tint[0]),
        channel(color[1], tint[1]),
        channel(color[2], tint[2]),
    ]
}

fn push_sgr(out: &mut String, fg: Rgb, bg: Rgb, bold: bool) {
    out.push_str("\x1b[0;38;2;");
    push_rgb(out, fg);
    out.push_str(";48;2;");
    push_rgb(out, bg);
    if bold {
        out.push_str(";1m");
    } else {
        out.push('m');
    }
}

fn push_rgb(out: &mut String, rgb: Rgb) {
    push_u8(out, rgb[0]);
    out.push(';');
    push_u8(out, rgb[1]);
    out.push(';');
    push_u8(out, rgb[2]);
}

fn push_u8(out: &mut String, value: u8) {
    if value >= 100 {
        out.push((b'0' + value / 100) as char);
        out.push((b'0' + (value / 10) % 10) as char);
        out.push((b'0' + value % 10) as char);
    } else if value >= 10 {
        out.push((b'0' + value / 10) as char);
        out.push((b'0' + value % 10) as char);
    } else {
        out.push((b'0' + value) as char);
    }
}

#[inline]
fn in_ranges(ranges: &[(u32, u32)], cp: u32) -> bool {
    let mut low = 0;
    let mut high = ranges.len();
    while low < high {
        let mid = low + (high - low) / 2;
        let (start, end) = ranges[mid];
        if cp < start {
            high = mid;
        } else if cp > end {
            low = mid + 1;
        } else {
            return true;
        }
    }
    false
}

/// Terminal cell width: 0 for controls and combining/format marks, 2 for East Asian wide/fullwidth
/// characters and wide emoji, 1 otherwise. Ambiguous-width symbols stay narrow, like Windows Terminal.
pub fn char_width(c: char) -> usize {
    let cp = c as u32;
    if (0x20..0x7F).contains(&cp) {
        return 1;
    }
    if cp < 0x20 || (0x7F..=0x9F).contains(&cp) || in_ranges(ZERO_WIDTH_RANGES, cp) {
        return 0;
    }
    if in_ranges(WIDE_RANGES, cp) {
        2
    } else {
        1
    }
}

const WIDE_RANGES: &[(u32, u32)] = &[
    (0x1100, 0x115F),
    (0x231A, 0x231B),
    (0x2329, 0x232A),
    (0x23E9, 0x23EC),
    (0x23F0, 0x23F0),
    (0x23F3, 0x23F3),
    (0x25FD, 0x25FE),
    (0x2614, 0x2615),
    (0x2630, 0x2637),
    (0x2648, 0x2653),
    (0x267F, 0x267F),
    (0x268A, 0x268F),
    (0x2693, 0x2693),
    (0x26A1, 0x26A1),
    (0x26AA, 0x26AB),
    (0x26BD, 0x26BE),
    (0x26C4, 0x26C5),
    (0x26CE, 0x26CE),
    (0x26D4, 0x26D4),
    (0x26EA, 0x26EA),
    (0x26F2, 0x26F3),
    (0x26F5, 0x26F5),
    (0x26FA, 0x26FA),
    (0x26FD, 0x26FD),
    (0x2705, 0x2705),
    (0x270A, 0x270B),
    (0x2728, 0x2728),
    (0x274C, 0x274C),
    (0x274E, 0x274E),
    (0x2753, 0x2755),
    (0x2757, 0x2757),
    (0x2795, 0x2797),
    (0x27B0, 0x27B0),
    (0x27BF, 0x27BF),
    (0x2B1B, 0x2B1C),
    (0x2B50, 0x2B50),
    (0x2B55, 0x2B55),
    (0x2E80, 0x2E99),
    (0x2E9B, 0x2EF3),
    (0x2F00, 0x2FD5),
    (0x2FF0, 0x3029),
    (0x302E, 0x303E),
    (0x3041, 0x3096),
    (0x309B, 0x30FF),
    (0x3105, 0x312F),
    (0x3131, 0x318E),
    (0x3190, 0x31E5),
    (0x31EF, 0x321E),
    (0x3220, 0x3247),
    (0x3250, 0xA48C),
    (0xA490, 0xA4C6),
    (0xA960, 0xA97C),
    (0xAC00, 0xD7A3),
    (0xF900, 0xFAFF),
    (0xFE10, 0xFE19),
    (0xFE30, 0xFE52),
    (0xFE54, 0xFE66),
    (0xFE68, 0xFE6B),
    (0xFF01, 0xFF60),
    (0xFFE0, 0xFFE6),
    (0x16FE0, 0x16FE3),
    (0x16FF0, 0x16FF1),
    (0x17000, 0x187F7),
    (0x18800, 0x18CD5),
    (0x18CFF, 0x18D08),
    (0x1AFF0, 0x1AFF3),
    (0x1AFF5, 0x1AFFB),
    (0x1AFFD, 0x1AFFE),
    (0x1B000, 0x1B122),
    (0x1B132, 0x1B132),
    (0x1B150, 0x1B152),
    (0x1B155, 0x1B155),
    (0x1B164, 0x1B167),
    (0x1B170, 0x1B2FB),
    (0x1D300, 0x1D356),
    (0x1D360, 0x1D376),
    (0x1F004, 0x1F004),
    (0x1F0CF, 0x1F0CF),
    (0x1F18E, 0x1F18E),
    (0x1F191, 0x1F19A),
    (0x1F200, 0x1F202),
    (0x1F210, 0x1F23B),
    (0x1F240, 0x1F248),
    (0x1F250, 0x1F251),
    (0x1F260, 0x1F265),
    (0x1F300, 0x1F320),
    (0x1F32D, 0x1F335),
    (0x1F337, 0x1F37C),
    (0x1F37E, 0x1F393),
    (0x1F3A0, 0x1F3CA),
    (0x1F3CF, 0x1F3D3),
    (0x1F3E0, 0x1F3F0),
    (0x1F3F4, 0x1F3F4),
    (0x1F3F8, 0x1F43E),
    (0x1F440, 0x1F440),
    (0x1F442, 0x1F4FC),
    (0x1F4FF, 0x1F53D),
    (0x1F54B, 0x1F54E),
    (0x1F550, 0x1F567),
    (0x1F57A, 0x1F57A),
    (0x1F595, 0x1F596),
    (0x1F5A4, 0x1F5A4),
    (0x1F5FB, 0x1F64F),
    (0x1F680, 0x1F6C5),
    (0x1F6CC, 0x1F6CC),
    (0x1F6D0, 0x1F6D2),
    (0x1F6D5, 0x1F6D7),
    (0x1F6DC, 0x1F6DF),
    (0x1F6EB, 0x1F6EC),
    (0x1F6F4, 0x1F6FC),
    (0x1F7E0, 0x1F7EB),
    (0x1F7F0, 0x1F7F0),
    (0x1F90C, 0x1F93A),
    (0x1F93C, 0x1F945),
    (0x1F947, 0x1F9FF),
    (0x1FA70, 0x1FA7C),
    (0x1FA80, 0x1FA89),
    (0x1FA8F, 0x1FAC6),
    (0x1FACE, 0x1FADC),
    (0x1FADF, 0x1FAE9),
    (0x1FAF0, 0x1FAF8),
    (0x20000, 0x2FFFD),
    (0x30000, 0x3FFFD),
];

const ZERO_WIDTH_RANGES: &[(u32, u32)] = &[
    (0x0300, 0x036F),
    (0x0483, 0x0489),
    (0x0591, 0x05BD),
    (0x05BF, 0x05BF),
    (0x05C1, 0x05C2),
    (0x05C4, 0x05C5),
    (0x05C7, 0x05C7),
    (0x0600, 0x0605),
    (0x0610, 0x061A),
    (0x061C, 0x061C),
    (0x064B, 0x065F),
    (0x0670, 0x0670),
    (0x06D6, 0x06DD),
    (0x06DF, 0x06E4),
    (0x06E7, 0x06E8),
    (0x06EA, 0x06ED),
    (0x070F, 0x070F),
    (0x0711, 0x0711),
    (0x0730, 0x074A),
    (0x07A6, 0x07B0),
    (0x07EB, 0x07F3),
    (0x07FD, 0x07FD),
    (0x0816, 0x0819),
    (0x081B, 0x0823),
    (0x0825, 0x0827),
    (0x0829, 0x082D),
    (0x0859, 0x085B),
    (0x0890, 0x0891),
    (0x0897, 0x089F),
    (0x08CA, 0x0902),
    (0x093A, 0x093A),
    (0x093C, 0x093C),
    (0x0941, 0x0948),
    (0x094D, 0x094D),
    (0x0951, 0x0957),
    (0x0962, 0x0963),
    (0x0981, 0x0981),
    (0x09BC, 0x09BC),
    (0x09C1, 0x09C4),
    (0x09CD, 0x09CD),
    (0x09E2, 0x09E3),
    (0x09FE, 0x09FE),
    (0x0A01, 0x0A02),
    (0x0A3C, 0x0A3C),
    (0x0A41, 0x0A42),
    (0x0A47, 0x0A48),
    (0x0A4B, 0x0A4D),
    (0x0A51, 0x0A51),
    (0x0A70, 0x0A71),
    (0x0A75, 0x0A75),
    (0x0A81, 0x0A82),
    (0x0ABC, 0x0ABC),
    (0x0AC1, 0x0AC5),
    (0x0AC7, 0x0AC8),
    (0x0ACD, 0x0ACD),
    (0x0AE2, 0x0AE3),
    (0x0AFA, 0x0AFF),
    (0x0B01, 0x0B01),
    (0x0B3C, 0x0B3C),
    (0x0B3F, 0x0B3F),
    (0x0B41, 0x0B44),
    (0x0B4D, 0x0B4D),
    (0x0B55, 0x0B56),
    (0x0B62, 0x0B63),
    (0x0B82, 0x0B82),
    (0x0BC0, 0x0BC0),
    (0x0BCD, 0x0BCD),
    (0x0C00, 0x0C00),
    (0x0C04, 0x0C04),
    (0x0C3C, 0x0C3C),
    (0x0C3E, 0x0C40),
    (0x0C46, 0x0C48),
    (0x0C4A, 0x0C4D),
    (0x0C55, 0x0C56),
    (0x0C62, 0x0C63),
    (0x0C81, 0x0C81),
    (0x0CBC, 0x0CBC),
    (0x0CBF, 0x0CBF),
    (0x0CC6, 0x0CC6),
    (0x0CCC, 0x0CCD),
    (0x0CE2, 0x0CE3),
    (0x0D00, 0x0D01),
    (0x0D3B, 0x0D3C),
    (0x0D41, 0x0D44),
    (0x0D4D, 0x0D4D),
    (0x0D62, 0x0D63),
    (0x0D81, 0x0D81),
    (0x0DCA, 0x0DCA),
    (0x0DD2, 0x0DD4),
    (0x0DD6, 0x0DD6),
    (0x0E31, 0x0E31),
    (0x0E34, 0x0E3A),
    (0x0E47, 0x0E4E),
    (0x0EB1, 0x0EB1),
    (0x0EB4, 0x0EBC),
    (0x0EC8, 0x0ECE),
    (0x0F18, 0x0F19),
    (0x0F35, 0x0F35),
    (0x0F37, 0x0F37),
    (0x0F39, 0x0F39),
    (0x0F71, 0x0F7E),
    (0x0F80, 0x0F84),
    (0x0F86, 0x0F87),
    (0x0F8D, 0x0F97),
    (0x0F99, 0x0FBC),
    (0x0FC6, 0x0FC6),
    (0x102D, 0x1030),
    (0x1032, 0x1037),
    (0x1039, 0x103A),
    (0x103D, 0x103E),
    (0x1058, 0x1059),
    (0x105E, 0x1060),
    (0x1071, 0x1074),
    (0x1082, 0x1082),
    (0x1085, 0x1086),
    (0x108D, 0x108D),
    (0x109D, 0x109D),
    (0x135D, 0x135F),
    (0x1712, 0x1714),
    (0x1732, 0x1733),
    (0x1752, 0x1753),
    (0x1772, 0x1773),
    (0x17B4, 0x17B5),
    (0x17B7, 0x17BD),
    (0x17C6, 0x17C6),
    (0x17C9, 0x17D3),
    (0x17DD, 0x17DD),
    (0x180B, 0x180F),
    (0x1885, 0x1886),
    (0x18A9, 0x18A9),
    (0x1920, 0x1922),
    (0x1927, 0x1928),
    (0x1932, 0x1932),
    (0x1939, 0x193B),
    (0x1A17, 0x1A18),
    (0x1A1B, 0x1A1B),
    (0x1A56, 0x1A56),
    (0x1A58, 0x1A5E),
    (0x1A60, 0x1A60),
    (0x1A62, 0x1A62),
    (0x1A65, 0x1A6C),
    (0x1A73, 0x1A7C),
    (0x1A7F, 0x1A7F),
    (0x1AB0, 0x1ACE),
    (0x1B00, 0x1B03),
    (0x1B34, 0x1B34),
    (0x1B36, 0x1B3A),
    (0x1B3C, 0x1B3C),
    (0x1B42, 0x1B42),
    (0x1B6B, 0x1B73),
    (0x1B80, 0x1B81),
    (0x1BA2, 0x1BA5),
    (0x1BA8, 0x1BA9),
    (0x1BAB, 0x1BAD),
    (0x1BE6, 0x1BE6),
    (0x1BE8, 0x1BE9),
    (0x1BED, 0x1BED),
    (0x1BEF, 0x1BF1),
    (0x1C2C, 0x1C33),
    (0x1C36, 0x1C37),
    (0x1CD0, 0x1CD2),
    (0x1CD4, 0x1CE0),
    (0x1CE2, 0x1CE8),
    (0x1CED, 0x1CED),
    (0x1CF4, 0x1CF4),
    (0x1CF8, 0x1CF9),
    (0x1DC0, 0x1DFF),
    (0x200B, 0x200F),
    (0x202A, 0x202E),
    (0x2060, 0x2064),
    (0x2066, 0x206F),
    (0x20D0, 0x20F0),
    (0x2CEF, 0x2CF1),
    (0x2D7F, 0x2D7F),
    (0x2DE0, 0x2DFF),
    (0x302A, 0x302D),
    (0x3099, 0x309A),
    (0xA66F, 0xA672),
    (0xA674, 0xA67D),
    (0xA69E, 0xA69F),
    (0xA6F0, 0xA6F1),
    (0xA802, 0xA802),
    (0xA806, 0xA806),
    (0xA80B, 0xA80B),
    (0xA825, 0xA826),
    (0xA82C, 0xA82C),
    (0xA8C4, 0xA8C5),
    (0xA8E0, 0xA8F1),
    (0xA8FF, 0xA8FF),
    (0xA926, 0xA92D),
    (0xA947, 0xA951),
    (0xA980, 0xA982),
    (0xA9B3, 0xA9B3),
    (0xA9B6, 0xA9B9),
    (0xA9BC, 0xA9BD),
    (0xA9E5, 0xA9E5),
    (0xAA29, 0xAA2E),
    (0xAA31, 0xAA32),
    (0xAA35, 0xAA36),
    (0xAA43, 0xAA43),
    (0xAA4C, 0xAA4C),
    (0xAA7C, 0xAA7C),
    (0xAAB0, 0xAAB0),
    (0xAAB2, 0xAAB4),
    (0xAAB7, 0xAAB8),
    (0xAABE, 0xAABF),
    (0xAAC1, 0xAAC1),
    (0xAAEC, 0xAAED),
    (0xAAF6, 0xAAF6),
    (0xABE5, 0xABE5),
    (0xABE8, 0xABE8),
    (0xABED, 0xABED),
    (0xFB1E, 0xFB1E),
    (0xFE00, 0xFE0F),
    (0xFE20, 0xFE2F),
    (0xFEFF, 0xFEFF),
    (0xFFF9, 0xFFFB),
    (0x101FD, 0x101FD),
    (0x102E0, 0x102E0),
    (0x10376, 0x1037A),
    (0x10A01, 0x10A03),
    (0x10A05, 0x10A06),
    (0x10A0C, 0x10A0F),
    (0x10A38, 0x10A3A),
    (0x10A3F, 0x10A3F),
    (0x10AE5, 0x10AE6),
    (0x10D24, 0x10D27),
    (0x10D69, 0x10D6D),
    (0x10EAB, 0x10EAC),
    (0x10EFC, 0x10EFF),
    (0x10F46, 0x10F50),
    (0x10F82, 0x10F85),
    (0x11001, 0x11001),
    (0x11038, 0x11046),
    (0x11070, 0x11070),
    (0x11073, 0x11074),
    (0x1107F, 0x11081),
    (0x110B3, 0x110B6),
    (0x110B9, 0x110BA),
    (0x110BD, 0x110BD),
    (0x110C2, 0x110C2),
    (0x110CD, 0x110CD),
    (0x11100, 0x11102),
    (0x11127, 0x1112B),
    (0x1112D, 0x11134),
    (0x11173, 0x11173),
    (0x11180, 0x11181),
    (0x111B6, 0x111BE),
    (0x111C9, 0x111CC),
    (0x111CF, 0x111CF),
    (0x1122F, 0x11231),
    (0x11234, 0x11234),
    (0x11236, 0x11237),
    (0x1123E, 0x1123E),
    (0x11241, 0x11241),
    (0x112DF, 0x112DF),
    (0x112E3, 0x112EA),
    (0x11300, 0x11301),
    (0x1133B, 0x1133C),
    (0x11340, 0x11340),
    (0x11366, 0x1136C),
    (0x11370, 0x11374),
    (0x113BB, 0x113C0),
    (0x113CE, 0x113CE),
    (0x113D0, 0x113D0),
    (0x113D2, 0x113D2),
    (0x113E1, 0x113E2),
    (0x11438, 0x1143F),
    (0x11442, 0x11444),
    (0x11446, 0x11446),
    (0x1145E, 0x1145E),
    (0x114B3, 0x114B8),
    (0x114BA, 0x114BA),
    (0x114BF, 0x114C0),
    (0x114C2, 0x114C3),
    (0x115B2, 0x115B5),
    (0x115BC, 0x115BD),
    (0x115BF, 0x115C0),
    (0x115DC, 0x115DD),
    (0x11633, 0x1163A),
    (0x1163D, 0x1163D),
    (0x1163F, 0x11640),
    (0x116AB, 0x116AB),
    (0x116AD, 0x116AD),
    (0x116B0, 0x116B5),
    (0x116B7, 0x116B7),
    (0x1171D, 0x1171D),
    (0x1171F, 0x1171F),
    (0x11722, 0x11725),
    (0x11727, 0x1172B),
    (0x1182F, 0x11837),
    (0x11839, 0x1183A),
    (0x1193B, 0x1193C),
    (0x1193E, 0x1193E),
    (0x11943, 0x11943),
    (0x119D4, 0x119D7),
    (0x119DA, 0x119DB),
    (0x119E0, 0x119E0),
    (0x11A01, 0x11A0A),
    (0x11A33, 0x11A38),
    (0x11A3B, 0x11A3E),
    (0x11A47, 0x11A47),
    (0x11A51, 0x11A56),
    (0x11A59, 0x11A5B),
    (0x11A8A, 0x11A96),
    (0x11A98, 0x11A99),
    (0x11C30, 0x11C36),
    (0x11C38, 0x11C3D),
    (0x11C3F, 0x11C3F),
    (0x11C92, 0x11CA7),
    (0x11CAA, 0x11CB0),
    (0x11CB2, 0x11CB3),
    (0x11CB5, 0x11CB6),
    (0x11D31, 0x11D36),
    (0x11D3A, 0x11D3A),
    (0x11D3C, 0x11D3D),
    (0x11D3F, 0x11D45),
    (0x11D47, 0x11D47),
    (0x11D90, 0x11D91),
    (0x11D95, 0x11D95),
    (0x11D97, 0x11D97),
    (0x11EF3, 0x11EF4),
    (0x11F00, 0x11F01),
    (0x11F36, 0x11F3A),
    (0x11F40, 0x11F40),
    (0x11F42, 0x11F42),
    (0x11F5A, 0x11F5A),
    (0x13430, 0x13440),
    (0x13447, 0x13455),
    (0x1611E, 0x16129),
    (0x1612D, 0x1612F),
    (0x16AF0, 0x16AF4),
    (0x16B30, 0x16B36),
    (0x16F4F, 0x16F4F),
    (0x16F8F, 0x16F92),
    (0x16FE4, 0x16FE4),
    (0x1BC9D, 0x1BC9E),
    (0x1BCA0, 0x1BCA3),
    (0x1CF00, 0x1CF2D),
    (0x1CF30, 0x1CF46),
    (0x1D167, 0x1D169),
    (0x1D173, 0x1D182),
    (0x1D185, 0x1D18B),
    (0x1D1AA, 0x1D1AD),
    (0x1D242, 0x1D244),
    (0x1DA00, 0x1DA36),
    (0x1DA3B, 0x1DA6C),
    (0x1DA75, 0x1DA75),
    (0x1DA84, 0x1DA84),
    (0x1DA9B, 0x1DA9F),
    (0x1DAA1, 0x1DAAF),
    (0x1E000, 0x1E006),
    (0x1E008, 0x1E018),
    (0x1E01B, 0x1E021),
    (0x1E023, 0x1E024),
    (0x1E026, 0x1E02A),
    (0x1E08F, 0x1E08F),
    (0x1E130, 0x1E136),
    (0x1E2AE, 0x1E2AE),
    (0x1E2EC, 0x1E2EF),
    (0x1E4EC, 0x1E4EF),
    (0x1E5EE, 0x1E5EF),
    (0x1E8D0, 0x1E8D6),
    (0x1E944, 0x1E94A),
    (0xE0001, 0xE0001),
    (0xE0020, 0xE007F),
    (0xE0100, 0xE01EF),
];

#[cfg(test)]
mod tests;
