use std::borrow::Cow;

use ratatui::{style::{Color, Style}, text::{Line, Span, Text}};

use crate::{gamestate::GameState, terminal::Camera};

pub fn insert_cursor<'a>(line: &mut Vec<Span<'a>>, cursor: usize) {
    let mut remaining = cursor;

    for i in 0..line.len() {
        let n = line[i].content.chars().count();

        if remaining < n {
            // Cursor lands on a span boundary: just insert before this span.
            if remaining == 0 {
                line.insert(i, Span::raw("|"));
                return;
            }

            // Cursor is inside this span: split it in two.
            let span = line.remove(i);
            let style = span.style;
            let byte = span
                .content
                .char_indices()
                .nth(remaining)
                .map(|(b, _)| b)
                .unwrap(); // safe: remaining < n

            let (left, right): (Cow<'a, str>, Cow<'a, str>) = match span.content {
                Cow::Borrowed(s) => {
                    let (l, r) = s.split_at(byte);
                    (Cow::Borrowed(l), Cow::Borrowed(r))
                }
                Cow::Owned(s) => (
                    Cow::Owned(s[..byte].to_string()),
                    Cow::Owned(s[byte..].to_string()),
                ),
            };

            line.splice(
                i..i,
                [
                    Span::styled(left, style),
                    Span::raw("|"),
                    Span::styled(right, style),
                ],
            );
            return;
        }

        remaining -= n;
    }

    // Cursor is at (or past) the end of the line.
    line.push(Span::raw("|"));
}

#[derive(Clone, Debug, Default)]
pub struct Lines<'a> {
    pub lines: Vec<Line<'a>>,
    pub current_line: Vec<Span<'a>>
}
impl<'a> Lines<'a> {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_line(&mut self, line: Vec<Span<'a>>) {
        self.lines.push(line.into())
    }

    pub fn add(&mut self, span: Span<'a>) {
        self.current_line.push(span)
    }
    
    pub fn add_raw<T: Into<std::borrow::Cow<'a, str>>>(&mut self, content: T) {
        self.add(Span::raw(content))
    }
    
    pub fn add_styled<T: Into<std::borrow::Cow<'a, str>>>(&mut self, content: T, style: Style) {
        self.add(Span::styled(content, style))
    }
    
    pub fn add_color<T: Into<std::borrow::Cow<'a, str>>>(&mut self, content: T, color: Color) {
        self.add_styled(content, Style::default().fg(color))
    }
    
    pub fn add_all(&mut self, spans: Vec<Span<'a>>) {
        for span in spans {
            self.add(span)
        }
    }

    pub fn next_line(&mut self) {
        let line = Line::from(self.current_line.clone());
        self.lines.push(line);
        self.current_line.clear();
    }

    pub fn into_text(mut self) -> Text<'a> {
        self.next_line();
        self.lines.into()
    }
}

fn char_to_byte_idx(s: &str, char_idx: usize) -> usize {
    s.char_indices()
        .nth(char_idx)
        .map(|(b, _)| b)
        .unwrap_or(s.len())
}

#[derive(Default)]
pub struct EditText {
    pub content: String,
}
impl EditText {
    pub fn char_at(&self, idx: usize) -> Option<char> {
        self.content.char_indices()
            .find(|(i, _)| *i == idx)
            .map(|(_, c)| c)
    }

    pub fn char_at_cursor(&self, cursor: &usize) -> char {
        self.char_at(*cursor).unwrap()
    }
    pub fn char_before_cursor(&self, cursor: &usize) -> char {
        self.char_at(*cursor - 1).unwrap()
    }

    pub fn char_idx_at_cursor(&self, cursor: &usize) -> usize {
        char_to_byte_idx(&self.content, *cursor)
    }
    pub fn char_idx_before_cursor(&self, cursor: &usize) -> usize {
        char_to_byte_idx(&self.content, *cursor - 1)
    }

    pub fn len(&self) -> usize {
        self.content.chars().count()
    }

    pub fn clear(&mut self) {
        self.content.clear();
    }

    pub fn move_cursor(&self, left: bool, cursor: &mut usize) {
        if left && *cursor > 0 {
            *cursor -= 1;
        } else if !left && *cursor < self.len() {
            *cursor += 1;
        }
    }

