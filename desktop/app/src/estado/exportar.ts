import type { MensajeVista, ToolVista } from "../api/tipos";
import { estado } from "./nucleo";

/**
 * [V100] Exportación de la sesión activa a Markdown (`24CA-1` C4): mensajes,
 * razonamiento y herramientas con su diff. Se descarga como `<titulo>.md`.
 */

function bloqueCercado(lenguaje: string, texto: string): string {
  const cercas = texto.includes("```") ? "````" : "```";
  return `${cercas}${lenguaje}\n${texto}\n${cercas}`;
}

function seccionMensaje(mensaje: MensajeVista): string {
  const partes = [mensaje.rol === "usuario" ? "## Usuario" : "## Agente"];
  if (mensaje.texto.trim().length > 0) partes.push(mensaje.texto.trim());
  if (mensaje.razonamiento.trim().length > 0) {
    partes.push(`> Razonamiento: ${mensaje.razonamiento.trim().replace(/\n/g, "\n> ")}`);
  }
  return partes.join("\n\n");
}

function seccionTools(tools: ToolVista[]): string {
  if (tools.length === 0) return "";
  const lineas = ["## Herramientas"];
  for (const tool of tools) {
    lineas.push(`- \`${tool.tool}\` · ${tool.estado} · ${tool.resumen}`);
    if (tool.diff.trim().length > 0) lineas.push("", bloqueCercado("diff", tool.diff.trim()));
  }
  return lineas.join("\n");
}

export function markdownDeSesion(
  titulo: string,
  mensajes: MensajeVista[],
  tools: ToolVista[],
): string {
  const partes = [`# ${titulo}`];
  for (const mensaje of mensajes) partes.push(seccionMensaje(mensaje));
  const herramientas = seccionTools(tools);
  if (herramientas.length > 0) partes.push(herramientas);
  return partes.join("\n\n") + "\n";
}

export function nombreArchivoExport(titulo: string): string {
  const base = titulo
    .toLowerCase()
    .normalize("NFD")
    .replace(/[\u0300-\u036f]/g, "")
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-+|-+$/g, "")
    .slice(0, 60);
  return `${base.length > 0 ? base : "sesion"}.md`;
}

export function descargarTexto(nombre: string, contenido: string): void {
  const blob = new Blob([contenido], { type: "text/markdown;charset=utf-8" });
  const url = URL.createObjectURL(blob);
  const enlace = document.createElement("a");
  enlace.href = url;
  enlace.download = nombre;
  enlace.rel = "noopener";
  document.body.appendChild(enlace);
  enlace.click();
  enlace.remove();
  window.setTimeout(() => URL.revokeObjectURL(url), 1000);
}

export function exportarSesionActual(): void {
  const sesion = estado.sesiones.find((s) => s.id === estado.sesionActivaId);
  const titulo = sesion?.titulo ?? "Sesión";
  descargarTexto(
    nombreArchivoExport(titulo),
    markdownDeSesion(titulo, estado.mensajes, estado.tools),
  );
}
