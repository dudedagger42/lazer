//! Named lighting layers. None is transparent, Some(0) is black.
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
type Library = BTreeMap<String, Vec<Layer>>;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Layer {
    pub colors: Vec<Option<u32>>,
    pub effect: usize,
    pub visible: bool,
    pub speed: u32,
    pub width: u32,
    pub angle: u32,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields, untagged)]
enum Scene {
    Studio { name: String, layers: Vec<Layer> },
    Legacy { name: String, colors: Colors },
}

// Match the row and column grouping used by the original HID frames.
pub fn expand(colors: Colors) -> Vec<u32> {
    let mut pixels = Vec::with_capacity(312);
    pixels.extend(colors[0]);
    for row in 0..9 {
        let zone = match row {
            0..=5 => 0,
            6 | 7 => 1,
            _ => 2,
        };
        pixels.extend([colors[1][zone]; 22]);
    }
    for color in colors[2] {
        pixels.extend([color; 5]);
    }
    for _ in 0..6 {
        pixels.extend((0..16).map(|col| colors[3][col * 3 / 16]));
    }
    pixels
}

fn legacy(colors: Colors) -> Layer {
    Layer {
        colors: expand(colors).into_iter().map(Some).collect(),
        effect: 0,
        visible: true,
        speed: 50,
        width: 80,
        angle: 75,
    }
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

fn check_layers(layers: &[Layer]) -> Result<()> {
    if !(1..=8).contains(&layers.len()) {
        return Err("Use one to eight layers.".into());
    }
    for layer in layers {
        if layer.colors.len() != 312 || layer.colors.iter().flatten().any(|&c| c > 0xffffff) {
            return Err("Expected 312 RGB or transparent pixels per layer.".into());
        }
        if !(10..=400).contains(&layer.width)
            || layer.angle >= 360
            || layer.effect > 5
            || !(1..=100).contains(&layer.speed)
        {
            return Err("Invalid scene effect or speed.".into());
        }
    }
    Ok(())
}

pub(crate) fn read(path: &Path) -> Result<Library> {
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Library::new()),
        Err(e) => return Err(format!("Cannot read scenes: {e}")),
    };
    let scenes: Vec<Scene> =
        serde_json::from_slice(&bytes).map_err(|e| format!("Cannot parse scenes: {e}"))?;
    let mut library = Library::new();
    for scene in scenes {
        let (name, layers) = match scene {
            Scene::Studio { name, layers } => (name, layers),
            Scene::Legacy { name, colors } => (name, vec![legacy(colors)]),
        };
        check_name(&name)?;
        check_layers(&layers)?;
        if library.insert(name, layers).is_some() {
            return Err("Duplicate names in scenes.json.".into());
        }
    }
    Ok(library)
}

