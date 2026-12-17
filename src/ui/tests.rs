use super::*;

fn row(canvas: &Canvas, y: usize) -> &[Cell] {
    let start = y * canvas.width;
    &canvas.cells[start..start + canvas.width]
}

#[test]
fn char_width_categories() {
    for ch in [
        'A', ' ', '~', '·', '─', '│', '▀', '█', '░', '▒', '▓', '→', '★',
    ] {
        assert_eq!(char_width(ch), 1, "U+{:04X} {ch:?}", ch as u32);
    }
    for ch in [
        '中', '文', 'あ', 'ア', '한', 'Ａ', '！', '（', '　', '😀', '🚀', '🌍', '⭐', '✅', '❌',
    ] {
        assert_eq!(char_width(ch), 2, "U+{:04X} {ch:?}", ch as u32);
    }
    assert_eq!(char_width('\n'), 0);
    assert_eq!(char_width('\u{0301}'), 0);
    assert_eq!(char_width('\u{200B}'), 0);
    assert_eq!(char_width('\u{FE0F}'), 0);
    assert_eq!(Canvas::text_width("A·中😀"), 6);
    assert_eq!(Canvas::text_width("ab\n中"), 4);
}

#[test]
fn wide_cells_are_repaired_on_overwrite() {
    let style = Style::fg([220, 220, 220]).with_bg([10, 20, 30]);
    let mut canvas = Canvas::new(6, 1);
    canvas.fill_rect(0, 0, 6, 1, [10, 20, 30]);
    canvas.put_text(0, 0, "中a", style);

    assert_eq!(row(&canvas, 0)[0].ch, '中');
    assert!(row(&canvas, 0)[0].wide);
    assert!(row(&canvas, 0)[1].cont);
    assert_eq!(row(&canvas, 0)[1].ch, ' ');
    assert_eq!(row(&canvas, 0)[1].fg, style.fg);
    assert_eq!(row(&canvas, 0)[1].bg, [10, 20, 30]);
    assert_eq!(row(&canvas, 0)[2].ch, 'a');

    canvas.set_cell(1, 0, 'X', style);
    assert_eq!(row(&canvas, 0)[0].ch, ' ');
    assert!(!row(&canvas, 0)[0].wide);
    assert!(!row(&canvas, 0)[0].cont);
    assert_eq!(row(&canvas, 0)[0].bg, [10, 20, 30]);
    assert_eq!(row(&canvas, 0)[1].ch, 'X');

    canvas.set_cell(1, 0, '中', style);
    assert!(row(&canvas, 0)[1].wide);
    assert!(row(&canvas, 0)[2].cont);
    canvas.set_cell(1, 0, 'Y', style);
    assert_eq!(row(&canvas, 0)[1].ch, 'Y');
    assert_eq!(row(&canvas, 0)[2].ch, ' ');
    assert!(!row(&canvas, 0)[2].cont);
    assert!(!row(&canvas, 0)[2].wide);

    canvas.set_cell(1, 0, '中', style);
    canvas.set_cell(2, 0, '文', style);
    assert_eq!(row(&canvas, 0)[1].ch, ' ');
    assert!(!row(&canvas, 0)[1].wide);
    assert_eq!(row(&canvas, 0)[2].ch, '文');
    assert!(row(&canvas, 0)[2].wide);
    assert!(row(&canvas, 0)[3].cont);

    canvas.set_cell(5, 0, 'Z', style);
    canvas.set_cell(5, 0, '中', style);
    assert_eq!(row(&canvas, 0)[5].ch, 'Z');
    assert!(!row(&canvas, 0)[5].wide);
}

