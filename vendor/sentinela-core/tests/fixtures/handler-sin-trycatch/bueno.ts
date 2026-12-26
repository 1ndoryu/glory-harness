// [por que] El fallo se convierte en una respuesta con sentido.
export async function listar(req: Request, res: Response) {
  try {
    const filas = await base.query("select * from t");
    res.json(filas);
  } catch (e) {
    res.status(500).json({ error: String(e) });
  }
}