    pub fn snap_cursor(&self, left: bool, cursor: &mut usize) {
        if left {
            // Leading spaces
            while *cursor > 0 {
                if self.char_before_cursor(cursor) != ' ' {
                    break;
                }
                *cursor -= 1;
            }
            // Word
            while *cursor > 0 {
                if self.char_before_cursor(cursor) == ' ' {
                    break;
                }
                *cursor -= 1;
            }
        } else {
            // Leading spaces
            while *cursor < self.len() {
                if self.char_at_cursor(cursor) != ' ' {
                    break;
                }
                *cursor += 1;
            }
            // Word
            while *cursor < self.len() {
                if self.char_at_cursor(cursor) == ' ' {
                    break;
                }
                *cursor += 1;
            }
        }
    }

    pub fn delete(&mut self, left: bool, cursor: &mut usize) {
        if left && *cursor > 0 {
            let byte_idx = self.char_idx_before_cursor(cursor);
            self.content.remove(byte_idx);
            *cursor -= 1;

        } else if !left && *cursor < self.len() {
            let byte_idx = self.char_idx_at_cursor(cursor);
            self.content.remove(byte_idx);
        }
    }

    pub fn delete_word(&mut self, left: bool, cursor: &mut usize) {
        if left {
            // Leading spaces
            while *cursor > 0 {
                if self.char_before_cursor(cursor) != ' ' {
                    break;
                }
                let byte_idx = self.char_idx_before_cursor(cursor);
                self.content.remove(byte_idx);
                *cursor -= 1;
            }
            // Word
            while *cursor > 0 {
                if self.char_before_cursor(cursor) != ' ' {
                    break;
                }
                let byte_idx = self.char_idx_before_cursor(cursor);
                self.content.remove(byte_idx);
                *cursor -= 1;
            }
        } else if *cursor < self.len() {
            // Leading spaces
            while self.len() > 0 {
                if self.char_at_cursor(cursor) != ' ' {
                    break;
                }
                let byte_idx = self.char_idx_at_cursor(cursor);
                self.content.remove(byte_idx);
            }
            // Word
            while self.len() > 0 {
                if self.char_at_cursor(cursor) != ' ' {
                    break;
                }
                let byte_idx = self.char_idx_at_cursor(cursor);
                self.content.remove(byte_idx);
            }
        }
    }

    pub fn insert_char(&mut self, c: char, cursor: &mut usize) {
        let byte_idx = self.char_idx_at_cursor(cursor);
        self.content.insert(byte_idx, c);
        *cursor += 1;
    }

    pub fn insert_str(&mut self, str: String, cursor: &mut usize) {
        for c in str.chars() {
            self.insert_char(c, cursor);
        }
    }
}

#[derive(Default)]
pub struct EditTextSingle {
    pub cursor: usize,
    pub content: EditText,
}
impl EditTextSingle { 
    pub fn new(content: &String) -> Self {
        Self {
            cursor: 0,
            content: EditText { content: content.clone() }
        }
    }

    pub fn clear(&mut self) {
        self.content.clear();
        self.cursor = 0;
    }

    pub fn char_at(&self, idx: usize) -> Option<char> {
        self.content.char_at(idx)
    }

    pub fn char_at_cursor(&self) -> char {
        self.content.char_at_cursor(&self.cursor)
    }
    pub fn char_before_cursor(&self) -> char {
        self.content.char_before_cursor(&self.cursor)
    }

    pub fn char_idx_at_cursor(&self) -> usize {
        self.content.char_idx_at_cursor(&self.cursor)
    }
    pub fn char_idx_before_cursor(&self) -> usize {
        self.content.char_idx_before_cursor(&self.cursor)
    }

    pub fn len(&self) -> usize {
        self.content.len()
    }

    pub fn move_cursor(&mut self, left: bool) {
        self.content.move_cursor(left, &mut self.cursor)
    }

    pub fn snap_cursor(&mut self, left: bool) {
        self.content.snap_cursor(left, &mut self.cursor)
    }

    pub fn delete(&mut self, left: bool) {
        self.content.delete(left, &mut self.cursor)
    }

    pub fn delete_word(&mut self, left: bool) {
        self.content.delete_word(left, &mut self.cursor)
    }

    pub fn insert_char(&mut self, c: char) {
        self.content.insert_char(c, &mut self.cursor)
    }

    pub fn insert_str(&mut self, str: String) {
        self.content.insert_str(str, &mut self.cursor)
    }
}

#[derive(Default)]
pub struct EditTextLines {
    pub cursor_y: usize,
    pub cursor_x: usize,

    pub lines: Vec<EditText>,
}
impl EditTextLines {
    pub fn line(&self) -> &EditText {
        self.lines.get(self.cursor_y).unwrap()
    }

