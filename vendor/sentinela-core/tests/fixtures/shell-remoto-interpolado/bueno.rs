pub fn listar(ssh: &Ssh, dir: &str) {
    ssh.execute(&format!("ls {}", sh_quote(dir)));
    ssh.execute("ls -la");
}
