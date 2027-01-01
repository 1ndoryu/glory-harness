import type {
  AccionGit,
  AgenteEvento,
  ArchivoLeido,
  ConsolaVista,
  EntradaBusqueda,
  EntradaGitVista,
  EstadoGitVista,
  ListadoArchivos,
  RepoGitVista,
} from "./tipos";

/**
 * [V100] Datos y lógica simulados del panel de trabajo (`24CA-1` C4):
 * Cambios (multi-repo, diff por archivo, staging/revertir), Archivos (árbol
 * perezoso y visor) y Terminal (consolas con stdin). Vive aparte de
 * `transporteMock.ts` para no engordar el adaptador.
 */

export interface PanelMockOpciones {
  emitir: (sesionId: string, evento: AgenteEvento) => void;
  programar: (sesionId: string, retraso: number, evento: AgenteEvento) => void;
}

export interface PanelMock {
  reposGit(): RepoGitVista[];
  estadoGit(ruta: string): EstadoGitVista;
  accionGit(sesionId: string, accion: AccionGit, rutas: string[], ruta: string): EstadoGitVista;
  listarArchivos(ruta: string): ListadoArchivos;
  leerArchivo(ruta: string): ArchivoLeido;
  listarConsolas(): ConsolaVista[];
  crearConsola(sesionId: string, comando?: string): ConsolaVista;
  salidaConsola(sesionId: string, id: string): ConsolaVista;
  escribirConsola(sesionId: string, id: string, texto: string): void;
  matarConsola(sesionId: string, id: string): void;
}

interface RepoMock {
  nombre: string;
  ruta: string;
  prefijo: string;
  rama: string;
  entradas: EntradaGitVista[];
  diffs: Map<string, string>;
}

const DIFF_BUCLE = [
  "@@ -116,4 +116,6 @@ impl Bucle {",
  "     pub(crate) fn repintar(&mut self) -> Result<()> {",
  "+        if !self.sucio {",
  "+            return Ok(());",
  "+        }",
  "         self.sucio = false;",
  "         self.terminal.draw(|f| self.dibujar(f))?;",
].join("\n");

const DIFF_APP = [
  "@@ -82,3 +82,4 @@ export function App() {",
  "       <BarraLateral />",
  "+      <AtajosGlobales />",
  "       <main class=\"zona-central\">",
].join("\n");

const DIFF_GIT = [
  "@@ -96,2 +96,3 @@ impl ServicioGit {",
  "     pub async fn estado(&self) -> Result<EstadoGit, ErrorGit> {",
  "+        // estado completo del repo activo",
  "         estado_en(&self.raiz).await",
].join("\n");

const DIFF_NOTAS = ["@@ -0,0 +1,3 @@", "+# Notas V100", "+", "+- Panel de trabajo (mock)"].join("\n");

const DIFF_SENTINELA = [
  "@@ -40,3 +40,4 @@ fn evaluar() {",
  "-    if regla.activa {",
  "+    if regla.activa && !regla.suprimida {",
  "         aplicar(regla);",
].join("\n");

function bloque(ruta: string, cuerpo: string, nuevo: boolean): string {
  const cabecera = [
    `diff --git a/${ruta} b/${ruta}`,
    ...(nuevo ? ["new file mode 100644"] : []),
    nuevo ? "--- /dev/null" : `--- a/${ruta}`,
    `+++ b/${ruta}`,
  ];
  return [...cabecera, cuerpo].join("\n");
}

