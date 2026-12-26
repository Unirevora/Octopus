use crate::ui::{Canvas, Rgb, Style};

const GLYPHS: [[&str; 5]; 7] = [
    [" ███ ", "█   █", "█   █", "█   █", " ███ "],
    [" ████", "█    ", "█    ", "█    ", " ████"],
    ["█████", "  █  ", "  █  ", "  █  ", "  █  "],
    [" ███ ", "█   █", "█   █", "█   █", " ███ "],
    ["████ ", "█   █", "████ ", "█    ", "█    "],
    ["█   █", "█   █", "█   █", "█   █", " ███ "],
    [" ████", "█    ", " ███ ", "    █", "████ "],
];

const LOGO_ROW_FACTORS: [f32; 5] = [1.12, 1.04, 0.97, 0.88, 0.76];

pub fn logo_cells_width(scale_x: usize) -> usize {
    (7 * 5 + 6) * scale_x
}

fn logo_color(col: usize, row: usize, total_cols: usize) -> Rgb {
    let t = if total_cols > 1 {
        col as f32 / (total_cols - 1) as f32
    } else {
        0.0
    };
    let stops: [(f32, Rgb); 5] = [
        (0.00, [255, 126, 104]),
        (0.24, [255, 173, 112]),
        (0.48, [255, 219, 155]),
        (0.72, [137, 224, 197]),
        (1.00, [68, 192, 212]),
    ];
    let mut color = stops[0].1;
    for window in stops.windows(2) {
        let (t0, c0) = window[0];
        let (t1, c1) = window[1];
        if t <= t1 {
            let local = ((t - t0) / (t1 - t0)).clamp(0.0, 1.0);
            color = [
                (c0[0] as f32 + (c1[0] as f32 - c0[0] as f32) * local) as u8,
                (c0[1] as f32 + (c1[1] as f32 - c0[1] as f32) * local) as u8,
                (c0[2] as f32 + (c1[2] as f32 - c0[2] as f32) * local) as u8,
            ];
            break;
        }
    }
    let factor = LOGO_ROW_FACTORS[row.min(LOGO_ROW_FACTORS.len() - 1)];
    [
        ((color[0] as f32 * factor).min(255.0)) as u8,
        ((color[1] as f32 * factor).min(255.0)) as u8,
        ((color[2] as f32 * factor).min(255.0)) as u8,
    ]
}

/// Draws the chunky pixel logo. Returns `(x, y, width_cells, height_cells)`.
pub fn draw_logo(
    canvas: &mut Canvas,
    center_x: i32,
    top_y: i32,
    scale_x: usize,
) -> (i32, i32, i32, i32) {
    static PATTERN: std::sync::LazyLock<[[bool; 41]; 5]> = std::sync::LazyLock::new(|| {
        let mut pattern = [[false; 41]; 5];
        for (glyph_index, glyph) in GLYPHS.iter().enumerate() {
            for (row, line) in glyph.iter().enumerate() {
                for (col, ch) in line.chars().enumerate() {
                    if ch == '█' {
                        pattern[row][glyph_index * 6 + col] = true;
                    }
                }
            }
        }
        pattern
    });
    let scale_x = scale_x.max(1);
    let base_width = 7 * 5 + 6;
    let total_cols = logo_cells_width(scale_x);
    let x0 = center_x - total_cols as i32 / 2;
    let pattern = &*PATTERN;
    let shadow = Style::fg([4, 10, 20]);
    for (row, pattern_row) in pattern.iter().enumerate() {
        for (pattern_col, &filled) in pattern_row.iter().take(base_width).enumerate() {
            if !filled {
                continue;
            }
            let px = x0 + (pattern_col * scale_x) as i32;
            for sx in 0..scale_x {
                canvas.set_cell(px + sx as i32 + 1, top_y + row as i32 + 1, '█', shadow);
            }
        }
    }
    for (row, pattern_row) in pattern.iter().enumerate() {
        for (pattern_col, &filled) in pattern_row.iter().take(base_width).enumerate() {
            if !filled {
                continue;
            }
            let start_col = pattern_col * scale_x;
            for sx in 0..scale_x {
                let color = logo_color(start_col + sx, row, total_cols);
                canvas.set_cell(
                    x0 + (start_col + sx) as i32,
                    top_y + row as i32,
                    '█',
                    Style::fg(color),
                );
            }
        }
    }
    (x0, top_y, total_cols as i32, 5)
}

