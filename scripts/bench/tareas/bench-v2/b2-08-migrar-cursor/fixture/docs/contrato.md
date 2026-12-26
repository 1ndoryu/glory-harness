# Contrato de paginación por cursor

- `Repositorio.listar(cursor=None, limite=10)` devuelve `(items, siguiente)`.
- `cursor` es el `id` del último item de la página anterior; `None` empieza
  por el principio. Un cursor que no existe lanza `ErrorCursor`.
- `siguiente` es el `id` del último item de la página actual si quedan más
  items; si no, `None`.
- `Servicio.listar(cursor=None, limite=10)` valida `limite` entero entre 1 y
  100 (si no, `ErrorCursor`) y devuelve `{'items': [...], 'siguiente': ...}`.
- `api.listar(servicio, cursor=None, limite=10)` devuelve el mismo dict.
- Los items se ordenan por `id` ascendente.
