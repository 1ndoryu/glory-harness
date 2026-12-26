export async function alta(db: Db, id: string): Promise<void> {
  const ya = await db.query("SELECT id FROM cuentas WHERE id = $1", [id]);
  if (ya.length === 0) {
    await db.query("INSERT INTO cuentas (id) VALUES ($1)", [id]);
  }
}
