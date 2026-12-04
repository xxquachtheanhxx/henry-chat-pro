use std::path::PathBuf;

const MARKER: &str = "portable.flag";

pub fn data_dir() -> Option<PathBuf> {
    let executable = std::env::current_exe().ok()?;
    let directory = executable.parent()?;
    directory
        .join(MARKER)
        .is_file()
        .then(|| directory.join("data"))
}

#[cfg(windows)]
mod replacement {
    use super::{data_dir, MARKER};
    use std::ffi::OsStr;
    use std::fs;
    use std::io::{self, Write};
    use std::path::{Path, PathBuf};
    use std::process::Command;
    use std::thread;
    use std::time::Duration;
    use windows::Win32::Foundation::{CloseHandle, ERROR_INVALID_PARAMETER, WAIT_OBJECT_0};
    use windows::Win32::System::Threading::{
        OpenProcess, WaitForSingleObject, PROCESS_SYNCHRONIZE,
    };

    const PREFIX: &str = "henry-chat-pro-update-";

    pub fn stage(bytes: &[u8]) -> io::Result<()> {
        let current = std::env::current_exe()?;
        let staged = current.with_file_name(format!("{PREFIX}{}.exe", std::process::id()));
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&staged)?;
        let result = file.write_all(bytes).and_then(|_| file.sync_all());
        drop(file);
        let result = result.and_then(|()| {
            let name = current.file_name().ok_or_else(invalid_path)?;
            Command::new(&staged)
                .arg("--apply-portable-update")
                .arg(name)
                .spawn()?;
            Ok(())
        });
        if result.is_err() {
            let _ = fs::remove_file(staged);
        }
        result
    }

    pub fn handle_args() -> bool {
        let mut args = std::env::args_os().skip(1);
        let Some(mode) = args.next() else {
            return false;
        };
        if mode == "--apply-portable-update" {
            let result = args
                .next()
                .ok_or_else(invalid_path)
                .and_then(|name| replace(&name));
            if let (Err(error), Some(data)) = (result, data_dir()) {
                let _ = fs::create_dir_all(&data);
                let _ = fs::write(data.join("portable-update.log"), error.to_string());
            }
            return true;
        }
        if mode == "--cleanup-portable-update" {
            if let Some(name) = args.next().filter(|name| staged_pid(name).is_some()) {
                if let Some(data) = data_dir() {
                    thread::spawn(move || {
                        if let Some(directory) = data.parent() {
                            let staged = directory.join(name);
                            let _ = retry(|| fs::remove_file(&staged));
                        }
                    });
                }
            }
        }
        false
    }

    fn replace(name: &OsStr) -> io::Result<()> {
        let staged = std::env::current_exe()?;
        let directory = staged.parent().ok_or_else(invalid_path)?;
        let staged_name = staged.file_name().ok_or_else(invalid_path)?;
        let old_pid = staged_pid(staged_name).ok_or_else(invalid_path)?;
        let name_path = Path::new(name);
        if name_path.file_name() != Some(name)
            || name_path
                .extension()
                .is_none_or(|ext| !ext.eq_ignore_ascii_case("exe"))
            || staged_pid(name).is_some()
            || !directory.join(MARKER).is_file()
        {
            return Err(invalid_path());
        }
        let current = directory.join(name);
        if !current.is_file() {
            return Err(invalid_path());
        }
        wait_for_exit(old_pid)?;
        let candidate: PathBuf = staged.with_extension("next.tmp");
        let mut source = fs::File::open(&staged)?;
        let mut output = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&candidate)?;
        let copy_result = io::copy(&mut source, &mut output).and_then(|_| output.sync_all());
        drop(output);
        if let Err(error) = copy_result {
            let _ = fs::remove_file(&candidate);
            return Err(error);
        }
        let replaced = retry(|| fs::rename(&candidate, &current));
        if replaced.is_err() {
            let _ = fs::remove_file(candidate);
        }
        replaced?;
        Command::new(current)
            .arg("--cleanup-portable-update")
            .arg(staged_name)
            .spawn()?;
        Ok(())
    }

    fn wait_for_exit(pid: u32) -> io::Result<()> {
        let handle = match unsafe { OpenProcess(PROCESS_SYNCHRONIZE, false, pid) } {
            Ok(handle) => handle,
            Err(error) if error.code() == ERROR_INVALID_PARAMETER.to_hresult() => return Ok(()),
            Err(error) => return Err(io::Error::other(error)),
        };
        let result = unsafe { WaitForSingleObject(handle, 30_000) };
        let _ = unsafe { CloseHandle(handle) };
        if result == WAIT_OBJECT_0 {
            Ok(())
        } else {
            Err(io::Error::other("Ứng dụng chưa thoát để thay tệp portable"))
        }
    }

    fn retry(mut operation: impl FnMut() -> io::Result<()>) -> io::Result<()> {
        for _ in 0..60 {
            match operation() {
                Ok(()) => return Ok(()),
                Err(error)
                    if error.kind() == io::ErrorKind::PermissionDenied
                        || matches!(error.raw_os_error(), Some(32 | 33)) =>
                {
                    thread::sleep(Duration::from_millis(250));
                }
                Err(error) => return Err(error),
            }
        }
        operation()
    }

    fn staged_pid(name: &OsStr) -> Option<u32> {
        name.to_str()
            .and_then(|name| name.strip_prefix(PREFIX))
            .and_then(|name| name.strip_suffix(".exe"))
            .and_then(|id| id.parse().ok())
            .filter(|&id| id > 0)
    }

    fn invalid_path() -> io::Error {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "Đường dẫn cập nhật portable không hợp lệ",
        )
    }
}

#[cfg(windows)]
pub use replacement::{handle_args, stage};
