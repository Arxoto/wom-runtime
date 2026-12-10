use std::time::Duration;

use color_eyre::Result;
use crossterm::event::{self, KeyCode};
use ratatui::{
    Frame,
    layout::{Constraint, Layout, Position, Rect},
    style::{Color, Style},
    text::{Line, Span},
    widgets::{Block, Borders},
};
use unicode_width::UnicodeWidthChar;

const INPUT_PREFIX: &str = "> ";
const INPUT_PREFIX_WIDTH: u16 = 2;

fn char_width(c: char) -> u16 {
    UnicodeWidthChar::width(c).unwrap_or(0) as u16
}

pub struct Theme {
    pub text: Style,
    pub border: Style,
    pub title: Style,
    pub highlight: Style,
    pub downplay: Style,
    pub tips: Style,
}

struct App {
    dirty_flag: bool,
    /// 输入缓冲，按字符存储，避免 String 的字节索引在插入时产生 UTF-8 边界问题。
    chars: Vec<char>,

    theme: Theme,
}

impl App {
    fn new() -> Self {
        Self {
            dirty_flag: true,
            chars: Vec::new(),
            theme: Theme {
                text: Style::default().fg(Color::White),
                border: Style::default().fg(Color::LightBlue),
                title: Style::default().fg(Color::Blue),
                highlight: Style::default().fg(Color::White).bold(),
                downplay: Style::default().fg(Color::DarkGray).italic(),
                tips: Style::default().fg(Color::DarkGray),
            },
        }
    }

    fn is_dirty(&self) -> bool {
        self.dirty_flag
    }

    fn clear_dirty(&mut self) {
        self.dirty_flag = false
    }

    fn mark_dirty(&mut self) {
        self.dirty_flag = true
    }

    fn render_head_widget(&self, frame: &mut Frame, head_area: Rect) {
        // 前缀 + 光标 宽度，没有 Block 左右边框宽度
        let inner_width = head_area.width.saturating_sub(INPUT_PREFIX_WIDTH + 1);

        let mut used: u16 = 0;
        let mut start = self.chars.len();
        while start > 0 {
            let w = char_width(self.chars[start - 1]);
            if used + w > inner_width {
                break;
            }
            used += w;
            start -= 1;
        }

        // 只显示可视范围内的字符
        let visible_text: String = self.chars[start..].iter().collect();
        let content = Line::from(vec![
            Span::raw(INPUT_PREFIX).style(self.theme.tips),
            Span::raw(visible_text).style(self.theme.text),
        ]);
        let cursor_x = used + INPUT_PREFIX_WIDTH;

        let block = Block::bordered()
            .title(Line::from(" wom input ").centered())
            .borders(Borders::TOP | Borders::BOTTOM)
            .style(self.theme.border);
        let inner_area = block.inner(head_area);

        frame.render_widget(block, head_area);
        frame.render_widget(content, inner_area);
        frame.set_cursor_position(Position { x: cursor_x, y: 1 });
    }

    fn render_tail_widget(&self, frame: &mut Frame, tail_area: Rect) {
        let [left_area, right_area] =
            Layout::horizontal([Constraint::Fill(1), Constraint::Fill(1)]).areas(tail_area);

        frame.render_widget(
            Line::from("BS: backspace; Delete: clear input; ESC: exit;").style(self.theme.tips),
            left_area,
        );
        frame.render_widget(
            Line::from("Enter: trigger; Up/Down: select item; Left/Right: choose action;")
                .right_aligned()
                .style(self.theme.tips),
            right_area,
        );
    }

    fn render(&self, frame: &mut Frame) {
        let [head_area, _body_area, divider_area, tail_area] = Layout::vertical([
            Constraint::Length(3),
            Constraint::Fill(1),
            Constraint::Length(1),
            Constraint::Length(1),
        ])
        .areas(frame.area());

        self.render_head_widget(frame, head_area);
        frame.render_widget(
            Block::bordered()
                .borders(Borders::TOP)
                .style(self.theme.border),
            divider_area,
        );
        self.render_tail_widget(frame, tail_area);
    }

    fn value(&self) -> String {
        self.chars.iter().collect()
    }

    fn insert_char(&mut self, c: char) {
        self.chars.push(c);
    }

    fn backspace(&mut self) {
        self.chars.pop();
    }

    fn delete(&mut self) {
        self.chars.clear();
    }

    fn run(mut self, terminal: &mut ratatui::DefaultTerminal) -> Result<()> {
        loop {
            if self.is_dirty() {
                terminal.draw(|frame| self.render(frame))?;
                self.clear_dirty();
            }

            if event::poll(Duration::from_millis(50))?
                && let Some(key) = event::read()?.as_key_press_event()
            {
                self.mark_dirty();
                match key.code {
                    KeyCode::Char(c) => self.insert_char(c),
                    KeyCode::Backspace => self.backspace(),
                    KeyCode::Delete => self.delete(),
                    KeyCode::Esc => return Ok(()),
                    _ => {}
                }
            }
        }
    }
}

fn main() -> Result<()> {
    color_eyre::install()?;
    ratatui::run(|terminal| App::new().run(terminal))
}
