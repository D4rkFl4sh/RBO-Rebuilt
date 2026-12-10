use std::{fs::File, io::Read, path::Path};

use sha2::{Digest, Sha256};

pub(crate) fn read_bounded(path: &Path, max: u64) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    File::open(path)
        .and_then(|file| file.take(max + 1).read_to_end(&mut bytes))
        .map_err(|err| format!("{}: {err}", path.display()))?;
    if bytes.len() as u64 > max {
        return Err(format!("{} exceeds {max} bytes", path.display()));
    }
    Ok(bytes)
}

#[cfg(windows)]
pub(crate) fn verify(public_key: &[u8], signature: &[u8], message: &[u8]) -> Result<(), String> {
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::Security::Cryptography::{
        BCryptCloseAlgorithmProvider, BCryptDestroyKey, BCryptImportKeyPair,
        BCryptOpenAlgorithmProvider, BCryptVerifySignature, BCRYPT_ECCPUBLIC_BLOB,
        BCRYPT_ECDSA_P256_ALGORITHM, BCRYPT_ECDSA_PUBLIC_P256_MAGIC,
    };

    let public_header = [
        BCRYPT_ECDSA_PUBLIC_P256_MAGIC.to_le_bytes(),
        32u32.to_le_bytes(),
    ]
    .concat();
    if public_key.len() != 72 || !public_key.starts_with(&public_header) || signature.len() != 64 {
        return Err("Expected a P-256 public key blob and raw 64-byte signature".into());
    }
    let digest = Sha256::digest(message);
    let mut algorithm = null_mut();
    // SAFETY: CNG receives valid pointers to live fixed-format inputs and
    // writes handles to initialized locals. All acquired handles are closed.
    unsafe {
        if BCryptOpenAlgorithmProvider(&mut algorithm, BCRYPT_ECDSA_P256_ALGORITHM, null(), 0) != 0
        {
            return Err("Could not open the Windows ECDSA provider".into());
        }
        let mut key = null_mut();
        let imported = BCryptImportKeyPair(
            algorithm,
            null_mut(),
            BCRYPT_ECCPUBLIC_BLOB,
            &mut key,
            public_key.as_ptr(),
            public_key.len() as u32,
            0,
        );
        let verified = if imported == 0 {
            let status = BCryptVerifySignature(
                key,
                null(),
                digest.as_ptr(),
                digest.len() as u32,
                signature.as_ptr(),
                signature.len() as u32,
                0,
            );
            BCryptDestroyKey(key);
            status == 0
        } else {
            false
        };
        BCryptCloseAlgorithmProvider(algorithm, 0);
        if verified {
            Ok(())
        } else {
            Err("Update manifest signature is invalid".into())
        }
    }
}

#[cfg(not(windows))]
pub(crate) fn verify(_: &[u8], _: &[u8], _: &[u8]) -> Result<(), String> {
    Err("Update signature verification targets Windows".into())
}
