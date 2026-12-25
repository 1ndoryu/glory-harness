#!/usr/bin/env python3
"""Medidor de rendimiento del bucle (V0): arranque frío y reposo.

Uso: python3 scripts/bench/medir-rendimiento.py [--reps N] [--reposo S]

Mide para glory-harness y jcode:
  1. Arranque frío: tiempo y RSS máximo de `--version` (mediana de N).
  2. Reposo: RSS y CPU del TUI tras S segundos sin entrada (PTY).
"""
import argparse
import fcntl
import os
import pty
import statistics
import struct
import subprocess
import sys
import tempfile
import termios
import time

GH = os.environ.get("GH", "/content/target/glory-harness/release/glory-harness")
JCODE = os.environ.get("JCODE", "/content/jcode/jcode-linux-x86_64")
JCODE_TGZ = os.environ.get("JCODE_TGZ", "/content/jcode.tgz")


def asegurar_jcode():
    if os.path.exists(JCODE) or not os.path.exists(JCODE_TGZ):
        return
    os.makedirs(os.path.dirname(JCODE), exist_ok=True)
    subprocess.run(["tar", "xzf", JCODE_TGZ, "-C", os.path.dirname(JCODE)], check=True)


def correr(binario, args, capturar=False):
    """Ejecuta el binario y devuelve (segundos, RSS máximo en KB, código, salida)."""
    t0 = time.monotonic()
    r = w = None
    if capturar:
        r, w = os.pipe()
    pid = os.fork()
    if pid == 0:
        if capturar:
            os.close(r)
            os.dup2(w, 1)
            os.dup2(w, 2)
            os.close(w)
        else:
            fd = os.open(os.devnull, os.O_WRONLY)
            os.dup2(fd, 1)
            os.dup2(fd, 2)
        try:
            os.execv(binario, [binario] + args)
        finally:
            os._exit(127)
    datos = b""
    if capturar:
        os.close(w)
        while True:
            trozo = os.read(r, 65536)
            if not trozo:
                break
            datos += trozo
        os.close(r)
    _, estado, uso = os.wait4(pid, 0)
    dt = time.monotonic() - t0
    return dt, uso.ru_maxrss, os.waitstatus_to_exitcode(estado), datos


def arranque(binario, etiqueta, reps):
    tiempos, rss = [], []
    for _ in range(reps):
        dt, kb, _, _ = correr(binario, ["--version"])
        tiempos.append(dt)
        rss.append(kb)
    return etiqueta, statistics.median(tiempos), max(rss)


def leer_proc(pid):
    rss = cpu = None
    try:
        with open(f"/proc/{pid}/status") as f:
            for linea in f:
                if linea.startswith("VmRSS:"):
                    rss = int(linea.split()[1])
        with open(f"/proc/{pid}/stat") as f:
            campos = f.read().split()
            cpu = (int(campos[13]) + int(campos[14])) / os.sysconf("SC_CLK_TCK")
    except OSError:
        pass
    return rss, cpu


def reposo(binario, etiqueta, segundos, args):
    """Abre el TUI en un PTY, espera y lee RSS/CPU de /proc."""
    pid, fd = pty.fork()
    if pid == 0:
        try:
            os.execv(binario, [binario] + args)
        finally:
            os._exit(127)
    try:
        fcntl.ioctl(fd, termios.TIOCSWINSZ, struct.pack("HHHH", 40, 120, 0, 0))
    except OSError:
        pass
    time.sleep(segundos)
    rss, cpu = leer_proc(pid)
    salida = b""
    try:
        os.set_blocking(fd, False)
        while True:
            trozo = os.read(fd, 4096)
            if not trozo:
                break
            salida += trozo
    except OSError:
        pass
    try:
        os.kill(pid, 15)
        os.waitpid(pid, 0)
    except OSError:
        pass
    try:
        os.close(fd)
    except OSError:
        pass
    return etiqueta, rss, cpu, salida


