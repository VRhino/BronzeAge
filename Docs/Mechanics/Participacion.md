# Participación y tablón de encargos

> **Implementado en Rust el 2026-10-28** (mecánica 54) y **rehecho el 2026-12-24** (rediseño del 23-12: encargos y Participación). Las cifras son el borrador del diseño, a calibrar. Código: `crates/nucleo/src/participacion.rs` y `crates/nucleo/src/nucleo/participacion.rs` (puntos), `crates/nucleo/src/estado_encargos.rs` y `crates/nucleo/src/nucleo/tablon.rs` (encargos) y `crates/nucleo/src/nucleo/tablon_cerco.rs` (tablón del cerco).

> **Mercenarios por contrato** ([`Mercenarios_Por_Contrato.md`](Mercenarios_Por_Contrato.md) §11): un mercenario contratado (marcado) **no gana Participación**, no cuelga ni acepta encargos y no puntúa en el tablón del cerco (`un_mercenario_con_marca_no_acepta_encargos`).

## 1. Qué es

Cada héroe acumula **participación** en cada plaza: un número que dice cuánto ha hecho por esa plaza y por su Facción. Es reconocimiento dentro de la Facción y además decide quién releva a un cargo o a un Rey ausente ([`Diplomacia_Facciones.md`](Diplomacia_Facciones.md)).

## 2. Cómo se gana

La participación **se acumula para siempre**: no caduca ni se reinicia. Se suma **en origen**.

| Origen | A qué plaza se apunta | Puntos |
|---|---|---|
| Defender una plaza en su asalto, un pueblo o una aldea en un saqueo, o una caravana (de un ejército o de los bandidos), con combate | la plaza asaltada, la plaza madre o la plaza de origen de la caravana | `defensa` |
| Ganar una batalla de cualquier tipo (entre columnas, asalto, saqueo de pueblo, avanzada, caravana, salida contra un cerco, campamento de bandidos destruido) | la plaza donde reside el héroe | `batallaGanada` |
| Que tus tropas peleen sin ti (§2.2) | según el caso | `batallaSinHeroe`, hasta `sinHeroeAlDia` al día |
| Tener tropas en guarnición (§2.1) | la plaza de la guarnición (la madre, en pueblos, aldeas y avanzadas) | hasta `guarnicionAlDia` al día |
| Cumplir un encargo del tablón (§5) | la ciudad del encargo; si es de la Facción, la plaza de residencia | `participacion` de `ENCARGOS`, en los `encargosConParticipacionPorDia` primeros del día |
| Tablón del cerco (§6) | la plaza de residencia | los de cada tarea |
| Reclamar una misión única de plaza, A1-A11 ([`Misiones.md`](Misiones.md) §4.2) | esa plaza | la `participacion` de la misión |

- Un héroe sin residencia en una plaza (quien no reside en ninguna ciudad: un residente de campamento) no suma por la batalla ganada ni por el cerco: no hay dónde apuntarlo. Igual con un encargo de la Facción: cobra la paga y no suma Participación.
- **Defender y ganar suman los dos**.
- Las batallas contra los rebeldes pagan solo experiencia: no dan `defensa` ni `batallaGanada` (pero sí los puntos «sin ti», §2.2).
- El saqueo de los bandidos a una caravana da `defensa`, nunca `batallaGanada`.
- Un ataque **sin combate** (cae sin defensores) no da nada a nadie (salvo acudir al asalto de un cerco, que suma aunque no haya quien defienda, §6), y la caravana que defienden los carreteros solos tampoco.
- **Dejar material que nadie ha pedido no da nada** (`dejar_en_un_pueblo_o_en_el_almacen_material_que_nadie_pidio_no_da_nada`).

### 2.1 La guarnición

