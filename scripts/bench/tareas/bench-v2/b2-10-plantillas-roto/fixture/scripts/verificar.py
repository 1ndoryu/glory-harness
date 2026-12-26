import sys
from pathlib import Path

raiz = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(raiz))
from plantillas.motor import render

assert render('Hola {{nombre}}', {'nombre': 'Ana'}) == 'Hola Ana'
print('verificar OK')
