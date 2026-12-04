// Keyboard layouts installed in Windows, read as tables of what each key types, so that the
// search understands a query typed in the wrong layout (TASK-55): "іуфкср", typed with the
// Ukrainian layout on the keys of "search", also finds "search".
//
// The tables come from Windows itself, for the layouts the user has installed
// (`InstalledLayouts`), so every layout works without tables written by hand. Nothing in
// Windows changes: the layouts are only read, none is loaded, activated or switched, and the
// keyboard state of the thread stays as it was.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// The keys a query is converted on, by scan code: the code of the physical key, the same in
/// every layout (scan code set 1 of a PC keyboard). A query is converted key by key, so a
/// character becomes what the same physical key types in the other layout: the key of "z" in
/// the English layout types "y" in the German one and "я" in the Ukrainian one.
///
/// The keys of the main typing area: the row of digits, the three rows of letters, and the
/// keys around them that type punctuation, or letters in some layouts. Space is left out: it
/// types a space in every layout, and the search splits the query into words there.
#[rustfmt::skip]
pub const KEYS: [u32; 48] = [
    // 1 2 3 4 5 6 7 8 9 0 - =
    0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0A, 0x0B, 0x0C, 0x0D,
    // Q W E R T Y U I O P [ ]
    0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A, 0x1B,
    // A S D F G H J K L ; '
    0x1E, 0x1F, 0x20, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27, 0x28,
    // ` (left of 1) and \
    0x29, 0x2B,
    // Z X C V B N M , . /
    0x2C, 0x2D, 0x2E, 0x2F, 0x30, 0x31, 0x32, 0x33, 0x34, 0x35,
    // The extra key of European keyboards, between the left Shift and Z
    0x56,
];

/// The shift states each key is read in, in this order: alone, with Shift, with AltGr
/// (Ctrl+Alt), with Shift and AltGr.
pub const LEVELS: usize = 4;

/// What one layout types on the `KEYS`: `keys[i][level]` for `KEYS[i]`. `None` where the key
/// types nothing in that shift state, starts an accent for the next key (a dead key), or types
/// more than one character.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LayoutTable {
    pub keys: Vec<[Option<char>; LEVELS]>,
}

/// Rewrites text typed in one layout into what the same keys type in another layout: one map
/// for each ordered pair of different layouts. A character that the first layout does not type
/// on the `KEYS`, or whose key types nothing in the other layout, stays as it is, so a query
/// typed partly in each layout is converted too.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LayoutConverter {
    maps: Vec<HashMap<char, char>>,
}

impl LayoutConverter {
    /// The converter between every two of `tables`. With fewer than two layouts there is
    /// nothing to convert, and the search stays as it was before TASK-55.
    pub fn new(tables: &[LayoutTable]) -> Self {
        let mut maps: Vec<HashMap<char, char>> = Vec::new();
        for (i, from) in tables.iter().enumerate() {
            // Where `from` types each character. A character on several keys counts at the
            // first one, without Shift and AltGr before with them.
            let mut place: HashMap<char, (usize, usize)> = HashMap::new();
            for level in 0..LEVELS {
                for (key, chars) in from.keys.iter().enumerate() {
                    if let Some(c) = chars[level] {
                        place.entry(c).or_insert((key, level));
                    }
                }
            }
            for (j, to) in tables.iter().enumerate() {
                if i == j {
                    continue;
                }
                let map: HashMap<char, char> = place
                    .iter()
                    .filter_map(|(&c, &(key, level))| {
                        let other = to.keys.get(key)?[level]?;
                        (other != c).then_some((c, other))
                    })
                    .collect();
                // Two identical layouts, or two pairs that convert the same way.
                if !map.is_empty() && !maps.contains(&map) {
                    maps.push(map);
                }
            }
        }
        LayoutConverter { maps }
    }

    /// `text` as the same keys type it in each other layout: each different result once, in
    /// the order of the layouts, and never `text` itself.
    pub fn variants(&self, text: &str) -> Vec<String> {
        let mut variants: Vec<String> = Vec::new();
        for map in &self.maps {
            let variant: String = text.chars().map(|c| *map.get(&c).unwrap_or(&c)).collect();
            if variant != text && !variants.contains(&variant) {
                variants.push(variant);
            }
        }
        variants
    }
}

/// The converter for the layouts installed now. Windows is asked for the list of layouts at
/// every search (a cheap call); their tables are read again only when the list has changed,
/// for example after the user added a layout in the Windows settings.
#[derive(Default)]
pub struct InstalledLayouts {
    last: Mutex<Option<(Vec<isize>, Arc<LayoutConverter>)>>,
}

