//! Environment switch names: `MIXED_*` is the spelling players use;
//! the historical `CLANCY_*` spelling stays accepted as a fallback.
//!
//! The engine's switches were inherited with the base and are read by
//! their old names all over the tree. Rather than rename hundreds of
//! read sites (and break every saved command line, script and note
//! that uses them), both binaries mirror the environment once at
//! startup: a `MIXED_X` the player set is copied to `CLANCY_X` where
//! the old name is unset, and a `CLANCY_X` is copied to `MIXED_X`
//! where the new name is unset, so either spelling works everywhere
//! and the new spelling wins when both are set.

/// Mirror `MIXED_*`/`CLANCY_*` pairs in this process's environment.
/// Call once, first thing in `main`, before anything reads a switch
/// and before other threads start.
pub fn mirror_mixed_env() {
    let pairs: Vec<(String, std::ffi::OsString)> = std::env::vars_os()
        .filter_map(|(k, v)| k.into_string().ok().map(|k| (k, v)))
        .collect();
    for (set, value) in mirror_plan(&pairs) {
        // SAFETY: called at startup from main before other threads
        // read the environment (the documented contract above).
        unsafe { std::env::set_var(set, value) };
    }
}

/// The variables to set so both spellings of every switch agree.
/// Pure, for tests: given the current environment, returns the
/// `(name, value)` pairs that are missing. `MIXED_*` wins ties.
fn mirror_plan(env: &[(String, std::ffi::OsString)]) -> Vec<(String, std::ffi::OsString)> {
    let has = |name: &str| env.iter().any(|(k, _)| k == name);
    let mut out = Vec::new();
    for (key, value) in env {
        if let Some(rest) = key.strip_prefix("MIXED_") {
            let old = format!("CLANCY_{rest}");
            if !has(&old) {
                out.push((old, value.clone()));
            }
        } else if let Some(rest) = key.strip_prefix("CLANCY_") {
            let new = format!("MIXED_{rest}");
            if !has(&new) {
                out.push((new, value.clone()));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env(pairs: &[(&str, &str)]) -> Vec<(String, std::ffi::OsString)> {
        pairs.iter().map(|(k, v)| (k.to_string(), v.into())).collect()
    }

    #[test]
    fn new_spelling_fills_the_old_one() {
        let plan = mirror_plan(&env(&[("MIXED_NR", "1")]));
        assert_eq!(plan, env(&[("CLANCY_NR", "1")]));
    }

    #[test]
    fn old_spelling_fills_the_new_one() {
        let plan = mirror_plan(&env(&[("CLANCY_NR", "0")]));
        assert_eq!(plan, env(&[("MIXED_NR", "0")]));
    }

    #[test]
    fn both_set_is_left_alone_and_unrelated_is_ignored() {
        let plan = mirror_plan(&env(&[("MIXED_NR", "1"), ("CLANCY_NR", "0"), ("PATH", "/bin")]));
        assert!(plan.is_empty());
    }
}
