class ErrorAgenda(ValueError):
    """Error de contrato de una cita de agenda."""

    def __init__(self, linea, motivo):
        super().__init__(f"línea {linea}: {motivo}")
        self.linea = linea
        self.motivo = motivo
