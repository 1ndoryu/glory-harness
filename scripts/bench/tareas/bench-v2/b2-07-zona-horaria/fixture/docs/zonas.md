# Zonas

- `bogota`: UTC-5.
- `madrid`: UTC+1.
- `utc`: UTC.

`a_utc(fecha_local, offset)` convierte una hora local a UTC restando el
offset; `desde_utc` hace la operación inversa. `proximos` incluye eventos
con `ahora_utc <= inicio_utc <= ahora_utc + ventana`.