function reposIniciales(): RepoMock[] {
  return [
    {
      nombre: "glory-harness",
      ruta: "",
      prefijo: "",
      rama: "main",
      entradas: [
        { estado: " M", ruta: "cli/src/ui/tui/bucle.rs" },
        { estado: "M ", ruta: "desktop/app/src/App.tsx" },
        { estado: "??", ruta: "docs/notas-v100.md" },
        { estado: " M", ruta: "core/src/git.rs" },
      ],
      diffs: new Map([
        ["cli/src/ui/tui/bucle.rs", bloque("cli/src/ui/tui/bucle.rs", DIFF_BUCLE, false)],
        ["desktop/app/src/App.tsx", bloque("desktop/app/src/App.tsx", DIFF_APP, false)],
        ["docs/notas-v100.md", bloque("docs/notas-v100.md", DIFF_NOTAS, true)],
        ["core/src/git.rs", bloque("core/src/git.rs", DIFF_GIT, false)],
      ]),
    },
    {
      nombre: "sentinela",
      ruta: "sentinela",
      prefijo: "sentinela",
      rama: "main",
      entradas: [{ estado: " M", ruta: "src/reglas.rs" }],
      diffs: new Map([["src/reglas.rs", bloque("src/reglas.rs", DIFF_SENTINELA, false)]]),
    },
  ];
}

/** Archivos simulados del workspace (rutas relativas a la raíz). */
export const ARCHIVOS_MOCK = [
  "README.md",
  "cli/src/main.rs",
  "cli/src/ui/tui/bucle.rs",
  "core/src/git.rs",
  "desktop/app/src/App.tsx",
  "desktop/app/src/componentes/PanelLateral.tsx",
  "docs/notas-v100.md",
  "sentinela/src/reglas.rs",
];

const CONTENIDO_RS = [
  "//! Archivo simulado del workspace (mock).",
  "use std::path::Path;",
  "",
  "/// Devuelve la ruta normalizada con `/`.",
  "pub fn normalizar(ruta: &Path) -> String {",
  "    ruta.to_string_lossy().replace('\\\\', \"/\")",
  "}",
  "",
  "#[cfg(test)]",
  "mod tests {",
  "    use super::*;",
  "}",
];

const CONTENIDO_TS = [
  "/** Archivo simulado del workspace (mock). */",
  "export function saludo(nombre: string): string {",
  "  return `hola, ${nombre}`;",
  "}",
];

function contenidoDe(ruta: string): string {
  if (ruta.endsWith(".rs")) return CONTENIDO_RS.join("\n");
  if (ruta.endsWith(".ts") || ruta.endsWith(".tsx")) return CONTENIDO_TS.join("\n");
  return [`# ${ruta}`, "", "Archivo simulado del workspace (mock).", "- Cambios: panel `Cambios`", "- Archivos: árbol perezoso"].join("\n");
}

function esPreparado(estado: string): boolean {
  return estado.charAt(0) !== " " && estado.charAt(0) !== "?";
}

function entradaDe(repo: RepoMock, ruta: string): EntradaGitVista | undefined {
  return repo.entradas.find((e) => e.ruta === ruta);
}

function diffUnstaged(repo: RepoMock): string {
  return repo.entradas
    .filter((e) => e.estado === "??" || e.estado.charAt(1) !== " ")
    .map((e) => repo.diffs.get(e.ruta) ?? "")
    .join("");
}

function diffStaged(repo: RepoMock): string {
  return repo.entradas
    .filter((e) => esPreparado(e.estado))
    .map((e) => repo.diffs.get(e.ruta) ?? "")
    .join("");
}

function estadoDe(repo: RepoMock): EstadoGitVista {
  return {
    aplicable: true,
    raiz: repo.prefijo.length > 0 ? `~/area-trabajo/${repo.prefijo}` : "~/area-trabajo/glory-harness",
    entradas: repo.entradas.map((e) => ({ ...e })),
    diff: diffUnstaged(repo),
    truncado: false,
    mensaje: null,
    diff_unstaged: diffUnstaged(repo),
    diff_staged: diffStaged(repo),
    rama: repo.rama,
  };
}

function nuevoEstadoPreparado(estado: string): string {
  if (estado === "??") return "A ";
  if (estado.charAt(0) === " " && estado.charAt(1) !== " ") return "M ";
  if (estado === "MM") return "M ";
  return estado;
}

