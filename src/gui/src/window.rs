use super::*;

#[cfg(feature = "desktop-window")]
use std::rc::Rc;
#[cfg(feature = "desktop-window")]
use winit::window::Window;

const WINDOW_ICON_PNG: &[u8] = include_bytes!("../../../assets/icon/icon-256.png");

pub fn decode_png_rgba(bytes: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    let decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    let mut reader = decoder.read_info().ok()?;
    let mut buf = vec![0; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut buf).ok()?;
    let pixels = &buf[..info.buffer_size()];
    let rgba = match info.color_type {
        png::ColorType::Rgba => pixels.to_vec(),
        png::ColorType::Rgb => {
            let mut out = Vec::with_capacity((info.width * info.height * 4) as usize);
            for &[r, g, b] in pixels.as_chunks::<3>().0 {
                out.extend_from_slice(&[r, g, b, 255]);
            }
            out
        }
        _ => return None,
    };
    Some((info.width, info.height, rgba))
}

#[cfg(feature = "desktop-window")]
fn window_icon() -> Option<winit::window::Icon> {
    let (width, height, rgba) = decode_png_rgba(WINDOW_ICON_PNG)?;
    winit::window::Icon::from_rgba(rgba, width, height).ok()
}

#[cfg(any(feature = "desktop-window", test))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct FrameSize {
    width: u32,
    height: u32,
}

#[cfg(any(feature = "desktop-window", test))]
impl FrameSize {
    fn from_physical(width: u32, height: u32) -> Option<Self> {
        if width == 0 || height == 0 {
            return None;
        }
        Some(Self { width, height })
    }

    fn surface(self) -> Option<(std::num::NonZeroU32, std::num::NonZeroU32)> {
        let width = std::num::NonZeroU32::new(self.width)?;
        let height = std::num::NonZeroU32::new(self.height)?;
        Some((width, height))
    }
}

#[cfg(any(feature = "desktop-window", test))]
fn grow_canvas(canvas: &mut Canvas, target: FrameSize, clear: Rgba) {
    if canvas.width() != target.width || canvas.height() != target.height {
        canvas.resize(target.width, target.height, clear);
    }
}

#[cfg(feature = "desktop-window")]
fn sync_surface(
    surface: &mut softbuffer::Surface<Rc<Window>, Rc<Window>>,
    window: &Window,
    canvas: &mut Canvas,
    clear: Rgba,
) {
    let size = window.inner_size();
    let Some(target) = FrameSize::from_physical(size.width, size.height) else {
        return;
    };
    grow_canvas(canvas, target, clear);
    if let Some((width, height)) = target.surface() {
        let _ = surface.resize(width, height);
    }
}

