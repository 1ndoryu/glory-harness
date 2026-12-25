# Roadmap — glory-harness

**Objetivo.** Alcanzar el estado del arte en harness de IA: primero el núcleo y el CLI sólidos; después una TUI sólida estilo OpenCode; y al final, con el motor sólido, la interfaz (app de escritorio), ultra eficiente y completa como Claude Code y OpenCode. La interfaz no se hace hasta que la usuaria decida la identidad visual.

**Orden.** 1) **CLI sólido** (núcleo + CLI funcionando bien; foco actual). 2) **TUI sólida** (interfaz de texto a pantalla completa sobre el mismo núcleo, copiando la TUI de OpenCode en todo lo posible). 3) **Con el motor sólido, la interfaz final** (app de escritorio, cuando el motor sea sólido).

**Independencia de gloryapi.** glory-harness es independiente de gloryapi (gateway local retirado del área el 2026-12-15): prohibido el proveedor `glory`, la URL local `127.0.0.1:3101` y las claves `GLORY_API_KEY`/`GLORY_API`/`EMPERO_API_KEY`; solo proveedores directos (commandcode, deepseek, groq, cerebras, opencode-go, sybil). Tarea `25CA-1` cerrada (`00767c7`); plan archivado en [`Agente/planes/completados/plan-independencia-gloryapi-2026-12-25.md`](Agente/planes/completados/plan-independencia-gloryapi-2026-12-25.md).