function nuevoEstadoQuitado(estado: string): string {
  if (estado === "A ") return "??";
  if (estado === "M ") return " M";
  if (estado === "MM") return " M";
  return estado;
}

function aplicarPreparar(repo: RepoMock, rutas: string[]): void {
  for (const ruta of rutas) {
    const entrada = entradaDe(repo, ruta);
    if (entrada !== undefined) entrada.estado = nuevoEstadoPreparado(entrada.estado);
  }
}

function aplicarQuitar(repo: RepoMock, rutas: string[]): void {
  for (const ruta of rutas) {
    const entrada = entradaDe(repo, ruta);
    if (entrada !== undefined) entrada.estado = nuevoEstadoQuitado(entrada.estado);
  }
}

function aplicarRevertir(repo: RepoMock, rutas: string[]): void {
  for (const ruta of rutas) {
    const entrada = entradaDe(repo, ruta);
    if (entrada === undefined) continue;
    if (entrada.estado === "??") throw new Error(`${ruta} no está seguido por Git`);
    repo.entradas = repo.entradas.filter((e) => e.ruta !== ruta);
    repo.diffs.delete(ruta);
  }
}

function entradasDe(ruta: string): EntradaBusqueda[] {
  const prefijo = ruta.length === 0 ? "" : ruta + "/";
  const dirs = new Set<string>();
  const archivos: EntradaBusqueda[] = [];
  for (const completa of ARCHIVOS_MOCK) {
    if (!completa.startsWith(prefijo)) continue;
    const resto = completa.slice(prefijo.length);
    if (resto.includes("/")) {
      dirs.add(resto.split("/")[0] ?? "");
      continue;
    }
    archivos.push({
      ruta: completa,
      nombre: resto,
      tipo: "archivo",
      tamano: 1200,
      modificado_en: null,
      ignorado: false,
      hijos: null,
    });
  }
  const dirEntradas: EntradaBusqueda[] = [...dirs].map((nombre) => ({
    ruta: prefijo + nombre,
    nombre,
    tipo: "directorio",
    tamano: 0,
    modificado_en: null,
    ignorado: false,
    hijos: null,
  }));
  const todas = [...dirEntradas, ...archivos].sort((a, b) => a.nombre.localeCompare(b.nombre));
  return todas;
}

function respuestaDe(comando: string): Array<{ flujo: "stdout" | "stderr"; linea: string }> {
  const limpio = comando.trim();
  if (limpio.startsWith("echo ")) return [{ flujo: "stdout", linea: limpio.slice(5) }];
  if (limpio === "ls") return [{ flujo: "stdout", linea: "README.md  cli  core  desktop  docs" }];
  if (limpio === "pwd") return [{ flujo: "stdout", linea: "~/area-trabajo/glory-harness" }];
  if (limpio === "whoami") return [{ flujo: "stdout", linea: "owner" }];
  return [{ flujo: "stdout", linea: `ok (mock): ${limpio}` }];
}

interface EstadoPanelMock {
  repos: RepoMock[];
  consolas: Map<string, ConsolaVista>;
  secuencia: number;
  opciones: PanelMockOpciones;
}

function repoDe(e: EstadoPanelMock, ruta: string): RepoMock {
  const repo = e.repos.find((r) => r.ruta === ruta) ?? e.repos[0];
  if (repo === undefined) throw new Error("sin repositorios Git en el workspace (mock)");
  return repo;
}

function consolaDe(e: EstadoPanelMock, id: string): ConsolaVista {
  const consola = e.consolas.get(id);
  if (consola === undefined) throw new Error(`consola desconocida: ${id}`);
  return consola;
}

function cerrarConsolaEn(e: EstadoPanelMock, sesionId: string, consola: ConsolaVista, codigo: number | null): void {
  consola.viva = false;
  consola.codigo = codigo;
  e.opciones.emitir(sesionId, {
    tipo: "consola_fin",
    id_ejecucion: consola.id,
    codigo,
    truncada: false,
    duracion_ms: 40,
  });
}

