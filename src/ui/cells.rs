//! Vista 1 — "Celda": anatomía de un evento de túnel. Una celda grande con
//! log₁₀|ψ(x)|² exacto, sus tres regiones rotuladas y, opcionalmente, una curva
//! de referencia fijada (tecla f) para comparar grosores.

use super::{theme, widgets};
use crate::app::App;
use crate::physics::Params;
use crate::physics::barrier::{Stationary, decay_kappa, log10_transmission};
use ratatui::Frame;
use ratatui::layout::{Alignment, Constraint, Layout, Rect};
use ratatui::style::{Color, Style};
use ratatui::symbols::Marker;
use ratatui::text::Line;
use ratatui::widgets::canvas::{Canvas, Line as Segment};
use ratatui::widgets::{Paragraph, Wrap};

/// Muestras de ψ(x) por curva y ancho de la columna de etiquetas del eje y.
const SAMPLES: usize = 800;
const GUTTER: u16 = 6;

pub fn draw(f: &mut Frame, area: Rect, app: &App) {
    let [plot_area, caption] = Layout::vertical([Constraint::Min(0), Constraint::Length(2)]).areas(area);
    let p = &app.params;
    let mut title = format!(" Celda: L = {:.2} nm ", p.thickness_nm);
    if let Some(pin) = &app.pinned {
        title += &format!("· fijada (gris): L = {:.2} nm ", pin.thickness_nm);
    }
    let block = theme::block(title, true);
    let inner = block.inner(plot_area);
    f.render_widget(block, plot_area);
    let [rows, label_rows] = Layout::vertical([Constraint::Min(3), Constraint::Length(2)]).areas(inner);
    let [gutter, plot] = Layout::horizontal([Constraint::Length(GUTTER), Constraint::Min(0)]).areas(rows);
    let [_, labels] = Layout::horizontal([Constraint::Length(GUTTER), Constraint::Min(0)]).areas(label_rows);

    let (xb, yb) = bounds(p, app.pinned.as_ref());
    let live = curve(p, xb, yb);
    let pinned = app.pinned.map(|q| (q.thickness_nm, curve(&q, xb, yb)));
    let canvas = Canvas::default().marker(Marker::Braille).x_bounds(xb).y_bounds(yb).paint(|ctx| {
        if let Some((l_pin, pts)) = &pinned {
            for w in pts.windows(2) {
                ctx.draw(&Segment::new(w[0].0, w[0].1, w[1].0, w[1].1, theme::DIM));
            }
            ctx.draw(&Segment::new(*l_pin, yb[0], *l_pin, yb[1], theme::BARRIER));
        }
        ctx.layer();
        for w in live.windows(2) {
            ctx.draw(&Segment::new(w[0].0, w[0].1, w[1].0, w[1].1, region_color(w[0].0, p.thickness_nm)));
        }
    });
    f.render_widget(canvas, plot);
    widgets::shade(f.buffer_mut(), plot, xb, yb, [0.0, p.thickness_nm], yb, theme::BARRIER);
    y_labels(f, gutter, yb);
    region_labels(f, labels, xb, p.thickness_nm);

    let text = "Escala log: dentro del óxido |ψ|² cae en línea recta (decaimiento exponencial). \
                f fija la curva actual para compararla con otro grosor.";
    f.render_widget(Paragraph::new(text).style(theme::dim()).wrap(Wrap { trim: true }), caption);
}

/// Límites del gráfico: x cubre la barrera más larga con márgenes a ambos lados;
/// y va de 10¹ hasta unas décadas por debajo del T más pequeño (o hasta 10⁻² si
/// T ≈ 1, como sobre la barrera, para que se vean los detalles).
fn bounds(p: &Params, pinned: Option<&Params>) -> ([f64; 2], [f64; 2]) {
    let l_max = pinned.map_or(p.thickness_nm, |q| q.thickness_nm.max(p.thickness_nm));
    let margin = (0.35 * l_max).max(1.0);
    let lowest = pinned.map_or(log10_transmission(p), |q| log10_transmission(q).min(log10_transmission(p)));
    let floor = match lowest > -1.5 {
        true => -2.0,
        false => (((lowest - 5.0) / 10.0).floor() * 10.0).clamp(-150.0, -10.0),
    };
    ([-margin, l_max + margin], [floor, 1.0])
}

/// Puntos (x, log₁₀|ψ(x)|²) recortados al rango vertical del gráfico.
fn curve(p: &Params, xb: [f64; 2], yb: [f64; 2]) -> Vec<(f64, f64)> {
    let s = Stationary::new(p);
    (0..=SAMPLES)
        .map(|i| xb[0] + (xb[1] - xb[0]) * i as f64 / SAMPLES as f64)
        .map(|x| (x, s.log10_density(x).clamp(yb[0], yb[1])))
        .collect()
}

