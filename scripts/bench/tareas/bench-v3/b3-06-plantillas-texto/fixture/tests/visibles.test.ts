import test from "node:test";
import assert from "node:assert/strict";
import { listarClaves, renderizarPlantilla } from "../src/plantilla.ts";
import { ErrorPlantilla } from "../src/errores.ts";

test("renderiza marcadores y conserva el resto", () => {
  const texto = renderizarPlantilla(
    "Hola {{ nombre }}, tienes {{n}} mensajes.\n{{ nombre }}",
    { nombre: "Ana", n: "3", sobra: "x" },
  );
  assert.equal(texto, "Hola Ana, tienes 3 mensajes.\nAna");
});

test("lista claves sin repetir en orden de aparición", () => {
  assert.deepEqual(listarClaves("{{b}} {{ a }} {{b}} {{c_1}}"), ["b", "a", "c_1"]);
});

test("plantilla vacía y sin marcadores", () => {
  assert.equal(renderizarPlantilla("", {}), "");
  assert.equal(renderizarPlantilla("texto {suelto} y } suelto", {}), "texto {suelto} y } suelto");
  assert.deepEqual(listarClaves("sin marcadores"), []);
});

test("error de sintaxis y clave desconocida", () => {
  assert.throws(() => renderizarPlantilla("{{", {}), (error: unknown) => {
    assert.ok(error instanceof ErrorPlantilla);
    assert.equal(error.motivo, "sin_cerrar");
    assert.equal(error.posicion, 0);
    return true;
  });
  assert.throws(() => renderizarPlantilla("{{falta}}", {}), (error: unknown) => {
    assert.ok(error instanceof ErrorPlantilla);
    assert.equal(error.motivo, "desconocida");
    assert.equal(error.posicion, 0);
    return true;
  });
});
