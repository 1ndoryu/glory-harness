#!/usr/bin/env python3
"""Medidor de rendimiento del bucle (V0): arranque frío y reposo.

Uso: python3 scripts/bench/medir-rendimiento.py [--reps N] [--reposo S]

Mide para glory-harness y jcode:
  1. Arranque frío: tiempo y RSS máximo de `--version` (mediana de N).
  2. Reposo: RSS y CPU del TUI tras S segundos sin entrada (PTY).
"""
import argparse
import fcntl
import json
import os
import pty
import select
import socket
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


def leer_pss(pid):
    """PSS en KB desde smaps_rollup (Linux); fallback a RSS."""
    try:
        with open(f"/proc/{pid}/smaps_rollup") as f:
            for linea in f:
                if linea.startswith("Pss:"):
                    return int(linea.split()[1])
    except OSError:
        pass
    rss, _ = leer_proc(pid)
    return rss


def puerto_libre():
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        return s.getsockname()[1]


def esperar_puerto(puerto, proc, timeout=5.0):
    limite = time.monotonic() + timeout
    while time.monotonic() < limite:
        if proc.poll() is not None:
            raise RuntimeError(f"daemon salió con código {proc.returncode}")
        try:
            with socket.create_connection(("127.0.0.1", puerto), timeout=0.2):
                return
        except OSError:
            time.sleep(0.05)
    raise RuntimeError(f"daemon no abrió el puerto {puerto} en {timeout}s")


def abrir_sesion_daemon(puerto, token):
    sock = socket.create_connection(("127.0.0.1", puerto), timeout=5)
    sock.sendall((json.dumps({"tipo": "sesion_abrir", "token": token}) + "\n").encode())
    datos = b""
    while b"\n" not in datos:
        trozo = sock.recv(4096)
        if not trozo:
            break
        datos += trozo
    linea = datos.split(b"\n", 1)[0].decode("utf-8", "replace")
    msg = json.loads(linea)
    if msg.get("tipo") != "sesion_abierta":
        raise RuntimeError(f"sesion_abrir falló: {msg}")
    return sock, msg["session_id"]


def medir_daemon(binario):
    """RAM adicional por sesión en `glory-harness daemon` (0, 1 y 10 sesiones)."""
    token = "medir-v29"
    puerto = puerto_libre()
    env = os.environ.copy()
    env["GLORY_HARNESS_DAEMON_TOKEN"] = token
    proc = subprocess.Popen(
        [binario, "daemon", "--puerto", str(puerto)],
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
        env=env,
    )
    sockets = []
    try:
        esperar_puerto(puerto, proc)
        time.sleep(0.2)
        pss0 = leer_pss(proc.pid)
        rss0, _ = leer_proc(proc.pid)
        sock, _ = abrir_sesion_daemon(puerto, token)
        sockets.append(sock)
        time.sleep(0.2)
        pss1 = leer_pss(proc.pid)
        rss1, _ = leer_proc(proc.pid)
        for _ in range(9):
            sock, _ = abrir_sesion_daemon(puerto, token)
            sockets.append(sock)
        time.sleep(0.3)
        pss10 = leer_pss(proc.pid)
        rss10, _ = leer_proc(proc.pid)
        return {
            "pss_0_kb": pss0,
            "pss_1_kb": pss1,
            "pss_10_kb": pss10,
            "rss_0_kb": rss0,
            "rss_1_kb": rss1,
            "rss_10_kb": rss10,
            "pss_por_sesion_1_10_kb": (pss10 - pss1) / 9.0,
            "pss_por_sesion_0_10_kb": (pss10 - pss0) / 10.0,
            "rss_por_sesion_1_10_kb": (rss10 - rss1) / 9.0,
            "rss_por_sesion_0_10_kb": (rss10 - rss0) / 10.0,
        }
    finally:
        for sock in sockets:
            try:
                sock.close()
            except OSError:
                pass
        proc.terminate()
        try:
            proc.wait(timeout=5)
        except subprocess.TimeoutExpired:
            proc.kill()
            proc.wait()


