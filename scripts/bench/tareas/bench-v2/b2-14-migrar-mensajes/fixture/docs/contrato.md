# Contrato de notificaciones

- `Mensaje(canal, destinatario, asunto, cuerpo)` es un dataclass inmutable.
  `canal` debe ser `email`, `sms` o `push`; `destinatario`, `asunto` y `cuerpo`
  deben ser strings no vacíos (tras `strip()`). Cualquier violación lanza
  `ErrorNotificacion`.
- `ServicioNotificaciones.enviar(mensaje)` recibe un `Mensaje` (no una tupla ni
  un dict); si recibe otra cosa lanza `ErrorNotificacion`. Devuelve el dict del
  canal con `canal`, `destinatario`, `asunto` y `cuerpo`.
- `api.enviar(servicio, mensaje)` delega en `servicio.enviar(mensaje)`.
- `cli.main(argv)` acepta exactamente `canal destinatario asunto cuerpo`,
  construye un `Mensaje`, llama a `api.enviar` y devuelve 0 imprimiendo
  `enviado:<canal>:<destinatario>`. Ante uso o validación inválida devuelve 2
  e imprime `error:<motivo>` en stderr.
