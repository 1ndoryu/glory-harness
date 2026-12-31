import test from "node:test";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdtempSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { ErrorNota } from "../src/errores.ts";
import { cargarNotas, listarNotas, resumirNotas } from "../src/notas.ts";
import type { Nota } from "../src/modelo.ts";

const CLI = resolve("src/cli.ts");

type Ejecucion = { codigo: number | null; salida: string; error: string };

function ejecutar(args: string[]): Ejecucion {
  const resultado = spawnSync(process.execPath, [CLI, ...args], { encoding: "utf8" });
  return { codigo: resultado.status, salida: resultado.stdout, error: resultado.stderr };
}

function conArchivo<T>(contenido: string, fn: (ruta: string) => T): T {
  const carpeta = mkdtempSync(join(tmpdir(), "notas-oculto-"));
  const ruta = join(carpeta, "notas.txt");
  writeFileSync(ruta, contenido, "utf8");
  return fn(ruta);
}

function errorDe(texto: string): ErrorNota {
  let capturado: unknown;
  try {
    cargarNotas(texto);
  } catch (error) {
    capturado = error;
  }
  assert.ok(capturado instanceof ErrorNota, `se esperaba ErrorNota: ${String(capturado)}`);
  return capturado;
}

test("carga omite blancas, conserva orden y normaliza", () => {
  const texto =
    "  007 |  Comprar   pan  |  Casa , URGENTE, casa \r\n\r\n   \n10|Llamar|trabajo\n1|Leer|";
  const notas = cargarNotas(texto);
  assert.deepEqual(notas, [
    { id: 7, texto: "Comprar   pan", etiquetas: ["casa", "urgente"] },
    { id: 10, texto: "Llamar", etiquetas: ["trabajo"] },
    { id: 1, texto: "Leer", etiquetas: [] },
  ]);
  assert.ok(Array.isArray(notas));
  assert.notEqual(notas[0].etiquetas, notas[1].etiquetas);
});

test("texto vacio y solo blancas devuelve arreglo vacio", () => {
  assert.deepEqual(cargarNotas(""), []);
  assert.deepEqual(cargarNotas("\n\n  \n\t\n"), []);
  assert.deepEqual(cargarNotas("1|A|\n"), [{ id: 1, texto: "A", etiquetas: [] }]);
  assert.deepEqual(cargarNotas("1|A|\r\n"), [{ id: 1, texto: "A", etiquetas: [] }]);
});

test("ids validos en los bordes", () => {
  const notas = cargarNotas("1|A|\n9999|B|\n007|C|\n0000000000000000008|D|");
  assert.deepEqual(notas.map((nota) => nota.id), [1, 9999, 7, 8]);
});

test("ids invalidos", () => {
  const invalidos = ["0", "0000", "10000", "-1", "+1", "1.0", "1e2", "abc", "", "12a", "１２", "1 2", "99999999999999999999"];
  for (const id of invalidos) {
    const error = errorDe(`${id}|Texto|ok`);
    assert.equal(error.motivo, "id", id);
    assert.equal(error.linea, 1, id);
  }
});

test("duplicado por valor y prioridad sobre texto y etiquetas", () => {
  const error = errorDe("7|A|ok\n007|B|ok");
  assert.equal(error.motivo, "id");
  assert.equal(error.linea, 2);
  assert.equal(errorDe("7|A|ok\n7|B|ok").linea, 2);
  assert.equal(errorDe("7|A|ok\n\n   \n7|B|ok").linea, 4);
  const texto = errorDe("7|A|ok\n007||ok");
  assert.equal(texto.motivo, "id");
  assert.equal(texto.linea, 2);
  const etiquetas = errorDe("7|A|ok\n7|B|mala etiqueta");
  assert.equal(etiquetas.motivo, "id");
  assert.equal(etiquetas.linea, 2);
});

