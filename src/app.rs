//! Estado de la aplicación, presets y manejo del teclado y del ratón.

use crate::physics::Params;
use crate::physics::barrier::{log10_transmission, log10_transmission_wkb};
use crate::physics::wavepacket::{SimConfig, Simulation};
use crate::ui;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseEvent, MouseEventKind};
use ratatui::layout::{Position, Rect};

/// Vistas de la aplicación.
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum Tab {
    Cells,
    Packet,
}

impl Tab {
    pub const ALL: [Tab; 2] = [Tab::Cells, Tab::Packet];

    pub fn index(self) -> usize {
        self as usize
    }
}

/// Un preset con nombre (en español, se muestra en la barra de estado).
pub struct Preset {
    pub name: &'static str,
    pub params: Params,
}

const fn preset(name: &'static str, l: f64, v0: f64, e: f64) -> Preset {
    Preset { name, params: Params { thickness_nm: l, v0_ev: v0, energy_ev: e, m_ratio: 0.42 } }
}

pub const PRESETS: [Preset; 4] = [
    preset("Celda flash real", 8.0, 3.15, 0.10),
    preset("Óxido ultradelgado", 1.0, 3.15, 0.10),
    preset("Demo visible", 0.5, 1.0, 0.5),
    preset("Por encima de la barrera", 8.0, 3.15, 4.0),
];
/// Preset que se aplica la primera vez que se entra a la vista del paquete.
pub const DEMO_PRESET: usize = 2;
/// Ciclo de masas efectivas (tecla m).
pub const MASS_CYCLE: [f64; 4] = [0.42, 0.50, 1.00, 0.26];

/// Rangos permitidos: (mínimo, máximo, paso normal, paso fino con Shift).
pub const THICKNESS: (f64, f64, f64, f64) = (0.2, 10.0, 0.1, 0.01);
pub const BARRIER: (f64, f64, f64, f64) = (0.5, 5.0, 0.05, 0.01);
pub const ENERGY: (f64, f64, f64, f64) = (0.01, 6.0, 0.01, 0.001);
pub const MASS: (f64, f64) = (0.1, 1.0);

/// Barrido T(L) en CSV (columnas L_nm,T,log10_T,log10_T_wkb), 500 muestras en
/// [0.2, 10] nm. Lo usa el subcomando `oxido sweep` para graficar en el informe.
pub fn sweep_csv(p: &Params) -> String {
    const SAMPLES: usize = 500;
    let (lo, hi) = (THICKNESS.0, THICKNESS.1);
    let mut out = String::from("L_nm,T,log10_T,log10_T_wkb\n");
    for i in 0..SAMPLES {
        let q = p.with_thickness(lo + (hi - lo) * i as f64 / (SAMPLES - 1) as f64);
        let (lg, wkb) = (log10_transmission(&q), log10_transmission_wkb(&q));
        out += &format!("{:.4},{:.6e},{lg:.6},{wkb:.6}\n", q.thickness_nm, 10f64.powf(lg));
    }
    out
}

pub struct App {
    pub params: Params,
    pub tab: Tab,
    /// Vista del paquete: escala logarítmica de |ψ|².
    pub log_scale: bool,
    /// Vista del paquete: animación en marcha.
    pub running: bool,
    pub show_help: bool,
    pub preset_index: usize,
    pub steps_per_frame: usize,
    pub sim: Simulation,
    /// Vista de la celda: curva de referencia fijada con la tecla f.
    pub pinned: Option<Params>,
    pub should_quit: bool,
    /// Área total de la pantalla (para ubicar los clics del ratón).
    pub screen: Rect,
    packet_visited: bool,
}

impl App {
    /// Crea la aplicación en la vista indicada con el preset "Celda flash real"
    /// (o "Demo visible" si se empieza en la vista del paquete).
    pub fn new(tab: Tab) -> Self {
        let params = Params::default();
        let mut app = Self {
            params,
            tab: Tab::Cells,
            log_scale: false,
            running: true,
            show_help: false,
            preset_index: 0,
            steps_per_frame: 25,
            sim: Simulation::new(SimConfig::new(params)),
            pinned: None,
            should_quit: false,
            screen: Rect::default(),
            packet_visited: false,
        };
        app.set_tab(tab);
        app
    }

    /// Cambia de vista; la primera visita al paquete aplica "Demo visible".
    pub fn set_tab(&mut self, tab: Tab) {
        self.tab = tab;
        if tab == Tab::Packet && !self.packet_visited {
            self.packet_visited = true;
            self.apply_preset(DEMO_PRESET);
        }
    }

    pub fn apply_preset(&mut self, index: usize) {
        self.preset_index = index % PRESETS.len();
        self.set_params(PRESETS[self.preset_index].params);
    }

