use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use crate::error::IdbxError;
use crate::theme::resolved::ResolvedTheme;
use crate::theme::schema::{DensityPreset, ThemeConfig, ThemeFormat};

pub struct ThemeLoader;

impl ThemeLoader {
    pub fn detect_format(path: &Path) -> Result<ThemeFormat, IdbxError> {
        let ext = path
            .extension()
            .and_then(|s| s.to_str())
            .map(str::to_ascii_lowercase);

        match ext.as_deref() {
            Some("toml") => Ok(ThemeFormat::Toml),
            Some("json") => Ok(ThemeFormat::Json),
            Some(other) => Err(IdbxError::ThemeValidation {
                field: "path".to_owned(),
                message: format!("unsupported theme extension '.{other}' (expected .toml or .json)"),
            }),
            None => Err(IdbxError::ThemeValidation {
                field: "path".to_owned(),
                message: "theme file path must have a .toml or .json extension".to_owned(),
            }),
        }
    }

    pub fn load_from_path(path: &Path) -> Result<ThemeConfig, IdbxError> {
        let format = Self::detect_format(path)?;
        let content = fs::read_to_string(path).map_err(|source| IdbxError::ThemeIo {
            path: path.to_path_buf(),
            source,
        })?;
        let config = match format {
            ThemeFormat::Toml => ThemeConfig::from_toml_str(&content)?,
            ThemeFormat::Json => ThemeConfig::from_json_str(&content)?,
        };
        config.validate()?;
        Ok(config)
    }

    pub fn load_resolved(path: &Path) -> Result<ResolvedTheme, IdbxError> {
        Self::load_from_path(path)?.resolve()
    }

    pub fn save_to_path(path: &Path, config: &ThemeConfig) -> Result<(), IdbxError> {
        config.validate()?;
        let format = Self::detect_format(path)?;
        let serialized = match format {
            ThemeFormat::Toml => config.to_toml_pretty()?,
            ThemeFormat::Json => config.to_json_pretty()?,
        };
        fs::write(path, serialized).map_err(|source| IdbxError::ThemeIo {
            path: path.to_path_buf(),
            source,
        })
    }
}

pub struct ThemeWatcher {
    path: PathBuf,
    poll_interval: Duration,
    last_checked: Instant,
    last_mtime: Option<SystemTime>,
    density_override: Option<DensityPreset>,
    current_config: ThemeConfig,
    current: ResolvedTheme,
    last_error: Option<IdbxError>,
}

impl ThemeWatcher {
    pub fn new(path: impl Into<PathBuf>, poll_interval: Duration) -> Result<Self, IdbxError> {
        let path = path.into();
        let config = ThemeLoader::load_from_path(&path)?;
        let current = config.resolve()?;
        let mtime = read_mtime(&path).ok();

        Ok(Self {
            path,
            poll_interval,
            last_checked: Instant::now(),
            last_mtime: mtime,
            density_override: None,
            current_config: config,
            current,
            last_error: None,
        })
    }

    pub fn with_fallback(
        path: impl Into<PathBuf>,
        poll_interval: Duration,
        fallback: ThemeConfig,
    ) -> Result<Self, IdbxError> {
        let path = path.into();
        let fallback_resolved = fallback.resolve()?;

        match ThemeLoader::load_from_path(&path).and_then(|cfg| {
            let resolved = cfg.resolve()?;
            Ok((cfg, resolved))
        }) {
            Ok((cfg, resolved)) => Ok(Self {
                last_mtime: read_mtime(&path).ok(),
                path,
                poll_interval,
                last_checked: Instant::now(),
                density_override: None,
                current_config: cfg,
                current: resolved,
                last_error: None,
            }),
            Err(err) => Ok(Self {
                path,
                poll_interval,
                last_checked: Instant::now(),
                last_mtime: None,
                density_override: None,
                current_config: fallback,
                current: fallback_resolved,
                last_error: Some(err),
            }),
        }
    }

    pub fn poll(&mut self) -> bool {
        if self.last_checked.elapsed() < self.poll_interval {
            return false;
        }
        self.last_checked = Instant::now();

        let mtime = match read_mtime(&self.path) {
            Ok(t) => t,
            Err(err) => {
                self.last_mtime = None;
                self.last_error = Some(err);
                return false;
            }
        };

        if self.last_mtime == Some(mtime) {
            return false;
        }

        self.last_mtime = Some(mtime);
        self.reload_internal()
    }

    pub fn force_reload(&mut self) -> bool {
        self.last_checked = Instant::now();
        if let Ok(mtime) = read_mtime(&self.path) {
            self.last_mtime = Some(mtime);
        }
        self.reload_internal()
    }

    pub fn switch_path(&mut self, path: impl Into<PathBuf>) -> Result<(), IdbxError> {
        let new_path = path.into();
        let config = ThemeLoader::load_from_path(&new_path)?;
        let resolved = config.resolve_with_density(self.density_override)?;
        let mtime = read_mtime(&new_path).ok();
        self.path = new_path;
        self.last_mtime = mtime;
        self.last_checked = Instant::now();
        self.current_config = config;
        self.current = resolved;
        self.last_error = None;
        Ok(())
    }

    pub fn set_density_override(&mut self, preset: Option<DensityPreset>) -> Result<(), IdbxError> {
        let resolved = self.current_config.resolve_with_density(preset)?;
        self.density_override = preset;
        self.current = resolved;
        Ok(())
    }

    pub fn current(&self) -> &ResolvedTheme {
        &self.current
    }

    pub fn current_config(&self) -> &ThemeConfig {
        &self.current_config
    }

    pub fn last_error(&self) -> Option<&IdbxError> {
        self.last_error.as_ref()
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn density_override(&self) -> Option<DensityPreset> {
        self.density_override
    }

    fn reload_internal(&mut self) -> bool {
        match ThemeLoader::load_from_path(&self.path).and_then(|cfg| {
            let resolved = cfg.resolve_with_density(self.density_override)?;
            Ok((cfg, resolved))
        }) {
            Ok((cfg, resolved)) => {
                self.current_config = cfg;
                self.current = resolved;
                self.last_error = None;
                true
            }
            Err(err) => {
                self.last_error = Some(err);
                false
            }
        }
    }
}

fn read_mtime(path: &Path) -> Result<SystemTime, IdbxError> {
    let metadata = fs::metadata(path).map_err(|source| IdbxError::ThemeIo {
        path: path.to_path_buf(),
        source,
    })?;
    metadata.modified().map_err(|source| IdbxError::ThemeIo {
        path: path.to_path_buf(),
        source,
    })
}
