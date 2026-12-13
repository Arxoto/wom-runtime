use std::{
    ops::{Deref, DerefMut},
    time::{Duration, Instant},
};

use ratatui::{
    Frame,
    layout::{Constraint, Layout, Position, Rect},
    style::{Color, Style},
    text::{Line, Span},
    widgets::{Block, Borders},
};
use unicode_width::UnicodeWidthChar;

pub const DEFAULT_POPUP_INTERVAL: Duration = Duration::from_secs(2);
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

pub struct RenderEngine {
    /// 输入缓冲，按字符存储，避免 String 的字节索引在插入时产生 UTF-8 边界问题。
    chars: Vec<char>,

    popup_content: Option<String>,
    popup_begin: Instant,
    render_count: usize,

    theme: Theme,
}

impl RenderEngine {
    pub fn new() -> Self {
        Self {
            chars: Vec::new(),
            popup_content: None,
            popup_begin: Instant::now(),
            render_count: 0,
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

    // fn get_render_title(&self) -> &str {
    //     " wom input "
    // }

    fn get_render_title(&self) -> String {
        format!(" wom render count {} ", self.render_count)
    }

    #[inline]
    pub fn add_render_count(&mut self) {
        self.render_count = self.render_count.wrapping_add(1)
    }

    pub fn set_popup_content(&mut self, s: String) {
        self.popup_begin = Instant::now();
        self.popup_content = Some(s);
    }

    fn popup_is_expired(&self) -> bool {
        self.popup_content.is_some()
            && Instant::now().duration_since(self.popup_begin) > DEFAULT_POPUP_INTERVAL
    }

    fn popup_clear(&mut self) {
        self.popup_content = None;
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

        let title = self.get_render_title();
        let block = Block::bordered()
            .title(Line::from(title).centered())
            .borders(Borders::TOP | Borders::BOTTOM)
            .style(self.theme.border);
        let inner_area = block.inner(head_area);

        frame.render_widget(block, head_area);
        frame.render_widget(content, inner_area);
        frame.set_cursor_position(Position { x: cursor_x, y: 1 });
    }

    fn render_tail_widget(&self, frame: &mut Frame, tail_area: Rect) {
        if let Some(popup_content) = &self.popup_content {
            frame.render_widget(
                Line::from(popup_content.clone()).style(self.theme.tips),
                tail_area,
            );
            return;
        }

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

    pub fn render(&self, frame: &mut Frame) {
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

    pub fn empty_value(&self) -> bool {
        self.chars.is_empty()
    }

    pub fn value(&self) -> String {
        self.chars.iter().collect()
    }

    pub fn insert_char(&mut self, c: char) {
        self.chars.push(c);
    }

    pub fn backspace(&mut self) {
        self.chars.pop();
    }

    pub fn delete(&mut self) {
        self.chars.clear();
    }

    pub fn schedule_should_run(&self) -> bool {
        self.popup_is_expired()
    }

    pub fn schedule_run(&mut self) {
        if self.popup_is_expired() {
            self.popup_clear();
        }
    }
}

pub struct Dirty<T> {
    inner: T,
    dirty_flag: bool,
}

impl<T> Dirty<T> {
    pub fn new(inner: T) -> Self {
        Self {
            inner,
            dirty_flag: true,
        }
    }

    #[inline]
    pub fn is_dirty(&self) -> bool {
        self.dirty_flag
    }

    #[inline]
    pub fn clear_dirty(&mut self) {
        self.dirty_flag = false
    }

    #[inline]
    pub fn mark_dirty(&mut self) {
        self.dirty_flag = true
    }

    /// 必须明确知道在做什么才能调用
    #[allow(dead_code)]
    #[inline]
    pub fn use_mut_inner_no_dirty(&mut self) -> &mut T {
        &mut self.inner
    }
}

impl<T> Deref for Dirty<T> {
    type Target = T;

    fn deref(&self) -> &Self::Target {
        &self.inner
    }
}

impl<T> DerefMut for Dirty<T> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        self.mark_dirty();
        &mut self.inner
    }
}