function crearConsolaEn(e: EstadoPanelMock, sesionId: string, comando?: string): ConsolaVista {
  e.secuencia += 1;
  const id = `e-mock-${e.secuencia}`;
  const linea = comando ?? "shell";
  const consola: ConsolaVista = {
    id,
    comando: linea,
    viva: true,
    codigo: null,
    origen: "usuario",
    lineas: [{ flujo: "stdout", linea: `$ ${linea}` }],
  };
  e.consolas.set(id, consola);
  e.opciones.emitir(sesionId, {
    tipo: "consola_inicio",
    id_ejecucion: id,
    comando: linea,
    conversacion_id: "mock",
  });
  return consola;
}

function escribirEn(e: EstadoPanelMock, sesionId: string, id: string, texto: string): void {
  const consola = consolaDe(e, id);
  if (!consola.viva) throw new Error("la consola ya terminó");
  const comando = texto.replace(/\r?\n$/, "");
  consola.lineas.push({ flujo: "stdout", linea: `$ ${comando}` });
  e.opciones.emitir(sesionId, {
    tipo: "consola_chunk",
    id_ejecucion: id,
    flujo: "stdout",
    linea: `$ ${comando}`,
  });
  if (comando.trim() === "exit") {
    cerrarConsolaEn(e, sesionId, consola, 0);
    return;
  }
  respuestaDe(comando).forEach((linea, i) => {
    consola.lineas.push(linea);
    e.opciones.programar(sesionId, 60 + i * 40, {
      tipo: "consola_chunk",
      id_ejecucion: id,
      flujo: linea.flujo,
      linea: linea.linea,
    });
  });
}

function matarEn(e: EstadoPanelMock, sesionId: string, id: string): void {
  const consola = e.consolas.get(id);
  if (consola === undefined || !consola.viva) return;
  cerrarConsolaEn(e, sesionId, consola, null);
}

function accionGitEn(e: EstadoPanelMock, accion: AccionGit, rutas: string[], ruta: string): EstadoGitVista {
  const repo = repoDe(e, ruta);
  if (accion === "preparar") aplicarPreparar(repo, rutas);
  else if (accion === "quitar") aplicarQuitar(repo, rutas);
  else aplicarRevertir(repo, rutas);
  return estadoDe(repo);
}

function salidaDe(e: EstadoPanelMock, id: string): ConsolaVista {
  const consola = consolaDe(e, id);
  return { ...consola, lineas: [...consola.lineas] };
}

export function crearPanelMock(opciones: PanelMockOpciones): PanelMock {
  const e: EstadoPanelMock = {
    repos: reposIniciales(),
    consolas: new Map(),
    secuencia: 0,
    opciones,
  };
  return {
    reposGit: () => e.repos.map((r) => ({ nombre: r.nombre, ruta: r.ruta, prefijo: r.prefijo })),
    estadoGit: (ruta) => estadoDe(repoDe(e, ruta)),
    accionGit: (_sesionId, accion, rutas, ruta) => accionGitEn(e, accion, rutas, ruta),
    listarArchivos: (ruta) => ({ ruta, entradas: entradasDe(ruta), truncado: false, excluidas: [] }),
    leerArchivo: (ruta) => {
      const contenido = contenidoDe(ruta);
      return { ruta, lineas: contenido.split("\n").length, contenido };
    },
    listarConsolas: () => [...e.consolas.values()].map((c) => ({ ...c, lineas: [...c.lineas] })),
    crearConsola: (sesionId, comando) => crearConsolaEn(e, sesionId, comando),
    salidaConsola: (_sesionId, id) => salidaDe(e, id),
    escribirConsola: (sesionId, id, texto) => escribirEn(e, sesionId, id, texto),
    matarConsola: (sesionId, id) => matarEn(e, sesionId, id),
  };
}