Cuentan las escuadras con soldados dejadas en una plaza, un pueblo, una aldea o una avanzada de la Facción del héroe (y, en la plaza de residencia, las del campamento base marcadas en guarnición; no las de un Séquito). Cada escuadra pesa su coste de liderazgo **en proporción a los soldados vivos sobre la escuadra entera**, dividido por el cupo de guarnición del sitio. La suma de todos sus sitios no pasa de un cupo entero: repartir las tropas no multiplica (`una_escuadra_de_guarnicion_cuenta_segun_sus_soldados`, `repartir_las_tropas_entre_sitios_no_pasa_de_cinco_y_un_cargado_del_mando_no_gana`).

Lo que se paga a medianoche es la **media del día** (`guarnicionAlDia` × tiempo × parte del cupo), redondeada hacia abajo: cupo lleno todo el día, 5; la mitad, 2 (`un_dia_entero_con_el_cupo_lleno_da_cinco_y_con_la_mitad_dos`, `cuenta_la_media_del_dia_ni_llenarlo_a_ultima_hora_ni_entrar_y_salir_suman_de_mas`). *Atajo en el código:* un cambio del cupo que no toca al héroe (una obra en la plaza) cuenta desde la medianoche siguiente.

### 2.2 Las batallas «sin ti»

Si las tropas de un héroe pelean sin que él combata (guarnición o escolta), gana `batallaSinHeroe` puntos, con el tope `sinHeroeAlDia` al día entre todas las batallas (tres sin ti en un día dan 10: `las_batallas_sin_tu_heroe_dan_cinco_con_tope_de_diez_al_dia`). Cuenta en la defensa de una plaza, un pueblo, una avanzada o una caravana (con números o en Unity), en el **levantamiento**, en la **salida contra el campamento del cerco** y en la **ocupación rebelde** de un pueblo o una avanzada con guarnición de jugadores.

<!-- parametros:PARTICIPACION -->
```json
{
  "defensa": 5,
  "batallaGanada": 5,
  "guarnicionAlDia": 5,
  "batallaSinHeroe": 5,
  "sinHeroeAlDia": 10,
  "destacadosPorSemana": 3
}
```
<!-- /parametros -->

<!-- parametros:ENCARGOS -->
```json
{
  "plazoMaximoDias": 7,
  "abiertosCiudad": 7,
  "abiertosCiudadConSala": 14,
  "abiertosFaccion": 14,
  "borradores": 5,
  "automaticoHoras": 24,
  "puestosAutomaticos": 3,
  "guarnicionAutomaticaMinutos": 240,
  "participacion": 10,
  "experienciaFaccion": 2,
  "encargosConParticipacionPorDia": 5,
  "encargosConExperienciaPorDia": 7,
  "medallasHeroePorDia": 5,
  "planosIIIDesdeEra": 3,
  "cupoPorNivel": [[10, 10, 2, 0], [20, 20, 4, 0], [30, 30, 6, 1], [40, 40, 8, 2], [50, 50, 10, 3]],
  "cerco": { "abastecer": 10, "materiales": 10, "escolta": 10, "convoy": 15, "salida": 10, "asalto": 20, "trigoPorEntrega": 200, "materialesPorEntrega": 100, "cargaDeEscolta": 200, "delMando": 3 }
}
```
<!-- /parametros -->

## 3. Qué se ve

- **En la plaza** (`ASENTAMIENTO`, interior): `Asentamiento.participacion`, la participación de cada héroe en esa plaza, residente o no; `Asentamiento.destacados_de_la_semana` (§4) y el tablón, `Asentamiento.encargos` (§5.6).
- **En la Facción** (`FACCION` propio): `Faccion.miembros`, uno por ciudadano, con dónde reside, sus cargos y la **suma** de su participación en las plazas que son de la Facción hoy; y `Faccion.encargos`. La forma pública de una Facción ajena no los lleva.
- **En el héroe propio** (`HEROE`, `ADMIN`): `Heroe.semana` (lo sumado en la semana por origen: `encargos`, `batallas`, `guarnicion`, `sin_heroe`, `sin_heroe_hoy` y `guarnicion_al_dia` en milésimas), `medallas_de_encargos_hoy`, `sacado_de_ciudades` y `encargos_con_participacion_hoy`.

