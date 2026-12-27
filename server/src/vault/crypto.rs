//! v1 = ML-KEM-768 ciphertext || 96-bit nonce || AES-256-GCM ciphertext and tag.
//! Every seal uses a newly encapsulated key. Only the server holds the private seed.
use crate::state::AppState;
use anyhow::{Context, Result, ensure};
use ml_kem::{
    Decapsulate, Encapsulate,
    ml_kem_768::{Ciphertext, DecapsulationKey},
};
use ring::aead::{AES_256_GCM, Aad, LessSafeKey, NONCE_LEN, Nonce, UnboundKey};
use ring::rand::{SecureRandom, SystemRandom};
use std::{io::Write, path::Path};
use zeroize::{Zeroize, Zeroizing};

pub(crate) struct Key(DecapsulationKey);

impl Key {
    pub async fn load(state: &AppState) -> Result<&Self> {
        state
            .vault_key
            .get_or_try_init(|| async {
                let path = std::env::var_os("BOOTS_VAULT_KEY_FILE")
                    .map(std::path::PathBuf::from)
                    .unwrap_or_else(|| state.config.data_dir.join("vault.key"));
                let empty = !sqlx::query_scalar::<_, bool>("SELECT EXISTS(SELECT 1 FROM vaults)")
                    .fetch_one(&state.pool)
                    .await?;
                tokio::task::spawn_blocking(move || Self::file(&path, empty)).await?
            })
            .await
    }

    pub(super) fn file(path: &Path, allow_create: bool) -> Result<Self> {
        let mut seed = Zeroizing::new([0u8; 64]);
        if allow_create && !path.try_exists()? {
            SystemRandom::new()
                .fill(seed.as_mut())
                .map_err(|_| anyhow::anyhow!("random seed"))?;
            let mut opts = std::fs::OpenOptions::new();
            opts.create_new(true).write(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt;
                opts.mode(0o600);
            }
            let mut file = opts.open(path)?;
            file.write_all(&seed[..])?;
            file.sync_all()?;
        } else {
            let meta = path.symlink_metadata()?;
            ensure!(meta.is_file() && meta.len() == 64, "invalid vault key file");
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                ensure!(
                    meta.permissions().mode() & 0o077 == 0,
                    "private key permissions required"
                );
            }
            std::io::Read::read_exact(&mut std::fs::File::open(path)?, &mut seed[..])?;
        }
        Ok(Self(DecapsulationKey::from_seed((*seed).into())))
    }

    pub fn seal(&self, aad: &[u8], data: &[u8]) -> Result<Vec<u8>> {
        let (ct, mut shared) = self.0.encapsulation_key().encapsulate();
        let key = UnboundKey::new(&AES_256_GCM, &shared[..]);
        shared.zeroize();
        let key = LessSafeKey::new(key.map_err(|_| anyhow::anyhow!("invalid key"))?);
        let mut nonce = [0; NONCE_LEN];
        SystemRandom::new()
            .fill(&mut nonce)
            .map_err(|_| anyhow::anyhow!("random nonce"))?;
        let mut output =
            Vec::with_capacity(ct.len() + NONCE_LEN + data.len() + AES_256_GCM.tag_len());
        output.extend_from_slice(&ct);
        output.extend_from_slice(&nonce);
        let start = output.len();
        output.extend_from_slice(data);
        let tag = key
            .seal_in_place_separate_tag(
                Nonce::assume_unique_for_key(nonce),
                Aad::from(aad),
                &mut output[start..],
            )
            .map_err(|_| anyhow::anyhow!("encryption failed"))?;
        output.extend_from_slice(tag.as_ref());
        Ok(output)
    }

    pub fn open(&self, aad: &[u8], blob: &[u8]) -> Result<Zeroizing<Vec<u8>>> {
        let (ct, rest) = blob
            .split_at_checked(Ciphertext::default().len())
            .context("short envelope")?;
        let (nonce, payload) = rest.split_at_checked(NONCE_LEN).context("missing nonce")?;
        let mut shared = self.0.decapsulate(&Ciphertext::try_from(ct)?);
        let key = UnboundKey::new(&AES_256_GCM, &shared[..]);
        shared.zeroize();
        let key = LessSafeKey::new(key.map_err(|_| anyhow::anyhow!("invalid key"))?);
        let mut output = Zeroizing::new(payload.to_vec());
        let len = key
            .open_in_place(
                Nonce::assume_unique_for_key(nonce.try_into()?),
                Aad::from(aad),
                &mut output,
            )
            .map_err(|_| anyhow::anyhow!("cannot open vault"))?
            .len();
        output.truncate(len);
        Ok(output)
    }
}