    /// Fija parámetros (recortados a su rango) y reinicia la simulación.
    pub fn set_params(&mut self, p: Params) {
        self.params = Params {
            thickness_nm: round6(p.thickness_nm.clamp(THICKNESS.0, THICKNESS.1)),
            v0_ev: round6(p.v0_ev.clamp(BARRIER.0, BARRIER.1)),
            energy_ev: round6(p.energy_ev.clamp(ENERGY.0, ENERGY.1)),
            m_ratio: round6(p.m_ratio.clamp(MASS.0, MASS.1)),
        };
        self.sim = Simulation::new(SimConfig::new(self.params));
    }

    /// Se llama una vez por cuadro: avanza la animación.
    pub fn tick(&mut self) {
        if self.tab == Tab::Packet && self.running {
            self.sim.advance(self.steps_per_frame);
        }
    }

    pub fn on_key(&mut self, key: KeyEvent) {
        let fine = key.modifiers.contains(KeyModifiers::SHIFT);
        let step = |range: (f64, f64, f64, f64)| if fine { range.3 } else { range.2 };
        let p = self.params;
        match key.code {
            KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => self.should_quit = true,
            KeyCode::Esc if self.show_help => self.show_help = false,
            KeyCode::Char('q') | KeyCode::Esc => self.should_quit = true,
            KeyCode::Char('?') | KeyCode::Char('h') => self.show_help = !self.show_help,
            KeyCode::Char(c @ '1'..='2') => self.set_tab(Tab::ALL[c as usize - '1' as usize]),
            KeyCode::Tab => self.set_tab(Tab::ALL[(self.tab.index() + 1) % 2]),
            KeyCode::BackTab => self.set_tab(Tab::ALL[(self.tab.index() + 1) % 2]),
            KeyCode::Left => self.set_params(Params { thickness_nm: p.thickness_nm - step(THICKNESS), ..p }),
            KeyCode::Right => self.set_params(Params { thickness_nm: p.thickness_nm + step(THICKNESS), ..p }),
            KeyCode::Up => self.set_params(Params { energy_ev: p.energy_ev + step(ENERGY), ..p }),
            KeyCode::Down => self.set_params(Params { energy_ev: p.energy_ev - step(ENERGY), ..p }),
            KeyCode::PageUp => self.set_params(Params { v0_ev: p.v0_ev + step(BARRIER), ..p }),
            KeyCode::PageDown => self.set_params(Params { v0_ev: p.v0_ev - step(BARRIER), ..p }),
            KeyCode::Char('m') => self.set_params(Params { m_ratio: next_mass(p.m_ratio), ..p }),
            KeyCode::Char('p') => self.apply_preset(self.preset_index + 1),
            KeyCode::Char('r') if self.tab == Tab::Packet => self.sim.reset(),
            KeyCode::Char('r') => self.apply_preset(self.preset_index),
            KeyCode::Char(' ') if self.tab == Tab::Packet => self.running = !self.running,
            KeyCode::Char('l') if self.tab == Tab::Packet => self.log_scale = !self.log_scale,
            KeyCode::Char(',') => self.steps_per_frame = self.steps_per_frame.saturating_sub(5).max(1),
            KeyCode::Char('.') => self.steps_per_frame = (self.steps_per_frame + 5).min(200),
            KeyCode::Char('f') if self.tab == Tab::Cells => {
                self.pinned = if self.pinned.is_some() { None } else { Some(p) };
            }
            _ => {}
        }
    }

    /// Clic en el título de una pestaña la selecciona; la rueda sobre la
    /// barra lateral ajusta el grosor.
    pub fn on_mouse(&mut self, ev: MouseEvent) {
        let pos = Position::new(ev.column, ev.row);
        let layout = ui::layout(self.screen);
        let p = self.params;
        let dl = match ev.kind {
            MouseEventKind::Down(_) => {
                if let Some(i) = layout.tabs.iter().position(|r| r.contains(pos)) {
                    self.set_tab(Tab::ALL[i]);
                }
                return;
            }
            MouseEventKind::ScrollUp => THICKNESS.2,
            MouseEventKind::ScrollDown => -THICKNESS.2,
            _ => return,
        };
        if layout.sidebar.contains(pos) {
            self.set_params(Params { thickness_nm: p.thickness_nm + dl, ..p });
        }
    }
}

/// Siguiente masa del ciclo 0.42 → 0.50 → 1.00 → 0.26 → 0.42.
fn next_mass(m: f64) -> f64 {
    let i = MASS_CYCLE.iter().position(|&x| (x - m).abs() < 1e-9);
    i.map_or(MASS_CYCLE[0], |i| MASS_CYCLE[(i + 1) % MASS_CYCLE.len()])
}

/// Redondea a 6 decimales para que los pasos repetidos no acumulen error.
fn round6(x: f64) -> f64 {
    (x * 1e6).round() / 1e6
}
