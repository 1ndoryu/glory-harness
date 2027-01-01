import { render } from "solid-js/web";
import { App } from "./App";
import { aplicarTema, temaGuardado } from "./estado/tema";
import "./estilos/tokens.css";
import "./estilos/base.css";
import "./estilos/chat.css";
import "./estilos/panel.css";
import "./estilos/opencode.css";
import "./estilos/opencode-detalles.css";
import "./estilos/sesiones.css";
import "./estilos/complitud.css";
import "./estilos/plan.css";
import "./estilos/contexto.css";
import "./estilos/panelDatos.css";
import "./estilos/ajustes.css";

aplicarTema(temaGuardado());

const raiz = document.getElementById("raiz");
if (raiz !== null) render(() => <App />, raiz);
