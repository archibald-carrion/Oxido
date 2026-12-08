//! Simulación temporal de un paquete gaussiano que choca con el óxido:
//! malla, potencial (barrera + potencial absorbente), estado inicial y observables.

use super::Params;
use super::barrier::{energy_averaged_transmission, transmission};
use super::constants::HBAR;
use super::solver::CrankNicolson;
use num_complex::Complex64;
use std::f64::consts::PI;

/// Extremos de la malla (nm) y número de puntos.
pub const X_MIN: f64 = -40.0;
pub const X_MAX: f64 = 40.0;
pub const N_POINTS: usize = 4096;
/// Potencial absorbente (CAP): empieza en |x| = 32 nm, ancho 8 nm, intensidad η = 0.5 eV.
pub const CAP_START: f64 = 32.0;
const CAP_WIDTH: f64 = 8.0;
const CAP_ETA: f64 = 0.5;
/// Distancia (nm) alrededor de la barrera que debe quedar vacía para dar
/// la interacción por terminada, y tiempo (fs) que debe mantenerse así.
const NEAR_NM: f64 = 5.0;
const QUIET_FS: f64 = 5.0;
const EMPTY: f64 = 1e-6;

/// Configuración de una simulación.
#[derive(Debug, Clone, Copy)]
pub struct SimConfig {
    pub params: Params,
    /// Ancho inicial σ del paquete (nm).
    pub sigma_nm: f64,
    /// Posición inicial x₀ del centro (nm).
    pub x0_nm: f64,
    /// Paso temporal (fs).
    pub dt_fs: f64,
    /// Incluir la barrera (las pruebas de propagación libre la quitan).
    pub with_barrier: bool,
    /// Incluir el potencial absorbente en los bordes.
    pub with_cap: bool,
}

impl SimConfig {
    /// Valores por defecto: σ = 3 nm, x₀ = −15 nm, dt = 0.02 fs, con barrera y CAP.
    pub fn new(params: Params) -> Self {
        Self { params, sigma_nm: 3.0, x0_nm: -15.0, dt_fs: 0.02, with_barrier: true, with_cap: true }
    }
}

/// Probabilidades por región (todas adimensionales).
#[derive(Debug, Clone, Copy, Default)]
pub struct Observables {
    pub reflected: f64,
    pub barrier: f64,
    pub transmitted: f64,
    pub total: f64,
}

/// Estado completo de la simulación.
pub struct Simulation {
    pub config: SimConfig,
    /// Posiciones de la malla (nm).
    pub x: Vec<f64>,
    pub dx: f64,
    /// ψ(x, t) en la malla.
    pub psi: Vec<Complex64>,
    /// Parte absorbente W(x) ≥ 0 del potencial, V_abs = −iW (eV).
    absorb: Vec<f64>,
    cn: CrankNicolson,
    /// Tiempo simulado (fs).
    pub time_fs: f64,
    absorbed_left: f64,
    absorbed_right: f64,
    quiet_fs: f64,
    /// Transmisión medida, congelada cuando termina la interacción.
    pub measured: Option<f64>,
    /// Máximo de |ψ|² en t = 0 (para escalar la gráfica lineal).
    pub peak0: f64,
    /// T(E₀) analítico y T promediado sobre las energías del paquete.
    pub t_analytic: f64,
    pub t_avg: f64,
}

impl Simulation {
    /// Construye malla, potencial, integrador y paquete inicial.
    pub fn new(config: SimConfig) -> Self {
        let dx = (X_MAX - X_MIN) / (N_POINTS - 1) as f64;
        let x: Vec<f64> = (0..N_POINTS).map(|j| X_MIN + j as f64 * dx).collect();
        let p = &config.params;
        let barrier = |xj: f64| match config.with_barrier {
            true => p.v0_ev * barrier_fraction(xj, dx, p.thickness_nm),
            false => 0.0,
        };
        let absorb: Vec<f64> = x.iter().map(|&xj| cap(xj, config.with_cap)).collect();
        let v: Vec<Complex64> =
            x.iter().zip(&absorb).map(|(&xj, &w)| Complex64::new(barrier(xj), -w)).collect();
        let cn = CrankNicolson::new(&v, dx, config.dt_fs, p.c());
        let psi = gaussian(&x, config.x0_nm, config.sigma_nm, (p.energy_ev / p.c()).sqrt());
        let peak0 = psi.iter().map(|z| z.norm_sqr()).fold(0.0, f64::max);
        Self {
            x,
            dx,
            psi,
            absorb,
            cn,
            time_fs: 0.0,
            absorbed_left: 0.0,
            absorbed_right: 0.0,
            quiet_fs: 0.0,
            measured: None,
            peak0,
            t_analytic: transmission(p),
            t_avg: energy_averaged_transmission(p, config.sigma_nm),
            config,
        }
    }

