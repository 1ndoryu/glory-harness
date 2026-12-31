#!/usr/bin/env node
/**
 * Entorno `dev` de la app de escritorio (24CA-1 F3a): un solo comando para los
 * dos modos con los que la usuaria ajusta la UI a mano.
 *
 *   node scripts/dev-app.mjs mock  → Vite en http://127.0.0.1:5183/?transporte=mock
 *                                   (fixture rico: 2 proyectos, historial con razonamiento,
 *                                    tools con diff, aprobación pendiente, consola y error;
 *                                    cero tokens LLM, HMR instantáneo)
 *   node scripts/dev-app.mjs real  → glory-harness web --puerto 8799 + Vite con ?transporte=http
 *                                   (turnos reales contra el núcleo; usa GLORY_HARNESS_BIN
 *                                    o el glory-harness del PATH)
 *
 * Requiere una vez: `npm --prefix desktop/app install`.
 */
import { spawn } from "node:child_process";
import { existsSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const raiz = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const app = join(raiz, "desktop", "app");
const modo = (process.argv[2] ?? "mock").toLowerCase();
const PUERTO_WEB = 8799;
const VITE_JS = join(app, "node_modules", "vite", "bin", "vite.js");

if (modo !== "mock" && modo !== "real") {
  console.error("uso: node scripts/dev-app.mjs [mock|real]");
  process.exit(2);
}
if (!existsSync(VITE_JS)) {
  console.error("falta desktop/app/node_modules: corre una vez `npm --prefix desktop/app install`");
  process.exit(1);
}

/** Solo hay dos procesos por sesión: el servidor web (modo real) y Vite. */
const MAX_HIJOS = 2;
const hijos = [];

function lanzar(orden, args, opciones = {}) {
  if (hijos.length >= MAX_HIJOS) {
    throw new Error(`demasiados procesos hijos (máximo ${MAX_HIJOS})`);
  }
  const hijo = spawn(orden, args, { stdio: "inherit", ...opciones });
  hijos.push(hijo);
  return hijo;
}

function cerrar() {
  for (const hijo of hijos) {
    if (hijo.exitCode === null) hijo.kill();
  }
}

process.on("SIGINT", () => {
  cerrar();
  process.exit(130);
});
process.on("SIGTERM", () => {
  cerrar();
  process.exit(143);
});

const binario = process.env.GLORY_HARNESS_BIN ?? "glory-harness";

async function esperarWeb() {
  for (let intento = 0; intento < 40; intento += 1) {
    try {
      const respuesta = await fetch(`http://127.0.0.1:${PUERTO_WEB}/healthz`, {
        signal: AbortSignal.timeout(800),
      });
      if (respuesta.ok) return true;
    } catch {
      /* el servidor todavía está arrancando: se reintenta en 250 ms */
    }
    await new Promise((listo) => setTimeout(listo, 250));
  }
  return false;
}

if (modo === "real") {
  console.log(`[dev:real] arrancando ${binario} web --puerto ${PUERTO_WEB}`);
  const web = lanzar(binario, ["web", "--puerto", String(PUERTO_WEB)], { cwd: raiz });
  web.on("error", (error) => {
    console.error(`[dev:real] no se pudo lanzar ${binario}: ${error.message} (define GLORY_HARNESS_BIN)`);
    process.exit(1);
  });
  const listo = await esperarWeb();
  if (!listo) {
    console.error(`[dev:real] el servidor no respondió en http://127.0.0.1:${PUERTO_WEB}/healthz`);
    cerrar();
    process.exit(1);
  }
}

const transporte = modo === "mock" ? "mock" : "http";
console.log(`[dev:${modo}] Vite en http://127.0.0.1:5183/?transporte=${transporte} (Ctrl+C para salir)`);
const vite = lanzar(process.execPath, [VITE_JS, "--open", `/?transporte=${transporte}`], { cwd: app });
vite.on("exit", (codigo) => {
  cerrar();
  process.exit(codigo ?? 0);
});
