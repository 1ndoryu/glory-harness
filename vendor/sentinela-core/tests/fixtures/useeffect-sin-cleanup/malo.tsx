// [por que] El intervalo sigue vivo tras desmontar y escribe sobre un componente muerto.
import { useEffect, useState } from "react";

export function Reloj() {
  const [t, setT] = useState(0);
  useEffect(() => {
    setInterval(() => setT((x) => x + 1), 1000);
  }, []);
  return <span>{t}</span>;
}
