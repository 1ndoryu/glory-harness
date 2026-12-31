import test from "node:test";
import assert from "node:assert/strict";
import { listarClaves, renderizarPlantilla } from "../src/plantilla.ts";
import { ErrorPlantilla } from "../src/errores.ts";
import type { MotivoPlantilla } from "../src/modelo.ts";

function comprobarError(fn: () => unknown, motivo: MotivoPlantilla, posicion: number): void {
  let capturado: unknown;
  try {
    fn();
  } catch (error) {
    capturado = error;
  }
  assert.ok(capturado instanceof ErrorPlantilla, `se esperaba ErrorPlantilla: ${String(capturado)}`);
  assert.equal(capturado.name, "ErrorPlantilla");
  assert.equal(capturado.motivo, motivo);
  assert.equal(capturado.posicion, posicion);
  assert.equal(capturado.message, `${motivo} en ${posicion}`);
}

test("renderiza valores literales sin expandir ni reinterpretar", () => {
  const datos = { a: "{{b}}", b: "B", vacio: "", llaves: "x}}y{{z" };
  assert.equal(
    renderizarPlantilla("[{{a}}][{{vacio}}][{{llaves}}]", datos),
    "[{{b}}][][x}}y{{z]",
  );
});

test("recorta espacios y acepta nombres validos", () => {
  const datos = { a: "1", _x: "2", A1_b: "3", nombre_largo_9: "4", _: "5" };
  assert.equal(
    renderizarPlantilla("{{  a  }}{{_x}}{{ A1_b }}{{nombre_largo_9}}{{_}}", datos),
    "12345",
  );
});

test("texto fuera de marcadores se copia literal", () => {
  const plantilla = "línea 1 { suelto } y } fin\n{{v}}\ttab {{v}}";
  assert.equal(
    renderizarPlantilla(plantilla, { v: "✓" }),
    "línea 1 { suelto } y } fin\n✓\ttab ✓",
  );
});

test("plantilla vacia y sin marcadores", () => {
  assert.equal(renderizarPlantilla("", {}), "");
  assert.equal(renderizarPlantilla("hola", { a: "x" }), "hola");
  assert.equal(typeof renderizarPlantilla("hola", {}), "string");
  assert.deepEqual(listarClaves(""), []);
  assert.deepEqual(listarClaves("hola"), []);
  const claves = listarClaves("{{a}}");
  assert.ok(Array.isArray(claves));
  claves.push("z");
  assert.deepEqual(listarClaves("{{a}}"), ["a"]);
});

test("errores de sintaxis", () => {
  assert.equal(renderizarPlantilla("{{ a }}", { a: "ok" }), "ok");
  comprobarError(() => renderizarPlantilla("{{", {}), "sin_cerrar", 0);
  comprobarError(() => renderizarPlantilla("abc {{nombre", {}), "sin_cerrar", 4);
  comprobarError(() => renderizarPlantilla("}}", {}), "cierre_suelto", 0);
  comprobarError(() => renderizarPlantilla("abc}}def", {}), "cierre_suelto", 3);
  comprobarError(() => renderizarPlantilla("{{}}", {}), "vacio", 0);
  comprobarError(() => renderizarPlantilla("x{{   }}", {}), "vacio", 1);
  comprobarError(() => renderizarPlantilla("{{ 1a }}", {}), "nombre_invalido", 0);
  comprobarError(() => renderizarPlantilla("{{a-b}}", {}), "nombre_invalido", 0);
  comprobarError(() => renderizarPlantilla("{{a b}}", {}), "nombre_invalido", 0);
  comprobarError(() => renderizarPlantilla("{{á}}", {}), "nombre_invalido", 0);
  comprobarError(() => renderizarPlantilla("{{a{{b}}", {}), "nombre_invalido", 0);
  comprobarError(() => renderizarPlantilla("{{{a}}}", {}), "nombre_invalido", 0);
  comprobarError(() => renderizarPlantilla("{{a}b}}", {}), "nombre_invalido", 0);
  comprobarError(() => renderizarPlantilla("{{9}}", {}), "nombre_invalido", 0);
  comprobarError(() => renderizarPlantilla("{{a!}}", {}), "nombre_invalido", 0);
});

test("prioridad de sintaxis sobre claves desconocidas", () => {
  assert.equal(renderizarPlantilla("{{falta}}", { falta: "ok" }), "ok");
  comprobarError(() => renderizarPlantilla("{{falta}} {{", {}), "sin_cerrar", 10);
  comprobarError(() => renderizarPlantilla("{{falta}} }}", {}), "cierre_suelto", 10);
  comprobarError(() => renderizarPlantilla("{{falta}} {{mal nombre}}", {}), "nombre_invalido", 10);
  comprobarError(() => renderizarPlantilla("{{falta}} {{}}", {}), "vacio", 10);
});

test("clave desconocida en orden y solo propiedades propias", () => {
  comprobarError(() => renderizarPlantilla("{{a}} {{b}}", {}), "desconocida", 0);
  comprobarError(() => renderizarPlantilla("{{a}} {{b}}", { a: "x" }), "desconocida", 6);
  comprobarError(() => renderizarPlantilla("{{constructor}}", {}), "desconocida", 0);
  comprobarError(() => renderizarPlantilla("{{toString}}", {}), "desconocida", 0);
  comprobarError(() => renderizarPlantilla("{{__proto__}}", {}), "desconocida", 0);
  assert.equal(renderizarPlantilla("{{constructor}}", { constructor: "ok" }), "ok");
});

test("posiciones en unidades UTF-16", () => {
  comprobarError(() => renderizarPlantilla("😀{{x}}", {}), "desconocida", 2);
  assert.equal(renderizarPlantilla("😀{{x}}", { x: "y" }), "😀y");
  comprobarError(() => listarClaves("😀}}"), "cierre_suelto", 2);
  comprobarError(() => renderizarPlantilla("ñ{{", {}), "sin_cerrar", 1);
});

test("listar claves sin repetir y con las mismas validaciones", () => {
  assert.deepEqual(listarClaves("{{b}} {{a}} {{b}} {{ c }} {{a}}"), ["b", "a", "c"]);
  comprobarError(() => listarClaves("{{a}} {{}}"), "vacio", 6);
  comprobarError(() => listarClaves("{{a}} {{b"), "sin_cerrar", 6);
  comprobarError(() => listarClaves("{{a}} }}"), "cierre_suelto", 6);
  comprobarError(() => listarClaves("{{a}} {{b c}}"), "nombre_invalido", 6);
});

test("cierres sueltos despues de marcadores validos", () => {
  assert.equal(renderizarPlantilla("{{a}} fin", { a: "1" }), "1 fin");
  comprobarError(() => renderizarPlantilla("{{a}}}}", { a: "1" }), "cierre_suelto", 5);
  comprobarError(() => renderizarPlantilla("{{a}} {{b}} }}", { a: "1", b: "2" }), "cierre_suelto", 12);
});

test("no modifica datos ni plantilla y acepta objetos sin prototipo", () => {
  const datos = Object.freeze({ nombre: "Ana" });
  const plantilla = "Hola {{nombre}}";
  assert.equal(renderizarPlantilla(plantilla, datos), "Hola Ana");
  assert.equal(plantilla, "Hola {{nombre}}");
  const sinProto: Record<string, string> = Object.create(null);
  sinProto.a = "x";
  assert.equal(renderizarPlantilla("{{a}}", sinProto), "x");
  comprobarError(() => renderizarPlantilla("{{b}}", sinProto), "desconocida", 0);
});
