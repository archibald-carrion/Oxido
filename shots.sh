#!/bin/sh
# Regenera las capturas del informe (SVG) con el modo snapshot.
set -e
cargo build --release
B=target/release/oxido
$B snapshot --tab cells  --out shots/01_celda.svg
$B snapshot --tab cells  --thickness 3.0 --pin 8.0 --out shots/01b_celda_comparacion.svg
$B snapshot --tab cells  --thickness 1.0 --pin 8.0 --out shots/01c_celda_1nm_vs_8nm.svg
$B snapshot --tab cells  --preset 4 --thickness 1.0 --out shots/01d_celda_sobre_barrera.svg
$B snapshot --tab packet --steps 1500 --out shots/02_paquete_colision.svg
$B snapshot --tab packet --steps 4000 --out shots/03_paquete_separado.svg
$B snapshot --tab packet --steps 4000 --log --out shots/04_paquete_log.svg

# PNG para el informe (requiere rsvg-convert, del paquete librsvg).
if command -v rsvg-convert >/dev/null; then
    mkdir -p shots/png
    for f in shots/*.svg; do rsvg-convert -o "shots/png/$(basename "$f" .svg).png" "$f"; done
fi
