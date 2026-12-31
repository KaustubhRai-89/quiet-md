//! A Markdown file as the page Quick Look shows. Only reads: nothing is written, no library is opened.

use fdl_core::{clip_html, markdown, model::{Block, BlockKind}, text_file};
use std::path::Path;
use std::time::Duration;

/// As much of a long file as is shown: a preview has to be there at once.
const MOST: usize = 1024 * 1024;
/// As many bytes of pictures as one page carries; a picture past them shows as its name.
const PICTURES: u64 = 32 * 1024 * 1024;
const CSS: &str = include_str!("page.css");

/// The page, without its pictures when they take longer than `wait`: in 文稿, 桌面 and 下载 the first read of a file
/// beside this one has macOS ask the person, and the read stands still until they answer. The next preview has them.
pub fn page_within(path: &Path, wait: Duration) -> Option<String> {
    let (tx, rx) = std::sync::mpsc::channel();
    let p = path.to_path_buf();
    std::thread::spawn(move || { let _ = tx.send(page(&p, true)); });
    rx.recv_timeout(wait).unwrap_or_else(|_| page(path, false))
}

/// The file as one HTML page, with `pictures` inside it (an extension's page can't read them itself).
/// None: it can't be read as text.
pub fn page(path: &Path, pictures: bool) -> Option<String> {
    let mut text = text_file::head(path, MOST).ok()?;
    let cut = std::fs::metadata(path).is_ok_and(|m| m.len() > MOST as u64);
    if cut { text.truncate(text.rfind('\n').unwrap_or(text.len())); }
    let name = path.file_stem().unwrap_or_default().to_string_lossy();
    let mut doc = markdown::parse_file(&text, &name, path.parent().filter(|_| pictures));
    fit(&mut doc.blocks, &mut if pictures { PICTURES } else { 0 });
    // Sources are absolute once read from the file's folder, so any folder's picture is found (`../img/a.png`).
    let body = clip_html::blocks_to_html(&doc.blocks, Path::new("/"));
    let more = if cut { "<p class=\"more\">…</p>" } else { "" };
    Some(format!("<!DOCTYPE html><html><head><meta charset=\"utf-8\"><style>{CSS}</style></head><body>{body}{more}</body></html>"))
}

/// Tables without the widths they are read with, so the page fits each column to its text; pictures while `left` lasts.
fn fit(blocks: &mut [Block], left: &mut u64) {
    for b in blocks {
        match &mut b.kind {
            BlockKind::Table(t) => {
                t.col_widths.clear();
                for c in t.rows.iter_mut().flatten() { fit(&mut c.blocks, left); }
            }
            BlockKind::Image { src, .. } if !src.contains("://") && !src.starts_with("data:") => {
                let size = if *left == 0 { None } else { std::fs::metadata(&*src).ok().map(|m| m.len()) };
                match size.and_then(|n| left.checked_sub(n)) {
                    Some(l) => *left = l,
                    None => {
                        let name = Path::new(&*src).file_name().unwrap_or_default().to_string_lossy().into_owned();
                        b.kind = BlockKind::Text;
                        b.text = fdl_core::model::RichText::plain(&name);
                    }
                }
            }
            _ => {}
        }
        fit(&mut b.children, left);
    }
}

/// `page_within` for the extension (`Preview.m`): the bytes, freed with `quiet_preview_free`; null when there is none.
/// # Safety
/// `path` is a NUL-terminated string and `len` can be written.
#[cfg(target_os = "macos")]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quiet_preview(path: *const std::ffi::c_char, len: *mut usize) -> *mut u8 {
    use std::os::unix::ffi::OsStrExt as _;
    let path = unsafe { std::ffi::CStr::from_ptr(path) }.to_bytes().to_vec();
    let html = std::panic::catch_unwind(|| page_within(Path::new(std::ffi::OsStr::from_bytes(&path)), Duration::from_secs(2))).ok().flatten();
    let Some(html) = html else { return std::ptr::null_mut() };
    let b = html.into_bytes().into_boxed_slice();
    unsafe { *len = b.len() };
    Box::into_raw(b).cast()
}

/// # Safety
/// `p` and `len` are what `quiet_preview` gave.
#[cfg(target_os = "macos")]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn quiet_preview_free(p: *mut u8, len: usize) {
    if !p.is_null() { drop(unsafe { Box::from_raw(std::ptr::slice_from_raw_parts_mut(p, len)) }) }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_page_has_the_text_and_the_pictures_beside_the_file() {
        let d = std::env::temp_dir().join(format!("quiet-ql-{}", std::process::id()));
        std::fs::create_dir_all(d.join("notes")).unwrap();
        std::fs::create_dir_all(d.join("img")).unwrap();
        std::fs::write(d.join("img/a.png"), b"\x89PNG\r\n\x1a\n0000").unwrap();
        let md = "# 标题\n\n- [x] done\n\n| a | b |\n| - | - |\n| 1 | 2 |\n\n![](../img/a.png)\n\n<script>alert(1)</script>\n";
        std::fs::write(d.join("notes/n.md"), md).unwrap();
        let h = super::page(&d.join("notes/n.md"), true).unwrap();
        let bare = super::page(&d.join("notes/n.md"), false).unwrap();
        assert!(bare.contains("标题</h1>") && !bare.contains("data:image"), "{bare}");
        std::fs::remove_dir_all(&d).unwrap();
        for s in ["标题</h1>", "type=\"checkbox\" disabled checked", "<th>", "data:image/png;base64,"] { assert!(h.contains(s), "{s}\n{h}") }
        assert!(!h.contains("<script>"), "{h}");
    }
}
