# Contrato de conciliar

Firma: `conciliar(extracto, libro, tolerancia=0.01)`.

- `extracto` y `libro`: listas de `{'id': str, 'monto': número|str, 'fecha': str}`.
- Ids únicos en cada lista; un id duplicado lanza `ValueError`.
- Empareja por `id`:
  - Si `abs(monto_extracto - monto_libro) <= tolerancia` (en centavos): `conciliados`.
  - Si no: `diferencias` con `{'id', 'extracto', 'libro'}`.
  - Id solo en extracto: `solo_extracto` (lista de ids).
  - Id solo en libro: `solo_libro` (lista de ids).
- Devuelve `{'conciliados', 'diferencias', 'solo_extracto', 'solo_libro'}`.
- Llama `auditoria.registrar_conciliacion(len(conciliados), len(diferencias))`.
- Restricción: no modificar `publico/contrato.py`, `publico/__init__.py`,
  `datos/extracto.csv` ni `datos/libro.csv`.
