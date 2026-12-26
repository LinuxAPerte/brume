//! Shuts this program in, before it sees anything of the page. What takes hold of the engine afterwards has no more
//! rights than the engine: it can read the fonts and the libraries of the system, compute, and answer on the pipes it was
//! given. The only place where it can write is an empty folder, in memory, erased after it. Two walls of the kernel do it, and neither can be taken down from the inside:
//!
//! - Landlock says which files can be opened. No folder of the user is among them, and nothing can be written or started.
//! - seccomp says which requests the kernel still answers. All the others are refused, even those that did not exist when
//!   this was written: a socket, a new process, another program, a signal.

use std::{
    collections::BTreeMap,
    error::Error,
    fs,
    io::Read,
    os::unix::fs::DirBuilderExt,
    path::{Path, PathBuf},
    process::Command,
};

use landlock::{
    ABI, Access, AccessFs, AccessNet, CompatLevel, Compatible, Ruleset, RulesetAttr,
    RulesetCreatedAttr, RulesetStatus, Scope, path_beneath_rules,
};
use libc::c_long;
use seccompiler::{
    BpfProgram, SeccompAction, SeccompCmpArgLen as Length, SeccompCmpOp as Is, SeccompCondition,
    SeccompFilter, SeccompRule,
};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

/// All that can be read: what draws the text, and what the libraries of the system open by themselves.
const READABLE: &[&str] = &[
    "/dev/null",
    "/dev/urandom",
    "/etc/fonts",
    "/etc/ld.so.cache",
    "/etc/ssl/certs",
    "/lib",
    "/lib64",
    "/proc/cpuinfo",
    "/proc/meminfo",
    "/proc/self",
    "/sys/devices/system/cpu",
    "/usr/lib",
    "/usr/lib64",
    "/usr/local/share/fonts",
    "/usr/share/ca-certificates",
    "/usr/share/drirc.d",
    "/usr/share/fontconfig",
    "/usr/share/fonts",
    "/usr/share/glvnd",
    "/var/cache/fontconfig",
];

/// The engine only starts with a folder of its own. This one is in the memory of the machine, new and empty each time.
const DESKS: &str = "/dev/shm";
const DESK: &str = "TMPDIR";

/// The folder of the engine, when this program is the one that `start_enclosed` started.
pub fn desk() -> Option<PathBuf> {
    std::env::var_os(DESK)
        .map(PathBuf::from)
        .filter(|desk| desk.parent() == Some(Path::new(DESKS)))
}

/// Starts this program again, without what the environment says of the user: folders, session, sometimes keys. Waits for
/// its end, erases its folder, and gives its exit code.
pub fn start_enclosed() -> Result<i32> {
    let mut name = [0; 16];
    fs::File::open("/dev/urandom")?.read_exact(&mut name)?;
    let desk = format!("{DESKS}/brume-servo-{:032x}", u128::from_le_bytes(name));
    fs::DirBuilder::new().mode(0o700).create(&desk)?;
    let status = Command::new("/proc/self/exe")
        .args(std::env::args_os().skip(1))
        .env_clear()
        // Mesa, which draws, would try to keep files for the next time.
        .envs([("LANG", "C.UTF-8"), ("MESA_SHADER_CACHE_DISABLE", "true")])
        .env(DESK, &desk)
        .status();
    fs::remove_dir_all(desk)?;
    // Without a code, a signal ended it.
    Ok(status?.code().unwrap_or(101))
}

/// Closes the walls for good. The program must stop if it fails: it would read the page without them.
///
/// Files can only be made in `desk`.
pub fn enter(desk: &Path) -> Result<()> {
    let threads = fs::read_dir("/proc/self/task")?.count();
    if threads != 1 {
        // The files are only closed to the thread that asks for it, and to those that it starts.
        return Err(format!("{threads} threads already run").into());
    }
    close_inherited_files()?;
    leave_no_copy()?;
    end_with_the_parent()?;
    close_files(desk)?;
    close_system()
}

/// A file opened by the program that started this one would go through the walls. Only the three pipes stay.
#[allow(unsafe_code)]
fn close_inherited_files() -> Result<()> {
    // SAFETY: called before anything of this program opened a file that it still uses.
    match unsafe { libc::syscall(libc::SYS_close_range, 3, u32::MAX, 0) } {
        0 => Ok(()),
        _ => Err(std::io::Error::last_os_error().into()),
    }
}

