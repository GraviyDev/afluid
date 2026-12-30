mod sim;
mod ui;

use std::{
    env,
    error::Error,
    fs,
    io::{self, Read},
    thread,
    time::{Duration, Instant},
};

use crossterm::event::{self, Event, KeyCode, KeyEventKind};
use ratatui::DefaultTerminal;
use sim::Simulation;

const DEFAULT_DEMO: &str = include_str!("../examples/column.txt");
const TICK: Duration = Duration::from_millis(25);

fn main() -> Result<(), Box<dyn Error>> {
    let (source, source_name) = read_source()?;

    // ratatui::init() enables raw mode and the alternate screen.
    let mut terminal = ratatui::init();
    let mut simulation = Simulation::from_text(&source, 80, 24);
    let result = run(
        &mut terminal,
        &mut simulation,
        &source,
        &source_name,
    );
    // Always restore the user's terminal, including when the event loop returns an error.
    ratatui::restore();
    result?;
    Ok(())
}

fn read_source() -> io::Result<(String, String)> {
    let argument = env::args().nth(1);

    match argument.as_deref() {
        None | Some("--demo") => Ok((DEFAULT_DEMO.to_owned(), "examples/column.txt".into())),
        Some("-h") | Some("--help") => {
            println!(
                "ASCII Fluid — SPH liquid simulation\n\n\
                 Usage:\n\
                   cargo run --release                  Run the built-in column demo\n\
                   cargo run --release -- FILE           Load a text file as particles\n\
                   cargo run --release -- -              Read particle layout from stdin\n\n\
                 Every non-space character is a fluid particle; # is a fixed wall particle.\n\n\
                 Controls: Space pause/resume, N single step, R reset, +/- gravity, Q quit."
            );
            std::process::exit(0);
        }
        Some("-") => {
            let mut input = String::new();
            io::stdin().read_to_string(&mut input)?;
            Ok((input, "stdin".into()))
        }
        Some(path) => Ok((fs::read_to_string(path)?, path.to_owned())),
    }
}

fn run(
    terminal: &mut DefaultTerminal,
    simulation: &mut Simulation,
    source: &str,
    source_name: &str,
) -> io::Result<()> {
    let mut paused = false;
    let mut should_quit = false;
    let mut gravity = 1.0_f64;
    let mut pressure = 4.0_f64;
    let mut viscosity = 8.0_f64;
    let mut last_step = Instant::now();

    while !should_quit {
        // Drain queued input so the simulation does not lag behind held keys.
        while event::poll(Duration::ZERO)? {
            if let Event::Key(key) = event::read()? {
                if !matches!(key.kind, KeyEventKind::Press | KeyEventKind::Repeat) {
                    continue;
                }

                match key.code {
                    KeyCode::Esc | KeyCode::Char('q') | KeyCode::Char('Q') => {
                        should_quit = true;
                    }
                    KeyCode::Char(' ') | KeyCode::Char('p') | KeyCode::Char('P') => {
                        paused = !paused;
                        last_step = Instant::now();
                    }
                    KeyCode::Char('n') | KeyCode::Char('N') if paused => {
                        simulation.step(gravity, pressure, viscosity);
                    }
                    KeyCode::Char('r') | KeyCode::Char('R') => {
                        *simulation = Simulation::from_text(
                            source,
                            simulation.width().max(1),
                            simulation.height().max(1),
                        );
                        last_step = Instant::now();
                    }
                    KeyCode::Char('+') | KeyCode::Char('=') => {
                        gravity = (gravity + 0.25).min(8.0);
                    }
                    KeyCode::Char('-') | KeyCode::Char('_') => {
                        gravity = (gravity - 0.25).max(0.0);
                    }
                    KeyCode::Char('[') => {
                        pressure = (pressure - 0.5).max(0.0);
                    }
                    KeyCode::Char(']') => {
                        pressure = (pressure + 0.5).min(16.0);
                    }
                    KeyCode::Char(',') => {
                        viscosity = (viscosity - 0.5).max(0.0);
                    }
                    KeyCode::Char('.') => {
                        viscosity = (viscosity + 0.5).min(24.0);
                    }
                    _ => {}
                }
            }
        }

        if !paused && last_step.elapsed() >= TICK {
            simulation.step(gravity, pressure, viscosity);
            last_step = Instant::now();
        }

        terminal.draw(|frame| {
            let fluid_area = ui::fluid_inner_area(frame.area());
            simulation.resize(fluid_area.width.max(1), fluid_area.height.max(1));
            ui::draw(
                frame,
                simulation,
                paused,
                gravity,
                pressure,
                viscosity,
                source_name,
            );
        })?;

        thread::sleep(Duration::from_millis(5));
    }

    Ok(())
}
