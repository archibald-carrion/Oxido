//! Pruebas de validación de la física.

use approx::assert_abs_diff_eq;
use oxido::physics::Params;
use oxido::physics::barrier::*;
use oxido::physics::wavepacket::{SimConfig, Simulation};

/// Generador lineal congruencial simple (semilla fija), valores en [0, 1).
struct Lcg(u64);
impl Lcg {
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
}

fn flash() -> Params {
    Params::default()
}

/// Parámetros con E = V₀/2 y grosor tal que κL = `kl`.
fn with_kappa_l(kl: f64) -> Params {
    let mut p = Params { thickness_nm: 1.0, v0_ev: 2.0, energy_ev: 1.0, m_ratio: 0.42 };
    p.thickness_nm = kl / decay_kappa(&p).unwrap();
    p
}

#[test]
fn t01_textbook_check() {
    let t = transmission(&with_kappa_l(1.0));
    assert_abs_diff_eq!(t, 1.0 / (1.0 + 1f64.sinh().powi(2)), epsilon = 1e-12);
    assert_abs_diff_eq!(t, 0.41997, epsilon = 1e-5);
}

#[test]
fn t02_default_flash_cell() {
    let log_t = log10_transmission(&flash());
    println!("log10 T (L = 8 nm, celda flash real) = {log_t:.4}");
    assert!((-41.5..=-39.5).contains(&log_t));
}

#[test]
fn t03_log_form_continuity() {
    let p = with_kappa_l(20.0);
    assert_abs_diff_eq!(transmission(&p).log10(), log10_transmission_asymptotic(&p), epsilon = 1e-9);
}

#[test]
fn t04_stationary_matches_closed_form() {
    let mut rng = Lcg(12345);
    for _ in 0..50 {
        let p = Params {
            thickness_nm: 0.2 + 9.8 * rng.next(),
            v0_ev: 0.5 + 4.5 * rng.next(),
            energy_ev: 0.01 + 5.99 * rng.next(),
            m_ratio: 0.1 + 0.9 * rng.next(),
        };
        let s = Stationary::new(&p);
        let (t2, r2) = (s.t().norm_sqr(), s.r().norm_sqr());
        // Error relativo 1e-9 en T ⇔ diferencia de 1e-9 en ln T.
        assert_abs_diff_eq!(t2.ln(), log10_transmission(&p) * std::f64::consts::LN_10, epsilon = 1e-9);
        if t2 > 1e-12 {
            assert_abs_diff_eq!(r2 + t2, 1.0, epsilon = 1e-9);
        }
    }
}

#[test]
fn t05_continuity_at_edges() {
    for p in [flash(), with_kappa_l(1.0), Params { energy_ev: 4.0, thickness_nm: 1.0, ..flash() }] {
        let s = Stationary::new(&p);
        let l = p.thickness_nm;
        let pairs = [(s.region_i(0.0), s.region_ii(0.0)), (s.region_ii(l), s.region_iii(l))];
        for ((a, da), (b, db)) in pairs {
            assert!((a - b).norm() <= 1e-9 * a.norm().max(b.norm()));
            assert!((da - db).norm() <= 1e-9 * da.norm().max(db.norm()));
        }
    }
}

#[test]
fn t06_above_barrier_resonance() {
    let mut p = Params { thickness_nm: 1.0, v0_ev: 3.15, energy_ev: 4.0, m_ratio: 0.42 };
    let q = ((p.energy_ev - p.v0_ev) / p.c()).sqrt();
    p.thickness_nm = std::f64::consts::PI / q;
    assert_abs_diff_eq!(transmission(&p), 1.0, epsilon = 1e-9);
}

fn free_config() -> SimConfig {
    let p = Params { energy_ev: 0.1, ..flash() };
    SimConfig { with_barrier: false, with_cap: false, x0_nm: -5.0, ..SimConfig::new(p) }
}

#[test]
fn t07_crank_nicolson_unitarity() {
    let mut sim = Simulation::new(free_config());
    sim.advance(5000);
    let norm = sim.observables().total;
    println!("norma tras 5000 pasos: {norm:.15}");
    assert!((norm - 1.0).abs() < 1e-10);
}

#[test]
fn t08_free_spreading() {
    let config = free_config();
    let mut sim = Simulation::new(config);
    sim.advance((30.0 / config.dt_fs).round() as usize);
    let (s0, t) = (config.sigma_nm, sim.time_fs);
    let c = config.params.c();
    let expected = s0 * (1.0 + (c * t / (oxido::physics::constants::HBAR * s0 * s0)).powi(2)).sqrt();
    let (_, width) = sim.mean_and_width();
    println!("σ(30 fs): simulado = {width:.5} nm, teórico = {expected:.5} nm");
    assert!((width / expected - 1.0).abs() < 0.01);
}

#[test]
fn t09_wavepacket_matches_energy_average() {
    let p = Params { thickness_nm: 0.5, v0_ev: 1.0, energy_ev: 0.5, m_ratio: 0.42 };
    let mut sim = Simulation::new(SimConfig { sigma_nm: 4.0, ..SimConfig::new(p) });
    while sim.measured.is_none() && sim.time_fs < 400.0 {
        sim.advance(100);
    }
    let measured = sim.measured.expect("la interacción debió terminar");
    println!("T medido = {measured:.6}, T_prom = {:.6}, t = {:.1} fs", sim.t_avg, sim.time_fs);
    assert!((measured / sim.t_avg - 1.0).abs() < 0.03);
}

#[test]
fn t10_monotonic_in_thickness() {
    let mut prev = f64::INFINITY;
    for i in 0..=500 {
        let log_t = log10_transmission(&flash().with_thickness(0.2 + 9.8 * i as f64 / 500.0));
        assert!(log_t < prev);
        prev = log_t;
    }
}