impl InstalledLayouts {
    pub fn converter(&self) -> Arc<LayoutConverter> {
        self.converter_for(layout_list(), read_table)
    }

    /// The converter for the layouts `list`, whose tables `read` reads.
    fn converter_for(
        &self,
        list: Vec<isize>,
        read: impl Fn(isize) -> LayoutTable,
    ) -> Arc<LayoutConverter> {
        let mut last = self.last.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((seen, converter)) = &*last {
            if *seen == list {
                return converter.clone();
            }
        }
        let tables: Vec<LayoutTable> = list.iter().map(|&layout| read(layout)).collect();
        let converter = Arc::new(LayoutConverter::new(&tables));
        *last = Some((list, converter.clone()));
        converter
    }
}

/// The layouts installed for the user (the input languages of the language bar), by their
/// handle (HKL), as Windows lists them.
#[cfg(target_os = "windows")]
pub fn layout_list() -> Vec<isize> {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetKeyboardLayoutList;

    let count = unsafe { GetKeyboardLayoutList(0, std::ptr::null_mut()) };
    if count <= 0 {
        return Vec::new();
    }
    let mut list = vec![0isize; count as usize];
    let got = unsafe { GetKeyboardLayoutList(count, list.as_mut_ptr()) };
    list.truncate(got.max(0) as usize);
    list
}

#[cfg(not(target_os = "windows"))]
pub fn layout_list() -> Vec<isize> {
    Vec::new()
}

/// What the layout `layout` (a handle from `layout_list`) types on the `KEYS`, as Windows
/// translates the key presses.
#[cfg(target_os = "windows")]
pub fn read_table(layout: isize) -> LayoutTable {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{MapVirtualKeyExW, MAPVK_VSC_TO_VK};

    let keys = KEYS
        .iter()
        .map(|&scan| {
            let mut chars = [None; LEVELS];
            // The layout's own key code for this physical key: it differs between layouts
            // (the key of "z" in English is the key "Y" in German).
            let vk = unsafe { MapVirtualKeyExW(scan, MAPVK_VSC_TO_VK, layout) };
            if vk != 0 {
                for (level, slot) in chars.iter_mut().enumerate() {
                    *slot = key_char(vk, scan, level, layout);
                }
            }
            chars
        })
        .collect();
    LayoutTable { keys }
}

#[cfg(not(target_os = "windows"))]
pub fn read_table(_layout: isize) -> LayoutTable {
    LayoutTable::default()
}

/// The one character that the key `vk` (scan code `scan`) types in the shift state `level`.
#[cfg(target_os = "windows")]
fn key_char(vk: u32, scan: u32, level: usize, layout: isize) -> Option<char> {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        ToUnicodeEx, VK_CONTROL, VK_MENU, VK_SHIFT,
    };

    // Asks ToUnicodeEx to leave the keyboard state of the thread as it is (Windows 10 1607
    // and newer). Without it, a dead key would leave its accent waiting for the next key
    // pressed in this thread.
    const KEEP_KEYBOARD_STATE: u32 = 4;
    const DOWN: u8 = 0x80;

    let mut state = [0u8; 256];
    if level & 1 != 0 {
        state[VK_SHIFT as usize] = DOWN;
    }
    if level & 2 != 0 {
        // AltGr is Ctrl+Alt for the layout.
        state[VK_CONTROL as usize] = DOWN;
        state[VK_MENU as usize] = DOWN;
    }
    let mut buf = [0u16; 8];
    let translate = |buf: &mut [u16; 8]| unsafe {
        ToUnicodeEx(
            vk,
            scan,
            state.as_ptr(),
            buf.as_mut_ptr(),
            buf.len() as i32,
            KEEP_KEYBOARD_STATE,
            layout,
        )
    };
    let count = translate(&mut buf);
    if count < 0 {
        // A dead key. An older Windows that ignores the flag above keeps its accent waiting;
        // the same key once more types it and clears the state again.
        translate(&mut buf);
        return None;
    }
    if count != 1 {
        return None;
    }
    char::from_u32(u32::from(buf[0])).filter(|c| !c.is_control() && !c.is_whitespace())
}

/// Tables of real layouts, for the tests of this module and of the search.
#[cfg(test)]
pub(crate) mod test_tables {
    use super::*;

    /// Marks a key that types nothing in that shift state.
    const NONE: char = '·';

