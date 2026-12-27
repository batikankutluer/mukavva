Copy of https://github.com/taulit/gpui-markdown-editor at da63375c66ae02635108ab214c6ab7d2de2ed418 (Apache-2.0) without its test files, changed for this app:

- Popups are drawn above what the app draws over the text.
- The format bar only offers the rows and columns of a table (`src/editor/ui/format_bar.rs`).
- `MarkdownEditor::scroll_extent`, so that the app can draw a sheet of paper behind the text.
- `MarkdownEditor::can_undo`, `can_redo`, `has_mark`, `current_kind` and `edit_link`, for the toolbar of the app.
- Popups have no shadow.
- Blocks have no drag handles.
