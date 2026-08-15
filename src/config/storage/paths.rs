use anyhow::{Context, Result, anyhow, bail};
use directories::ProjectDirs;
use sanitise_file_name::{Options, sanitise_with_options};
use std::fs;
use std::path::{Path, PathBuf};

use super::storage::APP_NAME;

const DEFAULT_CONFIG: &str = include_str!("../../../default_config.toml");
const DEFAULT_FORM_NAVIGATION: &str = include_str!("../../../default_form_navigation.toml");
const DEFAULT_MACROS: &str = include_str!("../../../default_macros.toml");
include!(concat!(env!("OUT_DIR"), "/bundled_themes.rs"));

#[derive(Debug, Clone)]
pub struct ClientPaths {
    config_dir: PathBuf,
    data_dir: PathBuf,
    state_dir: PathBuf,
}

impl ClientPaths {
    pub fn discover() -> Result<Self> {
        let project = ProjectDirs::from("com", "komp-ac", APP_NAME)
            .ok_or_else(|| anyhow!("Could not determine per-user application directories"))?;
        Ok(Self {
            config_dir: project.config_dir().to_path_buf(),
            data_dir: project.data_dir().to_path_buf(),
            state_dir: project
                .state_dir()
                .unwrap_or_else(|| project.data_dir())
                .to_path_buf(),
        })
    }

    #[cfg(test)]
    pub(crate) fn from_roots(config_dir: PathBuf, data_dir: PathBuf, state_dir: PathBuf) -> Self {
        Self {
            config_dir,
            data_dir,
            state_dir,
        }
    }

    pub fn config_dir(&self) -> &Path {
        &self.config_dir
    }

    pub fn data_dir(&self) -> &Path {
        &self.data_dir
    }

    pub fn state_dir(&self) -> &Path {
        &self.state_dir
    }

    pub fn config_file(&self) -> PathBuf {
        self.config_dir.join("config.toml")
    }

    pub fn macros_file(&self) -> PathBuf {
        self.config_dir.join("macros.toml")
    }

    pub fn form_navigation_file(&self) -> PathBuf {
        self.config_dir.join("form_navigation.toml")
    }

    pub fn themes_dir(&self) -> PathBuf {
        self.config_dir.join("themes")
    }

    pub fn print_templates_dir(&self) -> PathBuf {
        self.config_dir.join("print_templates")
    }

    pub fn token_file(&self) -> PathBuf {
        self.state_dir.join(super::storage::TOKEN_FILE_NAME)
    }

    pub fn import_progress_file(&self) -> PathBuf {
        self.data_dir.join("imports").join("progress.json")
    }

    pub fn panic_log_file(&self) -> PathBuf {
        self.state_dir.join("client_panic.log")
    }

    pub fn ui_debug_log_file(&self) -> PathBuf {
        self.state_dir.join("ui_debug.log")
    }

    pub fn bootstrap_config(&self) -> Result<()> {
        fs::create_dir_all(&self.config_dir).with_context(|| {
            format!(
                "Failed to create client config directory '{}'",
                self.config_dir.display()
            )
        })?;

        let config_file = self.config_file();
        if !config_file.exists() {
            fs::write(&config_file, DEFAULT_CONFIG).with_context(|| {
                format!(
                    "Failed to create default client config '{}'",
                    config_file.display()
                )
            })?;
        }

        let macros_file = self.macros_file();
        if !macros_file.exists() {
            fs::write(&macros_file, DEFAULT_MACROS).with_context(|| {
                format!(
                    "Failed to create default action macros '{}'",
                    macros_file.display()
                )
            })?;
        }

        let form_navigation_file = self.form_navigation_file();
        if !form_navigation_file.exists() {
            fs::write(&form_navigation_file, DEFAULT_FORM_NAVIGATION).with_context(|| {
                format!(
                    "Failed to create default form navigation config '{}'",
                    form_navigation_file.display()
                )
            })?;
        }

        let themes_dir = self.themes_dir();
        fs::create_dir_all(&themes_dir).with_context(|| {
            format!(
                "Failed to create client themes directory '{}'",
                themes_dir.display()
            )
        })?;
        for (filename, contents) in BUNDLED_THEMES {
            let path = themes_dir.join(filename);
            if !path.exists() {
                fs::write(&path, contents).with_context(|| {
                    format!("Failed to install bundled theme '{}'", path.display())
                })?;
            }
        }
        let print_templates_dir = self.print_templates_dir();
        fs::create_dir_all(&print_templates_dir).with_context(|| {
            format!(
                "Failed to create print templates directory '{}'",
                print_templates_dir.display()
            )
        })?;
        Ok(())
    }

    pub fn resolve_configured_output_dir(&self, configured: Option<&Path>) -> PathBuf {
        match configured.filter(|path| !path.as_os_str().is_empty()) {
            Some(path) if path.is_absolute() => path.to_path_buf(),
            Some(path) => self.config_dir.join(path),
            None => default_output_dir(),
        }
    }

    pub fn prepare_configured_output_dir(&self, configured: Option<&Path>) -> Result<PathBuf> {
        let directory = self.resolve_configured_output_dir(configured);
        create_output_dir(&directory)?;
        Ok(directory)
    }

