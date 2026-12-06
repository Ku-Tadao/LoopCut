// Release builds on Windows are a GUI program (no console window). `console::attach` gives the
// command line its output back when it is run from a terminal.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod cli;
mod edit;
mod export;
mod gui;
mod mcp;
mod preview;
mod watch;

fn main() {
    let mut start = None;
    // Any argument means the command line: parse before Tauri exists so `--help`, `--version`
    // and bad arguments print and exit without opening a window.
    if std::env::args_os().len() > 1 {
        console::attach();
        let cli = cli::parse();
        if let Some(command) = cli.command {
            std::process::exit(cli::run(command, cli.json));
        }
        start = cli.path;
    }
    gui::run(start);
}

#[cfg(windows)]
mod console {
    use windows_sys::Win32::Foundation::{GENERIC_WRITE, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::Storage::FileSystem::{
        CreateFileW, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
    };
    use windows_sys::Win32::System::Console::{
        ATTACH_PARENT_PROCESS, AttachConsole, GetStdHandle, STD_ERROR_HANDLE, STD_HANDLE,
        STD_INPUT_HANDLE, STD_OUTPUT_HANDLE, SetStdHandle,
    };

    /// Print into the terminal that started us. Output already redirected or piped (scripts,
    /// tests, an MCP client) is left alone: only a missing stdout or stderr is pointed at the console.
    pub fn attach() {
        // SAFETY: plain Win32 calls with valid arguments; the opened console handle is kept for the
        // life of the process on purpose.
        unsafe {
            // Started by `cmd`, attaching swaps a redirected handle for the console's, so
            // `loopcut show > file` would print to the terminal. Note them first, put them back after.
            let handles = [STD_INPUT_HANDLE, STD_OUTPUT_HANDLE, STD_ERROR_HANDLE];
            let before = handles.map(|h| GetStdHandle(h));
            if AttachConsole(ATTACH_PARENT_PROCESS) == 0 {
                return; // started without a terminal: nowhere to print
            }
            for (std_handle, was) in handles.into_iter().zip(before) {
                if !was.is_null() && was != INVALID_HANDLE_VALUE {
                    SetStdHandle(std_handle, was);
                } else if std_handle != STD_INPUT_HANDLE {
                    point_at_console(std_handle);
                }
            }
        }
    }

    unsafe fn point_at_console(std_handle: STD_HANDLE) {
        unsafe {
            let conout: Vec<u16> = "CONOUT$\0".encode_utf16().collect();
            let console = CreateFileW(
                conout.as_ptr(),
                GENERIC_WRITE,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                std::ptr::null(),
                OPEN_EXISTING,
                0,
                std::ptr::null_mut(),
            );
            if console != INVALID_HANDLE_VALUE {
                SetStdHandle(std_handle, console);
            }
        }
    }
}

#[cfg(not(windows))]
mod console {
    pub fn attach() {}
}
