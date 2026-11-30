//! Windows Shell COM bindings used only by the explicit shortcut creation action.
//! No script host, PowerShell, or third-party DLL is involved.
use std::{
    ffi::{OsStr, c_void},
    os::windows::ffi::OsStrExt,
    path::Path,
    ptr,
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
type SetString = unsafe extern "system" fn(*mut c_void, *const u16) -> i32;

#[repr(C)]
struct Guid(u32, u16, u16, [u8; 8]);
const TAIL: [u8; 8] = [0xc0, 0, 0, 0, 0, 0, 0, 0x46];
const CLSID_SHELL_LINK: Guid = Guid(0x00021401, 0, 0, TAIL);
const IID_SHELL_LINK_W: Guid = Guid(0x000214f9, 0, 0, TAIL);
const IID_PERSIST_FILE: Guid = Guid(0x0000010b, 0, 0, TAIL);

#[repr(C)]
struct UnknownVtable {
    query: unsafe extern "system" fn(*mut c_void, *const Guid, *mut *mut c_void) -> i32,
    add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
    release: unsafe extern "system" fn(*mut c_void) -> u32,
}

// Unused slots retain their ABI-sized positions in the SDK interface layout.
#[repr(C)]
struct LinkVtable {
    unknown: UnknownVtable,
    get_path_to_get_description: [unsafe extern "system" fn(); 4],
    set_description: SetString,
    get_working_directory: unsafe extern "system" fn(),
    set_working_directory: SetString,
    get_arguments_to_get_icon_location: [unsafe extern "system" fn(); 7],
    set_icon_location: unsafe extern "system" fn(*mut c_void, *const u16, i32) -> i32,
    set_relative_path: unsafe extern "system" fn(),
    resolve: unsafe extern "system" fn(),
    set_path: SetString,
}

#[repr(C)]
struct PersistVtable {
    unknown: UnknownVtable,
    get_class_id_to_load: [unsafe extern "system" fn(); 3],
    save: unsafe extern "system" fn(*mut c_void, *const u16, i32) -> i32,
}

#[link(name = "ole32")]
unsafe extern "system" {
    fn CoInitializeEx(reserved: *mut c_void, flags: u32) -> i32;
    fn CoUninitialize();
    fn CoCreateInstance(
        clsid: *const Guid,
        outer: *mut c_void,
        context: u32,
        iid: *const Guid,
        object: *mut *mut c_void,
    ) -> i32;
}
#[link(name = "user32")]
unsafe extern "system" {
    fn MessageBoxW(window: *mut c_void, text: *const u16, title: *const u16, flags: u32) -> i32;
}

fn wide(text: &OsStr) -> Vec<u16> {
    text.encode_wide().chain(Some(0)).collect()
}
fn check(hr: i32, operation: &str) -> Result<()> {
    if hr < 0 {
        Err(format!("{operation}: HRESULT 0x{:08x}", hr as u32).into())
    } else {
        Ok(())
    }
}
struct Apartment;
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe { CoUninitialize() }
    }
}
struct ComPtr(*mut c_void);
impl Drop for ComPtr {
    fn drop(&mut self) {
        // All COM interfaces start with IUnknown, and this wrapper owns one reference.
        unsafe {
            ((**(self.0 as *mut *const UnknownVtable)).release)(self.0);
        }
    }
}

pub fn create(folder: &Path) -> Result<()> {
    let target = folder.join("lava-gui.exe");
    if !target.is_file() {
        return Err("Extract the complete ZIP before creating a shortcut.".into());
    }
    // COM initialization and all interface calls stay on the same thread. Each returned
    // interface is released before the apartment, including on error paths.
    unsafe {
        check(
            CoInitializeEx(ptr::null_mut(), 2),
            "Initialize Windows Shell",
        )?;
        let _apartment = Apartment;
        let mut raw = ptr::null_mut();
        check(
            CoCreateInstance(
                &CLSID_SHELL_LINK,
                ptr::null_mut(),
                1,
                &IID_SHELL_LINK_W,
                &mut raw,
            ),
            "Create ShellLink",
        )?;
        let link = ComPtr(raw);
        let vtable = &**(link.0 as *mut *const LinkVtable);
        check(
            (vtable.set_path)(link.0, wide(target.as_os_str()).as_ptr()),
            "Set target",
        )?;
        check(
            (vtable.set_description)(link.0, wide(OsStr::new("Lava")).as_ptr()),
            "Set description",
        )?;
        check(
            (vtable.set_working_directory)(link.0, wide(folder.as_os_str()).as_ptr()),
            "Set working directory",
        )?;
        let icon = folder.join("lava.ico");
        if icon.is_file() {
            check(
                (vtable.set_icon_location)(link.0, wide(icon.as_os_str()).as_ptr(), 0),
                "Set icon",
            )?;
        }
        let mut raw = ptr::null_mut();
        check(
            (vtable.unknown.query)(link.0, &IID_PERSIST_FILE, &mut raw),
            "Get IPersistFile",
        )?;
        let file = ComPtr(raw);
        let vtable = &**(file.0 as *mut *const PersistVtable);
        check(
            (vtable.save)(
                file.0,
                wide(folder.join("Lava.lnk").as_os_str()).as_ptr(),
                1,
            ),
            "Save Lava.lnk",
        )?;
    }
    Ok(())
}

pub fn show_error(message: &str) {
    unsafe {
        MessageBoxW(
            ptr::null_mut(),
            wide(OsStr::new(message)).as_ptr(),
            wide(OsStr::new("Lava launcher")).as_ptr(),
            0x10,
        );
    }
}
