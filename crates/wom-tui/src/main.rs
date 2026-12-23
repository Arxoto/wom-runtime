use std::time::{Duration, Instant};

use crate::{
    kernel::{TuiKernel, gen_tui_kernel, load_config},
    render::{DEFAULT_POPUP_INTERVAL, Dirty, RenderEngine},
};
use color_eyre::Result;
use crossterm::event::{self, KeyCode, KeyEvent, KeyModifiers};
use wom_core::{
    plugin_framework::{PluginItemDisplayFinal, PluginItemId},
    runner_helper::{get_global_hotkey_ahk, parse_search_input},
    search::SearchResultMerged,
};

mod kernel;
mod render;

/// 检测窗口时长与弹窗显示时长一致
const DOUBLE_CTRL_C_WINDOW: Duration = DEFAULT_POPUP_INTERVAL;
const INPUT_CHANGE_THROTTLE_WINDOW: Duration = Duration::from_millis(200);
// const CACHED_DISPLAY_COUNT: usize = 50;

struct App {
    last_ctrl_c: Instant,
    last_input_time: Instant,
    searched: Option<(String, SearchResultMerged<PluginItemId>)>,

    render_engine: Dirty<RenderEngine>,
    tui_kernel: TuiKernel,

    auto_unfocus_replace_mode: bool,
}

impl App {
    fn new(tui_kernel: TuiKernel, auto_unfocus_replace_mode: bool) -> Self {
        let action_metadata = tui_kernel.gen_action_metadata();
        Self {
            last_ctrl_c: Instant::now(),
            last_input_time: Instant::now(),
            searched: None,
            render_engine: Dirty::new(RenderEngine::new(action_metadata)),
            tui_kernel,
            auto_unfocus_replace_mode,
        }
    }

    fn press_ctrl_c(&mut self) -> bool {
        let last = self.last_ctrl_c;
        let now = Instant::now();
        self.last_ctrl_c = now;
        now.duration_since(last) <= DOUBLE_CTRL_C_WINDOW
    }

    fn reset_input_flag(&mut self) {
        self.last_input_time = Instant::now();
    }

    fn should_search(&self, input_k: &str) -> bool {
        if let Some((last_input_key, _)) = &self.searched
            && last_input_key == input_k
        {
            return false;
        }

        Instant::now().duration_since(self.last_input_time) > INPUT_CHANGE_THROTTLE_WINDOW
    }

    fn new_search(&mut self, input_k: &str) {
        let searched = self.tui_kernel.search(input_k);
        self.searched = Some((input_k.to_owned(), searched));
    }

    /// 目前先全量转换并给到渲染引擎存储，后续实现按需加载
    fn gen_items_display(&self) -> Vec<PluginItemDisplayFinal> {
        let Some((_, item_id_list)) = &self.searched else {
            return Vec::new();
        };
        let item_id_list = &item_id_list.list;

        let total = item_id_list.len();
        let l = 0;
        let r = total;
        // let l = self.cached_display_offset;
        // if l >= total {
        //     return;
        // }
        // let r = l + CACHED_DISPLAY_COUNT;
        // let r = r.min(total);
        let Some(ids) = item_id_list.get(l..r) else {
            return Vec::new();
        };

        ids.iter()
            .filter_map(|id| self.tui_kernel.get_item_display(*id))
            .collect()
    }

    fn run(mut self, terminal: &mut ratatui::DefaultTerminal) -> Result<()> {
        loop {
            // 定时任务，自动更新显示内容
            if self
                .render_engine
                .use_mut_inner_no_dirty()
                .try_schedule_run()
            {
                self.render_engine.mark_dirty();
            }

            // 检索内容
            if self.render_engine.empty_value() {
                self.searched = None;
                if !self.render_engine.empty_items() {
                    self.render_engine.clear_items();
                }
            } else {
                let input_content = self.render_engine.value();
                let (input_k, _) = parse_search_input(&input_content);
                if self.should_search(input_k) {
                    self.new_search(input_k);
                    let items = self.gen_items_display();
                    self.render_engine.reset_items(items);
                }
            }

            // 脏渲染
            if self.render_engine.is_dirty() {
                self.render_engine.add_render_count();
                terminal.draw(|frame| self.render_engine.render(frame))?;
                self.render_engine.clear_dirty();
            }

            // 响应事件
            let exit = self.handle_event()?;
            if exit {
                return Ok(());
            }
        }
    }

