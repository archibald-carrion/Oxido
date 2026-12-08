//! Piezas reutilizables: barra lateral, formato de números, barras y sombreado.

use super::theme;
use crate::app::{App, BARRIER, ENERGY, MASS, THICKNESS, Tab};
use crate::physics::barrier::{decay_kappa, log10_transmission};
use ratatui::Frame;
use ratatui::buffer::Buffer;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{LineGauge, Paragraph};

/// Convierte dígitos, signo y punto decimal a superíndices Unicode ("-41" → "⁻⁴¹").
pub fn superscript(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            '-' => '⁻',
            '+' => '⁺',
            '.' => '·',
            d @ '0'..='9' => ['⁰', '¹', '²', '³', '⁴', '⁵', '⁶', '⁷', '⁸', '⁹'][d as usize - '0' as usize],
            other => other,
        })
        .collect()
}

/// Formatea 10^lg como "2.4 × 10⁻⁴¹" (o en decimal si está entre 0.01 y 999).
pub fn fmt_pow10(lg: f64) -> String {
    if !lg.is_finite() {
        return if lg > 0.0 { "∞".into() } else { "0".into() };
    }
    let mut exp = lg.floor();
    let mut mantissa = 10f64.powf(lg - exp);
    if mantissa >= 9.95 {
        mantissa = 1.0;
        exp += 1.0;
    }
    if (-2.0..=2.0).contains(&exp) {
        let decimals = (2.0 - exp).max(0.0) as usize;
        return format!("{:.*}", decimals, 10f64.powf(lg));
    }
    format!("{mantissa:.1} × 10{}", superscript(&format!("{exp:.0}")))
}

/// Etiqueta de potencia de diez para ejes: −20 → "10⁻²⁰".
pub fn pow10_label(exp: f64) -> String {
    format!("10{}", superscript(&format!("{exp:.0}")))
}

/// Barra horizontal de `width` columnas llena en la fracción `frac`,
/// con octavos de bloque para mayor resolución.
pub fn hbar(frac: f64, width: usize) -> String {
    let eighths = (frac.clamp(0.0, 1.0) * width as f64 * 8.0).round() as usize;
    let mut s = "█".repeat(eighths / 8);
    if !eighths.is_multiple_of(8) {
        s.push([' ', '▏', '▎', '▍', '▌', '▋', '▊', '▉'][eighths % 8]);
    }
    s
}

/// Sombrea (color de fondo) la región de datos [x0, x1] × [y0, y1] de un
/// gráfico dibujado en `area` con límites `xb` × `yb`. Siempre al menos una columna.
pub fn shade(
    buf: &mut Buffer,
    area: Rect,
    xb: [f64; 2],
    yb: [f64; 2],
    x: [f64; 2],
    y: [f64; 2],
    color: Color,
) {
    let col = |v: f64| area.x as f64 + (v - xb[0]) / (xb[1] - xb[0]) * area.width as f64;
    let row = |v: f64| area.y as f64 + (yb[1] - v) / (yb[1] - yb[0]) * area.height as f64;
    let (c0, r0) = (col(x[0]).floor().max(area.x as f64) as u16, row(y[1]).round().max(area.y as f64) as u16);
    let c1 = (col(x[1]).ceil() as u16).max(c0 + 1).min(area.right());
    let r1 = (row(y[0]).round() as u16).min(area.bottom());
    for cx in c0..c1 {
        for ry in r0..r1 {
            buf[(cx, ry)].set_bg(color);
        }
    }
}

/// Barra lateral: parámetros con indicadores y resultados principales.
pub fn sidebar(f: &mut Frame, area: Rect, app: &App) {
    let [params_area, results_area] =
        Layout::vertical([Constraint::Length(10), Constraint::Min(0)]).areas(area);
    let p = &app.params;
    let block = theme::block(" PARÁMETROS ", false);
    let inner = block.inner(params_area);
    f.render_widget(block, params_area);
    let rows = Layout::vertical([Constraint::Length(2); 4]).split(inner);
    let items = [
        ("Grosor L", format!("{:.2} nm", p.thickness_nm), (p.thickness_nm, THICKNESS.0, THICKNESS.1)),
        ("Barrera V₀", format!("{:.2} eV", p.v0_ev), (p.v0_ev, BARRIER.0, BARRIER.1)),
        ("Energía E", format!("{:.3} eV", p.energy_ev), (p.energy_ev, ENERGY.0, ENERGY.1)),
        ("Masa m*", format!("{:.2} mₑ", p.m_ratio), (p.m_ratio, MASS.0, MASS.1)),
    ];
    for (row, (name, value, (v, lo, hi))) in rows.iter().zip(items) {
        let [label, gauge] = Layout::vertical([Constraint::Length(1); 2]).areas(*row);
        let pad = (label.width as usize).saturating_sub(name.chars().count() + value.chars().count());
        let text = Line::from(vec![
            Span::raw(name),
            Span::raw(" ".repeat(pad)),
            Span::styled(value, theme::accent()),
        ]);
        f.render_widget(Paragraph::new(text), label);
        let g = LineGauge::default()
            .ratio((v - lo) / (hi - lo))
            .label("")
            .filled_symbol("━")
            .filled_style(Style::new().fg(theme::PRIMARY))
            .unfilled_style(Style::new().fg(theme::BARRIER));
        f.render_widget(g, gauge);
    }
    let (title, lines) = match app.tab {
        Tab::Cells => (" DATOS DE LA CELDA ", super::cells::data_lines(app)),
        _ => (" RESULTADOS ", results(app)),
    };
    f.render_widget(Paragraph::new(lines).block(theme::block(title, false)), results_area);
}

/// Líneas de resultados: T, "1 en N intentos", caso clásico, factor por nm y κ.
fn results(app: &App) -> Vec<Line<'static>> {
    let p = app.params;
    let lg = log10_transmission(&p);
    let thinner = log10_transmission(&p.with_thickness((p.thickness_nm - 1.0).max(0.0)));
    let factor = superscript(&format!("{:.1}", thinner - lg));
    let classic = if p.energy_ev < p.v0_ev { "Clásico: T = 0 (nunca cruza)" } else { "Clásico: T = 1" };
    let mut lines = vec![
        Line::from(vec![Span::raw("T = "), Span::styled(fmt_pow10(lg), theme::accent())]),
        Line::styled(format!("≈ 1 en {} intentos", fmt_pow10(-lg)), theme::dim()),
        Line::styled(classic, theme::dim()),
        Line::raw(""),
        Line::styled(format!("−1 nm ⇒ ×10{factor} más túnel"), theme::accent()),
        Line::raw(""),
    ];
    match decay_kappa(&p) {
        Some(k) => {
            lines.push(Line::styled(format!("κ = {k:.3} nm⁻¹"), theme::dim()));
            lines.push(Line::styled(format!("longitud 1/κ = {:.3} nm", 1.0 / k), theme::dim()));
        }
        None => lines.push(Line::styled("E > V₀: no hay decaimiento", theme::dim())),
    }
    lines
}
