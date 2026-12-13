use std::time::{Duration, Instant};

use crate::{
    engine::{TuiKernel, load_config}, render::{DEFAULT_POPUP_INTERVAL, Dirty, RenderEngine},
};
use color_eyre::{Result, eyre::Ok};
use crossterm::event::{self, KeyCode, KeyEvent, KeyModifiers};

mod engine;
mod render;

/// 检测窗口时长与弹窗显示时长一致
const DOUBLE_CTRL_C_WINDOW: Duration = DEFAULT_POPUP_INTERVAL;

struct App {
    last_ctrl_c: Instant,

    render_engine: Dirty<RenderEngine>,
    tui_kernel: TuiKernel,
}

impl App {
    fn new(tui_kernel: TuiKernel) -> Self {
        Self {
            last_ctrl_c: Instant::now(),
            render_engine: Dirty::new(RenderEngine::new()),
            tui_kernel,
        }
    }

    fn press_ctrl_c(&mut self) -> bool {
        let last = self.last_ctrl_c;
        let now = Instant::now();
        self.last_ctrl_c = now;
        now.duration_since(last) <= DOUBLE_CTRL_C_WINDOW
    }

    fn run(mut self, terminal: &mut ratatui::DefaultTerminal) -> Result<()> {
        loop {
            if self.render_engine.schedule_should_run() {
                self.render_engine.schedule_run();
            }

            if self.render_engine.is_dirty() {
                self.render_engine.add_render_count();
                terminal.draw(|frame| self.render_engine.render(frame))?;
                self.render_engine.clear_dirty();
            }

            let exit = self.handle_event()?;
            if exit {
                return Ok(());
            }
        }
    }

    /// return if exit
    fn handle_event(&mut self) -> Result<bool> {
        if event::poll(Duration::from_millis(50))?
            && let Some(key) = event::read()?.as_key_press_event()
        {
            match key {
                KeyEvent {
                    modifiers: KeyModifiers::CONTROL,
                    code: KeyCode::Char('c'),
                    ..
                } => {
                    if !self.render_engine.empty_value() {
                        self.render_engine.delete();
                        self.render_engine.set_popup_content("Ctrl+C clear input, or double click (2s) to exit".to_owned());
                        self.press_ctrl_c();
                        return Ok(false);
                    }

                    let exit = self.press_ctrl_c();
                    if !exit {
                        self.render_engine.set_popup_content("Ctrl+C clear input, or double click (2s) to exit".to_owned());
                    }
                    return Ok(exit);
                }
                _ => {}
            }
            match key.code {
                KeyCode::Char(c) => self.render_engine.insert_char(c),
                KeyCode::Backspace => {
                    if !self.render_engine.empty_value() {
                        self.render_engine.backspace()
                    }
                }
                KeyCode::Delete => {
                    if !self.render_engine.empty_value() {
                        self.render_engine.delete()
                    }
                }
                KeyCode::Esc => return Ok(true),
                _ => {}
            }
        }
        return Ok(false);
    }
}

fn main() -> Result<()> {
    color_eyre::install()?;

    let (launcher_runtime, path) = load_config()?;
    let tui_engine = TuiKernel::new(launcher_runtime, path)?;

    let app = App::new(tui_engine);
    ratatui::run(|terminal| app.run(terminal))
}
