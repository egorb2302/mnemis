use windows_sys::Win32::UI::Controls::Dialogs::*;

pub fn choose(owner: usize, save: bool) -> Result<Option<String>, String> {
    let mut name = vec![0u16; 16384];
    if save {
        for (dst, src) in name.iter_mut().zip("mnemis-report.json".encode_utf16()) {
            *dst = src;
        }
    }
    let filter: Vec<_> = "Mnemis JSON\0*.json\0\0".encode_utf16().collect();
    let ext: Vec<_> = "json\0".encode_utf16().collect();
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
            return Err("Не удалось открыть диалог выбора файла".into());
        }
        return Ok(None);
    }
    let len = name
        .iter()
        .position(|&n| n == 0)
        .ok_or("Недопустимый путь")?;
    let file = String::from_utf16(&name[..len]).map_err(|_| "Недопустимый путь")?;
    if !file.to_ascii_lowercase().ends_with(".json") || file.len() > 48000 {
        return Err("Выбери файл .json с более коротким путём".into());
    }
    Ok(Some(file))
}
