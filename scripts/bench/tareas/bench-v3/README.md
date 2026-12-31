# bench-v3

Examen abierto multi-lenguaje (Python, Rust y TypeScript) con tests ocultos
post-run, sin juez LLM. `bench-v2` queda congelado: no se edita ni se mezcla
con este.

## Checklist de contrato (obligatorio en cada tarea)

Cada tarea nace de un contrato explícito en `fixture/docs/contrato.md` que
responde, sin ambigüedad, estos puntos (los tests ocultos solo pueden
comprobar lo que el contrato declara):

1. **Excepción o error exacto:** clase o variante concreta, atributos (p. ej.
   `linea`) y prioridad entre errores.
2. **Tipo de retorno exacto:** cadena frente a lista, `Result` frente a
   `Option`, etc.
3. **Forma exacta de registros e items:** campos, claves, orden, ausencia de
   claves extra y forma de los elementos de listas.
4. **Normalización de cadenas:** recortes, mayúsculas/minúsculas, colapso de
   espacios y sensibilidad a mayúsculas.
5. **Valores originales frente a normalizados:** qué campo conserva el texto
   original y cuál el normalizado.
6. **Validaciones de rango y formato:** límites inclusivos o exclusivos, solo
   dígitos ASCII, fechas reales, etc.
7. **Formato de salida exacto:** cabecera, separadores, orden, salto de línea
   final ausente y comportamiento con entrada vacía.

## Estructura

`tareas/bench-v3/<id>/`:

- `tarea.json`: `id`, `familia`, `lenguaje` (`python`, `rust` o
  `typescript`), `titulo`, `prompt`, `evaluar` (checks de `bench_v1`) y
  `solucion`.
- `fixture/`: repo visible con `docs/contrato.md`, README, tests visibles y
  código base; se copia a un workspace temporal (el original no se toca).
- `oculto/`: tests de aceptación que se inyectan solo al terminar el agente.

Los checks `archivo_igual` protegen `docs/contrato.md`, los tests visibles y
los tipos dados para que el agente no los altere.

## Ejecución y validación (coste $0 sin LLM)

```bash
python3 scripts/bench/bench_v2.py --bench bench-v3 --listar
python3 scripts/bench/bench_v2.py --bench bench-v3 --validar
python3 scripts/bench/bench_v2.py --bench bench-v3 --tarea b3-01-informes-ventas --falso
```

`--validar` comprueba por tarea que la solución de referencia pasa el oculto y
que el fixture intacto falla todos los checks `comando`. `pruebas_bench.py`
cubre la carga, el contrato y la validación local (Python y TypeScript); Rust
se valida donde haya `cargo` (en colab: `GLORY_BENCH_CARGO=1`).

## Lenguajes

- **Python:** `python3 -m unittest discover -q -s . -p test_oculto_*.py`.
- **Rust:** crate sin dependencias con `[workspace]` propio en `Cargo.toml`;
  `cargo test --offline --quiet --target-dir target --test test_oculto_*`
  (`--target-dir target` relativo al workspace aísla del `CARGO_TARGET_DIR`
  global del motor y evita reutilizar artefactos rancios por mtime).
- **TypeScript:** Node 24 ejecuta `.ts` con type stripping; `package.json`
  con `"type": "module"`, imports con extensión `.ts`, `import type` para
  tipos y sin `enum` ni propiedades de parámetro; `node --test
  tests/test_oculto_*.test.ts`.

## Primera tanda

- `b3-01-informes-ventas` (python): carga y resumen de ventas.
- `b3-02-tarifas-tramos` (rust): carga y formato de tramos tarifarios.
- `b3-03-reservas-agenda` (typescript): carga y formato de reservas.

## Segunda tanda

- `b3-04-turnos-caja` (python): movimientos `fecha|tipo|importe|concepto` con
  fechas reales, importes estrictos, resumen y cierre por día.
- `b3-05-inventario-almacen` (rust): existencias `codigo;pasillo;cantidad;minimo`
  con normalización, duplicados, reposición ordenada y formato.
- `b3-06-plantillas-texto` (typescript): render de `{{nombre}}` con errores
  posicionados (sintaxis y claves desconocidas) y listado de claves.

## Tercera tanda

- `b3-07-citas-agenda` (python, `depuracion`): corrige un paquete con bugs
  plantados: líneas útiles frente a numeración real, fechas reales y
  bisiestos, horas y duraciones estrictas, rango hasta 24:00, sala
  normalizada, solapes por sala semiabiertos y formato ordenado.
- `b3-08-facturas-tipos` (rust, `refactor`): migra la API legada de cadenas
  (`src/legado.rs`) a la API tipada (`Factura`, `Estado`, `Resumen`,
  `ErrorFactura`) con errores posicionados, resumen sin anuladas y formato
  `TOTAL|...`.
- `b3-09-notas-cli` (typescript, `terminal`): corrige el CLI `notas`
  (`listar` y `resumen`) con ids 1..9999 sin duplicados, etiquetas
  normalizadas y deduplicadas, orden numérico, resumen con conteo por nota y
  contrato de terminal: código 0/2, stdout vacío y stderr exacto.

## Congelado

Una tarea publicada no se edita. Si satura o resulta ambigua se sustituye por
otra más discriminante y el contrato se corrige antes de añadirla.
