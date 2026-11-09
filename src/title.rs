use crossterm::event::{self, Event, KeyCode, KeyEventKind};
use ratatui::{prelude::*, widgets::Paragraph};

use crate::terminal;

const ANTIBODY: &str = r#"      __      _____  ___  ___________  __     _______     ______    ________  ___  ___  
     /""\    (\"   \|"  \("     _   ")|" \   |   _  "\   /    " \  |"      "\|"  \/"  | 
    /    \   |.\\   \    |)__/  \\__/ ||  |  (. |_)  :) // ____  \ (.  ___  :)\   \  /  
   /' /\  \  |: \.   \\  |   \\_ /    |:  |  |:     \/ /  /    ) :)|: \   ) || \\  \/   
  //  __'  \ |.  \    \. |   |.  |    |.  |  (|  _  \\(: (____/ // (| (___\ || /   /    
 /   /  \\  \|    \    \ |   \:  |    /\  |\ |: |_)  :)\        /  |:       :)/   /     
(___/    \___)\___|\____\)    \__|   (__\_|_)(_______/  \"_____/   (________/|___/      "#;

const MIND: &str = r#"::::    ::::  ::::::::::: ::::    ::: :::::::::  
+:+:+: :+:+:+     :+:     :+:+:   :+: :+:    :+: 
+:+ +:+:+ +:+     +:+     :+:+:+  +:+ +:+    +:+ 
+#+  +:+  +#+     +#+     +#+ +:+ +#+ +#+    +:+ 
+#+       +#+     +#+     +#+  +#+#+# +#+    +#+ 
#+#       #+#     #+#     #+#   #+#+# #+#    #+# 
###       ### ########### ###    #### #########"#;

const GLITCH: &[char] = &['#', '%', '&', '@', '$', '0', '1', '/', '\\', '*'];
const PROMPT: &str = "press any key to start";

const REVEAL_SPEED: usize = 2;  // columns per frame
const MIND_DELAY: usize = 15;   // frames after ANTIBODY starts
const PROMPT_DELAY: usize = 90; // frame when the prompt starts typing

fn hash(a: usize, b: usize, c: usize) -> usize {
    (a.wrapping_mul(73856093) ^ b.wrapping_mul(19349663) ^ c.wrapping_mul(83492791)) >> 3
}

const COLOR_A: (u8, u8, u8) = (0, 220, 255);  // cyan
const COLOR_B: (u8, u8, u8) = (255, 60, 200); // magenta

fn lerp(a: u8, b: u8, t: f32) -> u8 {
    (a as f32 + (b as f32 - a as f32) * t).round() as u8
}

fn lerp_color(a: (u8, u8, u8), b: (u8, u8, u8), t: f32) -> Color {
    Color::Rgb(lerp(a.0, b.0, t), lerp(a.1, b.1, t), lerp(a.2, b.2, t))
}

fn shimmer(col: usize, i: usize, offset: f32) -> Color {
    let t = ((col as f32 * 0.12 - i as f32 * 0.15 + offset).sin() + 1.0) / 2.0;
    lerp_color(COLOR_A, COLOR_B, t)
}

fn art_lines(art: &str, i: usize, reveal: usize, rtl: bool, offset: f32) -> Vec<Line<'static>> {
    let rows: Vec<Vec<char>> = art.lines().map(|l| l.chars().collect()).collect();
    let width = rows.iter().map(|r| r.len()).max().unwrap_or(0);

    rows.iter()
        .enumerate()
        .map(|(row, chars)| {
            let spans: Vec<Span> = (0..width)
                .map(|x| {
                    let ch = chars.get(x).copied().unwrap_or(' ');
                    // distance from the leading edge (negative = not yet reached)
                    let d = if rtl {
                        reveal as isize - (width - 1 - x) as isize
                    } else {
                        reveal as isize - x as isize
                    };

                    if ch == ' ' || d < 0 {
                        Span::raw(" ")
                    } else if d < 4 {
                        // leading edge: scrambled characters, flickering each frame
                        let g = GLITCH[hash(row, x, i) % GLITCH.len()];
                        Span::styled(g.to_string(), Style::new().fg(Color::White).bold())
                    } else {
                        Span::styled(ch.to_string(), Style::new().fg(shimmer(x, i, offset)))
                    }
                })
                .collect();
            Line::from(spans)
        })
        .collect()
}

fn render_title(frame: &mut Frame, i: usize) {
    let area = frame.area();

    let top = art_lines(ANTIBODY, i, i * REVEAL_SPEED, false, 0.0);
    let bottom = art_lines(
        MIND, i,
        i.saturating_sub(MIND_DELAY) * REVEAL_SPEED,
        true,
        1.5, // phase offset so the two words shimmer slightly out of sync
    );

    // typewriter prompt, then blink
    let typed = (i.saturating_sub(PROMPT_DELAY) / 2).min(PROMPT.len());
    let done = typed == PROMPT.len();
    let blink_on = !done || (i / 15) % 2 == 0;
    let prompt = if i >= PROMPT_DELAY && blink_on {
        let cursor = if done { "" } else { "|" };
        format!("{}{}", &PROMPT[..typed], cursor)
    } else {
        String::new()
    };

    // vertical layout, centered
    let [_, a, _, b, _, c, _] = Layout::vertical([
        Constraint::Fill(1),
        Constraint::Length(top.len() as u16),
        Constraint::Length(1),
        Constraint::Length(bottom.len() as u16),
        Constraint::Length(2),
        Constraint::Length(1),
        Constraint::Fill(1),
    ])
    .areas(area);

    frame.render_widget(Paragraph::new(top).alignment(Alignment::Center), a);
    frame.render_widget(Paragraph::new(bottom).alignment(Alignment::Center), b);
    frame.render_widget(
        Paragraph::new(prompt)
            .style(Style::new().add_modifier(Modifier::DIM))
            .alignment(Alignment::Center),
        c,
    );
}

pub fn title(terminal: &mut terminal::TerminalInst) -> std::io::Result<bool> {
    let mut i: usize = 0;
    let quit = loop {
        terminal.draw(|frame| render_title(frame, i))?;
        i = i.saturating_add(1);

        // waits up to one frame for input, replacing thread::sleep
        if event::poll(terminal::FRAME_RATE)? {
            if let Event::Key(k) = event::read()? {
                if k.kind == KeyEventKind::Press {
                    break k.code == KeyCode::Esc;
                }
            }
        }
    };
    Ok(quit)
}