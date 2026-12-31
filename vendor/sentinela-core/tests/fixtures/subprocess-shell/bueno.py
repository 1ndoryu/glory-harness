import subprocess


def ejecutar(cmd):
    return subprocess.check_output(["ls", "-la"])
