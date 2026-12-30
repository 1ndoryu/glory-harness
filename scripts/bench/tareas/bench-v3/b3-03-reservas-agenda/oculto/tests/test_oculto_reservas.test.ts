import test from "node:test";
import assert from "node:assert/strict";
import { cargarReservas, formatearAgenda } from "../src/agenda.ts";
import { ErrorReserva } from "../src/errores.ts";
import type { Reserva } from "../src/modelo.ts";

function reserva(parcial: Partial<Reserva>): Reserva {
  return {
    sala: "sala norte",
    salaOriginal: "sala norte",
    fecha: "2026-03-01",
    horas: 2,
    responsable: "Ana",
    ...parcial,
  };
}

function esErrorReserva(error: unknown, linea: number): boolean {
  assert.ok(error instanceof ErrorReserva, `se esperaba ErrorReserva: ${String(error)}`);
  assert.equal(error.linea, linea);
  return true;
}

test("carga omite blancas y conserva orden", () => {
  const lineas = [
    "  Sala   Norte ,2026-03-01,2,Ana",
    "",
    "   ",
    "sala sur,2024-02-29,12,Luis",
    "sala norte,2026-03-01,03,Ana",
  ];
  assert.deepEqual(cargarReservas(lineas), [
    reserva({ sala: "sala norte", salaOriginal: "Sala   Norte" }),
    reserva({ sala: "sala sur", salaOriginal: "sala sur", fecha: "2024-02-29", horas: 12, responsable: "Luis" }),
    reserva({ horas: 3 }),
  ]);
});

test("normaliza sala y conserva original y responsable", () => {
  const [primera] = cargarReservas(["  Sala   Norte ,2026-03-01,2,  Ana  María "]);
  assert.equal(primera.sala, "sala norte");
  assert.equal(primera.salaOriginal, "Sala   Norte");
  assert.equal(primera.responsable, "Ana  María");
});

test("vacio y solo blancas", () => {
  assert.deepEqual(cargarReservas([]), []);
  assert.deepEqual(cargarReservas(["", "   "]), []);
});

test("campos y vacios invalidos", () => {
  const casos = [
    "sala,2026-03-01,2",
    "sala,2026-03-01,2,Ana,extra",
    ",2026-03-01,2,Ana",
    "sala,2026-03-01,2,",
  ];
  for (const caso of casos) {
    assert.throws(() => cargarReservas([caso]), (error: unknown) => esErrorReserva(error, 1), `caso: ${caso}`);
  }
});

test("fechas invalidas lanzan ErrorReserva", () => {
  const fechas = [
    "2025-02-29", "2026-02-30", "2026-13-01", "2026-00-10", "2026-1-05", "2026/01/05", "2026-04-31", "",
  ];
  for (const fecha of fechas) {
    assert.throws(
      () => cargarReservas([`sala,${fecha},2,Ana`]),
      (error: unknown) => esErrorReserva(error, 1),
      `fecha: ${fecha}`,
    );
  }
});

test("horas invalidas lanzan ErrorReserva", () => {
  const valores = ["0", "13", "-1", "+1", "1.5", "abc", ""];
  for (const horas of valores) {
    assert.throws(
      () => cargarReservas([`sala,2026-03-01,${horas},Ana`]),
      (error: unknown) => esErrorReserva(error, 1),
      `horas: ${horas}`,
    );
  }
});

test("tipo exacto de excepcion y numero de linea", () => {
  assert.throws(
    () => cargarReservas(["", "sala,2026-03-01,1,Ana", "sala,2026-02-30,1,Ana"]),
    (error: unknown) => {
      assert.ok(error instanceof ErrorReserva);
      assert.equal(error.constructor, ErrorReserva);
      assert.equal(error.linea, 3);
      return true;
    },
  );
});

test("limites validos", () => {
  const [primera, segunda] = cargarReservas([
    "sala,2024-02-29,1,Ana",
    "sala,2026-12-31,12,Luis",
  ]);
  assert.equal(primera.horas, 1);
  assert.equal(segunda.fecha, "2026-12-31");
  assert.equal(segunda.horas, 12);
});

test("formatear vacio es cadena vacia", () => {
  assert.equal(formatearAgenda([]), "");
});

test("formatear devuelve texto exacto sin salto final", () => {
  const reservas: Reserva[] = [
    reserva({ sala: "sala sur", salaOriginal: "Sala Sur", fecha: "2026-03-02", horas: 1, responsable: "Luis" }),
    reserva({ sala: "sala norte", salaOriginal: "  Sala Norte ", fecha: "2026-03-02", horas: 2, responsable: "Ana" }),
    reserva({ sala: "sala norte", salaOriginal: "Sala Norte", fecha: "2026-03-01", horas: 12, responsable: "Ana" }),
  ];
  const texto = formatearAgenda(reservas);
  assert.equal(typeof texto, "string");
  assert.equal(
    texto,
    "sala|fecha|horas|responsable\n" +
      "sala norte|2026-03-01|12|Ana\n" +
      "sala norte|2026-03-02|2|Ana\n" +
      "sala sur|2026-03-02|1|Luis",
  );
  assert.equal(texto.endsWith("\n"), false);
});

test("formatear no muta el arreglo", () => {
  const reservas: Reserva[] = [
    reserva({ sala: "sala sur", fecha: "2026-03-02" }),
    reserva({ sala: "sala norte", fecha: "2026-03-01" }),
  ];
  const copia = reservas.map((r) => ({ ...r }));
  formatearAgenda(reservas);
  assert.deepEqual(reservas, copia);
});
