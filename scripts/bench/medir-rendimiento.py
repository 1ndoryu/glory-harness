#!/usr/bin/env python3
"""Medidor de rendimiento del bucle (V0): arranque frío y reposo.

Uso: python3 scripts/bench/medir-rendimiento.py [--reps N] [--reposo S]

Mide para glory-harness y jcode:
  1. Arranque frío: tiempo y RSS máximo de `--version` (mediana de N).
  2. Reposo: RSS y CPU del TUI tras S segundos sin entrada (PTY).
"""
import argparse
import os
import pty
import statistics
import subprocess
import time

GH = os.environ.get("GH", "/content/target/glory-harness/release/glory-harness")
JCODE = os.environ.get("JCODE", "/content/jcode/jcode-linux-x86_64")
JCODE_TGZ = os.environ.get("JCODE_TGZ", "/content/jcode.tgz")


def asegurar_jcode():
    if os.path.exists(JCODE) or not os.path.exists(JCODE_TGZ):
        return
    os.makedirs(os.path.dirname(JCODE), exist_ok=True)
    subprocess.run(["tar", "xzf", JCODE_TGZ, "-C", os.path.dirname(JCODE)], check=True)


def correr(binario, args):
    """Ejecuta el binario y devuelve (segundos, RSS máximo en KB, código)."""
    t0 = time.monotonic()
    pid = os.fork()
    if pid == 0:
        fd = os.open(os.devnull, os.O_WRONLY)
        os.dup2(fd, 1)
        os.dup2(fd, 2)
        try:
            os.execv(binario, [binario] + args)
        finally:
            os._exit(127)
    _, estado, uso = os.wait4(pid, 0)
    dt = time.monotonic() - t0
    return dt, uso.ru_maxrss, os.waitstatus_to_exitcode(estado)


def arranque(binario, etiqueta, reps):
    tiempos, rss = [], []
    for _ in range(reps):
        dt, kb, _ = correr(binario, ["--version"])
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
    time.sleep(segundos)
    rss, cpu = leer_proc(pid)
    try:
        os.kill(pid, 15)
        os.waitpid(pid, 0)
    except OSError:
        pass
    try:
        os.close(fd)
    except OSError:
        pass
    return etiqueta, rss, cpu


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--reps", type=int, default=3)
    ap.add_argument("--reposo", type=int, default=30)
    args = ap.parse_args()
    asegurar_jcode()
    for binario, etiqueta, tui in (
        (GH, "glory-harness", ["chat", "--tui"]),
        (JCODE, "jcode", []),
    ):
        if not os.path.exists(binario):
            print(f"{etiqueta}: no existe {binario}")
            continue
        _, t, kb = arranque(binario, etiqueta, args.reps)
        print(f"{etiqueta} arranque --version: {t * 1000:.0f} ms, RSS {kb} KB")
        _, rss, cpu = reposo(binario, etiqueta, args.reposo, tui)
        if rss is None:
            print(f"{etiqueta} reposo {args.reposo}s: sin proceso vivo")
        else:
            print(f"{etiqueta} reposo {args.reposo}s: RSS {rss} KB, CPU {cpu:.2f} s")


if __name__ == "__main__":
    main()
