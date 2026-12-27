//! The table bar above the toolbar of the host: adds and deletes rows and
//! columns while the caret or the selection is in a table. The host offers
//! all other formatting.

use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement as _, IntoElement as _, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, Window, div, px,
};

use super::super::MarkdownEditor;
use super::{Palette, panel, tool_button};
use crate::edit::Selection;

#[derive(Clone, Copy)]
enum Tool {
    AddRow,
    AddColumn,
    DeleteRow,
    DeleteColumn,
}

const TOOLS: [(Tool, &str, &str); 4] = [
    (Tool::AddRow, "format-add-row", "format.add_row"),
    (Tool::AddColumn, "format-add-column", "format.add_column"),
    (Tool::DeleteRow, "format-delete-row", "format.delete_row"),
    (
        Tool::DeleteColumn,
        "format-delete-column",
        "format.delete_column",
    ),
];

impl MarkdownEditor {
    fn in_table(&self) -> bool {
        self.state.current_cell().is_some()
            || matches!(self.state.selection, Selection::Cells { .. })
    }

    fn run_tool(&mut self, tool: Tool, window: &mut Window, cx: &mut Context<Self>) {
        let state = &mut self.state;
        match tool {
            Tool::AddRow => state.table_insert_row(true),
            Tool::AddColumn => state.table_insert_column(true),
            Tool::DeleteRow => state.table_remove_row(),
            Tool::DeleteColumn => state.table_remove_column(),
        };
        self.after_change(false, window, cx);
    }

    pub(in crate::editor) fn render_format_bar(
        &mut self,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if !self.options.ui.format_bar
            || !self.focused
            || self.drag.is_some()
            || self.prompt.is_some()
            || !self.in_table()
        {
            return None;
        }
        let palette = Palette::new(cx);
        let buttons = TOOLS.map(|(tool, id, label)| {
            let label = self.tr(label);
            tool_button(id, &palette, false, label.clone())
                .h(px(28.))
                .px(px(10.))
                .text_size(px(15.))
                .font_weight(FontWeight::NORMAL)
                .role(gpui::Role::Button)
                .aria_label(label)
                .on_click(cx.listener(move |this, _, window, cx| this.run_tool(tool, window, cx)))
        });
        let bar = panel(&palette)
            .id("format-bar")
            .role(gpui::Role::Toolbar)
            .aria_label(self.tr("format.bar"))
            .occlude()
            .p(px(3.))
            .items_center()
            .children(buttons);
        Some(
            div()
                .absolute()
                .left_0()
                .bottom(px(66.))
                .w_full()
                .flex()
                .justify_center()
                .child(bar)
                .into_any_element(),
        )
    }
}
