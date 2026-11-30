use windows::core::PWSTR;
use windows::Win32::Globalization::{GetUserPreferredUILanguages, MUI_LANGUAGE_NAME};

use crate::model::i18n::Locale;

pub fn windows_ui_locale() -> Locale {
    let mut count = 0;
    let mut len = 0;
    unsafe {
        if GetUserPreferredUILanguages(MUI_LANGUAGE_NAME, &mut count, PWSTR::null(), &mut len)
            .is_err()
        {
            return Locale::default();
        }
    }
    let mut buffer = vec![0u16; len as usize];
    if buffer.is_empty() {
        return Locale::default();
    }
    unsafe {
        if GetUserPreferredUILanguages(
            MUI_LANGUAGE_NAME,
            &mut count,
            PWSTR(buffer.as_mut_ptr()),
            &mut len,
        )
        .is_err()
        {
            return Locale::default();
        }
    }
    Locale::from_preferred_tags(
        buffer
            .split(|&unit| unit == 0)
            .take(count as usize)
            .filter_map(|tag| String::from_utf16(tag).ok()),
    )
}
