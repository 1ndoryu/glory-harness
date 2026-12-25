"""Lanzador de mini-swe-agent para Windows sin consola interactiva (Git Bash).

En modo no interactivo (`-t` + `-y`) no hace falta leer teclado; pero
prompt_toolkit falla al importarse si no hay buffer de consola Windows
(`NoConsoleScreenBufferError`). Se sustituye su salida por una dummy.

Uso (bench_v1.py lo llama desde el adaptador `mini`):
  python mini_run.py -m openai/<modelo> -t <prompt> -y ...
"""
import prompt_toolkit.output.defaults as _d
from prompt_toolkit.output import DummyOutput

_d.create_output = lambda *a, **k: DummyOutput()
try:
    import prompt_toolkit.shortcuts.prompt as _p

    _p.create_output = _d.create_output
except Exception:
    pass

from minisweagent.run.mini import app  # noqa: E402

app()