def medir_pty(binario, etiqueta, args, reps):
    """Primer frame, eco de primera entrada y PSS en un PTY Linux (mediana de reps)."""
    frames, ecos, pss_lista = [], [], []
    for _ in range(reps):
        pid, fd = pty.fork()
        if pid == 0:
            os.environ["TERM"] = "xterm-256color"
            os.environ["COLUMNS"] = "120"
            os.environ["LINES"] = "40"
            try:
                os.execv(binario, [binario] + args)
            finally:
                os._exit(127)
        try:
            fcntl.ioctl(fd, termios.TIOCSWINSZ, struct.pack("HHHH", 40, 120, 0, 0))
        except OSError:
            pass
        os.set_blocking(fd, False)
        t0 = time.monotonic()
        primer = None
        limite = t0 + 5.0
        while time.monotonic() < limite:
            listos, _, _ = select.select([fd], [], [], 0.05)
            if not listos:
                continue
            try:
                trozo = os.read(fd, 4096)
            except OSError:
                trozo = b""
            if trozo:
                primer = time.monotonic() - t0
                break
        t_envio = time.monotonic()
        eco = None
        try:
            os.write(fd, b"x")
        except OSError:
            pass
        limite = t_envio + 2.0
        despues = b""
        while time.monotonic() < limite:
            listos, _, _ = select.select([fd], [], [], 0.05)
            if not listos:
                continue
            try:
                trozo = os.read(fd, 4096)
            except OSError:
                trozo = b""
            if trozo:
                despues += trozo
                if b"x" in despues:
                    eco = time.monotonic() - t_envio
                    break
        frames.append(primer)
        ecos.append(eco)
        pss_lista.append(leer_pss(pid))
        try:
            os.kill(pid, 15)
            os.waitpid(pid, 0)
        except OSError:
            pass
        try:
            os.close(fd)
        except OSError:
            pass
    frames_ok = [x for x in frames if x is not None]
    ecos_ok = [x for x in ecos if x is not None]
    pss_ok = [x for x in pss_lista if x]
    return {
        "etiqueta": etiqueta,
        "primer_frame_ms": statistics.median(frames_ok) * 1000 if frames_ok else None,
        "primera_entrada_ms": statistics.median(ecos_ok) * 1000 if ecos_ok else None,
        "pss_kb": statistics.median(pss_ok) if pss_ok else None,
        "reps": reps,
        "frames_ok": len(frames_ok),
        "ecos_ok": len(ecos_ok),
    }


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--reps", type=int, default=3)
    ap.add_argument("--reposo", type=int, default=30)
    ap.add_argument("--solo", default="", help="solo este binario (glory-harness|jcode)")
    ap.add_argument("--turno", default="", help="mide turno contra el mock (simple|tools)")
    ap.add_argument("--daemon", action="store_true", help="mide RAM por sesión de glory-harness daemon")
    ap.add_argument("--pty", action="store_true", help="mide primer frame y primera entrada PTY (glory-harness vs jcode)")
    ap.add_argument("--json", default="", help="guarda el resultado de --daemon/--pty en JSON")
    args = ap.parse_args()
    asegurar_jcode()
    if args.daemon:
        if not os.path.exists(GH):
            print(f"glory-harness: no existe {GH}")
            return
        datos = medir_daemon(GH)
        if args.json:
            with open(args.json, "w", encoding="utf-8") as f:
                json.dump({"daemon": datos}, f, indent=2)
        pss = datos["pss_por_sesion_1_10_kb"] / 1024.0
        rss = datos["rss_por_sesion_1_10_kb"] / 1024.0
        pss0 = datos["pss_por_sesion_0_10_kb"] / 1024.0
        print(
            f"glory-harness daemon: PSS 0={datos['pss_0_kb']} KB, 1={datos['pss_1_kb']} KB, "
            f"10={datos['pss_10_kb']} KB; adicional/sesión (1→10) PSS {pss:.2f} MiB, "
            f"RSS {rss:.2f} MiB; desde 0 PSS {pss0:.2f} MiB"
        )
        return
    if args.pty:
        resultados = []
        for binario, etiqueta, tui in (
            (GH, "glory-harness", ["chat", "--tui"]),
            (JCODE, "jcode", []),
        ):
            if args.solo and args.solo != etiqueta:
                continue
            if not os.path.exists(binario):
                print(f"{etiqueta}: no existe {binario}")
                continue
            resultados.append(medir_pty(binario, etiqueta, tui, args.reps))
        if args.json:
            with open(args.json, "w", encoding="utf-8") as f:
                json.dump({"pty": resultados}, f, indent=2)
        for r in resultados:
            frame = f"{r['primer_frame_ms']:.1f} ms" if r["primer_frame_ms"] is not None else "sin frame"
            eco = f"{r['primera_entrada_ms']:.1f} ms" if r["primera_entrada_ms"] is not None else "sin eco"
            pss = f", PSS {r['pss_kb'] / 1024:.1f} MiB" if r.get("pss_kb") else ""
            print(
                f"{r['etiqueta']} PTY: primer frame {frame}, primera entrada {eco}{pss} "
                f"({r['frames_ok']}/{r['reps']} frames, {r['ecos_ok']}/{r['reps']} ecos)"
            )
        return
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
