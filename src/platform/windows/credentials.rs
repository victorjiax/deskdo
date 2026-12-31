use super::to_wide_null;
use crate::google::auth::StoredTokens;
use std::ptr::null_mut;
use windows_sys::Win32::Security::Credentials::{
    CredDeleteW, CredFree, CredReadW, CredWriteW, CREDENTIALW, CRED_PERSIST_LOCAL_MACHINE,
    CRED_TYPE_GENERIC,
};

const CRED_TARGET_NAME: &str = "DeskDo:google_oauth_tokens";
const CRED_USER_NAME: &str = "DeskDoGoogleAccount";

fn save_tokens_to_target(
    target_name: &str,
    user_name: &str,
    tokens: &StoredTokens,
) -> Result<(), String> {
    let mut target = to_wide_null(target_name);
    let mut user = to_wide_null(user_name);
    let mut blob = serde_json::to_vec(tokens).map_err(|e| e.to_string())?;

    let cred = CREDENTIALW {
        Flags: 0,
        Type: CRED_TYPE_GENERIC,
        TargetName: target.as_mut_ptr(),
        Comment: null_mut(),
        LastWritten: windows_sys::Win32::Foundation::FILETIME {
            dwLowDateTime: 0,
            dwHighDateTime: 0,
        },
        CredentialBlobSize: blob.len() as u32,
        CredentialBlob: blob.as_mut_ptr(),
        Persist: CRED_PERSIST_LOCAL_MACHINE,
        AttributeCount: 0,
        Attributes: null_mut(),
        TargetAlias: null_mut(),
        UserName: user.as_mut_ptr(),
    };

    let ok = unsafe { CredWriteW(&cred, 0) };
    if ok == 0 {
        return Err("CredWriteW failed to store credentials in Windows Credential Manager".into());
    }
    Ok(())
}

fn load_tokens_from_target(target_name: &str) -> Result<Option<StoredTokens>, String> {
    let target = to_wide_null(target_name);
    let mut cred_ptr: *mut CREDENTIALW = null_mut();
    let ok = unsafe { CredReadW(target.as_ptr(), CRED_TYPE_GENERIC, 0, &mut cred_ptr) };
    if ok == 0 || cred_ptr.is_null() {
        return Ok(None);
    }

    let result = unsafe {
        let cred = &*cred_ptr;
        if cred.CredentialBlob.is_null() || cred.CredentialBlobSize == 0 {
            Ok(None)
        } else {
            let slice =
                std::slice::from_raw_parts(cred.CredentialBlob, cred.CredentialBlobSize as usize);
            serde_json::from_slice::<StoredTokens>(slice)
                .map(Some)
                .map_err(|e| e.to_string())
        }
    };

    unsafe { CredFree(cred_ptr.cast()) };
    result
}

fn delete_tokens_from_target(target_name: &str) -> Result<(), String> {
    let target = to_wide_null(target_name);
    unsafe {
        let _ = CredDeleteW(target.as_ptr(), CRED_TYPE_GENERIC, 0);
    }
    Ok(())
}

/// Stores Google OAuth tokens encrypted in Windows Credential Manager (DPAPI),
/// matching DeskCal's privacy model (no plaintext tokens on disk).
pub fn save_oauth_tokens(tokens: &StoredTokens) -> Result<(), String> {
    save_tokens_to_target(CRED_TARGET_NAME, CRED_USER_NAME, tokens)
}

pub fn load_oauth_tokens() -> Result<Option<StoredTokens>, String> {
    load_tokens_from_target(CRED_TARGET_NAME)
}

pub fn delete_oauth_tokens() -> Result<(), String> {
    delete_tokens_from_target(CRED_TARGET_NAME)
}

const DAV_CRED_TARGET: &str = "DeskDo:dav_password";
const DAV_CRED_USER: &str = "DeskDoDavAccount";

/// Stores WebDAV/CalDAV app password encrypted in Windows Credential Manager (DPAPI).
pub fn save_dav_password(password: &str) -> Result<(), String> {
    if password.is_empty() {
        return delete_dav_password();
    }
    let mut target = to_wide_null(DAV_CRED_TARGET);
    let mut user = to_wide_null(DAV_CRED_USER);
    let mut blob = password.as_bytes().to_vec();

    let cred = CREDENTIALW {
        Flags: 0,
        Type: CRED_TYPE_GENERIC,
        TargetName: target.as_mut_ptr(),
        Comment: null_mut(),
        LastWritten: windows_sys::Win32::Foundation::FILETIME {
            dwLowDateTime: 0,
            dwHighDateTime: 0,
        },
        CredentialBlobSize: blob.len() as u32,
        CredentialBlob: blob.as_mut_ptr(),
        Persist: CRED_PERSIST_LOCAL_MACHINE,
        AttributeCount: 0,
        Attributes: null_mut(),
        TargetAlias: null_mut(),
        UserName: user.as_mut_ptr(),
    };

    let ok = unsafe { CredWriteW(&cred, 0) };
    if ok == 0 {
        return Err("CredWriteW failed to store DAV password".into());
    }
    Ok(())
}

pub fn load_dav_password() -> Result<Option<String>, String> {
    let target = to_wide_null(DAV_CRED_TARGET);
    let mut cred_ptr: *mut CREDENTIALW = null_mut();
    let ok = unsafe { CredReadW(target.as_ptr(), CRED_TYPE_GENERIC, 0, &mut cred_ptr) };
    if ok == 0 || cred_ptr.is_null() {
        return Ok(None);
    }
    let result = unsafe {
        let cred = &*cred_ptr;
        if cred.CredentialBlob.is_null() || cred.CredentialBlobSize == 0 {
            Ok(None)
        } else {
            let slice =
                std::slice::from_raw_parts(cred.CredentialBlob, cred.CredentialBlobSize as usize);
            Ok(Some(String::from_utf8_lossy(slice).to_string()))
        }
    };
    unsafe { CredFree(cred_ptr.cast()) };
    result
}

pub fn delete_dav_password() -> Result<(), String> {
    delete_tokens_from_target(DAV_CRED_TARGET)
}

