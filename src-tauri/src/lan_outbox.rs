//! One recoverable operation per room. The invitation is never persisted.
//! The room token is random, and only the original invitation can reopen the journal.
use ring::{
    aead, hkdf,
    rand::{SecureRandom, SystemRandom},
};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
};

pub type Pending = (String, Value, u64);
const DOMAIN: &[u8] = b"BetterPDF LAN outbox v1";
const LIMIT: u64 = 256 * 1024 + 64;
const SAVE_ERROR: &str = "Cannot save the pending collaboration edit. Check device storage.";
const READ_ERROR: &str = "Cannot authenticate the pending collaboration edit. Original retained.";

pub struct Outbox {
    file: PathBuf,
    key: aead::LessSafeKey,
    _guard: fs::File,
}

impl Outbox {
    pub fn open(root: &Path, token: &str, certificate: &str) -> Result<Self, String> {
        let dir = root.join("outbox");
        crate::recovery::directory(root)?;
        crate::recovery::directory(&dir)?;
        let mut id = Sha256::new();
        id.update(DOMAIN);
        id.update(certificate.as_bytes());
        let file = dir.join(format!("{:x}.sealed", id.finalize()));
        let lock = file.with_extension("lock");
        if fs::symlink_metadata(&lock).is_ok_and(|m| !m.is_file() || !crate::recovery::plain(&m)) {
            return Err(READ_ERROR.into());
        }
        let guard = fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(lock)
            .map_err(|_| SAVE_ERROR)?;
        // Android's std file locking can return Unsupported even for a fresh
        // room. Use a nonblocking, descriptor-scoped exclusive lock there.
        // Keep the descriptor alive in Outbox until the session is dropped.
        #[cfg(target_os = "android")]
        rustix::fs::flock(&guard, rustix::fs::FlockOperation::NonBlockingLockExclusive)
            .map_err(|error| {
                if error == rustix::io::Errno::AGAIN {
                    "This room is already open on this device"
                } else {
                    SAVE_ERROR
                }
            })?;
        #[cfg(not(target_os = "android"))]
        guard
            .try_lock()
            .map_err(|_| "This room is already open on this device")?;
        let salt = hkdf::Salt::new(hkdf::HKDF_SHA256, DOMAIN);
        let prk = salt.extract(token.as_bytes());
        let context = [certificate.as_bytes()];
        let material = prk
            .expand(&context, &aead::AES_256_GCM)
            .map_err(|_| SAVE_ERROR)?;
        let key = aead::LessSafeKey::new(material.into());
        Ok(Self {
            file,
            key,
            _guard: guard,
        })
    }

    pub fn save(&self, pending: &Pending, rejected: bool) -> Result<(), String> {
        let mut bytes = serde_json::to_vec(&(pending, rejected)).map_err(|_| SAVE_ERROR)?;
        if bytes.len() > 256 * 1024 {
            return Err("Collaboration message is too large".into());
        }
        let mut nonce = [0u8; aead::NONCE_LEN];
        SystemRandom::new()
            .fill(&mut nonce)
            .map_err(|_| SAVE_ERROR)?;
        self.key
            .seal_in_place_append_tag(
                aead::Nonce::assume_unique_for_key(nonce),
                aead::Aad::from(DOMAIN),
                &mut bytes,
            )
            .map_err(|_| SAVE_ERROR)?;
        let dir = self.file.parent().ok_or(SAVE_ERROR)?;
        let mut staged = tempfile::NamedTempFile::new_in(dir).map_err(|_| SAVE_ERROR)?;
        staged
            .write_all(&nonce)
            .and_then(|_| staged.write_all(&bytes))
            .and_then(|_| staged.as_file().sync_all())
            .map_err(|_| SAVE_ERROR)?;
        staged.persist(&self.file).map_err(|_| SAVE_ERROR)?;
        crate::recovery::sync_directory(dir)
    }

    pub fn load(&self) -> Result<Option<(Pending, bool)>, String> {
        match fs::symlink_metadata(&self.file) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Ok(m) if m.is_file() && crate::recovery::plain(&m) && m.len() <= LIMIT => (),
            _ => return Err(READ_ERROR.into()),
        }
        let mut input = fs::File::open(&self.file).map_err(|_| READ_ERROR)?;
        let mut nonce = [0u8; aead::NONCE_LEN];
        input.read_exact(&mut nonce).map_err(|_| READ_ERROR)?;
        let mut data = Vec::new();
        input
            .take(LIMIT)
            .read_to_end(&mut data)
            .map_err(|_| READ_ERROR)?;
        let plain = self
            .key
            .open_in_place(
                aead::Nonce::assume_unique_for_key(nonce),
                aead::Aad::from(DOMAIN),
                &mut data,
            )
            .map_err(|_| READ_ERROR)?;
        serde_json::from_slice(plain)
            .map(Some)
            .map_err(|_| READ_ERROR.into())
    }

    pub fn clear(&self) -> Result<(), String> {
        match fs::remove_file(&self.file) {
            Ok(()) => crate::recovery::sync_directory(self.file.parent().ok_or(SAVE_ERROR)?),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                crate::recovery::sync_directory(self.file.parent().ok_or(SAVE_ERROR)?)
            }
            _ => Err(SAVE_ERROR.into()),
        }
    }
}
