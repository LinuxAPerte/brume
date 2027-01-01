//! Starts the browser on a desktop of its own, so that its windows neither appear on the screen nor
//! take the keyboard, and in a job, so that nothing it started outlives the test.
#![allow(unsafe_code)]

use std::{
    env,
    fs::File,
    io::PipeReader,
    mem::size_of,
    os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
    path::Path,
    sync::{
        LazyLock, Mutex,
        atomic::{AtomicBool, AtomicU32, Ordering},
    },
    thread,
    time::Duration,
};

use windows::{
    Win32::{
        Foundation::{
            GENERIC_ALL, HANDLE, HANDLE_FLAG_INHERIT, SetHandleInformation, WAIT_OBJECT_0,
        },
        System::{
            JobObjects::*,
            StationsAndDesktops::{
                CloseDesktop, CreateDesktopW, DESKTOP_ACCESS_FLAGS, DESKTOP_CONTROL_FLAGS,
                DESKTOP_CREATEWINDOW, DESKTOP_READOBJECTS, DESKTOP_WRITEOBJECTS, HDESK,
                OpenInputDesktop, SetThreadDesktop,
            },
            Threading::{
                CREATE_SUSPENDED, CreateProcessW, GetExitCodeProcess, PROCESS_INFORMATION,
                ResumeThread, STARTF_USESTDHANDLES, STARTUPINFOW, TerminateProcess,
                WaitForSingleObject,
            },
        },
    },
    core::{PCWSTR, PWSTR},
};

use super::wait_until;

/// `BRUME_PROGRAM` tries another program than the one that was just built: a former version, or the one that is given to people.
pub static EXE: LazyLock<String> = LazyLock::new(|| {
    env::var("BRUME_PROGRAM").unwrap_or_else(|_| env!("CARGO_BIN_EXE_brume").to_owned())
});

/// The next browsers open on the screen, where a real keyboard can reach them.
static IS_SHOWN: AtomicBool = AtomicBool::new(false);

pub fn show_windows() {
    IS_SHOWN.store(true, Ordering::Relaxed);
}

pub fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

pub struct Desktop {
    handle: HDESK,
    name: Vec<u16>,
}

// SAFETY: a handle can be used from every thread, and only its owner closes it.
unsafe impl Sync for Desktop {}

