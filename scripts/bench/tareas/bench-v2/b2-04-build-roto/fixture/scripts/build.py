import compileall
import importlib
import sys
from pathlib import Path

raiz = Path(__file__).resolve().parent.parent
if not compileall.compile_dir(raiz / 'motor', quiet=1):
    sys.exit(1)
for modulo in ('motor.config', 'motor.parser', 'motor.calculadora', 'motor.servicio', 'motor.reporte'):
    importlib.import_module(modulo)
print('build OK')
