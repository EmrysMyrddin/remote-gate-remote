fn main() {
    let _ = std::fs::read_to_string(".env").map(|env_vars| {
        env_vars
            .split('\n')
            .filter(|line| !line.is_empty())
            .for_each(|env_var| println!("cargo:rustc-env={env_var}"))
    });
    println!("cargo:rustc-env=VERSION={}", option_env!("VERSION").unwrap_or("dev"));
    embuild::espidf::sysenv::output();
}
