//! TreeView - expandable / lazy nodes with multi-select.

use sylumo::prelude::*;
use sylumo::style::TypeScale;

pub fn run() -> sylumo::Result<()> {
    let roots = vec![
        TreeNode::branch(
            "src",
            vec![
                TreeNode::leaf("lib.rs"),
                TreeNode::leaf("main.rs"),
                TreeNode::branch(
                    "widget",
                    vec![TreeNode::leaf("button.rs"), TreeNode::leaf("tree.rs")],
                ),
            ],
        ),
        TreeNode::branch(
            "examples",
            vec![TreeNode::leaf("hello.rs"), TreeNode::leaf("ex_tree.rs")],
        ),
        TreeNode::lazy("node_modules"),
    ];

    let tree = TreeView::new(roots)
        .multi_select(true)
        .lazy(|path| {
            if path == [2] {
                vec![
                    TreeNode::leaf("serde"),
                    TreeNode::leaf("tokio"),
                    TreeNode::leaf("..."),
                ]
            } else {
                Vec::new()
            }
        })
        .on_select(|_path, cx| cx.request_redraw());

    let root = Padding::all(16.0).child(
        Column::new()
            .gap(12.0)
            .child(Heading::new("TreeView").scale(TypeScale::Title))
            .child(Label::new(
                "Click to select · Ctrl/Shift multi · expand lazy folder.",
            ))
            .child(SizedBox::exact(420.0, 360.0).child(tree)),
    );

    Application::new()?
        .theme(Theme::util_dark())
        .window(WindowOptions::new("sylumo - tree").size(Size::new(480.0, 480.0)))
        .run(root)
}