test("texto conserva espacios internos y no puede quedar vacio", () => {
  const notas = cargarNotas("1|  Hola   mundo  |\n2|ñ 😀|\n3|  x  |");
  assert.equal(notas[0].texto, "Hola   mundo");
  assert.equal(notas[1].texto, "ñ 😀");
  assert.equal(notas[2].texto, "x");
  for (const linea of ["1||", "1|   |ok", "1||ok"]) {
    const error = errorDe(linea);
    assert.equal(error.motivo, "texto", linea);
    assert.equal(error.linea, 1, linea);
  }
});

test("etiquetas: minusculas ASCII, guiones y dedupe", () => {
  const notas = cargarNotas("1|A|Casa, Urgente, casa, A-b-9, 007, -, a--b\n2|B|\n3|C|   \n");
  assert.deepEqual(notas[0].etiquetas, ["casa", "urgente", "a-b-9", "007", "-", "a--b"]);
  assert.deepEqual(notas[1].etiquetas, []);
  assert.deepEqual(notas[2].etiquetas, []);
});

test("etiquetas invalidas", () => {
  const invalidas = [
    "casa,", ",casa", "a,,b", "a b", "casa!", "ñ", "á", "a_b", "a.b",
    "a/b", "a:b", "casa;urgente", "a\tb", "casa,,urgente", "a,b c",
  ];
  for (const etiquetas of invalidas) {
    const error = errorDe(`1|A|${etiquetas}`);
    assert.equal(error.motivo, "etiquetas", etiquetas);
    assert.equal(error.linea, 1, etiquetas);
  }
});

test("campos exactos y linea 1-based con blancas", () => {
  for (const linea of ["1|A", "1|A|b|c", "solo", "|"]) {
    const error = errorDe(linea);
    assert.equal(error.motivo, "campos", linea);
    assert.equal(error.linea, 1, linea);
  }
  assert.equal(errorDe("\n\n1|A|ok\n2|B").linea, 4);
  assert.equal(errorDe("1|A|ok\r\n\r\n   \n2|B|mala etiqueta").linea, 4);
  assert.equal(errorDe("   \n  1|A").linea, 2);
});

test("ErrorNota: nombre, mensaje y atributos", () => {
  const error = errorDe("1|A|ok\n2|B|mala etiqueta");
  assert.equal(error.name, "ErrorNota");
  assert.equal(error.message, "etiquetas en 2");
  assert.equal(error.motivo, "etiquetas");
  assert.equal(error.linea, 2);
  assert.ok(error instanceof Error);
});

test("listarNotas: orden numerico, sin salto final y vacio", () => {
  const notas: Nota[] = [
    { id: 10, texto: "Diez", etiquetas: ["b", "a"] },
    { id: 2, texto: "Dos", etiquetas: [] },
    { id: 1, texto: "Uno", etiquetas: ["x"] },
  ];
  const copia = notas.map((nota) => ({ ...nota, etiquetas: [...nota.etiquetas] }));
  const texto = listarNotas(notas);
  assert.equal(texto, "1|Uno|x\n2|Dos|\n10|Diez|b,a");
  assert.equal(listarNotas([]), "");
  assert.deepEqual(notas, copia);
  const empate = listarNotas([
    { id: 5, texto: "Primera", etiquetas: [] },
    { id: 5, texto: "Segunda", etiquetas: [] },
  ]);
  assert.equal(empate, "5|Primera|\n5|Segunda|");
});

test("resumirNotas: total, conteo por nota y orden JS", () => {
  assert.equal(resumirNotas([]), "TOTAL|0");
  const notas: Nota[] = [
    { id: 1, texto: "A", etiquetas: ["z1", "a-b", "a-b"] },
    { id: 2, texto: "B", etiquetas: ["a2", "z1"] },
    { id: 3, texto: "C", etiquetas: [] },
    { id: 4, texto: "D", etiquetas: ["a1"] },
  ];
  const copia = notas.map((nota) => ({ ...nota, etiquetas: [...nota.etiquetas] }));
  assert.equal(resumirNotas(notas), "TOTAL|4\na-b|1\na1|1\na2|1\nz1|2");
  assert.deepEqual(notas, copia);
});