#[test]
fn put_text_clips_and_handles_newlines() {
    let style = Style::fg([240, 240, 240]);
    let mut canvas = Canvas::new(5, 3);

    assert_eq!(canvas.put_text(-1, 0, "中A", style), 2);
    assert_eq!(row(&canvas, 0)[0].ch, ' ');
    assert!(!row(&canvas, 0)[0].wide);
    assert_eq!(row(&canvas, 0)[1].ch, 'A');

    let mut clipped = Canvas::new(4, 1);
    assert_eq!(clipped.put_text(2, 0, "中A", style), 5);
    assert_eq!(row(&clipped, 0)[2].ch, '中');
    assert!(row(&clipped, 0)[3].cont);

    let mut edge = Canvas::new(4, 1);
    assert_eq!(edge.put_text(3, 0, "中A", style), 6);
    assert!(row(&edge, 0).iter().all(|cell| cell.ch == ' '));

    let mut guarded = Canvas::new(5, 1);
    guarded.put_text(3, 0, "中", style);
    assert_eq!(guarded.put_text(4, 0, "中", style), 6);
    assert_eq!(row(&guarded, 0)[3].ch, '中');
    assert!(row(&guarded, 0)[3].wide);
    assert!(row(&guarded, 0)[4].cont);
    assert_eq!(guarded.put_text(-5, 0, "z", style), -4);
    assert_eq!(row(&guarded, 0)[3].ch, '中');

    let mut multiline = Canvas::new(6, 2);
    assert_eq!(multiline.put_text(2, 0, "ab\n中c", style), 5);
    assert_eq!(row(&multiline, 0)[2].ch, 'a');
    assert_eq!(row(&multiline, 0)[3].ch, 'b');
    assert_eq!(row(&multiline, 1)[2].ch, '中');
    assert!(row(&multiline, 1)[2].wide);
    assert!(row(&multiline, 1)[3].cont);
    assert_eq!(row(&multiline, 1)[4].ch, 'c');

    let snapshot: Vec<char> = multiline.cells.iter().map(|cell| cell.ch).collect();
    assert_eq!(multiline.put_text(0, 2, "中x", style), 3);
    assert_eq!(multiline.put_text(0, -1, "x", style), 1);
    assert_eq!(
        multiline
            .cells
            .iter()
            .map(|cell| cell.ch)
            .collect::<Vec<_>>(),
        snapshot
    );
}

#[test]
fn put_text_preserves_or_sets_backgrounds() {
    let mut canvas = Canvas::new(5, 1);
    canvas.fill_rect(0, 0, 5, 1, [7, 8, 9]);
    canvas.put_text(1, 0, "中A", Style::fg([1, 2, 3]));
    for x in 1..4 {
        assert_eq!(row(&canvas, 0)[x].bg, [7, 8, 9]);
        assert_eq!(row(&canvas, 0)[x].fg, [1, 2, 3]);
    }

    canvas.put_text(0, 0, "中", Style::fg_bold([9, 8, 7]).with_bg([40, 50, 60]));
    for x in 0..2 {
        assert_eq!(row(&canvas, 0)[x].bg, [40, 50, 60]);
        assert_eq!(row(&canvas, 0)[x].fg, [9, 8, 7]);
        assert!(row(&canvas, 0)[x].bold);
    }
}

#[test]
fn halfblock_colors_and_cell_average() {
    let top = [200, 120, 80];
    let bottom = [120, 80, 200];
    let mut canvas = Canvas::new(3, 1);
    canvas.put_halfblock(1, 0, top, bottom);

    let cell = row(&canvas, 0)[1];
    assert_eq!(cell.ch, '▀');
    assert_eq!(cell.fg, top);
    assert_eq!(cell.bg, bottom);
    assert!(!cell.cont && !cell.wide && !cell.bold);
    assert_eq!(canvas.cell_color(1, 0), [160, 100, 140]);

    canvas.fill_rect(0, 0, 3, 1, [30, 40, 50]);
    assert_eq!(canvas.cell_color(0, 0), [30, 40, 50]);
    assert_eq!(canvas.cell_color(99, 0), [0, 0, 0]);

    let style = Style::fg([5, 6, 7]);
    canvas.set_cell(0, 0, '中', style);
    canvas.put_halfblock(1, 0, top, bottom);
    assert_eq!(row(&canvas, 0)[0].ch, ' ');
    assert!(!row(&canvas, 0)[0].wide);
    assert_eq!(canvas.cell_color(1, 0), [160, 100, 140]);
}

#[test]
fn shading_affects_halfblock_pixels_and_text_backgrounds() {
    let mut canvas = Canvas::new(4, 1);
    canvas.put_halfblock(0, 0, [200, 120, 80], [120, 80, 200]);
    canvas.set_cell(1, 0, 'A', Style::fg([200, 120, 80]).with_bg([120, 80, 200]));
    canvas.put_halfblock(2, 0, [200, 120, 80], [120, 80, 200]);
    canvas.fill_rect(3, 0, 1, 1, [100, 100, 200]);

    canvas.shade_rect_pixels(0, 0, 2, 1, 0.5, [0, 0, 0], 0.5);
    assert_eq!(row(&canvas, 0)[0].fg, [50, 30, 20]);
    assert_eq!(row(&canvas, 0)[0].bg, [30, 20, 50]);
    assert_eq!(row(&canvas, 0)[1].fg, [200, 120, 80]);
    assert_eq!(row(&canvas, 0)[1].bg, [30, 20, 50]);
    assert_eq!(row(&canvas, 0)[1].ch, 'A');
    assert_eq!(row(&canvas, 0)[2].fg, [200, 120, 80]);
    assert_eq!(row(&canvas, 0)[2].bg, [120, 80, 200]);
    assert_eq!(row(&canvas, 0)[3].bg, [100, 100, 200]);

    canvas.shade_rect_pixels(3, 0, 1, 1, 0.5, [200, 200, 200], 0.5);
    assert_eq!(row(&canvas, 0)[3].bg, [75, 75, 100]);

    let before: Vec<Cell> = canvas.cells.clone();
    canvas.shade_rect_pixels(0, 0, 0, 1, 0.0, [0, 0, 0], 1.0);
    canvas.shade_rect_pixels(0, 0, -2, -1, 0.0, [0, 0, 0], 1.0);
    assert_eq!(row(&canvas, 0)[0].fg, before[0].fg);
    assert_eq!(row(&canvas, 0)[0].bg, before[0].bg);
    assert_eq!(row(&canvas, 0)[3].bg, before[3].bg);
}

