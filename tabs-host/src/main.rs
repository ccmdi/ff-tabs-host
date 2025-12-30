//! Native messaging host for Firefox tabs.
//!
//! Bridges Firefox extension with local apps via TCP.
//! - Browser extension: stdin/stdout (native messaging protocol)
//! - Local apps: TCP socket on 127.0.0.1:19876

use byteorder::{LittleEndian, ReadBytesExt, WriteBytesExt};
use serde::{Deserialize, Serialize};
use std::io::{self, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::thread;
#[cfg(windows)]
use windows::Win32::{
    Foundation::{BOOL, HWND, LPARAM, TRUE},
    System::Threading::{AttachThreadInput, GetCurrentThreadId},
    UI::WindowsAndMessaging::{
        BringWindowToTop, EnumWindows, GetForegroundWindow, GetWindowTextW,
        GetWindowThreadProcessId, IsIconic, IsWindowVisible, SetForegroundWindow,
        ShowWindow, SW_RESTORE,
    },
};

#[derive(Debug, Clone, Serialize, Deserialize)]
struct BrowserTab {
    id: i64,
    #[serde(rename = "windowId")]
    window_id: i64,
    title: String,
    url: String,
    #[serde(rename = "favIconUrl", default)]
    fav_icon_url: String,
    #[serde(rename = "windowBounds")]
    window_bounds: Option<WindowBounds>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct WindowBounds {
    left: i32,
    top: i32,
    width: i32,
    height: i32,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "type")]
enum ExtensionMessage {
    #[serde(rename = "tabs")]
    Tabs { data: Vec<BrowserTab> },
    #[serde(rename = "switched")]
    Switched {
        #[serde(rename = "tabTitle")]
        tab_title: String,
    },
    #[serde(rename = "ok")]
    Ok,
    #[serde(rename = "error")]
    Error { message: String },
}

#[derive(Debug, Serialize, Deserialize)]
struct AppCommand {
    action: String,
    #[serde(rename = "tabId", skip_serializing_if = "Option::is_none")]
    tab_id: Option<i64>,
    #[serde(rename = "windowId", skip_serializing_if = "Option::is_none")]
    window_id: Option<i64>,
}

// Read a native messaging message from stdin
fn read_message<R: Read>(reader: &mut R) -> io::Result<String> {
    let len = reader.read_u32::<LittleEndian>()?;
    let mut buf = vec![0u8; len as usize];
    reader.read_exact(&mut buf)?;
    String::from_utf8(buf).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
}

// Write a native messaging message to stdout
fn write_message<W: Write>(writer: &mut W, msg: &str) -> io::Result<()> {
    let bytes = msg.as_bytes();
    writer.write_u32::<LittleEndian>(bytes.len() as u32)?;
    writer.write_all(bytes)?;
    writer.flush()
}

// Send command to browser extension
fn send_to_extension(cmd: &AppCommand) {
    let json = serde_json::to_string(cmd).unwrap();
    let mut stdout = io::stdout().lock();
    let _ = write_message(&mut stdout, &json);
}

#[cfg(windows)]
fn focus_firefox_window_by_title(target_title: &str) {
    struct SearchData {
        target_title: String,
        found_hwnd: Option<HWND>,
    }

    unsafe extern "system" fn enum_callback(hwnd: HWND, lparam: LPARAM) -> BOOL {
        unsafe {
            let data = &mut *(lparam.0 as *mut SearchData);

            if !IsWindowVisible(hwnd).as_bool() {
                return TRUE;
            }

            // Just get window title directly
            let mut title_buf = [0u16; 512];
            let title_len = GetWindowTextW(hwnd, &mut title_buf);
            if title_len > 0 {
                let title = String::from_utf16_lossy(&title_buf[..title_len as usize]);
                // Check if it looks like a Firefox window and contains our title
                if title.ends_with("Mozilla Firefox") || title.ends_with("Firefox") {
                    if title.contains(&data.target_title) {
                        data.found_hwnd = Some(hwnd);
                        return BOOL(0); // Stop enumeration
                    }
                }
            }
            TRUE
        }
    }

    unsafe {
        let mut data = SearchData {
            target_title: target_title.to_string(),
            found_hwnd: None,
        };

        let _ = EnumWindows(
            Some(enum_callback),
            LPARAM(&mut data as *mut SearchData as isize),
        );

        if let Some(hwnd) = data.found_hwnd {
            // Restore if minimized
            if IsIconic(hwnd).as_bool() {
                let _ = ShowWindow(hwnd, SW_RESTORE);
            }

            // Attach thread input for proper foreground activation
            let foreground = GetForegroundWindow();
            let fg_thread = GetWindowThreadProcessId(foreground, None);
            let target_thread = GetWindowThreadProcessId(hwnd, None);
            let current_thread = GetCurrentThreadId();

            let attached_fg = if fg_thread != current_thread {
                AttachThreadInput(current_thread, fg_thread, true).as_bool()
            } else {
                false
            };

            let attached_target = if target_thread != current_thread && target_thread != fg_thread {
                AttachThreadInput(current_thread, target_thread, true).as_bool()
            } else {
                false
            };

            let _ = BringWindowToTop(hwnd);
            let _ = SetForegroundWindow(hwnd);

            if attached_fg {
                let _ = AttachThreadInput(current_thread, fg_thread, false);
            }
            if attached_target {
                let _ = AttachThreadInput(current_thread, target_thread, false);
            }
        }
    }
}

#[cfg(not(windows))]
fn focus_firefox_window_by_title(_: &str) {
    // No-op on non-Windows
}

fn main() {
    // Shared state for latest tabs
    let tabs: Arc<Mutex<Vec<BrowserTab>>> = Arc::new(Mutex::new(Vec::new()));
    let tabs_for_tcp = tabs.clone();

    // Start TCP server for local app communication
    let listener = TcpListener::bind("127.0.0.1:19876").expect("Failed to bind TCP");

    // Handle TCP connections
    thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let tabs = tabs_for_tcp.clone();
            thread::spawn(move || handle_connection(stream, tabs));
        }
    });

    // Request initial tabs
    send_to_extension(&AppCommand {
        action: "get_tabs".to_string(),
        tab_id: None,
        window_id: None,
    });

    // Read messages from extension (via stdin)
    let mut stdin = io::stdin().lock();
    loop {
        match read_message(&mut stdin) {
            Ok(msg) => {
                if let Ok(ext_msg) = serde_json::from_str::<ExtensionMessage>(&msg) {
                    match ext_msg {
                        ExtensionMessage::Tabs { data } => {
                            let mut t = tabs.lock().unwrap();
                            *t = data;
                        }
                        ExtensionMessage::Switched { tab_title } => {
                            focus_firefox_window_by_title(&tab_title);
                        }
                        _ => {}
                    }
                }
            }
            Err(_) => break,
        }
    }
}

fn handle_connection(mut stream: TcpStream, tabs: Arc<Mutex<Vec<BrowserTab>>>) {
    let mut buf = [0u8; 4096];

    loop {
        match stream.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => {
                let msg = String::from_utf8_lossy(&buf[..n]);
                if let Ok(cmd) = serde_json::from_str::<AppCommand>(&msg) {
                    match cmd.action.as_str() {
                        "get_tabs" => {
                            // Return cached tabs
                            let t = tabs.lock().unwrap();
                            let response = serde_json::to_string(&*t).unwrap();
                            let _ = stream.write_all(response.as_bytes());

                            // Also request fresh tabs from extension
                            send_to_extension(&AppCommand {
                                action: "get_tabs".to_string(),
                                tab_id: None,
                                window_id: None,
                            });
                        }
                        "switch_tab" => {
                            // Forward to extension
                            send_to_extension(&cmd);
                            let _ = stream.write_all(b"{\"status\":\"ok\"}");
                        }
                        _ => {}
                    }
                }
            }
            Err(_) => break,
        }
    }
}
