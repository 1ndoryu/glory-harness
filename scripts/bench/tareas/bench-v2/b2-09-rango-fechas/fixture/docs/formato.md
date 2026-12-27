# Formato de fechas y rangos

- Fecha: `YYYY-MM-DD` estricta (10 caracteres, guiones en posiciones 4 y 7).
- Rango: `inicio..fin` con fechas válidas; `inicio <= fin`. Cada extremo puede
  ser una fecha `YYYY-MM-DD` o un mes `YYYY-MM`; un mes como inicio usa su día 1
  y como fin su último día real.
- Mes: `YYYY-MM` devuelve `(día 1, último día real del mes)`; febrero de
  bisiesto termina el 29.
- Cualquier formato, tipo o fecha inválida lanza `ErrorRango` con mensaje claro.