**Reglas de medida (todo lo medible):**
- Rendimiento: superar a `jcode` (https://jcode.sh/) en uso de RAM y CPU bajo los mismos escenarios fijos.
- Benchmarks: superar a `mini-swe-agent` (https://github.com/swe-agent/mini-swe-agent), `opencode` y `jcode` sobre nuestro bench propio (barato, rápido y útil), alimentado por investigación de benches públicos y fallos reales de dogfooding. El bench evoluciona por versiones (`bench-v1`, `bench-v2`…): nunca se editan tareas ya congeladas para no romper la comparativa histórica, y cuando una versión satura o se queda corta se promueve la siguiente midiendo de nuevo las referencias.
- Coste y determinismo: sin presupuesto de API; cualquier prueba usa **Hy4.1 flash** (`hy4-flash`), el modelo más barato de la API de `opencode`, con razonamiento medio, `temperature=0` (y semilla fija si aplica) en el mínimo de ejecuciones (`n=1`), dentro de la cuota diaria de $2 para el bench. Reducir tokens y turnos sin perder inteligencia ni tiempo, validando con pruebas deterministas a coste $0 y un segundo modelo gratis (`qwen/qwen3.8-27b` en Groq, `GROQ_API` en `~/.glory-harness.env`) para evitar sobreajuste. La clave de `opencode` está en `glory-agent/.env` (`OPENCODE_GO_API_KEY_2`; la lee `%USERPROFILE%/bin/deepseek-proxy.mjs`), base `https://opencode.ai/zen/go/v1`; nunca se copia a logs, docs ni commits.
- Referencias (código abierto, versiones congeladas en la bitácora): `jcode` (rendimiento), `opencode` (código sólido, TUI y escritorio), `mini-swe-agent` (referencia de benchmark: dato citado «38 con glm 5.3 flash, igual que Claude Code y por encima con gpt luna 6»; fijar nombre exacto del benchmark, split y fecha en `V0`). Su CLI interactivo (`mini` v3.1.0) probado el 2026-12-25 en la terminal integrada de OpenCode con el modelo gratis de Sybil Hub `openai/Qwen/Qwen3.8-27B-FP8` (`unbilled` hasta 2026-01-01; clave `SYBIL_API_KEY` del entorno habitual vía base OpenAI-compatible del hub): referencia de interfaz REPL para los ejes ejecución y paridad.

**Bucle de trabajo (CLI, dos velocidades).** El CLI avanza por vueltas acotadas registradas en [`Agente/documentacion/bucle-cli-2026-12-24.md`](Agente/documentacion/bucle-cli-2026-12-24.md), sin backlog de tareas ni planes pesados; cada vuelta cierra con `sentinela close "glory-harness" --tarea V<N>`. Arranque: `V0` fija la línea base (referencias, escenarios de rendimiento, `canario-v1` y `bench-v1`) antes de la primera vuelta corta:
- **Vuelta corta (`V<N>`, 1 foco, 1–2 cambios acotados):**
  1. **Detectar en 1 eje o en uso real (dogfooding):** rotar el foco (`rendimiento` vs `jcode`, `ejecución` vs `mini-swe-agent`, `paridad selectiva` vs `opencode` —incluye la paridad visual de TUI—, `coste` de API o fallos en trabajo real), sin re-auditar los 5 frentes cada vez.
  2. **Hipótesis y filtro anti-hinchazón:** elegir 1 brecha y su delta esperado. Todo lo tomado de `opencode` justifica valor real y no puede degradar RAM/CPU ni tokens sin beneficio claro.
  3. **Implementar y probar a coste $0:** pruebas deterministas de lo tocado (tools, errores, reintentos, compactación, TUI con fixtures/replay) y `sentinela check` solo sobre lo tocado.
  4. **Verificar impacto:** re-medir el mismo escenario antes vs después. Si la vuelta tocó prompts, loop o tools, correr `canario-v1` (3–5 micro-tareas locales, `temperature=0`, `n=1`). Si no mejora o rompe otro eje, revertir o ajustar antes de cerrar.
  5. **Cerrar y afinar:** anotar commit y deltas en la bitácora, mandar a la cola del siguiente bench (`bench-v(K+1)`) cualquier fallo real que el bench actual no habría cazado y ajustar el protocolo si alguna medición no aportó señal.
- **Hito de contraste (cada 5–10 vueltas acumuladas):**
  1. **Medir en el bench vigente (`bench-vK`):** correr el núcleo congelado frente a las referencias con el mismo modelo (más un segundo modelo si hay cuota gratuita) para medir progreso real con la misma vara.
  2. **Mejorar el propio bench (`bench-v(K+1)`):** investigar benches públicos, podar tareas saturadas o con poca señal y reemplazarlas (tamaño, tiempo y coste acotados; entra una tarea mejor, sale una inútil) con huecos reales de dogfooding y validación automática sin juez LLM, acelerando/abaratando el runner; promover `bench-v(K+1)` a núcleo vigente con nueva baseline de referencias cuando `bench-vK` pierda poder de comparación.
  3. **Revisión estructural:** `sentinela check --all`, logs, sesiones largas y arquitectura.
  4. **Salida al escritorio:** contrastar la bitácora contra los umbrales de salida de `Agente/documentacion/bucle-cli-2026-12-24.md` para desbloquear `24CA-1`.

**Contexto técnico.** Workspace Rust (`core` + `cli`) y desktop Tauri aparte (`desktop/src-tauri`, workspace propio: necesita WebKitGTK/glib, que el taller 66 no tiene) con UI Tauri 2; rama `main` y gate `sentinela check` / `sentinela test` (`package.json` raíz retirado el 2026-12-24 para que el gate no pida `tsc` en la raíz). El gate completo (clippy + suite del workspace) quedó verde en la 66 el 2026-12-24 (`f211911` + `2183bf5`). El front actual (`desktop/ui`) y `scripts/quality/` quedan como legacy fuera del gate (`.sentinelaignore`, 2026-12-24). Los hallazgos de `sentinela check --all` (275 activos el 2026-12-24: cli/src 168, core/src 69, desktop/src-tauri 34, examples 4) se bajan a medida que se tocan los archivos; no hay tarea para bajarlos a cero. El desktop corre nativo en Linux (`scripts/desktop-correr-linux.sh`, tmux `gh-desktop`); el navegador interno WebView2 es exclusivo de Windows.

## Siguiente bloque

El CLI avanza por vueltas del bucle (`V0` en [`Agente/documentacion/bucle-cli-2026-12-24.md`](Agente/documentacion/bucle-cli-2026-12-24.md)), sin tareas individuales ni planes; la antigua `24CA-2` (paridad visual del CLI con `opencode`) queda absorbida en el foco de paridad selectiva del bucle.

## Pendientes

- [ ] `24CA-1` — **Front nuevo desde cero (F0: stack, arquitectura y base).** Depende de que el CLI funcione bien y de que la usuaria decida la identidad visual; no se hace interfaz antes. Hecho cuando `Agente/documentacion/arquitectura/front-nuevo-2026-12-24.md` fije el stack, la arquitectura y la carpeta del front nuevo, y la base mínima compile (`tsc --noEmit` y `vite build` verdes) y la ventana Tauri abra con esa base. El front legacy (`desktop/ui/LEGACY.md`) no se toca; si el front nuevo ocupa `desktop/ui`, quitar `desktop/ui/` de `.sentinelaignore`.

## Bloqueos

## Planes activos