/// Etiquetas del eje y (potencias de diez) en la columna izquierda.
fn y_labels(f: &mut Frame, gutter: Rect, yb: [f64; 2]) {
    let step = match yb[0] {
        f if f >= -5.0 => 1.0,
        f if f >= -60.0 => 10.0,
        _ => 20.0,
    };
    let mut v = 0.0;
    while v >= yb[0] {
        // Misma conversión valor → fila que usa el Canvas con braille (4 puntos por fila).
        let dot = (yb[1] - v) / (yb[1] - yb[0]) * (gutter.height as f64 * 4.0 - 1.0);
        let row = gutter.y + (dot / 4.0) as u16;
        let rect = Rect::new(gutter.x, row, gutter.width, 1);
        f.render_widget(Paragraph::new(widgets::pow10_label(v)).style(theme::dim()), rect);
        v -= step;
    }
}

/// Nombres de las tres regiones, centrados bajo cada una. Si una región es más
/// angosta que su texto, el texto se ensancha a ambos lados sin salir del gráfico.
fn region_labels(f: &mut Frame, area: Rect, xb: [f64; 2], l: f64) {
    let col = |x: f64| area.x + ((x - xb[0]) / (xb[1] - xb[0]) * area.width as f64).round() as u16;
    let (c0, cl) = (col(0.0), col(l).max(col(0.0) + 1));
    let regions = [
        (area.x, c0, ["incidente", "+ reflejada"], theme::PRIMARY),
        (c0, cl, ["óxido", "(barrera)"], theme::WARNING),
        (cl, area.right(), ["transmitida", ""], theme::ACCENT),
    ];
    for (from, to, text, color) in regions {
        let needed = text.iter().map(|t| t.chars().count() as u16).max().unwrap_or(0);
        let width = to.saturating_sub(from).max(needed).min(area.width);
        let start = ((from + to) / 2).saturating_sub(width / 2).clamp(area.x, area.right() - width);
        let rect = Rect::new(start, area.y, width, area.height);
        let lines: Vec<Line> = text.into_iter().map(Line::from).collect();
        f.render_widget(
            Paragraph::new(lines).style(Style::new().fg(color)).alignment(Alignment::Center),
            rect,
        );
    }
}

/// Datos de la celda para la barra lateral: números de onda, longitud de
/// decaimiento, R, T, la comprobación R + T = 1 y la comparación con la curva fijada.
pub fn data_lines(app: &App) -> Vec<Line<'static>> {
    let p = app.params;
    let s = Stationary::new(&p);
    let (r2, t2) = (s.r().norm_sqr(), s.t().norm_sqr());
    let lg = log10_transmission(&p);
    let thinner = log10_transmission(&p.with_thickness((p.thickness_nm - 1.0).max(0.0)));
    let classic = if p.energy_ev < p.v0_ev { "Clásico: T = 0 (nunca cruza)" } else { "Clásico: T = 1" };
    let headline = match decay_kappa(&p) {
        Some(_) => format!("−1 nm ⇒ ×10{} más túnel", widgets::superscript(&format!("{:.1}", thinner - lg))),
        None => "−1 nm: sin efecto exponencial".to_string(),
    };
    // T con 6 decimales cuando es grande, para que se vea que R + T = 1.
    let t_text = if lg > -3.0 { format!("{t2:.6}") } else { widgets::fmt_pow10(lg) };
    let mut lines = vec![
        Line::styled(classic, theme::dim()),
        Line::styled(headline, theme::accent()),
        Line::raw(""),
        Line::raw(format!("k = {:.3} nm⁻¹ (fuera)", (p.energy_ev / p.c()).sqrt())),
    ];
    match decay_kappa(&p) {
        Some(k) => lines.extend([
            Line::raw(format!("κ = {k:.3} nm⁻¹ (óxido)")),
            Line::raw(format!("δ = 1/κ = {:.3} nm", 1.0 / k)),
            Line::raw(format!("L/δ = {:.1} longitudes", p.thickness_nm * k)),
        ]),
        None => lines.push(Line::styled("E > V₀: ψ oscila, no decae", theme::dim())),
    }
    lines.extend([
        Line::raw(""),
        Line::raw(format!("|r|² = R = {r2:.6}")),
        Line::from(vec!["|t|² = T = ".into(), ratatui::text::Span::styled(t_text, theme::accent())]),
        Line::styled(format!("R + T = {:.9}", r2 + t2), theme::dim()),
        Line::raw(""),
    ]);
    match &app.pinned {
        Some(q) => {
            let lg_pin = log10_transmission(q);
            lines.push(Line::styled(format!("Fijada: L = {:.2} nm", q.thickness_nm), theme::dim()));
            lines.push(Line::styled(format!("T fijada = {}", widgets::fmt_pow10(lg_pin)), theme::dim()));
            let ratio = widgets::superscript(&format!("{:.1}", lg - lg_pin));
            lines.push(Line::styled(format!("actual / fijada = ×10{ratio}"), theme::accent()));
        }
        None => lines.push(Line::styled("f: fijar curva de referencia", theme::dim())),
    }
    lines
}

/// Color por región: antes del óxido, dentro (advertencia) y transmitido (acento).
pub fn region_color(x: f64, l: f64) -> Color {
    if x < 0.0 {
        theme::PRIMARY
    } else if x <= l {
        theme::WARNING
    } else {
        theme::ACCENT
    }
}
