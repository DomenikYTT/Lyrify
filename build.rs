fn main() {
    println!("cargo:rerun-if-changed=lyrics_overlay_icon.ico");
    if std::env::var("CARGO_CFG_WINDOWS").is_ok() {
        let mut res = winres::WindowsResource::new();
        res.set_icon("lyrics_overlay_icon.ico");
        res.set("ProductName", "Lyrify");
        res.set("FileDescription", "Lyrify - Lyrics Overlay");
        res.compile().expect("Could not embed Lyrify icon resource");
    }
}