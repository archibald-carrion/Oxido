//! Punto de entrada: argumentos de línea de comandos, preparación de la
//! terminal y bucle principal.

use anyhow::Result;
use clap::{Parser, Subcommand};
use oxido::app::{App, PRESETS, Tab, sweep_csv};
use oxido::{snapshot, ui};
use ratatui::DefaultTerminal;
use ratatui::crossterm::event::{self, DisableMouseCapture, EnableMouseCapture, Event, KeyEventKind};
use ratatui::crossterm::execute;
use ratatui::layout::Rect;
use std::io::stdout;
use std::path::PathBuf;
use std::time::Duration;

/// óxido: túnel cuántico a través del óxido de una celda de memoria flash.
#[derive(Parser)]
#[command(version, about)]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
    /// Vista inicial.
    #[arg(long, global = true, value_enum)]
    tab: Option<Tab>,
    /// Preset inicial (1–4).
    #[arg(long, global = true, value_parser = clap::value_parser!(u8).range(1..=4))]
    preset: Option<u8>,
    /// Grosor del óxido L (nm).
    #[arg(long, global = true)]
    thickness: Option<f64>,
    /// Energía del electrón E (eV).
    #[arg(long, global = true)]
    energy: Option<f64>,
    /// Altura de la barrera V₀ (eV).
    #[arg(long, global = true)]
    barrier: Option<f64>,
    /// Masa efectiva m*/mₑ.
    #[arg(long, global = true)]
    mass: Option<f64>,
}

#[derive(Subcommand)]
enum Command {
    /// Imprime el barrido T(L) en CSV (y opcionalmente lo guarda).
    Sweep {
        #[arg(long)]
        csv: Option<PathBuf>,
    },
    /// Dibuja una vista sin terminal y la guarda como .svg o .txt.
    Snapshot {
        #[arg(long, default_value_t = 140)]
        width: u16,
        #[arg(long, default_value_t = 42)]
        height: u16,
        #[arg(long)]
        out: PathBuf,
        /// Pasos de Crank–Nicolson antes de dibujar (vista paquete).
        #[arg(long, default_value_t = 0)]
        steps: usize,
        /// Escala logarítmica en la vista paquete.
        #[arg(long)]
        log: bool,
        /// Vista celda: fija como referencia la curva con este grosor (nm).
        #[arg(long)]
        pin: Option<f64>,
    },
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    let mut app = build_app(&cli);
    match cli.command {
        None => run_tui(&mut app),
        Some(Command::Sweep { csv }) => {
            let text = sweep_csv(&app.params);
            match csv {
                Some(path) => std::fs::write(&path, &text)?,
                None => print!("{text}"),
            }
            Ok(())
        }
        Some(Command::Snapshot { width, height, out, steps, log, pin }) => {
            app.sim.advance(steps);
            app.log_scale = log;
            app.pinned = pin.map(|l| app.params.with_thickness(l));
            snapshot::save(&mut app, width, height, &out)?;
            println!("Guardado {}", out.display());
            Ok(())
        }
    }
}

/// Aplica vista, preset y parámetros pedidos en la línea de comandos.
fn build_app(cli: &Cli) -> App {
    let mut app = App::new(cli.tab.unwrap_or(Tab::Cells));
    if let Some(n) = cli.preset {
        app.apply_preset(n as usize - 1);
    }
    let mut p = app.params;
    p.thickness_nm = cli.thickness.unwrap_or(p.thickness_nm);
    p.energy_ev = cli.energy.unwrap_or(p.energy_ev);
    p.v0_ev = cli.barrier.unwrap_or(p.v0_ev);
    p.m_ratio = cli.mass.unwrap_or(p.m_ratio);
    if p != PRESETS[app.preset_index].params {
        app.set_params(p);
    }
    app
}

/// Prepara la terminal (pantalla alternativa, modo crudo, ratón), ejecuta el
/// bucle y la restaura siempre, también si hay pánico.
fn run_tui(app: &mut App) -> Result<()> {
    // Este gancho se ejecuta después del que instala ratatui::init (que restaura
    // la pantalla): así también se desactiva la captura del ratón al entrar en pánico.
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let _ = execute!(stdout(), DisableMouseCapture);
        previous(info);
    }));
    let mut terminal = ratatui::init();
    let result = execute!(stdout(), EnableMouseCapture)
        .map_err(anyhow::Error::from)
        .and_then(|()| run(&mut terminal, app));
    let _ = execute!(stdout(), DisableMouseCapture);
    ratatui::restore();
    result
}

/// Bucle principal: dibujar → esperar eventos (16 ms, ~60 fps) → avanzar.
fn run(terminal: &mut DefaultTerminal, app: &mut App) -> Result<()> {
    while !app.should_quit {
        let size = terminal.size()?;
        app.screen = Rect::new(0, 0, size.width, size.height);
        terminal.draw(|f| ui::draw(f, app))?;
        if event::poll(Duration::from_millis(16))? {
            match event::read()? {
                Event::Key(key) if key.kind == KeyEventKind::Press => app.on_key(key),
                Event::Mouse(mouse) => app.on_mouse(mouse),
                _ => {}
            }
        }
        app.tick();
    }
    Ok(())
}
