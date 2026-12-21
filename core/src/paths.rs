//! Application path resolution (parity with `src/app_paths.py`).

use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub const APP_DATA_DIR_NAME: &str = "decal-lab";
pub const PORTABLE_FLAG_NAME: &str = "portable.flag";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppPaths {
    pub root: PathBuf,
    pub resource_root: PathBuf,
    pub data_root: PathBuf,
    pub user_output_root: PathBuf,
}

impl AppPaths {
    /// Resolve application paths for either a dev repository checkout or an installed/portable exe.
    pub fn resolve() -> Self {
        let cwd = std::env::current_dir().ok();
        let exe = std::env::current_exe().ok();
        let env: HashMap<String, String> = std::env::vars().collect();
        Self::resolve_with_env(cwd.as_deref(), exe.as_deref(), &env)
    }

    /// Deterministic resolver accepting explicit `cwd`, `exe`, and environment map (used by tests).
    pub fn resolve_with_env(
        cwd: Option<&Path>,
        exe: Option<&Path>,
        env: &HashMap<String, String>,
    ) -> Self {
        if let Some(repo) = find_dev_root(cwd, exe) {
            return Self {
                root: repo.clone(),
                resource_root: repo.clone(),
                data_root: repo.clone(),
                user_output_root: repo,
            };
        }

        let root = exe
            .and_then(|p| p.parent())
            .map(Path::to_path_buf)
            .or_else(|| cwd.map(Path::to_path_buf))
            .unwrap_or_else(|| PathBuf::from("."));
        let resource_root = root.clone();

        if let Some(override_dir) = env
            .get("DECAL_LAB_DATA_DIR")
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
        {
            let data_root = PathBuf::from(override_dir);
            return Self {
                root,
                resource_root,
                data_root: data_root.clone(),
                user_output_root: data_root,
            };
        }

        if root.join(PORTABLE_FLAG_NAME).exists() {
            return Self {
                root: root.clone(),
                resource_root,
                data_root: root.clone(),
                user_output_root: root,
            };
        }

        let home = env
            .get("USERPROFILE")
            .or_else(|| env.get("HOME"))
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .map(PathBuf::from);

        let data_root = env
            .get("LOCALAPPDATA")
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .map(|s| PathBuf::from(s).join(APP_DATA_DIR_NAME))
            .or_else(|| {
                home.as_ref()
                    .map(|h| h.join("AppData").join("Local").join(APP_DATA_DIR_NAME))
            })
            .unwrap_or_else(|| root.clone());

        let user_output_root = home
            .as_ref()
            .map(|h| h.join("Documents"))
            .filter(|d| d.is_dir())
            .map(|d| d.join(APP_DATA_DIR_NAME))
            .unwrap_or_else(|| data_root.clone());

        Self {
            root,
            resource_root,
            data_root,
            user_output_root,
        }
    }

    pub fn settings_dir(&self) -> PathBuf {
        self.resource_root.join("config").join("settings")
    }

    pub fn user_settings_dir(&self) -> PathBuf {
        // Matches `USER_SETTINGS_DIR = DATA_ROOT / "config" / "settings"` in `src/generator_backend.py`.
        self.data_root.join("config").join("settings")
    }

    pub fn preferences_path(&self) -> PathBuf {
        self.data_root
            .join("runtime")
            .join("settings")
            .join("ui_preferences.json")
    }

    pub fn drawings_dir(&self) -> PathBuf {
        self.data_root.join("runtime").join("drawings")
    }

    pub fn output_dir(&self) -> PathBuf {
        // Matches `GENERATED_OUTPUT_DIR = USER_OUTPUT_ROOT / "out"` in `src/app_config.py`.
        self.user_output_root.join("out")
    }

    pub fn engine_exe(&self) -> PathBuf {
        self.resource_root
            .join("bin")
            .join("decal-lab-engine.exe")
    }
}

fn is_dev_checkout(dir: &Path) -> bool {
    dir.join("config").join("settings").is_dir()
        || (dir.join("Cargo.toml").is_file() && dir.join("core").is_dir() && dir.join("engine").is_dir())
}

fn find_dev_root(cwd: Option<&Path>, exe: Option<&Path>) -> Option<PathBuf> {
    if let Some(c) = cwd {
        if is_dev_checkout(c) {
            return Some(c.to_path_buf());
        }
    }
    if let Some(e) = exe {
        let mut dir = e.parent();
        for _ in 0..4 {
            if let Some(d) = dir {
                if is_dev_checkout(d) {
                    return Some(d.to_path_buf());
                }
                dir = d.parent();
            } else {
                break;
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("fp_paths_{}_{}", name, std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn resolves_dev_checkout() {
        let dir = temp_dir("dev");
        fs::create_dir_all(dir.join("config").join("settings")).unwrap();
        let env = HashMap::new();
        let p = AppPaths::resolve_with_env(Some(&dir), None, &env);
        assert_eq!(p.root, dir);
        assert_eq!(p.resource_root, dir);
        assert_eq!(p.data_root, dir);
        assert_eq!(p.user_output_root, dir);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn resolves_portable_mode() {
        let dir = temp_dir("portable");
        let exe = dir.join("decal-lab-ui.exe");
        fs::write(&exe, b"").unwrap();
        fs::write(dir.join(PORTABLE_FLAG_NAME), b"").unwrap();
        let env = HashMap::new();
        let p = AppPaths::resolve_with_env(None, Some(&exe), &env);
        assert_eq!(p.root, dir);
        assert_eq!(p.data_root, dir);
        assert_eq!(p.user_output_root, dir);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn resolves_data_dir_override() {
        let dir = temp_dir("override");
        let exe = dir.join("decal-lab-ui.exe");
        let custom = dir.join("custom_data");
        fs::write(&exe, b"").unwrap();
        let mut env = HashMap::new();
        env.insert(
            "DECAL_LAB_DATA_DIR".to_string(),
            custom.to_string_lossy().into_owned(),
        );
        let p = AppPaths::resolve_with_env(None, Some(&exe), &env);
        assert_eq!(p.root, dir);
        assert_eq!(p.data_root, custom);
        assert_eq!(p.user_output_root, custom);
        let _ = fs::remove_dir_all(&dir);
    }
}
