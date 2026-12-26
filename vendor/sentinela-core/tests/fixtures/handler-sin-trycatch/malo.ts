// [por que] Una excepción aquí sale como 500 sin cuerpo propio.
export async function listar(req: Request, res: Response) {
  const filas = await base.query("select * from t");
  res.json(filas);
}
