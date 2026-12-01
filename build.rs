use std::{env, fs, path::PathBuf};

fn main() {
    // Host-only quarter-wave sine table (1,028 B in flash). No libm or runtime trig on target.
    let mut source = String::from("pub(crate) static SINE: [f32; 257] = [\n");
    for i in 0..=256 {
        source.push_str(&format!(
            "{:?}f32,\n",
            (i as f64 * core::f64::consts::FRAC_PI_2 / 256.0).sin() as f32
        ));
    }
    source.push_str("];\n");
    fs::write(
        PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("sine.rs"),
        source,
    )
    .unwrap();
    println!("cargo:rerun-if-changed=build.rs");
}
