//! Vista 3 — "Paquete": animación del paquete de ondas (Crank–Nicolson).

use super::cells::region_color;
use super::{theme, widgets};
use crate::app::App;
use crate::physics::wavepacket::CAP_START;
use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::symbols::Marker;
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use ratatui::widgets::canvas::{Canvas, Context, Line as Segment};

/// Rango de log₁₀|ψ|² en escala logarítmica y piso numérico de la doble precisión.
const LOG_RANGE: [f64; 2] = [-14.0, 0.0];
const NUMERIC_FLOOR: f64 = -12.0;
/// Bajo este T promedio, lo "medido" es ruido de redondeo.
const MEASURABLE: f64 = 1e-11;

pub fn draw(f: &mut Frame, area: Rect, app: &App) {
    let [plot_area, obs_area] = Layout::vertical([Constraint::Min(10), Constraint::Length(8)]).areas(area);
    plot(f, plot_area, app);
    observables(f, obs_area, app);
}

/// Gráfico de |ψ(x,t)|² (lineal o log) con la barrera y la energía E.
fn plot(f: &mut Frame, area: Rect, app: &App) {
    let title = if app.log_scale { " log₁₀|ψ(x,t)|² " } else { " |ψ(x,t)|² " };
    let block = theme::block(title, false);
    let inner = block.inner(area);
    f.render_widget(block, area);

    let (sim, p) = (&app.sim, &app.params);
    let xb = [-CAP_START, CAP_START];
    let yb = if app.log_scale { LOG_RANGE } else { [0.0, 1.0] };
    // Escala de energía: el mayor entre V₀ y E ocupa el 80% de la altura.
    let energy_y = |e: f64| yb[0] + (yb[1] - yb[0]) * e / (p.v0_ev.max(p.energy_ev) * 1.25);
    let y_of = |d: f64| match app.log_scale {
        true => d.log10().clamp(yb[0], yb[1]),
        false => (0.8 * d / sim.peak0).min(1.0),
    };
    let pts: Vec<(f64, f64)> = sim
        .x
        .iter()
        .zip(&sim.psi)
        .filter(|(x, _)| x.abs() <= CAP_START)
        .map(|(&x, z)| (x, y_of(z.norm_sqr())))
        .collect();

    let (ve, vb) = (energy_y(p.energy_ev), energy_y(p.v0_ev));
    let canvas = Canvas::default().marker(Marker::Braille).x_bounds(xb).y_bounds(yb).paint(|ctx| {
        ctx.draw(&Segment::new(xb[0], ve, xb[1], ve, theme::DIM));
        ctx.print(xb[0] + 0.5, ve, Line::styled(format!("E = {:.2} eV", p.energy_ev), theme::dim()));
        ctx.print(p.thickness_nm + 0.8, vb, Line::styled(format!("V₀ = {:.2} eV", p.v0_ev), theme::dim()));
        if app.log_scale {
            floor_line(ctx, xb);
        }
        ctx.layer();
        for w in pts.windows(2) {
            ctx.draw(&Segment::new(w[0].0, w[0].1, w[1].0, w[1].1, region_color(w[0].0, p.thickness_nm)));
        }
    });
    f.render_widget(canvas, inner);
    widgets::shade(f.buffer_mut(), inner, xb, yb, [0.0, p.thickness_nm], [yb[0], vb], theme::BARRIER);
}

/// Línea discontinua en el piso numérico (≈10⁻¹²) con su etiqueta.
fn floor_line(ctx: &mut Context, xb: [f64; 2]) {
    let mut x = xb[0];
    while x < xb[1] {
        ctx.draw(&Segment::new(x, NUMERIC_FLOOR, x + 0.6, NUMERIC_FLOOR, theme::WARNING));
        x += 1.5;
    }
    ctx.print(xb[1] - 14.0, NUMERIC_FLOOR + 0.6, Line::styled("piso numérico", theme::dim()));
}

/// Panel inferior: barras de probabilidad, tiempo, norma y comparación con la teoría.
fn observables(f: &mut Frame, area: Rect, app: &App) {
    let block = theme::block(" OBSERVABLES ", false);
    let inner = block.inner(area);
    f.render_widget(block, area);
    let (sim, o) = (&app.sim, app.sim.observables());
    let bar_width = (inner.width as usize).saturating_sub(22);
    let row = |name: &str, v: f64, color| {
        Line::from(vec![
            Span::raw(format!("{name:<12}{:>7.2}%  ", 100.0 * v)),
            Span::styled(widgets::hbar(v, bar_width), ratatui::style::Style::new().fg(color)),
        ])
    };
    let measured = match (sim.t_avg < MEASURABLE, sim.measured) {
        (true, _) => "< piso numérico (usa la vista analítica)".to_string(),
        (false, Some(m)) => widgets::fmt_pow10(m.log10()),
        (false, None) => format!("{} (en curso)", widgets::fmt_pow10(o.transmitted.log10())),
    };
    let done = if sim.measured.is_some() { "   ✓ interacción completada" } else { "" };
    let lines = vec![
        row("Reflejado", o.reflected, theme::PRIMARY),
        row("En barrera", o.barrier, theme::WARNING),
        row("Transmitido", o.transmitted, theme::ACCENT),
        Line::from(vec![
            Span::raw(format!("t = {:.1} fs   Norma total = {:.6}", sim.time_fs, o.total)),
            Span::styled(done, theme::accent()),
        ]),
        Line::styled(
            format!(
                "T(E₀) analítico = {}   T promedio paquete = {}",
                widgets::fmt_pow10(sim.t_analytic.log10()),
                widgets::fmt_pow10(sim.t_avg.log10())
            ),
            theme::dim(),
        ),
        Line::from(vec![Span::styled("medido = ", theme::dim()), Span::styled(measured, theme::accent())]),
    ];
    f.render_widget(Paragraph::new(lines), inner);
}
