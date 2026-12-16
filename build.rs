fn main() {
    #[cfg(windows)]
    {
        winresource::WindowsResource::new()
            .set_icon("assets/icon.ico")
            .compile()
            .expect("Не удалось встроить иконку в исполняемый файл");
    }
    println!("cargo:rerun-if-changed=assets/icon.ico");
}
