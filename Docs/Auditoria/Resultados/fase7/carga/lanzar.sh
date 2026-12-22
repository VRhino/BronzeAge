#!/bin/sh
# uso: lanzar.sh <cada_ms> <rampa_s> <etiqueta>
cd /c/Users/VRINO/Desarrollo/f7/tmp-carga
export BOTS_SERVIDOR=127.0.0.1:4730 CODIGO_REGISTRO_BOTS=bots-f7-carga BOTS_HORARIO=siempre BOTS_CADA_MS=$1 BOTS_RAMPA_S=$2
BOTS_REGISTRO=bots-registro.json BOTS_TOTAL=1946 BOTS_DIAS_LLEGADA=0.01 BOTS_ALTAS_SIMULTANEAS=64 ../carga-bots/target/release/bronce-age-bots-brain.exe > bots-$3.log 2>&1 &
echo $! > pid-$3-a
BOTS_REGISTRO=bots-registro-70.json BOTS_SEMILLA=2 BOTS_TOTAL=54 BOTS_DIAS_LLEGADA=0.0005 BOTS_ALTAS_SIMULTANEAS=16 ../carga-bots/target/release/bronce-age-bots-brain.exe > bots-$3-b.log 2>&1 &
echo $! > pid-$3-b