#[test]
fn shading_clips_and_keeps_wide_cells_intact() {
    let style = Style::fg([200, 100, 50]).with_bg([200, 100, 50]);
    let mut canvas = Canvas::new(4, 2);
    canvas.fill_rect(0, 0, 4, 2, [200, 100, 50]);
    canvas.put_text(1, 0, "中文", style);
    canvas.shade_rect_pixels(0, 0, 2, 1, 0.5, [0, 0, 0], 0.0);

    assert_eq!(row(&canvas, 0)[0].bg, [100, 50, 25]);
    assert_eq!(row(&canvas, 0)[1].bg, [100, 50, 25]);
    assert_eq!(row(&canvas, 0)[1].ch, '中');
    assert!(row(&canvas, 0)[1].wide);
    assert_eq!(row(&canvas, 0)[1].fg, [200, 100, 50]);
    assert!(row(&canvas, 0)[2].cont);
    assert_eq!(row(&canvas, 0)[2].bg, [200, 100, 50]);
    assert_eq!(row(&canvas, 0)[3].bg, [200, 100, 50]);
    assert_eq!(row(&canvas, 1)[0].bg, [200, 100, 50]);
}

#[test]
fn rect_fills_clip_and_repair_wide_fragments() {
    let mut canvas = Canvas::new(5, 3);
    canvas.fill_rect(0, 0, 5, 3, [1, 2, 3]);
    let style = Style::fg([9, 9, 9]).with_bg([4, 5, 6]);
    canvas.put_text(1, 1, "中", style);
    canvas.fill_rect(2, 1, 1, 1, [50, 60, 70]);
    assert_eq!(row(&canvas, 1)[1].ch, ' ');
    assert!(!row(&canvas, 1)[1].wide);
    assert_eq!(row(&canvas, 1)[1].bg, [4, 5, 6]);
    assert_eq!(row(&canvas, 1)[2].bg, [50, 60, 70]);

    canvas.fill_rect(-2, -1, 4, 4, [11, 22, 33]);
    for y in 0..3 {
        for x in 0..2 {
            assert_eq!(row(&canvas, y)[x].ch, ' ');
            assert_eq!(row(&canvas, y)[x].bg, [11, 22, 33]);
            assert!(!row(&canvas, y)[x].wide);
            assert!(!row(&canvas, y)[x].cont);
        }
        for x in 2..5 {
            let expected = if y == 1 && x == 2 {
                [50, 60, 70]
            } else {
                [1, 2, 3]
            };
            assert_eq!(row(&canvas, y)[x].bg, expected);
        }
    }

    let mut styled = Canvas::new(2, 1);
    styled.fill_rect(0, 0, 2, 1, [10, 20, 30]);
    styled.fill_rect_styled(0, 0, 2, 1, Style::fg_bold([200, 100, 50]));
    for cell in row(&styled, 0) {
        assert_eq!(cell.bg, [10, 20, 30]);
        assert_eq!(cell.fg, [200, 100, 50]);
        assert!(cell.bold);
    }
    styled.fill_rect_styled(0, 0, 1, 1, Style::fg_bold([1, 2, 3]).with_bg([9, 8, 7]));
    assert_eq!(row(&styled, 0)[0].bg, [9, 8, 7]);
    assert_eq!(row(&styled, 0)[1].bg, [10, 20, 30]);
}