    /// Vuelve al estado inicial con la misma configuración.
    pub fn reset(&mut self) {
        *self = Self::new(self.config);
    }

    /// Avanza `steps` pasos de Crank–Nicolson.
    pub fn advance(&mut self, steps: usize) {
        for _ in 0..steps {
            self.step();
        }
    }

    /// Un paso: integra ψ, acumula la probabilidad absorbida en cada borde
    /// (dN/dt = −(2/ħ) ∫ W|ψ|² dx, regla del trapecio en el tiempo) y
    /// comprueba si la interacción con la barrera ya terminó.
    fn step(&mut self) {
        let dt = self.config.dt_fs;
        let before = self.absorption_rates();
        self.cn.step(&mut self.psi);
        let after = self.absorption_rates();
        self.absorbed_left += 0.5 * dt * (before.0 + after.0);
        self.absorbed_right += 0.5 * dt * (before.1 + after.1);
        self.time_fs += dt;

        let l = self.config.params.thickness_nm;
        // Incluye la barrera, así que también garantiza P_barrera < 1e-6.
        let near = self.integrate(|x| x >= -NEAR_NM && x <= l + NEAR_NM);
        self.quiet_fs = if near < EMPTY { self.quiet_fs + dt } else { 0.0 };
        if self.measured.is_none() && self.quiet_fs > QUIET_FS {
            self.measured = Some(self.observables().transmitted);
        }
    }

    /// Tasa de absorción (2/ħ) ∫ W|ψ|² dx en el borde izquierdo y derecho (fs⁻¹).
    fn absorption_rates(&self) -> (f64, f64) {
        let (mut left, mut right) = (0.0, 0.0);
        for ((&x, &w), z) in self.x.iter().zip(&self.absorb).zip(&self.psi) {
            if w > 0.0 {
                let r = 2.0 / HBAR * w * z.norm_sqr() * self.dx;
                if x < 0.0 { left += r } else { right += r }
            }
        }
        (left, right)
    }

    /// ∫ |ψ|² dx sobre los puntos que cumplen `inside`.
    fn integrate(&self, inside: impl Fn(f64) -> bool) -> f64 {
        let sum: f64 =
            self.x.iter().zip(&self.psi).filter(|(x, _)| inside(**x)).map(|(_, z)| z.norm_sqr()).sum();
        sum * self.dx
    }

    /// Probabilidad reflejada, dentro de la barrera y transmitida (incluye
    /// lo ya absorbido por cada borde) y la suma total (debe ser ≈ 1).
    pub fn observables(&self) -> Observables {
        let l = self.config.params.thickness_nm;
        let reflected = self.integrate(|x| x < 0.0) + self.absorbed_left;
        let barrier = self.integrate(|x| (0.0..=l).contains(&x));
        let transmitted = self.integrate(|x| x > l) + self.absorbed_right;
        Observables { reflected, barrier, transmitted, total: reflected + barrier + transmitted }
    }

    /// Posición media ⟨x⟩ y ancho √(⟨x²⟩ − ⟨x⟩²) del paquete (nm).
    pub fn mean_and_width(&self) -> (f64, f64) {
        let norm = self.integrate(|_| true);
        let moment = |n: i32| -> f64 {
            self.x.iter().zip(&self.psi).map(|(x, z)| x.powi(n) * z.norm_sqr()).sum::<f64>() * self.dx / norm
        };
        let mean = moment(1);
        (mean, (moment(2) - mean * mean).sqrt())
    }
}

/// Fracción de la celda [x − dx/2, x + dx/2] que cae dentro de [0, L].
/// Promediar el potencial por celda hace que el grosor efectivo sea exactamente L
/// aunque los bordes no coincidan con la malla.
fn barrier_fraction(x: f64, dx: f64, l: f64) -> f64 {
    let overlap = (x + dx / 2.0).min(l) - (x - dx / 2.0).max(0.0);
    (overlap / dx).clamp(0.0, 1.0)
}

/// Parte absorbente W(x) = η ((|x| − x_a)/w)² para |x| > x_a (eV), 0 en otro caso.
fn cap(x: f64, enabled: bool) -> f64 {
    match enabled && x.abs() > CAP_START {
        true => CAP_ETA * ((x.abs() - CAP_START) / CAP_WIDTH).powi(2),
        false => 0.0,
    }
}

/// Paquete gaussiano normalizado:
/// ψ(x, 0) = (2πσ²)^(−1/4) exp(−(x − x₀)²/(4σ²)) exp(i k₀ x).
fn gaussian(x: &[f64], x0: f64, sigma: f64, k0: f64) -> Vec<Complex64> {
    let norm = (2.0 * PI * sigma * sigma).powf(-0.25);
    x.iter()
        .map(|&xj| {
            let envelope = norm * (-(xj - x0).powi(2) / (4.0 * sigma * sigma)).exp();
            Complex64::from_polar(envelope, k0 * xj)
        })
        .collect()
}
