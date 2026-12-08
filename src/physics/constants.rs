//! Constantes físicas en las unidades del programa: nm, eV y fs.
//! Fuente: CODATA 2018 (NIST), convertidas a estas unidades.

/// ħ²/(2 mₑ) para el electrón libre, en eV·nm².
pub const HBAR2_OVER_2ME: f64 = 0.038_099_821_2;

/// Constante de Planck reducida ħ, en eV·fs.
pub const HBAR: f64 = 0.658_211_956_9;

/// Constante cinética C(m*) = ħ²/(2 m*) en eV·nm², con m_ratio = m*/mₑ.
pub fn kinetic_constant(m_ratio: f64) -> f64 {
    HBAR2_OVER_2ME / m_ratio
}
