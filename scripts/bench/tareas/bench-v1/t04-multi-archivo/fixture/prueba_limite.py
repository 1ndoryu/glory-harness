import config
import app
import api

assert config.LIMITE_PAGINA == 50, config.LIMITE_PAGINA
assert app.LIMITE_PAGINA == 50, app.LIMITE_PAGINA
assert api.LIMITE_PAGINA == 50, api.LIMITE_PAGINA
print("ok")
