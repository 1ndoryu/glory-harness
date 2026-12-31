// SG-200: regex tras `return` con comillas dentro (como `nombreCrateWasm` de plugin-base).
export function nombreCrateWasm(toml) {
  return /\[package\][^\[]*?name\s*=\s*"([^"]+)"/s.exec(toml)?.[1] ?? "wasm";
}
