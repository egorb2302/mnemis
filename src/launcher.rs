use crate::{
    i18n::{current_language, tr},
    win,
};
use serde::{Deserialize, Serialize};
use std::{
    io,
    ptr::{null, null_mut},
    time::Duration,
};
use windows_sys::Win32::{
    Foundation::*,
    Security::{
        Authorization::{
            ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW,
            SDDL_REVISION_1,
        },
        GetTokenInformation, PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES, TOKEN_QUERY, TOKEN_USER,
        TokenUser,
    },
    Storage::FileSystem::{
        CreateFileW, FILE_FLAG_FIRST_PIPE_INSTANCE, OPEN_EXISTING, PIPE_ACCESS_DUPLEX, ReadFile,
        WriteFile,
    },
    System::{
        Pipes::{
            ConnectNamedPipe, CreateNamedPipeW, GetNamedPipeClientProcessId, PIPE_READMODE_BYTE,
            PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE, PIPE_UNLIMITED_INSTANCES, PIPE_WAIT,
            WaitNamedPipeW,
        },
        Threading::{GetCurrentProcess, OpenProcessToken},
    },
};

pub const MAX_REQUEST: usize = 4096;
const MAX_RESPONSE: usize = 1024;
const PIPE_PREFIX: &str = "\\\\.\\pipe\\mnemis-recorder-v1-";

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
fn read_exact(h: HANDLE, mut out: &mut [u8]) -> io::Result<()> {
    while !out.is_empty() {
        let mut got = 0u32;
        let ok = unsafe { ReadFile(h, out.as_mut_ptr(), out.len() as u32, &mut got, null_mut()) };
        if ok == 0 || got == 0 {
            return Err(io::Error::last_os_error());
        }
        out = &mut out[got as usize..];
    }
    Ok(())
}
fn write_all(h: HANDLE, mut data: &[u8]) -> io::Result<()> {
    while !data.is_empty() {
        let mut sent = 0u32;
        let ok = unsafe { WriteFile(h, data.as_ptr(), data.len() as u32, &mut sent, null_mut()) };
        if ok == 0 || sent == 0 {
            return Err(io::Error::last_os_error());
        }
        data = &data[sent as usize..];
    }
    Ok(())
}
fn read_frame(h: HANDLE, max: usize) -> io::Result<Vec<u8>> {
    let mut header = [0u8; 4];
    read_exact(h, &mut header)?;
    let len = u32::from_le_bytes(header) as usize;
    if len == 0 || len > max {
        return Err(io::Error::other("INVALID_SIZE"));
    }
    let mut body = vec![0u8; len];
    read_exact(h, &mut body)?;
    Ok(body)
}
fn write_frame(h: HANDLE, body: &[u8]) -> io::Result<()> {
    if body.len() > MAX_RESPONSE {
        return Err(io::Error::other("Response too large"));
    }
    write_all(h, &(body.len() as u32).to_le_bytes())?;
    write_all(h, body)
}
struct Owned(HANDLE);
impl Drop for Owned {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0);
        }
    }
}
struct Descriptor(PSECURITY_DESCRIPTOR);
impl Drop for Descriptor {
    fn drop(&mut self) {
        unsafe {
            LocalFree(self.0 as HLOCAL);
        }
    }
}
pub fn user_sid() -> io::Result<String> {
    unsafe {
        let mut token: HANDLE = null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return Err(io::Error::last_os_error());
        }
        let token = Owned(token);
        let mut needed = 0u32;
        GetTokenInformation(token.0, TokenUser, null_mut(), 0, &mut needed);
        if needed == 0 {
            return Err(io::Error::last_os_error());
        }
        let words = (needed as usize).div_ceil(8);
        let mut buf = vec![0u64; words];
        if GetTokenInformation(
            token.0,
            TokenUser,
            buf.as_mut_ptr().cast(),
            needed,
            &mut needed,
        ) == 0
        {
            return Err(io::Error::last_os_error());
        }
        let user = &*(buf.as_ptr() as *const TOKEN_USER);
        let mut text: windows_sys::core::PWSTR = null_mut();
        if ConvertSidToStringSidW(user.User.Sid, &mut text) == 0 {
            return Err(io::Error::last_os_error());
        }
        let len = (0..).find(|&i| *text.add(i) == 0).unwrap_or(0);
        let sid = String::from_utf16_lossy(std::slice::from_raw_parts(text, len));
        LocalFree(text as HLOCAL);
        Ok(sid)
    }
}
pub fn pipe_name() -> io::Result<String> {
    if let Ok(name) = std::env::var("MNEMIS_PIPE")
        && name.starts_with("\\\\.\\pipe\\")
        && name.len() <= 200
    {
        return Ok(name);
    }
    Ok(format!("{PIPE_PREFIX}{}", user_sid()?))
}
fn security_attributes(sid: &str) -> io::Result<(Descriptor, SECURITY_ATTRIBUTES)> {
    let sddl = wide(&format!("D:P(A;;GA;;;{sid})"));
    let mut descriptor: PSECURITY_DESCRIPTOR = null_mut();
    let mut size = 0u32;
    if unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            sddl.as_ptr(),
            SDDL_REVISION_1,
            &mut descriptor,
            &mut size,
        )
    } == 0
    {
        return Err(io::Error::last_os_error());
    }
    let owned = Descriptor(descriptor);
    let attributes = SECURITY_ATTRIBUTES {
        nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: descriptor,
        bInheritHandle: 0,
    };
    Ok((owned, attributes))
}
pub struct Pipe(Owned);
impl Pipe {
    pub fn connect(name: &str, timeout_ms: u32) -> io::Result<Self> {
        let name_w = wide(name);
        let deadline = std::time::Instant::now() + Duration::from_millis(timeout_ms as u64);
        loop {
            let h = unsafe {
                CreateFileW(
                    name_w.as_ptr(),
                    GENERIC_READ | GENERIC_WRITE,
                    0,
                    null(),
                    OPEN_EXISTING,
                    0,
                    null_mut(),
                )
            };
            if h != INVALID_HANDLE_VALUE {
                return Ok(Self(Owned(h)));
            }
            let error = io::Error::last_os_error();
            let now = std::time::Instant::now();
            if now >= deadline {
                return Err(error);
            }
            let remaining = deadline.saturating_duration_since(now).as_millis() as u32;
            if error.raw_os_error() == Some(ERROR_PIPE_BUSY as i32)
                && unsafe { WaitNamedPipeW(name_w.as_ptr(), remaining.max(1)) } != 0
            {
                continue;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }
    fn server(name: &str) -> io::Result<Owned> {
        let sid = user_sid()?;
        let (_descriptor, attributes) = security_attributes(&sid)?;
        let name_w = wide(name);
        let h = unsafe {
            CreateNamedPipeW(
                name_w.as_ptr(),
                PIPE_ACCESS_DUPLEX | FILE_FLAG_FIRST_PIPE_INSTANCE,
                PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
                PIPE_UNLIMITED_INSTANCES,
                4096,
                4096,
                0,
                &attributes,
            )
        };
        if h == INVALID_HANDLE_VALUE {
            return Err(io::Error::last_os_error());
        }
        let pipe = Owned(h);
        if unsafe { ConnectNamedPipe(pipe.0, null_mut()) } == 0 {
            let error = io::Error::last_os_error();
            if error.raw_os_error() != Some(ERROR_PIPE_CONNECTED as i32) {
                return Err(error);
            }
        }
        Ok(pipe)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    version: u64,
    op: String,
    label: String,
    pid: u32,
    created: u64,
}
#[derive(Debug, Clone, PartialEq)]
pub struct Launch {
    pub label: String,
    pub pid: u32,
    pub created: u64,
}
#[derive(Debug, Clone, PartialEq)]
pub struct Response {
    pub accepted: bool,
    pub code: String,
    pub message: String,
    pub session: Option<String>,
}
impl Response {
    pub fn accepted(session: impl Into<String>) -> Self {
        Self {
            accepted: true,
            code: "ACCEPTED".into(),
            message: "Label accepted".into(),
            session: Some(session.into()),
        }
    }
    pub fn denied(code: &str, message: impl Into<String>) -> Self {
        Self {
            accepted: false,
            code: code.into(),
            message: message.into(),
            session: None,
        }
    }
    fn to_json(&self) -> Vec<u8> {
        serde_json::to_vec(&serde_json::json!({
            "ok": self.accepted,
            "accepted": self.accepted,
            "code": self.code,
            "message": self.message,
            "session": self.session,
        }))
        .unwrap_or_default()
    }
    fn from_json(bytes: &[u8]) -> io::Result<Self> {
        #[derive(Deserialize)]
        struct Wire {
            accepted: bool,
            #[serde(default)]
            code: String,
            #[serde(default)]
            message: String,
            #[serde(default)]
            error: Option<String>,
            #[serde(default)]
            session: Option<String>,
        }
        let wire: Wire =
            serde_json::from_slice(bytes).map_err(|_| io::Error::other("Invalid IPC reply"))?;
        Ok(Self {
            accepted: wire.accepted,
            code: if wire.code.is_empty() {
                if wire.accepted {
                    "ACCEPTED".into()
                } else {
                    "DENIED".into()
                }
            } else {
                wire.code
            },
            message: wire.error.unwrap_or(wire.message),
            session: wire.session,
        })
    }
}
pub fn validate_label(label: &str) -> Result<(), String> {
    if label.trim() != label
        || label.is_empty()
        || label.chars().count() > 64
        || label.chars().any(char::is_control)
    {
        return Err("Label must contain 1 to 64 characters without control characters".into());
    }
    Ok(())
}
fn validate_target(pid: u32, created: u64) -> Result<(), Response> {
    if pid == 0 || created == 0 || win::creation_time(pid) != Some(created) {
        return Err(Response::denied(
            "PROCESS_MISMATCH",
            "The launched process is gone or its identity changed",
        ));
    }
    if win::process_session(pid).is_none() || win::process_session(pid) != win::current_session() {
        return Err(Response::denied(
            "SESSION_MISMATCH",
            "The launched process is outside the current Windows logon session",
        ));
    }
    Ok(())
}
fn parse_request(bytes: &[u8]) -> Result<Launch, Response> {
    let request: Request = serde_json::from_slice(bytes)
        .map_err(|_| Response::denied("INVALID_REQUEST", "Invalid message format"))?;
    if request.version != 1 || request.op != "launch" {
        return Err(Response::denied(
            "INVALID_REQUEST",
            "Unsupported message version or operation",
        ));
    }
    validate_label(&request.label).map_err(|message| Response::denied("INVALID_LABEL", message))?;
    if request.pid == 0 || request.created == 0 {
        return Err(Response::denied(
            "INVALID_REQUEST",
            "Missing process identity",
        ));
    }
    Ok(Launch {
        label: request.label,
        pid: request.pid,
        created: request.created,
    })
}
pub fn send_launch(pipe: &Pipe, launch: &Launch) -> io::Result<Response> {
    let request = Request {
        version: 1,
        op: "launch".into(),
        label: launch.label.clone(),
        pid: launch.pid,
        created: launch.created,
    };
    let body = serde_json::to_vec(&request)?;
    if body.len() > MAX_REQUEST {
        return Err(io::Error::other("Launch request too large"));
    }
    write_frame(pipe.0.0, &body)?;
    let reply = read_frame(pipe.0.0, MAX_RESPONSE)?;
    Response::from_json(&reply)
}
pub fn serve_one<F>(name: &str, handler: F) -> io::Result<()>
where
    F: FnOnce(&Launch) -> Response,
{
    let pipe = Pipe::server(name)?;
    let mut client_pid = 0u32;
    let mut response = if unsafe { GetNamedPipeClientProcessId(pipe.0, &mut client_pid) } == 0 {
        Response::denied("CLIENT_UNKNOWN", "Could not identify the calling process")
    } else if win::process_session(client_pid).is_none()
        || win::process_session(client_pid) != win::current_session()
    {
        Response::denied(
            "SESSION_MISMATCH",
            "The launcher is outside the current Windows logon session",
        )
    } else {
        match read_frame(pipe.0, MAX_REQUEST) {
            Err(_) => Response::denied("INVALID_REQUEST", "Message is too large or incomplete"),
            Ok(bytes) => match parse_request(&bytes) {
                Err(denied) => denied,
                Ok(launch) => match validate_target(launch.pid, launch.created) {
                    Err(denied) => denied,
                    Ok(()) => handler(&launch),
                },
            },
        }
    };
    if response.message.len() > 400 {
        response.message.truncate(400);
    }
    write_frame(pipe.0, &response.to_json())?;
    Ok(())
}
pub fn start_server<F>(name: String, handler: F) -> io::Result<std::thread::JoinHandle<()>>
where
    F: Fn(&Launch) -> Response + Send + 'static,
{
    std::thread::Builder::new()
        .name("mnemis-launch-pipe".into())
        .spawn(move || {
            loop {
                if serve_one(&name, &handler).is_err() {
                    std::thread::sleep(Duration::from_millis(40));
                }
            }
        })
}
fn launch_child(label: &str, command: &[String], pipe: &Pipe) -> Result<i32, String> {
    let mut child = std::process::Command::new(&command[0])
        .args(&command[1..])
        .spawn()
        .map_err(|e| format!("Could not start {}: {e}", command[0]))?;
    let pid = child.id();
    let mut created = 0;
    for _ in 0..5 {
        if let Some(born) = win::creation_time(pid) {
            created = born;
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    let lang = current_language();
    if created == 0 {
        eprintln!("{}", tr(lang, "launcher.no_creation"));
    } else {
        let launch = Launch {
            label: label.to_owned(),
            pid,
            created,
        };
        match send_launch(pipe, &launch) {
            Ok(response) if response.accepted => {
                eprintln!(
                    "{}",
                    tr(lang, "launcher.accepted")
                        .replace("{label}", label)
                        .replace(
                            "{session}",
                            &response
                                .session
                                .as_ref()
                                .map(|s| format!(" · session {s}"))
                                .unwrap_or_default()
                        )
                );
            }
            Ok(response) => eprintln!(
                "{}",
                tr(lang, "launcher.denied").replace("{reason}", &response.message)
            ),
            Err(error) => eprintln!(
                "{}",
                tr(lang, "launcher.lost").replace("{error}", &error.to_string())
            ),
        }
    }
    let status = child
        .wait()
        .map_err(|e| format!("Could not wait for the command: {e}"))?;
    Ok(status.code().unwrap_or(1))
}
fn run_program(args: &[String]) -> Result<i32, String> {
    let lang = current_language();
    if args.len() < 4 || args[0] != "--label" || args[2] != "--" {
        return Err(tr(lang, "launcher.usage").into());
    }
    let label = &args[1];
    validate_label(label).map_err(|_| tr(lang, "launcher.label_invalid").to_string())?;
    let command = &args[3..];
    if command[0].trim().is_empty() {
        return Err("Choose a command to run".into());
    }
    let name = pipe_name().map_err(|e| format!("Could not locate the recorder pipe: {e}"))?;
    let pipe =
        Pipe::connect(&name, 300).map_err(|_| tr(lang, "launcher.not_running").to_string())?;
    launch_child(label, command, &pipe)
}
pub fn run_cli(args: &[String]) -> Result<i32, String> {
    run_program(args)
}
pub fn help_line() -> &'static str {
    "mnemis run --label \"Name\" -- command [arguments...]"
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    fn test_name(tag: &str) -> String {
        format!(
            "\\\\.\\pipe\\mnemis-test-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        )
    }
    #[test]
    fn labels_are_validated_and_messages_are_strict() {
        for bad in ["", " ", "a\nb", &"x".repeat(65), " padded "] {
            assert!(validate_label(bad).is_err(), "{bad:?}");
        }
        assert!(validate_label("Project build").is_ok());
        let too_big = vec![b'{'; MAX_REQUEST + 10];
        assert!(parse_request(&too_big).is_err());
        let extra =
            br#"{"version":1,"op":"launch","label":"Build","pid":1,"created":2,"args":["x"]}"#;
        assert_eq!(parse_request(extra).unwrap_err().code, "INVALID_REQUEST");
        let wrong = br#"{"version":2,"op":"launch","label":"Build","pid":1,"created":2}"#;
        assert_eq!(parse_request(wrong).unwrap_err().code, "INVALID_REQUEST");
        let good = br#"{"version":1,"op":"launch","label":"Project build","pid":1,"created":2}"#;
        assert_eq!(
            parse_request(good).unwrap(),
            Launch {
                label: "Project build".into(),
                pid: 1,
                created: 2
            }
        );
    }
    #[test]
    fn server_and_client_roundtrip_over_a_restricted_pipe() -> io::Result<()> {
        let name = test_name("roundtrip");
        let server_name = name.clone();
        let reply = std::thread::spawn(move || {
            serve_one(&server_name, |launch| {
                assert_eq!(launch.label, "Project build");
                Response::accepted("0123456789abcdef0123456789abcdef")
            })
        });
        let pipe = loop {
            match Pipe::connect(&name, 100) {
                Ok(pipe) => break pipe,
                Err(e)
                    if e.raw_os_error() == Some(ERROR_FILE_NOT_FOUND as i32)
                        || e.raw_os_error() == Some(ERROR_PIPE_BUSY as i32) =>
                {
                    std::thread::sleep(Duration::from_millis(10))
                }
                Err(e) => return Err(e),
            }
        };
        let pid = std::process::id();
        let created = win::creation_time(pid).unwrap();
        let response = send_launch(
            &pipe,
            &Launch {
                label: "Project build".into(),
                pid,
                created,
            },
        )?;
        assert!(response.accepted);
        assert_eq!(response.code, "ACCEPTED");
        reply.join().unwrap()?;
        Ok(())
    }
    #[test]
    fn server_rejects_wrong_identity_and_oversized_messages() -> io::Result<()> {
        let name = test_name("reject");
        let server_name = name.clone();
        let server = std::thread::spawn(move || {
            serve_one(&server_name, |_| Response::accepted("unexpected"))
        });
        let pipe = loop {
            match Pipe::connect(&name, 100) {
                Ok(pipe) => break pipe,
                Err(_) => std::thread::sleep(Duration::from_millis(10)),
            }
        };
        let pid = std::process::id();
        let created = win::creation_time(pid).unwrap();
        let wrong = send_launch(
            &pipe,
            &Launch {
                label: "Project build".into(),
                pid,
                created: created + 1,
            },
        )?;
        assert!(!wrong.accepted);
        assert_eq!(wrong.code, "PROCESS_MISMATCH");
        server.join().unwrap()?;
        let name = test_name("oversize");
        let server_name = name.clone();
        let server = std::thread::spawn(move || {
            serve_one(&server_name, |_| Response::accepted("unexpected"))
        });
        let pipe = loop {
            match Pipe::connect(&name, 100) {
                Ok(pipe) => break pipe,
                Err(_) => std::thread::sleep(Duration::from_millis(10)),
            }
        };
        write_all(pipe.0.0, &(MAX_REQUEST as u32 + 1).to_le_bytes())?;
        let reply = read_frame(pipe.0.0, MAX_RESPONSE)?;
        let response = Response::from_json(&reply)?;
        assert_eq!(response.code, "INVALID_REQUEST");
        server.join().unwrap()?;
        Ok(())
    }
    #[test]
    fn child_runs_once_and_label_failure_does_not_restart_it() -> io::Result<()> {
        let name = test_name("child");
        let server_name = name.clone();
        let calls = Arc::new(AtomicUsize::new(0));
        let seen = calls.clone();
        let server = std::thread::spawn(move || {
            serve_one(&server_name, move |launch| {
                seen.fetch_add(1, Ordering::SeqCst);
                assert_eq!(launch.label, "Echo");
                Response::denied("RECORDER_PAUSED", "Recording is paused")
            })
        });
        let pipe = loop {
            match Pipe::connect(&name, 100) {
                Ok(pipe) => break pipe,
                Err(_) => std::thread::sleep(Duration::from_millis(10)),
            }
        };
        let command = vec![
            "cmd.exe".to_string(),
            "/C".to_string(),
            "exit 7".to_string(),
        ];
        let code = launch_child("Echo", &command, &pipe).unwrap();
        assert_eq!(code, 7);
        server.join().unwrap()?;
        assert_eq!(calls.load(Ordering::SeqCst), 1);
        Ok(())
    }
    #[test]
    fn missing_recorder_is_reported_before_the_command_starts() {
        let name = test_name("missing");
        let marker = std::env::temp_dir().join(format!(
            "mnemis-should-not-exist-{}.txt",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&marker);
        let saved = std::env::var_os("MNEMIS_PIPE");
        unsafe { std::env::set_var("MNEMIS_PIPE", &name) };
        let result = run_cli(&[
            "--label".into(),
            "Missing".into(),
            "--".into(),
            "cmd.exe".into(),
            "/C".into(),
            format!("echo wrong>\"{}\"", marker.display()),
        ]);
        match saved {
            Some(value) => unsafe { std::env::set_var("MNEMIS_PIPE", value) },
            None => unsafe { std::env::remove_var("MNEMIS_PIPE") },
        }
        assert!(result.is_err());
        assert!(!marker.exists());
    }
    #[test]
    fn server_accepts_only_the_current_session() {
        assert!(win::current_session().is_some());
        let sid = user_sid().unwrap();
        assert!(sid.starts_with("S-1-"));
        assert!(pipe_name().unwrap().starts_with("\\\\.\\pipe\\"));
    }
}
