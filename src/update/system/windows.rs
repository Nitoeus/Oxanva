use std::ffi::c_void;
use std::io;
use std::ptr::{null, null_mut};

use windows_sys::Win32::Networking::WinHttp::*;
use windows_sys::Win32::Security::Cryptography::{BCRYPT_SHA256_ALG_HANDLE, BCryptHash};
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

use crate::update::Problem;

const WAIT_MS: i32 = 15_000;
const PRIVATE: u32 = WINHTTP_DISABLE_COOKIES | WINHTTP_DISABLE_AUTHENTICATION;

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

struct Handle(*mut c_void);

impl Handle {
    fn new(handle: *mut c_void) -> io::Result<Self> {
        if handle.is_null() {
            Err(io::Error::last_os_error())
        } else {
            Ok(Self(handle))
        }
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: the handle is open and only closed here.
        unsafe { WinHttpCloseHandle(self.0) };
    }
}

fn check(result: i32) -> io::Result<()> {
    if result == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

/// An answered request. The fields are closed from first to last.
struct Answer {
    request: Handle,
    _connection: Handle,
    _session: Handle,
}

/// Asks for a page. `off` is what WinHTTP must not do on its own.
fn ask(url: &str, off: u32) -> io::Result<Answer> {
    let address = url.strip_prefix("https://");
    let parts = address.and_then(|rest| rest.split_once('/'));
    let (host, path) = parts.ok_or(io::ErrorKind::InvalidInput)?;
    let (host, path, get) = (wide(host), wide(&format!("/{path}")), wide("GET"));
    // SAFETY: all texts end with a zero and live until the calls are over, and
    // every handle is checked before it is used.
    unsafe {
        let session = Handle::new(WinHttpOpen(
            null(),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            null(),
            null(),
            0,
        ))?;
        check(WinHttpSetTimeouts(
            session.0, WAIT_MS, WAIT_MS, WAIT_MS, WAIT_MS,
        ))?;
        let port = INTERNET_DEFAULT_HTTPS_PORT;
        let connection = Handle::new(WinHttpConnect(session.0, host.as_ptr(), port, 0))?;
        let request = Handle::new(WinHttpOpenRequest(
            connection.0,
            get.as_ptr(),
            path.as_ptr(),
            null(),
            null(),
            null(),
            WINHTTP_FLAG_SECURE,
        ))?;
        check(WinHttpSetOption(
            request.0,
            WINHTTP_OPTION_DISABLE_FEATURE,
            (&raw const off).cast(),
            size_of::<u32>() as u32,
        ))?;
        check(WinHttpSendRequest(request.0, null(), 0, null(), 0, 0, 0))?;
        check(WinHttpReceiveResponse(request.0, null_mut()))?;
        Ok(Answer {
            request,
            _connection: connection,
            _session: session,
        })
    }
}

impl Answer {
    fn number(&self, what: u32) -> io::Result<u32> {
        let mut value = 0_u32;
        let mut size = size_of::<u32>() as u32;
        // SAFETY: `value` has room for the number that is asked for.
        check(unsafe {
            WinHttpQueryHeaders(
                self.request.0,
                what | WINHTTP_QUERY_FLAG_NUMBER,
                null(),
                (&raw mut value).cast(),
                &raw mut size,
                null_mut(),
            )
        })?;
        Ok(value)
    }

    fn text(&self, what: u32) -> io::Result<String> {
        let mut buffer = [0_u16; 2048];
        let mut size = size_of_val(&buffer) as u32;
        // SAFETY: `size` is the size of the buffer in bytes.
        check(unsafe {
            WinHttpQueryHeaders(
                self.request.0,
                what,
                null(),
                buffer.as_mut_ptr().cast(),
                &raw mut size,
                null_mut(),
            )
        })?;
        Ok(String::from_utf16_lossy(&buffer[..size as usize / 2]))
    }

    /// The next bytes, or none at the end.
    fn read(&self, buffer: &mut [u8]) -> io::Result<usize> {
        let mut count = 0;
        // SAFETY: the buffer is as large as stated.
        check(unsafe {
            WinHttpReadData(
                self.request.0,
                buffer.as_mut_ptr().cast(),
                buffer.len() as u32,
                &raw mut count,
            )
        })?;
        Ok(count as usize)
    }
}

fn network(url: &str) -> impl Fn(io::Error) -> Problem + '_ {
    move |error| {
        log::warn!("no answer from {url}: {error}");
        Problem::Network
    }
}

/// Where a page sends its visitors. `None` if nowhere or if there is no such
/// page.
pub fn redirect(url: &str) -> Result<Option<String>, Problem> {
    let read = || {
        let answer = ask(url, PRIVATE | WINHTTP_DISABLE_REDIRECTS)?;
        match answer.number(WINHTTP_QUERY_STATUS_CODE)? {
            301..=303 | 307 | 308 => answer.text(WINHTTP_QUERY_LOCATION).map(Some),
            404 => Ok(None),
            status => Err(io::Error::other(format!("status {status}"))),
        }
    };
    read().map_err(network(url))
}

/// Downloads a file of at most `limit` bytes. `progress` gets the share that
/// has arrived.
pub fn fetch(url: &str, limit: usize, mut progress: impl FnMut(f32)) -> Result<Vec<u8>, Problem> {
    let mut read = || {
        let answer = ask(url, PRIVATE)?;
        let status = answer.number(WINHTTP_QUERY_STATUS_CODE)?;
        if status != 200 {
            return Err(io::Error::other(format!("status {status}")));
        }
        // Not every server tells the length.
        let total = answer.number(WINHTTP_QUERY_CONTENT_LENGTH).unwrap_or(0);
        let mut data = Vec::new();
        let mut buffer = vec![0; 64 * 1024];
        loop {
            let count = answer.read(&mut buffer)?;
            if count == 0 {
                break;
            }
            data.extend_from_slice(&buffer[..count]);
            if data.len() > limit {
                return Err(io::Error::other("the file is too large"));
            }
            if total > 0 {
                progress((data.len() as f32 / total as f32).min(1.0));
            }
        }
        if total > 0 && data.len() != total as usize {
            return Err(io::Error::other("the file is incomplete"));
        }
        Ok(data)
    };
    read().map_err(network(url))
}

pub fn sha256(data: &[u8]) -> Option<String> {
    let mut hash = [0_u8; 32];
    let length = u32::try_from(data.len()).ok()?;
    // SAFETY: both buffers are valid for the given lengths and no secret is
    // used.
    let status = unsafe {
        BCryptHash(
            BCRYPT_SHA256_ALG_HANDLE,
            null(),
            0,
            data.as_ptr(),
            length,
            hash.as_mut_ptr(),
            hash.len() as u32,
        )
    };
    (status == 0).then(|| hash.iter().map(|byte| format!("{byte:02x}")).collect())
}

/// Shows a page in the browser.
pub fn open_page(url: &str) {
    if !url.starts_with("https://") {
        log::error!("not a web page: {url}");
        return;
    }
    let (open, target) = (wide("open"), wide(url));
    // SAFETY: both texts end with a zero and outlive the call.
    let result = unsafe {
        ShellExecuteW(
            null_mut(),
            open.as_ptr(),
            target.as_ptr(),
            null(),
            null(),
            SW_SHOWNORMAL,
        )
    };
    // Values up to 32 are error codes.
    if result as usize <= 32 {
        log::error!("cannot open {url}: {}", io::Error::last_os_error());
    }
}
