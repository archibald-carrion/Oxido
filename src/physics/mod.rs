//! Física del problema: barrera rectangular (óxido de túnel) y simulación temporal.

pub mod barrier;
pub mod constants;
pub mod solver;
pub mod wavepacket;

/// Parámetros físicos de la celda: grosor del óxido (nm), altura de la
/// barrera V₀ (eV), energía cinética del electrón E (eV) y masa efectiva m*/mₑ.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Params {
    pub thickness_nm: f64,
    pub v0_ev: f64,
    pub energy_ev: f64,
    pub m_ratio: f64,
}

impl Params {
    /// Constante cinética C = ħ²/(2m*) en eV·nm².
    pub fn c(&self) -> f64 {
        constants::kinetic_constant(self.m_ratio)
    }

    /// Copia de los parámetros con otro grosor (útil para comparar celdas).
    pub fn with_thickness(&self, thickness_nm: f64) -> Self {
        Self { thickness_nm, ..*self }
    }
}

impl Default for Params {
    /// Celda flash real: L = 8 nm, V₀ = 3.15 eV, E = 0.10 eV, m* = 0.42 mₑ.
    fn default() -> Self {
        Self { thickness_nm: 8.0, v0_ev: 3.15, energy_ev: 0.10, m_ratio: 0.42 }
    }
}