#[test]
fn centering_uses_display_width() {
    let style = Style::fg([250, 250, 250]);
    let mut canvas = Canvas::new(10, 2);
    assert_eq!(canvas.put_centered(0, "abcd", style), 3);
    assert_eq!(row(&canvas, 0)[3].ch, 'a');
    assert_eq!(row(&canvas, 0)[6].ch, 'd');

    assert_eq!(canvas.put_centered(1, "中文", style), 3);
    assert_eq!(row(&canvas, 1)[3].ch, '中');
    assert!(row(&canvas, 1)[3].wide);
    assert!(row(&canvas, 1)[4].cont);
    assert_eq!(row(&canvas, 1)[5].ch, '文');
    assert!(row(&canvas, 1)[6].cont);

    let mut odd = Canvas::new(9, 1);
    assert_eq!(odd.put_centered(0, "abcd", style), 2);

    let mut narrow = Canvas::new(4, 1);
    assert_eq!(narrow.put_centered(0, "中文中", style), 0);
    assert_eq!(row(&narrow, 0)[0].ch, '中');
    assert_eq!(row(&narrow, 0)[2].ch, '文');
    assert!(row(&narrow, 0)[3].cont);
}

#[test]
fn ansi_output_has_reliable_styles_and_line_breaks() {
    let style = Style::fg([1, 2, 3]).with_bg([4, 5, 6]);
    let mut canvas = Canvas::new(3, 2);
    canvas.fill_rect_styled(0, 0, 3, 2, style);
    let ansi = canvas.to_ansi(false);
    assert_eq!(ansi, "\x1b[H\x1b[0;38;2;1;2;3;48;2;4;5;6m   \r\n   \x1b[0m");
    assert!(!ansi.ends_with('\n'));

    let synced = canvas.to_ansi(true);
    assert!(synced.starts_with("\x1b[?2026h\x1b[H"));
    assert!(synced.contains("\x1b[?2026l"));
    assert!(synced.ends_with("\x1b[0m"));

    let mut bold = Canvas::new(3, 1);
    let red_bg = [0, 0, 0];
    bold.put_text(0, 0, "A", Style::fg([255, 0, 0]).with_bg(red_bg));
    bold.put_text(1, 0, "B", Style::fg_bold([255, 0, 0]).with_bg(red_bg));
    bold.put_text(2, 0, "C", Style::fg([255, 0, 0]).with_bg(red_bg));
    assert_eq!(
        bold.to_ansi(false),
        concat!(
            "\x1b[H",
            "\x1b[0;38;2;255;0;0;48;2;0;0;0mA",
            "\x1b[0;38;2;255;0;0;48;2;0;0;0;1mB",
            "\x1b[0;38;2;255;0;0;48;2;0;0;0mC",
            "\x1b[0m",
        )
    );

    let mut wide = Canvas::new(3, 1);
    wide.put_text(0, 0, "中A", Style::fg([200, 100, 50]).with_bg([10, 20, 30]));
    assert_eq!(
        wide.to_ansi(false),
        "\x1b[H\x1b[0;38;2;200;100;50;48;2;10;20;30m中A\x1b[0m"
    );

    let empty = Canvas::new(0, 0);
    assert_eq!(empty.to_ansi(false), "\x1b[H\x1b[0m");
    assert_eq!(empty.to_ansi(true), "\x1b[?2026h\x1b[H\x1b[?2026l\x1b[0m");
}

struct TestScreen {
    width: usize,
    height: usize,
    cells: Vec<Cell>,
    row: usize,
    col: usize,
    wrap_pending: bool,
    fg: Option<Rgb>,
    bg: Option<Rgb>,
    bold: bool,
}

fn blank_cell() -> Cell {
    Cell {
        ch: ' ',
        fg: DEFAULT_FG,
        bg: DEFAULT_BG,
        cont: false,
        wide: false,
        bold: false,
    }
}

impl TestScreen {
    fn new(width: usize, height: usize) -> Self {
        Self {
            width,
            height,
            cells: vec![blank_cell(); width * height],
            row: 0,
            col: 0,
            wrap_pending: false,
            fg: None,
            bg: None,
            bold: false,
        }
    }

    fn blank_at(&mut self, idx: usize) {
        let cell = &mut self.cells[idx];
        cell.ch = ' ';
        cell.cont = false;
        cell.wide = false;
    }

    fn detach(&mut self, row: usize, col: usize) {
        let idx = row * self.width + col;
        let cell = self.cells[idx];
        if cell.cont && col > 0 {
            self.blank_at(idx - 1);
        }
        if cell.wide && col + 1 < self.width {
            self.blank_at(idx + 1);
        }
    }

    fn clear_all(&mut self) {
        self.cells.fill(blank_cell());
    }

    fn move_cursor(&mut self, row: usize, col: usize) {
        self.row = row.min(self.height.saturating_sub(1));
        self.col = col.min(self.width.saturating_sub(1));
        self.wrap_pending = false;
    }

