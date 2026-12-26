# Especificación de caché

- `GestorCache(capacidad=3, ttl=60, reloj=None)`: `capacidad` entero >= 1 y
  `ttl` entero >= 0; `reloj` expone `ahora()` (por defecto `Reloj()`).
- `guardar(clave, valor, ttl=None)`: valida clave; `ttl` opcional entero >= 0;
  si la clave existe se actualiza y pasa a ser la más reciente; antes de
  expulsar se purgan las entradas expiradas; si sigue lleno se expulsa la
  menos usada (LRU) y se audita `cache_expulsada`; audita `cache_guardar`.
- `obtener(clave, defecto=None)`: valida clave; si no existe o expiró
  (`ahora - creado >= ttl`) devuelve `defecto`; una expiración se elimina, se
  cuenta y audita `cache_expirada`; un acierto actualiza LRU, cuenta y
  devuelve el valor.
- `invalidar(clave)`: valida clave; elimina si existe, audita
  `cache_invalidada` y devuelve `True`; si no existe devuelve `False`.
- `invalidar_prefijo(prefijo)`: valida prefijo; elimina claves que empiezan por
  el prefijo, audita `cache_invalidada_prefijo` con `cantidad` y devuelve el
  número eliminado.
- `metricas()`: devuelve `entradas`, `aciertos`, `fallos`, `expulsiones` y
  `expiraciones`.
- `ErrorCache` para cualquier entrada inválida. No se permiten stubs, `TODO`,
  `NotImplementedError` ni errores tragados.
