//! Starts a program, gives it a standard input, and collects its exit status and both of its outputs.
//!
//! Rattle's library can't start a process, so this calls the C library's `posix_spawnp` and `waitpid` through
//! Rattle's C interface. Pipes, reads, writes, `poll` and `close` are Rattle's own system calls, from
//! `std::os::linux`. No proof covers this crate: see README.md.
//!
//!     let done = run::run("git", &["--version"], None, None)?;
//!     assert!(done.status == run::Status::Exited(0));

use std::ffi::{c_char, c_int};
use std::os::linux;

/// How the program ended.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Status {
    /// It exited with this code.
    Exited(u8),
    /// A signal of this number killed it.
    Killed(u8),
}

/// What the program left behind.
pub struct Output {
    pub status: Status,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
}

impl Output {
    /// Whether it exited with 0.
    pub fn succeeded(&self) -> bool {
        self.status == Status::Exited(0)
    }
}

/// Runs `program` with `arguments`, which do not include the program's own name, and waits for it to end.
///
/// The program is found on `PATH` if its name has no `/`. It inherits this program's environment. `folder` is the
/// folder it starts in, or this program's own if `None`. `input` is all of its standard input; with `None` its
/// standard input is empty. Both of its outputs are collected whole, so they have to fit in memory.
///
/// An `Err` says that the program could not be started, or that a pipe failed. A program that starts and then fails
/// is an `Ok` with its status.
pub fn run(program: &str, arguments: &[&str], folder: Option<&str>, input: Option<&[u8]>) -> Result<Output, String> {
    let program_c = terminated(program.as_bytes(), "the program's name")?;
    let mut argument_cs = Vec::new();
    argument_cs.push(program_c.clone());
    for argument in arguments {
        argument_cs.push(terminated(argument.as_bytes(), "an argument")?);
    }
    let mut variables = Vec::new();
    for (name, value) in std::env::vars_os() {
        let mut entry = name.into_vec();
        entry.push(b'=');
        entry.extend_from_slice(&value.into_vec());
        if !entry.contains(&0) {
            entry.push(0);
            variables.push(entry);
        }
    }
    let folder_c = match folder {
        Some(path) => Some(terminated(path.as_bytes(), "the folder")?),
        None => None,
    };

    let argv = pointers(&argument_cs);
    let envp = pointers(&variables);

    let (stdin_read, stdin_write) = pipe()?;
    let (stdout_read, stdout_write) = pipe()?;
    let (stderr_read, stderr_write) = pipe()?;

    let pid = spawn(&program_c, &argv, &envp, folder_c.as_ref(), [stdin_read.0, stdout_write.0, stderr_write.0])
        .map_err(|number| format!("{} could not be started: {}", program, error_name(number)))?;

    // The child has its own copies of these ends now. Holding them open here would keep the outputs from ending.
    drop(stdin_read);
    drop(stdout_write);
    drop(stderr_write);

    let collected = exchange(stdin_write, input.unwrap_or(&[]), stdout_read, stderr_read);
    let status = wait(pid)?;
    let (stdout, stderr) = collected?;
    Ok(Output { status, stdout, stderr })
}

/// The text with a zero after it, as C reads a string. A zero inside it is refused.
fn terminated(text: &[u8], what: &str) -> Result<Vec<u8>, String> {
    if text.contains(&0) {
        return Err(format!("{} has a zero byte in it", what));
    }
    let mut out = text.to_vec();
    out.push(0);
    Ok(out)
}

/// The address of each string, and then a null, as `argv` and `envp` are laid out.
fn pointers(strings: &[Vec<u8>]) -> Vec<*const c_char> {
    let mut out = Vec::new();
    for string in strings {
        out.push(string.as_ptr() as *const c_char);
    }
    out.push(0 as *const c_char);
    out
}

/// A file descriptor that this program owns, closed when it is dropped.
struct Descriptor(u32);

impl Drop for Descriptor {
    fn drop(&mut self) {
        unsafe { linux::close(self.0) };
    }
}

const O_CLOEXEC: u32 = 0o2000000;
const EINTR: isize = 4;
const EAGAIN: isize = 11;
const EPIPE: isize = 32;

