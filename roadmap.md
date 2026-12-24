# Roadmap — glory-harness

**Contexto.** Workspace Rust (`core` + `cli` + `desktop/src-tauri`) con UI Tauri 2; rama primaria `main` y gate `sentinela check`. El front actual (`desktop/ui`, TypeScript vanilla + Vite) y `scripts/quality/` (gate Sentinel/VarSense) quedan como legacy fuera del gate (`.sentinelaignore`, 2026-12-24); el front nuevo se hace desde cero (`24CA-1`). El desktop corre nativo en Linux (`scripts/desktop-correr-linux.sh`, tmux `gh-desktop`); el navegador interno WebView2 sigue siendo exclusivo de Windows.

## Siguiente bloque

- [ ] `24CA-1` — **Front nuevo desde cero (F0: stack, arquitectura y base).** Hecho cuando `Agente/documentacion/arquitectura/front-nuevo-2026-12-24.md` fije el stack, la arquitectura y la carpeta del front nuevo, y la base mínima compile (`tsc --noEmit` y `vite build` verdes) y la ventana Tauri abra con esa base. El front legacy (`desktop/ui/LEGACY.md`) no se toca; si el front nuevo ocupa `desktop/ui`, quitar `desktop/ui/` de `.sentinelaignore`.

## Pendientes

- [ ] `16CA-1` — **Bajar a cero los 275 hallazgos de `sentinela check --all`.** Medido el 2026-12-24: 413 en total; 138 son legacy fuera del gate con `.sentinelaignore` (128 del front `desktop/ui` + 10 de `scripts/quality/`) y quedan 275 activos: cli/src 168, core/src 69, desktop/src-tauri 34, examples 4. Mayores: 74 `rusqlite-bloqueante-en-async`, 69 `anidacion-excesiva`, 37 `resultado-ignorado-rs`, 25 `archivo-enorme`, 22 `lock-a-traves-await-rs`, 11 `path-join-sin-canonicalize`. Plan: `../Agente/planes/plan-hallazgos-productos-2026-12-16.md` (ola 5). Hecho cuando `sentinela check --all` da 0, la compilación o el type-check pasan y las pruebas de lo tocado están en verde. · prioridad: media · urgencia: normal

## Bloqueos

## Planes activos

- `../Agente/planes/plan-hallazgos-productos-2026-12-16.md` — `16CA-1` — bajar a cero los hallazgos del gate; ola 5.
