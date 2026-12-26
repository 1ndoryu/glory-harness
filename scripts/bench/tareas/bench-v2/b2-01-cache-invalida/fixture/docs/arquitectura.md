# Arquitectura

- `repositorio.py` guarda por `(tenant, id)`.
- `cache.py` es una caché en memoria por proceso.
- `servicio.py` orquesta lectura/escritura y caché.
- `api.py` expone respuestas JSON simples.

El tenant forma parte de la identidad de un producto: dos tenants pueden
tener el mismo `id` con precios distintos.
