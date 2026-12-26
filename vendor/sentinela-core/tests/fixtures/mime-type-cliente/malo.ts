export function subir(req: Req): string {
  return req.headers()["content-type"] ?? "";
}
