#!/bin/sh
# uso: ciclo.sh <etiqueta> <regimen_s>   (servidor ya en marcha en 4730, token.txt al día)
cd /c/Users/VRINO/Desarrollo/f7/tmp-carga
E=$1; R=$2; SRV=$3; PDB=$4
parar_bots() {
  powershell -NoProfile -Command "Get-CimInstance Win32_Process -Filter \"Name='bronce-age-bots-brain.exe'\" | Where-Object { \$_.ExecutablePath -like '*\\f7\\carga-bots\\*' } | ForEach-Object { Stop-Process -Id \$_.ProcessId -Force; 'parado bots ' + \$_.ProcessId }"
}
./lanzar.sh 300000 0 $E-0; sleep 3
python -I -X utf8 medir.py token.txt vigilar $E.jsonl $((R + 3*60 + 300 + 30)) > $E.out 2>&1 &
date +"%T inicio regimen" > $E.hitos
sleep $R
for i in 1 2 3; do
  parar_bots >> $E.hitos; ./lanzar.sh 300000 0 $E-$i; date +"%T vuelta $i" >> $E.hitos
  if [ $i = 3 ]; then sleep 20; timeout 120 python -I -X utf8 pilas.py $(cat $SRV/servidor.pid) 30 "" "$PDB" > pilas-$E-hundido.txt 2>&1; date +"%T pilas hundido" >> $E.hitos; sleep 10; else sleep 60; fi
done
date +"%T dejarlo 5 min" >> $E.hitos
sleep 0; timeout 120 python -I -X utf8 pilas.py $(cat $SRV/servidor.pid) 30 "" "$PDB" > pilas-$E.txt 2>&1; date +"%T pilas hechas" >> $E.hitos
wait
parar_bots >> $E.hitos
date +"%T fin" >> $E.hitos
