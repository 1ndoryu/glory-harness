datos = open('windows/estructura.py', 'rb').read()
partes = datos.split(b'\n')
assert partes[:-1], 'archivo vacio'
assert all(p.endswith(b'\r') for p in partes[:-1]), 'linea sin CRLF'
print("ok")
