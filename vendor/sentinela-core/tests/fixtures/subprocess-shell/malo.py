import subprocess


def ejecutar(cmd):
    return subprocess.check_output(cmd, shell=True)
