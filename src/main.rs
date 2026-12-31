mod browser;
mod sim;
mod ui;

use std::{
    env,
    error::Error,
    fs,
    io::{self, Read},
    path::Path,
    thread,
    time::{Duration, Instant},
};

use browser::FileBrowser;
use crossterm::event::{self, Event, KeyCode, KeyEventKind};
use ratatui::{layout::Rect, DefaultTerminal};
use sim::Simulation;

const DEFAULT_DEMO: &str = include_str!("../examples/column.txt");
const TICK: Duration = Duration::from_millis(25);

fn main() -> Result<(), Box<dyn Error>> {
    let (mut source, mut source_name) = read_source()?;

    // ratatui::init() enables raw mode and the alternate screen.
    let mut terminal = ratatui::init();
    let (terminal_width, terminal_height) = crossterm::terminal::size().unwrap_or((80, 24));
    let fluid_area = ui::fluid_inner_area(Rect::new(0, 0, terminal_width, terminal_height));
    let mut simulation =
        Simulation::from_text(&source, fluid_area.width.max(1), fluid_area.height.max(1));
    let result = run(
        &mut terminal,
        &mut simulation,
        &mut source,
        &mut source_name,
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
                "afluid — ASCII fluid SPH simulation\n\n\
                 Usage:\n\
                   afluid                      Run the built-in column demo\n\
                   afluid FILE                 Load a text file as particles\n\
                   afluid -                    Read particle layout from stdin\n\n\
                 Every non-space character is a fluid particle; # is a fixed wall particle.\n\n\
                 Controls: Space/P pause, N single step, R reset, F/L open file, +/- gravity, [ ] pressure, , . viscosity, Q/Esc quit."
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

fn load_file(
    path: &Path,
    simulation: &mut Simulation,
    source: &mut String,
    source_name: &mut String,
) -> Result<(), String> {
    let text = fs::read_to_string(path)
        .map_err(|error| format!("Cannot read {}: {}", path.display(), error))?;
    *simulation =
        Simulation::from_text(&text, simulation.width().max(1), simulation.height().max(1));
    *source = text;
    *source_name = path.display().to_string();
    Ok(())
}

fn run(
    terminal: &mut DefaultTerminal,
    simulation: &mut Simulation,
    source: &mut String,
    source_name: &mut String,
) -> io::Result<()> {
    let mut paused = false;
    let mut should_quit = false;
    let mut gravity = 1.0_f64;
    let mut pressure = 4.0_f64;
    let mut viscosity = 8.0_f64;
    let mut last_step = Instant::now();
    let mut browser: Option<FileBrowser> = None;

    while !should_quit {
        // Drain queued input so the simulation does not lag behind held keys.
        while event::poll(Duration::ZERO)? {
            if let Event::Key(key) = event::read()? {
                if !matches!(key.kind, KeyEventKind::Press | KeyEventKind::Repeat) {
                    continue;
                }

                if browser.is_some() {
                    let mut load_path = None;
                    let mut close_browser = false;

                    if let Some(browser) = browser.as_mut() {
                        match key.code {
                            KeyCode::Esc
                            | KeyCode::Char('q')
                            | KeyCode::Char('Q')
                            | KeyCode::Char('f')
                            | KeyCode::Char('F')
                            | KeyCode::Char('o')
                            | KeyCode::Char('O') => {
                                close_browser = true;
                            }
                            KeyCode::Up | KeyCode::Char('k') | KeyCode::Char('K') => {
                                browser.select_previous()
                            }
                            KeyCode::Down | KeyCode::Char('j') | KeyCode::Char('J') => {
                                browser.select_next()
                            }
                            KeyCode::PageUp => browser.page_up(10),
                            KeyCode::PageDown => browser.page_down(10),
                            KeyCode::Home | KeyCode::Char('g') => browser.select_first(),
                            KeyCode::End | KeyCode::Char('G') => browser.select_last(),
                            KeyCode::Enter
                            | KeyCode::Right
                            | KeyCode::Char('l')
                            | KeyCode::Char('L')
                            | KeyCode::Char(' ') => {
                                load_path = browser.activate();
                            }
                            KeyCode::Backspace
                            | KeyCode::Left
                            | KeyCode::Char('h')
                            | KeyCode::Char('H') => {
                                browser.go_up();
                            }
                            _ => {}
                        }
                    }

                    if close_browser {
                        browser = None;
                    } else if let Some(path) = load_path {
                        match load_file(&path, simulation, source, source_name) {
                            Ok(()) => {
                                browser = None;
                                last_step = Instant::now();
                            }
                            Err(error) => {
                                if let Some(browser) = browser.as_mut() {
                                    browser.set_error(error);
                                }
                            }
                        }
                    }
                    continue;
                }

                match key.code {
                    KeyCode::Esc | KeyCode::Char('q') | KeyCode::Char('Q') => {
                        should_quit = true;
                    }
                    KeyCode::Char('f')
                    | KeyCode::Char('F')
                    | KeyCode::Char('l')
                    | KeyCode::Char('L')
                    | KeyCode::Char('o')
                    | KeyCode::Char('O') => {
                        browser = Some(FileBrowser::new());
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
                            source.as_str(),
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

        if browser.is_none() && !paused && last_step.elapsed() >= TICK {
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
            if let Some(browser) = browser.as_ref() {
                ui::draw_file_browser(frame, browser);
            }
        })?;

        thread::sleep(Duration::from_millis(5));
    }

    Ok(())
}