    pub fn line_mut(&mut self) -> &mut EditText {
        self.lines.get_mut(self.cursor_y).unwrap()
    }

    pub fn lines_count(&self) -> usize {
        self.lines.len()
    }

    pub fn real_cursor_x(&self) -> usize {
        self.cursor_x.min(self.line().len())
    }

    pub fn fix_cursor_x(&mut self) {
        self.cursor_x = self.real_cursor_x()
    }

    pub fn char_at_cursor(&self) -> char {
        let line = self.line();
        line.char_at_cursor(&self.real_cursor_x())
    }
    pub fn char_before_cursor(&self) -> char {
        let line = self.line();
        line.char_before_cursor(&self.real_cursor_x())
    }

    pub fn char_idx_at_cursor(&self) -> usize {
        let line = self.line();
        line.char_idx_at_cursor(&self.real_cursor_x())
    }
    pub fn char_idx_before_cursor(&self) -> usize {
        let line = self.line();
        line.char_idx_before_cursor(&self.real_cursor_x())
    }

    pub fn total_len(&self) -> usize {
        self.lines.iter()
            .map(|l| l.len())
            .sum()
    }

    pub fn move_cursor_y(&mut self, up: bool) {
        if up && self.cursor_y > 0 {
            self.cursor_y -= 1;
        } else if !up && self.cursor_y < self.lines_count() {
            self.cursor_y += 1;
        }
    }
    pub fn snap_cursor_y(&mut self, up: bool) {
        if up {
            self.cursor_y = 0;
            self.cursor_x = 0;
        } else {
            self.cursor_y = self.lines_count();
            self.cursor_x = self.line().len();
        }
    }

    pub fn move_cursor_x(&mut self, left: bool) {
        self.fix_cursor_x();
        let mut cursor_x = self.cursor_x;
        self.line().move_cursor(left, &mut cursor_x);
        self.cursor_x = cursor_x;
    }
    pub fn snap_cursor_x(&mut self, left: bool) {
        self.fix_cursor_x();
        let mut cursor_x = self.cursor_x;
        self.line().snap_cursor(left, &mut cursor_x);
        self.cursor_x = cursor_x;
    }

    pub fn delete(&mut self, left: bool) {
        self.fix_cursor_x();
        let mut cursor_x = self.cursor_x;
        self.line_mut().delete(left, &mut cursor_x);
        self.cursor_x = cursor_x;
    }
    pub fn delete_word(&mut self, left: bool) {
        self.fix_cursor_x();
        let mut cursor_x = self.cursor_x;
        self.line_mut().delete_word(left, &mut cursor_x);
        self.cursor_x = cursor_x;
    }

    pub fn insert_char(&mut self, c: char) {
        self.fix_cursor_x();
        let mut cursor_x = self.cursor_x;
        self.line_mut().insert_char(c, &mut cursor_x);
        self.cursor_x = cursor_x;
    }
    pub fn insert_str(&mut self, str: String) {
        self.fix_cursor_x();
        let mut cursor_x = self.cursor_x;
        self.line_mut().insert_str(str, &mut cursor_x);
        self.cursor_x = cursor_x;
    }
}

pub type ScreenBuilder = dyn Fn(&SidebarState, &GameState, &Camera) -> Screen;

pub fn default_screen_builder() -> impl Fn(&SidebarState, &GameState, &Camera) -> Screen {
    |_,_,_| Screen::default()
}

pub struct SidebarState {
    screen: Box<ScreenBuilder>,
    pub cursor: usize,
    pub editing_text: Option<EditTextSingle>
}
impl Default for SidebarState {
    fn default() -> Self {
        Self { 
            screen: Box::new(default_screen_builder()), 
            cursor: 0, 
            editing_text: None 
        }
    }
}
impl SidebarState {
    pub fn set_screen_builder(&mut self, screen: impl Fn(&SidebarState, &GameState, &Camera) -> Screen + 'static) {
        self.screen = Box::new(screen);
        self.cursor = 0;
    }

    pub fn build_screen(&self, game_state: &GameState, camera: &Camera) -> Screen {
        (self.screen)(self, game_state, camera)
    }

    pub fn select(&mut self, game_state: &mut GameState, screen: &Screen) {
        let selectable = screen.selectable_at(self.cursor);
        (selectable.select_fn)(&selectable.content, game_state, self)
    }

    pub fn move_cursor(&mut self, next: bool, screen: &Screen) {
        if next && self.cursor < screen.num_selectable_components() - 1 {
            self.cursor += 1
        } else if !next && self.cursor > 0 {
            self.cursor -= 1
        }
    }
}