    fn print(&mut self, ch: char) {
        let width = char_width(ch);
        if width == 0 {
            return;
        }
        let mut row = self.row;
        let mut col = self.col;
        if self.wrap_pending {
            self.wrap_pending = false;
            col = 0;
            row += 1;
        }
        if col + width > self.width {
            col = 0;
            row += 1;
        }
        assert!(row < self.height, "terminal scrolled while applying frame");
        let fg = self.fg.unwrap_or(DEFAULT_FG);
        let bg = self.bg.unwrap_or(DEFAULT_BG);
        self.detach(row, col);
        if width == 2 {
            self.detach(row, col + 1);
        }
        let idx = row * self.width + col;
        if width == 2 {
            self.cells[idx] = Cell {
                ch,
                fg,
                bg,
                cont: false,
                wide: true,
                bold: self.bold,
            };
            self.cells[idx + 1] = Cell {
                ch: ' ',
                fg,
                bg,
                cont: true,
                wide: false,
                bold: self.bold,
            };
        } else {
            self.cells[idx] = Cell {
                ch,
                fg,
                bg,
                cont: false,
                wide: false,
                bold: self.bold,
            };
        }
        let next_col = col + width;
        if next_col >= self.width {
            self.row = row;
            self.col = self.width.saturating_sub(1);
            self.wrap_pending = true;
        } else {
            self.row = row;
            self.col = next_col;
            self.wrap_pending = false;
        }
    }

    fn apply(&mut self, bytes: &[u8]) {
        let mut i = 0usize;
        while i < bytes.len() {
            match bytes[i] {
                0x1b => {
                    assert_eq!(bytes.get(i + 1), Some(&b'['), "unexpected escape byte");
                    let start = i + 2;
                    let mut end = start;
                    while end < bytes.len() && !(0x40..=0x7e).contains(&bytes[end]) {
                        end += 1;
                    }
                    assert!(end < bytes.len(), "unterminated CSI sequence");
                    let body = &bytes[start..end];
                    let final_byte = bytes[end];
                    i = end + 1;
                    self.apply_csi(body, final_byte);
                }
                b'\r' => {
                    self.col = 0;
                    self.wrap_pending = false;
                    i += 1;
                }
                b'\n' => {
                    self.row = (self.row + 1).min(self.height.saturating_sub(1));
                    self.wrap_pending = false;
                    i += 1;
                }
                0x08 => {
                    self.wrap_pending = false;
                    if self.col > 0 {
                        self.col -= 1;
                    }
                    i += 1;
                }
                _ => {
                    let rest = std::str::from_utf8(&bytes[i..]).expect("frame is valid UTF-8");
                    let ch = rest.chars().next().unwrap();
                    self.print(ch);
                    i += ch.len_utf8();
                }
            }
        }
    }

    fn apply_csi(&mut self, body: &[u8], final_byte: u8) {
        if body.first() == Some(&b'?') && matches!(final_byte, b'h' | b'l') {
            assert_eq!(body, b"?2026");
            return;
        }
        let params = parse_csi_params(body);
        match final_byte {
            b'm' => self.apply_sgr(&params),
            b'H' => {
                let row = if params.is_empty() {
                    1
                } else {
                    params[0].max(1)
                };
                let col = if params.len() < 2 {
                    1
                } else {
                    params[1].max(1)
                };
                self.move_cursor(row - 1, col - 1);
            }
            b'C' => {
                let distance = if params.is_empty() {
                    1
                } else {
                    params[0].max(1)
                };
                self.move_cursor(self.row, self.col + distance);
            }
            b'D' => {
                let distance = if params.is_empty() {
                    1
                } else {
                    params[0].max(1)
                };
                self.move_cursor(self.row, self.col.saturating_sub(distance));
            }
            b'A' => {
                let distance = if params.is_empty() {
                    1
                } else {
                    params[0].max(1)
                };
                self.move_cursor(self.row.saturating_sub(distance), self.col);
            }
            b'B' => {
                let distance = if params.is_empty() {
                    1
                } else {
                    params[0].max(1)
                };
                self.move_cursor(self.row + distance, self.col);
            }
            b'G' => {
                let col = if params.is_empty() {
                    0
                } else {
                    params[0].max(1) - 1
                };
                self.move_cursor(self.row, col);
            }
            b'd' => {
                let row = if params.is_empty() {
                    0
                } else {
                    params[0].max(1) - 1
                };
                self.move_cursor(row, self.col);
            }
            b'J' => {
                assert_eq!(params, vec![2]);
                self.clear_all();
            }
            other => panic!("unexpected CSI final byte {:?}", other as char),
        }
    }

