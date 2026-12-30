use ratatui::{
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, BorderType, Paragraph, Wrap},
    Frame,
};

use crate::sim::Simulation;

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
            "  ASCII FLUID  ",
            Style::default()
                .fg(Color::Black)
                .bg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            "  SPH PARTICLE SIMULATOR",
            Style::default().fg(Color::White).add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            if paused { "   [PAUSED]" } else { "   [RUNNING]" },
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
                            .fg(Color::LightYellow)
                            .add_modifier(Modifier::BOLD)
                    } else if cell.intensity >= 12 {
                        Style::default().fg(Color::White)
                    } else if cell.intensity >= 5 {
                        Style::default().fg(Color::LightCyan)
                    } else if cell.intensity > 0 {
                        Style::default().fg(Color::Cyan)
                    } else {
                        Style::default().fg(Color::Reset)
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
            Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD),
        )),
        Line::from(format!("  total     {:>7}", stats.particles)),
        Line::from(format!("  fluid     {:>7}", stats.particles.saturating_sub(stats.walls))),
        Line::from(format!("  walls     {:>7}", stats.walls)),
        Line::from(""),
        Line::from(Span::styled(
            "FORCES",
            Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD),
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
            Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD),
        )),
        Line::from(vec![Span::styled(" SPACE ", key_style()), Span::raw(" pause / run")]),
        Line::from(vec![Span::styled("   N   ", key_style()), Span::raw(" one step")]),
        Line::from(vec![Span::styled("   R   ", key_style()), Span::raw(" reset")]),
        Line::from(vec![Span::styled("  +/-  ", key_style()), Span::raw(" gravity")]),
        Line::from(vec![Span::styled("  [ ]  ", key_style()), Span::raw(" pressure")]),
        Line::from(vec![Span::styled("  , .  ", key_style()), Span::raw(" viscosity")]),
        Line::from(vec![Span::styled("   Q   ", key_style()), Span::raw(" quit")]),
        Line::from(""),
        Line::from(Span::styled(
            "# = FIXED WALL",
            Style::default().fg(Color::LightYellow).add_modifier(Modifier::BOLD),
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
        Span::styled(" SPH ", Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
        Span::raw("  Density → pressure + viscosity → integrate velocity/position"),
        Span::styled("   |   # particles never move", Style::default().fg(Color::Yellow)),
    ]))
    .alignment(Alignment::Left);
    frame.render_widget(footer, layout.footer);

    // A one-cell border around the complete body keeps the dashboard visually tidy.
    let _ = layout.body;
}

fn key_style() -> Style {
    Style::default()
        .fg(Color::Black)
        .bg(Color::LightCyan)
        .add_modifier(Modifier::BOLD)
}
