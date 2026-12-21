use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct Profile {
    pub name: String,
    pub dpi: u32,
    pub brightness: u32,
    pub color: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wheel: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub logo: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub vivid: bool,
}

#[derive(Debug, Default, Deserialize, Serialize)]
pub struct Profiles {
    items: Vec<Profile>,
    #[serde(skip)]
    path: Option<PathBuf>,
}

static TEMP_SEQUENCE: AtomicU64 = AtomicU64::new(0);

impl Profiles {
    pub fn load() -> Result<Self, String> {
        Self::load_from(profile_path()?)
    }

    pub(crate) fn load_from(path: PathBuf) -> Result<Self, String> {
        match fs::read(&path) {
            Ok(bytes) => {
                let profiles: Self = serde_json::from_slice(&bytes)
                    .map_err(|error| format!("Could not parse profiles: {error}"))?;
                profiles.validate()?;
                Ok(Profiles {
                    path: Some(path),
                    ..profiles
                })
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Self {
                items: Vec::new(),
                path: Some(path),
            }),
            Err(error) => Err(format!("Could not read profiles: {error}")),
        }
    }

    pub fn items(&self) -> &[Profile] {
        &self.items
    }

    pub fn save(&mut self, profile: Profile) -> Result<(), String> {
        validate_profile(&profile)?;
        if self.items.contains(&profile) {
            return Ok(());
        }
        let mut updated = self.items.clone();
        if let Some(existing) = updated
            .iter_mut()
            .find(|item| item.name == profile.name && item.target == profile.target)
        {
            *existing = profile;
        } else {
            updated.push(profile);
        }
        let next = Self {
            items: updated,
            path: self.path.clone(),
        };
        next.persist()?;
        self.items = next.items;
        Ok(())
    }

    pub fn delete(&mut self, name: &str, target: Option<&str>) -> Result<(), String> {
        validate_name(name)?;
        let matches = |item: &Profile| item.name == name && item.target.as_deref() == target;
        if !self.items.iter().any(matches) {
            return Ok(());
        }
        let updated: Vec<_> = self
            .items
            .iter()
            .filter(|profile| !matches(profile))
            .cloned()
            .collect();
        let next = Self {
            items: updated,
            path: self.path.clone(),
        };
        next.persist()?;
        self.items = next.items;
        Ok(())
    }

    fn validate(&self) -> Result<(), String> {
        for (index, profile) in self.items.iter().enumerate() {
            validate_profile(profile)?;
            if self.items[..index]
                .iter()
                .any(|item| item.name == profile.name && item.target == profile.target)
            {
                return Err(format!("Duplicate profile name: {}", profile.name));
            }
        }
        Ok(())
    }

    fn persist(&self) -> Result<(), String> {
        let path = self.path.clone().map(Ok).unwrap_or_else(profile_path)?;
        let parent = path
            .parent()
            .ok_or_else(|| "Invalid profile storage path".to_owned())?;
        // Serialize in memory so JSON fragments do not become separate file writes.
        let mut bytes = serde_json::to_vec_pretty(self)
            .map_err(|error| format!("Could not serialize profiles: {error}"))?;
        bytes.push(10);
        fs::create_dir_all(parent)
            .map_err(|error| format!("Could not create profile directory: {error}"))?;
        let sequence = TEMP_SEQUENCE.fetch_add(1, Ordering::Relaxed);
        let temp_path = parent.join(format!("profiles.{}.{}.tmp", std::process::id(), sequence));
        let file = File::options()
            .write(true)
            .create_new(true)
            .open(&temp_path)
            .map_err(|error| format!("Could not create temporary profile file: {error}"))?;
        let result = (|mut file: File| {
            file.write_all(&bytes)
                .map_err(|error| format!("Could not write profile file: {error}"))?;
            file.sync_all()
                .map_err(|error| format!("Could not flush profile file: {error}"))?;
            drop(file);
            fs::rename(&temp_path, &path)
                .map_err(|error| format!("Could not replace profile file: {error}"))?;
            Ok(())
        })(file);
        if result.is_err() {
            let _ = fs::remove_file(&temp_path);
        }
        result
    }
}

fn profile_path() -> Result<PathBuf, String> {
    let local_app_data =
        std::env::var_os("LOCALAPPDATA").ok_or_else(|| "LOCALAPPDATA is not set".to_owned())?;
    Ok(PathBuf::from(local_app_data)
        .join("Lazer")
        .join("profiles.json"))
}

fn validate_profile(profile: &Profile) -> Result<(), String> {
    validate_name(&profile.name)?;
    if !(100..=30_000).contains(&profile.dpi) {
        return Err("DPI must be between 100 and 30000".to_owned());
    }
    if profile.brightness > 100 {
        return Err("Brightness must be between 0 and 100".to_owned());
    }
    for (label, color) in [
        ("Color", Some(profile.color.as_str())),
        ("Wheel color", profile.wheel.as_deref()),
        ("Logo color", profile.logo.as_deref()),
    ] {
        if let Some(color) = color
            && (color.len() != 7
                || !color.starts_with('#')
                || !color[1..].bytes().all(|byte| byte.is_ascii_hexdigit()))
        {
            return Err(format!("{label} must use #RRGGBB format"));
        }
    }
    if let Some(target) = &profile.target
        && !matches!(target.as_str(), "huntsman" | "firefly" | "blade" | "all")
    {
        return Err("Target must be huntsman, firefly, blade, or all".to_owned());
    }
    Ok(())
}