#[cfg(feature = "desktop-window")]
pub fn run_desktop_gui(service: LogforgeService) -> Result<()> {
    use std::time::Instant;
    use winit::application::ApplicationHandler;
    use winit::dpi::LogicalSize;
    use winit::event::{ElementState, WindowEvent};
    use winit::event_loop::{ActiveEventLoop, EventLoop};
    use winit::keyboard::{Key, NamedKey};
    use winit::window::WindowId;

    struct DesktopRunner {
        app: GuiApp,
        canvas: Canvas,
        window: Option<Rc<Window>>,
        surface: Option<softbuffer::Surface<Rc<Window>, Rc<Window>>>,
        last_frame: Instant,
        ctrl_down: bool,
        shift_down: bool,
        alt_down: bool,
    }

    impl ApplicationHandler for DesktopRunner {
        fn resumed(&mut self, event_loop: &ActiveEventLoop) {
            if self.window.is_some() {
                return;
            }
            let attrs = match window_icon() {
                Some(icon) => Window::default_attributes()
                    .with_title("LogForge-SIEM")
                    .with_inner_size(LogicalSize::new(1280.0, 800.0))
                    .with_window_icon(Some(icon)),
                None => Window::default_attributes()
                    .with_title("LogForge-SIEM")
                    .with_inner_size(LogicalSize::new(1280.0, 800.0)),
            };
            if let Ok(win) = event_loop.create_window(attrs) {
                let rc_win = Rc::new(win);
                if let Ok(ctx) = softbuffer::Context::new(Rc::clone(&rc_win)) {
                    if let Ok(mut surf) = softbuffer::Surface::new(&ctx, Rc::clone(&rc_win)) {
                        sync_surface(&mut surf, &rc_win, &mut self.canvas, self.app.theme.base);
                        self.surface = Some(surf);
                    }
                }
                self.window = Some(rc_win);
            }
        }

        fn window_event(
            &mut self,
            event_loop: &ActiveEventLoop,
            _id: WindowId,
            event: WindowEvent,
        ) {
            match event {
                WindowEvent::CloseRequested => event_loop.exit(),
                WindowEvent::Resized(size) => {
                    let target =
                        FrameSize::from_physical(size.width, size.height).unwrap_or(FrameSize {
                            width: 1280,
                            height: 800,
                        });
                    grow_canvas(&mut self.canvas, target, self.app.theme.base);
                    if let Some(surf) = &mut self.surface {
                        if let Some((width, height)) = target.surface() {
                            let _ = surf.resize(width, height);
                        }
                    }
                    if let Some(win) = &self.window {
                        win.request_redraw();
                    }
                }
                WindowEvent::ModifiersChanged(modifiers) => {
                    self.ctrl_down = modifiers.state().control_key();
                    self.shift_down = modifiers.state().shift_key();
                    self.alt_down = modifiers.state().alt_key();
                }
                WindowEvent::CursorMoved { position, .. } => {
                    self.app.drag_to(position.x.round() as i32);
                    self.app.last_pointer = (position.x.round() as i32, position.y.round() as i32);
                }
                WindowEvent::MouseInput {
                    state,
                    button: winit::event::MouseButton::Left,
                    ..
                } => {
                    let (x, y) = self.app.last_pointer;
                    match state {
                        ElementState::Pressed => {
                            if self.shift_down {
                                self.app.toggle_selection_at(x, y);
                            } else {
                                self.app.press_at(x, y);
                            }
                        }
                        ElementState::Released => self.app.release_at(),
                    }
                    if let Some(win) = &self.window {
                        win.request_redraw();
                    }
                }
                WindowEvent::MouseWheel { delta, .. } => {
                    let lines = match delta {
                        winit::event::MouseScrollDelta::LineDelta(_, y) => -y.round() as i32,
                        winit::event::MouseScrollDelta::PixelDelta(pos) => {
                            -(pos.y as f32 / 24.0).round() as i32
                        }
                    };
                    let (x, y) = self.app.last_pointer;
                    self.app.scroll_rows_at(x, y, lines);
                    if let Some(win) = &self.window {
                        win.request_redraw();
                    }
                }
                WindowEvent::DroppedFile(path) => {
                    self.app.handle_dropped_file(&path);
                    if let Some(win) = &self.window {
                        win.request_redraw();
                    }
                }
                WindowEvent::KeyboardInput { event: key_ev, .. }
                    if key_ev.state == ElementState::Pressed =>
                {
                    match &key_ev.logical_key {
                        Key::Named(NamedKey::Escape) => {
                            self.app.command_palette_open = false;
                            self.app.external_url_dialog = None;
                            self.app.end_edit();
                        }
                        Key::Named(NamedKey::Backspace) if self.app.edit_target.is_some() => {
                            self.app.backspace();
                        }
                        Key::Named(NamedKey::Enter) if self.app.search_editing => {
                            self.app.commit_search();
                        }
                        Key::Named(NamedKey::Enter) if self.app.edit_target.is_some() => {
                            self.app.end_edit();
                        }
                        Key::Named(NamedKey::ArrowLeft) if self.alt_down => {
                            let col = self.app.table.sort_column;
                            if self.app.move_column(col, -1) {
                                if let Some(win) = &self.window {
                                    win.request_redraw();
                                }
                            }
                        }
                        Key::Named(NamedKey::ArrowRight) if self.alt_down => {
                            let col = self.app.table.sort_column;
                            if self.app.move_column(col, 1) {
                                if let Some(win) = &self.window {
                                    win.request_redraw();
                                }
                            }
                        }
                        Key::Named(NamedKey::F1) => self.app.select_screen("about"),
                        Key::Named(NamedKey::ArrowDown) => {
                            if self.app.command_palette_open {
                                let last = self.app.command_matches().len().saturating_sub(1);
                                self.app.command_selected =
                                    (self.app.command_selected + 1).min(last);
                            } else {
                                self.app.table.selected_row =
                                    self.app.table.selected_row.saturating_add(1);
                            }
                        }
                        Key::Named(NamedKey::ArrowUp) => {
                            if self.app.command_palette_open {
                                self.app.command_selected =
                                    self.app.command_selected.saturating_sub(1);
                            } else {
                                self.app.table.selected_row =
                                    self.app.table.selected_row.saturating_sub(1);
                            }
                        }
                        Key::Named(NamedKey::Enter) if self.app.command_palette_open => {
                            let matches = self.app.command_matches();
                            if let Some(item) = matches.get(
                                self.app
                                    .command_selected
                                    .min(matches.len().saturating_sub(1)),
                            ) {
                                self.app.select_screen(item);
                            }
                            self.app.command_palette_open = false;
                        }
                        Key::Named(NamedKey::Tab) => {
                            let cur = self.app.rail.selected_index;
                            let next = (cur + 1) % NAV_ITEMS.len();
                            self.app.select_screen(NAV_ITEMS[next].id);
                        }
                        Key::Character(ch) => {
                            let ctrl = self.ctrl_down;
                            if self.app.command_palette_open && !ctrl {
                                self.app.command_query.push_str(ch);
                                self.app.command_selected = 0;
                                if let Some(win) = &self.window {
                                    win.request_redraw();
                                }
                                return;
                            }
                            if self.app.edit_target.is_some() && !ctrl {
                                for c in ch.chars() {
                                    self.app.type_char(c);
                                }
                                if let Some(win) = &self.window {
                                    win.request_redraw();
                                }
                                return;
                            }
                            if ctrl && !self.shift_down && ch.eq_ignore_ascii_case("c") {
                                let text = self.app.copy_text().or_else(|| self.app.copy_rows());
                                if let Some(text) = text {
                                    if let Ok(mut board) = arboard::Clipboard::new() {
                                        let _ = board.set_text(text);
                                    }
                                    if let Some(win) = &self.window {
                                        win.request_redraw();
                                    }
                                }
                            } else if ctrl && self.shift_down && ch.eq_ignore_ascii_case("c") {
                                self.app.column_chooser_open = !self.app.column_chooser_open;
                                if let Some(win) = &self.window {
                                    win.request_redraw();
                                }
                            } else if ctrl && self.shift_down && ch.eq_ignore_ascii_case("e") {
                                let _ = self.app.export_view(crate::TableExport::Json);
                                if let Some(win) = &self.window {
                                    win.request_redraw();
                                }
                            } else if ctrl && ch.eq_ignore_ascii_case("e") {
                                let _ = self.app.export_view(crate::TableExport::Csv);
                                if let Some(win) = &self.window {
                                    win.request_redraw();
                                }
                            } else if ctrl && ch.eq_ignore_ascii_case("v") {
                                if let Ok(mut board) = arboard::Clipboard::new() {
                                    if let Ok(text) = board.get_text() {
                                        self.app.paste_text(&text);
                                    }
                                }
                            } else if ctrl && ch.eq_ignore_ascii_case("x") {
                                if let Some(text) = self.app.cut_text() {
                                    if let Ok(mut board) = arboard::Clipboard::new() {
                                        let _ = board.set_text(text);
                                    }
                                }
                            } else if ch.as_str() == "[" {
                                self.app.toggle_rail();
                            } else if ch.as_str() == "/" && self.app.edit_target.is_none() {
                                self.app.begin_search();
                            } else if ctrl && ch.eq_ignore_ascii_case("z") {
                                let _ = self.app.undo_last();
                            } else if ctrl && ch.eq_ignore_ascii_case("k") {
                                self.app.command_palette_open = !self.app.command_palette_open;
                                self.app.command_query.clear();
                                self.app.command_selected = 0;
                            } else if ch.eq_ignore_ascii_case("d")
                                && self.app.active_screen() == "overview"
                                && !self.app.search_editing
                            {
                                if let Ok(sum) = self.app.service.load_demo_data("gui") {
                                    self.app.status_banner = format!(
                                        "Loaded demo: {} events, {} alerts",
                                        sum.inserted_events, sum.alerts_raised
                                    );
                                }
                            } else if ch.eq_ignore_ascii_case("a")
                                && self.app.active_screen() == "alerts"
                                && !self.app.search_editing
                            {
                                if let Ok(alerts) = self.app.service.list_alerts(None) {
                                    if let Some(a) = alerts.get(self.app.table.selected_row) {
                                        let _ = self.app.service.acknowledge_alerts("gui", &[a.id]);
                                        self.app.status_banner =
                                            format!("Acknowledged alert #{}", a.id);
                                    }
                                }
                            }
                        }
                        _ => {}
                    }
                    if let Some(win) = &self.window {
                        win.request_redraw();
                    }
                }
                WindowEvent::RedrawRequested => {
                    let now = Instant::now();
                    let dt_ms = (now - self.last_frame).as_secs_f32() * 1000.0;
                    self.last_frame = now;
                    let Some(win) = self.window.clone() else {
                        return;
                    };
                    let clear = self.app.theme.base;
                    let size = win.inner_size();
                    let Some(target) = FrameSize::from_physical(size.width, size.height) else {
                        return;
                    };
                    grow_canvas(&mut self.canvas, target, clear);
                    if let Some(surf) = &mut self.surface {
                        if let Some((width, height)) = target.surface() {
                            let _ = surf.resize(width, height);
                        }
                    }
                    self.app.begin_frame_regions();
                    self.app.render_frame(&mut self.canvas, dt_ms);
                    let Some(surf) = &mut self.surface else {
                        return;
                    };
                    if let Ok(mut buffer) = surf.buffer_mut() {
                        let src = self.canvas.pixels();
                        let len = buffer.len().min(src.len());
                        if len == 0 {
                            return;
                        }
                        buffer[..len].copy_from_slice(&src[..len]);
                        let _ = buffer.present();
                    }
                }
                _ => {}
            }
        }
    }

    let event_loop = EventLoop::new().map_err(|e| {
        LogforgeError::storage(
            format!("unable to initialize desktop display server: {e}"),
            "Use `logforge tui` or `logforge <command>` on headless machines without X11/Wayland.",
        )
    })?;
    let app = GuiApp::new(service, 1280)?;
    let canvas = Canvas::new(1280, 800, app.theme.base);
    let mut runner = DesktopRunner {
        app,
        canvas,
        window: None,
        surface: None,
        last_frame: Instant::now(),
        ctrl_down: false,
        shift_down: false,
        alt_down: false,
    };
    event_loop.run_app(&mut runner).map_err(|e| {
        LogforgeError::storage(
            format!("desktop event loop exited with error: {e}"),
            "Use `logforge tui` in terminal sessions.",
        )
    })
}

