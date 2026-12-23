# Revisión de docs del PR #104 (equilibrio del arranque)

Repo: motor Rust de BronzeAge. Tu copia de trabajo es la carpeta `/home/user/wt/rev-<tú>` (rama `ag/rev-<tú>`). Base del PR: commit `ee56e992`. Ver todo el cambio: `git diff ee56e992..HEAD -- <rutas>`.

## Qué se revisa

El PR implanta un diseño de balance (copia íntegra en `/home/user/wt/diseno-equilibrio.md`; se borró del repo al implantarlo). Tres fuentes deben decir lo mismo:
1. **El código** (`crates/*/src`, y los bloques JSON `<!-- parametros:X -->` de `Docs/Mechanics/*.md`, que el motor lee con `include_str!`): es la verdad de lo implementado.
2. **`Docs/Mechanics/`**: describe SOLO lo implementado, y con exactitud (cifras, nombres de campos y parámetros, códigos de rechazo, pruebas citadas, secciones cruzadas «§N» que existan y hablen de eso).
3. **`Docs/Game/`** (el canon): visión de diseño en prosa. Si contradice a Mechanics, gana Mechanics y se corrige el canon.

Además, el diseño (`diseno-equilibrio.md`) contra el código: cada decisión del diseño de tu área ¿está en el código? ¿con esas cifras?

Decisiones posteriores al diseño que ya son buenas (no las marques como fallo): el nivel 2 pide 400 de **población total** (pesants+artesanos+nobleza), no 400 pesants, y no existe `nivelAutoTalleres`; la armadura de bronce pide 2,5 de cuero de calidad; las del apartado «decisiones de los agentes» de abajo, salvo que veas que rompen algo.

Decisiones de implantación ya conocidas: coste del Tesoro 150/50, 150/100, 450/200 (madera/piedra); raros PRECIO_BASE 40 y venta fija 50; hacheros ligeros con el combate de la milicia; caballos siguen sumando 5 al reclutar; sueldo sin oro = paga lo que haya; H7 pide tropa de barracón; cupo de raro solo para el residente; hito de Camino Real = cualquier plaza N4 con Mercado 3; flujo neto y cesta importada con ventana fija.

## Qué haces

- **Arreglas en tu rama** los errores de docs: prosa de Mechanics que no cuadra con el código, canon que contradice a Mechanics, «§N» rotos, pruebas citadas que no existen (`grep -rn "fn <nombre>" crates`), texto viejo que sigue diciendo la regla de antes, restos de «préstamo», «nivelAutoTalleres», «Equilibrio_Arranque_Progresion», «entrada 92», etc.
- **NO tocas** código (`crates/`), ni `Cargo.*`, ni **nada dentro de un bloque `<!-- parametros:... -->`** (cambiar una cifra ahí cambia el juego). Si una cifra de un bloque contradice al diseño, lo REPORTAS.
- **NO** escribas el texto `<!-- parametros:` en prosa (rompe el motor).
- Estilo de los docs: español, frases completas, fechas «2026-12-16», «decisión del autor» para lo que decidió Víctor. Cambios quirúrgicos: no reescribas lo que está bien.
- Cuando acabes: `git add -A && git commit -m "Docs: revisión <área>"` en tu rama (sin push). Comprueba antes que `grep -c "<!-- parametros:" ` de cada fichero tocado no cambió frente a HEAD.

## Qué devuelves (tu último mensaje, en español, breve)

1. **Arreglado en docs**: lista corta (fichero §: qué).
2. **Código frente al diseño** (no tocado): cada discrepancia con fichero:línea, qué dice el diseño, qué hace el código, y si parece fallo o decisión razonable.
3. **Cifras de bloques de parámetros** que no cuadran con el diseño (no tocadas).
4. **Dudas** que solo Víctor puede decidir.
Sin relleno. Si un apartado está vacío, dilo en una línea.
