export async function alta(db: Db, id: string): Promise<void> {
  await db.query("INSERT INTO cuentas (id) VALUES ($1) ON CONFLICT DO NOTHING", [id]);
}
