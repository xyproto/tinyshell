use libc::{c_char, c_int, c_void};
use std::ffi::CString;

pub use libc::{O_APPEND, O_CREAT, O_RDONLY, O_TRUNC, O_WRONLY};

fn errno() -> c_int {
    std::io::Error::last_os_error().raw_os_error().unwrap_or(0)
}

pub fn cstr(s: &str) -> CString {
    CString::new(s.replace('\0', "")).unwrap()
}

pub fn spawn() -> i32 {
    unsafe { libc::fork() }
}

pub fn exit_now(code: i32) -> ! {
    unsafe { libc::_exit(code) }
}

pub fn make_pipe() -> Option<(i32, i32)> {
    let mut fds = [0 as c_int; 2];
    if unsafe { libc::pipe(fds.as_mut_ptr()) } != 0 {
        return None;
    }
    Some((fds[0], fds[1]))
}

pub fn dup_fd(fd: i32) -> i32 {
    unsafe { libc::fcntl(fd, libc::F_DUPFD_CLOEXEC, 10) }
}

pub fn dup_to(old: i32, new: i32) -> bool {
    unsafe { libc::dup2(old, new) >= 0 }
}

pub fn close_fd(fd: i32) {
    unsafe {
        libc::close(fd);
    }
}

pub fn open_file(path: &str, flags: i32) -> i32 {
    let p = cstr(path);
    unsafe { libc::open(p.as_ptr(), flags | libc::O_CLOEXEC, 0o666 as libc::c_uint) }
}

pub fn wait_pid(pid: i32) -> i32 {
    let mut status: c_int = 0;
    loop {
        let r = unsafe { libc::waitpid(pid, &mut status, 0) };
        if r == pid {
            break;
        }
        if r < 0 && errno() != libc::EINTR {
            return 127;
        }
    }
    if libc::WIFEXITED(status) { libc::WEXITSTATUS(status) } else { 128 + libc::WTERMSIG(status) }
}

pub fn read_fd(fd: i32, buf: &mut [u8]) -> isize {
    loop {
        let n = unsafe { libc::read(fd, buf.as_mut_ptr() as *mut c_void, buf.len()) };
        if n < 0 && errno() == libc::EINTR {
            continue;
        }
        return n;
    }
}

pub fn write_all(fd: i32, mut data: &[u8]) -> bool {
    while !data.is_empty() {
        let n = unsafe { libc::write(fd, data.as_ptr() as *const c_void, data.len()) };
        if n < 0 {
            if errno() == libc::EINTR {
                continue;
            }
            return false;
        }
        data = &data[n as usize..];
    }
    true
}

pub fn mem_file() -> i32 {
    unsafe { libc::memfd_create(c"tinyshell".as_ptr(), libc::MFD_CLOEXEC) }
}

pub fn rewind(fd: i32) -> bool {
    unsafe { libc::lseek(fd, 0, libc::SEEK_SET) == 0 }
}

pub fn get_umask() -> libc::mode_t {
    unsafe {
        let m = libc::umask(0o22);
        libc::umask(m);
        m
    }
}

pub fn set_umask(m: libc::mode_t) {
    unsafe {
        libc::umask(m);
    }
}

pub fn default_sigpipe() {
    unsafe {
        libc::signal(libc::SIGPIPE, libc::SIG_DFL);
    }
}

pub fn exec(path: &str, argv: &[String], env: &[String]) -> i32 {
    let path_c = cstr(path);
    let argv_c: Vec<CString> = argv.iter().map(|a| cstr(a)).collect();
    let env_c: Vec<CString> = env.iter().map(|a| cstr(a)).collect();
    let mut argv_p: Vec<*const c_char> = argv_c.iter().map(|c| c.as_ptr()).collect();
    argv_p.push(std::ptr::null());
    let mut env_p: Vec<*const c_char> = env_c.iter().map(|c| c.as_ptr()).collect();
    env_p.push(std::ptr::null());
    unsafe { libc::execve(path_c.as_ptr(), argv_p.as_ptr(), env_p.as_ptr()) };
    errno()
}
