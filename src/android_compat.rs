//! Android 4.4 (API 19) compatibility shims.
//!
//! Rust's precompiled `std` references `epoll_create1` and `dl_iterate_phdr`,
//! which bionic only exports from API 21. The dynamic linker resolves every
//! non-weak undefined symbol at load time, so an `ARMv7` library built for API
//! 19 dies with `cannot locate symbol "epoll_create1"` even when that code
//! path is never taken. Defining both symbols here keeps the `KitKat` APK
//! loadable; on newer Android releases the libc definitions take precedence
//! for the rest of the process.

use std::os::raw::{c_int, c_void};

/// `O_CLOEXEC` on 32-bit ARM Linux; bionic's `EPOLL_CLOEXEC` is the same bit.
const EPOLL_CLOEXEC: c_int = 0o2_000_000;
const F_GETFD: c_int = 1;
const F_SETFD: c_int = 2;
const FD_CLOEXEC: c_int = 1;

type PhdrCallback = Option<unsafe extern "C" fn(*mut c_void, usize, *mut c_void) -> c_int>;

unsafe extern "C" {
    fn epoll_create(size: c_int) -> c_int;
    fn fcntl(fd: c_int, cmd: c_int, ...) -> c_int;
}

/// API 19 fallback for `epoll_create1(2)`: create the epoll fd and apply
/// `EPOLL_CLOEXEC` with `fcntl` instead of passing it to the kernel.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn epoll_create1(flags: c_int) -> c_int {
    let fd = unsafe { epoll_create(1) };
    if fd < 0 {
        return fd;
    }
    if flags & EPOLL_CLOEXEC != 0 {
        let old = unsafe { fcntl(fd, F_GETFD) };
        if old >= 0 {
            unsafe { fcntl(fd, F_SETFD, old | FD_CLOEXEC) };
        }
    }
    fd
}

/// API 19 fallback for `dl_iterate_phdr(3)`. Returning zero means "no
/// modules"; the engine does not use the symbol walker at runtime, but the
/// dynamic linker still requires the symbol to exist before the library can
/// be loaded.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dl_iterate_phdr(_callback: PhdrCallback, _data: *mut c_void) -> c_int {
    0
}
