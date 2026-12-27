# Formato CSV soportado

- Separador: coma.
- Campos entre comillas dobles; una comilla literal dentro de un campo entre
  comillas se escribe duplicada (`""`).
- Un campo entre comillas puede contener comas y saltos de linea (`\n` o `\r\n`).
- Se acepta BOM UTF-8 al inicio.
- Una comilla sin cerrar o una comilla en un campo no entrecomillado es error
  (`ErrorCsv`), con la palabra `comilla` en el mensaje.
- La entrada debe ser un string; otro tipo lanza `ErrorCsv`.
- `validar_filas(filas, n)` lanza `ErrorCsv` indicando la linea (1-based) si
  una fila no tiene exactamente `n` columnas; `n` debe ser un entero >= 1 (no
  bool) o lanza `ErrorCsv`.