#[cfg(not(feature = "desktop-window"))]
pub fn run_desktop_gui(_service: LogforgeService) -> Result<()> {
    Err(LogforgeError::validation(
        "gui",
        "binary was built without the desktop-window feature",
        "Rebuild with default features or run `logforge tui`.",
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_embedded_icon_decodes_to_the_shipped_size() {
        let (width, height, rgba) = decode_png_rgba(WINDOW_ICON_PNG).expect("icon decodes");
        assert_eq!((width, height), (256, 256));
        assert_eq!(rgba.len(), 256 * 256 * 4);
    }

    #[test]
    fn the_embedded_icon_is_mostly_solid() {
        let (_, _, rgba) = decode_png_rgba(WINDOW_ICON_PNG).expect("icon decodes");
        let total = rgba.len() / 4;
        let solid = rgba
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|pixel| pixel[3] == 0xFF)
            .count();
        let share = solid as f64 / total as f64;
        assert!(share > 0.9, "solid share {share}");
    }

    #[test]
    fn a_zero_sized_window_yields_no_frame_size() {
        assert!(FrameSize::from_physical(0, 800).is_none());
        assert!(FrameSize::from_physical(1280, 0).is_none());
        assert!(FrameSize::from_physical(0, 0).is_none());
    }

    #[test]
    fn a_real_window_size_yields_a_resizable_surface() {
        let size = FrameSize::from_physical(1280, 800).expect("size");
        let (width, height) = size.surface().expect("non zero");
        assert_eq!(width.get(), 1280);
        assert_eq!(height.get(), 800);
    }

    #[test]
    fn the_canvas_follows_the_window_size() {
        let mut canvas = Canvas::new(1280, 800, Rgba::rgb(10, 10, 10));
        let target = FrameSize::from_physical(1024, 640).expect("size");
        grow_canvas(&mut canvas, target, Rgba::rgb(20, 20, 20));
        assert_eq!(canvas.width(), 1024);
        assert_eq!(canvas.height(), 640);
    }

    #[test]
    fn the_canvas_is_left_alone_when_the_size_already_matches() {
        let mut canvas = Canvas::new(1280, 800, Rgba::rgb(200, 0, 0));
        let target = FrameSize::from_physical(1280, 800).expect("size");
        grow_canvas(&mut canvas, target, Rgba::rgb(0, 0, 255));
        assert_eq!(canvas.width(), 1280);
        assert_eq!(canvas.height(), 800);
        assert_eq!(canvas.pixels()[0], Rgba::rgb(200, 0, 0).to_u32_0rgb());
    }

    #[test]
    fn a_smaller_window_grows_the_surface_up_and_a_larger_one_down() {
        let small = FrameSize::from_physical(640, 480).expect("size");
        let large = FrameSize::from_physical(1920, 1080).expect("size");
        assert_eq!(
            small.surface().map(|(w, h)| (w.get(), h.get())),
            Some((640, 480))
        );
        assert_eq!(
            large.surface().map(|(w, h)| (w.get(), h.get())),
            Some((1920, 1080))
        );
        let mut canvas = Canvas::new(640, 480, Rgba::rgb(0, 0, 0));
        grow_canvas(&mut canvas, large, Rgba::rgb(0, 0, 0));
        assert_eq!((canvas.width(), canvas.height()), (1920, 1080));
    }
}
