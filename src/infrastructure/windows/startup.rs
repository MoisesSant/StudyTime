/// Enables or disables automatic launch at Windows user sign-in via HKCU Run registry key.
pub fn set_start_with_windows(enabled: bool) -> Result<(), String> {
    #[cfg(windows)]
    {
        use std::env;

        use windows::Win32::System::Registry::HKEY_CURRENT_USER;
        use windows::Win32::System::Registry::REG_SZ;
        use windows::Win32::System::Registry::RegDeleteKeyValueW;
        use windows::Win32::System::Registry::RegSetKeyValueW;
        use windows::core::HSTRING;

        let subkey = HSTRING::from("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
        let value_name = HSTRING::from("StudyTime");

        if enabled {
            let exe_path = env::current_exe().map_err(|err| err.to_string())?;
            let command = HSTRING::from(format!("\"{}\"", exe_path.display()));
            let bytes = unsafe {
                std::slice::from_raw_parts(
                    command.as_ptr().cast::<u8>(),
                    (command.len() + 1) * std::mem::size_of::<u16>(),
                )
            };
            let result = unsafe {
                RegSetKeyValueW(
                    HKEY_CURRENT_USER,
                    &subkey,
                    &value_name,
                    REG_SZ.0,
                    Some(bytes.as_ptr().cast()),
                    bytes.len() as u32,
                )
            };
            if result.is_err() {
                return Err(format!(
                    "Falha ao registrar inicialização automática: {result:?}"
                ));
            }
        } else {
            let _ = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, &subkey, &value_name) };
        }
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = enabled;
        Ok(())
    }
}
