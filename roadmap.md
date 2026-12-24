# Roadmap — glory-harness

**Objetivo.** Alcanzar el estado del arte en harness de IA: primero el núcleo y el CLI; después la app de escritorio, ultra eficiente y completa como Claude Code y OpenCode. La interfaz no se hace hasta que la usuaria decida la identidad visual.

**Orden.** 1) Núcleo + CLI funcionando bien (foco actual). 2) App de escritorio, cuando el CLI funcione bien.

**Reglas de medida (todo lo medible):**
- Rendimiento: superar a jcode (https://jcode.sh/) en uso de RAM y CPU.
- Benchmarks: superar a mini-swe-agent (https://github.com/swe-agent/mini-swe-agent), opencode y jcode.
- Coste: sin presupuesto de API; cualquier prueba usa el modelo más barato de la API de opencode. Comparar tokens y turnos con el mismo modelo y reducirlos sin sacrificar inteligencia ni tiempo. Benchmarking con el mínimo de ejecuciones: sin margen de error ni repeticiones frecuentes (si se consigue una API gratis, se usará).
- Referencias (código abierto): jcode (rendimiento), opencode (código sólido; escritorio completo), mini-swe-agent (benchmark: 38 con glm 5.3 flash, igual que Claude Code con el mismo modelo y por encima de Claude con gpt luna 6).

**Bucle de trabajo (CLI).** El CLI avanza por vueltas de este bucle, no por una lista de tareas; cada vuelta lo afina. En cada vuelta:
1. **Rendimiento vs jcode:** medir RAM y CPU de glory-harness frente a jcode en el mismo escenario (arranque, turno, tools, reposo); anotar la brecha y el cuello de botella.
2. **Ejecución vs mini-swe-agent:** comparar el flujo de ejecución (turnos, tools, aprobaciones, errores, reintentos) y anotar las brechas.
3. **Complitud vs opencode:** inventario de lo que tiene el CLI de opencode y le falta a glory-harness (comandos, pantallas, estados, atajos, sesiones, configuración); incluye la interfaz visual: copiar el CLI de opencode (`24CA-2`).
4. **Coste de API:** comparar el uso de tokens y turnos con el mismo modelo frente a las referencias; reducir tokens o turnos sin sacrificar inteligencia ni tiempo.
5. **Revisión general:** `sentinela check --all`, logs, revisión de sesiones, arquitectura.
6. **Bench mínimo y comparativa del progreso:** solo cuando se haya acumulado mucho trabajo; investigar benches públicos y construir nuestro propio bench (barato, eficiente, rápido y útil para medir), que también se mejora en cada vuelta; medir el avance con el mínimo de ejecuciones (coste). No se hace benchmark antes.

El bucle se mejora en cada vuelta: los pasos y el criterio de medida se afinan con lo aprendido.

**Contexto técnico.** Workspace Rust (`core` + `cli` + `desktop/src-tauri`) con UI Tauri 2; rama `main` y gate `sentinela check`. El front actual (`desktop/ui`) y `scripts/quality/` quedan como legacy fuera del gate (`.sentinelaignore`, 2026-12-24). El desktop corre nativo en Linux (`scripts/desktop-correr-linux.sh`, tmux `gh-desktop`); el navegador interno WebView2 es exclusivo de Windows.

## Siguiente bloque

- [ ] `24CA-2` — **CLI visual: copiar la interfaz de opencode.** Rehacer la interfaz visual del CLI para que sea lo más parecido posible al de opencode (el CLI más completo que ha visto la usuaria; el de jcode se ve falto). Solo lo visual: no cambia el comportamiento del núcleo. Requiere plan (pendiente de escribir). Hecho cuando el CLI reproduzca visualmente a opencode (layout, paneles, colores, estados y atajos visibles) y la usuaria lo valide en terminal real.

## Pendientes

- [ ] `24CA-1` — **Front nuevo desde cero (F0: stack, arquitectura y base).** Depende de que el CLI funcione bien y de que la usuaria decida la identidad visual; no se hace interfaz antes. Hecho cuando `Agente/documentacion/arquitectura/front-nuevo-2026-12-24.md` fije el stack, la arquitectura y la carpeta del front nuevo, y la base mínima compile (`tsc --noEmit` y `vite build` verdes) y la ventana Tauri abra con esa base. El front legacy (`desktop/ui/LEGACY.md`) no se toca; si el front nuevo ocupa `desktop/ui`, quitar `desktop/ui/` de `.sentinelaignore`.

- [ ] `16CA-1` — **Bajar a cero los 275 hallazgos de `sentinela check --all`.** Medido el 2026-12-24: 413 en total; 138 son legacy fuera del gate con `.sentinelaignore` (128 del front `desktop/ui` + 10 de `scripts/quality/`) y quedan 275 activos: cli/src 168, core/src 69, desktop/src-tauri 34, examples 4. Mayores: 74 `rusqlite-bloqueante-en-async`, 69 `anidacion-excesiva`, 37 `resultado-ignorado-rs`, 25 `archivo-enorme`, 22 `lock-a-traves-await-rs`, 11 `path-join-sin-canonicalize`. Plan: `../Agente/planes/plan-hallazgos-productos-2026-12-16.md` (ola 5). Hecho cuando `sentinela check --all` da 0, la compilación o el type-check pasan y las pruebas de lo tocado están en verde. · prioridad: media · urgencia: normal

## Bloqueos

## Planes activos

- `../Agente/planes/plan-hallazgos-productos-2026-12-16.md` — `16CA-1` — bajar a cero los hallazgos del gate; ola 5.
