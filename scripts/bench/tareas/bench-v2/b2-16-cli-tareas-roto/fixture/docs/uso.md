# Uso de tareas

- `Almacen.agregar(titulo, prioridad='media')`: título no vacío; prioridad
  `alta`, `media` o `baja`; no permite títulos duplicados ignorando
  mayúsculas/espacios; asigna ids `t1`, `t2`, ...; devuelve `Tarea`.
- `Almacen.listar()`: ordena por prioridad `alta` > `media` > `baja` y, a
  igual prioridad, por id ascendente.
- `Almacen.completar(id)`: marca `completada=True`; id desconocido lanza
  `ErrorTarea`; completar dos veces es idempotente.
- `parser.parsear(argv)`: `agregar <titulo> [--prioridad alta|media|baja]`,
  `listar`, `completar <id>`; cualquier uso inválido lanza `ErrorTarea`.
- `cli.main(argv=None, almacen=None)`: devuelve 0 y escribe en stdout
  `agregada:<id>:<prioridad>`, `completada:<id>` o líneas
  `id|prioridad|hecha|pendiente|titulo`; ante error devuelve 2 y escribe
  `error:<motivo>` en stderr. Si `almacen` es None crea uno nuevo.
