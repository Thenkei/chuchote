use resvg::usvg::{Options, Tree};
use resvg::{render, tiny_skia};
use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-changed=assets/icon.svg");

    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("icon.png");

    let svg = std::fs::read_to_string("assets/icon.svg").expect("assets/icon.svg missing");
    let tree = Tree::from_str(&svg, &Options::default()).expect("invalid SVG");

    // Render at 2× (88×88) for Retina; tray-icon scales it down to 22×22 pt
    let size = resvg::tiny_skia::IntSize::from_wh(88, 88).unwrap();
    let transform = resvg::tiny_skia::Transform::from_scale(2.0, 2.0);
    let mut pixmap = tiny_skia::Pixmap::new(size.width(), size.height()).unwrap();
    render(&tree, transform, &mut pixmap.as_mut());

    pixmap.save_png(&out).expect("failed to save icon.png");
}
