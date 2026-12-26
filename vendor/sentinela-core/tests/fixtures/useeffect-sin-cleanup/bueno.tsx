// [por que] El efecto devuelve su limpieza y el intervalo muere con el componente.
import { useEffect, useState } from "react";

export function Reloj() {
  const [t, setT] = useState(0);
  useEffect(() => {
    const id = setInterval(() => setT((x) => x + 1), 1000);
    return () => clearInterval(id);
  }, []);
  return <span>{t}</span>;
}
