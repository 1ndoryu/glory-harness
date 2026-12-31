import { readFileSync } from "node:fs";
import { ErrorNota } from "./errores.ts";
import { cargarNotas, listarNotas, resumirNotas } from "./notas.ts";

const USO = "uso: listar <archivo> | resumen <archivo>";

function main(): number {
  const args = process.argv.slice(2);
  if (args.length !== 2 || (args[0] !== "listar" && args[0] !== "resumen")) {
    console.log(USO);
    return 1;
  }
  const comando = args[0];
  let texto: string;
  try {
    texto = readFileSync(args[1], "utf8");
  } catch {
    console.log("error: archivo");
    return 1;
  }
  try {
    const notas = cargarNotas(texto);
    const salida = comando === "listar" ? listarNotas(notas) : resumirNotas(notas);
    if (salida !== "") {
      console.log(salida);
    }
    return 0;
  } catch (error) {
    if (error instanceof ErrorNota) {
      console.log(`error: linea ${error.linea} ${error.motivo}`);
    } else {
      console.log("error: archivo");
    }
    return 1;
  }
}

process.exitCode = main();
