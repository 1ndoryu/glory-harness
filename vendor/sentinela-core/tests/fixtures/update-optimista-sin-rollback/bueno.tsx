// [por que] El valor previo se restaura cuando la petición falla.
import { useState } from "react";

export function Guardar() {
  const [texto, setTexto] = useState("");
  const guardar = async () => {
    const previo = texto;
    setTexto("guardado");
    try {
      await fetch("/api/guardar", { method: "POST" });
    } catch {
      setTexto(previo);
    }
  };
  return <button onClick={guardar}>{texto}</button>;
}
