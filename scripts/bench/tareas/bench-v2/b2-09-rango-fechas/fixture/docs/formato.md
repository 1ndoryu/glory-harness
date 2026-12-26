# Formato de fechas y rangos

- Fecha: `YYYY-MM-DD` estricta (10 caracteres, guiones en posiciones 4 y 7).
- Rango: `inicio..fin` con fechas válidas; `inicio <= fin`.
- Mes: `YYYY-MM` devuelve `(día 1, último día real del mes)`; febrero de
  bisiesto termina el 29.
- Cualquier formato o fecha inválida lanza `ErrorRango` con mensaje claro.
