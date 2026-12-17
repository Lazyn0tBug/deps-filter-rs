use std::error::Error;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;
use tracing::{debug, info};

use super::depfiles;
use super::path;

#[cfg(target_os = "windows")]
use windows::Win32::System::Com::*;
#[cfg(target_os = "windows")]
use windows::Win32::System::Variant::VARIANT;
#[cfg(target_os = "windows")]
use windows::Win32::UI::Shell::*;
#[cfg(target_os = "windows")]
use windows::Win32::UI::WindowsAndMessaging::*;
#[cfg(target_os = "windows")]
use windows::core::{BSTR, Interface};

/// Opens the exported report with the Windows shell API.
#[cfg(target_os = "windows")]
pub fn open_exported_file_with_api(input_dir: &str) -> Result<(), Box<dyn Error>> {
    unsafe { CoInitialize(None).ok()? };

    let file_path = depfiles::get_dest_filename(&PathBuf::from(input_dir), "xlsx")?;

    let result: windows::core::Result<()> = unsafe {
        let view: IShellView = find_desktop_folder_view()?;
        let background: IDispatch = view.GetItemObject(SVGIO_BACKGROUND)?;
        let folder: IShellFolderViewDual = background.cast()?;
        let shell: IShellDispatch2 = folder.Application()?.cast()?;

        shell.ShellExecute(
            &BSTR::from(file_path.as_str()),
            &VARIANT::from(""),
            &VARIANT::from(""),
            &VARIANT::from(""),
            &VARIANT::from(SW_SHOWNORMAL.0),
        )
    };
    result?;

    Ok(())
}

/// Opening the report is a Windows-only feature.
#[cfg(not(target_os = "windows"))]
pub fn open_exported_file_with_api(_input_dir: &str) -> Result<(), Box<dyn Error>> {
    Err("opening the exported file is only supported on Windows".into())
}

/// Opens the exported report by shelling out to PowerShell.
#[cfg(target_os = "windows")]
pub fn open_exported_file_with_powershell(input_dir: &str) -> io::Result<()> {
    let file_path = depfiles::get_dest_filename(&PathBuf::from(input_dir), "xlsx")
        .map_err(|e| io::Error::other(e.to_string()))?;
    debug!("will open '{}'", path::display(Path::new(&file_path)));

    // The path is passed as a separate argument instead of being interpolated
    // into the command string: a path containing a quote would otherwise break
    // (or inject into) the command.
    let mut command = Command::new("powershell");
    command.args([
        "-NoProfile",
        "-Command",
        "Start-Process -LiteralPath $args[0]",
        &file_path,
    ]);
    info!("command is powershell -NoProfile -Command Start-Process -LiteralPath <path>");

    let status = command.status()?;

    if !status.success() {
        return Err(io::Error::other(format!("Failed to open file: {}", status)));
    }

    Ok(())
}

#[cfg(target_os = "windows")]
fn find_desktop_folder_view<T: Interface>() -> windows::core::Result<T> {
    unsafe {
        let windows: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_ALL)?;
        let mut handle = 0;

        // `FindWindowSW` takes the location as a raw pointer to a VARIANT.
        let location = VARIANT::from(CSIDL_DESKTOP);
        let root = VARIANT::default();

        let desktop = windows.FindWindowSW(
            &location,
            &root,
            SWC_DESKTOP,
            &mut handle,
            SWFO_NEEDDISPATCH,
        )?;

        let provider: IServiceProvider = desktop.cast()?;
        let browser: IShellBrowser = provider.QueryService(&SID_STopLevelBrowser)?;
        let view = browser.QueryActiveShellView()?;
        view.cast()
    }
}
