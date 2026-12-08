//! Interfaz: distribución general, pestañas, barra de estado y ayuda.

mod cells;
mod packet;
pub mod theme;
pub mod widgets;

use crate::app::{App, PRESETS, Tab};
use ratatui::Frame;
use ratatui::layout::{Alignment, Constraint, Flex, Layout, Rect};
use ratatui::style::Modifier;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Clear, Paragraph};

const TAB_TITLES: [&str; 2] = ["[1] Celda", "[2] Paquete"];
const SIDEBAR_WIDTH: u16 = 32;
const MIN_SIZE: (u16, u16) = (100, 30);

/// Rectángulos de cada zona de la pantalla (usado al dibujar y con el ratón).
pub struct AppLayout {
    pub header: Rect,
    pub tabs: [Rect; 2],
    pub main: Rect,
    pub sidebar: Rect,
    pub status: Rect,
}

/// Calcula la distribución: encabezado (1 fila), cuerpo, barra de estado (1 fila).
pub fn layout(area: Rect) -> AppLayout {
    let [header, body, status] =
        Layout::vertical([Constraint::Length(1), Constraint::Min(0), Constraint::Length(1)]).areas(area);
    let [main, sidebar] =
        Layout::horizontal([Constraint::Min(0), Constraint::Length(SIDEBAR_WIDTH)]).areas(body);
    // Pestañas alineadas a la derecha, separadas por dos espacios.
    let widths = TAB_TITLES.map(|t| Constraint::Length(t.chars().count() as u16));
    let tabs = Layout::horizontal(widths).flex(Flex::End).spacing(2).areas(header);
    AppLayout { header, tabs, main, sidebar, status }
}

/// Dibuja la pantalla completa.
pub fn draw(f: &mut Frame, app: &App) {
    let area = f.area();
    if area.width < MIN_SIZE.0 || area.height < MIN_SIZE.1 {
        let msg = format!("Terminal muy pequeña: mínimo 100×30 (actual {}×{})", area.width, area.height);
        let [mid] = Layout::vertical([Constraint::Length(1)]).flex(Flex::Center).areas(area);
        f.render_widget(Paragraph::new(msg).alignment(Alignment::Center).style(theme::accent()), mid);
        return;
    }
    let l = layout(area);
    let title = Span::styled(" óxido · túnel cuántico en una celda flash", theme::accent());
    f.render_widget(Paragraph::new(title), l.header);
    for (i, rect) in l.tabs.iter().enumerate() {
        let style = match i == app.tab.index() {
            true => theme::accent().add_modifier(Modifier::UNDERLINED),
            false => theme::dim(),
        };
        f.render_widget(Paragraph::new(Span::styled(TAB_TITLES[i], style)), *rect);
    }
    match app.tab {
        Tab::Cells => cells::draw(f, l.main, app),
        Tab::Packet => packet::draw(f, l.main, app),
    }
    widgets::sidebar(f, l.sidebar, app);
    status_bar(f, l.status, app);
    if app.show_help {
        help(f, area);
    }
}

/// Barra inferior: preset activo y atajos de la vista.
fn status_bar(f: &mut Frame, area: Rect, app: &App) {
    let hints = match app.tab {
        Tab::Packet => format!(
            "␣ {} r reinicia l escala {} ,/. pasos/cuadro: {} ? ayuda q salir",
            if app.running { "pausa" } else { "play" },
            if app.log_scale { "lineal" } else { "log" },
            app.steps_per_frame
        ),
        Tab::Cells => "←→ L ↑↓ E PgUp/Dn V₀ m masa p preset f fijar ? ayuda q salir".into(),
    };
    let line = Line::from(vec![
        Span::styled(format!(" Preset: {} ", PRESETS[app.preset_index].name), theme::accent()),
        Span::styled("│ ", theme::dim()),
        Span::styled(hints, theme::dim()),
    ]);
    f.render_widget(Paragraph::new(line), area);
}

/// Ventana de ayuda centrada con todas las teclas y un recordatorio físico.
fn help(f: &mut Frame, area: Rect) {
    let keys = [
        ("1 2 / Tab / Shift+Tab", "cambiar de vista"),
        ("← →", "grosor −/+ (Shift: paso fino)"),
        ("↑ ↓", "energía +/− (Shift: paso fino)"),
        ("PgUp PgDn", "altura de la barrera +/− (Shift: fino)"),
        ("m", "ciclo de masa efectiva 0.42→0.50→1.00→0.26"),
        ("p", "siguiente preset"),
        ("espacio", "play/pausa (vista paquete)"),
        ("r", "reinicia simulación / parámetros del preset"),
        ("l", "escala lineal/logarítmica (vista paquete)"),
        (", .", "menos/más pasos por cuadro (1–200)"),
        ("f", "fijar/soltar curva de referencia (vista celda)"),
        ("? / h", "esta ayuda"),
        ("q / Esc / Ctrl+C", "salir (Esc cierra primero la ayuda)"),
    ];
    let mut lines: Vec<Line> = keys
        .iter()
        .map(|(k, d)| Line::from(vec![Span::styled(format!("{k:>24}  "), theme::accent()), Span::raw(*d)]))
        .collect();
    lines.push(Line::raw(""));
    for s in [
        "Clásicamente: E < V₀ ⇒ el electrón nunca cruza.",
        "Cuánticamente: ψ decae como e^(−κx) dentro del óxido y sobrevive al otro lado.",
        "T ≈ e^(−2κL): adelgazar el óxido aumenta exponencialmente la fuga.",
    ] {
        lines.push(Line::styled(s, theme::dim()));
    }
    let [popup] = Layout::horizontal([Constraint::Length(86)]).flex(Flex::Center).areas(area);
    let [popup] =
        Layout::vertical([Constraint::Length(lines.len() as u16 + 2)]).flex(Flex::Center).areas(popup);
    f.render_widget(Clear, popup);
    f.render_widget(Paragraph::new(lines).block(theme::block(" Ayuda ", true)), popup);
}
