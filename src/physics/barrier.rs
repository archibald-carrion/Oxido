//! Barrera rectangular de altura V₀ en 0 ≤ x ≤ L: coeficiente de transmisión
//! analítico, aproximación WKB y función de onda estacionaria exacta.

use super::Params;
use num_complex::Complex64;
use std::f64::consts::LN_10;

/// Tolerancia (eV) para tratar E = V₀ como caso límite.
const E_EQ_TOL: f64 = 1e-12;

/// Constante de decaimiento dentro del óxido κ = √((V₀ − E)/C) en nm⁻¹.
/// Solo existe si E < V₀ (onda evanescente); si no, devuelve None.
pub fn decay_kappa(p: &Params) -> Option<f64> {
    (p.energy_ev < p.v0_ev).then(|| ((p.v0_ev - p.energy_ev) / p.c()).sqrt())
}

/// Coeficiente de transmisión exacto T(E, L, V₀) (adimensional).
/// - E < V₀: T = 1 / (1 + V₀² sinh²(κL) / (4E(V₀ − E)))
/// - E > V₀: T = 1 / (1 + V₀² sin²(qL) / (4E(E − V₀))), q = √((E − V₀)/C)
/// - E = V₀: T = 1 / (1 + V₀ L² / (4C))
pub fn transmission(p: &Params) -> f64 {
    let (e, v0, l, c) = (p.energy_ev, p.v0_ev, p.thickness_nm, p.c());
    let d = e - v0;
    if d.abs() < E_EQ_TOL {
        return 1.0 / (1.0 + v0 * l * l / (4.0 * c));
    }
    if d < 0.0 {
        let s = ((-d / c).sqrt() * l).sinh();
        1.0 / (1.0 + v0 * v0 * s * s / (4.0 * e * (-d)))
    } else {
        let s = ((d / c).sqrt() * l).sin();
        1.0 / (1.0 + v0 * v0 * s * s / (4.0 * e * d))
    }
}

/// Forma asintótica para barrera opaca (κL ≫ 1), usando sinh(x) ≈ eˣ/2:
/// log₁₀ T = log₁₀(16E(V₀ − E)/V₀²) − 2κL / ln 10.  Requiere E < V₀.
pub fn log10_transmission_asymptotic(p: &Params) -> f64 {
    let (e, v0) = (p.energy_ev, p.v0_ev);
    let kappa = decay_kappa(p).unwrap_or(0.0);
    (16.0 * e * (v0 - e) / (v0 * v0)).log10() - 2.0 * kappa * p.thickness_nm / LN_10
}

/// log₁₀ T numéricamente estable: usa la forma asintótica cuando κL > 20
/// (error relativo < 1e-17) y la fórmula directa en otro caso.
/// Así se representan sin problema valores como T ~ 10⁻⁴⁰.
pub fn log10_transmission(p: &Params) -> f64 {
    match decay_kappa(p) {
        Some(kappa) if kappa * p.thickness_nm > 20.0 => log10_transmission_asymptotic(p),
        _ => transmission(p).log10(),
    }
}

/// Aproximación WKB / barrera opaca: log₁₀ T ≈ −2κL / ln 10 (0 si E ≥ V₀).
pub fn log10_transmission_wkb(p: &Params) -> f64 {
    decay_kappa(p).map_or(0.0, |kappa| -2.0 * kappa * p.thickness_nm / LN_10)
}

/// Transmisión promediada sobre las energías de un paquete gaussiano de ancho σ (nm):
/// T_prom = ∫ w(k) T(C k²) dk / ∫ w(k) dk,  w(k) ∝ exp(−2σ²(k − k₀)²),  k > 0.
/// Se integra con la regla de Simpson (2000 subintervalos) en k₀ ± 4/σ.
pub fn energy_averaged_transmission(p: &Params, sigma_nm: f64) -> f64 {
    let c = p.c();
    let k0 = (p.energy_ev / c).sqrt();
    let (a, b) = ((k0 - 4.0 / sigma_nm).max(1e-6), k0 + 4.0 / sigma_nm);
    let n = 2000;
    let h = (b - a) / n as f64;
    let (mut num, mut den) = (0.0, 0.0);
    for i in 0..=n {
        let k = a + i as f64 * h;
        // Pesos de Simpson: 1, 4, 2, 4, ..., 2, 4, 1
        let simpson = if i == 0 || i == n {
            1.0
        } else if i % 2 == 1 {
            4.0
        } else {
            2.0
        };
        let w = simpson * (-2.0 * sigma_nm * sigma_nm * (k - k0).powi(2)).exp();
        num += w * transmission(&Params { energy_ev: c * k * k, ..*p });
        den += w;
    }
    num / den
}

