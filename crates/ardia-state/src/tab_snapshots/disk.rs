use crate::{DataDir, PersistError};
use sha2::Digest;
use std::sync::Arc;

const MAGIC_AND_VERSION: [u8; 6] = *b"ARTSv1";
pub const HEADER_LEN: usize = 38;

pub trait SnapshotDisk {
    fn read(&self, name: &str, max_bytes: usize) -> Option<Arc<[u8]>>;
    fn write(&self, name: &str, picture: &[u8]) -> bool;
    fn remove(&self, name: &str) -> bool;
    fn sweep(&self, keep: &[String]);
}

fn digest(name: &str, picture: &[u8]) -> [u8; 32] {
    let mut hash = sha2::Sha256::new();
    hash.update(name.as_bytes());
    hash.update([0]);
    hash.update(picture);
    hash.finalize().into()
}

pub(super) fn parse(bytes: &[u8]) -> Option<(&[u8; 32], &[u8])> {
    let (magic, rest) = bytes.split_first_chunk::<6>()?;
    let (digest, picture) = rest.split_first_chunk::<32>()?;
    (*magic == MAGIC_AND_VERSION && !picture.is_empty()).then_some((digest, picture))
}

impl SnapshotDisk for DataDir {
    fn read(&self, name: &str, max_bytes: usize) -> Option<Arc<[u8]>> {
        let bytes = DataDir::read(self, name, max_bytes).ok().flatten()?;
        let (expected, picture) = parse(&bytes)?;
        (digest(name, picture) == *expected).then(|| picture.into())
    }

    fn write(&self, name: &str, picture: &[u8]) -> bool {
        let digest = digest(name, picture);
        let bytes = [MAGIC_AND_VERSION.as_slice(), &digest, picture].concat();
        self.write_atomic(name, &bytes).is_ok()
    }

    fn remove(&self, name: &str) -> bool {
        matches!(
            DataDir::remove(self, name),
            Ok(_) | Err(PersistError::Fenced)
        )
    }

    fn sweep(&self, keep: &[String]) {
        let _ = self.fence().commit(|| {
            for entry in std::fs::read_dir(self.root())?.flatten() {
                if !keep.iter().any(|name| entry.file_name() == name.as_str()) {
                    let _ = std::fs::remove_file(entry.path());
                }
            }
            Ok(())
        });
    }
}
