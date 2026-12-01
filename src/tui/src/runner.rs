use super::*;

pub fn run_tui(service: LogforgeService, monochrome: bool) -> Result<()> {
    let mut app = TuiApp::new(service, monochrome)?;
    let cfg = app.service.get_config()?;
    let theme = ThemeTokens::from_choice(cfg.theme);

    enable_raw_mode().map_err(|e| LogforgeError::io("tty", &e))?;
    let mut out = stdout();
    let _ = execute!(out, EnterAlternateScreen, Hide);

    let loop_res = (|| -> Result<()> {
        while !app.should_quit {
            let (cols, rows) = crossterm::terminal::size().unwrap_or((100, 30));
            let lines = app.render_lines(cols, rows);

            queue!(out, MoveTo(0, 0), Clear(ClearType::All))
                .map_err(|e| LogforgeError::io("tty", &e))?;
            apply_theme_colors(&mut out, app.color_mode, &theme);

            for (idx, line) in lines.iter().enumerate() {
                queue!(out, MoveTo(0, idx as u16)).map_err(|e| LogforgeError::io("tty", &e))?;
                if idx == 0 {
                    let _ = queue!(out, SetAttribute(Attribute::Bold));
                }
                queue!(out, Print(line)).map_err(|e| LogforgeError::io("tty", &e))?;
                if idx == 0 {
                    let _ = queue!(out, SetAttribute(Attribute::NormalIntensity));
                }
            }
            out.flush().map_err(|e| LogforgeError::io("tty", &e))?;

            if event::poll(Duration::from_millis(120)).map_err(|e| LogforgeError::io("tty", &e))? {
                if let TermEvent::Key(key) =
                    event::read().map_err(|e| LogforgeError::io("tty", &e))?
                {
                    app.handle_key(key.code, key.modifiers);
                }
            }
        }
        Ok(())
    })();

    let _ = execute!(out, ResetColor, Show, LeaveAlternateScreen);
    let _ = disable_raw_mode();
    loop_res
}

fn apply_theme_colors(out: &mut impl Write, mode: TerminalColorMode, theme: &ThemeTokens) {
    match mode {
        TerminalColorMode::Monochrome => {
            let _ = queue!(out, ResetColor);
        }
        TerminalColorMode::Ansi16 => {
            let (fg, bg) = if theme.is_dark {
                (Color::White, Color::Black)
            } else {
                (Color::Black, Color::White)
            };
            let _ = queue!(out, SetForegroundColor(fg), SetBackgroundColor(bg));
        }
        TerminalColorMode::TrueColor => {
            let fg = Color::Rgb {
                r: theme.text_on_base.r,
                g: theme.text_on_base.g,
                b: theme.text_on_base.b,
            };
            let bg = Color::Rgb {
                r: theme.base.r,
                g: theme.base.g,
                b: theme.base.b,
            };
            let _ = queue!(out, SetForegroundColor(fg), SetBackgroundColor(bg));
        }
    }
}

pub fn render_frames_headless(
    service: LogforgeService,
    monochrome: bool,
    frames: u32,
) -> Result<()> {
    let mut app = TuiApp::new(service, monochrome)?;
    let started = std::time::Instant::now();
    let mut last_len = 0;
    for _ in 0..frames.max(1) {
        last_len = app.render_lines(120, 40).len();
    }
    let elapsed = started.elapsed().as_secs_f64() * 1000.0 / f64::from(frames.max(1));
    println!("rendered {last_len} lines per frame, {elapsed:.2} ms per frame");
    Ok(())
}