La participación en una plaza se queda con la plaza aunque el héroe se mude, deje la Facción (solo deja de sumar en la lista de la Facción) o la plaza cambie de dueña. Una plaza en ruinas se lleva la suya.

## 4. La semana

Cada siete días de mundo, a medianoche, cada plaza fija a las `destacadosPorSemana` personas que más aportaron en la semana: el hecho `participacion.semana` (solo para la Facción dueña) y `Asentamiento.destacados_de_la_semana` (`{ heroe_id, puntos }`, solo interior y plaza propia). No va a la crónica (`cada_semana_solo_su_faccion_oye_y_ve_a_las_tres_personas_que_mas_aportaron`, `la_semana_del_heroe_dice_lo_que_ha_sumado_por_origen_y_solo_a_el`).

## 5. El tablón de encargos

> **Implementado en Rust (2026-12-24, rediseño del 23-12).** Sustituye a las misiones recurrentes.

### 5.1 Quién cuelga qué

Hay tres dueños de tablón: la **ciudad**, la **Facción** y el **cerco** (§6). Un encargo dice qué, cuánto por persona (`cantidad`), cuántos `puestos`, hasta cuándo (`plazoMaximoDias` como tope), la paga, un texto (el tope de los textos de jugador), quién lo cuelga y con qué cargo. Las órdenes son `colgar_encargo`, `aceptar_encargo`, `dejar_encargo`, `retirar_encargo`, `cobrar_encargo` y `premiar_encargo`.

| Encargo | Qué cargo de la ciudad lo cuelga | Se cumple cuando |
|---|---|---|
| Porte | Tesorero o Maestro de Caravanas | la carga llega a la ciudad destino (con `origen`, solo cuenta lo que salió de ese almacén) |
| Material | Maestro de Obras o Tesorero | se entrega en la obra o el almacén del sitio |
| Escolta | Maestro de Caravanas o General | la caravana llega contigo |
| Limpieza | General | cae el campamento de bandidos marcado, habiéndolo vencido |
| Guarnición | General, en un sitio con cupo de guarnición (`encargo.objetivo_invalido` si es 0) | tu escuadra aguanta `cantidad` minutos seguidos |
| Ataque | General, contra una Facción en guerra | ganas al objetivo marcado |

El **Gobernador** cuelga cualquiera. En el tablón de la Facción solo cuelgan el Rey y el Embajador; en el del cerco, el mando. Un objetivo solo vale si la Facción lo ve o, si es fijo, lo recuerda (`cada_tipo_de_encargo_lo_cuelga_su_cargo_y_el_gobernador_cualquiera`, `un_objetivo_que_la_faccion_no_conoce_se_rechaza_como_uno_que_no_existe`).

### 5.2 Huecos, aceptar y avanzar

- Encargos abiertos a la vez: `abiertosCiudad` (7), `abiertosCiudadConSala` (14) con la Sala del Consejo activa, `abiertosFaccion` (14) (`el_tablon_de_la_ciudad_tiene_siete_huecos_y_catorce_con_la_sala_del_consejo`).
- Aceptan los residentes de la ciudad o, en la Facción, sus ciudadanos, también los Reclutas. Un porte con `origen` pide ser Miembro (`encargo.pide_miembro`).
- El avance se cuenta **en origen**, desde que se acepta. Lo que entrega uno cuenta para un solo encargo, el que antes venza; lo que se sacó del almacén de esa ciudad (también comprado en su mercado) y vuelve no cuenta. La guarnición corre para un solo encargo por héroe y sitio (`solo_cuenta_lo_que_se_entrega_con_el_encargo_aceptado`, `cada_unidad_cuenta_para_un_solo_encargo_el_que_antes_vence`, `lo_que_se_saca_del_almacen_y_vuelve_no_cuenta`, `la_guarnicion_pide_tiempo_seguido_y_solo_corre_para_un_encargo_a_la_vez`). *Atajo:* lo sacado se olvida a los 7 días.
- `dejar_encargo` suelta uno sin cumplir. `retirar_encargo` solo mientras nadie lo haya aceptado, y lo da quien lo colgó o quien manda el tablón.