pub type SelectFn = dyn Fn(&String, &mut GameState, &mut SidebarState);

pub struct SelectableSpan {
    pub content: String,
    pub unselected_style: Style,
    pub selected_style: Style,
    pub select_fn: Box<SelectFn>,
}
impl SelectableSpan {
    pub fn new(content: String, unselected_style: Style, selected_style: Style, select: impl Fn(&String, &mut GameState, &mut SidebarState) + 'static) -> Self {
        Self {
            content,
            unselected_style, selected_style,
            select_fn: Box::new(select)
        }
    }
}

pub struct StaticSpan {
    pub content: String,
    pub style: Style
}
impl StaticSpan {
    pub fn new(content: String, style: Style) -> Self {
        Self {
            content,
            style
        }
    }
}

pub enum ScreenComponent {
    Static(StaticSpan),
    Selectable(SelectableSpan),
    Editable(SelectableSpan),
}
impl ScreenComponent {
    pub fn to_span(&self, index: &mut usize, cursor: usize) -> Span<'_> {
        match self {
            Self::Static(span) => Span::styled(&span.content, span.style),
            Self::Selectable(span) => {
                let style = if *index == cursor {
                    span.selected_style
                } else {
                    span.unselected_style
                };
                *index += 1;
                Span::styled(&span.content, style)
            }
            _ => todo!()
        }
    }
}

#[derive(Default)]
pub struct Screen {
    pub title: String,
    pub lines: Vec<Vec<ScreenComponent>>,
}
impl Screen {
    pub fn num_selectable_components(&self) -> usize {
        self.lines.iter()
            .flat_map(|l| l.iter())
            .filter(|c| !matches!(c, ScreenComponent::Static(_)))
            .count()
    }

    pub fn selectable_at(&self, cursor: usize) -> &SelectableSpan {
        self.lines.iter()
            .flat_map(|l| l.iter())
            .filter_map(|c| match c { 
                ScreenComponent::Selectable(comp) => Some(comp),
                ScreenComponent::Editable(comp) => Some(comp),
                _ => None
            })
            .nth(cursor)
            .expect("Cursor out of bounds")
    }

    pub fn to_lines(&self, cursor: usize) -> Lines<'_> {
        let mut i  = 0usize;
        let mut lines = Lines::new();

        for line in &self.lines {
            for comp in line {
                lines.add(comp.to_span(&mut i, cursor))
            }
            lines.next_line();
        }

        lines
    }
}

macro_rules! span {
    ($content:expr) => {
        span!($content, Style::new())
    };
    ($content:expr, $style:expr) => {
        ScreenComponent::Static(StaticSpan::new($content, $style))
    };
    (select $content:expr, $ustyle:expr, $sstyle:expr, $sfn:expr) => {
        ScreenComponent::Selectable(SelectableSpan::new($content, $ustyle, $sstyle, $sfn))
    }
}

pub fn data_back() -> ScreenComponent {
    span!(
        select format!("Back"), 
        Style::new(), Style::new().black().on_white(),
        |_,_,sb| sb.set_screen_builder(data_screen_builder())
    )
}

pub fn globals_screen_builder() -> impl Fn(&SidebarState, &GameState, &Camera) -> Screen {
    |_,_,_| {
        let mut lines = Vec::new();

        lines.push(vec![data_back()]);

        Screen { title: format!("Globals"), lines }
    }
}

pub fn data_screen_builder() -> impl Fn(&SidebarState, &GameState, &Camera) -> Screen {
    |sb, gs, cam| { 
        let mut lines = Vec::new();

        lines.push(vec![ span!(format!("Cursor: ({}, {})", cam.cursor.x, cam.cursor.y)) ]);
        
        let chunk_pos = crate::world::world_to_chunk(&cam.cursor);
        lines.push(vec![ span!(format!("Chunk: ({}, {})", chunk_pos.x, chunk_pos.y)) ]);
        
        let tile = gs.get_tile_type(&cam.cursor);
        lines.push(vec![ span!(format!("Tile: {tile}")) ]);

        lines.push(vec![]);

        lines.push(vec![ 
            span!(select format!("Globals"), Style::new().yellow(), Style::new().white().on_yellow(), |_, _, sb| {
                sb.set_screen_builder(globals_screen_builder());
            })
        ]);

        lines.push(vec![ 
            span!(select format!("DoNothing"), Style::new().red(), Style::new().white().on_red(), |_, _, _| {
                
            })
        ]);

        Screen { title: format!("Data"), lines }
    }
}