/// Función de onda estacionaria exacta, normalizada para que la onda
/// incidente tenga amplitud 1:
/// - I   (x < 0):     ψ = e^{ikx} + r e^{−ikx}
/// - II  (0 ≤ x ≤ L): solución de ψ'' = κ²ψ
/// - III (x > L):     ψ = t e^{ik(x−L)}
///
/// Se calcula propagando hacia atrás desde el lado transmitido, que es estable
/// aunque e^{κL} ~ 10²⁰ (un sistema 4×4 perdería precisión).
#[derive(Debug, Clone, Copy)]
pub struct Stationary {
    k: f64,
    kappa: Complex64,
    l: f64,
    /// Amplitud incidente A antes de normalizar (t = 1/A).
    a: Complex64,
    /// Amplitud reflejada B antes de normalizar (r = B/A).
    b: Complex64,
}

impl Stationary {
    /// Construye la solución para los parámetros dados (unidades nm, eV).
    pub fn new(p: &Params) -> Self {
        let c = p.c();
        let k = (p.energy_ev / c).sqrt();
        // κ complejo: real si E < V₀, imaginario puro si E > V₀.
        let kappa = (Complex64::new(p.v0_ev - p.energy_ev, 0.0) / c).sqrt();
        let mut s = Self { k, kappa, l: p.thickness_nm, a: 1.0.into(), b: 0.0.into() };
        // Valores sin normalizar en x = 0: ψ₀ y ψ₀'
        let (psi0, dpsi0) = s.inside_raw(0.0);
        let ik = Complex64::new(0.0, k);
        s.a = (psi0 + dpsi0 / ik) / 2.0;
        s.b = (psi0 - dpsi0 / ik) / 2.0;
        s
    }

    /// Amplitud de transmisión t = 1/A (|t|² = T).
    pub fn t(&self) -> Complex64 {
        1.0 / self.a
    }

    /// Amplitud de reflexión r = B/A (|r|² = R).
    pub fn r(&self) -> Complex64 {
        self.b / self.a
    }

    /// ψ_II y ψ_II' sin normalizar, con ψ(L) = 1 y ψ'(L) = ik:
    /// ψ = cosh(κs) + (ik/κ) sinh(κs),  ψ' = κ sinh(κs) + ik cosh(κs),  s = x − L.
    fn inside_raw(&self, x: f64) -> (Complex64, Complex64) {
        let s = x - self.l;
        let ik = Complex64::new(0.0, self.k);
        let ks = self.kappa * s;
        let (ch, sh) = (ks.cosh(), ks.sinh());
        // Límite κ → 0: (ik/κ) sinh(κs) → ik·s
        let ratio = if self.kappa.norm() < 1e-9 { ik * s } else { ik / self.kappa * sh };
        (ch + ratio, self.kappa * sh + ik * ch)
    }

    /// Región I: (ψ, ψ') = (e^{ikx} + r e^{−ikx}, ik(e^{ikx} − r e^{−ikx})).
    pub fn region_i(&self, x: f64) -> (Complex64, Complex64) {
        let ik = Complex64::new(0.0, self.k);
        let (inc, refl) = ((ik * x).exp(), self.r() * (-ik * x).exp());
        (inc + refl, ik * (inc - refl))
    }

    /// Región II (dentro del óxido), normalizada por A.
    pub fn region_ii(&self, x: f64) -> (Complex64, Complex64) {
        let (psi, dpsi) = self.inside_raw(x);
        (psi / self.a, dpsi / self.a)
    }

    /// Región III: (ψ, ψ') = (t e^{ik(x−L)}, ik t e^{ik(x−L)}).
    pub fn region_iii(&self, x: f64) -> (Complex64, Complex64) {
        let ik = Complex64::new(0.0, self.k);
        let psi = self.t() * (ik * (x - self.l)).exp();
        (psi, ik * psi)
    }

    /// ψ(x) en cualquier punto, eligiendo la región que corresponde.
    pub fn psi(&self, x: f64) -> Complex64 {
        if x < 0.0 {
            self.region_i(x).0
        } else if x <= self.l {
            self.region_ii(x).0
        } else {
            self.region_iii(x).0
        }
    }

    /// log₁₀ |ψ(x)|² (lo que se grafica en la vista de celdas).
    pub fn log10_density(&self, x: f64) -> f64 {
        self.psi(x).norm_sqr().log10()
    }
}
