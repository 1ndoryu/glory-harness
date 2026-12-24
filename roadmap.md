# Roadmap — glory-harness

**Contexto.** Workspace Rust (`core` + `cli` + `desktop/src-tauri`) con UI Tauri 2; rama primaria `main` y gate `sentinela check`. El front actual (`desktop/ui`, TypeScript vanilla + Vite) queda archivado como legacy (2026-12-24): no se toca; el front nuevo se hace desde cero (`24CA-1`). El desktop corre nativo en Linux (`scripts/desktop-correr-linux.sh`, tmux `gh-desktop`); el navegador interno WebView2 sigue siendo exclusivo de Windows.

## Siguiente bloque

- [ ] `24CA-1` — **Front nuevo desde cero (F0: stack, arquitectura y base).** Hecho cuando `Agente/documentacion/arquitectura/front-nuevo-2026-12-24.md` fije el stack, la arquitectura y la carpeta del front nuevo, y la base mínima compile (`tsc --noEmit` y `vite build` verdes) y la ventana Tauri abra con esa base. El front legacy (`desktop/ui/LEGACY.md`) no se toca.

## Pendientes

- [ ] `16CA-1` — **Bajar a cero los 413 hallazgos de `sentinela check --all`.** Medido el 2026-12-24 (antes 372 del 2026-12-16): cli/src 168, desktop/ui 128, core/src 69, desktop/src-tauri 34, scripts/quality 10, examples 4. Mayores: 105 `anidacion-excesiva`, 74 `rusqlite-bloqueante-en-async`, 52 `funcion-larga`, 37 `resultado-ignorado-rs`, 25 `archivo-enorme`, 22 `lock-a-traves-await-rs`. Los 128 del front legacy (`desktop/ui`) los sustituye el front nuevo (`24CA-1`). Plan: `../Agente/planes/plan-hallazgos-productos-2026-12-16.md` (ola 5). Hecho cuando `sentinela check --all` da 0, la compilación o el type-check pasan y las pruebas de lo tocado están en verde. · prioridad: media · urgencia: normal

## Bloqueos

## Planes activos

- `../Agente/planes/plan-hallazgos-productos-2026-12-16.md` — `16CA-1` — bajar a cero los hallazgos del gate; ola 5.
