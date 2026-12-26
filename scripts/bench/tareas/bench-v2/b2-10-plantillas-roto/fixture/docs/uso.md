# Uso

- Variables: `{{ nombre }}` (espacios opcionales).
- Filtros: `{{ nombre|mayusculas }}`, `{{ nombre|minusculas }}`,
  `{{ nombre|recortar }}` (strip).
- Variable ausente, filtro desconocido o `{{` sin `}}`: `ErrorPlantilla`.
- `scripts/verificar.py` y `scripts/test.py` deben terminar con código 0.
