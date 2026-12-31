import test from "node:test";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdtempSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";

const CLI = resolve("src/cli.ts");

function ejecutar(args: string[]): { codigo: number | null; salida: string; error: string } {
  const resultado = spawnSync(process.execPath, [CLI, ...args], { encoding: "utf8" });
  return { codigo: resultado.status, salida: resultado.stdout, error: resultado.stderr };
}

function archivoTemporal(contenido: string): string {
  const carpeta = mkdtempSync(join(tmpdir(), "notas-visibles-"));
  const ruta = join(carpeta, "notas.txt");
  writeFileSync(ruta, contenido, "utf8");
  return ruta;
}

test("listar ordena por id numerico y normaliza etiquetas", () => {
  const ruta = archivoTemporal("2|Comprar pan|Casa, Urgente\n10|Llamar|trabajo\n1|Leer|Casa\n");
  const resultado = ejecutar(["listar", ruta]);
  assert.equal(resultado.codigo, 0);
  assert.equal(
    resultado.salida,
    "1|Leer|casa\n2|Comprar pan|casa,urgente\n10|Llamar|trabajo\n",
  );
  assert.equal(resultado.error, "");
});

test("resumen ordena etiquetas y cuenta notas", () => {
  const ruta = archivoTemporal("1|A|Zeta, alfa\n2|B|alfa\n3|C|\n");
  const resultado = ejecutar(["resumen", ruta]);
  assert.equal(resultado.codigo, 0);
  assert.equal(resultado.salida, "TOTAL|3\nalfa|2\nzeta|1\n");
  assert.equal(resultado.error, "");
});

test("error de linea usa codigo 2 y stderr", () => {
  const ruta = archivoTemporal("1|A|ok\n2|B|etiqueta mala\n");
  const resultado = ejecutar(["listar", ruta]);
  assert.equal(resultado.codigo, 2);
  assert.equal(resultado.salida, "");
  assert.equal(resultado.error, "error: linea 2 etiquetas\n");
});

test("uso y archivo inexistente", () => {
  const uso = ejecutar(["listar"]);
  assert.equal(uso.codigo, 2);
  assert.equal(uso.salida, "");
  assert.equal(uso.error, "uso: listar <archivo> | resumen <archivo>\n");
  const faltante = ejecutar(["listar", join(tmpdir(), "no-existe-notas-visibles.txt")]);
  assert.equal(faltante.codigo, 2);
  assert.equal(faltante.salida, "");
  assert.equal(faltante.error, "error: archivo\n");
});
