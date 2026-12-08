//! Colores y estilos de la interfaz, definidos en un solo lugar.

use ratatui::style::{Color, Modifier, Style};
use ratatui::widgets::{Block, BorderType, Borders};

pub const PRIMARY: Color = Color::Rgb(0x4F, 0xD1, 0xC5);
pub const SECONDARY: Color = Color::Rgb(0xB7, 0x94, 0xF4);
pub const ACCENT: Color = Color::Rgb(0xF6, 0xAD, 0x55);
pub const BARRIER: Color = Color::Rgb(0x4A, 0x55, 0x68);
pub const WARNING: Color = Color::Rgb(0xFC, 0x81, 0x81);
pub const DIM: Color = Color::Rgb(0xA0, 0xAE, 0xC0);

pub fn dim() -> Style {
    Style::new().fg(DIM)
}

pub fn accent() -> Style {
    Style::new().fg(ACCENT).add_modifier(Modifier::BOLD)
}

/// Bloque con bordes redondeados y título; resaltado en ámbar si `highlight`.
pub fn block<'a>(title: impl Into<ratatui::text::Line<'a>>, highlight: bool) -> Block<'a> {
    let color = if highlight { ACCENT } else { BARRIER };
    Block::new()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(color))
        .title(title)
        .title_style(if highlight { accent() } else { Style::new().fg(DIM) })
}
