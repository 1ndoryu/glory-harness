class Reloj:
    def __init__(self, inicio=0):
        self._ahora = inicio

    def ahora(self):
        return self._ahora

    def avanzar(self, segundos):
        if segundos < 0:
            raise ValueError('segundos negativos')
        self._ahora += segundos
