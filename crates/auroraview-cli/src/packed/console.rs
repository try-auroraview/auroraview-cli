//! Standard streams for headless invocations of a packed GUI-subsystem executable.
//! Explorer launches stay on the GUI path. Terminal launches may need a console,
//! while automation can supply separate pipes, files or NUL for each stream.

/// Attach to the parent console if a standard stream needs it.
#[cfg(target_os = "windows")]
pub fn attach_parent_console() -> bool {
    use std::fs::OpenOptions;
    use std::os::windows::io::{AsRawHandle, BorrowedHandle, IntoRawHandle, OwnedHandle};
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::Storage::FileSystem::{GetFileType, FILE_TYPE_UNKNOWN};
    use windows::Win32::System::Console::{
        AttachConsole, GetConsoleMode, GetStdHandle, SetConsoleOutputCP, SetStdHandle,
        ATTACH_PARENT_PROCESS, CONSOLE_MODE, STD_ERROR_HANDLE, STD_INPUT_HANDLE, STD_OUTPUT_HANDLE,
    };

    let streams = [STD_INPUT_HANDLE, STD_OUTPUT_HANDLE, STD_ERROR_HANDLE];
    let redirected = streams.map(|stream| unsafe {
        let handle = GetStdHandle(stream).ok()?;
        if handle.is_invalid()
            || GetFileType(handle) == FILE_TYPE_UNKNOWN
            || GetConsoleMode(handle, &mut CONSOLE_MODE::default()).is_ok()
        {
            return None;
        }
        // AttachConsole may replace the process-wide slots. Keep a duplicate
        // of each caller-provided redirect alive across the attachment.
        BorrowedHandle::borrow_raw(handle.0)
            .try_clone_to_owned()
            .ok()
    });
    if redirected.iter().all(Option::is_some)
        || unsafe { AttachConsole(ATTACH_PARENT_PROCESS) }.is_err()
    {
        return false;
    }
    for (stream, redirect) in streams.into_iter().zip(redirected) {
        let handle = redirect.or_else(|| {
            let path = if stream == STD_INPUT_HANDLE {
                "CONIN$"
            } else {
                "CONOUT$"
            };
            // Console queries (e.g. GetConsoleMode / GetConsoleScreenBufferInfo)
            // require both read and write access on CONIN$/CONOUT$.
            OpenOptions::new()
                .read(true)
                .write(true)
                .open(path)
                .ok()
                .map(OwnedHandle::from)
        });
        if let Some(handle) = handle {
            // SetStdHandle borrows the handle for the lifetime of this process.
            if unsafe { SetStdHandle(stream, HANDLE(handle.as_raw_handle())) }.is_ok() {
                let _ = handle.into_raw_handle();
            }
        }
    }
    unsafe {
        let _ = SetConsoleOutputCP(65001);
    }
    true
}

/// Non-Windows stub: there is no GUI-subsystem stdio isolation to undo, so the
/// standard streams already work. Always reports "no console attached".
#[cfg(not(target_os = "windows"))]
pub fn attach_parent_console() -> bool {
    false
}