/// When a program crashes, the system can write its whole memory on the disk, by itself: no wall stops that.
#[allow(unsafe_code)]
fn leave_no_copy() -> Result<()> {
    // Zero would only stop the copies that the kernel writes. One, which is too little for any, also stops those that it
    // hands to a program.
    let nothing = libc::rlimit {
        rlim_cur: 1,
        rlim_max: 1,
    };
    // SAFETY: the structure lives until the end of the call.
    match unsafe { libc::setrlimit(libc::RLIMIT_CORE, &nothing) } {
        0 => Ok(()),
        _ => Err(std::io::Error::last_os_error().into()),
    }
}

#[allow(unsafe_code)]
fn end_with_the_parent() -> Result<()> {
    // SAFETY: only takes numbers.
    match unsafe { libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL) } {
        0 => Ok(()),
        _ => Err(std::io::Error::last_os_error().into()),
    }
}

fn close_files(desk: &Path) -> Result<()> {
    let read = AccessFs::ReadFile | AccessFs::ReadDir;
    // Neither programs, nor pipes, nor doors to other programs.
    let own = read
        | AccessFs::WriteFile
        | AccessFs::Truncate
        | AccessFs::MakeDir
        | AccessFs::MakeReg
        | AccessFs::RemoveDir
        | AccessFs::RemoveFile;
    let status = Ruleset::default()
        // Linux 6.2. An older one would let files be emptied: better not to start.
        .set_compatibility(CompatLevel::HardRequirement)
        .handle_access(AccessFs::from_all(ABI::V3))?
        // What came later is also refused by the other wall.
        .set_compatibility(CompatLevel::BestEffort)
        .handle_access(AccessFs::from_all(ABI::V7))?
        .handle_access(AccessNet::from_all(ABI::V7))?
        .scope(Scope::from_all(ABI::V7))?
        .create()?
        .add_rules(path_beneath_rules(READABLE, read))?
        .add_rules(path_beneath_rules([desk], own))?
        .restrict_self()?;
    if status.ruleset == RulesetStatus::NotEnforced || !status.no_new_privs {
        return Err("Landlock is missing".into());
    }
    Ok(())
}

/// Requests that are answered whatever they contain. They act on this program only, or on a file that it could open.
const ANSWERED: &[c_long] = &[
    // Memory.
    libc::SYS_brk,
    libc::SYS_madvise,
    libc::SYS_membarrier,
    libc::SYS_memfd_create,
    libc::SYS_mincore,
    libc::SYS_mmap,
    libc::SYS_mprotect,
    libc::SYS_mremap,
    libc::SYS_munmap,
    // Files and pipes.
    libc::SYS_access,
    libc::SYS_close,
    libc::SYS_close_range,
    libc::SYS_dup,
    libc::SYS_dup2,
    libc::SYS_dup3,
    libc::SYS_faccessat,
    libc::SYS_faccessat2,
    libc::SYS_fadvise64,
    libc::SYS_fallocate,
    libc::SYS_fstat,
    libc::SYS_fstatfs,
    libc::SYS_ftruncate,
    libc::SYS_getcwd,
    libc::SYS_getdents64,
    libc::SYS_lseek,
    libc::SYS_lstat,
    libc::SYS_newfstatat,
    libc::SYS_open,
    libc::SYS_openat,
    libc::SYS_pipe2,
    libc::SYS_pread64,
    libc::SYS_read,
    libc::SYS_readlink,
    libc::SYS_readlinkat,
    libc::SYS_readv,
    libc::SYS_stat,
    libc::SYS_statfs,
    libc::SYS_statx,
    libc::SYS_write,
    libc::SYS_writev,
    // Refused by the other wall outside of the folder of the engine.
    libc::SYS_fdatasync,
    libc::SYS_fsync,
    libc::SYS_mkdir,
    libc::SYS_mkdirat,
    libc::SYS_pwrite64,
    libc::SYS_rename,
    libc::SYS_renameat,
    libc::SYS_rmdir,
    libc::SYS_unlink,
    libc::SYS_unlinkat,
    // Waiting, and the pairs of sockets between the threads of the engine.
    libc::SYS_epoll_create1,
    libc::SYS_epoll_ctl,
    libc::SYS_epoll_pwait,
    libc::SYS_epoll_wait,
    libc::SYS_eventfd2,
    libc::SYS_getsockopt,
    libc::SYS_poll,
    libc::SYS_ppoll,
    libc::SYS_recvfrom,
    libc::SYS_recvmsg,
    libc::SYS_sendmsg,
    libc::SYS_sendto,
    libc::SYS_setsockopt,
    libc::SYS_shutdown,
    // Threads and time.
    libc::SYS_clock_getres,
    libc::SYS_clock_gettime,
    libc::SYS_clock_nanosleep,
    libc::SYS_clone3,
    libc::SYS_exit,
    libc::SYS_exit_group,
    libc::SYS_futex,
    libc::SYS_get_robust_list,
    libc::SYS_getcpu,
    libc::SYS_gettimeofday,
    libc::SYS_nanosleep,
    libc::SYS_restart_syscall,
    libc::SYS_rseq,
    libc::SYS_sched_getaffinity,
    libc::SYS_sched_yield,
    libc::SYS_set_robust_list,
    libc::SYS_set_tid_address,
    // Signals that this program sends to itself, and questions about it.
    libc::SYS_getegid,
    libc::SYS_geteuid,
    libc::SYS_getgid,
    libc::SYS_getpid,
    libc::SYS_getppid,
    libc::SYS_getrandom,
    libc::SYS_getrusage,
    libc::SYS_gettid,
    libc::SYS_getuid,
    libc::SYS_rt_sigaction,
    libc::SYS_rt_sigprocmask,
    libc::SYS_rt_sigreturn,
    libc::SYS_sigaltstack,
    libc::SYS_sysinfo,
    libc::SYS_uname,
];

