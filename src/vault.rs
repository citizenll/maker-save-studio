//! Only the explicitly provided Maker Bearer is retained. No cookies or browser data.
use crate::maker::Session;
use anyhow::{Context, Result, ensure};
use std::io;
use windows_sys::Win32::{Foundation::ERROR_NOT_FOUND, Security::Credentials::*};
use zeroize::{Zeroize, Zeroizing};
const TARGET: &str = "MakerSaveStudio:maker.taptap.cn:cliscore:v1";
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

pub fn load() -> Result<Option<Session>> {
    read(TARGET)
}
pub fn save(s: &Session) -> Result<()> {
    write(TARGET, s)
}
pub fn forget() -> Result<()> {
    erase(TARGET)
}
fn read(id: &str) -> Result<Option<Session>> {
    let target = wide(id);
    let mut p = std::ptr::null_mut();
    // SAFETY: the terminated target and output pointer are valid until CredReadW returns.
    if unsafe { CredReadW(target.as_ptr(), CRED_TYPE_GENERIC, 0, &mut p) } == 0 {
        let e = io::Error::last_os_error();
        if e.raw_os_error() == Some(ERROR_NOT_FOUND as i32) {
            return Ok(None);
        }
        return Err(e).context("无法打开 Windows 凭据管理器");
    }
    struct Credential(*mut CREDENTIALW);
    impl Drop for Credential {
        fn drop(&mut self) {
            // SAFETY: this allocation belongs to CredReadW and is released exactly once.
            unsafe { CredFree(self.0.cast()) }
        }
    }
    ensure!(!p.is_null(), "Windows 凭据为空");
    let owned = Credential(p);
    // SAFETY: owned keeps the credential and its blob alive.
    let c = unsafe { &*owned.0 };
    ensure!(
        c.CredentialBlobSize > 0
            && c.CredentialBlobSize <= CRED_MAX_CREDENTIAL_BLOB_SIZE
            && !c.CredentialBlob.is_null(),
        "凭据格式错误"
    );
    // SAFETY: size and pointer come from the successful read above, with exclusive access.
    let blob =
        unsafe { std::slice::from_raw_parts_mut(c.CredentialBlob, c.CredentialBlobSize as usize) };
    let result = std::str::from_utf8(blob)
        .context("凭据编码错误")
        .and_then(Session::parse);
    blob.zeroize();
    Ok(Some(result?))
}
fn write(id: &str, s: &Session) -> Result<()> {
    let mut target = wide(id);
    let mut user = wide("Maker Save Studio");
    let mut secret = Zeroizing::new(s.bearer().as_bytes().to_vec());
    ensure!(
        secret.len() <= CRED_MAX_CREDENTIAL_BLOB_SIZE as usize,
        "授权字段超过 Windows 凭据容量，请使用 Maker 存档查询 cURL"
    );
    let c = CREDENTIALW {
        Type: CRED_TYPE_GENERIC,
        TargetName: target.as_mut_ptr(),
        UserName: user.as_mut_ptr(),
        CredentialBlobSize: secret.len() as u32,
        CredentialBlob: secret.as_mut_ptr(),
        Persist: CRED_PERSIST_LOCAL_MACHINE,
        ..Default::default()
    };
    // SAFETY: target, user and secret outlive this synchronous API call; flags are zero.
    if unsafe { CredWriteW(&c, 0) } == 0 {
        return Err(io::Error::last_os_error()).context("Windows 未能保存会话");
    }
    let loaded = read(id)?.context("保存后未读取到会话")?;
    ensure!(loaded.bearer() == s.bearer(), "会话保存后验证失败");
    Ok(())
}
fn erase(id: &str) -> Result<()> {
    let target = wide(id);
    // SAFETY: target contains a terminated UTF-16 value; removes only our named credential.
    if unsafe { CredDeleteW(target.as_ptr(), CRED_TYPE_GENERIC, 0) } == 0 {
        let err = io::Error::last_os_error();
        if err.raw_os_error() != Some(ERROR_NOT_FOUND as i32) {
            return Err(err).context("Windows 未能移除会话");
        }
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn per_user_synthetic_roundtrip() -> Result<()> {
        let key = format!("MakerSaveStudio:self-test:{}", uuid::Uuid::new_v4());
        let first = Session::parse("Bearer synthetic-session-not-valid-alpha")?;
        let second = Session::parse("Bearer synthetic-session-not-valid-bravo")?;
        assert!(read(&key)?.is_none());
        write(&key, &first)?;
        assert!(read(&key)?.unwrap().bearer() == first.bearer());
        write(&key, &second)?;
        assert!(read(&key)?.unwrap().bearer() == second.bearer());
        erase(&key)?;
        assert!(read(&key)?.is_none());
        Ok(())
    }
}