    /// A table from one string per shift state (`LEVELS`), each with one character for each
    /// of the `KEYS`, in their order.
    pub fn table(levels: [&str; LEVELS]) -> LayoutTable {
        let levels: Vec<Vec<char>> = levels.iter().map(|l| l.chars().collect()).collect();
        for level in &levels {
            assert_eq!(level.len(), KEYS.len(), "one character per key: {level:?}");
        }
        let keys = (0..KEYS.len())
            .map(|key| {
                let mut chars = [None; LEVELS];
                for (level, slot) in chars.iter_mut().enumerate() {
                    let c = levels[level][key];
                    *slot = (c != NONE).then_some(c);
                }
                chars
            })
            .collect();
        LayoutTable { keys }
    }

    /// The table as the `table` strings, `NONE` where a key types nothing.
    pub fn rows(table: &LayoutTable) -> [String; LEVELS] {
        std::array::from_fn(|level| {
            table
                .keys
                .iter()
                .map(|chars| chars[level].unwrap_or(NONE))
                .collect()
        })
    }

    /// A shift state in which no key types anything.
    fn nothing() -> String {
        NONE.to_string().repeat(KEYS.len())
    }

    // Each row below is split as `KEYS` is: the row of digits, the rows of Q, A and Z with the
    // keys ` and \ between the last two, and the extra key of European keyboards.

    /// English (United States), 00000409, as Windows 11 reads it (`print_installed_tables`).
    pub fn en_us() -> LayoutTable {
        table([
            concat!(
                "1234567890-=",
                "qwertyuiop[]",
                "asdfghjkl;'",
                "`\\",
                "zxcvbnm,./",
                "\\"
            ),
            concat!(
                "!@#$%^&*()_+",
                "QWERTYUIOP{}",
                "ASDFGHJKL:\"",
                "~|",
                "ZXCVBNM<>?",
                "|"
            ),
            &nothing(),
            &nothing(),
        ])
    }

    /// Ukrainian (Enhanced), 00020422, as Windows 11 reads it (`print_installed_tables`).
    pub fn uk() -> LayoutTable {
        table([
            concat!(
                "1234567890-=",
                "йцукенгшщзхї",
                "фівапролджє",
                "'\\",
                "ячсмитьбю.",
                "ґ"
            ),
            concat!(
                "!\"№;%:?*()_+",
                "ЙЦУКЕНГШЩЗХЇ",
                "ФІВАПРОЛДЖЄ",
                "₴/",
                "ЯЧСМИТЬБЮ,",
                "Ґ"
            ),
            concat!(
                "············",
                "······ґ·····",
                "···········",
                "··",
                "··········",
                "·"
            ),
            concat!(
                "············",
                "······Ґ·····",
                "···········",
                "··",
                "··········",
                "·"
            ),
        ])
    }

    /// German, 00000407, from the table of Windows' KBDGR.DLL at kbdlayout.info, as
    /// `read_table` reads it: without the dead keys (^, ´ and `) and without the control
    /// codes that Ctrl+Alt gives on some keys.
    pub fn de() -> LayoutTable {
        table([
            concat!(
                "1234567890ß·",
                "qwertzuiopü+",
                "asdfghjklöä",
                "·#",
                "yxcvbnm,.-",
                "<"
            ),
            concat!(
                "!\"§$%&/()=?·",
                "QWERTZUIOPÜ*",
                "ASDFGHJKLÖÄ",
                "°'",
                "YXCVBNM;:_",
                ">"
            ),
            concat!(
                "·²³···{[]}\\·",
                "@·€········~",
                "···········",
                "··",
                "······µ···",
                "|"
            ),
            concat!(
                "··········ẞ·",
                "············",
                "···········",
                "··",
                "··········",
                "·"
            ),
        ])
    }
}

#[cfg(test)]
mod tests {
    use super::test_tables::*;
    use super::*;

