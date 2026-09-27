use std::{env, path::PathBuf, process::Command};

fn main() {
    println!("cargo:rerun-if-env-changed=GLSLC");
    println!("cargo:rerun-if-changed=shaders");
    let compiler = env::var_os("GLSLC").unwrap_or_else(|| "glslc".into());
    for shader in ["terrain.vert", "terrain.frag", "sky.vert", "sky.frag"] {
        let output = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join(format!("{shader}.spv"));
        let status = Command::new(&compiler)
            .args(["--target-env=vulkan1.3", "-Ishaders", "-O", "-o"])
            .arg(output)
            .arg(format!("shaders/{shader}"))
            .status()
            .expect("Install glslc (shaderc), or set GLSLC to its path");
        assert!(status.success(), "Shader compilation failed: {shader}");
    }
}
