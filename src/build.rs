fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").unwrap() == "windows" {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon.ico");
        res.set("ProductName", "mint-easy");
        res.set("FileDescription", "Mod manager for Deep Rock Galactic");
        res.set(
            "LegalCopyright",
            "MIT licensed. Copyright (c) 2023 Truman Kilen, Strappazzon",
        );
        res.compile().unwrap();
    }
}
