use windows_sys::Win32::UI::Controls::Dialogs::*;

fn open(
    owner: usize,
    save: bool,
    default_name: &str,
    filter_label: &str,
    extension: &str,
) -> Result<Option<String>, String> {
    let mut name = vec![0u16; 16384];
    if save {
        for (dst, src) in name.iter_mut().zip(default_name.encode_utf16()) {
            *dst = src;
        }
    }
    let filter: Vec<_> = format!("{filter_label}\0*.{extension}\0\0")
        .encode_utf16()
        .collect();
    let ext: Vec<_> = format!("{extension}\0").encode_utf16().collect();
    let mut picker = OPENFILENAMEW {
        lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: owner as _,
        lpstrFilter: filter.as_ptr(),
        lpstrFile: name.as_mut_ptr(),
        nMaxFile: name.len() as u32,
        lpstrDefExt: ext.as_ptr(),
        Flags: OFN_EXPLORER
            | OFN_NOCHANGEDIR
            | OFN_HIDEREADONLY
            | OFN_PATHMUSTEXIST
            | OFN_DONTADDTORECENT
            | if save {
                OFN_NOTESTFILECREATE
            } else {
                OFN_FILEMUSTEXIST
            },
        ..Default::default()
    };
    let ok = unsafe {
        if save {
            GetSaveFileNameW(&mut picker)
        } else {
            GetOpenFileNameW(&mut picker)
        }
    };
    if ok == 0 {
        if unsafe { CommDlgExtendedError() } != 0 {
            return Err("Could not open the file dialog".into());
        }
        return Ok(None);
    }
    let len = name.iter().position(|&n| n == 0).ok_or("Invalid path")?;
    let file = String::from_utf16(&name[..len]).map_err(|_| "Invalid path")?;
    let suffix = format!(".{extension}");
    if !file.to_ascii_lowercase().ends_with(&suffix) || file.len() > 48000 {
        return Err(format!("Choose a .{extension} file with a shorter path"));
    }
    Ok(Some(file))
}

pub fn choose(owner: usize, save: bool) -> Result<Option<String>, String> {
    open(owner, save, "mnemis-report.json", "Mnemis JSON", "json")
}

pub fn choose_png(owner: usize) -> Result<Option<String>, String> {
    open(owner, true, "Mnemis-incident.png", "PNG image", "png")
}
