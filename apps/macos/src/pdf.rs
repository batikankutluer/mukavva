//! Writes the pages of a text to a PDF file with the drawing of macOS.

use std::path::Path;
use std::ptr::null;

use anyhow::{Context as _, Result};
use gpui::{FontWeight, Hsla, Pixels, Rgba, Size};
use gpui_markdown_editor::{PrintItem, PrintPage};
use objc2_core_foundation::{
    CFAttributedString, CFData, CFDictionary, CFRetained, CFString, CFType, CFURL, CFURLPathStyle,
    CGPoint, CGRect, CGSize,
};
use objc2_core_graphics::{
    CGBitmapInfo, CGColor, CGColorRenderingIntent, CGColorSpace, CGContext, CGDataProvider,
    CGImage, CGImageAlphaInfo, CGPDFContextClose, CGPDFContextCreateWithURL,
    CGPDFContextSetURLForRect,
};
use objc2_core_text::{
    CTFont, CTFontSymbolicTraits, CTFontUIFontType, CTLine, kCTFontAttributeName,
    kCTForegroundColorAttributeName,
};

/// Points per pixel of the page. Everything is drawn in pixels and scaled, since
/// the system font has another spacing at every size.
const SCALE: f64 = 72. / 96.;

fn pixels(length: Pixels) -> f64 {
    f64::from(length.as_f32())
}

fn font(family: &str, size: f64, weight: FontWeight, italic: bool) -> CFRetained<CTFont> {
    // Names with a dot are the hidden ones of the system font.
    let system = || {
        // SAFETY: No language is a valid choice.
        unsafe { CTFont::new_ui_font_for_language(CTFontUIFontType::System, size, None) }
    };
    let named = || {
        // SAFETY: No matrix is a valid choice.
        unsafe { CTFont::with_name(&CFString::from_str(family), size, null()) }
    };
    let font = match family.starts_with('.') {
        true => system().unwrap_or_else(named),
        false => named(),
    };
    let mut traits = CTFontSymbolicTraits::empty();
    if weight >= FontWeight::SEMIBOLD {
        traits |= CTFontSymbolicTraits::TraitBold;
    }
    if italic {
        traits |= CTFontSymbolicTraits::TraitItalic;
    }
    if traits.is_empty() {
        return font;
    }
    // SAFETY: No matrix is a valid choice.
    unsafe { font.copy_with_symbolic_traits(size, null(), traits, traits) }.unwrap_or(font)
}

fn draw_text(context: &CGContext, at: CGPoint, text: &str, font: &CTFont, color: Hsla) {
    let Rgba { r, g, b, a } = color.into();
    let color = CGColor::new_srgb(r.into(), g.into(), b.into(), a.into());
    // SAFETY: The keys are constants, and the values have the types that belong
    // to them.
    unsafe {
        let attributes = CFDictionary::<CFString, CFType>::from_slices(
            &[kCTFontAttributeName, kCTForegroundColorAttributeName],
            &[font.as_ref(), color.as_ref()],
        );
        let text = CFAttributedString::new(
            None,
            Some(&CFString::from_str(text)),
            Some(attributes.as_opaque()),
        );
        if let Some(text) = text {
            CGContext::set_text_position(Some(context), at.x, at.y);
            CTLine::with_attributed_string(&text).draw(context);
        }
    }
}

fn picture(image: &gpui::RenderImage) -> Option<CFRetained<CGImage>> {
    let size = image.size(0);
    let (width, height) = (size.width.0 as usize, size.height.0 as usize);
    let bytes = CFData::from_bytes(image.as_bytes(0)?);
    let provider = CGDataProvider::with_cf_data(Some(&bytes))?;
    let space = CGColorSpace::new_device_rgb()?;
    // BGRA in memory is ARGB in a little endian number.
    let layout = CGBitmapInfo(CGImageAlphaInfo::First.0) | CGBitmapInfo(2 << 12);
    // SAFETY: The data has four bytes for each pixel, and needs no decoding.
    unsafe {
        CGImage::new(
            width,
            height,
            8,
            32,
            width * 4,
            Some(&space),
            layout,
            Some(&provider),
            null(),
            true,
            CGColorRenderingIntent::RenderingIntentDefault,
        )
    }
}

pub fn write(path: &Path, pages: &[PrintPage], size: Size<Pixels>) -> Result<()> {
    let path = CFString::from_str(path.to_str().context("Dosya adı okunamıyor.")?);
    let url = CFURL::with_file_system_path(
        None,
        Some(&path),
        CFURLPathStyle::CFURLPOSIXPathStyle,
        false,
    )
    .context("Dosya adı okunamıyor.")?;
    let height = pixels(size.height);
    let sheet = CGRect::new(
        CGPoint::new(0., 0.),
        CGSize::new(pixels(size.width) * SCALE, height * SCALE),
    );
    // SAFETY: The rectangle outlives the call.
    let context = unsafe { CGPDFContextCreateWithURL(Some(&url), &sheet, None) }
        .context("PDF dosyası açılamadı.")?;
    let context = Some(&*context);
    // The page starts at the bottom in a PDF file.
    let place = |bounds: &gpui::Bounds<Pixels>| {
        CGRect::new(
            CGPoint::new(pixels(bounds.left()), height - pixels(bounds.bottom())),
            CGSize::new(pixels(bounds.size.width), pixels(bounds.size.height)),
        )
    };
    for page in pages {
        // SAFETY: The rectangle outlives the call.
        unsafe { CGContext::begin_page(context, &sheet) };
        CGContext::scale_ctm(context, SCALE, SCALE);
        for item in &page.items {
            match item {
                PrintItem::Text {
                    origin,
                    text,
                    family,
                    size,
                    weight,
                    italic,
                    color,
                } => {
                    let at = CGPoint::new(pixels(origin.x), height - pixels(origin.y));
                    let font = font(family, pixels(*size), *weight, *italic);
                    if let Some(context) = context {
                        draw_text(context, at, text, &font, *color);
                    }
                }
                PrintItem::Rect { bounds, color } => {
                    let Rgba { r, g, b, a } = (*color).into();
                    CGContext::set_rgb_fill_color(context, r.into(), g.into(), b.into(), a.into());
                    CGContext::fill_rect(context, place(bounds));
                }
                PrintItem::Image { bounds, image } => {
                    CGContext::draw_image(context, place(bounds), picture(image).as_deref());
                }
                PrintItem::Link { bounds, url } => {
                    if let Some(url) = CFURL::from_string(None, &CFString::from_str(url), None) {
                        // Unlike drawing, this does not follow the scale.
                        let area = place(bounds);
                        let area = CGRect::new(
                            CGPoint::new(area.origin.x * SCALE, area.origin.y * SCALE),
                            CGSize::new(area.size.width * SCALE, area.size.height * SCALE),
                        );
                        CGPDFContextSetURLForRect(context, &url, area);
                    }
                }
            }
        }
        CGContext::end_page(context);
    }
    CGPDFContextClose(context);
    Ok(())
}
