use std::borrow::Cow;

use gpui::{AssetSource, Result, SharedString};
use gpui_kit_assets::Assets;

gpui_kit_assets::icon_assets!(
    Extra,
    [
        Archive,
        BookMarked,
        BookOpen,
        BookPlus,
        ClipboardPaste,
        ClipboardType,
        Copy,
        ArrowLeft,
        Github,
        Globe,
        House,
        GraduationCap,
        Newspaper,
        Scissors,
        SquareDashedText,
        Clock,
        Download,
        ImagePlus,
        Link,
        List,
        FileDown,
        Superscript,
        StickyNote,
        ListIndentDecrease,
        ListIndentIncrease,
        UnfoldVertical,
        TextAlignCenter,
        TextAlignEnd,
        TextAlignJustify,
        TextAlignStart,
        ListOrdered,
        PenLine,
        SpellCheck,
        Table,
        TextQuote,
        Trash,
        X
    ]
);

/// The inkwell and the name of the app, set in Newsreader. The pot is as high
/// as the capital letter, and the feather rises above it.
pub const WORDMARK: &str = "icons/mukavva-wordmark.svg";
/// Width by height.
pub const WORDMARK_RATIO: f32 = 5.798;

/// The icons of the component library, and the others this app uses.
pub struct Icons;

impl AssetSource for Icons {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if path == WORDMARK {
            return Ok(Some(Cow::Borrowed(include_bytes!(
                "../assets/wordmark.svg"
            ))));
        }
        match Extra.load(path)? {
            Some(icon) => Ok(Some(icon)),
            None => Assets.load(path),
        }
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut icons = Extra.list(path)?;
        icons.extend(Assets.list(path)?);
        Ok(icons)
    }
}
