/**
 * [V97] Resaltado ligero de código para los bloques Markdown (24CA-1 C1):
 * palabras clave, cadenas, comentarios y números por familia de lenguaje.
 * Sin dependencias y con tope de tamaño: un bloque enorme se pinta plano.
 */

export type ClaseToken = "texto" | "kw" | "cadena" | "comentario" | "numero";

export interface TokenCodigo {
  clase: ClaseToken;
  texto: string;
}

/** Bloques más grandes que esto se pintan sin resaltar (coste acotado). */
const MAX_RESALTADO = 20_000;

const FAMILIAS: Record<string, string> = {
  rs: "rust",
  rust: "rust",
  py: "python",
  python: "python",
  ts: "ts",
  tsx: "ts",
  typescript: "ts",
  js: "ts",
  jsx: "ts",
  javascript: "ts",
  json: "json",
  sh: "bash",
  bash: "bash",
  shell: "bash",
  zsh: "bash",
  toml: "toml",
  yaml: "toml",
  yml: "toml",
};

const PALABRAS: Record<string, Set<string>> = {
  rust: new Set(
    "as async await break const continue crate dyn else enum extern false fn for if impl in let loop match mod move mut pub ref return self Self static struct super trait true type unsafe use where while".split(
      " ",
    ),
  ),
  python: new Set(
    "and as assert async await break class continue def del elif else except False finally for from global if import in is lambda None nonlocal not or pass raise return True try while with yield".split(
      " ",
    ),
  ),
  ts: new Set(
    "abstract as async await break case catch class const continue default delete do else enum export extends false finally for from function if implements import in instanceof interface let new null of private protected public readonly return static super switch this throw true try type typeof undefined var void while yield".split(
      " ",
    ),
  ),
  json: new Set("true false null".split(" ")),
  bash: new Set(
    "if then else elif fi for in do done case esac while until function export local return set echo cd".split(" "),
  ),
  toml: new Set("true false".split(" ")),
};

const PATRONES: Record<string, RegExp> = {
  rust: /\/\/[^\n]*|\/\*[\s\S]*?\*\/|"(?:\\.|[^"\\])*"|'(?:\\.|[^'\\])'|\b\d[\d_]*(?:\.\d+)?(?:[a-z]+)?\b|[A-Za-z_][A-Za-z0-9_]*/g,
  python:
    /#[^\n]*|"""[\s\S]*?"""|'''[\s\S]*?'''|"(?:\\.|[^"\\])*"|'(?:\\.|[^'\\])*'|\b\d[\d_]*(?:\.\d+)?\b|[A-Za-z_][A-Za-z0-9_]*/g,
  ts: /\/\/[^\n]*|\/\*[\s\S]*?\*\/|"(?:\\.|[^"\\])*"|'(?:\\.|[^'\\])*'|`(?:\\.|[^`\\])*`|\b\d[\d_]*(?:\.\d+)?\b|[A-Za-z_$][A-Za-z0-9_$]*/g,
  json: /"(?:\\.|[^"\\])*"|-?\b\d+(?:\.\d+)?(?:[eE][+-]?\d+)?\b|\b[A-Za-z_][A-Za-z0-9_]*\b/g,
  bash: /#[^\n]*|"(?:\\.|[^"\\])*"|'(?:\\.|[^'\\])*'|\b\d+\b|[A-Za-z_][A-Za-z0-9_-]*/g,
  toml: /#[^\n]*|"(?:\\.|[^"\\])*"|'(?:\\.|[^'\\])*'|\b\d+(?:\.\d+)?\b|[A-Za-z_][A-Za-z0-9_-]*/g,
};

function claseDe(pieza: string, familia: string): ClaseToken {
  if (pieza.startsWith("//") || pieza.startsWith("/*") || pieza.startsWith("#")) return "comentario";
  if (/^["'`]/.test(pieza)) return "cadena";
  if (/^-?\d/.test(pieza)) return "numero";
  if (PALABRAS[familia]?.has(pieza) === true) return "kw";
  return "texto";
}

/** Tokens del bloque de código; un solo token `texto` si no hay familia. */
export function resaltarCodigo(codigo: string, lenguaje: string): TokenCodigo[] {
  const familia = FAMILIAS[lenguaje] ?? "";
  const patron = PATRONES[familia];
  if (patron === undefined || codigo.length > MAX_RESALTADO) {
    return [{ clase: "texto", texto: codigo }];
  }
  const re = new RegExp(patron.source, "g");
  const salida: TokenCodigo[] = [];
  let ultimo = 0;
  let m = re.exec(codigo);
  while (m !== null) {
    if (m.index > ultimo) salida.push({ clase: "texto", texto: codigo.slice(ultimo, m.index) });
    salida.push({ clase: claseDe(m[0], familia), texto: m[0] });
    ultimo = m.index + m[0].length;
    if (m[0].length === 0) re.lastIndex += 1;
    m = re.exec(codigo);
  }
  if (ultimo < codigo.length) salida.push({ clase: "texto", texto: codigo.slice(ultimo) });
  return salida;
}