const MASCOT_ROWS: [&str; 16] = [
    ".......LLLLLL.......",
    ".....LLCCCCCCDD.....",
    "....LCCCCCCCCCDD....",
    "...LCCCCCCCCCCCDD...",
    "...LCCWWWCCWWWCCD...",
    "...LCCWKWCCWKWCCD...",
    "...LCCCCCKKCCCCCD...",
    "...LCPPCCCCCCPPCD...",
    "....DCCCCCCCCCDD....",
    "...DLDCCCCCCCDLDD...",
    "..DCLDCCCCCCDLCDD...",
    ".DCCDLDCCCCDLCDCD...",
    ".DC.DCLDCCDLCD.DD...",
    "DC..DCDLDDLDD..CD...",
    "LC...CD.DD.DC...DL..",
    "DD...DD....DD...DD..",
];

pub const MASCOT_CELL_WIDTH: i32 = 20;
pub const MASCOT_CELL_HEIGHT: i32 = 8;
const MASCOT_BG: Rgb = crate::screens::C_PANEL;

fn mascot_color(ch: char) -> Rgb {
    match ch {
        'L' => [255, 193, 163],
        'C' => [255, 137, 107],
        'D' => [201, 89, 82],
        'W' => [255, 248, 236],
        'K' => [20, 34, 54],
        'P' => [255, 95, 128],
        _ => MASCOT_BG,
    }
}

/// Draws the pixel-art octopus guide on a small flat inky plaque.
pub fn draw_mascot(canvas: &mut Canvas, x: i32, y: i32, time: f32) {
    let bob = if (time * 1.7).sin() > 0.35 { 1 } else { 0 };
    let oy = y + bob;
    canvas.fill_rect(x, oy, MASCOT_CELL_WIDTH, MASCOT_CELL_HEIGHT + 1, MASCOT_BG);
    canvas.fill_rect(
        x,
        oy + MASCOT_CELL_HEIGHT,
        MASCOT_CELL_WIDTH,
        1,
        [14, 36, 52],
    );
    let blink = (time % 4.1) > 3.92;
    for row in 0..MASCOT_ROWS.len() / 2 {
        let top_row = MASCOT_ROWS[row * 2].as_bytes();
        let bottom_row = MASCOT_ROWS[row * 2 + 1].as_bytes();
        for col in 0..MASCOT_CELL_WIDTH as usize {
            let mut top_ch = top_row[col] as char;
            let mut bottom_ch = bottom_row[col] as char;
            if blink && (row == 2 || row == 3) {
                if top_ch == 'W' || top_ch == 'K' {
                    top_ch = 'C';
                }
                if bottom_ch == 'W' || bottom_ch == 'K' {
                    bottom_ch = 'K';
                }
            }
            canvas.put_halfblock(
                x + col as i32,
                oy + row as i32,
                mascot_color(top_ch),
                mascot_color(bottom_ch),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn artwork_dimensions_and_rects_are_valid() {
        assert_eq!(logo_cells_width(1), 41);
        assert_eq!(logo_cells_width(2), 82);
        for glyph in GLYPHS {
            for row in glyph {
                assert_eq!(row.chars().count(), 5);
            }
        }
        for row in MASCOT_ROWS {
            assert_eq!(row.len(), MASCOT_CELL_WIDTH as usize);
        }
        let mut canvas = Canvas::new(100, 30);
        let rect = draw_logo(&mut canvas, 50, 3, 2);
        assert_eq!(rect, (9, 3, 82, 5));
        draw_mascot(&mut canvas, 12, 12, 0.0);
    }
}
