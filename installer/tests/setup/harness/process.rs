//! Starts programs on a desktop of their own, so that their dialogs neither appear on the screen nor
//! take the keyboard, and in a job, so that nothing they started outlives the test.
#![allow(unsafe_code)]

use std::{
    env,
    os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
    path::Path,
    sync::atomic::{AtomicU32, Ordering},
    thread,
};

use windows::{
    Win32::{
        Foundation::{GENERIC_ALL, HANDLE, WAIT_OBJECT_0},
        System::{
            JobObjects::*,
            StationsAndDesktops::{
                CloseDesktop, CreateDesktopW, DESKTOP_CONTROL_FLAGS, HDESK, SetThreadDesktop,
            },
            Threading::{
                CREATE_SUSPENDED, CREATE_UNICODE_ENVIRONMENT, CreateProcessW, GetExitCodeProcess,
                PROCESS_INFORMATION, ResumeThread, STARTUPINFOW, WaitForSingleObject,
            },
        },
    },
    core::{HSTRING, PWSTR},
};

use super::wait_until;

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

pub struct Desktop {
    handle: HDESK,
    name: String,
}

impl Desktop {
    pub fn new() -> Self {
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let count = COUNT.fetch_add(1, Ordering::Relaxed);
        let name = format!("brume-setup-tests-{}-{count}", std::process::id());
        // SAFETY: the name is zero-terminated and outlives the call.
        let handle = unsafe {
            CreateDesktopW(
                &HSTRING::from(&name),
                None,
                None,
                DESKTOP_CONTROL_FLAGS(0),
                GENERIC_ALL.0,
                None,
            )
        }
        .expect("a desktop can be created");
        Self { handle, name }
    }

    /// Runs `work` on a thread that belongs to this desktop: the other ones cannot reach its windows.
    pub fn run<T: Send>(&self, work: impl FnOnce() -> T + Send) -> T {
        let handle = self.handle.0 as usize;
        thread::scope(|scope| {
            let done = scope.spawn(move || {
                // SAFETY: the desktop stays open until this thread ends, and the thread has no window.
                unsafe { SetThreadDesktop(HDESK(handle as _)) }.expect("the desktop is open");
                work()
            });
            done.join()
                .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
        })
    }
}

impl Drop for Desktop {
    fn drop(&mut self) {
        // SAFETY: the handle is closed once.
        let _ = unsafe { CloseDesktop(self.handle) };
    }
}

/// A program and every process it starts.
pub struct Process {
    first: OwnedHandle,
    job: OwnedHandle,
}

fn raw(handle: &OwnedHandle) -> HANDLE {
    HANDLE(handle.as_raw_handle())
}

impl Process {
    /// Starts a command line from this folder, with another temporary folder than the one of the user.
    pub fn start(desktop: &Desktop, line: &str, folder: &Path, temporary: &Path) -> Self {
        let mut line = wide(line);
        let mut desktop = wide(&desktop.name);
        let variables = variables_with(temporary);
        let startup = STARTUPINFOW {
            cb: size_of::<STARTUPINFOW>() as u32,
            lpDesktop: PWSTR(desktop.as_mut_ptr()),
            ..Default::default()
        };
        let mut started = PROCESS_INFORMATION::default();
        // SAFETY: every pointer outlives the calls, and the new handles have a single owner. The
        // process is suspended until it is in the job, so it cannot start anything outside of it.
        unsafe {
            CreateProcessW(
                None,
                Some(PWSTR(line.as_mut_ptr())),
                None,
                None,
                false,
                CREATE_SUSPENDED | CREATE_UNICODE_ENVIRONMENT,
                Some(variables.as_ptr().cast()),
                &HSTRING::from(folder.as_os_str()),
                &startup,
                &mut started,
            )
            .expect("the program starts");
            let first = OwnedHandle::from_raw_handle(started.hProcess.0);
            let thread = OwnedHandle::from_raw_handle(started.hThread.0);
            let job = new_job();
            AssignProcessToJobObject(raw(&job), raw(&first)).expect("the program joins the job");
            ResumeThread(raw(&thread));
            Self { first, job }
        }
    }

    /// Waits for the end of the program and returns its exit code. What it started can go on.
    #[track_caller]
    pub fn wait(&self) -> u32 {
        // SAFETY: plain query on a handle that we own.
        wait_until("the program ends", || unsafe {
            WaitForSingleObject(raw(&self.first), 0) == WAIT_OBJECT_0
        });
        let mut code = 0;
        // SAFETY: plain query on a handle that we own.
        unsafe { GetExitCodeProcess(raw(&self.first), &mut code) }.expect("the program has ended");
        code
    }

    #[track_caller]
    pub fn wait_for_all(&self) {
        wait_until("every process ends", || self.running() == 0);
    }

    fn running(&self) -> u32 {
        let mut counts = JOBOBJECT_BASIC_ACCOUNTING_INFORMATION::default();
        // SAFETY: the buffer has the type and size expected for this query.
        unsafe {
            QueryInformationJobObject(
                Some(raw(&self.job)),
                JobObjectBasicAccountingInformation,
                (&raw mut counts).cast(),
                size_of_val(&counts) as u32,
                None,
            )
        }
        .expect("the job can be read");
        counts.ActiveProcesses
    }
}

impl Drop for Process {
    fn drop(&mut self) {
        // SAFETY: plain call on a handle that we own.
        let _ = unsafe { TerminateJobObject(raw(&self.job), 1) };
        if !thread::panicking() {
            wait_until("the processes are gone", || self.running() == 0);
        }
    }
}

/// The variables of this process, in the form that Windows expects.
fn variables_with(temporary: &Path) -> Vec<u16> {
    let is_temporary = |name: &str| ["TEMP", "TMP"].contains(&name.to_ascii_uppercase().as_str());
    let mut variables: Vec<u16> = env::vars()
        .filter(|(name, _)| !is_temporary(name))
        .chain(["TEMP", "TMP"].map(|name| (name.into(), temporary.display().to_string())))
        .flat_map(|(name, value)| wide(&format!("{name}={value}")))
        .collect();
    variables.push(0);
    variables
}

/// A job that ends its processes when its last handle is closed, even if the tests are killed.
fn new_job() -> OwnedHandle {
    let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
    limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
    // SAFETY: the new handle has a single owner, and the buffer has the type and size expected.
    unsafe {
        let job = CreateJobObjectW(None, None).expect("a job can be created");
        SetInformationJobObject(
            job,
            JobObjectExtendedLimitInformation,
            (&raw const limits).cast(),
            size_of_val(&limits) as u32,
        )
        .expect("the job can be configured");
        OwnedHandle::from_raw_handle(job.0)
    }
}
