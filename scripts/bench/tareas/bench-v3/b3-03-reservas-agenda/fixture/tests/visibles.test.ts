import test from "node:test";
import assert from "node:assert/strict";
import { cargarReservas, formatearAgenda } from "../src/agenda.ts";

test("carga básica", () => {
  const reservas = cargarReservas([
    "sala norte,2026-03-01,2,Ana",
    "sala sur,2026-03-01,1,Luis",
  ]);
  assert.equal(reservas.length, 2);
  assert.deepEqual(reservas[0], {
    sala: "sala norte",
    salaOriginal: "sala norte",
    fecha: "2026-03-01",
    horas: 2,
    responsable: "Ana",
  });
});

test("formatea ordenado", () => {
  const reservas = cargarReservas([
    "sala sur,2026-03-01,1,Luis",
    "sala norte,2026-03-01,2,Ana",
  ]);
  assert.equal(
    formatearAgenda(reservas),
    "sala|fecha|horas|responsable\nsala norte|2026-03-01|2|Ana\nsala sur|2026-03-01|1|Luis",
  );
});
