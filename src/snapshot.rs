//! Modo snapshot: dibuja una vista sin terminal (TestBackend de ratatui) y
//! guarda el resultado como SVG o texto plano, para el informe.

use crate::app::App;
use crate::ui;
use anyhow::Result;
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier};
use std::fmt::Write;
use std::path::Path;

const BACKGROUND: &str = "#1A202C";
const FOREGROUND: &str = "#E2E8F0";
/// Tamaño de cada celda de texto en el SVG (px).
const CELL_W: f64 = 9.0;
const CELL_H: f64 = 17.5;

/// Dibuja la aplicación en un búfer de `width` × `height` celdas.
pub fn render(app: &mut App, width: u16, height: u16) -> Result<Buffer> {
    app.screen = Rect::new(0, 0, width, height);
    let mut terminal = Terminal::new(TestBackend::new(width, height))?;
    terminal.draw(|f| ui::draw(f, app))?;
    Ok(terminal.backend().buffer().clone())
}

/// Guarda la vista en `out`: SVG si la extensión es .svg, texto plano en otro caso.
pub fn save(app: &mut App, width: u16, height: u16, out: &Path) -> Result<()> {
    let buf = render(app, width, height)?;
    let content = match out.extension().and_then(|e| e.to_str()) {
        Some("svg") => to_svg(&buf),
        _ => to_text(&buf),
    };
    if let Some(dir) = out.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(out, content)?;
    Ok(())
}

/// Solo los caracteres, una línea por fila.
pub fn to_text(buf: &Buffer) -> String {
    let w = buf.area.width as usize;
    buf.content.chunks(w).map(|row| row.iter().map(|c| c.symbol()).collect::<String>() + "\n").collect()
}

/// SVG con fondo oscuro, un rectángulo por tramo de fondo coloreado y un
/// `<tspan>` por tramo de caracteres con el mismo estilo. Cada carácter lleva
/// su coordenada x para que la grilla quede alineada con cualquier fuente.
pub fn to_svg(buf: &Buffer) -> String {
    let (w, h) = (buf.area.width as usize, buf.area.height as usize);
    let mut svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{:.0}\" height=\"{:.0}\" \
         font-family=\"DejaVu Sans Mono, Menlo, Consolas, monospace\" font-size=\"15\">\n\
         <rect width=\"100%\" height=\"100%\" fill=\"{BACKGROUND}\"/>\n",
        w as f64 * CELL_W,
        h as f64 * CELL_H
    );
    for (y, row) in buf.content.chunks(w).enumerate() {
        // Fondos: agrupa columnas consecutivas con el mismo color.
        for run in runs(row, |c| hex(c.bg)) {
            if let (Some(color), start, len) = run {
                let _ = writeln!(
                    svg,
                    "<rect x=\"{:.1}\" y=\"{:.1}\" width=\"{:.1}\" height=\"{:.1}\" fill=\"{color}\"/>",
                    start as f64 * CELL_W,
                    y as f64 * CELL_H,
                    len as f64 * CELL_W,
                    CELL_H + 0.6 // un poco más alto para que no queden rendijas entre filas
                );
            }
        }
        let _ = write!(svg, "<text y=\"{:.1}\" xml:space=\"preserve\">", (y as f64 + 0.75) * CELL_H);
        for ((color, bold), start, len) in runs(row, |c| (hex(c.fg), c.modifier.contains(Modifier::BOLD))) {
            let cells = &row[start..start + len];
            if cells.iter().all(|c| c.symbol().trim().is_empty()) {
                continue;
            }
            let xs: Vec<String> = (start..start + len).map(|i| format!("{:.1}", i as f64 * CELL_W)).collect();
            let text: String =
                cells.iter().map(|c| escape(if c.symbol().is_empty() { " " } else { c.symbol() })).collect();
            let weight = if bold { " font-weight=\"bold\"" } else { "" };
            let fill = color.unwrap_or_else(|| FOREGROUND.into());
            let _ = write!(svg, "<tspan x=\"{}\" fill=\"{fill}\"{weight}>{text}</tspan>", xs.join(" "));
        }
        svg.push_str("</text>\n");
    }
    svg + "</svg>\n"
}

/// Tramos (clave, inicio, longitud) de celdas consecutivas con la misma clave.
fn runs<K: PartialEq>(
    row: &[ratatui::buffer::Cell],
    key: impl Fn(&ratatui::buffer::Cell) -> K,
) -> Vec<(K, usize, usize)> {
    let mut out: Vec<(K, usize, usize)> = Vec::new();
    for (i, cell) in row.iter().enumerate() {
        let k = key(cell);
        match out.last_mut() {
            Some((last, _, len)) if *last == k => *len += 1,
            _ => out.push((k, i, 1)),
        }
    }
    out
}

/// Color de ratatui en hexadecimal; None para el color por defecto.
/// La interfaz usa solo colores RGB (theme.rs), así que basta con ese caso.
fn hex(c: Color) -> Option<String> {
    match c {
        Color::Rgb(r, g, b) => Some(format!("#{r:02X}{g:02X}{b:02X}")),
        _ => None,
    }
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}
