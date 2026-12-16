# Roadmap — glory-harness

Glory Harness es un workspace Rust (`core` + `cli` + `desktop/src-tauri`) con UI Tauri 2 y
TypeScript vanilla en `desktop/ui`; rama primaria `main` y gate de cierre Sentinel/VarSense en
`.quality-tools-harness`. Se compila siempre en `C:\tmp` (`CARGO_TARGET_DIR`); desde 16-10 (16AA-1)
el desktop corre nativo en la VPS 89 (`scripts/desktop-correr-linux.sh`, tmux `gh-desktop`), y el
navegador interno WebView2 sigue siendo exclusivo de Windows. Desde 2026-10-26 el front se rehace
sobre open-claude-ui (https://github.com/Caho1/open-claude-ui); las tareas de front anteriores están
archivadas en `Agente/planes/completados/`.

## Siguiente bloque

- [ ] `26AA-1` — **Front sobre open-claude-ui: inventario y mapa (F0).** Hecho cuando
  `Agente/documentacion/arquitectura/front-open-claude-ui-2026-10-26.md` liste cada pantalla o
  componente de `desktop/ui` con su equivalente en OCU (o «sin equivalente»), y quede fijado el commit
  de OCU que se importa. Sin cambios de código en este bloque. Plan:
  `Agente/planes/plan-front-open-claude-ui-2026-10-26.md`.

## Pendientes

- [ ] `149A-2` — **Precisión reglas 149A-1 (11 FP workspace + allowlist).**
  Derivado del gap H11-(b) registrado en plan §F4: path-join sin proveniencia (6 FP:
  literales/UUID/slug/hash/`.git`), sqlite sin análisis de dependencias (5 FP, `join!` imposible);
  cablear `htmlProductoresPermitidos` con `mensajesUtil.ts`; evaluar 2 TP-bajo
  (`content_search.rs:399`, `skill.rs:183`). Propiedad: repos dueño.

- [ ] `119A-7` — **Agente sólido: auditoría vs referencias + bench.**
  Planificado y profundizado 11-09, veredicto `VIABLE CON RESERVAS`. No es UI sino la inteligencia:
  F0 jaula + protocolo ×3 (prerrequisito); F1 matriz del contrato agente contra las 5 referencias
  (`opencode`, `hermes-agent`, `grok-cli`, `claurst`, `vscode`); F2 flujo canónico de 11 pasos con
  modelo real (crear→modificar→comandos→tests→aprobación→rewind→compactar→solo-lectura→diagnóstico de
  error); F3 bench (evaluar SWE-bench/Terminal-Bench y construir mini-bench propio congelado con 25%
  ciego); F4 corrección en `core` + re-medición; F5 regresión manual. Aceptación: F2 11/11 en ≥2 de 3
  runs + bench antes/después con costo. Siguiente: F2 flujo 11 pasos (F0-protocolo ×3 cerrado 11-09
  noche: 3/3 PASS con glory/auto, sandbox bloquea fuga en los 3 runs, evidencia
  `C:\tmp\jaula-f0-chat*.log`; `cargo build` SÍ permitido — el guard solo bloquea
  check/clippy/test/bench/fmt; `run` one-shot no ejecuta tools, `chat` con stdin guionizado sí;
  autorizado ciclo local; SSH prohibido).
  Plan: `Agente/planes/plan-119A-7-agente-solido-bench-2026-09-11.md`.

- [ ] `16CA-1` — **Bajar a cero los 372 hallazgos de `sentinela check --all`.** Plan: `../Agente/planes/plan-hallazgos-productos-2026-12-16.md` (ola 5). Bloques en orden: seguridad (50), async/red/BD (121), estructura (187), CSS (7), front (7). Hecho cuando `sentinela check --all` da 0, la compilación o el type-check pasan y las pruebas de lo tocado están en verde. · prioridad: media · urgencia: normal

## Bloqueos

- Bloqueo `10AA-1` — refactor y auditoría de rendimiento (plan `Agente/planes/plan-refactor-rendimiento-2026-10-10.md`, planificado sin ejecutar): espera las decisiones D1 (coordinar con `119A-7` F2 en `tool.rs`/`runtime/`) y D2 (Sentinel en mantenimiento). Sin ellas no arranca F0; se desbloquea cuando la usuaria las decida.
- Alerta Dependabot #1 `glib 0.18.5` (08AA-3): bloqueada por upstream — `wry 0.57.0`,
  `tauri-runtime-wry 2.12.1` y `tauri 2.12.3` siguen con gtk 0.18, sin migración a gtk4 posible hoy.
  En vigilancia con revisión mensual, próxima 2026-11-12 (`plan-migracion-tauri-glib-2026-10-12.md`).
- Divergencia conocida (04-09, carril ajeno): el runtime solo persiste turno + respuesta; `chat`/`run`/`tui`
  del CLI no llaman a `guardar_mensaje` para el usuario, así que su historial entre turnos pierde el
  lado usuario. No se toca por ser carril ajeno.
- Defecto de `workspace-manager` (10-09, no de este repo): los números de línea de la consola van
  0-based; al triar un hallazgo hay que mirar la línea siguiente.

## Planes activos

- `Agente/planes/plan-front-open-claude-ui-2026-10-26.md` — `26AA-1` — front sobre open-claude-ui; F0 pendiente.
- `Agente/planes/plan-refactor-rendimiento-2026-10-10.md` — `10AA-1` — refactor SOLID y rendimiento; planificado, sin ejecutar (F0 línea base al aprobar).
- `Agente/planes/plan-119A-7-agente-solido-bench-2026-09-11.md` — `119A-7` — auditoría del núcleo vs referencias + bench propio; F2 en curso, F3–F5 pendientes.
- `Agente/planes/plan-migracion-tauri-glib-2026-10-12.md` — `08AA-3` — migración Tauri a gtk4 para cerrar `glib 0.18.5`; activo en vigilancia (próxima revisión 2026-11-12).

- `../Agente/planes/plan-hallazgos-productos-2026-12-16.md` — `16CA-1` — bajar a cero los hallazgos del gate; ola 5.
