class ErrorCaja(ValueError):
    """Error de contrato de un movimiento de caja."""

    def __init__(self, linea, motivo):
        super().__init__(f"línea {linea}: {motivo}")
        self.linea = linea
        self.motivo = motivo