    fn apply_sgr(&mut self, params: &[usize]) {
        let params = if params.is_empty() {
            vec![0]
        } else {
            params.to_vec()
        };
        let mut index = 0usize;
        while index < params.len() {
            match params[index] {
                0 => {
                    self.fg = None;
                    self.bg = None;
                    self.bold = false;
                    index += 1;
                }
                1 => {
                    self.bold = true;
                    index += 1;
                }
                22 => {
                    self.bold = false;
                    index += 1;
                }
                38 => {
                    assert_eq!(params.get(index + 1), Some(&2));
                    self.fg = Some([
                        params[index + 2] as u8,
                        params[index + 3] as u8,
                        params[index + 4] as u8,
                    ]);
                    index += 5;
                }
                48 => {
                    assert_eq!(params.get(index + 1), Some(&2));
                    self.bg = Some([
                        params[index + 2] as u8,
                        params[index + 3] as u8,
                        params[index + 4] as u8,
                    ]);
                    index += 5;
                }
                other => panic!("unexpected SGR parameter {other}"),
            }
        }
    }

    fn assert_matches(&self, canvas: &Canvas) {
        assert_eq!(self.width, canvas.width);
        assert_eq!(self.height, canvas.height);
        assert_eq!(self.cells, canvas.cells);
    }
}

fn parse_csi_params(body: &[u8]) -> Vec<usize> {
    if body.is_empty() {
        return Vec::new();
    }
    body.split(|byte| *byte == b';')
        .map(|part| std::str::from_utf8(part).unwrap().parse::<usize>().unwrap())
        .collect()
}

#[test]
fn frame_encoder_emits_full_then_byte_optimal_diff_and_reuses_styles() {
    let style = Style::fg([220, 230, 240]).with_bg([1, 2, 3]);
    let mut canvas = Canvas::new(40, 10);
    canvas.fill_rect_styled(0, 0, 40, 10, style);
    let mut encoder = FrameEncoder::new();
    let mut output = Vec::new();
    let report = encoder.encode(&canvas, false, &mut output);
    assert_eq!(report.kind, FrameKind::Full);
    assert_eq!(report.bytes, output.len());
    assert_eq!(report.bytes, report.full_cost);
    assert!(output.starts_with(b"\x1b[?2026h\x1b[H"));
    assert!(output.ends_with(b"\x1b[?2026l"));
    assert!(!output.windows(4).any(|window| window == b"\x1b[0m"));
    let mut screen = TestScreen::new(40, 10);
    screen.apply(&output);
    screen.assert_matches(&canvas);

    canvas.set_cell(2, 1, 'X', Style::fg([255, 10, 20]).with_bg([1, 2, 3]));
    let report = encoder.encode(&canvas, false, &mut output);
    assert_eq!(report.kind, FrameKind::Diff);
    assert_eq!(report.changed_cells, 1);
    assert_eq!(report.bytes, output.len());
    assert_eq!(report.bytes, report.diff_cost);
    assert!(output.starts_with(b"\x1b[?2026h"));
    assert!(output.ends_with(b"\x1b[?2026l"));
    assert!(output.windows(5).any(|window| window == b"38;2;"));
    assert!(!output.windows(5).any(|window| window == b"48;2;"));
    assert!(output.len() < 80);
    screen.apply(&output);
    screen.assert_matches(&canvas);

    canvas.set_cell(2, 1, 'X', Style::fg([255, 10, 20]).with_bg([30, 40, 50]));
    let report = encoder.encode(&canvas, false, &mut output);
    assert_eq!(report.kind, FrameKind::Diff);
    assert!(output.windows(5).any(|window| window == b"48;2;"));
    assert!(!output.windows(5).any(|window| window == b"38;2;"));
    screen.apply(&output);
    screen.assert_matches(&canvas);

    let report = encoder.encode(&canvas, false, &mut output);
    assert_eq!(report.kind, FrameKind::Unchanged);
    assert_eq!(report.bytes, 0);
    assert!(output.is_empty());
}

#[test]
fn frame_encoder_prefers_full_when_scattered_diff_would_cost_more() {
    let style = Style::fg([10, 20, 30]).with_bg([40, 50, 60]);
    let mut canvas = Canvas::new(80, 20);
    canvas.fill_rect_styled(0, 0, 80, 20, style);
    let mut encoder = FrameEncoder::new();
    let mut output = Vec::new();
    encoder.encode(&canvas, false, &mut output);
    let mut screen = TestScreen::new(80, 20);
    screen.apply(&output);
    for y in 0..20 {
        for x in 0..80 {
            if (x + y * 2) % 4 == 0 {
                canvas.set_cell(x, y, 'X', style);
            }
        }
    }
    let report = encoder.encode(&canvas, false, &mut output);
    assert_eq!(report.kind, FrameKind::Full);
    assert!(report.full_cost < report.diff_cost);
    assert_eq!(report.bytes, report.full_cost);
    screen.apply(&output);
    screen.assert_matches(&canvas);
}

