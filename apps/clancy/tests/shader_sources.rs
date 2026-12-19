#[path = "../build_support/shader_sources.rs"]
mod shader_sources;

#[test]
fn missing_replacement_sources_are_an_error() {
    let root = std::env::temp_dir().join(format!(
        "clancy-build-test-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("system clock after Unix epoch")
            .as_nanos()
    ));
    std::fs::create_dir_all(&root).expect("temporary test directory");
    let missing = root.join("missing-replacement-sources");
    let error = shader_sources::source_files(&missing).unwrap_err();
    let _ = std::fs::remove_dir_all(&root);
    assert!(error.contains("cannot read replacement shader sources"));
    assert!(error.contains(&*missing.to_string_lossy()));
}

#[test]
fn an_error_while_listing_is_an_error() {
    let sources = std::path::Path::new("shaders/replace");
    let entries = vec![
        Ok(sources.join("0123456789abcdef.compute.views")),
        Err(std::io::Error::other("injected read error")),
        Ok(sources.join("fedcba9876543210.pixel.hlsl")),
    ];
    let error = shader_sources::collect_paths(sources, entries.into_iter()).unwrap_err();
    assert!(error.contains("cannot enumerate replacement shader sources"));
    assert!(error.contains("injected read error"));
}

#[test]
fn a_full_listing_keeps_every_path() {
    let sources = std::path::Path::new("shaders/replace");
    let paths = vec![
        sources.join("0123456789abcdef.compute.views"),
        sources.join("fedcba9876543210.pixel.hlsl"),
    ];
    let listed = shader_sources::collect_paths(sources, paths.clone().into_iter().map(Ok)).unwrap();
    assert_eq!(listed, paths);
}

/// AMD's Windows driver removes the device (0x887A0020) when it compiles a program with a
/// function call left in its DXIL, and the pipeline workers share that device with the title:
/// no replacement may keep a function out of line.
#[test]
fn no_replacement_keeps_a_function_out_of_line() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../shaders/replace");
    let sources: Vec<_> = shader_sources::source_files(&dir)
        .unwrap()
        .into_iter()
        .filter(|path| path.extension().is_some_and(|e| e == "hlsl" || e == "hlsli"))
        .collect();
    assert!(!sources.is_empty());
    for path in sources {
        let source = std::fs::read_to_string(&path).unwrap();
        // Code only: a comment may name the attribute.
        let code = source.lines().any(|line| line.split("//").next().unwrap().contains("noinline"));
        assert!(!code, "{}", path.display());
    }
}

/// DXR leaves a committed hit's getters (but status and ray t) undefined
/// on a miss, and on RDNA 4 such a read can end the device (VODKA #3699):
/// in the guarded form of every replacement (`CLANCY_RQ_HIT_GUARD`, the
/// `#else` form is the old reads for measuring them), each such getter
/// stands inside a hit test's block.
#[test]
fn committed_getters_stand_behind_the_hit_test() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../shaders/replace");
    let sources: Vec<_> = shader_sources::source_files(&dir)
        .unwrap()
        .into_iter()
        .filter(|path| path.extension().is_some_and(|e| e == "hlsl" || e == "hlsli"))
        .collect();
    assert!(!sources.is_empty());
    for path in sources {
        let source = std::fs::read_to_string(&path).unwrap();
        let mut depth = 0i32;
        let mut guarded: Vec<i32> = Vec::new();
        let mut old_form = false;
        for (at, line) in source.lines().enumerate() {
            let code = line.split("//").next().unwrap().trim();
            if code == "#else" {
                old_form = true;
                continue;
            }
            if code == "#endif" {
                old_form = false;
                continue;
            }
            if old_form || code.starts_with('#') {
                continue;
            }
            let hit_test = code.contains("CommittedStatus() == COMMITTED_TRIANGLE_HIT")
                || (code.starts_with("if (") && (code.contains("_hit)") || code.contains(" == 1u)")));
            for ch in code.chars() {
                match ch {
                    '{' => {
                        depth += 1;
                        if hit_test {
                            guarded.push(depth);
                        }
                    }
                    '}' => {
                        guarded.retain(|&d| d != depth);
                        depth -= 1;
                    }
                    _ => {}
                }
            }
            for getter in code.match_indices(".Committed") {
                let name = &code[getter.0 + 1..];
                if name.starts_with("CommittedStatus") || name.starts_with("CommittedRayT") {
                    continue;
                }
                assert!(!guarded.is_empty(), "{}:{}: {code}", path.display(), at + 1);
            }
        }
    }
}