    /// return if exit
    fn handle_event(&mut self) -> Result<bool> {
        if event::poll(Duration::from_millis(50))? {
            let ev = event::read()?;
            match ev {
                event::Event::FocusGained => self.render_engine.set_focused_event(true),
                event::Event::FocusLost => {
                    self.render_engine.set_focused_event(false);
                    if self.auto_unfocus_replace_mode && !self.render_engine.empty_value() {
                        self.render_engine.use_replace_mode();
                    }
                }
                event::Event::Key(key_event) if key_event.is_press() => {
                    return self.handle_key_event(key_event);
                }
                _ => {}
            }
        }
        Ok(false)
    }

    fn handle_key_event(&mut self, key_event: KeyEvent) -> Result<bool> {
        if let KeyEvent {
            modifiers: KeyModifiers::CONTROL,
            code: KeyCode::Char('c'),
            ..
        } = key_event
        {
            if !self.render_engine.empty_value() {
                self.render_engine.delete();
            }

            let exit = self.press_ctrl_c();
            if !exit {
                self.render_engine.set_popup_content(
                    "Ctrl+C clear input, or double click (2s) to exit".to_owned(),
                );
            }
            return Ok(exit);
        }

        self.reset_input_flag();
        match key_event.code {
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
            KeyCode::Insert => {
                self.render_engine.switch_input_mode();
            }
            KeyCode::Esc => return Ok(true),
            KeyCode::Up => self.render_engine.select_prev(),
            KeyCode::Down => self.render_engine.select_next(),
            KeyCode::Left => self.render_engine.action_move_left(),
            KeyCode::Right => self.render_engine.action_move_right(),
            KeyCode::Enter => {
                let index = self.render_engine.get_select_index();
                let action = self.render_engine.get_action_i(index).unwrap_or("");

                let item_id = match &self.searched {
                    Some((_, search_res)) => {
                        let Some(item_id) = search_res.list.get(index) else {
                            self.render_engine
                                .set_popup_content("item_id not found".to_owned());
                            return Ok(false);
                        };
                        item_id
                    }
                    None => {
                        self.render_engine
                            .set_popup_content("there's not searched".to_owned());
                        return Ok(false);
                    }
                };

                // if let Some(item) = self.tui_kernel.get_item(*item_id) {
                //     let msg =
                //         format!("run {}: {} {}", index, item.get_name(), action).to_string();
                //     self.render_engine.set_popup_content(msg);
                // } else {
                //     self.render_engine
                //         .set_popup_content("item not found".to_owned());
                // }

                let input_content = self.render_engine.value();
                let (_, params) = parse_search_input(&input_content);
                let res = self.tui_kernel.execute(*item_id, action, &params);
                match res {
                    Ok(changed) => {
                        if changed.0
                            && let Some(item_display) = self.tui_kernel.get_item_display(*item_id)
                        {
                            let _ = self.render_engine.update_item(index, item_display);
                        }
                        self.render_engine
                            .set_popup_content("item executed successfully !!!".to_owned());
                    }
                    Err(e) => {
                        self.render_engine.set_popup_content(e.to_string());
                    }
                }
            }
            _ => {}
        }
        Ok(false)
    }
}

fn main() -> Result<()> {
    let mut args = std::env::args().skip(1);
    if let Some(arg) = args.next() {
        if arg != "print_ahk" {
            eprintln!(
                "use single arg 'print_ahk' to print the `global_hotkey.ahk`, or non-arg to run TUI"
            );
            std::process::exit(1);
        } else {
            println!("{}", get_global_hotkey_ahk("wom-tui"));
        }
        return Ok(());
    }

    color_eyre::install()?;

    let config = load_config()?;
    let tui_engine = gen_tui_kernel(&config)?;

    let app = App::new(tui_engine, config.auto_unfocus_replace_mode);
    ratatui::run(|terminal| app.run(terminal))

    // let mut terminal = ratatui::init();
    // app.run(&mut terminal)?;
    // ratatui::restore();
    // Ok(())
}
