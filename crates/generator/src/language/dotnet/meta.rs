//! The `.meta` files that Unity keeps next to every asset. Unity does not write
//! them into an installed package, and ignores an asset without one.

use std::{fs, io, path::Path};

use md5::{Digest, Md5};

use crate::{Error, Result};

const SCRIPT: &str = "MonoImporter:
  externalObjects: {}
  serializedVersion: 2
  defaultReferences: []
  executionOrder: 0
  icon: {instanceID: 0}
";

/// A plugin in JavaScript, which only builds for WebGL can use.
const PLUGIN: &str = "PluginImporter:
  externalObjects: {}
  serializedVersion: 2
  iconMap: {}
  executionOrder: {}
  defineConstraints: []
  isPreloaded: 0
  isOverridable: 0
  isExplicitlyReferenced: 0
  validateReferences: 1
  platformData:
  - first:
      Any:
    second:
      enabled: 0
      settings: {}
  - first:
      Editor: Editor
    second:
      enabled: 0
      settings:
        DefaultValueInitialized: true
  - first:
      WebGL: WebGL
    second:
      enabled: 1
      settings: {}
";

const FOLDER: &str = "folderAsset: yes
DefaultImporter:
  externalObjects: {}
";

const OTHER: &str = "DefaultImporter:
  externalObjects: {}
";

/// Writes the `.meta` of every asset in a directory that has none. `prefix` is
/// the path of the directory in the package, which the ID of an asset is made
/// from so that it stays the same between releases.
pub fn write(directory: &Path, prefix: &str) -> Result<()> {
    let failed = |source| Error::File { path: directory.to_owned(), source };
    let entries = fs::read_dir(directory).and_then(Iterator::collect::<io::Result<Vec<_>>>).map_err(failed)?;

    for entry in entries {
        let name = entry.file_name().to_string_lossy().into_owned();
        // Unity does not import what is hidden or ends with a tilde.
        if name.starts_with('.') || name.ends_with('~') {
            continue;
        }

        let asset = format!("{prefix}{name}");
        let is_directory = entry.file_type().map_err(failed)?.is_dir();
        let path = directory.join(format!("{name}.meta"));
        if !name.ends_with(".meta") && !path.exists() {
            fs::write(&path, contents(&asset, is_directory)).map_err(|source| Error::File { path, source })?;
        }
        if is_directory {
            write(&entry.path(), &format!("{asset}/"))?;
        }
    }
    Ok(())
}

fn contents(asset: &str, is_directory: bool) -> String {
    let extension = asset.rsplit_once('.').map(|(_, extension)| extension.to_ascii_lowercase());
    let importer = match extension.as_deref() {
        _ if is_directory => FOLDER,
        Some("cs") => SCRIPT,
        Some("jslib") => PLUGIN,
        _ => OTHER,
    };
    let id: String = Md5::digest(asset).iter().map(|byte| format!("{byte:02x}")).collect();
    format!("fileFormatVersion: 2\nguid: {id}\n{importer}  userData:\n  assetBundleName:\n  assetBundleVariant:\n")
}
