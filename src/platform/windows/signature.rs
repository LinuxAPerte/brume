//! Digital signature of a file, checked by Windows.

use std::{ffi::c_void, fs::File, os::windows::io::AsRawHandle, path::Path};

use windows::{
    Win32::{
        Foundation::{
            GetLastError, HANDLE, HWND, TRUST_E_BAD_DIGEST, TRUST_E_NOSIGNATURE,
            TRUST_E_PROVIDER_UNKNOWN, TRUST_E_SUBJECT_FORM_UNKNOWN,
        },
        Security::{
            Cryptography::{CERT_CONTEXT, CERT_NAME_SIMPLE_DISPLAY_TYPE, CertGetNameStringW},
            WinTrust::{
                WINTRUST_ACTION_GENERIC_VERIFY_V2, WINTRUST_DATA, WINTRUST_DATA_0,
                WINTRUST_FILE_INFO, WTD_CACHE_ONLY_URL_RETRIEVAL, WTD_CHOICE_FILE,
                WTD_DISABLE_MD2_MD4, WTD_REVOKE_NONE, WTD_STATEACTION_CLOSE,
                WTD_STATEACTION_VERIFY, WTD_UI_NONE, WTHelperGetProvCertFromChain,
                WTHelperGetProvSignerFromChain, WTHelperProvDataFromStateData, WinVerifyTrustEx,
            },
        },
    },
    core::{HRESULT, PCWSTR},
};

use super::text::wide;
use crate::platform::signature::Signature;

/// Reads the signature of `file`, which will be called `name`: Windows uses the extension to know how
/// scripts are signed. Nothing is asked to the network, so a certificate revoked since then is not seen.
pub fn check(file: &Path, name: &Path) -> std::io::Result<Signature> {
    let content = File::open(file)?;
    let path = wide(&name.to_string_lossy());
    let mut subject = WINTRUST_FILE_INFO {
        cbStruct: size_of::<WINTRUST_FILE_INFO>() as u32,
        pcwszFilePath: PCWSTR(path.as_ptr()),
        hFile: HANDLE(content.as_raw_handle()),
        ..Default::default()
    };
    let mut data = WINTRUST_DATA {
        cbStruct: size_of::<WINTRUST_DATA>() as u32,
        dwUIChoice: WTD_UI_NONE,
        fdwRevocationChecks: WTD_REVOKE_NONE,
        dwUnionChoice: WTD_CHOICE_FILE,
        Anonymous: WINTRUST_DATA_0 {
            pFile: &mut subject,
        },
        dwStateAction: WTD_STATEACTION_VERIFY,
        dwProvFlags: WTD_CACHE_ONLY_URL_RETRIEVAL | WTD_DISABLE_MD2_MD4,
        ..Default::default()
    };
    let mut action = WINTRUST_ACTION_GENERIC_VERIFY_V2;
    // No window belongs to this check.
    let nobody = HWND(-1isize as *mut c_void);
    // SAFETY: `data` and what it points to outlive both calls, and the state opened by the first one is
    // read before the second one closes it.
    unsafe {
        let status = HRESULT(WinVerifyTrustEx(nobody, &mut action, &mut data));
        let reason = GetLastError().to_hresult();
        let signer = signer(data.hWVTStateData);
        data.dwStateAction = WTD_STATEACTION_CLOSE;
        WinVerifyTrustEx(nobody, &mut action, &mut data);
        Ok(match status {
            HRESULT(0) => Signature::Valid {
                signer: signer.unwrap_or_default(),
            },
            TRUST_E_BAD_DIGEST => Signature::Broken,
            TRUST_E_NOSIGNATURE
                if [
                    TRUST_E_NOSIGNATURE,
                    TRUST_E_SUBJECT_FORM_UNKNOWN,
                    TRUST_E_PROVIDER_UNKNOWN,
                ]
                .contains(&reason) =>
            {
                Signature::Absent
            }
            TRUST_E_SUBJECT_FORM_UNKNOWN | TRUST_E_PROVIDER_UNKNOWN => Signature::Absent,
            _ => Signature::Untrusted { signer },
        })
    }
}

/// # Safety
/// `state` is null or was opened by a check and not closed yet.
unsafe fn signer(state: HANDLE) -> Option<String> {
    // SAFETY: Windows owns every object below until the state is closed. Each one can be missing.
    unsafe {
        let data = WTHelperProvDataFromStateData(state);
        let signer = WTHelperGetProvSignerFromChain(data.as_mut()?, 0, false, 0);
        let certificate = WTHelperGetProvCertFromChain(signer.as_mut()?, 0);
        name(certificate.as_ref()?.pCert)
    }
}

/// # Safety
/// `certificate` is null or live.
unsafe fn name(certificate: *const CERT_CONTEXT) -> Option<String> {
    if certificate.is_null() {
        return None;
    }
    let mut text = [0; 256];
    // SAFETY: the certificate is live, and the length of the buffer is given by the slice.
    let length = unsafe {
        CertGetNameStringW(
            certificate,
            CERT_NAME_SIMPLE_DISPLAY_TYPE,
            0,
            None,
            Some(&mut text),
        )
    };
    // The length counts the final zero.
    let name = String::from_utf16_lossy(&text[..(length as usize).saturating_sub(1)]);
    (!name.is_empty()).then_some(name)
}

#[cfg(test)]
mod tests {
    use std::{env, fs, path::PathBuf};

    use super::*;

    /// A program of Microsoft that is on every computer where Brume runs.
    fn signed_program() -> PathBuf {
        let programs = PathBuf::from(env::var_os("ProgramFiles(x86)").unwrap());
        fs::read_dir(programs.join("Microsoft\\EdgeWebView\\Application"))
            .unwrap()
            .map(|version| version.unwrap().path().join("msedgewebview2.exe"))
            .find(|program| program.is_file())
            .unwrap()
    }

    #[test]
    fn tells_who_signed_and_whether_the_file_changed() {
        let copy = env::temp_dir().join(format!("brume-signature-{}", std::process::id()));
        let name = Path::new("C:\\d\\setup.exe");
        let mut content = fs::read(signed_program()).unwrap();
        fs::write(&copy, &content).unwrap();
        let intact = check(&copy, name).unwrap();
        let middle = content.len() / 2;
        content[middle] ^= 1;
        fs::write(&copy, &content).unwrap();
        let changed = check(&copy, name).unwrap();
        fs::write(&copy, "echo").unwrap();
        let plain = [
            "a.exe",
            "a.msi",
            "a.bat",
            "a.ps1",
            "a.scr",
            "a \u{e9}\u{4e2d}.cmd",
        ]
        .map(|name| check(&copy, Path::new(name)).unwrap());
        fs::remove_file(&copy).unwrap();
        assert_eq!(
            intact,
            Signature::Valid {
                signer: "Microsoft Corporation".to_owned()
            }
        );
        assert_eq!(changed, Signature::Broken);
        assert!(
            plain
                .iter()
                .all(|signature| *signature == Signature::Absent),
            "{plain:?}"
        );
        assert!(check(&copy, name).is_err());
    }
}