impl Desktop {
    pub fn new() -> Self {
        if IS_SHOWN.load(Ordering::Relaxed) {
            return Self::shown();
        }
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let count = COUNT.fetch_add(1, Ordering::Relaxed);
        let name = wide(&format!("brume-tests-{}-{count}", std::process::id()));
        // SAFETY: `name` is zero-terminated and outlives the call.
        let handle = unsafe {
            CreateDesktopW(
                PCWSTR(name.as_ptr()),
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

    /// The one that is on the screen.
    fn shown() -> Self {
        let (reading, writing) = (DESKTOP_READOBJECTS.0, DESKTOP_WRITEOBJECTS.0);
        let access = DESKTOP_ACCESS_FLAGS(reading | writing | DESKTOP_CREATEWINDOW.0);
        // SAFETY: plain call.
        let handle = unsafe { OpenInputDesktop(DESKTOP_CONTROL_FLAGS(0), false, access) };
        Self {
            handle: handle.expect("this session has a screen"),
            name: wide("default"),
        }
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

/// The browser and every process it starts.
pub struct Process {
    browser: OwnedHandle,
    job: OwnedHandle,
}

fn raw(handle: &OwnedHandle) -> HANDLE {
    HANDLE(handle.as_raw_handle())
}

impl Process {
    /// Starts the browser. What it prints goes to `output`.
    pub fn start(desktop: &Desktop, program: &str, arguments: &[&str], output: &Path) -> Self {
        Self::start_with(desktop, program, arguments, output, None)
    }

    /// The same, with something to read on its standard input.
    pub fn start_with(
        desktop: &Desktop,
        program: &str,
        arguments: &[&str],
        output: &Path,
        input: Option<PipeReader>,
    ) -> Self {
        let mut command = format!("\"{program}\"");
        for argument in arguments {
            assert!(!argument.contains('"') && !argument.ends_with('\\'));
            command.push_str(&format!(" \"{argument}\""));
        }
        // The browsers of the person who runs the tests are never read.
        let browsers = output.with_file_name("browsers");
        command.push_str(&format!(" --browsers-dir \"{}\"", browsers.display()));
        Self::run_with(desktop, &command, output, input)
    }

    /// Runs any command line in the same conditions.
    pub fn run(desktop: &Desktop, command: &str, output: &Path) -> Self {
        Self::run_with(desktop, command, output, None)
    }

    fn run_with(
        desktop: &Desktop,
        command: &str,
        output: &Path,
        input: Option<PipeReader>,
    ) -> Self {
        let mut command = wide(command);
        let mut desktop = desktop.name.clone();
        let output = File::create(output).expect("the output can be stored");
        let output_handle = HANDLE(output.as_raw_handle());
        let input_handle = input
            .as_ref()
            .map_or(HANDLE::default(), |input| HANDLE(input.as_raw_handle()));
        let startup = STARTUPINFOW {
            cb: size_of::<STARTUPINFOW>() as u32,
            lpDesktop: PWSTR(desktop.as_mut_ptr()),
            dwFlags: STARTF_USESTDHANDLES,
            hStdInput: input_handle,
            hStdOutput: output_handle,
            hStdError: output_handle,
            ..Default::default()
        };
        let mut started = PROCESS_INFORMATION::default();
        // Handles are inherited by every process started meanwhile, by any thread.
        static STARTING: Mutex<()> = Mutex::new(());
        let guard = STARTING.lock().unwrap_or_else(|error| error.into_inner());
        // SAFETY: every pointer outlives the calls, and the new handles have a single owner. The
        // process is suspended until it is in the job, so it cannot start anything outside of it.
        unsafe {
            SetHandleInformation(output_handle, HANDLE_FLAG_INHERIT.0, HANDLE_FLAG_INHERIT)
                .expect("the output can be inherited");
            if input.is_some() {
                SetHandleInformation(input_handle, HANDLE_FLAG_INHERIT.0, HANDLE_FLAG_INHERIT)
                    .expect("the input can be inherited");
            }
            CreateProcessW(
                None,
                Some(PWSTR(command.as_mut_ptr())),
                None,
                None,
                true,
                CREATE_SUSPENDED,
                None,
                None,
                &startup,
                &mut started,
            )
            .expect("the browser starts");
            drop((output, input));
            drop(guard);
            let browser = OwnedHandle::from_raw_handle(started.hProcess.0);
            let thread = OwnedHandle::from_raw_handle(started.hThread.0);
            let process = Self {
                browser,
                job: new_job(),
            };
            AssignProcessToJobObject(raw(&process.job), raw(&process.browser))
                .expect("the browser joins the job");
            ResumeThread(raw(&thread));
            process
        }
    }

    /// Waits for the end of the browser and returns its exit code.
    pub fn wait(&self, patience: Duration) -> Option<u32> {
        let mut code = 0;
        // SAFETY: plain queries on a handle that we own.
        unsafe {
            if WaitForSingleObject(raw(&self.browser), patience.as_millis() as u32) != WAIT_OBJECT_0
            {
                return None;
            }
            GetExitCodeProcess(raw(&self.browser), &mut code).ok()?;
        }
        Some(code)
    }

    /// Kills the browser alone, as a crash would do. The engine notices it and stops.
    pub fn kill(&self) {
        // SAFETY: plain call on a handle that we own.
        unsafe { TerminateProcess(raw(&self.browser), 1) }.expect("the browser can be killed");
    }

    #[track_caller]
    pub fn wait_for_all(&self) {
        wait_until("every process ends", || self.running() == 0);
    }

    /// Number of processes still running, the engine included.
    pub fn running(&self) -> usize {
        self.identifiers().len()
    }

    pub fn identifiers(&self) -> Vec<u32> {
        /// `JOBOBJECT_BASIC_PROCESS_ID_LIST` with enough room.
        #[repr(C)]
        struct List {
            assigned: u32,
            count: u32,
            identifiers: [usize; 500],
        }
        let mut list = List {
            assigned: 0,
            count: 0,
            identifiers: [0; 500],
        };
        // SAFETY: the buffer has the layout and size expected for this query.
        unsafe {
            QueryInformationJobObject(
                Some(raw(&self.job)),
                JobObjectBasicProcessIdList,
                (&raw mut list).cast(),
                size_of_val(&list) as u32,
                None,
            )
        }
        .expect("the job can be read");
        let running = &list.identifiers[..list.count as usize];
        running
            .iter()
            .map(|&identifier| identifier as u32)
            .collect()
    }
}

impl Drop for Process {
    fn drop(&mut self) {
        // SAFETY: plain call on a handle that we own.
        let _ = unsafe { TerminateJobObject(raw(&self.job), 1) };
        if !thread::panicking() {
            wait_until("the processes of the browser are gone", || {
                self.running() == 0
            });
        }
    }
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