/// A pipe's two ends, reading and writing. Both close when this program starts another, so the child keeps only
/// those that `spawn` copies to 0, 1 and 2.
fn pipe() -> Result<(Descriptor, Descriptor), String> {
    let mut ends = [0u8; 8];
    let answer = linux::pipe2(&mut ends, O_CLOEXEC);
    if answer < 0 {
        return Err(format!("a pipe could not be made: {}", error_name(-answer as i32)));
    }
    let read = u32::from_le_bytes([ends[0], ends[1], ends[2], ends[3]]);
    let write = u32::from_le_bytes([ends[4], ends[5], ends[6], ends[7]]);
    Ok((Descriptor(read), Descriptor(write)))
}

// ---- The C library's part

/// glibc's `posix_spawn_file_actions_t` has 80 bytes, and its `posix_spawnattr_t` 336. These have margin to spare.
#[repr(C)]
struct FileActions {
    space: [u64; 16],
}

#[repr(C)]
struct Attributes {
    space: [u64; 64],
}

/// glibc's `sigset_t` has 128 bytes.
#[repr(C)]
struct SignalSet {
    space: [u64; 16],
}

const POSIX_SPAWN_SETSIGDEF: i16 = 0x04;
const POSIX_SPAWN_SETSIGMASK: i16 = 0x08;

unsafe extern "C" {
    fn posix_spawn_file_actions_init(actions: &mut FileActions) -> c_int;
    fn posix_spawn_file_actions_destroy(actions: &mut FileActions) -> c_int;
    fn posix_spawn_file_actions_adddup2(actions: &mut FileActions, from: c_int, to: c_int) -> c_int;
    fn posix_spawn_file_actions_addchdir_np(actions: &mut FileActions, path: *const c_char) -> c_int;
    fn posix_spawnattr_init(attributes: &mut Attributes) -> c_int;
    fn posix_spawnattr_destroy(attributes: &mut Attributes) -> c_int;
    fn posix_spawnattr_setflags(attributes: &mut Attributes, flags: i16) -> c_int;
    fn posix_spawnattr_setsigdefault(attributes: &mut Attributes, signals: &SignalSet) -> c_int;
    fn posix_spawnattr_setsigmask(attributes: &mut Attributes, signals: &SignalSet) -> c_int;
    fn sigemptyset(signals: &mut SignalSet) -> c_int;
    fn sigfillset(signals: &mut SignalSet) -> c_int;
    fn posix_spawnp(
        pid: &mut c_int,
        file: *const c_char,
        actions: &FileActions,
        attributes: &Attributes,
        argv: *const *const c_char,
        envp: *const *const c_char,
    ) -> c_int;
    fn waitpid(pid: c_int, status: &mut c_int, options: c_int) -> c_int;
    fn __errno_location() -> *mut c_int;
}

/// Starts the program with `streams` as its standard input, output and error. Returns its process id, or the
/// error's number.
///
/// Every signal goes back to its default and none is blocked, since Rattle's runtime ignores `SIGPIPE` and a child
/// would inherit that across `exec`.
fn spawn(
    program: &[u8],
    argv: &[*const c_char],
    envp: &[*const c_char],
    folder: Option<&Vec<u8>>,
    streams: [u32; 3],
) -> Result<c_int, i32> {
    let mut actions = FileActions { space: [0; 16] };
    let mut attributes = Attributes { space: [0; 64] };
    let mut all = SignalSet { space: [0; 16] };
    let mut none = SignalSet { space: [0; 16] };
    let mut pid: c_int = 0;
    unsafe {
        if posix_spawn_file_actions_init(&mut actions) != 0 {
            return Err(12);
        }
        if posix_spawnattr_init(&mut attributes) != 0 {
            posix_spawn_file_actions_destroy(&mut actions);
            return Err(12);
        }
        let mut answer = 0;
        let mut target = 0;
        while target < 3 && answer == 0 {
            answer = posix_spawn_file_actions_adddup2(&mut actions, streams[target] as c_int, target as c_int);
            target += 1;
        }
        if answer == 0 {
            if let Some(path) = folder {
                answer = posix_spawn_file_actions_addchdir_np(&mut actions, path.as_ptr() as *const c_char);
            }
        }
        if answer == 0 {
            sigfillset(&mut all);
            sigemptyset(&mut none);
            answer = posix_spawnattr_setsigdefault(&mut attributes, &all);
        }
        if answer == 0 {
            answer = posix_spawnattr_setsigmask(&mut attributes, &none);
        }
        if answer == 0 {
            answer = posix_spawnattr_setflags(&mut attributes, POSIX_SPAWN_SETSIGDEF | POSIX_SPAWN_SETSIGMASK);
        }
        if answer == 0 {
            answer = posix_spawnp(
                &mut pid,
                program.as_ptr() as *const c_char,
                &actions,
                &attributes,
                argv.as_ptr(),
                envp.as_ptr(),
            );
        }
        posix_spawnattr_destroy(&mut attributes);
        posix_spawn_file_actions_destroy(&mut actions);
        if answer != 0 {
            return Err(answer);
        }
    }
    Ok(pid)
}

