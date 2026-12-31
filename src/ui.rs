use ratatui::{
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Clear, Paragraph, Wrap},
    Frame,
};

use crate::{browser::FileBrowser, sim::Simulation};

struct Areas {
    header: Rect,
    body: Rect,
    footer: Rect,
    fluid: Rect,
    side: Rect,
}

fn areas(area: Rect) -> Areas {
    let vertical = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Min(5),
            Constraint::Length(2),
        ])
        .split(area);

    let columns = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(76), Constraint::Percentage(24)])
        .split(vertical[1]);

    Areas {
        header: vertical[0],
        body: vertical[1],
        footer: vertical[2],
        fluid: columns[0],
        side: columns[1],
    }
}

pub fn fluid_inner_area(area: Rect) -> Rect {
    let main = areas(area).fluid;
    Rect::new(
        main.x.saturating_add(1),
        main.y.saturating_add(1),
        main.width.saturating_sub(2),
        main.height.saturating_sub(2),
    )
}

pub fn draw(
    frame: &mut Frame,
    simulation: &Simulation,
    paused: bool,
    gravity: f64,
    pressure: f64,
    viscosity: f64,
    source_name: &str,
) {
    let layout = areas(frame.area());

    let header = Paragraph::new(Line::from(vec![
        Span::styled(
            "  afluid  ",
            Style::default()
                .fg(Color::Black)
                .bg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            "  SPH PARTICLE SIMULATOR",
            Style::default()
                .fg(Color::White)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            if paused {
                "   [PAUSED]"
            } else {
                "   [RUNNING]"
            },
            Style::default().fg(if paused { Color::Yellow } else { Color::Green }),
        ),
    ]))
    .block(
        Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(Style::default().fg(Color::DarkGray)),
    );
    frame.render_widget(header, layout.header);

    let fluid_block = Block::default()
        .title(format!(" LIQUID / {} ", source_name))
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(Color::Cyan));
    let fluid_inner = Rect::new(
        layout.fluid.x.saturating_add(1),
        layout.fluid.y.saturating_add(1),
        layout.fluid.width.saturating_sub(2),
        layout.fluid.height.saturating_sub(2),
    );
    frame.render_widget(fluid_block, layout.fluid);

    let grid = simulation.render_grid(fluid_inner.width, fluid_inner.height);
    let lines: Vec<Line<'static>> = grid
        .into_iter()
        .map(|row| {
            let spans: Vec<Span<'static>> = row
                .into_iter()
                .map(|cell| {
                    let style = if cell.wall {
                        Style::default()
                            .fg(Color::Yellow)
                            .add_modifier(Modifier::BOLD)
                    } else {
                        Style::default().fg(Color::Cyan)
                    };
                    Span::styled(cell.symbol.to_string(), style)
                })
                .collect();
            Line::from(spans)
        })
        .collect();
    frame.render_widget(Paragraph::new(lines), fluid_inner);

    let stats = simulation.stats();
    let status_lines = vec![
        Line::from(Span::styled(
            "PARTICLES",
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        )),
        Line::from(format!("  total     {:>7}", stats.particles)),
        Line::from(format!(
            "  fluid     {:>7}",
            stats.particles.saturating_sub(stats.walls)
        )),
        Line::from(format!("  walls     {:>7}", stats.walls)),
        Line::from(""),
        Line::from(Span::styled(
            "FORCES",
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        )),
        Line::from(format!("  gravity   {:>7.2}", gravity)),
        Line::from(format!("  pressure  {:>7.2}", pressure)),
        Line::from(format!("  viscosity {:>7.2}", viscosity)),
        Line::from(""),
        Line::from(format!("  avg rho   {:>7.2}", stats.average_density)),
        Line::from(format!("  max speed {:>7.2}", stats.max_speed)),
        Line::from(""),
        Line::from(Span::styled(
            "CONTROLS",
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        )),
        Line::from(vec![
            Span::styled(" SPACE ", key_style()),
            Span::raw(" pause / run"),
        ]),
        Line::from(vec![
            Span::styled("   N   ", key_style()),
            Span::raw(" one step"),
        ]),
        Line::from(vec![
            Span::styled("   R   ", key_style()),
            Span::raw(" reset"),
        ]),
        Line::from(vec![
            Span::styled("  F/L  ", key_style()),
            Span::raw(" open file"),
        ]),
        Line::from(vec![
            Span::styled("  +/-  ", key_style()),
            Span::raw(" gravity"),
        ]),
        Line::from(vec![
            Span::styled("  [ ]  ", key_style()),
            Span::raw(" pressure"),
        ]),
        Line::from(vec![
            Span::styled("  , .  ", key_style()),
            Span::raw(" viscosity"),
        ]),
        Line::from(vec![
            Span::styled("   Q   ", key_style()),
            Span::raw(" quit"),
        ]),
        Line::from(""),
        Line::from(Span::styled(
            "# = FIXED WALL",
            Style::default()
                .fg(Color::Yellow)
                .add_modifier(Modifier::BOLD),
        )),
    ];

    let side = Paragraph::new(status_lines)
        .block(
            Block::default()
                .title(" SYSTEM ")
                .borders(Borders::ALL)
                .border_type(BorderType::Rounded)
                .border_style(Style::default().fg(Color::DarkGray)),
        )
        .wrap(Wrap { trim: false });
    frame.render_widget(side, layout.side);

    let footer = Paragraph::new(Line::from(vec![
        Span::styled(
            " SPH ",
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw("  Density → pressure + viscosity → integrate velocity/position"),
        Span::styled(
            "   |   # particles never move",
            Style::default().fg(Color::Yellow),
        ),
    ]))
    .alignment(Alignment::Left);
    frame.render_widget(footer, layout.footer);

    // A one-cell border around the complete body keeps the dashboard visually tidy.
    let _ = layout.body;
}