### 5.3 Paga

- **Monedas:** se apartan del fondo de la ciudad (la capital, en el de la Facción) al colgar, por todos los puestos, y vuelven las de lo que no se cumpla (al retirar, vencer o cerrarse). Las del tablón de la Facción vuelven a su capital de entonces; sin capital, a la ciudad que las puso si sigue siendo suya; si no, se pierden (nunca van a otra Facción).
- **Medallas y planos:** solo los promete el Gobernador en su ciudad, contra el **cupo** de la ciudad según su nivel (`cupoPorNivel`: medallas de héroe y de unidad al día, planos II y III a la semana; los planos III solo desde la Era `planosIIIDesdeEra`). `premiar_encargo` deja al Gobernador añadir medallas o planos al encargo abierto de otro cargo. El cupo se gasta al colgar y, retirando el mismo día (o semana), vuelve.
- Las medallas de héroe son las muy pequeñas (+10 %, [`Heroe_Y_Tropa.md`](Heroe_Y_Tropa.md) §4.3) y las de unidad las pequeñas. Cada héroe cobra como mucho `medallasHeroePorDia` medallas de héroe al día (`encargo.tope_medallas`); con la mochila y el almacén de objetos llenos no se cobra nada (`mochila.llena`).
- **Cobrar** es la orden `cobrar_encargo`, una vez cumplido. Un encargo cerrado conserva lo cumplido por cobrar `plazoMaximoDias` días más.
- **Participación:** `participacion` por encargo cumplido, en los `encargosConParticipacionPorDia` (5) primeros del día de cada héroe. Los siguientes pagan pero no suman.
- **Experiencia de la Facción:** `experienciaFaccion` por encargo cumplido (una vez por encargo, al primero que lo cumple), en los `encargosConExperienciaPorDia` (7) primeros del día de cada tablón (`un_dia_de_guardias_de_un_minuto_da_cincuenta_de_participacion_y_catorce_de_experiencia`).
- El primer encargo que cumple un héroe cada día le da además el botín `primer_encargo` de [`Objetos_Del_Heroe.md`](Objetos_Del_Heroe.md) (`heroe.botin` con origen `encargo`).

### 5.4 Cierre

Un encargo cumplido por tantas personas como puestos se cierra solo (`encargo.cerrado`) y deja de ocupar hueco en el tablón. También se cierra sin castigo si su objetivo deja de valer (`encargo.cerrado`: el campamento lo tumba otro, la obra acaba, la caravana se pierde, se acaba la guerra) o vence (`encargo.vencido`). Si la ciudad cae en ruinas o cambia de dueña, se quita entero.

### 5.5 Borradores y el encargo automático

- Cada plaza propone hasta `borradores` (5) con lo que de verdad le falta: lo que esperan las obras de pueblos y avanzadas, lo que faltan las brechas y el almacén por debajo de su reserva (porte); la cantidad por puesto es la falta entre `puestosAutomaticos`.
- Si una ciudad lleva `automaticoHoras` (24) sin ningún encargo abierto, cuelga uno sola, que solo paga Participación: el primer borrador; si no falta nada, la limpieza del campamento de bandidos más cercano a la vista, y si no, una guarnición de `guarnicionAutomaticaMinutos` si la ciudad tiene cupo de guarnición; si no hay nada que pedir, no cuelga y lo vuelve a mirar a las `automaticoHoras` (`una_ciudad_sin_sitio_para_guarnicion_no_cuelga_guardias_y_lo_vuelve_a_mirar_a_las_24_horas`; `a_las_24_horas_sin_ninguno_la_ciudad_cuelga_sola_lo_que_le_falta`, `si_no_falta_nada_y_conoce_un_campamento_de_bandidos_cuelga_su_limpieza`, `una_ciudad_a_la_que_no_le_falta_nada_cuelga_una_guardia`). Una ciudad tomada no cuelga.

