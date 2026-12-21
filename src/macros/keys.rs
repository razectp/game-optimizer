//! Keyboard and mouse key catalog used by macro rules and platform backends.

/// Metadata describing a supported virtual key or mouse button.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeySpec {
    /// Canonical identifier stored in configuration (e.g. `"F1"`, `"SPACE"`).
    pub code: &'static str,
    /// Friendly label displayed in the Portuguese GUI.
    pub label: &'static str,
    /// Category label used to group keys in the selector.
    pub category: &'static str,
    /// Win32 Virtual-Key code (`VK_*`), or `0` for mouse buttons.
    pub vk: u16,
    /// Hardware Set-1 scan code embedded in `lParam`.
    pub scan_code: u8,
    /// Whether the key uses the extended-key flag (`bit 24` in `lParam`).
    pub extended: bool,
}

/// Complete catalog of keys and mouse buttons available for game macros.
pub const SUPPORTED_KEYS: &[KeySpec] = &[
    // Function keys
    KeySpec {
        code: "F1",
        label: "F1",
        category: "Teclas de Função",
        vk: 0x70,
        scan_code: 0x3B,
        extended: false,
    },
    KeySpec {
        code: "F2",
        label: "F2",
        category: "Teclas de Função",
        vk: 0x71,
        scan_code: 0x3C,
        extended: false,
    },
    KeySpec {
        code: "F3",
        label: "F3",
        category: "Teclas de Função",
        vk: 0x72,
        scan_code: 0x3D,
        extended: false,
    },
    KeySpec {
        code: "F4",
        label: "F4",
        category: "Teclas de Função",
        vk: 0x73,
        scan_code: 0x3E,
        extended: false,
    },
    KeySpec {
        code: "F5",
        label: "F5",
        category: "Teclas de Função",
        vk: 0x74,
        scan_code: 0x3F,
        extended: false,
    },
    KeySpec {
        code: "F6",
        label: "F6",
        category: "Teclas de Função",
        vk: 0x75,
        scan_code: 0x40,
        extended: false,
    },
    KeySpec {
        code: "F7",
        label: "F7",
        category: "Teclas de Função",
        vk: 0x76,
        scan_code: 0x41,
        extended: false,
    },
    KeySpec {
        code: "F8",
        label: "F8",
        category: "Teclas de Função",
        vk: 0x77,
        scan_code: 0x42,
        extended: false,
    },
    KeySpec {
        code: "F9",
        label: "F9",
        category: "Teclas de Função",
        vk: 0x78,
        scan_code: 0x43,
        extended: false,
    },
    KeySpec {
        code: "F10",
        label: "F10",
        category: "Teclas de Função",
        vk: 0x79,
        scan_code: 0x44,
        extended: false,
    },
    KeySpec {
        code: "F11",
        label: "F11",
        category: "Teclas de Função",
        vk: 0x7A,
        scan_code: 0x57,
        extended: false,
    },
    KeySpec {
        code: "F12",
        label: "F12",
        category: "Teclas de Função",
        vk: 0x7B,
        scan_code: 0x58,
        extended: false,
    },
    // Number row
    KeySpec {
        code: "1",
        label: "Tecla 1",
        category: "Números",
        vk: 0x31,
        scan_code: 0x02,
        extended: false,
    },
    KeySpec {
        code: "2",
        label: "Tecla 2",
        category: "Números",
        vk: 0x32,
        scan_code: 0x03,
        extended: false,
    },
    KeySpec {
        code: "3",
        label: "Tecla 3",
        category: "Números",
        vk: 0x33,
        scan_code: 0x04,
        extended: false,
    },
    KeySpec {
        code: "4",
        label: "Tecla 4",
        category: "Números",
        vk: 0x34,
        scan_code: 0x05,
        extended: false,
    },
    KeySpec {
        code: "5",
        label: "Tecla 5",
        category: "Números",
        vk: 0x35,
        scan_code: 0x06,
        extended: false,
    },
    KeySpec {
        code: "6",
        label: "Tecla 6",
        category: "Números",
        vk: 0x36,
        scan_code: 0x07,
        extended: false,
    },
    KeySpec {
        code: "7",
        label: "Tecla 7",
        category: "Números",
        vk: 0x37,
        scan_code: 0x08,
        extended: false,
    },
    KeySpec {
        code: "8",
        label: "Tecla 8",
        category: "Números",
        vk: 0x38,
        scan_code: 0x09,
        extended: false,
    },
    KeySpec {
        code: "9",
        label: "Tecla 9",
        category: "Números",
        vk: 0x39,
        scan_code: 0x0A,
        extended: false,
    },
    KeySpec {
        code: "0",
        label: "Tecla 0",
        category: "Números",
        vk: 0x30,
        scan_code: 0x0B,
        extended: false,
    },
    // Common action keys
    KeySpec {
        code: "SPACE",
        label: "Espaço",
        category: "Teclas Especiais",
        vk: 0x20,
        scan_code: 0x39,
        extended: false,
    },
    KeySpec {
        code: "TAB",
        label: "Tab",
        category: "Teclas Especiais",
        vk: 0x09,
        scan_code: 0x0F,
        extended: false,
    },
    KeySpec {
        code: "ENTER",
        label: "Enter",
        category: "Teclas Especiais",
        vk: 0x0D,
        scan_code: 0x1C,
        extended: false,
    },
    KeySpec {
        code: "SHIFT",
        label: "Shift",
        category: "Teclas Especiais",
        vk: 0x10,
        scan_code: 0x2A,
        extended: false,
    },
    KeySpec {
        code: "CTRL",
        label: "Ctrl",
        category: "Teclas Especiais",
        vk: 0x11,
        scan_code: 0x1D,
        extended: false,
    },
    KeySpec {
        code: "ALT",
        label: "Alt",
        category: "Teclas Especiais",
        vk: 0x12,
        scan_code: 0x38,
        extended: false,
    },
    KeySpec {
        code: "ESC",
        label: "Esc",
        category: "Teclas Especiais",
        vk: 0x1B,
        scan_code: 0x01,
        extended: false,
    },
    KeySpec {
        code: "BACKSPACE",
        label: "Backspace",
        category: "Teclas Especiais",
        vk: 0x08,
        scan_code: 0x0E,
        extended: false,
    },
    // Letters
    KeySpec {
        code: "Q",
        label: "Tecla Q",
        category: "Letras",
        vk: 0x51,
        scan_code: 0x10,
        extended: false,
    },
    KeySpec {
        code: "W",
        label: "Tecla W",
        category: "Letras",
        vk: 0x57,
        scan_code: 0x11,
        extended: false,
    },
    KeySpec {
        code: "E",
        label: "Tecla E",
        category: "Letras",
        vk: 0x45,
        scan_code: 0x12,
        extended: false,
    },
    KeySpec {
        code: "R",
        label: "Tecla R",
        category: "Letras",
        vk: 0x52,
        scan_code: 0x13,
        extended: false,
    },
    KeySpec {
        code: "T",
        label: "Tecla T",
        category: "Letras",
        vk: 0x54,
        scan_code: 0x14,
        extended: false,
    },
    KeySpec {
        code: "Y",
        label: "Tecla Y",
        category: "Letras",
        vk: 0x59,
        scan_code: 0x15,
        extended: false,
    },
    KeySpec {
        code: "U",
        label: "Tecla U",
        category: "Letras",
        vk: 0x55,
        scan_code: 0x16,
        extended: false,
    },
    KeySpec {
        code: "I",
        label: "Tecla I",
        category: "Letras",
        vk: 0x49,
        scan_code: 0x17,
        extended: false,
    },
    KeySpec {
        code: "O",
        label: "Tecla O",
        category: "Letras",
        vk: 0x4F,
        scan_code: 0x18,
        extended: false,
    },
    KeySpec {
        code: "P",
        label: "Tecla P",
        category: "Letras",
        vk: 0x50,
        scan_code: 0x19,
        extended: false,
    },
    KeySpec {
        code: "A",
        label: "Tecla A",
        category: "Letras",
        vk: 0x41,
        scan_code: 0x1E,
        extended: false,
    },
    KeySpec {
        code: "S",
        label: "Tecla S",
        category: "Letras",
        vk: 0x53,
        scan_code: 0x1F,
        extended: false,
    },
    KeySpec {
        code: "D",
        label: "Tecla D",
        category: "Letras",
        vk: 0x44,
        scan_code: 0x20,
        extended: false,
    },
    KeySpec {
        code: "F",
        label: "Tecla F",
        category: "Letras",
        vk: 0x46,
        scan_code: 0x21,
        extended: false,
    },
    KeySpec {
        code: "G",
        label: "Tecla G",
        category: "Letras",
        vk: 0x47,
        scan_code: 0x22,
        extended: false,
    },
    KeySpec {
        code: "H",
        label: "Tecla H",
        category: "Letras",
        vk: 0x48,
        scan_code: 0x23,
        extended: false,
    },
    KeySpec {
        code: "J",
        label: "Tecla J",
        category: "Letras",
        vk: 0x4A,
        scan_code: 0x24,
        extended: false,
    },
    KeySpec {
        code: "K",
        label: "Tecla K",
        category: "Letras",
        vk: 0x4B,
        scan_code: 0x25,
        extended: false,
    },
    KeySpec {
        code: "L",
        label: "Tecla L",
        category: "Letras",
        vk: 0x4C,
        scan_code: 0x26,
        extended: false,
    },
    KeySpec {
        code: "Z",
        label: "Tecla Z",
        category: "Letras",
        vk: 0x5A,
        scan_code: 0x2C,
        extended: false,
    },
    KeySpec {
        code: "X",
        label: "Tecla X",
        category: "Letras",
        vk: 0x58,
        scan_code: 0x2D,
        extended: false,
    },
    KeySpec {
        code: "C",
        label: "Tecla C",
        category: "Letras",
        vk: 0x43,
        scan_code: 0x2E,
        extended: false,
    },
    KeySpec {
        code: "V",
        label: "Tecla V",
        category: "Letras",
        vk: 0x56,
        scan_code: 0x2F,
        extended: false,
    },
    KeySpec {
        code: "B",
        label: "Tecla B",
        category: "Letras",
        vk: 0x42,
        scan_code: 0x30,
        extended: false,
    },
    KeySpec {
        code: "N",
        label: "Tecla N",
        category: "Letras",
        vk: 0x4E,
        scan_code: 0x31,
        extended: false,
    },
    KeySpec {
        code: "M",
        label: "Tecla M",
        category: "Letras",
        vk: 0x4D,
        scan_code: 0x32,
        extended: false,
    },
    // Navigation & Arrows
    KeySpec {
        code: "UP",
        label: "Seta Cima (↑)",
        category: "Navegação & Setas",
        vk: 0x26,
        scan_code: 0x48,
        extended: true,
    },
    KeySpec {
        code: "DOWN",
        label: "Seta Baixo (↓)",
        category: "Navegação & Setas",
        vk: 0x28,
        scan_code: 0x50,
        extended: true,
    },
    KeySpec {
        code: "LEFT",
        label: "Seta Esquerda (←)",
        category: "Navegação & Setas",
        vk: 0x25,
        scan_code: 0x4B,
        extended: true,
    },
    KeySpec {
        code: "RIGHT",
        label: "Seta Direita (→)",
        category: "Navegação & Setas",
        vk: 0x27,
        scan_code: 0x4D,
        extended: true,
    },
    KeySpec {
        code: "INSERT",
        label: "Insert",
        category: "Navegação & Setas",
        vk: 0x2D,
        scan_code: 0x52,
        extended: true,
    },
    KeySpec {
        code: "DELETE",
        label: "Delete",
        category: "Navegação & Setas",
        vk: 0x2E,
        scan_code: 0x53,
        extended: true,
    },
    KeySpec {
        code: "HOME",
        label: "Home",
        category: "Navegação & Setas",
        vk: 0x24,
        scan_code: 0x47,
        extended: true,
    },
    KeySpec {
        code: "END",
        label: "End",
        category: "Navegação & Setas",
        vk: 0x23,
        scan_code: 0x4F,
        extended: true,
    },
    KeySpec {
        code: "PAGEUP",
        label: "Page Up",
        category: "Navegação & Setas",
        vk: 0x21,
        scan_code: 0x49,
        extended: true,
    },
    KeySpec {
        code: "PAGEDOWN",
        label: "Page Down",
        category: "Navegação & Setas",
        vk: 0x22,
        scan_code: 0x51,
        extended: true,
    },
    // Numpad
    KeySpec {
        code: "NUM0",
        label: "Numpad 0",
        category: "Teclado Numérico",
        vk: 0x60,
        scan_code: 0x52,
        extended: false,
    },
    KeySpec {
        code: "NUM1",
        label: "Numpad 1",
        category: "Teclado Numérico",
        vk: 0x61,
        scan_code: 0x4F,
        extended: false,
    },
    KeySpec {
        code: "NUM2",
        label: "Numpad 2",
        category: "Teclado Numérico",
        vk: 0x62,
        scan_code: 0x50,
        extended: false,
    },
    KeySpec {
        code: "NUM3",
        label: "Numpad 3",
        category: "Teclado Numérico",
        vk: 0x63,
        scan_code: 0x51,
        extended: false,
    },
    KeySpec {
        code: "NUM4",
        label: "Numpad 4",
        category: "Teclado Numérico",
        vk: 0x64,
        scan_code: 0x4B,
        extended: false,
    },
    KeySpec {
        code: "NUM5",
        label: "Numpad 5",
        category: "Teclado Numérico",
        vk: 0x65,
        scan_code: 0x4C,
        extended: false,
    },
    KeySpec {
        code: "NUM6",
        label: "Numpad 6",
        category: "Teclado Numérico",
        vk: 0x66,
        scan_code: 0x4D,
        extended: false,
    },
    KeySpec {
        code: "NUM7",
        label: "Numpad 7",
        category: "Teclado Numérico",
        vk: 0x67,
        scan_code: 0x47,
        extended: false,
    },
    KeySpec {
        code: "NUM8",
        label: "Numpad 8",
        category: "Teclado Numérico",
        vk: 0x68,
        scan_code: 0x48,
        extended: false,
    },
    KeySpec {
        code: "NUM9",
        label: "Numpad 9",
        category: "Teclado Numérico",
        vk: 0x69,
        scan_code: 0x49,
        extended: false,
    },
    // Mouse buttons
    KeySpec {
        code: "MOUSE_LEFT",
        label: "Clique Esquerdo (Mouse)",
        category: "Mouse",
        vk: 0,
        scan_code: 0,
        extended: false,
    },
    KeySpec {
        code: "MOUSE_RIGHT",
        label: "Clique Direito (Mouse)",
        category: "Mouse",
        vk: 0,
        scan_code: 0,
        extended: false,
    },
];

