//! New versions of the app, from the releases of its repository.
//!
//! A release has a file, `update.json`, with the text of a manifest and its Ed25519 signature.
//! Nothing in the manifest is read before the signature is checked, and a package is used only
//! when its size and SHA-256 are the manifest's. `tools/sign-release.cjs` writes the file.

mod place;
mod release;

pub use place::{
    Swap, WORK, contents, only_one, remove_program, unpack, unpack_bytes, wait_for_end,
};
pub use release::{
    Lang, MAX_FEED_BYTES, Package, RELEASES_PAGE, REPOSITORIES, Release, check, download, here,
    key, read,
};
