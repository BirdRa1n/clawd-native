//! The connection to Discord on this computer: a Unix socket or, on Windows, a named pipe.

#[cfg(unix)]
mod own {
    use std::io::{Read, Result, Write};
    use std::os::unix::net::UnixStream;
    use std::path::Path;
    use std::time::Duration;

    pub(crate) struct Socket(UnixStream);

    impl Socket {
        pub fn connect(path: &Path) -> Result<Self> {
            UnixStream::connect(path).map(Self)
        }

        /// How long a read waits for something.
        pub fn set_read_timeout(&mut self, wait: Option<Duration>) -> Result<()> {
            self.0.set_read_timeout(wait)
        }

        pub fn close(self) {
            let _ = self.0.shutdown(std::net::Shutdown::Both);
        }
    }

    impl Read for Socket {
        fn read(&mut self, into: &mut [u8]) -> Result<usize> {
            self.0.read(into)
        }
    }

    impl Write for Socket {
        fn write(&mut self, bytes: &[u8]) -> Result<usize> {
            self.0.write(bytes)
        }

        fn flush(&mut self) -> Result<()> {
            self.0.flush()
        }
    }
}

#[cfg(windows)]
mod own {
    use std::fs::File;
    use std::io::{Error, ErrorKind, Read, Result, Write};
    use std::os::windows::io::AsRawHandle;
    use std::path::Path;
    use std::ptr::null_mut;
    use std::time::{Duration, Instant};
    use windows_sys::Win32::Foundation::ERROR_BROKEN_PIPE;
    use windows_sys::Win32::System::Pipes::PeekNamedPipe;

    const LOOK_EVERY: Duration = Duration::from_millis(10);

    pub(crate) struct Socket {
        pipe: File,
        wait: Option<Duration>,
    }

    impl Socket {
        pub fn connect(path: &Path) -> Result<Self> {
            let pipe = File::options().read(true).write(true).open(path)?;
            Ok(Self { pipe, wait: None })
        }

        /// How long a read waits for something.
        pub fn set_read_timeout(&mut self, wait: Option<Duration>) -> Result<()> {
            self.wait = wait;
            Ok(())
        }

        pub fn close(self) {}

        /// How many bytes wait to be read.
        fn waiting(&self) -> Result<u32> {
            let mut count = 0;
            // SAFETY: the handle is open while `pipe` lives, and what is null is not asked for.
            let asked = unsafe {
                let pipe = self.pipe.as_raw_handle();
                PeekNamedPipe(pipe, null_mut(), 0, null_mut(), &mut count, null_mut())
            };
            if asked == 0 {
                return Err(Error::last_os_error());
            }
            Ok(count)
        }
    }

    impl Read for Socket {
        /// Reads only what is there: a read that waits would also hold every write.
        fn read(&mut self, into: &mut [u8]) -> Result<usize> {
            let started = Instant::now();
            loop {
                match self.waiting() {
                    Ok(0) => {}
                    Ok(_) => return self.pipe.read(into),
                    Err(error) if error.raw_os_error() == Some(ERROR_BROKEN_PIPE as i32) => {
                        return Ok(0);
                    }
                    Err(error) => return Err(error),
                }
                if self.wait.is_some_and(|wait| started.elapsed() >= wait) {
                    return Err(ErrorKind::TimedOut.into());
                }
                std::thread::sleep(LOOK_EVERY);
            }
        }
    }

    impl Write for Socket {
        fn write(&mut self, bytes: &[u8]) -> Result<usize> {
            self.pipe.write(bytes)
        }

        fn flush(&mut self) -> Result<()> {
            Ok(())
        }
    }
}

pub(crate) use own::Socket;