def turno(binario, etiqueta, modo, tools, reps):
    """Mide un turno completo contra el mock local (coste $0)."""
    puerto = 18080
    mock = subprocess.Popen(
        [
            sys.executable,
            os.path.join(os.path.dirname(os.path.abspath(__file__)), "mock_llm.py"),
            "--puerto",
            str(puerto),
            "--modo",
            modo,
            "--tools",
            str(tools),
        ],
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
    )
    time.sleep(0.5)
    fixture = tempfile.mkdtemp(prefix="gh-fixture-")
    with open(os.path.join(fixture, "fixture.txt"), "w") as f:
        f.write("hola\n")
    anterior_url = os.environ.get("GLORY_URL_DEEPSEEK")
    anterior_key = os.environ.get("DEEPSEEK_API")
    os.environ["GLORY_URL_DEEPSEEK"] = f"http://127.0.0.1:{puerto}/v1/chat/completions"
    if not os.environ.get("DEEPSEEK_API", "").strip():
        os.environ["DEEPSEEK_API"] = "mock-local"
    tiempos, rss = [], []
    codigo = 0
    salida = b""
    try:
        for _ in range(reps):
            dt, kb, codigo, salida = correr(
                binario,
                [
                    "run",
                    "--provider",
                    "deepseek",
                    "--modelo",
                    "deepseek-v4-flash",
                    "--dir",
                    fixture,
                    "--prompt",
                    "di ok",
                ],
                capturar=True,
            )
            tiempos.append(dt)
            rss.append(kb)
    finally:
        if anterior_url is None:
            os.environ.pop("GLORY_URL_DEEPSEEK", None)
        else:
            os.environ["GLORY_URL_DEEPSEEK"] = anterior_url
        if anterior_key is None:
            os.environ.pop("DEEPSEEK_API", None)
        else:
            os.environ["DEEPSEEK_API"] = anterior_key
        mock.terminate()
        mock.wait(timeout=5)
    return etiqueta, statistics.median(tiempos), max(rss), codigo, salida


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--reps", type=int, default=3)
    ap.add_argument("--reposo", type=int, default=30)
    ap.add_argument("--solo", default="", help="solo este binario (glory-harness|jcode)")
    ap.add_argument("--turno", default="", help="mide turno contra el mock (simple|tools)")
    args = ap.parse_args()
    asegurar_jcode()
    if args.turno:
        if not os.path.exists(GH):
            print(f"glory-harness: no existe {GH}")
            return
        tools = 10 if args.turno == "tools" else 0
        _, t, kb, codigo, salida = turno(GH, "glory-harness", args.turno, tools, args.reps)
        cola = salida.decode("utf-8", "replace").strip().splitlines()[-3:]
        print(
            f"glory-harness turno {args.turno}: {t * 1000:.0f} ms, RSS {kb} KB, "
            f"código {codigo}, salida: {' | '.join(cola)}"
        )
        return
    for binario, etiqueta, tui in (
        (GH, "glory-harness", ["chat", "--tui"]),
        (JCODE, "jcode", []),
    ):
        if args.solo and args.solo != etiqueta:
            continue
        if not os.path.exists(binario):
            print(f"{etiqueta}: no existe {binario}")
            continue
        _, t, kb = arranque(binario, etiqueta, args.reps)
        print(f"{etiqueta} arranque --version: {t * 1000:.0f} ms, RSS {kb} KB")
        _, rss, cpu, salida = reposo(binario, etiqueta, args.reposo, tui)
        if rss is None:
            cola = salida.decode("utf-8", "replace").strip().splitlines()[-3:]
            print(f"{etiqueta} reposo {args.reposo}s: sin proceso vivo; salida: {' | '.join(cola)}")
        else:
            print(f"{etiqueta} reposo {args.reposo}s: RSS {rss} KB, CPU {cpu:.2f} s")


if __name__ == "__main__":
    main()
