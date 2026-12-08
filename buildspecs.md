# Build spec: `oxido` — a Rust TUI that simulates quantum tunneling through the oxide of a flash memory cell
 
> **For Claude Code.** This document is the complete specification for a final project in a
> *Quantum Mechanics for Computer Science* course (PF3129). Read the whole document before
> writing code. Follow it closely; where something is not specified, choose the simplest
> option that keeps the physics correct and the code readable. The student must be able to
> explain every part of the code, so **clarity beats cleverness**.
 
---
 
## 0. Summary in one paragraph
 
Build a terminal application in Rust (`ratatui` + `crossterm`) that shows **why memory cells
cannot be shrunk indefinitely**: an electron trapped on the floating gate of a flash cell (the
kind of cell in the SPI NOR chip that stores a computer's BIOS/UEFI firmware) is separated from
the substrate by a thin silicon-dioxide barrier. Classically it can never cross. Quantum
mechanically it **tunnels**, and the probability grows *exponentially* as the oxide gets
thinner. The app has two views: (1) one large cell showing
the wavefunction decaying through the barrier, and (2) a real-time wavepacket simulation solving
the time-dependent Schrödinger equation with Crank–Nicolson. (A former "sweep" view plotting T vs.
thickness was removed; the trend is available as CSV from `oxido sweep`, see §6.) All physics
is implemented from scratch (no numerical libraries beyond complex numbers).
 
**Name pun (keep it):** the crate is called `oxido`. In Spanish *óxido* means both "rust" (the
language) and "oxide" (the SiO₂ barrier).
 
---
 
## 1. Scope
 
### In scope
- One physical problem: an electron hitting a **rectangular potential barrier** (the tunnel oxide).
- Analytic transmission coefficient T(E, L, V₀).
- Stationary (time-independent) wavefunction through the barrier, computed exactly.
- Time-dependent simulation of a Gaussian wavepacket (Crank–Nicolson).
- Interactive keyboard controls for thickness, barrier height, electron energy, effective mass.
- A headless **snapshot mode** to render each view to an image for the report.
- A CSV export of the thickness sweep for the report (command line only, `oxido sweep`).
- Unit tests that validate the physics.
 
### Out of scope (do NOT implement)
- Applied voltage / triangular barriers / Fowler–Nordheim tunneling.
- Retention-time estimates, SPI commands, flash protocols, firmware interaction.
- Multithreading, networking, GPU, config files, plugins. Keep it a single focused binary.
- Position-dependent effective mass (use a single effective mass everywhere; documented
  as a model simplification).
 
---
 
## 2. Physics background (so the implementation choices make sense)
 
### 2.1 The physical picture
- A flash cell is a transistor with an extra **floating gate**, fully surrounded by insulator.
  Electrons stored on it define the bit.
- Below the floating gate is the **tunnel oxide** (SiO₂), typically about 8–10 nm thick in
  floating-gate NOR flash.
- The oxide is an energy barrier of height **V₀ ≈ 3.15 eV** above the electron's energy band
  edge (Si/SiO₂ conduction band offset, literature range ≈ 3.1–3.2 eV).
- The electron's **effective mass in SiO₂** is **m\* ≈ 0.42 mₑ** (literature range ≈ 0.4–0.5 mₑ).
- The electron's kinetic energy E is small compared with V₀ (default **E = 0.10 eV**).
- Classically: E < V₀ ⇒ transmission = 0 exactly. Quantum mechanically: T > 0, decaying like
  e^(−2κL). Thinner oxide ⇒ exponentially more leakage ⇒ cells can't shrink forever.
 
### 2.2 Units used everywhere in the code
Use **nm** for length, **eV** for energy, **fs** for time. Never mix in SI inside the solver.
 
| Constant | Value | Notes |
|---|---|---|
| ħ²/(2mₑ) | `0.0380998212` eV·nm² | free-electron kinetic constant |
| ħ | `0.6582119569` eV·fs | |
| `C(m*) = ħ²/(2 m*)` | `0.0380998212 / m_ratio` eV·nm² | m_ratio = m*/mₑ |
 
Put these in `src/physics/constants.rs` with doc comments and the source (CODATA 2018).
 
Wavenumbers:
- Outside the barrier: `k = sqrt(E / C)` (nm⁻¹)
- Inside the barrier: `κ = sqrt((V₀ − E) / C)` (nm⁻¹), complex in general (imaginary when E > V₀).
 
### 2.3 Analytic transmission coefficient (barrier occupying 0 ≤ x ≤ L)
For E < V₀:
 
```
T = 1 / ( 1 + V₀² sinh²(κL) / (4 E (V₀ − E)) )
```
 
For E > V₀ with q = sqrt((E − V₀)/C):
 
```
T = 1 / ( 1 + V₀² sin²(qL) / (4 E (E − V₀)) )
```
 
For E = V₀ (within 1e-12 eV): `T = 1 / (1 + V₀ L² / (4 C))`
(this equals 1/(1 + m V₀ L²/(2ħ²)) written with C).
 
**Numerical stability requirement:** T at realistic parameters is ~10⁻⁴⁰. Implement a
function that returns **log10(T)** directly:
- If E < V₀ and κL > 20: use the asymptotic form
  `log10 T = log10(16 E (V₀−E) / V₀²) − 2κL / ln(10)`
  (relative error < 1e-17 at κL > 20 because sinh(x) ≈ eˣ/2).
- Otherwise compute T directly and take log10.
- Provide both `transmission(params) -> f64` and `log10_transmission(params) -> f64`.
- Also provide the WKB/opaque-barrier approximation `log10 T_wkb = −2κL / ln(10)` to plot as a
  dashed comparison curve.
 
### 2.4 Exact stationary wavefunction (for the "cells" view)
Regions: I (x < 0) incident + reflected, II (0 ≤ x ≤ L) barrier, III (x > L) transmitted.
 
**Do not solve a 4×4 linear system** — it loses precision when e^(κL) ~ 10²⁰. Use
**backward propagation from the transmitted side**, which is stable:
 
1. Set the transmitted wave to unit amplitude: ψ_III(x) = e^(ik(x−L)). So ψ(L) = 1, ψ'(L) = ik.
2. Inside the barrier (exact solution of ψ'' = κ² ψ with those boundary values):
```
ψ_II(x) = cosh(κ(x−L)) + (ik/κ) sinh(κ(x−L))
```
   Use `num_complex::Complex64` for κ so the same formula works for E > V₀ (κ imaginary).
   Handle |κ| < 1e-9 with the limit `(ik/κ) sinh(κs) → ik·s`.
3. At x = 0 read ψ₀ = ψ_II(0), ψ₀' = ψ_II'(0) where
   `ψ_II'(x) = κ sinh(κ(x−L)) + ik cosh(κ(x−L))`.
4. Region I: ψ_I(x) = A e^(ikx) + B e^(−ikx) with
```
A = (ψ₀ + ψ₀'/(ik)) / 2      (incident amplitude)
B = (ψ₀ − ψ₀'/(ik)) / 2      (reflected amplitude)
```
5. Normalize everything by A so the incident amplitude is 1: t = 1/A, r = B/A.
   Then |t|² = T and |r|² = R, and R + T must equal 1 (test it).
 
Plot **log10 |ψ(x)|²** (linear plots are useless: the transmitted level is ~10⁻⁴⁰). On a log
scale the decay inside the barrier is a straight descending line and the transmitted level is a
flat line — this is the key visual of the project. Region I oscillates between (1−|r|)² and
(1+|r|)² because of interference; clamp the plot floor to keep it readable (see §5.2).
 
### 2.5 Time-dependent Schrödinger equation (for the "wavepacket" view)
 
```
iħ ∂ψ/∂t = −C ∂²ψ/∂x² + V(x) ψ
```
 
**Grid:** x ∈ [−40, 40] nm, N = 4096 points (dx ≈ 0.0195 nm). The barrier sits at
[0, L]. dx must resolve the thinnest barrier (≥ 10 points across 0.2 nm) and the wavelength.
 
**Initial state** (normalized Gaussian):
```
ψ(x,0) = (2πσ²)^(−1/4) · exp(−(x−x₀)²/(4σ²)) · exp(i k₀ x)
```
Defaults: x₀ = −15 nm, σ = 3.0 nm, k₀ = sqrt(E/C).
 
**Crank–Nicolson:** with H the finite-difference Hamiltonian
(diagonal `2C/dx² + V_j`, off-diagonals `−C/dx²`):
```
(I + i dt H / (2ħ)) ψⁿ⁺¹ = (I − i dt H / (2ħ)) ψⁿ
```
- Left matrix is complex tridiagonal and **constant** while parameters are unchanged:
  precompute the Thomas-algorithm forward-sweep coefficients once per parameter change; each
  step is then one RHS build + one back-substitution, O(N).
- dt default 0.02 fs. Steps per rendered frame: default 25 (adjustable with `,` and `.`).
- Implement the Thomas algorithm yourself in `solver.rs` (no linear-algebra crate). Comment it.
 
**Absorbing boundaries:** add a complex absorbing potential in the outer 8 nm on each side:
```
V_abs(x) = −i · η · ((|x| − x_a) / w)²   for |x| > x_a,  x_a = 32 nm, w = 8 nm, η = 0.5 eV
```
so waves leaving the box are absorbed instead of reflecting. Track the probability absorbed on
each side every step (norm lost inside the left vs. right CAP region) and add it to the
reflected / transmitted totals respectively.
 
**Observables shown live:**
- P_reflected = ∫_{x<0} |ψ|² dx + absorbed_left
- P_barrier   = ∫_{0≤x≤L} |ψ|² dx
- P_transmitted = ∫_{x>L} |ψ|² dx + absorbed_right
- Total (should stay ≈ 1; show it as a sanity indicator)
- Elapsed simulated time in fs
 
**Fair comparison with the analytic result:** a wavepacket is a superposition of energies, so
compare P_transmitted (after the packet has fully left the barrier) with the **energy-averaged**
analytic value:
```
T_avg = ∫ w(k) T(C k²) dk,   w(k) ∝ exp(−2σ²(k − k₀)²),  integrate k > 0 (Simpson, 2000 pts)
```
Display T(E₀), T_avg and the measured value side by side.
 
**Numerical floor (be honest in the UI):** double precision cannot resolve a transmitted part
below ~10⁻¹² of the incident packet; below that the "measured" number is round-off noise. If
T_avg < 1e-11, show the measured value as `< piso numérico` and a hint
(`usa la vista analítica`). The default preset for this view therefore uses a thin barrier.
 
---
 
## 3. Parameters, ranges and presets
 
| Parameter | Symbol | Default | Range | Step (normal / fine with Shift) |
|---|---|---|---|---|
| Oxide thickness | L | 8.0 nm | 0.2 – 10.0 nm | 0.1 / 0.01 |
| Barrier height | V₀ | 3.15 eV | 0.5 – 5.0 eV | 0.05 / 0.01 |
| Electron energy | E | 0.10 eV | 0.01 – 6.0 eV | 0.01 / 0.001 |
| Effective mass | m*/mₑ | 0.42 | 0.1 – 1.0 | preset cycle: 0.42 → 0.50 → 1.00 → 0.26 |
 
Presets (key `p` cycles, show the name in the status bar):
1. **"Celda flash real"** — L = 8 nm, V₀ = 3.15 eV, E = 0.10 eV, m* = 0.42.
2. **"Óxido ultradelgado"** — L = 1.0 nm, same otherwise.
3. **"Demo visible"** — L = 0.5 nm, V₀ = 1.0 eV, E = 0.5 eV, m* = 0.42 (transmission
   clearly visible in the wavepacket view, linear scale). **Default preset of the wavepacket tab
   when entered for the first time.**
4. **"Por encima de la barrera"** — E = 4.0 eV > V₀ (shows resonances; sanity case).
 
View 1 shows a single cell at the current L. Thickness comparison there is interactive: `f`
pins the current curve as a reference (see §5.2).
 
---
 
## 4. Architecture
 
### 4.1 Crates
Add with `cargo add` (latest stable versions; do not pin to old versions):
- `ratatui` (with default crossterm backend)
- `crossterm`
- `num-complex`
- `clap` (feature `derive`) for CLI flags
- `anyhow` for error handling in `main`
- dev-dependency: `approx` for float assertions
 
No numerical crates (no ndarray, nalgebra, etc.). The solver is the point of the project.
 
### 4.2 Module layout
```
oxido/
├── Cargo.toml
├── readme.txt                 # required deliverable (Spanish), see §9
├── src/
│   ├── main.rs                # CLI parsing, terminal setup/teardown, panic hook, run loop
│   ├── app.rs                 # App state, parameter struct, input handling, tab logic
│   ├── physics/
│   │   ├── mod.rs
│   │   ├── constants.rs       # ħ, ħ²/2mₑ, C(m*)
│   │   ├── barrier.rs         # T, log10 T, WKB, stationary ψ(x), R+T, energy-averaged T
│   │   ├── solver.rs          # Thomas algorithm + Crank–Nicolson stepper
│   │   └── wavepacket.rs      # grid, potential (with CAP), init, observables
│   ├── ui/
│   │   ├── mod.rs             # top-level layout, tabs, status bar, help popup
│   │   ├── theme.rs           # colors and styles in one place
│   │   ├── cells.rs           # View 1: side-by-side cells
│   │   ├── packet.rs          # View 2: wavepacket animation
│   │   └── widgets.rs         # parameter gauges, stats panel, small helpers
│   └── snapshot.rs            # headless rendering to SVG/TXT for the report
└── tests/
    └── physics.rs             # integration tests (see §8)
```
 
### 4.3 Core types (suggested)
```rust
pub struct Params { pub thickness_nm: f64, pub v0_ev: f64, pub energy_ev: f64, pub m_ratio: f64 }
pub enum Tab { Cells, Packet }
pub struct App {
    pub params: Params,
    pub tab: Tab,
    pub log_scale: bool,          // packet view: linear or log |ψ|²
    pub running: bool,            // packet animation play/pause
    pub show_help: bool,
    pub preset_index: usize,
    pub sim: Simulation,          // owns grid, ψ, precomputed CN coefficients, observables
    pub pinned: Option<Params>,   // cell view: reference curve pinned with `f`
    pub should_quit: bool,
}
```
Any parameter change → mark caches dirty → recompute lazily on next draw; for the packet view
a parameter change **resets** the simulation (rebuild potential, CN coefficients, initial ψ).
 
### 4.4 Main loop
- Enter alternate screen + raw mode; install a panic hook that restores the terminal first.
- Loop: draw → `event::poll(16 ms)` → handle key/mouse/resize → if packet tab and running,
  advance `steps_per_frame` CN steps.
- Target ~60 fps; the CN step on 4096 points is microseconds, so this is easily met.
- Minimum terminal size 100×30. If smaller, render only a centered message:
  `Terminal muy pequeña: mínimo 100×30 (actual W×H)`.
 
---
 
## 5. User interface
 
### 5.1 Global layout
```
┌ óxido · túnel cuántico en una celda flash ─────────────────────── [1] Celda [2] Paquete ┐
│                                                                │  PARÁMETROS               │
│                                                                │  Grosor L   ████░░ 8.00 nm│
│                    MAIN PLOT AREA (view-specific)              │  Barrera V₀ ███░░ 3.15 eV │
│                                                                │  Energía E  █░░░░ 0.100 eV│
│                                                                │  Masa m*    0.42 mₑ       │
│                                                                │───────────────────────────│
│                                                                │  RESULTADOS               │
│                                                                │  T = 2.4 × 10⁻⁴¹          │
│                                                                │  ≈ 1 en 10⁴¹ intentos     │
│                                                                │  Clásico: T = 0           │
│                                                                │  −1 nm ⇒ ×10⁵·⁰ más túnel │
├────────────────────────────────────────────────────────────────┴───────────────────────────┤
│ Preset: Celda flash real │ ←/→ grosor  ↑/↓ energía  PgUp/PgDn barrera  m masa  p preset  ? ayuda  q salir │
└────────────────────────────────────────────────────────────────────────────────────────────┘
```
- Right sidebar: fixed width ~32 columns. Main area takes the rest.
- Gauges show the parameter's position within its range (ratatui `Gauge` or `LineGauge`).
- **"−1 nm ⇒ ×10^X más túnel"** is the headline number of the project:
  X = log10 T(L − 1 nm) − log10 T(L) (computed exactly, not approximated). Highlight it.
- Format numbers like `2.4 × 10⁻⁴¹` using Unicode superscripts (write a small helper).
- **All UI text in Spanish** (the report is in Spanish). Code identifiers in English; code
  comments and doc comments in **Spanish**, since the code is pasted into the report.
 
### 5.2 View 1 — "Celda" (anatomy of one tunneling event)
Each view has a distinct job: view 1 explains the quantum mechanics of one tunneling event
(and, with `f`, how thickness changes it); view 2 shows the dynamics. (An earlier version of
this spec used 4 side-by-side cells; it was dropped because four panels in a terminal leave
each ~12–25 columns: coarse curves, no room for labels. A separate T-vs-thickness view was
later removed too: the pinned comparison and the `−1 nm ⇒ ×10^X` headline carry that message.)
- **One large `Canvas`** (`Marker::Braille`) over the whole main area, titled
  `Celda: L = 8.00 nm` (plus `· fijada (gris): L = … nm` when a reference is pinned).
  - x range: −m to L_max + m, with L_max the larger of the current and pinned thickness and
    m = max(1 nm, 0.35·L_max).
  - y axis: log10 |ψ|², from +1 down to a floor 5 decades below the smallest log10 T shown,
    rounded to a multiple of 10 (between −10 and −150). Labels `10⁰`, `10⁻¹⁰`, … drawn in a
    6-column gutter to the left of the canvas so they never cover the curve.
  - Barrier region shaded (background color of the cells) behind the curve.
  - log10 |ψ(x)|² from §2.4, ≥ 800 samples, colored by region (incident cyan, barrier rose,
    transmitted amber).
  - Two label rows under the plot, centered under each region: `incidente / + reflejada`,
    `óxido / (barrera)`, `transmitida`.
- **Data panel beside the plot:** in this view the sidebar's results block becomes
  `DATOS DE LA CELDA` (reusing the sidebar keeps the plot wide at 100 columns):
  - classical prediction (`Clásico: T = 0 (nunca cruza)`, or `T = 1` if E > V₀)
  - the headline `−1 nm ⇒ ×10^X más túnel` (§5.1)
  - k = √(E/C) outside and κ = √((V₀−E)/C) inside the barrier (nm⁻¹)
  - decay length δ = 1/κ and L/δ (how many decay lengths fit in the oxide)
  - |r|² = R, |t|² = T, and the check `R + T = 1.000000000`
  - if pinned: the pinned L and T, and `actual / fijada = ×10^X`
- **Interactive comparison:** key `f` ("fijar") pins the current parameters; their curve is
  drawn in dim gray underneath (with a dotted line at the pinned barrier edge) while the live
  curve is drawn on top. Changing the thickness shows the new plateau rising above the old
  one. `f` again unpins. Snapshot flag `--pin L` produces e.g. 8 nm pinned vs 3 nm live.
- Caption at the bottom of the view (wrapped):
  `Escala log: dentro del óxido |ψ|² cae en línea recta (decaimiento exponencial). f fija la
  curva actual para compararla con otro grosor.`

### 5.3 View 2 — "Paquete" (wavepacket animation)
- Main area split vertically: plot (≈80%) + observables bar (≈20%).
- Plot: `Canvas` with braille markers, x ∈ [−32, 32] nm (hide the CAP regions).
  - Linear mode (default): |ψ(x,t)|² normalized so the initial peak is at 80% of plot height.
  - Log mode (`l` key): log10 |ψ|² from −14 to 0, and draw a dashed horizontal line at the
    numerical floor (−12) labelled `piso numérico`.
  - Barrier drawn as a shaded rectangle whose height is V₀ scaled to the plot (show `V₀ = …`
    label); the electron energy E drawn as a thin horizontal line across the plot
    (`E = …`), so E < V₀ is visually obvious.
  - Color the curve by region: left of barrier one color, inside barrier warning color,
    right of barrier accent color (draw as three separate point sets).
- Observables bar (three horizontal bars + text):
  `Reflejado 97.3%  ███████████████▌` / `En barrera 0.1%` / `Transmitido 2.6%  ▌`
  plus `t = 52.4 fs   Norma total = 1.000000`.
  Plus a comparison line: `T(E₀) analítico = …   T promedio paquete = …   medido = …`.
- Keys: `space` play/pause, `r` reset, `l` toggle log scale, `,` / `.` fewer/more steps per frame
  (range 1–200, shown in the status bar).
- When the packet has left the interaction region (P_barrier < 1e-6 and no probability within
  ±5 nm of the barrier for more than 5 fs), show `✓ interacción completada` and freeze the
  measured value (keep animating until the user pauses or resets).
 
### 5.4 Help popup (`?` or `h`)
Centered modal (`Clear` + bordered `Paragraph`) listing all keys, plus a 3-line physics reminder:
```
Clásicamente: E < V₀ ⇒ el electrón nunca cruza.
Cuánticamente: ψ decae como e^(−κx) dentro del óxido y sobrevive al otro lado.
T ≈ e^(−2κL): adelgazar el óxido aumenta exponencialmente la fuga.
```
Esc or `?` closes it.
 
### 5.5 Key map (complete)
| Key | Action |
|---|---|
| `1` `2` / `Tab` / `Shift+Tab` | switch view |
| `←` `→` | thickness −/+ (Shift: fine step) |
| `↑` `↓` | energy +/− (Shift: fine step) |
| `PgUp` `PgDn` | barrier height +/− (Shift: fine step) |
| `m` | cycle effective mass presets |
| `p` | cycle presets |
| `space` | play/pause (packet view) |
| `r` | reset simulation (packet view) / reset parameters to preset (other views) |
| `l` | toggle linear/log scale (packet view) |
| `,` `.` | steps per frame −/+ (packet view) |
| `f` | pin / unpin the current curve as a reference (cell view) |
| `?` / `h` | help popup |
| `q` / `Esc` / `Ctrl+C` | quit (Esc closes popup first) |
 
Mouse (enable capture): clicking a tab title switches tabs; scroll wheel over the sidebar adjusts
the thickness. Keep mouse support minimal and robust.
 
### 5.6 Theme (`theme.rs`)
Dark, modern, high-contrast; define every color once:
- background: terminal default (do not paint a background color)
- primary curve: cyan `#4FD1C5`
- secondary/WKB: violet `#B794F4`
- accent/highlight/current value: amber `#F6AD55`
- barrier fill: dim slate `#4A5568`
- warning (inside barrier): rose `#FC8181`
- text dim: gray `#A0AEC0`
- borders: rounded (`BorderType::Rounded`)
Use `Color::Rgb`; if the terminal lacks truecolor this still degrades acceptably.
 
---
 
## 6. CLI
 
```
oxido                         # launches the TUI (default)
oxido --tab packet            # start in a given tab: cells | packet
oxido --thickness 3.0 --energy 0.1 --barrier 3.15 --mass 0.42
oxido sweep --csv barrido.csv # print/export the thickness sweep without the TUI
oxido snapshot --tab cells --width 140 --height 42 --out cells.svg [--steps 3000]
```
- `snapshot` renders a view **headlessly** using ratatui's `TestBackend`, then converts the
  resulting buffer (cells with fg/bg colors and modifiers) to an **SVG** (monospace text,
  one `<tspan>` per run of same-styled characters, dark background `#1A202C`). For the packet
  view, `--steps N` advances the simulation N steps before rendering. Also support `--out x.txt`
  (plain text). This lets the report screenshots be regenerated reproducibly.
- Document in readme that real terminal screenshots are preferred for "software corriendo";
  snapshot mode is the reproducible backup. To convert SVG → PNG: `rsvg-convert -o x.png x.svg`.
 
---
 
## 7. Code quality requirements
- `cargo fmt` clean, `cargo clippy -- -D warnings` clean.
- No `unwrap()` in non-test code except where provably safe (comment why).
- Every physics function has a Spanish doc comment stating the formula it implements (in plain
  text or LaTeX-like notation) and its units.
- Keep functions short; the student will paste code into the report. Target < 1500 lines total
  (excluding tests).
- Release profile: `opt-level = 3`, `lto = "thin"`.
 
---
 
## 8. Tests (`tests/physics.rs` + unit tests where natural)
All must pass with `cargo test`.
 
1. **Textbook check:** E = V₀/2 and κL = 1 ⇒ T = 1/(1 + sinh²(1)) = 0.41997 (±1e-5).
2. **Default flash cell:** L = 8 nm, V₀ = 3.15, E = 0.10, m* = 0.42 ⇒ log10 T ∈ [−41.5, −39.5]
   (exact value ≈ −40.6; print it in the test output).
3. **Log form continuity:** at κL = 20, direct and asymptotic log10 T agree within 1e-9.
4. **Stationary solution consistency:** for 50 random parameter sets (fixed seed, simple LCG —
   no `rand` crate needed) with L ∈ [0.2, 10]: |t|² from §2.4 matches the closed-form T to
   relative 1e-9 (compare in log space), and |r|² + |t|² = 1 within 1e-9 whenever T > 1e-12.
5. **Continuity:** ψ and ψ' are continuous at x = 0 and x = L (relative 1e-9).
6. **Above-barrier resonance:** E > V₀ with qL = π ⇒ T = 1 (±1e-9).
7. **CN unitarity:** with CAP disabled and no barrier, norm after 5000 steps differs from 1 by
   < 1e-10.
8. **Free spreading:** with no barrier and no CAP, the packet width after t = 30 fs matches
   σ(t) = σ₀ sqrt(1 + (ħ t / (2 m σ₀²))²) within 1% (in code units: ħ/(2m) = C/ħ, so
   σ(t) = σ₀ sqrt(1 + (C t/(ħ σ₀²))²)).
9. **Wavepacket vs analytic:** "Demo visible" preset, σ = 4 nm; after the interaction completes,
   measured P_transmitted agrees with T_avg within 3%.
10. **Monotonicity:** log10 T is strictly decreasing in L for E < V₀.
 
---
 
## 9. `readme.txt` (required deliverable — write it in Spanish, plain text)
Must contain, concisely:
1. Qué es el programa (2–3 líneas).
2. Requisitos: Rust estable (instalado con rustup, versión mínima que compile el proyecto —
   check and state it), una terminal con soporte de color verdadero y fuente Unicode
   (Windows Terminal, iTerm2, GNOME Terminal, Alacritty, kitty…), Linux/macOS/Windows.
3. Instalación y ejecución:
```
cd oxido
cargo build --release
cargo run --release
```
4. Ejecutar pruebas: `cargo test`.
5. Tabla de teclas (copy of §5.5, in Spanish).
6. Modo snapshot y exportación CSV, con ejemplos.
7. Solución de problemas: terminal pequeña, caracteres braille que no se ven (cambiar fuente),
   colores raros (activar truecolor).
 
---
 
## 10. Acceptance checklist (do these in order; do not stop early)
1. `cargo build --release` succeeds with no warnings.
2. `cargo test` — all 10 tests pass.
3. `cargo clippy -- -D warnings` and `cargo fmt --check` pass.
4. Run the TUI manually in each view; verify every key in §5.5 works and the terminal is restored
   on quit and on panic.
5. Verify visually:
   - Cell view: one large plot, straight-line decay in the barrier, region labels, data panel
     with R + T = 1; pinning 8 nm and moving to 3 nm shows the plateau rising ~25 decades.
   - Packet view: with "Demo visible", the packet visibly splits; observables sum to ≈ 1;
     measured T close to T_avg; log mode shows the floor line.
6. Generate the report screenshots with snapshot mode (at least 4, more is better):
```
oxido snapshot --tab cells  --out shots/01_celda.svg
oxido snapshot --tab cells  --thickness 3.0 --pin 8.0 --out shots/01b_celda_comparacion.svg
oxido snapshot --tab cells  --thickness 1.0 --pin 8.0 --out shots/01c_celda_1nm_vs_8nm.svg
oxido snapshot --tab cells  --preset 4 --thickness 1.0 --out shots/01d_celda_sobre_barrera.svg
oxido snapshot --tab packet --steps 1500 --out shots/02_paquete_colision.svg
oxido snapshot --tab packet --steps 4000 --out shots/03_paquete_separado.svg
oxido snapshot --tab packet --steps 4000 --log --out shots/04_paquete_log.svg
```
   (The packet view applies "Demo visible" on first entry, so shots 02–04 use it.)
7. Write `readme.txt` per §9.
8. Print a final summary: file tree, line count per module, test results, and the computed
   headline numbers at default parameters (log10 T at 8 nm, factor per nm) so they can be quoted
   in the report.
 
---
 
## 11. Notes for the report (context only — not code)
The student will write a Spanish PDF report with: introducción, el problema, el enfoque,
requisitos, el código, prueba de ejecución (≥ 4 capturas), bibliografía. Things the code should
make easy to cite:
- The headline numbers from step 8 of §10.
- The model limitations, to state honestly: single electron, ideal rectangular barrier, single
  effective mass, no oxide defects or trap-assisted tunneling (real chips keep a margin above
  the ideal model's prediction for this reason), no applied field (erasing via Fowler–Nordheim
  tunneling is out of scope).
- Suggested references: Griffiths & Schroeter, *Introduction to Quantum Mechanics* (3rd ed.,
  §2.6 finite square well / scattering); Cohen-Tannoudji et al., *Quantum Mechanics* Vol. 1
  (potential barriers); Pavan, Bez, Olivo & Zanoni, "Flash memory cells — an overview",
  *Proc. IEEE* 85(8), 1997; Lenzlinger & Snow, "Fowler-Nordheim tunneling into thermally grown
  SiO₂", *J. Appl. Phys.* 40, 1969 (barrier height and effective mass values); Crank & Nicolson,
  *Proc. Camb. Phil. Soc.* 43, 1947; ratatui documentation (ratatui.rs).
 