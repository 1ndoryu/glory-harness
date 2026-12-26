import sys
from pathlib import Path

from .csv_parser import parsear_csv


def cargar_archivo(ruta):
    return parsear_csv(Path(ruta).read_text(encoding='utf-8-sig'))


def main(argv=None):
    argv = list(sys.argv[1:] if argv is None else argv)
    if not argv:
        print('uso: importador <archivo.csv>')
        return 2
    filas = cargar_archivo(argv[0])
    print(f'{len(filas)} filas')
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