/// Waits for the child to end, and reads how it ended.
fn wait(pid: c_int) -> Result<Status, String> {
    let mut status: c_int = 0;
    loop {
        let answer = unsafe { waitpid(pid, &mut status, 0) };
        if answer == pid {
            break;
        }
        let number = unsafe { *__errno_location() };
        if answer == -1 && number == EINTR as i32 {
            continue;
        }
        return Err(format!("waiting for process {} failed: {}", pid, error_name(number)));
    }
    let low = status & 0x7f;
    if low == 0 {
        Ok(Status::Exited(((status >> 8) & 0xff) as u8))
    } else {
        Ok(Status::Killed(low as u8))
    }
}

// ---- Moving the bytes

const POLLIN: i16 = 0x001;
const POLLOUT: i16 = 0x004;
const POLLERR: i16 = 0x008;
const POLLHUP: i16 = 0x010;
const POLLNVAL: i16 = 0x020;

/// The most written to the child's input at once. A pipe that `poll` calls writable takes this much without blocking.
const PIPE_BUF: usize = 4096;

/// Writes `input` to the child's standard input while it reads both of its outputs, so that neither side waits for
/// the other. Returns the two outputs once both have ended.
fn exchange(
    stdin: Descriptor,
    input: &[u8],
    stdout: Descriptor,
    stderr: Descriptor,
) -> Result<(Vec<u8>, Vec<u8>), String> {
    let mut writing = if input.is_empty() {
        drop(stdin);
        None
    } else {
        Some(stdin)
    };
    let mut sent = 0;
    let mut readers = [Some(stdout), Some(stderr)];
    let mut out_bytes: Vec<u8> = Vec::new();
    let mut err_bytes: Vec<u8> = Vec::new();
    let mut chunk = vec![0u8; 65536];

    loop {
        // The descriptors to wait on, in order: the input if it is still open, then each open output.
        let mut watched: Vec<(u32, i16)> = Vec::new();
        if let Some(descriptor) = &writing {
            watched.push((descriptor.0, POLLOUT));
        }
        for reader in &readers {
            if let Some(descriptor) = reader {
                watched.push((descriptor.0, POLLIN));
            }
        }
        if watched.is_empty() {
            break;
        }
        let mut table = vec![0u8; watched.len() * 8];
        for (place, (descriptor, events)) in watched.iter().enumerate() {
            table[place * 8..place * 8 + 4].copy_from_slice(&descriptor.to_le_bytes());
            table[place * 8 + 4..place * 8 + 6].copy_from_slice(&events.to_le_bytes());
        }
        let answer = linux::poll(&mut table, watched.len() as u32, u32::MAX);
        if answer == -EINTR || answer == -EAGAIN {
            continue;
        }
        if answer < 0 {
            return Err(format!("poll failed: {}", error_name(-answer as i32)));
        }

        for (place, (descriptor, _)) in watched.iter().enumerate() {
            let happened = i16::from_le_bytes([table[place * 8 + 6], table[place * 8 + 7]]);
            if happened == 0 {
                continue;
            }
            let is_input = match &writing {
                Some(open) => open.0 == *descriptor,
                None => false,
            };
            if is_input {
                if happened & (POLLERR | POLLHUP | POLLNVAL) != 0 {
                    // The child closed its input before it read it all. What it does with that is its own affair.
                    writing = None;
                    continue;
                }
                let end = if input.len() - sent > PIPE_BUF { sent + PIPE_BUF } else { input.len() };
                let wrote = linux::write(*descriptor, &input[sent..end]);
                if wrote == -EINTR || wrote == -EAGAIN {
                    continue;
                }
                if wrote == -EPIPE {
                    writing = None;
                    continue;
                }
                if wrote < 0 {
                    return Err(format!("writing to the program's input failed: {}", error_name(-wrote as i32)));
                }
                sent += wrote as usize;
                if sent >= input.len() {
                    writing = None;
                }
                continue;
            }
            let which = match &readers[0] {
                Some(open) if open.0 == *descriptor => 0,
                _ => 1,
            };
            let got = linux::read(*descriptor, &mut chunk);
            if got == -EINTR || got == -EAGAIN {
                continue;
            }
            if got < 0 {
                return Err(format!("reading the program's output failed: {}", error_name(-got as i32)));
            }
            if got == 0 {
                readers[which] = None;
                continue;
            }
            if which == 0 {
                out_bytes.extend_from_slice(&chunk[..got as usize]);
            } else {
                err_bytes.extend_from_slice(&chunk[..got as usize]);
            }
        }
    }
    Ok((out_bytes, err_bytes))
}