#[test]
fn frame_encoder_handles_wide_text_bold_and_cursor_moves() {
    let mut canvas = Canvas::new(12, 5);
    canvas.fill_rect_styled(0, 0, 12, 5, Style::fg([12, 34, 56]).with_bg([78, 90, 123]));
    canvas.put_text(0, 0, "中文AB", Style::fg([200, 20, 30]).with_bg([0, 0, 0]));
    canvas.put_text(
        2,
        2,
        "测试😀",
        Style::fg_bold([250, 240, 230]).with_bg([1, 2, 3]),
    );
    let mut encoder = FrameEncoder::new();
    let mut output = Vec::new();
    let mut screen = TestScreen::new(12, 5);
    let report = encoder.encode(&canvas, false, &mut output);
    assert_eq!(report.kind, FrameKind::Full);
    screen.apply(&output);
    screen.assert_matches(&canvas);

    canvas.put_text(3, 1, "字", Style::fg_bold([10, 20, 30]).with_bg([5, 6, 7]));
    canvas.set_cell(5, 2, 'Z', Style::fg([20, 30, 40]).with_bg([50, 60, 70]));
    canvas.set_cell(8, 2, ' ', Style::fg([20, 30, 40]).with_bg([50, 60, 70]));
    let report = encoder.encode(&canvas, false, &mut output);
    assert_eq!(report.kind, FrameKind::Diff);
    assert!(output.windows(2).any(|window| window == b"22"));
    screen.apply(&output);
    screen.assert_matches(&canvas);

    canvas.set_cell(0, 4, '明', Style::fg([90, 80, 70]).with_bg([60, 50, 40]));
    canvas.set_cell(10, 4, '末', Style::fg([90, 80, 70]).with_bg([60, 50, 40]));
    let report = encoder.encode(&canvas, false, &mut output);
    assert_eq!(report.kind, FrameKind::Diff);
    screen.apply(&output);
    screen.assert_matches(&canvas);
}

#[test]
fn frame_encoder_clears_resizes_and_keeps_wide_screen_state_in_sync() {
    let style = Style::fg([180, 190, 200]).with_bg([20, 30, 40]);
    let mut canvas = Canvas::new(8, 3);
    canvas.fill_rect_styled(0, 0, 8, 3, style);
    canvas.put_text(1, 1, "中文", style);
    let mut encoder = FrameEncoder::new();
    let mut output = Vec::new();
    let mut screen = TestScreen::new(8, 3);
    encoder.encode(&canvas, false, &mut output);
    screen.apply(&output);
    screen.assert_matches(&canvas);

    let mut resized = Canvas::new(10, 4);
    resized.fill_rect_styled(0, 0, 10, 4, Style::fg([1, 2, 3]).with_bg([240, 230, 210]));
    resized.put_text(5, 2, "新", Style::fg_bold([200, 10, 20]));
    let mut resized_screen = TestScreen::new(10, 4);
    let report = encoder.encode(&resized, true, &mut output);
    assert_eq!(report.kind, FrameKind::Full);
    assert!(output.starts_with(b"\x1b[?2026h\x1b[0m\x1b[2J\x1b[H"));
    resized_screen.apply(&output);
    resized_screen.assert_matches(&resized);
}

