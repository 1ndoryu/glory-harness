import sys

from .rango import parsear_rango


def main(argv=None):
    argv = list(sys.argv[1:] if argv is None else argv)
    if not argv:
        print('uso: calendario <rango>')
        return 2
    inicio, fin = parsear_rango(argv[0])
    print(f'{inicio.isoformat()}..{fin.isoformat()}')
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
