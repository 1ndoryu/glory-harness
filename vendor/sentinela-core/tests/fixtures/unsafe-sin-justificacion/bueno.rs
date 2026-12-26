pub fn leer(p: *const u8) -> u8 {
    // SAFETY: el llamador garantiza que `p` apunta a un byte válido.
    unsafe { *p }
}
