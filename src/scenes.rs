//! Local studio scenes. Device rows follow TARGETS[..4], columns follow each
//! device's zone order. Store exact Windows COLORREFs, including black.
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::Write,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

pub type Colors = [[u32; 3]; 4];
type Result<T> = std::result::Result<T, String>;
type Library = BTreeMap<String, Colors>;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Scene {
    name: String,
    colors: Colors,
}

fn path() -> Result<PathBuf> {
    let root = std::env::var_os("LOCALAPPDATA").ok_or("LOCALAPPDATA is not set")?;
    Ok(PathBuf::from(root).join("Lazer").join("scenes.json"))
}

fn check_name(name: &str) -> Result<()> {
    if name.is_empty()
        || name.trim() != name
        || name.chars().any(char::is_control)
        || name.chars().count() > 80
    {
        return Err(
            "Use 1 to 80 characters without leading or trailing spaces for the scene name.".into(),
        );
    }
    Ok(())
}

fn check_colors(colors: &Colors) -> Result<()> {
    if colors.iter().flatten().any(|&c| c > 0xffffff) {
        return Err("Scene colors must be 24-bit RGB.".into());
    }
    Ok(())
}

fn read(path: &Path) -> Result<Library> {
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Library::new()),
        Err(e) => return Err(format!("Cannot read scenes: {e}")),
    };
    let scenes: Vec<Scene> =
        serde_json::from_slice(&bytes).map_err(|e| format!("Cannot parse scenes: {e}"))?;
    let mut library = Library::new();
    for Scene { name, colors } in scenes {
        check_name(&name)?;
        check_colors(&colors)?;
        if library.insert(name, colors).is_some() {
            return Err("Duplicate names in scenes.json.".into());
        }
    }
    Ok(library)
}

fn update(path: &Path, name: &str, next: Option<Colors>) -> Result<()> {
    check_name(name)?;
    if let Some(colors) = &next {
        check_colors(colors)?;
    }
    let mut library = read(path)?;
    if library.get(name).copied() == next {
        return Ok(());
    }
    if let Some(colors) = next {
        library.insert(name.to_owned(), colors);
    } else {
        library.remove(name);
    }
    let scenes: Vec<_> = library
        .into_iter()
        .map(|(name, colors)| Scene { name, colors })
        .collect();
    let bytes = serde_json::to_vec(&scenes).map_err(|e| e.to_string())?;
    let dir = path.parent().ok_or("Invalid scenes path")?;
    fs::create_dir_all(dir).map_err(|e| format!("Cannot create scene directory: {e}"))?;
    static SERIAL: AtomicU64 = AtomicU64::new(0);
    let temp = dir.join(format!(
        "scenes.{}.{}.tmp",
        std::process::id(),
        SERIAL.fetch_add(1, Ordering::Relaxed)
    ));
    let mut file =
        File::create_new(&temp).map_err(|e| format!("Cannot create temporary scene file: {e}"))?;
    let written = file.write_all(&bytes).and_then(|_| file.sync_all());
    drop(file);
    if let Err(e) = written.and_then(|_| fs::rename(&temp, path)) {
        let _ = fs::remove_file(&temp);
        return Err(format!("Cannot save scenes: {e}"));
    }
    Ok(())
}

pub fn names() -> Result<Vec<String>> {
    Ok(read(&path()?)?.into_keys().collect())
}

pub fn load(name: &str) -> Result<Colors> {
    check_name(name)?;
    read(&path()?)?
        .get(name)
        .copied()
        .ok_or_else(|| "Scene not found.".into())
}

pub fn save(name: &str, colors: Colors) -> Result<()> {
    update(&path()?, name, Some(colors))
}

pub fn delete(name: &str) -> Result<()> {
    update(&path()?, name, None)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_path() -> PathBuf {
        static ID: AtomicU64 = AtomicU64::new(0);
        std::env::temp_dir().join(format!(
            "lazer-scenes-{}-{}-{}.json",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos(),
            ID.fetch_add(1, Ordering::Relaxed)
        ))
    }

    #[test]
    fn scene_roundtrip_and_no_rewrites() {
        let p = test_path();
        let mut colors = [[0; 3]; 4];
        colors[3][2] = 0xffeeaa;
        update(&p, "First", None).unwrap();
        assert!(!p.exists());
        update(&p, "First", Some(colors)).unwrap();
        update(&p, "Other", Some([[1; 3]; 4])).unwrap();
        assert_eq!(read(&p).unwrap()["First"], colors);
        let mut bytes = fs::read(&p).unwrap();
        bytes.push(b' ');
        fs::write(&p, &bytes).unwrap();
        update(&p, "First", Some(colors)).unwrap();
        update(&p, "Absent", None).unwrap();
        assert_eq!(fs::read(&p).unwrap(), bytes);
        update(&p, "Other", None).unwrap();
        colors[0][0] = 0xffffff;
        update(&p, "First", Some(colors)).unwrap();
        assert_eq!(read(&p).unwrap(), Library::from([("First".into(), colors)]));
        fs::remove_file(p).unwrap();
    }

    #[test]
    fn reject_invalid_input_and_preserve_malformed_scenes() {
        let p = test_path();
        assert!(update(&p, "", Some([[0; 3]; 4])).is_err());
        assert!(update(&p, "Scene", Some([[0x1000000; 3]; 4])).is_err());
        assert!(!p.exists());
        fs::write(&p, b"[{").unwrap();
        assert!(update(&p, "Scene", Some([[0; 3]; 4])).is_err());
        assert_eq!(fs::read(&p).unwrap(), b"[{");
        fs::remove_file(p).unwrap();
    }
}