fn update(path: &Path, name: &str, next: Option<&[Layer]>) -> Result<()> {
    check_name(name)?;
    if let Some(layers) = next {
        check_layers(layers)?;
    }
    let mut library = read(path)?;
    if library.get(name).map(Vec::as_slice) == next {
        return Ok(());
    }
    if let Some(layers) = next {
        library.insert(name.to_owned(), layers.to_vec());
    } else {
        library.remove(name);
    }
    let scenes: Vec<_> = library
        .into_iter()
        .map(|(name, layers)| Scene::Studio { name, layers })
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

/// The studio as it was when Lazer last closed, so the device cards show
/// what Lazer last put on the devices. Kept apart from the named scenes.
fn session_path() -> Result<PathBuf> {
    Ok(path()?.with_file_name("session.json"))
}
pub fn save_session(layers: &[Layer]) -> Result<()> {
    update(&session_path()?, "Session", Some(layers))
}
pub fn load_session() -> Option<Vec<Layer>> {
    read(&session_path().ok()?).ok()?.remove("Session")
}
pub fn names() -> Result<Vec<String>> {
    Ok(read(&path()?)?.into_keys().collect())
}

pub fn load(name: &str) -> Result<Vec<Layer>> {
    check_name(name)?;
    read(&path()?)?
        .remove(name)
        .ok_or_else(|| "Scene not found.".into())
}

pub fn save(name: &str, layers: &[Layer]) -> Result<()> {
    update(&path()?, name, Some(layers))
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
    fn saved_wave_restores_the_marquee_on_reopen() {
        let p = test_path();
        let mut e = crate::editor::Editor::new();
        e.add(2).unwrap();
        for i in crate::canvas::hit((398, 315, 453, 341), 100, (0, 0)) {
            e.selected[i] = true;
        }
        e.include();
        e.assign(Some(0x7138ff));
        // A small marquee over the keyboard: a few keys, nothing on other devices.
        assert!((2..=40).contains(&e.count()), "{} keys", e.count());
        assert!(
            e.selected
                .iter()
                .enumerate()
                .all(|(i, &s)| !s || (3..201).contains(&i))
        );
        update(&p, "Keys", Some(&e.doc.layers)).unwrap();
        let mut reopened = crate::editor::Editor::new();
        reopened.doc.layers = read(&p).unwrap().remove("Keys").unwrap();
        reopened.recall();
        assert_eq!(reopened.selected, e.selected);
        reopened.doc.active = 1;
        reopened.recall();
        assert_ne!(reopened.selected, e.selected);
        reopened.doc.active = 0;
        reopened.recall();
        assert_eq!(reopened.selected, e.selected);
        fs::remove_file(p).unwrap();
    }

    #[test]
    fn scene_roundtrip_and_no_rewrites() {
        let p = test_path();
        let mut colors = vec![legacy([[0; 3]; 4]), legacy([[1; 3]; 4])];
        colors[1].colors[2] = None;
        colors[1].visible = false;
        colors[1].effect = 5;
        update(&p, "First", None).unwrap();
        assert!(!p.exists());
        update(&p, "First", Some(&colors)).unwrap();
        update(&p, "Other", Some(&[legacy([[1; 3]; 4])])).unwrap();
        assert_eq!(read(&p).unwrap()["First"], colors);
        let mut bytes = fs::read(&p).unwrap();
        bytes.push(b' ');
        fs::write(&p, &bytes).unwrap();
        update(&p, "First", Some(&colors)).unwrap();
        update(&p, "Absent", None).unwrap();
        assert_eq!(fs::read(&p).unwrap(), bytes);
        update(&p, "Other", None).unwrap();
        colors[0].colors[0] = Some(0xffffff);
        update(&p, "First", Some(&colors)).unwrap();
        assert_eq!(read(&p).unwrap(), Library::from([("First".into(), colors)]));
        fs::remove_file(p).unwrap();
    }

    #[test]
    fn reject_invalid_input_and_preserve_malformed_scenes() {
        let p = test_path();
        assert!(update(&p, "", Some(&[legacy([[0; 3]; 4])])).is_err());
        assert!(update(&p, "Scene", Some(&[legacy([[0x1000000; 3]; 4])])).is_err());
        assert!(!p.exists());
        fs::write(&p, b"[{").unwrap();
        assert!(update(&p, "Scene", Some(&[legacy([[0; 3]; 4])])).is_err());
        assert_eq!(fs::read(&p).unwrap(), b"[{");
        fs::remove_file(p).unwrap();
    }

    #[test]
    fn reads_legacy_without_rewriting() {
        let p = test_path();
        let old = br#"[{"name":"old","colors":[[0,1,2],[3,4,5],[6,7,8],[9,10,11]]}]"#;
        fs::write(&p, old).unwrap();
        let library = read(&p).unwrap();
        let layer = &library["old"][0];
        for i in [
            0, 1, 2, 3, 134, 135, 178, 179, 200, 201, 205, 206, 210, 211, 215, 216, 221, 222, 226,
            227, 231, 311,
        ] {
            let expected = match i {
                0..=2 => i,
                3..=134 => 3,
                135..=178 => 4,
                179..=200 => 5,
                201..=205 => 6,
                206..=210 => 7,
                211..=215 => 8,
                216..=221 => 9,
                222..=226 => 10,
                _ => 11,
            };
            assert_eq!(layer.colors[i], Some(expected as u32));
        }
        update(&p, "old", Some(&library["old"])).unwrap();
        assert_eq!(fs::read(&p).unwrap(), old);
        fs::remove_file(p).unwrap();
    }
    #[test]
    fn validates_layers() {
        let mut l = legacy([[0; 3]; 4]);
        assert!(check_layers(&[]).is_err());
        assert!(check_layers(&vec![l.clone(); 9]).is_err());
        for (effect, speed) in [(6, 50), (0, 0), (1, 101)] {
            l.effect = effect;
            l.speed = speed;
            assert!(check_layers(std::slice::from_ref(&l)).is_err());
        }
        l.speed = 1;
        l.colors.pop();
        assert!(check_layers(&[l]).is_err());
    }
}
