óxido — túnel cuántico en el óxido de una celda flash
=====================================================

1. QUÉ ES
---------
Aplicación de terminal (TUI) escrita en Rust que muestra por qué las celdas de
memoria flash no se pueden achicar indefinidamente: el electrón guardado en la
compuerta flotante atraviesa por efecto túnel el óxido (SiO₂) que la aísla, y la
probabilidad crece exponencialmente al adelgazar el óxido. Tiene dos vistas:
1 "Celda": anatomía de un evento de túnel (|ψ|² atravesando el óxido, con k, κ,
  δ = 1/κ, R, T y la comprobación R + T = 1);
2 "Paquete": un paquete de ondas atravesando la barrera en el tiempo
  (ecuación de Schrödinger dependiente del tiempo).
El nombre es un juego de palabras: "óxido" es "rust" (el lenguaje) y el SiO₂.

2. REQUISITOS
-------------
- Rust estable 1.88 o más reciente, instalado con rustup (https://rustup.rs).
  Comprobar con:  rustc --version
- Una terminal con color verdadero (truecolor) y fuente con caracteres Unicode
  y braille: Windows Terminal, iTerm2, GNOME Terminal, Konsole, Alacritty,
  kitty, WezTerm...
- Tamaño mínimo de la terminal: 100 columnas × 30 filas.
- Linux, macOS o Windows.

3. INSTALACIÓN Y EJECUCIÓN
--------------------------
    cd oxido
    cargo build --release
    cargo run --release

Opciones de inicio (después de "--" si se usa cargo run):
    cargo run --release -- --tab packet         (vista inicial: cells | packet)
    cargo run --release -- --preset 3           (preset inicial 1–4)
    cargo run --release -- --thickness 3.0 --energy 0.1 --barrier 3.15 --mass 0.42

El ejecutable también queda en target/release/oxido.

4. PRUEBAS
----------
    cargo test

Son 10 pruebas de la física (tests/physics.rs): caso de libro de texto,
celda flash real (log₁₀ T ≈ −40.6), continuidad de la forma logarítmica,
solución estacionaria vs. fórmula cerrada y R + T = 1, continuidad de ψ y ψ',
resonancia sobre la barrera, unitariedad de Crank–Nicolson, ensanchamiento
libre del paquete, paquete vs. T promediado en energía, y monotonía en L.
Para ver los valores impresos:  cargo test -- --nocapture

5. TECLAS
---------
    1 2 / Tab / Shift+Tab     cambiar de vista
    ← →                       grosor −/+ (Shift: paso fino)
    ↑ ↓                       energía +/− (Shift: paso fino)
    RePág AvPág (PgUp PgDn)   altura de la barrera +/− (Shift: paso fino)
    m                         ciclo de masa efectiva 0.42 → 0.50 → 1.00 → 0.26
    p                         siguiente preset
    espacio                   play/pausa (vista paquete)
    r                         reinicia la simulación (vista paquete) /
                              vuelve a los parámetros del preset (otras vistas)
    l                         escala lineal/logarítmica (vista paquete)
    , .                       menos/más pasos por cuadro (1–200)
    f                         fijar/soltar la curva actual como referencia (vista
                              celda): luego se cambia el grosor y se comparan
    ? / h                     ayuda
    q / Esc / Ctrl+C          salir (Esc cierra primero la ayuda)

Ratón: clic en el nombre de una pestaña para cambiar de vista; la rueda sobre
la barra lateral cambia el grosor.

Presets: 1 "Celda flash real" (L = 8 nm, V₀ = 3.15 eV, E = 0.10 eV, m* = 0.42),
2 "Óxido ultradelgado" (L = 1 nm), 3 "Demo visible" (L = 0.5 nm, V₀ = 1 eV,
E = 0.5 eV; se aplica al entrar por primera vez a la vista del paquete),
4 "Por encima de la barrera" (E = 4 eV > V₀).

6. MODO SNAPSHOT Y EXPORTACIÓN CSV
----------------------------------
Barrido T(L) en CSV (columnas L_nm,T,log10_T,log10_T_wkb), sin abrir la TUI,
útil para graficar T vs. grosor en el informe:
    cargo run --release -- sweep                     (imprime en pantalla)
    cargo run --release -- sweep --csv barrido.csv   (guarda el archivo)

Capturas reproducibles sin terminal (SVG, o texto plano si la salida es .txt):
    oxido snapshot --tab cells  --out shots/01_celda.svg
    oxido snapshot --tab cells  --thickness 3.0 --pin 8.0 --out shots/01b_celda_comparacion.svg
    oxido snapshot --tab cells  --thickness 1.0 --pin 8.0 --out shots/01c_celda_1nm_vs_8nm.svg
    oxido snapshot --tab cells  --preset 4 --thickness 1.0 --out shots/01d_celda_sobre_barrera.svg
    oxido snapshot --tab packet --steps 1500 --out shots/02_paquete_colision.svg
    oxido snapshot --tab packet --steps 4000 --out shots/03_paquete_separado.svg
    oxido snapshot --tab packet --steps 4000 --log --out shots/04_paquete_log.svg
    oxido snapshot --tab cells  --width 100 --height 30 --out celda.txt

(--width y --height en celdas de texto, por defecto 140×42; --steps avanza la
simulación antes de dibujar; --log usa escala logarítmica; --preset elige preset; --pin L fija en la vista
celda una curva de referencia con grosor L.)
El script ./shots.sh compila, regenera todas las capturas anteriores y, si está
rsvg-convert, también las guarda en PNG en shots/png/.

Para convertir SVG a PNG:
    rsvg-convert -o 01_celda.png shots/01_celda.svg

Para la sección "software corriendo" del informe se prefieren capturas reales
de la terminal; el modo snapshot es el respaldo reproducible.

7. SOLUCIÓN DE PROBLEMAS
------------------------
- "Terminal muy pequeña": agrandar la ventana o reducir el tamaño de la fuente
  hasta tener al menos 100×30.
- Los gráficos se ven como cuadros vacíos o signos "?": la fuente no tiene
  caracteres braille (U+2800–U+28FF). Usar DejaVu Sans Mono, JetBrains Mono,
  Cascadia Code, Fira Code u otra fuente con braille.
- Colores raros o apagados: activar color verdadero en la terminal (por ejemplo
  export COLORTERM=truecolor) o usar una terminal que lo soporte.
- Shift+PgUp/PgDn no hace nada: algunas terminales usan esa combinación para
  desplazar la pantalla; usar PgUp/PgDn sin Shift.
- La terminal quedó en mal estado tras un cierre inesperado: escribir "reset".

8. LIMITACIONES DEL MODELO
--------------------------
Un solo electrón, barrera rectangular ideal, una sola masa efectiva en todo el
espacio, sin defectos en el óxido ni túnel asistido por trampas, y sin campo
eléctrico aplicado (el borrado por túnel Fowler–Nordheim queda fuera del
alcance). En la simulación temporal, la doble precisión no resuelve una parte
transmitida menor que ~10⁻¹² del paquete: en ese caso se usa la vista analítica.
