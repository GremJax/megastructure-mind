use std::borrow::Cow;

use ratatui::{style::{Color, Style}, text::{Line, Span, Text}, widgets::ScrollbarState};

use crate::{error::Error, gamestate::GameState, screens, terminal::Camera};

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

pub trait ScreenBuilder {
    fn build(&self, gs: &GameState, sb: &SidebarState, cam: &Camera) -> Result<Screen, Error>;
}

pub struct SidebarState {
    pub screen: Vec<Box<dyn ScreenBuilder>>,
    pub cursor: usize,
    pub scroll: ScrollbarState,
}
impl Default for SidebarState {
    fn default() -> Self {
        Self { 
            screen: vec![], 
            cursor: 0, 
            scroll: Default::default(),
        }
    }
}
impl SidebarState {
    pub fn set_screen_builder(&mut self, screen: Box<dyn ScreenBuilder>) {
        self.cursor = 0;
        self.screen.push(screen);
        self.scroll.first();
    }

    pub fn build_screen(&self, game_state: &GameState, camera: &Camera) -> Result<Screen, Error> {
        let Some(builder) = self.screen.last() else {
            return screens::data().build(game_state, self, camera)
        };
        builder.build(game_state, self, camera)
    }

    pub fn select(&mut self, game_state: &mut GameState, screen: &Screen) -> Result<(), Error> {
        let selectable = screen.selectable_at(self.cursor);
        (selectable.select_fn)(&selectable.content, game_state, self)
    }

    pub fn move_cursor(&mut self, next: bool, screen: &Screen) {
        if next && self.cursor < screen.num_selectable_components() - 1 {
            self.cursor += 1;
            crate::audio::play_sfx("select1.wav");
        } else if !next && self.cursor > 0 {
            self.cursor -= 1;
            crate::audio::play_sfx("select1.wav");
        }
    }
}

pub type SelectFn = dyn Fn(&String, &mut GameState, &mut SidebarState) -> Result<(), Error>;

pub struct SelectableSpan {
    pub content: String,
    pub unselected_style: Style,
    pub selected_style: Style,
    pub select_fn: Box<SelectFn>,
}
impl SelectableSpan {
    pub fn new(content: String, unselected_style: Style, selected_style: Style, select_fn: Box<SelectFn>) -> Self {
        Self {
            content, unselected_style, selected_style, select_fn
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
impl<'a> From<Span<'a>> for ScreenComponent {
    fn from(value: Span<'a>) -> Self {
        Self::Static(StaticSpan::new(value.to_string(), value.style))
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