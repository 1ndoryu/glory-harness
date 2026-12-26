pub fn listar(ssh: &Ssh, dir: &str) {
    ssh.execute(&format!("ls {dir}"));
}
