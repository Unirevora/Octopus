use super::*;

fn build_headless_app(cli: &Cli, force_play: bool) -> io::Result<App> {
    let start = Instant::now();
    let (world, loaded_meta) = match &cli.save {
        Some(path) if !cli.fresh && !cli.no_save => {
            let (world, meta) = load_world(path)?;
            (world, Some(meta))
        }
        _ => (World::generate(cli.seed.unwrap_or(DEFAULT_SEED)), None),
    };
    if force_play {
        let label = if loaded_meta.is_some() {
            "存档读取"
        } else {
            "世界生成"
        };
        println!("{label} {:.2} ms", start.elapsed().as_secs_f64() * 1000.0);
    }
    let hour = cli.time.unwrap_or_else(|| {
        loaded_meta
            .as_ref()
            .map_or(DEFAULT_SNAPSHOT_HOUR, |m| m.hour)
    });
    let glyphs = resolve_glyphs(cli, true);
    let save_path = default_saves_dir().join("world.octo");
    let mut app = App::new(AppOptions {
        world,
        loaded_meta,
        save_path,
        no_save: true,
        backup_pending: false,
        start_in_play: false,
        time_override: Some(hour),
        threads: cli.threads,
        glyphs,
        settings: Settings::default(),
        settings_path: None,
        startup_note: None,
        initial_toast: None,
    });
    app.set_snapshot_view(if force_play { "play" } else { &cli.view });
    app.prime_snapshot(cli.anim);
    Ok(app)
}

pub(super) fn run_export(cli: &Cli, path: &Path) -> io::Result<()> {
    let mut app = build_headless_app(cli, false)?;
    // Integrate a complete stationary sample pattern for still exports.
    for _ in 0..8 {
        app.render_export_pixels(cli.cols, cli.rows);
    }
    let pixels = app.render_export_pixels(cli.cols, cli.rows);
    export_ppm(path, pixels, cli.cols * 2, cli.rows * 4)?;
    println!(
        "已导出 {}x{} 像素画面: {}",
        cli.cols * 2,
        cli.rows * 4,
        path.display()
    );
    Ok(())
}

pub(super) fn run_render_ansi(cli: &Cli, path: &Path) -> io::Result<()> {
    let mut app = build_headless_app(cli, false)?;
    for _ in 0..8 {
        app.render_world_pixels(cli.cols, cli.rows);
    }
    let ansi = {
        let canvas = app.render_to_canvas(cli.cols, cli.rows);
        canvas.to_ansi(true)
    };
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }
    fs::write(path, ansi.as_bytes())?;
    println!(
        "已导出终端帧 {}x{} 格（{} 字节）: {}",
        cli.cols,
        cli.rows,
        ansi.len(),
        path.display()
    );
    Ok(())
}

pub(super) fn run_benchmark(cli: &Cli, frames: u32) -> io::Result<()> {
    let mut app = build_headless_app(cli, true)?;
    let cols = cli.cols;
    let rows = cli.rows;
    for _ in 0..2 {
        let _ = app.render_to_canvas(cols, rows).to_ansi(true);
    }
    let mut samples = Vec::with_capacity(frames as usize);
    let mut profile = app::FrameProfile::default();
    let mut ansi_ms = 0.0;
    let mut ansi_bytes = 0usize;
    let mut ansi = String::new();
    for _ in 0..frames {
        if cli.benchmark_turn {
            app.benchmark_turn();
        }
        let start = Instant::now();
        app.render_to_canvas(cols, rows).write_ansi(&mut ansi, true);
        ansi_ms += start.elapsed().as_secs_f64() * 1000.0;
        ansi_bytes += ansi.len();
        let frame = app.frame_profile;
        profile.render.primary_ms += frame.render.primary_ms;
        profile.render.resolve_ms += frame.render.resolve_ms;
        profile.render.antialias_ms += frame.render.antialias_ms;
        profile.world_pixels_ms += frame.world_pixels_ms;
        profile.glyphs_ms += frame.glyphs_ms;
        profile.ui_ms += frame.ui_ms;
        profile.canvas_ms += frame.canvas_ms;
        std::hint::black_box(ansi.len());
        samples.push(start.elapsed().as_secs_f64() * 1000.0);
    }
    let average = samples.iter().sum::<f64>() / samples.len() as f64;
    let mut sorted = samples;
    sorted.sort_unstable_by(f64::total_cmp);
    let median = sorted[sorted.len() / 2];
    let min = sorted.first().copied().unwrap_or(0.0);
    let max = sorted.last().copied().unwrap_or(0.0);
    let p95_index = ((sorted.len() as f64 * 0.95).ceil() as usize)
        .saturating_sub(1)
        .min(sorted.len().saturating_sub(1));
    let p95 = sorted.get(p95_index).copied().unwrap_or(max);
    let threads = cli
        .threads
        .map(|n| n.to_string())
        .unwrap_or_else(|| "自动".to_string());
    let glyphs = resolve_glyphs(cli, true);
    let (px_w, px_h) = (glyphs.pixel_width(cols), glyphs.pixel_height(rows));
    println!(
        "OCTOPUS 渲染基准 · 种子 {} · {}",
        app.seed(),
        if cli.benchmark_turn {
            "旋转"
        } else {
            "静止"
        }
    );
    println!(
        "分辨率 {}x{} 格（{}x{} 像素 · {}）· {} 帧 · 线程 {}",
        cols,
        rows,
        px_w,
        px_h,
        glyphs.label(),
        frames,
        threads
    );
    println!(
        "平均 {:.2} ms  |  中位 {:.2} ms  |  P95 {:.2} ms  |  最小 {:.2} ms  |  最大 {:.2} ms",
        average, median, p95, min, max
    );
    println!(
        "整帧吞吐 {:.1} FPS（含渲染、八分格、HUD 与 ANSI 编码；不含终端输出延迟）",
        1000.0 / average
    );
    let n = frames as f64;
    println!(
        "阶段均值 主光线 {:.2} ms · 边缘/历史/编码 {:.2} ms · 抗锯齿 {:.2} ms · 场景像素 {:.2} ms · 八分格 {:.2} ms · HUD {:.2} ms · ANSI {:.2} ms（{} KB）",
        profile.render.primary_ms / n,
        profile.render.resolve_ms / n,
        profile.render.antialias_ms / n,
        profile.world_pixels_ms / n,
        profile.glyphs_ms / n,
        profile.ui_ms / n,
        (ansi_ms - profile.canvas_ms) / n,
        ansi_bytes / frames as usize / 1024
    );
    Ok(())
}