test("cli listar: exito y archivo sin notas", () => {
  conArchivo("2|Comprar pan|Casa, urgente\n10|Llamar|trabajo\n1|Leer|\n", (ruta) => {
    const r = ejecutar(["listar", ruta]);
    assert.equal(r.codigo, 0);
    assert.equal(r.salida, "1|Leer|\n2|Comprar pan|casa,urgente\n10|Llamar|trabajo\n");
    assert.equal(r.error, "");
  });
  conArchivo("\n  \n", (ruta) => {
    const r = ejecutar(["listar", ruta]);
    assert.equal(r.codigo, 0);
    assert.equal(r.salida, "");
    assert.equal(r.error, "");
  });
});

test("cli resumen: exito y archivo vacio", () => {
  conArchivo("1|A|Zeta, alfa\n2|B|alfa\n3|C|\n", (ruta) => {
    const r = ejecutar(["resumen", ruta]);
    assert.equal(r.codigo, 0);
    assert.equal(r.salida, "TOTAL|3\nalfa|2\nzeta|1\n");
    assert.equal(r.error, "");
  });
  conArchivo("", (ruta) => {
    const r = ejecutar(["resumen", ruta]);
    assert.equal(r.codigo, 0);
    assert.equal(r.salida, "TOTAL|0\n");
    assert.equal(r.error, "");
  });
});

test("cli uso: argumentos invalidos", () => {
  const casos = [[], ["listar"], ["resumen"], ["otro", "x"], ["listar", "a", "b"], ["Listar", "x"]];
  for (const args of casos) {
    const r = ejecutar(args);
    assert.equal(r.codigo, 2, args.join(" "));
    assert.equal(r.salida, "", args.join(" "));
    assert.equal(r.error, "uso: listar <archivo> | resumen <archivo>\n", args.join(" "));
  }
});

test("cli archivo inexistente o directorio", () => {
  const r = ejecutar(["listar", join(tmpdir(), "no-existe-notas-oculto.txt")]);
  assert.equal(r.codigo, 2);
  assert.equal(r.salida, "");
  assert.equal(r.error, "error: archivo\n");
  const directorio = mkdtempSync(join(tmpdir(), "notas-dir-"));
  const d = ejecutar(["resumen", directorio]);
  assert.equal(d.codigo, 2);
  assert.equal(d.salida, "");
  assert.equal(d.error, "error: archivo\n");
});

test("cli error de linea: codigo 2, stdout vacio y stderr exacto", () => {
  const casos: Array<[string, string]> = [
    ["1|A|ok\n2|B|mala etiqueta\n", "error: linea 2 etiquetas\n"],
    ["1|A|ok\n\n\n2|B\n", "error: linea 4 campos\n"],
    ["0|A|ok\n", "error: linea 1 id\n"],
    ["1|A|ok\n1|B|ok\n", "error: linea 2 id\n"],
    ["1||ok\n", "error: linea 1 texto\n"],
  ];
  for (const [contenido, esperado] of casos) {
    conArchivo(contenido, (ruta) => {
      const r = ejecutar(["listar", ruta]);
      assert.equal(r.codigo, 2, contenido);
      assert.equal(r.salida, "", contenido);
      assert.equal(r.error, esperado, contenido);
      const resumen = ejecutar(["resumen", ruta]);
      assert.equal(resumen.codigo, 2, contenido);
      assert.equal(resumen.salida, "", contenido);
      assert.equal(resumen.error, esperado, contenido);
    });
  }
});

test("cli acepta CRLF y ceros a la izquierda", () => {
  conArchivo("007|Comprar pan|Casa\r\n8|Llamar|Trabajo\r\n", (ruta) => {
    const r = ejecutar(["listar", ruta]);
    assert.equal(r.codigo, 0);
    assert.equal(r.salida, "7|Comprar pan|casa\n8|Llamar|trabajo\n");
    assert.equal(r.error, "");
  });
});