    fn strings(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn test_english_and_ukrainian_convert_both_ways() {
        let en_uk = LayoutConverter::new(&[en_us(), uk()]);
        assert_eq!(en_uk.variants("іуфкср"), strings(&["search"]));
        assert_eq!(en_uk.variants("search"), strings(&["іуфкср"]));
        assert_eq!(en_uk.variants("ІУФКСР"), strings(&["SEARCH"]));
        assert_eq!(en_uk.variants("ghbdsn"), strings(&["привіт"]));
    }

    #[test]
    fn test_conversion_goes_by_the_physical_key() {
        // The key of the English "z" types "y" in German and "я" in Ukrainian; the German "z"
        // is on the key of the English "y", which types "н" in Ukrainian.
        let all = LayoutConverter::new(&[en_us(), uk(), de()]);
        let mut variants = all.variants("zoo");
        variants.sort();
        assert_eq!(variants, strings(&["yoo", "нщщ", "ящщ"]));
        // German letters are on keys that type punctuation in English and letters in Ukrainian.
        assert!(all.variants("über").contains(&"[ber".to_string()));
        assert!(all.variants("über").contains(&"хиук".to_string()));
        assert!(all.variants("straße").contains(&"stra-e".to_string()));
    }

    #[test]
    fn test_punctuation_and_digits_convert_by_key() {
        let en_uk = LayoutConverter::new(&[en_us(), uk()]);
        // Digits are on the same keys in both. The English "," and "." are on the keys of "б"
        // and "ю"; the Ukrainian "." and "," are on the key of the English "/", without and
        // with Shift.
        assert_eq!(en_uk.variants("1.2,3"), strings(&["1ю2б3", "1/2?3"]));
        assert_eq!(en_uk.variants("a,b"), strings(&["фби", "a?b"]));
    }

    #[test]
    fn test_characters_on_no_key_of_the_first_layout_stay() {
        let en_uk = LayoutConverter::new(&[en_us(), uk()]);
        // "s" is on no key of the Ukrainian layout: it stays while the rest is converted.
        assert!(en_uk.variants("sуфкср").contains(&"search".to_string()));
        // Same on both layouts, or on no key of either.
        assert!(en_uk.variants("2024").is_empty());
        assert!(en_uk.variants("€😀").is_empty());
    }

    #[test]
    fn test_keys_without_a_counterpart_stay() {
        let en_de = LayoutConverter::new(&[en_us(), de()]);
        // The German AltGr+Q (@) has nothing on AltGr+Q in English, so only the English "@"
        // (Shift+2) is converted: to the German Shift+2.
        assert_eq!(en_de.variants("@"), strings(&["\""]));
        // The key left of 1 is a dead key (^) in German: the English "`" there stays.
        assert!(en_de.variants("`").is_empty());
    }

    #[test]
    fn test_nothing_to_convert_with_fewer_than_two_layouts() {
        assert!(LayoutConverter::new(&[]).variants("іуфкср").is_empty());
        assert!(LayoutConverter::new(&[uk()]).variants("іуфкср").is_empty());
        assert!(LayoutConverter::new(&[en_us(), en_us()])
            .variants("search")
            .is_empty());
    }

    #[test]
    fn test_installed_layouts_read_again_only_when_the_list_changes() {
        let read = |layout: isize| match layout {
            1 => en_us(),
            2 => uk(),
            _ => de(),
        };
        let installed = InstalledLayouts::default();
        let first = installed.converter_for(vec![1, 2], read);
        assert_eq!(first.variants("іуфкср"), strings(&["search"]));
        let again = installed.converter_for(vec![1, 2], |_| panic!("read again"));
        assert!(Arc::ptr_eq(&first, &again));
        // German added: read again.
        let more = installed.converter_for(vec![1, 2, 3], read);
        assert!(more.variants("yoo").contains(&"zoo".to_string()));
        // Ukrainian removed.
        let fewer = installed.converter_for(vec![1, 3], read);
        assert!(fewer.variants("іуфкср").is_empty());
    }

    /// The base characters of the letter rows Q, A and Z.
    fn letters(table: &LayoutTable) -> String {
        let base: Vec<char> = rows(table)[0].chars().collect();
        [&base[12..24], &base[24..35], &base[37..47]]
            .concat()
            .into_iter()
            .collect()
    }

    /// The tables Windows gives for the layouts installed on this computer. GitHub's runners
    /// have only English (United States); a Ukrainian layout is checked where it is installed.
    #[cfg(target_os = "windows")]
    #[test]
    fn test_tables_read_from_windows() {
        let list = layout_list();
        assert!(!list.is_empty(), "Windows lists at least the layout in use");
        for layout in list {
            let table = read_table(layout);
            assert_eq!(table.keys.len(), KEYS.len());
            if layout == 0x0409_0409 {
                assert_eq!(rows(&table), rows(&en_us()));
            }
            if layout & 0xFFFF == 0x0422 {
                assert_eq!(letters(&table), letters(&uk()));
            }
        }
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn test_installed_english_and_ukrainian_convert() {
        let list = layout_list();
        let installed = |language: isize| list.iter().any(|&l| l & 0xFFFF == language);
        if installed(0x0409) && installed(0x0422) {
            let converter = InstalledLayouts::default().converter();
            assert!(converter.variants("іуфкср").contains(&"search".to_string()));
        }
    }

    /// Prints the tables of the layouts installed on this computer in the form of
    /// `test_tables::table`, to add a layout to the tests:
    /// `cargo test --lib print_installed_tables -- --ignored --nocapture`
    #[test]
    #[ignore = "prints the installed layouts, run by hand"]
    fn print_installed_tables() {
        for layout in layout_list() {
            println!("layout {layout:#x}");
            for row in rows(&read_table(layout)) {
                println!("    {row:?},");
            }
        }
    }
}
