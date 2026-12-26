//! Windows Hello: a face, a fingerprint or a PIN proves that the user is there.

use std::thread;

use windows::{
    Security::Credentials::UI::{UserConsentVerificationResult, UserConsentVerifier},
    Win32::{
        Foundation::HWND,
        System::{
            Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize},
            WinRT::IUserConsentVerifierInterop,
        },
    },
    core::{HSTRING, Result, factory},
};
use windows_future::IAsyncOperation;

use crate::platform::{hello::Answer, window::Window};

/// Asks above `owner`, then calls `done` on another thread.
pub fn ask(owner: &Window, reason: &str, done: impl FnOnce(Answer) + Send + 'static) {
    let owner = owner.hwnd().0 as isize;
    let reason = HSTRING::from(reason);
    thread::spawn(move || {
        // SAFETY: COM is started and stopped on this thread, around its only use.
        let result = unsafe {
            let started = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
            let result = verify(HWND(owner as _), &reason);
            if started {
                CoUninitialize();
            }
            result
        };
        done(result.map_or(Answer::Unavailable, meaning));
    });
}

fn verify(owner: HWND, reason: &HSTRING) -> Result<UserConsentVerificationResult> {
    let interop = factory::<UserConsentVerifier, IUserConsentVerifierInterop>()?;
    // SAFETY: Windows accepts any handle here, even of a window that was closed.
    let operation: IAsyncOperation<UserConsentVerificationResult> =
        unsafe { interop.RequestVerificationForWindowAsync(owner, reason)? };
    operation.join()
}

/// Anything unknown is not a proof.
fn meaning(result: UserConsentVerificationResult) -> Answer {
    match result {
        UserConsentVerificationResult::Verified => Answer::Verified,
        UserConsentVerificationResult::DeviceNotPresent
        | UserConsentVerificationResult::NotConfiguredForUser
        | UserConsentVerificationResult::DisabledByPolicy => Answer::Unavailable,
        _ => Answer::Refused,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_one_answer_is_a_proof() {
        let verified = (-1..100)
            .filter(|&code| meaning(UserConsentVerificationResult(code)) == Answer::Verified);
        assert_eq!(
            verified.collect::<Vec<_>>(),
            [UserConsentVerificationResult::Verified.0]
        );
    }
}