/// A short name for an error's number, as `errno` gives it.
pub fn error_name(number: i32) -> String {
    let name = match number {
        1 => "operation not permitted (EPERM)",
        2 => "no such file or folder (ENOENT)",
        4 => "interrupted (EINTR)",
        5 => "input or output error (EIO)",
        7 => "argument list too long (E2BIG)",
        8 => "not an executable (ENOEXEC)",
        9 => "bad file descriptor (EBADF)",
        10 => "no child process (ECHILD)",
        11 => "try again (EAGAIN)",
        12 => "out of memory (ENOMEM)",
        13 => "permission denied (EACCES)",
        20 => "not a folder (ENOTDIR)",
        22 => "invalid argument (EINVAL)",
        24 => "too many open files (EMFILE)",
        26 => "text file busy (ETXTBSY)",
        32 => "broken pipe (EPIPE)",
        _ => "",
    };
    if name.is_empty() {
        format!("error {}", number)
    } else {
        String::from(name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn git_says_its_version() {
        let done = run("git", &["--version"], None, None).unwrap();
        assert!(done.status == Status::Exited(0));
        assert!(done.stdout.starts_with(b"git version "));
        assert!(done.stderr.is_empty());
    }

    #[test]
    fn both_streams_and_the_status_come_back() {
        let done = run("sh", &["-c", "printf out; printf err >&2; exit 3"], None, None).unwrap();
        assert!(done.status == Status::Exited(3));
        assert!(done.stdout.as_slice() == b"out".as_slice());
        assert!(done.stderr.as_slice() == b"err".as_slice());
        assert!(!done.succeeded());
    }

    #[test]
    fn input_goes_in_and_comes_back() {
        let done = run("cat", &[], None, Some(b"hello\n".as_slice())).unwrap();
        assert!(done.succeeded());
        assert!(done.stdout.as_slice() == b"hello\n".as_slice());
    }

    #[test]
    fn a_large_input_and_output_do_not_block() {
        // Larger than a pipe's buffer each way, and both outputs at once.
        let mut big = Vec::new();
        let mut i: u32 = 0;
        while big.len() < 3_000_000 {
            big.push(b'a' + (i % 26) as u8);
            i += 1;
        }
        let done = run("sh", &["-c", "tee /dev/stderr"], None, Some(big.as_slice())).unwrap();
        assert!(done.succeeded());
        assert!(done.stdout == big);
        assert!(done.stderr == big);
    }

    #[test]
    fn no_input_is_an_empty_input() {
        let done = run("wc", &["-c"], None, None).unwrap();
        assert!(done.succeeded());
        assert!(String::from_utf8(done.stdout).unwrap().trim() == "0");
    }

    #[test]
    fn it_starts_in_the_folder_given() {
        let done = run("pwd", &[], Some("/"), None).unwrap();
        assert!(done.stdout.as_slice() == b"/\n".as_slice());
    }

    #[test]
    fn a_missing_program_is_an_error() {
        let refused = run("no-such-program-kirchhoff", &[], None, None);
        assert!(refused.is_err());
    }

    #[test]
    fn a_signal_is_reported() {
        let done = run("sh", &["-c", "kill -9 $$"], None, None).unwrap();
        assert!(done.status == Status::Killed(9));
    }

    #[test]
    fn a_child_that_stops_reading_does_not_hang() {
        let mut big = Vec::new();
        while big.len() < 1_000_000 {
            big.push(b'x');
        }
        let done = run("head", &["-c", "3"], None, Some(big.as_slice())).unwrap();
        assert!(done.stdout.as_slice() == b"xxx".as_slice());
    }
}