fn validate_name(name: &str) -> Result<(), String> {
    if name.trim().is_empty() {
        return Err("Profile name cannot be empty".to_owned());
    }
    if name.trim() != name {
        return Err("Profile name cannot start or end with whitespace".to_owned());
    }
    if name.chars().count() > 80 {
        return Err("Profile name cannot exceed 80 characters".to_owned());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn store() -> (Profiles, PathBuf) {
        let id = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("lazer-profiles-{}-{id}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("profiles.json");
        (
            Profiles {
                items: Vec::new(),
                path: Some(path.clone()),
            },
            path,
        )
    }

    fn profile(name: &str) -> Profile {
        Profile {
            name: name.into(),
            dpi: 800,
            brightness: 50,
            color: "#12aBcF".into(),
            wheel: None,
            logo: None,
            target: None,
            vivid: false,
        }
    }

    #[test]
    fn validates_profile_fields() {
        assert!(validate_profile(&profile("Desk")).is_ok());
        let mut invalid = profile("Desk");
        invalid.dpi = 99;
        assert!(validate_profile(&invalid).is_err());
        invalid = profile("Desk");
        invalid.brightness = 101;
        assert!(validate_profile(&invalid).is_err());
        invalid = profile("Desk");
        invalid.color = "red".into();
        assert!(validate_profile(&invalid).is_err());
        invalid = profile(" ");
        assert!(validate_profile(&invalid).is_err());
    }

    #[test]
    fn no_op_changes_never_touch_storage() {
        let (mut profiles, path) = store();
        profiles.delete("Missing", None).unwrap();
        assert!(!path.exists());
        profiles.save(profile("Desk")).unwrap();
        // A hard link exposes even a byte-identical atomic replacement.
        let original = path.with_extension("original");
        fs::hard_link(&path, &original).unwrap();
        profiles.save(profile("Desk")).unwrap();
        profiles.delete("Missing", None).unwrap();
        fs::write(&original, b"marker").unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"marker");
        fs::remove_file(original).unwrap();
        fs::remove_file(&path).unwrap();
        fs::remove_dir(path.parent().unwrap()).unwrap();
    }

    #[test]
    fn crud_persists_and_reloads() {
        let (mut profiles, path) = store();
        profiles.save(profile("Desk")).unwrap();
        let mut changed = profile("Desk");
        changed.dpi = 1600;
        profiles.save(changed).unwrap();
        profiles.save(profile("Game")).unwrap();
        let mut loaded = Profiles::load_from(path.clone()).unwrap();
        assert_eq!(loaded.items().len(), 2);
        assert_eq!(loaded.items()[0].dpi, 1600);
        loaded.delete("Desk", None).unwrap();
        let reloaded = Profiles::load_from(path.clone()).unwrap();
        assert_eq!(reloaded.items().len(), 1);
        assert_eq!(reloaded.items()[0].name, "Game");
        fs::remove_file(&path).unwrap();
        fs::remove_dir(path.parent().unwrap()).unwrap();
    }

    #[test]
    fn reads_legacy_profiles_without_optional_colors() {
        let legacy =
            r##"{"items":[{"name":"Legacy","dpi":800,"brightness":50,"color":"#12aBcF"}]}"##;
        let profiles: Profiles = serde_json::from_str(legacy).unwrap();
        assert_eq!(profiles.items()[0].wheel, None);
        assert_eq!(profiles.items()[0].logo, None);
        assert_eq!(profiles.items()[0].target, None);
    }

    #[test]
    fn optional_colors_round_trip_and_validate() {
        let (mut profiles, path) = store();
        let mut item = profile("Lighting");
        item.wheel = Some("#123456".into());
        item.logo = Some("#ABCDEF".into());
        item.vivid = true;
        profiles.save(item.clone()).unwrap();
        let loaded = Profiles::load_from(path.clone()).unwrap();
        assert_eq!(loaded.items()[0], item);
        item.logo = Some("blue".into());
        assert!(validate_profile(&item).is_err());
        fs::remove_file(&path).unwrap();
        fs::remove_dir(path.parent().unwrap()).unwrap();
    }

    #[test]
    fn optional_target_round_trips_and_validates() {
        let (mut profiles, path) = store();
        let mut item = profile("Targeted");
        item.target = Some("firefly".into());
        profiles.save(profile("Targeted")).unwrap();
        profiles.save(item.clone()).unwrap();
        let mut loaded = Profiles::load_from(path.clone()).unwrap();
        assert_eq!(loaded.items(), &[profile("Targeted"), item.clone()]);
        loaded.delete("Targeted", Some("firefly")).unwrap();
        assert_eq!(loaded.items(), &[profile("Targeted")]);
        item.target = Some("unknown".into());
        assert!(validate_profile(&item).is_err());
        fs::remove_file(&path).unwrap();
        fs::remove_dir(path.parent().unwrap()).unwrap();
    }
}
