use crate::program::{Version, version};
use std::path::{Path, PathBuf};

/// The oldest that runs our hooks.
const MINIMUM: Version = Version(18, 0, 0);

/// Finds Node.js in `folders` or in the version managers under `home`. Hooks need the full path,
/// as agents run them with a short `PATH`.
pub fn find(home: &Path, folders: &[PathBuf]) -> Option<PathBuf> {
    // fnm gives each terminal its own folder, gone with it.
    let lasting = |folder: &&PathBuf| !folder.iter().any(|part| part == "fnm_multishells");
    let direct = folders.iter().filter(lasting);
    let direct = direct.map(|folder| folder.join("node"));
    let managed = [
        (".nvm/versions/node", "bin/node"),
        (".local/share/fnm/node-versions", "installation/bin/node"),
        (".fnm/node-versions", "installation/bin/node"),
        (".asdf/installs/nodejs", "bin/node"),
        (".local/share/mise/installs/node", "bin/node"),
    ];
    let managed = managed.into_iter().flat_map(|(root, program)| {
        let versions = newest_first(&home.join(root)).into_iter();
        versions.map(move |folder| folder.join(program))
    });
    direct
        .chain([home.join(".volta/bin/node")])
        .chain(managed)
        .filter(|program| program.is_file())
        .find(|program| version(program, folders).is_some_and(|version| version >= MINIMUM))
}

fn newest_first(root: &Path) -> Vec<PathBuf> {
    let folders = std::fs::read_dir(root).into_iter().flatten().flatten();
    let mut versions: Vec<_> = folders
        .filter_map(|folder| {
            let version = Version::find(&folder.file_name().to_string_lossy())?;
            Some((version, folder.path()))
        })
        .collect();
    versions.sort_by(|a, b| b.cmp(a));
    versions.into_iter().map(|(_, path)| path).collect()
}