    pub fn resolve_output_path(
        &self,
        default_directory: &Path,
        directory_override: Option<&str>,
        filename: &str,
    ) -> Result<PathBuf> {
        validate_output_filename(filename)?;
        let directory = match directory_override
            .map(str::trim)
            .filter(|path| !path.is_empty())
        {
            Some(path) => self.resolve_configured_output_dir(Some(Path::new(path))),
            None => default_directory.to_path_buf(),
        };
        create_output_dir(&directory)?;
        Ok(directory.join(filename))
    }
}

pub fn default_output_dir() -> PathBuf {
    dirs::download_dir()
        .or_else(dirs::document_dir)
        .or_else(dirs::home_dir)
        .unwrap_or_else(std::env::temp_dir)
        .join("komp_ac_exports")
}

pub fn validate_output_filename(filename: &str) -> Result<()> {
    if filename.is_empty() || filename.trim() != filename || filename.ends_with('.') {
        bail!("Output filename must not be empty or start/end with whitespace or a dot");
    }
    let options = portable_filename_options();
    let safe = sanitise_with_options(filename, &options);
    if safe != filename {
        bail!("Output filename '{filename}' is not portable across Windows, macOS, and Linux");
    }
    if Path::new(filename).components().count() != 1 {
        bail!("Output filename must not contain a directory path");
    }
    Ok(())
}

pub fn sanitise_generated_filename(filename: &str) -> String {
    sanitise_with_options(filename, &portable_filename_options())
}

fn portable_filename_options() -> Options<Option<char>> {
    Options {
        normalise_whitespace: false,
        trim_spaces_and_full_stops: false,
        trim_more_punctuation: false,
        six_measures_of_barley: "output",
        ..Options::DEFAULT
    }
}

fn create_output_dir(directory: &Path) -> Result<()> {
    fs::create_dir_all(directory).with_context(|| {
        format!(
            "Failed to create output directory '{}'",
            directory.display()
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temporary_paths(test_name: &str) -> (PathBuf, ClientPaths) {
        let root = std::env::temp_dir().join(format!(
            "komp_ac_{test_name}_{}_{}",
            std::process::id(),
            uuid::Uuid::new_v4()
        ));
        let paths =
            ClientPaths::from_roots(root.join("config"), root.join("data"), root.join("state"));
        (root, paths)
    }

    #[test]
    fn bootstrap_creates_config_and_themes_without_overwriting_user_files() {
        let (root, paths) = temporary_paths("bootstrap");
        paths.bootstrap_config().unwrap();
        assert!(paths.config_file().is_file());
        assert!(paths.macros_file().is_file());
        assert!(paths.form_navigation_file().is_file());
        assert!(paths.themes_dir().join("catppuccin_frappe.toml").is_file());
        assert!(paths.print_templates_dir().is_dir());

        fs::write(paths.config_file(), "user config").unwrap();
        fs::write(paths.macros_file(), "[macros]\ncustom = [\"save\"]\n").unwrap();
        fs::write(
            paths.form_navigation_file(),
            "[cursor]\nstrategy = \"first_editable\"\n",
        )
        .unwrap();
        fs::write(
            paths.themes_dir().join("catppuccin_frappe.toml"),
            "user theme",
        )
        .unwrap();
        paths.bootstrap_config().unwrap();

        assert_eq!(
            fs::read_to_string(paths.config_file()).unwrap(),
            "user config"
        );
        assert_eq!(
            fs::read_to_string(paths.macros_file()).unwrap(),
            "[macros]\ncustom = [\"save\"]\n"
        );
        assert_eq!(
            fs::read_to_string(paths.form_navigation_file()).unwrap(),
            "[cursor]\nstrategy = \"first_editable\"\n"
        );
        assert_eq!(
            fs::read_to_string(paths.themes_dir().join("catppuccin_frappe.toml")).unwrap(),
            "user theme"
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn resolving_output_path_creates_a_missing_relative_override() {
        let (root, paths) = temporary_paths("output_override");
        let default_output = root.join("default-output");
        let output = paths
            .resolve_output_path(&default_output, Some("nested/exports"), "report.txt")
            .unwrap();

        assert_eq!(
            output,
            paths
                .config_dir()
                .join("nested")
                .join("exports")
                .join("report.txt")
        );
        assert!(output.parent().unwrap().is_dir());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn relative_output_directory_is_resolved_from_config_directory() {
        let paths = ClientPaths::from_roots(
            PathBuf::from("config-root"),
            PathBuf::from("data-root"),
            PathBuf::from("state-root"),
        );
        assert_eq!(
            paths.resolve_configured_output_dir(Some(Path::new("exports"))),
            PathBuf::from("config-root").join("exports")
        );
    }

    #[test]
    fn rejects_non_portable_filename_components() {
        for filename in [
            "../report.txt",
            "folder/report.txt",
            "folder\\report.txt",
            "CON.txt",
            "report?.txt",
            "report.txt.",
            " report.txt",
        ] {
            assert!(
                validate_output_filename(filename).is_err(),
                "expected '{filename}' to be rejected"
            );
        }
        assert!(validate_output_filename("report-2026.txt").is_ok());
    }
}
