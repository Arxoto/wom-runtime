use std::{
    ops::{Deref, DerefMut},
    time::{Duration, Instant},
};

use ratatui::{
    Frame,
    layout::{Alignment, Constraint, Layout, Position, Rect},
    style::{Color, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Paragraph},
};
use unicode_width::UnicodeWidthChar;
use wom_core::plugin_framework::{
    PluginItemActions, PluginItemDisplayFinal, PluginItemId, PluginItemInnerType,
    PluginItemMetadata,
};

pub const DEFAULT_POPUP_INTERVAL: Duration = Duration::from_secs(2);
const INPUT_PREFIX: &str = "> ";
const INPUT_PREFIX_WIDTH: u16 = 2;

const TYPE_WIDTH: u16 = 10;
const ACTION_WIDTH: u16 = 20;

fn char_width(c: char) -> u16 {
    UnicodeWidthChar::width(c).unwrap_or(0) as u16
}

pub struct Theme {
    pub border: Style,
    pub border_unfocused: Style,
    pub text: Style,
    pub text_replaced: Style,

    pub marked: Style,
    pub highlight: Style,
    pub downplay: Style,
    pub tips: Style,

    pub marked_selected: Style,
    pub highlight_selected: Style,
}

impl Theme {
    fn get_border_style(&self, focused: bool) -> Style {
        if focused {
            self.border
        } else {
            self.border_unfocused
        }
    }
}

pub struct RenderEngine {
    /// 输入缓冲，按字符存储，避免 String 的字节索引在插入时产生 UTF-8 边界问题。
    chars: Vec<char>,
    /// 输入模式 Insert / Replace
    replace_mode: bool,
    /// 窗口是否聚焦
    focused: bool,

    /// 显示 items 和对应的 action_index
    items_action: Option<Vec<(PluginItemDisplayFinal, usize)>>,
    selected_index: usize,
    plugin_metadata: Vec<Vec<PluginItemMetadata>>,

    popup_content: Option<String>,
    popup_begin: Instant,
    // render_count: usize,
    theme: Theme,
}

impl RenderEngine {
    pub fn new(plugin_metadata: Vec<Vec<PluginItemMetadata>>) -> Self {
        Self {
            chars: Vec::new(),
            replace_mode: false,
            focused: true,
            items_action: None,
            selected_index: 0,
            plugin_metadata,
            popup_content: None,
            popup_begin: Instant::now(),
            // render_count: 0,
            theme: Theme {
                border: Style::default().fg(Color::LightBlue),
                border_unfocused: Style::default().fg(Color::Blue),
                text: Style::default().fg(Color::White),
                text_replaced: Style::default().fg(Color::White).bg(Color::DarkGray),
                marked: Style::default().fg(Color::Yellow),
                highlight: Style::default().fg(Color::White),
                downplay: Style::default().fg(Color::DarkGray).italic(),
                tips: Style::default().fg(Color::DarkGray),
                marked_selected: Style::default().fg(Color::LightYellow).bg(Color::DarkGray),
                highlight_selected: Style::default().fg(Color::LightYellow).bg(Color::DarkGray),
            },
        }
    }

    fn get_render_title(&self) -> String {
        if self.replace_mode {
            return " wom (Replace-Mode) ".to_owned();
        }
        if let Some(ll) = &self.items_action {
            if ll.is_empty() {
                return " N/A ".to_owned();
            } else {
                return format!(" {}/{} ", self.selected_index + 1, ll.len());
            }
        }
        " wom (Insert-Mode) ".to_owned()

        // format!(" wom render count {} ", self.render_count)
    }

    #[inline]
    pub fn add_render_count(&mut self) {
        // self.render_count = self.render_count.wrapping_add(1)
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

    fn render_head(&self, frame: &mut Frame, head_area: Rect) {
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
            Span::raw(visible_text).style(if self.replace_mode {
                self.theme.text_replaced
            } else {
                self.theme.text
            }),
        ]);
        let cursor_x = if self.replace_mode {
            INPUT_PREFIX_WIDTH
        } else {
            used + INPUT_PREFIX_WIDTH
        };

        let title = self.get_render_title();
        let block = Block::bordered()
            .title(Line::from(title).centered())
            .borders(Borders::TOP | Borders::BOTTOM)
            .style(self.theme.get_border_style(self.focused));
        let inner_area = block.inner(head_area);

