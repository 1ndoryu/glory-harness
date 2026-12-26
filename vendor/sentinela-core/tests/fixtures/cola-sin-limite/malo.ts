// [por que] Un búfer que solo crece es una fuga lenta hasta que el proceso muere.
const pendientes: unknown[] = [];

export function encolar(item: unknown): void {
  pendientes.push(item);
}
