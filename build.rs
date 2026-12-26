use std::{
    collections::BTreeSet,
    env, fs,
    path::{Path, PathBuf},
};

#[allow(dead_code)]
#[path = "src/block.rs"]
mod block;
#[path = "src/texture_pack/container.rs"]
mod container;
#[path = "src/texture_pack/spec.rs"]
mod spec;

const LOCAL_INPUT: &str = "OCTOPUS_PRIVATE_MINECRAFT_INPUT";

fn checked_private_path(path: &Path, root: &Path) -> PathBuf {
    let canonical = path.canonicalize().expect("private build path must exist");
    assert!(
        canonical.starts_with(root),
        "embedded Minecraft assets may only be used in the ignored target/private directory"
    );
    canonical
}

fn main() {
    println!("cargo:rustc-check-cfg=cfg(octopus_private_minecraft)");
    println!("cargo:rerun-if-env-changed={LOCAL_INPUT}");
    for source in [
        "build.rs",
        "src/block.rs",
        "src/block/expansion.rs",
        "src/block/shapes.rs",
        "src/texture_pack/spec.rs",
        "src/texture_pack/container.rs",
    ] {
        println!("cargo:rerun-if-changed={source}");
    }
    let Some(input) = env::var_os(LOCAL_INPUT) else {
        return;
    };
    let repo = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap())
        .canonicalize()
        .expect("project directory");
    let private = repo.join("target").join("private");
    assert_eq!(
        private
            .canonicalize()
            .expect("run tools/private_minecraft.py"),
        private,
        "the private target directory must not redirect outside the checkout"
    );
    let out = checked_private_path(&PathBuf::from(env::var_os("OUT_DIR").unwrap()), &private);
    let input = checked_private_path(&PathBuf::from(input), &private);
    println!("cargo:rerun-if-changed={}", input.display());
    let version = fs::read_to_string(input.join("version.txt")).expect("validated JAR version");
    let version = version.trim();
    assert!(
        !version.is_empty()
            && version.len() <= 64
            && version
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._-+".contains(&b)),
        "invalid Java Edition asset version"
    );

    // The private atlas always requires the exact Java name, except for a
    // small allowlist of newer blocks using a similar older Java material.
    let mut substitutions = BTreeSet::new();
    let mut files = BTreeSet::new();
    let mut missing = Vec::new();
    for id in 1..block::BLOCK_COUNT {
        let binding = spec::block_spec(id);
        for face in 0..spec::FACE_SLOTS {
            match binding.aliases(face).first() {
                Some(&name) if input.join(format!("{name}.png")).is_file() => {
                    files.insert(name);
                }
                Some(&name) => {
                    if let Some(legacy) = container::legacy_equivalent(name)
                        .filter(|alias| input.join(format!("{alias}.png")).is_file())
                    {
                        files.insert(legacy);
                        substitutions.insert(name);
                    } else {
                        missing.push(format!("{id}:{face} ({name})"));
                    }
                }
                None => missing.push(format!("{id}:{face} (unnamed)")),
            }
        }
    }
    if !substitutions.is_empty() {
        println!(
            "cargo:warning=Using older Java texture equivalents for {} newer texture names",
            substitutions.len()
        );
    }
    let overlay = spec::GRASS_OVERLAY[0];
    assert!(
        input.join(format!("{overlay}.png")).is_file(),
        "official grass overlay not found"
    );
    files.insert(overlay);
    assert!(
        missing.is_empty(),
        "Minecraft Java {version} cannot cover every Octopus block face: {}",
        missing.join(", ")
    );

    let mut output = Vec::new();
    output.extend_from_slice(container::MAGIC);
    output.push(version.len() as u8);
    output.extend_from_slice(version.as_bytes());
    let file_count = u16::try_from(files.len()).expect("too many textures for the private atlas");
    output.extend_from_slice(&file_count.to_le_bytes());
    for name in files {
        let path = checked_private_path(&input.join(format!("{name}.png")), &private);
        assert!(
            path.starts_with(&input),
            "texture points outside the staging directory"
        );
        let bytes = fs::read(path).expect("read selected vanilla texture");
        assert!(
            bytes.starts_with(b"\x89PNG\r\n\x1a\n") && bytes.len() <= container::MAX_PNG_BYTES,
            "invalid PNG for {name}"
        );
        output.push(u8::try_from(name.len()).expect("texture name length"));
        output.extend_from_slice(name.as_bytes());
        output.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
        output.extend_from_slice(&bytes);
    }
    fs::write(out.join("private-minecraft.octopack"), output)
        .expect("write ignored embedded atlas");
    println!("cargo:rustc-cfg=octopus_private_minecraft");
}
