use crate::trouble::Result;
use std::path::Path;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::LocalFree;
use windows_sys::Win32::Security::Cryptography::{CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData};

fn blob(data: &[u8]) -> Option<CRYPT_INTEGER_BLOB> {
    Some(CRYPT_INTEGER_BLOB { cbData: data.len().try_into().ok()?, pbData: data.as_ptr().cast_mut() })
}

fn taken(out: CRYPT_INTEGER_BLOB) -> Vec<u8> {
    unsafe {
        let data = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
        LocalFree(out.pbData.cast());
        data
    }
}

pub fn shut(data: &[u8]) -> Option<Vec<u8>> {
    let (from, mut out) = (blob(data)?, CRYPT_INTEGER_BLOB { cbData: 0, pbData: null_mut() });
    let done = unsafe { CryptProtectData(&from, null(), null(), null(), null(), CRYPTPROTECT_UI_FORBIDDEN, &mut out) };
    (done != 0 && !out.pbData.is_null()).then(|| taken(out))
}

pub fn open(data: &[u8]) -> Option<Vec<u8>> {
    let (from, mut out) = (blob(data)?, CRYPT_INTEGER_BLOB { cbData: 0, pbData: null_mut() });
    let done = unsafe { CryptUnprotectData(&from, null_mut(), null(), null(), null(), CRYPTPROTECT_UI_FORBIDDEN, &mut out) };
    (done != 0 && !out.pbData.is_null()).then(|| taken(out))
}

pub fn write(path: &Path, data: &[u8]) -> Result<()> {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let part = path.with_added_extension("part");
    std::fs::write(&part, data)?;
    Ok(std::fs::rename(&part, path)?)
}

#[cfg(test)]
mod tests {
    #[test]
    fn locks_and_opens() {
        let shut = super::shut(b"geheim").unwrap();
        assert!(!shut.windows(6).any(|part| part == b"geheim"));
        assert_eq!(super::open(&shut).unwrap(), b"geheim");
        assert_eq!(super::open(b"nonsense"), None);
    }
}
