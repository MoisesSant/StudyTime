fn main() {
    if std::env::var_os("CARGO_CFG_WINDOWS").is_some() {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/app.ico");
        res.compile().expect("falha ao embutir ícone do Windows");
        println!("cargo:rerun-if-changed=assets/app.ico");
    }
}
