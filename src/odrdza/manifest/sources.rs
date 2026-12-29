use std::fs;
use std::path::{Path, PathBuf};

fn collect_files(root: &Path, current: &Path, files: &mut Vec<PathBuf>) -> Result<(), String> {
    let entries =
        fs::read_dir(current).map_err(|e| format!("cannot read {}: {e}", current.display()))?;

    for entry in entries {
        let entry = entry.map_err(|e| e.to_string())?;
        let path = entry.path();
        let metadata = fs::symlink_metadata(&path)
            .map_err(|e| format!("cannot inspect {}: {e}", path.display()))?;

        if metadata.file_type().is_symlink() {
            continue;
        }

        if metadata.is_dir() {
            let name = entry.file_name();
            if matches!(name.to_str(), Some(".git" | "target" | "node_modules")) {
                continue;
            }
            collect_files(root, &path, files)?;
        } else if metadata.is_file() {
            let relative = path.strip_prefix(root).map_err(|e| e.to_string())?;
            files.push(relative.to_path_buf());
        }
    }

    Ok(())
}

fn component_matches(pattern: &str, value: &str) -> bool {
    let p: Vec<char> = pattern.chars().collect();
    let v: Vec<char> = value.chars().collect();
    let mut dp = vec![vec![false; v.len() + 1]; p.len() + 1];
    dp[0][0] = true;

    for i in 1..=p.len() {
        if p[i - 1] == '*' {
            dp[i][0] = dp[i - 1][0];
        }

        for j in 1..=v.len() {
            dp[i][j] = match p[i - 1] {
                '*' => dp[i - 1][j] || dp[i][j - 1],
                '?' => dp[i - 1][j - 1],
                c => c == v[j - 1] && dp[i - 1][j - 1],
            };
        }
    }

    dp[p.len()][v.len()]
}

fn path_matches(pattern: &[&str], path: &[&str]) -> bool {
    if pattern.is_empty() {
        return path.is_empty();
    }

    if pattern[0] == "**" {
        return path_matches(&pattern[1..], path)
            || (!path.is_empty() && path_matches(pattern, &path[1..]));
    }

    !path.is_empty()
        && component_matches(pattern[0], path[0])
        && path_matches(&pattern[1..], &path[1..])
}

pub fn resolve(root: &Path, patterns: &[String]) -> Result<Vec<PathBuf>, String> {
    let root = fs::canonicalize(root).map_err(|e| format!("cannot resolve project root: {e}"))?;

    let mut files = Vec::new();
    collect_files(&root, &root, &mut files)?;
    files.sort();

    let mut resolved = Vec::new();

    for pattern in patterns {
        if pattern.trim().is_empty()
            || pattern.starts_with('/')
            || pattern.contains('\\')
            || pattern.split('/').any(|part| part == ".." || part == ".")
        {
            return Err(format!("unsafe source pattern: {pattern}"));
        }

        let parts: Vec<&str> = pattern.split('/').collect();

        let matches: Vec<PathBuf> = files
            .iter()
            .filter(|file| {
                let components: Vec<String> = file
                    .components()
                    .map(|part| part.as_os_str().to_string_lossy().into_owned())
                    .collect();

                let refs: Vec<&str> = components.iter().map(String::as_str).collect();
                path_matches(&parts, &refs)
            })
            .cloned()
            .collect();

        if matches.is_empty() {
            return Err(format!("source pattern matched no files: {pattern}"));
        }

        resolved.extend(matches);
    }

    resolved.sort();
    resolved.dedup();
    Ok(resolved)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_single_component_wildcards() {
        assert!(component_matches("main.*", "main.rs"));
        assert!(component_matches("file?.rs", "file1.rs"));
        assert!(!component_matches("file?.rs", "file12.rs"));
    }

    #[test]
    fn matches_recursive_patterns() {
        assert!(path_matches(&["src", "**", "*.rs"], &["src", "main.rs"]));
        assert!(path_matches(
            &["src", "**", "*.rs"],
            &["src", "nested", "lib.rs"]
        ));
    }

    #[test]
    fn resolves_rust_sources_recursively() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir_all(dir.path().join("src/nested")).unwrap();
        fs::write(dir.path().join("src/main.rs"), "").unwrap();
        fs::write(dir.path().join("src/nested/lib.rs"), "").unwrap();
        fs::write(dir.path().join("src/nested/data.txt"), "").unwrap();

        let result = resolve(dir.path(), &["src/**/*.rs".into()]).unwrap();
        assert_eq!(result.len(), 2);
    }

    #[test]
    fn skips_generated_directories() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir_all(dir.path().join("src")).unwrap();
        fs::create_dir_all(dir.path().join("target/generated")).unwrap();
        fs::write(dir.path().join("src/main.rs"), "").unwrap();
        fs::write(dir.path().join("target/generated/main.rs"), "").unwrap();

        let result = resolve(dir.path(), &["**/*.rs".into()]).unwrap();
        assert_eq!(result.len(), 1);
    }

    #[test]
    fn rejects_parent_directory_pattern() {
        let dir = tempfile::tempdir().unwrap();
        assert!(resolve(dir.path(), &["../outside.rs".into()]).is_err());
    }

    #[test]
    fn rejects_unmatched_pattern() {
        let dir = tempfile::tempdir().unwrap();
        assert!(resolve(dir.path(), &["src/**/*.rs".into()]).is_err());
    }
}
