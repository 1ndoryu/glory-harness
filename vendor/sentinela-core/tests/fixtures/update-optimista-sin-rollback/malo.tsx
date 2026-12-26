// [por que] Si la petición falla, la pantalla sigue mostrando lo que no se guardó.
import { useState } from "react";

export function Guardar() {
  const [texto, setTexto] = useState("");
  const guardar = async () => {
    setTexto("guardado");
    await fetch("/api/guardar", { method: "POST" });
  };
  return <button onClick={guardar}>{texto}</button>;
}