pub fn draw_file_browser(frame: &mut Frame, browser: &FileBrowser) {
    let area = frame.area();
    let vertical = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Percentage(12),
            Constraint::Percentage(76),
            Constraint::Percentage(12),
        ])
        .split(area);
    let horizontal = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage(10),
            Constraint::Percentage(80),
            Constraint::Percentage(10),
        ])
        .split(vertical[1]);
    let popup = horizontal[1];

    frame.render_widget(Clear, popup);
    let block = Block::default()
        .title(" OPEN TEXT FILE ")
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(Color::Cyan));
    let inner = Rect::new(
        popup.x.saturating_add(1),
        popup.y.saturating_add(1),
        popup.width.saturating_sub(2),
        popup.height.saturating_sub(2),
    );
    frame.render_widget(block, popup);
    if inner.width == 0 || inner.height == 0 {
        return;
    }

    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Min(1),
            Constraint::Length(3),
        ])
        .split(inner);

    let path_line = Line::from(vec![
        Span::styled(
            " Path: ",
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw(browser.current_dir().display().to_string()),
    ]);
    frame.render_widget(Paragraph::new(path_line), rows[0]);

    let separator = "─".repeat(rows[1].width as usize);
    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(
            separator,
            Style::default().fg(Color::DarkGray),
        ))),
        rows[1],
    );

    let entries = browser.entries();
    let list_height = rows[2].height as usize;
    let mut lines = Vec::new();
    if entries.is_empty() {
        lines.push(Line::from(Span::styled(
            " (empty directory)",
            Style::default().fg(Color::DarkGray),
        )));
    } else {
        let selected = browser.selected().min(entries.len() - 1);
        let start = if list_height > 0 && selected >= list_height {
            selected + 1 - list_height
        } else {
            0
        };
        let end = (start + list_height.max(1)).min(entries.len());
        for (index, entry) in entries
            .iter()
            .enumerate()
            .skip(start)
            .take(end.saturating_sub(start))
        {
            let marker = if index == selected { " › " } else { "   " };
            let label = if entry.name == ".." {
                "../".to_string()
            } else if entry.is_dir {
                format!("{}/", entry.name)
            } else {
                entry.name.clone()
            };
            let style = if index == selected {
                Style::default()
                    .fg(Color::Black)
                    .bg(Color::LightCyan)
                    .add_modifier(Modifier::BOLD)
            } else if entry.is_dir {
                Style::default().fg(Color::Cyan)
            } else {
                Style::default().fg(Color::White)
            };
            lines.push(Line::from(Span::styled(
                format!("{}{}", marker, label),
                style,
            )));
        }
    }
    frame.render_widget(Paragraph::new(lines), rows[2]);

    let footer = vec![
        Line::from(Span::styled(
            " ↑/↓ or j/k move   PgUp/PgDn page   Home/End first/last",
            Style::default().fg(Color::DarkGray),
        )),
        Line::from(Span::styled(
            " Enter/→ open or load file   Backspace/← parent   Esc cancel",
            Style::default().fg(Color::DarkGray),
        )),
        if let Some(error) = browser.error() {
            Line::from(Span::styled(
                format!(" ! {}", error),
                Style::default()
                    .fg(Color::LightRed)
                    .add_modifier(Modifier::BOLD),
            ))
        } else {
            Line::from(Span::styled(
                " Every non-whitespace character becomes a particle; # is a fixed wall.",
                Style::default().fg(Color::DarkGray),
            ))
        },
    ];
    frame.render_widget(Paragraph::new(footer), rows[3]);
}

fn key_style() -> Style {
    Style::default()
        .fg(Color::Black)
        .bg(Color::LightCyan)
        .add_modifier(Modifier::BOLD)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::browser::FileBrowser;
    use ratatui::{backend::TestBackend, Terminal};

    #[test]
    fn file_browser_draws_title_and_entries() {
        let mut terminal = Terminal::new(TestBackend::new(80, 24)).unwrap();
        let browser = FileBrowser::new();
        terminal
            .draw(|frame| draw_file_browser(frame, &browser))
            .unwrap();
        let content: String = terminal
            .backend()
            .buffer()
            .content
            .iter()
            .map(|cell| cell.symbol())
            .collect();
        assert!(content.contains("OPEN TEXT FILE"));
        assert!(content.contains("Path:"));
        assert!(content.contains("../"));
    }
}
