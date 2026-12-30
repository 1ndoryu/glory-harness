class ErrorInforme(ValueError):
    """Error de contrato de un informe de ventas."""

    def __init__(self, linea, detalle=""):
        super().__init__(f"línea {linea}: {detalle}" if detalle else f"línea {linea}")
        self.linea = linea
        self.detalle = detalle