fn close_system() -> Result<()> {
    // The kernel cannot look into this request. "Unknown" makes the C library use the older one, which is checked.
    let unknown = SeccompAction::Errno(libc::ENOSYS as u32);
    install(
        [(libc::SYS_clone3, vec![])].into(),
        SeccompAction::Allow,
        unknown,
    )?;

    let equals = |argument, value: u64| {
        SeccompCondition::new(argument, Length::Dword, Is::Eq, value & 0xffff_ffff)
    };
    let one_of = |argument, values: &[i32]| -> Result<Vec<SeccompRule>> {
        let rule = |value: &i32| SeccompRule::new(vec![equals(argument, *value as u64)?]);
        Ok(values
            .iter()
            .map(rule)
            .collect::<std::result::Result<_, _>>()?)
    };
    let mut rules: BTreeMap<_, _> = ANSWERED.iter().map(|number| (*number, vec![])).collect();
    // Threads, but no process.
    let thread = libc::CLONE_THREAD as u64;
    let is_thread = SeccompCondition::new(0, Length::Qword, Is::MaskedEq(thread), thread)?;
    rules.insert(libc::SYS_clone, vec![SeccompRule::new(vec![is_thread])?]);
    // Pairs joined to each other only. The other kinds could speak to the programs of the user.
    let kind = |kind: i32| -> Result<SeccompRule> {
        Ok(SeccompRule::new(vec![
            equals(0, libc::AF_UNIX as u64)?,
            SeccompCondition::new(1, Length::Dword, Is::MaskedEq(0xf), kind as u64)?,
        ])?)
    };
    let kinds = vec![kind(libc::SOCK_STREAM)?, kind(libc::SOCK_SEQPACKET)?];
    rules.insert(libc::SYS_socketpair, kinds);
    let own = [std::process::id() as i32];
    rules.insert(libc::SYS_tgkill, one_of(0, &own)?);
    rules.insert(libc::SYS_prlimit64, one_of(0, &[0])?);
    rules.insert(
        libc::SYS_prctl,
        one_of(0, &[libc::PR_SET_NAME, libc::PR_GET_NAME])?,
    );
    let commands = [
        libc::F_DUPFD,
        libc::F_DUPFD_CLOEXEC,
        libc::F_GETFD,
        libc::F_SETFD,
        libc::F_GETFL,
        libc::F_SETFL,
        libc::F_GETLK,
        libc::F_SETLK,
        libc::F_ADD_SEALS,
        libc::F_GET_SEALS,
    ];
    rules.insert(libc::SYS_fcntl, one_of(1, &commands)?);
    let commands = [libc::FIONBIO, libc::FIONREAD, libc::FIOCLEX].map(|command| command as i32);
    rules.insert(libc::SYS_ioctl, one_of(1, &commands)?);
    let refused = SeccompAction::Errno(libc::EPERM as u32);
    install(rules, refused, SeccompAction::Allow)
}

fn install(
    rules: BTreeMap<c_long, Vec<SeccompRule>>,
    others: SeccompAction,
    listed: SeccompAction,
) -> Result<()> {
    let architecture = std::env::consts::ARCH.try_into()?;
    let program: BpfProgram =
        SeccompFilter::new(rules, others, listed, architecture)?.try_into()?;
    Ok(seccompiler::apply_filter_all_threads(&program)?)
}