        frame.render_widget(block, head_area);
        frame.render_widget(content, inner_area);
        frame.set_cursor_position(Position { x: cursor_x, y: 1 });
    }

    fn render_tail(&self, frame: &mut Frame, tail_area: Rect) {
        if let Some(popup_content) = &self.popup_content {
            frame.render_widget(
                Line::from(popup_content.clone()).style(self.theme.tips),
                tail_area,
            );
            return;
        }

        if self.replace_mode {
            frame.render_widget(
                Line::from("Replace text by input. Press Insert to switch. Close config if Terminal not support Focus-Event.")
                    .style(self.theme.tips),
                tail_area,
            );
            return;
        }

        let [left_area, right_area] =
            Layout::horizontal([Constraint::Fill(1), Constraint::Fill(1)]).areas(tail_area);

        frame.render_widget(
            Line::from("input: Backspace / Delete / Insert; exit: ESC / Ctrl+C;")
                .style(self.theme.tips),
            left_area,
        );
        frame.render_widget(
            Line::from("trigger: Enter; select: Up / Down / L / R;")
                .right_aligned()
                .style(self.theme.tips),
            right_area,
        );
    }

    /// 每个 item 占据两行
    ///
    /// 为了保证 [`Self::render`] 方法始终只读，显示窗口设计为无状态的（否则就需要推着窗口走，需要修改状态），选中行尽量居中
    fn render_body(&self, frame: &mut Frame, body_area: Rect) {
        let Some(items) = &self.items_action else {
            return;
        };

        let window_height = body_area.height / 2;
        let half_height = window_height / 2;
        let mut start_index = self.selected_index.saturating_sub(half_height.into());
        let mut end_index = start_index.saturating_add(window_height.into());
        if end_index >= items.len() {
            end_index = items.len();
            start_index = end_index.saturating_sub(window_height.into());
        }

        let tmp_selected_index = self.selected_index - start_index;
        let row_layout = Layout::vertical((0..window_height).map(|_| Constraint::Length(2)));
        let items_iter = items[start_index..end_index].iter();
        for (tmp_index, (item_action, block)) in items_iter
            .zip(body_area.layout_vec(&row_layout))
            .enumerate()
        {
            let selected = tmp_index == tmp_selected_index;
            self.render_item(selected, item_action, block, frame);
        }
    }

    fn render_item(
        &self,
        selected: bool,
        item_action: &(PluginItemDisplayFinal, usize),
        block: Rect,
        frame: &mut Frame,
    ) {
        let lines = block.layout_vec(&Layout::vertical([
            Constraint::Length(1),
            Constraint::Length(1),
        ]));
        let (line1, line2) = (lines[0], lines[1]);

        let top: Vec<Rect> = line1.layout_vec(&Layout::horizontal([
            Constraint::Length(TYPE_WIDTH),
            Constraint::Fill(1),
            Constraint::Length(ACTION_WIDTH),
        ]));
        let (type_area, name_area, action_area) = (top[0], top[1], top[2]);

        let bottom: Vec<Rect> = line2.layout_vec(&Layout::horizontal([
            Constraint::Length(TYPE_WIDTH),
            Constraint::Fill(1),
        ]));
        let desc_area = bottom[1];

        let (item, _) = item_action;
        let item_type: &str = match &item.inner_type {
            PluginItemInnerType::Metadata(i) => self
                .plugin_metadata
                .get(item.plugin_id)
                .and_then(|l| l.get(*i))
                .map_or("", |v| &v.0),
            PluginItemInnerType::Owned(s) => s,
        };
        let item_name: &str = &item.name;
        let item_desc: &str = &item.desc;
        let action_name = self
            .get_action(item_action)
            .map(|action| {
                let l = self.has_action_in_left(item_action);
                let r = self.has_action_in_right(item_action);
                let mut s = if l {
                    String::from("< ")
                } else {
                    String::from("  ")
                };
                s.push_str(action);
                if r {
                    s.push_str(" >");
                } else {
                    s.push_str("  ");
                }
                s
            })
            .unwrap_or("".to_owned());

        let mut style_type = self.theme.marked;
        let mut style_name = self.theme.highlight;
        let mut style_action = self.theme.highlight;
        let style_desc = self.theme.downplay;
        if selected {
            style_type = self.theme.marked_selected;
            style_name = self.theme.highlight_selected;
            style_action = self.theme.highlight_selected;
        }

        frame.render_widget(Paragraph::new(item_type).style(style_type), type_area);
        frame.render_widget(Paragraph::new(item_name).style(style_name), name_area);
        frame.render_widget(
            Paragraph::new(action_name)
                .alignment(Alignment::Right)
                .style(style_action),
            action_area,
        );
        frame.render_widget(Paragraph::new(item_desc).style(style_desc), desc_area);
    }

    pub fn render(&self, frame: &mut Frame) {
        let [head_area, body_area, divider_area, tail_area] = Layout::vertical([
            Constraint::Length(3),
            Constraint::Fill(1),
            Constraint::Length(1),
            Constraint::Length(1),
        ])
        .areas(frame.area());

        self.render_head(frame, head_area);
        frame.render_widget(
            Block::bordered()
                .borders(Borders::TOP)
                .style(self.theme.get_border_style(self.focused)),
            divider_area,
        );
        self.render_tail(frame, tail_area);

        self.render_body(frame, body_area);
    }

    pub fn use_replace_mode(&mut self) {
        self.replace_mode = true;
    }

    pub fn switch_input_mode(&mut self) {
        self.replace_mode = !self.replace_mode;
    }

    pub fn set_focused_event(&mut self, focused: bool) {
        self.focused = focused;
    }

    pub fn empty_value(&self) -> bool {
        self.chars.is_empty()
    }

    pub fn value(&self) -> String {
        self.chars.iter().collect()
    }

    pub fn insert_char(&mut self, c: char) {
        if self.replace_mode {
            self.replace_mode = false;
            self.chars.clear();
        }
        self.chars.push(c);
    }

    pub fn backspace(&mut self) {
        self.chars.pop();
    }

    pub fn delete(&mut self) {
        self.chars.clear();
    }

    pub fn empty_items(&self) -> bool {
        self.items_action.is_none()
    }

    pub fn clear_items(&mut self) {
        self.items_action = None;
        self.selected_index = 0;
    }

    /// 若内部状态有改变，通过本方法修改
    pub fn update_item(&mut self, index: usize, item: PluginItemDisplayFinal) -> Option<()> {
        let items = self.items_action.as_mut()?;
        let (item_ref, action_index) = items.get_mut(index)?;
        *item_ref = item;
        *action_index = 0;
        Some(())
    }

    pub fn reset_items(&mut self, items: Vec<PluginItemDisplayFinal>) {
        self.items_action = Some(items.into_iter().map(|i| (i, 0)).collect());
        self.selected_index = 0;
    }

    pub fn total_items(&self) -> usize {
        self.items_action.as_ref().map(|v| v.len()).unwrap_or(0)
    }

    pub fn select_next(&mut self) {
        let selected_index = self.selected_index.saturating_add(1);
        let selected_index = self.total_items().saturating_sub(1).min(selected_index);
        self.selected_index = selected_index;
    }

    pub fn select_prev(&mut self) {
        self.selected_index = self.selected_index.saturating_sub(1)
    }

    fn get_item_action(&self, index: usize) -> Option<&(PluginItemDisplayFinal, usize)> {
        self.items_action.as_ref()?.get(index)
    }

    fn get_action_list<'a>(&'a self, item: &'a PluginItemDisplayFinal) -> Option<&'a Vec<String>> {
        match &item.actions {
            PluginItemActions::Metadata(i) => {
                Some(&self.plugin_metadata.get(item.plugin_id)?.get(*i)?.1)
            }
            PluginItemActions::Owned(actions) => Some(actions),
        }
    }

    pub fn get_action<'a>(
        &'a self,
        item_action: &'a (PluginItemDisplayFinal, usize),
    ) -> Option<&'a str> {
        self.get_action_list(&item_action.0)?
            .get(item_action.1)
            .map(|x| x.as_str())
    }

    pub fn get_select_id_action(&self) -> Option<(usize, PluginItemId, &str)> {
        let index = self.selected_index;
        let item_action = self.get_item_action(index)?;

        let item = &item_action.0;
        let id = PluginItemId {
            plugin_id: item.plugin_id,
            inner_id: item.inner_id,
        };

        let action_opt = self.get_action(item_action);
        Some((index, id, action_opt.unwrap_or("")))
    }

    pub fn has_action_in_left_i(&self, index: usize) -> bool {
        if let Some(item_action) = self.get_item_action(index) {
            self.has_action_in_left(item_action)
        } else {
            false
        }
    }

    pub fn has_action_in_right_i(&self, index: usize) -> bool {
        if let Some(item_action) = self.get_item_action(index) {
            self.has_action_in_right(item_action)
        } else {
            false
        }
    }

    pub fn has_action_in_left(&self, item_action: &(PluginItemDisplayFinal, usize)) -> bool {
        let (_, action_index) = item_action;
        *action_index > 0
    }

    pub fn has_action_in_right(&self, item_action: &(PluginItemDisplayFinal, usize)) -> bool {
        if let Some(action_list) = self.get_action_list(&item_action.0) {
            let (_, action_index) = item_action;
            action_index + 1 < action_list.len()
        } else {
            false
        }
    }

    pub fn action_move_left(&mut self) {
        let index = self.selected_index;
        if self.has_action_in_left_i(index)
            && let Some(items_action) = &mut self.items_action
            && let Some((_, action_index)) = items_action.get_mut(index)
        {
            *action_index -= 1;
        }
    }

    pub fn action_move_right(&mut self) {
        let index = self.selected_index;
        if self.has_action_in_right_i(index)
            && let Some(items_action) = &mut self.items_action
            && let Some((_, action_index)) = items_action.get_mut(index)
        {
            *action_index += 1;
        }
    }

    /// return is_dirty
    ///
    /// 当定时任务很多时，可以用小顶堆、时间轮去优化
    pub fn try_schedule_run(&mut self) -> bool {
        let mut dirty = false;

        if self.popup_is_expired() {
            self.popup_clear();
            dirty = true;
        }

        dirty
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