/// Look up a [`KeySpec`] by its canonical code (case-insensitive).
pub fn find_key_spec(code: &str) -> Option<&'static KeySpec> {
    let trimmed = code.trim();
    SUPPORTED_KEYS
        .iter()
        .find(|spec| spec.code.eq_ignore_ascii_case(trimmed))
}

/// Return the friendly label for a key code, or a placeholder if unset.
pub fn key_display_label(code: &str) -> &str {
    if code.trim().is_empty() {
        return "Selecionar tecla...";
    }
    find_key_spec(code).map(|s| s.label).unwrap_or(code)
}

/// Build the Win32 `lParam` bitfield for `WM_KEYDOWN` / `WM_KEYUP`.
pub fn build_key_lparam(scan_code: u8, extended: bool, is_key_up: bool) -> isize {
    let mut lparam: isize = 1; // repeat count = 1
    lparam |= (scan_code as isize) << 16;
    if extended {
        lparam |= 1 << 24;
    }
    if is_key_up {
        lparam |= (1 << 30) | (1 << 31);
    }
    lparam
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_lookup_is_case_insensitive_and_complete() {
        let f1 = find_key_spec("f1").expect("F1 must exist");
        assert_eq!(f1.code, "F1");
        assert_eq!(f1.vk, 0x70);

        let space = find_key_spec("space").expect("SPACE must exist");
        assert_eq!(space.label, "Espaço");
        assert_eq!(space.vk, 0x20);
    }

    #[test]
    fn lparam_encodes_scancode_extended_and_transition_bits() {
        let down = build_key_lparam(0x3B, false, false);
        assert_eq!(down & 0xFFFF, 1);
        assert_eq!((down >> 16) & 0xFF, 0x3B);
        assert_eq!((down >> 24) & 1, 0);
        assert_eq!((down >> 31) & 1, 0);

        let up_ext = build_key_lparam(0x48, true, true);
        assert_eq!((up_ext >> 16) & 0xFF, 0x48);
        assert_eq!((up_ext >> 24) & 1, 1);
        assert_eq!((up_ext >> 30) & 1, 1);
        assert_eq!((up_ext >> 31) & 1, 1);
    }
}