#[test]
fn frame_encoder_matches_test_screen_through_mixed_wide_changes() {
    let mut canvas = Canvas::new(18, 7);
    canvas.fill_rect_styled(0, 0, 18, 7, Style::fg([220, 220, 220]).with_bg([8, 12, 20]));
    let mut encoder = FrameEncoder::new();
    let mut output = Vec::new();
    let mut screen = TestScreen::new(18, 7);
    let mut seed = 0x9e37_79b9u32;
    let mut next = || {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        seed
    };
    let glyphs = ['a', ' ', '中', '文', '😀', '·', '▀', '█'];
    encoder.encode(&canvas, false, &mut output);
    screen.apply(&output);
    screen.assert_matches(&canvas);
    for step in 0..240 {
        let x = (next() % 22) as i32 - 2;
        let y = (next() % 9) as i32 - 1;
        let style = Style {
            fg: [next() as u8, next() as u8, next() as u8],
            bg: if step % 4 == 0 {
                None
            } else {
                Some([next() as u8, next() as u8, next() as u8])
            },
            bold: next() & 1 == 0,
        };
        match next() % 6 {
            0 => canvas.set_cell(x, y, glyphs[(next() % glyphs.len() as u32) as usize], style),
            1 => {
                canvas.put_text(x, y, if step % 3 == 0 { "中文A" } else { "a😀b" }, style);
            }
            2 => canvas.fill_rect(
                x,
                y,
                (next() % 6) as i32 - 2,
                (next() % 4) as i32 - 1,
                [next() as u8, next() as u8, next() as u8],
            ),
            3 => {
                canvas.put_text(
                    x,
                    y,
                    "字",
                    Style::fg_bold(style.fg).with_bg(style.bg.unwrap_or([0, 0, 0])),
                );
            }
            4 => canvas.shade_rect_pixels(
                x,
                y,
                (next() % 5) as i32 - 1,
                (next() % 4) as i32 - 1,
                0.7,
                [10, 20, 30],
                0.4,
            ),
            _ => {
                let style = Style::fg(style.fg).with_bg(style.bg.unwrap_or([0, 0, 0]));
                canvas.put_text(x, y, "中文", style);
            }
        }
        let report = encoder.encode(&canvas, false, &mut output);
        assert_eq!(report.bytes, output.len());
        if report.kind != FrameKind::Unchanged {
            assert!(output.starts_with(b"\x1b[?2026h"));
            assert!(output.ends_with(b"\x1b[?2026l"));
            screen.apply(&output);
        }
        screen.assert_matches(&canvas);
    }
}

#[test]
fn frame_encoder_full_output_is_smaller_than_legacy_per_cell_reset_format() {
    let mut canvas = Canvas::new(120, 40);
    for y in 0..40 {
        for x in 0..120 {
            let style = Style::fg([(x * 5) as u8, (y * 7) as u8, 90]).with_bg([
                (y * 9) as u8,
                60,
                (x * 3) as u8,
            ]);
            canvas.set_cell(x, y, '▀', style);
        }
    }
    let legacy = canvas.to_ansi(true);
    let mut encoder = FrameEncoder::new();
    let mut output = Vec::new();
    let report = encoder.encode(&canvas, false, &mut output);
    assert_eq!(report.kind, FrameKind::Full);
    assert!(output.len() < legacy.len());
    assert!(!output.windows(4).any(|window| window == b"\x1b[0;"));
    let mut screen = TestScreen::new(120, 40);
    screen.apply(&output);
    screen.assert_matches(&canvas);
}

#[test]
fn wide_invariants_survive_mixed_operations() {
    let mut canvas = Canvas::new(8, 4);
    let mut seed = 0x1234_5678u32;
    let mut next = || {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        seed
    };
    let glyphs = ['a', ' ', '中', '文', '😀', '·', '▀'];

    for step in 0..800 {
        let x = (next() % 12) as i32 - 2;
        let y = (next() % 6) as i32 - 1;
        let style = Style {
            fg: [next() as u8, next() as u8, next() as u8],
            bg: if step % 3 == 0 {
                None
            } else {
                Some([next() as u8, next() as u8, next() as u8])
            },
            bold: next() & 1 == 0,
        };
        match next() % 5 {
            0 => canvas.set_cell(x, y, glyphs[(next() % glyphs.len() as u32) as usize], style),
            1 => canvas.put_halfblock(
                x,
                y,
                [next() as u8, next() as u8, next() as u8],
                [next() as u8, next() as u8, next() as u8],
            ),
            2 => {
                canvas.fill_rect(
                    x,
                    y,
                    (next() % 5) as i32 - 1,
                    (next() % 4) as i32 - 1,
                    [next() as u8, next() as u8, next() as u8],
                );
            }
            3 => {
                canvas.put_text(x, y, "中a😀文", style);
            }
            _ => {
                canvas.shade_rect_pixels(
                    x,
                    y,
                    (next() % 5) as i32 - 1,
                    (next() % 4) as i32 - 1,
                    0.5,
                    [0, 0, 0],
                    0.5,
                );
            }
        }

        for py in 0..canvas.height {
            for px in 0..canvas.width {
                let cell = canvas.cells[py * canvas.width + px];
                if cell.wide {
                    assert_eq!(char_width(cell.ch), 2);
                    assert!(!cell.cont);
                    assert!(px + 1 < canvas.width);
                    assert!(canvas.cells[py * canvas.width + px + 1].cont);
                }
                if cell.cont {
                    assert!(px > 0);
                    assert!(canvas.cells[py * canvas.width + px - 1].wide);
                    assert_eq!(cell.ch, ' ');
                }
            }
        }
    }
}