### 5.6 Proyección

`Asentamiento.encargos` (plaza propia, interior y `ADMIN`; los `borradores` solo de dentro, y el `fondo` que se ve desde fuera es el de la última vez que se tocó el tablón), `Faccion.encargos` (la propia y `ADMIN`) y `Cerco.encargos` (los del mando). Lo que pasa en el tablón del cerco no cambia el `fondo` de ninguna ciudad. Cada `TablonDeEncargos` lleva `encargos`, `abiertos_maximo`, `borradores`, `cupo` (lo que queda por prometer) y `fondo`.

## 6. El tablón del cerco

> **Implementado en Rust (2026-12-24, rediseño del 23-12, [`Cerco.md`](Cerco.md)).**

Mientras hay cerco, quien ayuda puntúa en dos clasificaciones: la del campamento (atacante, que ven él, quien está dentro y `ADMIN`) y la de la ciudad cercada (solo la Facción defensora y `ADMIN`): `Cerco.clasificacion` y `clasificacion_defensora`. Cada tarea suma en el momento y también a la Participación de la plaza de residencia, sin el tope de encargos.

| Tarea | Puntos (`cerco`) | Cómo |
|---|---|---|
| Abastecer | `abastecer` | cada `trigoPorEntrega` de trigo que entra en el campamento (o, para el defensor, en su ciudad). Lo comido del campamento hay que reponerlo antes |
| Materiales | `materiales` | cada `materialesPorEntrega` de madera o piedra, solo mientras hagan falta (`Cerco.faltan_en_el_campamento`, `faltan_en_la_ciudad`) |
| Escolta | `escolta` | llegar al campamento, sin ser el Líder, en una columna con al menos `cargaDeEscolta` (200) de carga que allí haga falta, también si trae caravana adjunta; una vez al día |
| Cortar un convoy | `convoy` | ganar a una caravana que va o viene de la ciudad cercada, o a una columna en su zona de la Facción cercada, de sus aliadas o de quien esté en guerra con la atacante (una neutral de paso no cuenta); una vez al día por rival |
| Salida | `salida` | ganar la salida (ciudad) o rechazarla (campamento; una vez al día por rival) |
| Asalto | `asalto` | estar dentro, de su bando, a la hora de cada asalto: **acudir suma siempre**, se gane o no, una vez por asalto |

El mando atacante cuelga hasta `delMando` (3) encargos, sin paga (`encargo.sin_cupo` si la llevan); cumplir uno suma además sus puntos. Al acabar el cerco, los tres primeros atacantes salen en `cerco.acabado` (`primeros`) y en la crónica. Pruebas: `abastecer_guarda_el_resto_y_suma_en_el_momento_y_lo_comido_del_campamento_hay_que_reponerlo`, `el_mando_cuelga_hasta_tres_y_su_encargo_se_suma_al_automatico`, `acudir_al_asalto_suma_a_quien_esta_dentro_a_la_hora_de_cada_bando_y_cada_dia`.

## 7. Foto

Desde **BAN49**, al final del estado: `n u64 · n × (plaza u64 · m u64 · m × (héroe u64 · puntos u64))`; los encargos, los cupos y la actividad de la semana van en la foto actual (**BAN103**, [`Reloj_Y_Eventos.md`](Reloj_Y_Eventos.md)).

Hechos del tablón de encargos y de la semana:

<!-- eventos -->
```json
["encargo.aceptado", "encargo.cerrado", "encargo.cobrado", "encargo.colgado", "encargo.cumplido", "encargo.dejado", "encargo.premiado", "encargo.retirado", "encargo.vencido", "participacion.semana"]
```
<!-- /eventos -->
