import os
import subprocess
import sys
from pathlib import Path

raiz = Path(__file__).resolve().parent.parent
entorno = dict(os.environ)
entorno['PYTHONPATH'] = str(raiz) + os.pathsep + entorno.get('PYTHONPATH', '')
resultado = subprocess.run(
    [sys.executable, '-m', 'unittest', 'discover', '-q', '-s', 'tests', '-t', '.'],
    cwd=raiz,
    env=entorno,
)
raise SystemExit(resultado.returncode)
