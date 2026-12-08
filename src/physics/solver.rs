//! Método de Crank–Nicolson para iħ ∂ψ/∂t = Hψ, con H = −C ∂²/∂x² + V(x)
//! discretizado por diferencias finitas:
//!   H_jj = 2C/dx² + V_j,   H_j,j±1 = −C/dx².
//! Cada paso resuelve (I + i dt H/2ħ) ψⁿ⁺¹ = (I − i dt H/2ħ) ψⁿ,
//! un sistema tridiagonal complejo, con el algoritmo de Thomas en O(N).

use super::constants::HBAR;
use num_complex::Complex64;

/// Integrador de Crank–Nicolson con los coeficientes de Thomas precalculados.
/// La matriz izquierda no cambia mientras no cambien V, dt o dx, así que su
/// barrido hacia adelante (c'ⱼ y 1/denominadorⱼ) se calcula una sola vez.
pub struct CrankNicolson {
    /// Término fuera de la diagonal de la matriz izquierda: iα·(−C/dx²).
    off_left: Complex64,
    /// Diagonal de la matriz derecha: 1 − iα H_jj.
    diag_right: Vec<Complex64>,
    /// Término fuera de la diagonal de la matriz derecha: −iα·(−C/dx²).
    off_right: Complex64,
    /// Coeficientes c'ⱼ del barrido hacia adelante de Thomas.
    c_prime: Vec<Complex64>,
    /// 1 / (bⱼ − a c'ⱼ₋₁), inversos de los pivotes de Thomas.
    inv_pivot: Vec<Complex64>,
    /// Vector auxiliar para el lado derecho (evita reservar memoria en cada paso).
    rhs: Vec<Complex64>,
}

impl CrankNicolson {
    /// Prepara el integrador para el potencial `v` (eV, puede ser complejo),
    /// paso espacial `dx` (nm), paso temporal `dt` (fs) y constante cinética `c` (eV·nm²).
    pub fn new(v: &[Complex64], dx: f64, dt: f64, c: f64) -> Self {
        let i_alpha = Complex64::new(0.0, dt / (2.0 * HBAR));
        let h_off = -c / (dx * dx);
        let h_diag = |vj: Complex64| 2.0 * c / (dx * dx) + vj;
        let off_left = i_alpha * h_off;
        let n = v.len();
        let mut c_prime = vec![Complex64::default(); n];
        let mut inv_pivot = vec![Complex64::default(); n];
        // Barrido hacia adelante de Thomas sobre la matriz izquierda (a = c = off_left):
        // pivote_j = b_j − a·c'_{j−1},  c'_j = c / pivote_j
        for j in 0..n {
            let b = 1.0 + i_alpha * h_diag(v[j]);
            let prev = if j == 0 { Complex64::default() } else { c_prime[j - 1] };
            inv_pivot[j] = 1.0 / (b - off_left * prev);
            c_prime[j] = off_left * inv_pivot[j];
        }
        Self {
            off_left,
            diag_right: v.iter().map(|&vj| 1.0 - i_alpha * h_diag(vj)).collect(),
            off_right: -i_alpha * h_off,
            c_prime,
            inv_pivot,
            rhs: vec![Complex64::default(); n],
        }
    }

    /// Avanza ψ un paso dt. Bordes: ψ = 0 fuera de la malla (pared dura).
    pub fn step(&mut self, psi: &mut [Complex64]) {
        let n = psi.len();
        let zero = Complex64::default();
        // 1) Lado derecho: d = (I − i dt H/2ħ) ψⁿ
        for j in 0..n {
            let left = if j > 0 { psi[j - 1] } else { zero };
            let right = if j + 1 < n { psi[j + 1] } else { zero };
            self.rhs[j] = self.diag_right[j] * psi[j] + self.off_right * (left + right);
        }
        // 2) Sustitución hacia adelante: d'_j = (d_j − a d'_{j−1}) / pivote_j
        let mut prev = zero;
        for j in 0..n {
            prev = (self.rhs[j] - self.off_left * prev) * self.inv_pivot[j];
            self.rhs[j] = prev;
        }
        // 3) Sustitución hacia atrás: ψ_j = d'_j − c'_j ψ_{j+1}
        psi[n - 1] = self.rhs[n - 1];
        for j in (0..n - 1).rev() {
            psi[j] = self.rhs[j] - self.c_prime[j] * psi[j + 1];
        }
    }
}
