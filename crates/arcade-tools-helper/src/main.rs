#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! `arcade-helper` (Link's `arcade_helper::cli`). Tools installs it, starts it and removes it (`everywhere`).

#[cfg(windows)]
fn attach_parent_console_if_needed() {
    use std::ffi::c_void;
    const ATTACH_PARENT_PROCESS: u32 = u32::MAX;
    const STD_OUTPUT_HANDLE: u32 = (-11i32) as u32;
    const STD_ERROR_HANDLE: u32 = (-12i32) as u32;
    const FILE_TYPE_UNKNOWN: u32 = 0;
    const FILE_TYPE_DISK: u32 = 1;
    const FILE_TYPE_PIPE: u32 = 3;

    #[link(name = "kernel32")]
    extern "system" {
        fn AttachConsole(dw_process_id: u32) -> i32;
        fn GetStdHandle(n_std_handle: u32) -> *mut c_void;
        fn SetStdHandle(n_std_handle: u32, h_handle: *mut c_void) -> i32;
        fn GetFileType(h_file: *mut c_void) -> u32;
    }

    unsafe {
        let out = GetStdHandle(STD_OUTPUT_HANDLE);
        let err = GetStdHandle(STD_ERROR_HANDLE);
        let out_type = GetFileType(out);
        let err_type = GetFileType(err);
        let out_redirected = out_type == FILE_TYPE_DISK || out_type == FILE_TYPE_PIPE;
        let err_redirected = err_type == FILE_TYPE_DISK || err_type == FILE_TYPE_PIPE;
        if (out_type == FILE_TYPE_UNKNOWN || err_type == FILE_TYPE_UNKNOWN)
            && AttachConsole(ATTACH_PARENT_PROCESS) != 0
        {
            if out_redirected {
                SetStdHandle(STD_OUTPUT_HANDLE, out);
            }
            if err_redirected {
                SetStdHandle(STD_ERROR_HANDLE, err);
            }
        }
    }
}

fn main() {
    #[cfg(windows)]
    {
        let args: Vec<String> = std::env::args().skip(1).collect();
        let needs_console = matches!(
            args.first().map(String::as_str),
            None | Some(
                "--help"
                    | "-h"
                    | "--version"
                    | "-V"
                    | "status"
                    | "offers"
                    | "jobs"
                    | "integrate"
                    | "quit"
            )
        );
        if needs_console {
            attach_parent_console_if_needed();
        }
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    if matches!(args.first().map(String::as_str), Some("--help" | "-h")) {
        println!(
            "arcade-helper: Arcade's actions in your file manager and browser.\n\n\
  arcade-helper --background            run the helper (Arcade Tools starts it at login)\n\
  arcade-helper menu <files…>           choose an action for these files\n\
  arcade-helper run <app/action> <files…>\n\
  arcade-helper offers [--surface S] <files…>\n\
  arcade-helper jobs [--wait-ms N]      the jobs, as JSON (waits up to N ms for a change)\n\
  arcade-helper status                  version, running, and the file managers and browsers reached (JSON)\n\
  arcade-helper quit [--force]          stop the running helper (refused while a job is unfinished)\n\
  arcade-helper integrate [--remove]    write (or remove) the menu entries\n\
  arcade-helper --version"
        );
        return;
    }
    arcade_helper::cli::main();
}
