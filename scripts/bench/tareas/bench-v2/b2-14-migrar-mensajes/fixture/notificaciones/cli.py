import sys

from .api import enviar
from .servicio import ServicioNotificaciones


def main(argv=None):
    argv = list(sys.argv[1:] if argv is None else argv)
    if len(argv) != 4:
        print('error:uso: canal destinatario asunto cuerpo', file=sys.stderr)
        return 2
    try:
        resultado = enviar(ServicioNotificaciones(), argv[0], argv[1], argv[2], argv[3])
    except Exception as exc:
        print(f'error:{exc}', file=sys.stderr)
        return 2
    print(f"enviado:{resultado['canal']}:{resultado['destinatario']}")
    return 0
