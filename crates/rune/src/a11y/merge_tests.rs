//! `El::a11y_merge`: containers a virtualized list splits across rows read as one.

use accesskit::{Action as Ak, ActionData, ActionRequest, Role, TreeId};
use serde_json::Value;

use crate::{Cx, El, Env, GrowthSpec, Key, KeyEvent, Runtime, ScrollSpec, col, row, text};

fn find<'a>(v: &'a Value, key: &str) -> Option<&'a Value> {
    if v["key"] == key { return Some(v); }
    v["children"].as_array()?.iter().find_map(|c| find(c, key))
}

fn all<'a>(v: &'a Value, role: &str, out: &mut Vec<&'a Value>) {
    if v["role"] == role { out.push(v); }
    for c in v["children"].as_array().into_iter().flatten() { all(c, role, out); }
}

fn with_role<'a>(v: &'a Value, role: &str) -> Vec<&'a Value> {
    let mut out = Vec::new();
    all(v, role, &mut out);
    out
}

fn kids(v: &Value) -> Vec<&str> {
    v["children"].as_array().map_or(Vec::new(), |c| c.iter().filter_map(|c| c["key"].as_str()).collect())
}

fn height(v: &Value) -> f64 { v["bounds"][3].as_f64().unwrap() }

/// Rows `rows` of a two-column table, one display group: the header row is row 0.
fn table_group(rows: std::ops::Range<usize>) -> El {
    col().key(format!("t-{}", rows.start)).role("table").a11y_merge("table").children(rows.map(|r| {
        let cell = if r == 0 { "columnheader" } else { "cell" };
        row().key(format!("r{r}")).role("row").h(20.0)
            .child(text(format!("a{r}")).role(cell))
            .child(text(format!("b{r}")).role(cell))
    }))
}

#[derive(Default)]
struct Doc {
    /// Rows in the table's last group, which starts at row 8.
    last: usize,
    /// Whether the first group is built.
    first: bool,
    focusable: bool,
}

fn table_doc(s: &Doc, _: &mut Cx<Doc>) -> El {
    let mut doc = col().key("doc").role("document").w_full();
    if s.first { doc = doc.child(table_group(0..8)); }
    let last = table_group(8..8 + s.last);
    doc.child(if s.focusable { last.focusable(true).label("Table end") } else { last })
}

fn doc_rt(doc: Doc) -> Runtime<Doc> {
    let mut rt = Runtime::new(doc, table_doc, (300.0, 600.0), Env::new(true, 1.0));
    rt.frame(0.0);
    rt
}

#[test]
fn a_table_split_across_two_groups_is_one_table() {
    let rt = doc_rt(Doc { last: 4, first: true, focusable: false });
    let tree = rt.accessibility_json();
    let tables = with_role(&tree, "table");
    assert_eq!(tables.len(), 1, "one table: {tree:#}");
    let table = tables[0];
    assert_eq!(table["key"], "t-0", "the first group is the node");
    let rows: Vec<String> = (0..12).map(|r| format!("r{r}")).collect();
    assert_eq!(kids(table), rows, "the header and every body row, in order");
    assert!(find(&tree, "t-8").is_none(), "the second group is not its own node");
    assert_eq!(height(table), 240.0, "the table's box covers both groups");
    assert_eq!(kids(find(&tree, "doc").unwrap()), ["t-0"]);
}

#[test]
fn the_first_group_built_is_the_table_whichever_it_is() {
    let rt = doc_rt(Doc { last: 4, first: false, focusable: false });
    let tree = rt.accessibility_json();
    let tables = with_role(&tree, "table");
    assert_eq!(tables.len(), 1);
    assert_eq!(tables[0]["key"], "t-8");
    assert_eq!(kids(tables[0]), ["r8", "r9", "r10", "r11"]);
}

#[test]
fn a_change_in_a_later_group_updates_the_merged_node() {
    let mut rt = doc_rt(Doc { last: 4, first: true, focusable: false });
    rt.a11y_activate("Doc");
    rt.a11y_update().expect("the whole tree");
    rt.update(|s, _| s.last = 5);
    for t in 1..4 { rt.frame(f64::from(t)); }
    // Test builds check every update against a whole build (`a11y_check_sent`).
    let update = rt.a11y_update().expect("a row was added to the second group");
    let (_, table) = update.nodes.iter().find(|(_, n)| n.author_id() == Some("t-0")).expect("the merged table changed");
    assert_eq!(table.children().len(), 13);
    assert_eq!(table.bounds().map(|b| b.height()), Some(260.0));
}

#[test]
fn focus_on_a_later_group_is_focus_on_the_merged_node() {
    let mut rt = doc_rt(Doc { last: 4, first: true, focusable: true });
    rt.window_focus(true);
    rt.key(KeyEvent { key: Key::Tab, mods: Default::default() });
    rt.frame(0.0);
    let tree = rt.accessibility_tree();
    let focused = tree.nodes.iter().find(|(id, _)| *id == tree.focus).map(|(_, n)| n);
    assert_eq!(focused.and_then(|n| n.author_id()), Some("t-0"), "the focus is a node the tree holds");
    assert_eq!(focused.map(|n| n.role()), Some(Role::Table));
}

/// A table in a quote, split into two groups: each group repeats the quote and the table.
fn quoted(_: &(), _: &mut Cx<()>) -> El {
    let group = |rows: std::ops::Range<usize>, lead: bool| {
        let mut quote = col().key(format!("q-{}", rows.start)).role("blockquote").a11y_merge("quote");
        if lead { quote = quote.child(text("Before the table").key("lead").role("paragraph")); }
        quote.child(table_group(rows))
    };
    col().key("doc").role("document").w_full().child(group(0..8, true)).child(group(8..12, false))
}

#[test]
fn a_table_in_a_quote_merges_level_by_level() {
    let mut rt = Runtime::new((), quoted, (300.0, 600.0), Env::new(true, 1.0));
    rt.frame(0.0);
    let tree = rt.accessibility_json();
    let quotes = with_role(&tree, "blockquote");
    assert_eq!(quotes.len(), 1, "one quote: {tree:#}");
    assert_eq!(kids(quotes[0]), ["lead", "t-0"]);
    let tables = with_role(&tree, "table");
    assert_eq!(tables.len(), 1, "one table, inside the quote");
    assert_eq!(kids(tables[0]).len(), 12);
}

/// A loose list item whose second paragraph and nested list are display rows of their own.
fn loose_list(_: &(), _: &mut Cx<()>) -> El {
    let item = |k: &str, content: El| {
        col().key(format!("list-{k}")).role("list").a11y_merge("list")
            .child(col().key(format!("item-{k}")).role("listitem").a11y_merge("item-0").child(content))
    };
    let nested = |k: &str, n: usize| {
        col().key(format!("sub-{k}")).role("list").a11y_merge("sub")
            .child(col().key(format!("subitem-{k}")).role("listitem").a11y_merge(format!("sub-{n}"))
                .child(text(format!("Nested {n}")).key(format!("nested-{n}")).role("paragraph")))
    };
    col().key("doc").role("document").w_full()
        .child(item("a", text("First paragraph").key("p1").role("paragraph")))
        .child(item("b", text("Second paragraph").key("p2").role("paragraph")))
        .child(item("c", nested("c", 0)))
        .child(item("d", nested("d", 1)))
}

#[test]
fn a_loose_list_item_holds_its_paragraphs_and_nested_list() {
    let mut rt = Runtime::new((), loose_list, (300.0, 600.0), Env::new(true, 1.0));
    rt.frame(0.0);
    let tree = rt.accessibility_json();
    assert_eq!(kids(find(&tree, "doc").unwrap()), ["list-a"], "one list");
    let list = find(&tree, "list-a").unwrap();
    assert_eq!(kids(list), ["item-a"], "one item");
    assert_eq!(kids(find(list, "item-a").unwrap()), ["p1", "p2", "sub-c"], "its paragraphs, then its nested list");
    assert_eq!(kids(find(list, "sub-c").unwrap()), ["subitem-c", "subitem-d"], "the nested list's two items");
}

#[test]
fn keys_merge_only_under_the_same_parent() {
    fn two_docs(_: &(), _: &mut Cx<()>) -> El {
        col().w_full()
            .child(col().key("doc-a").role("document").child(table_group(0..2)))
            .child(col().key("doc-b").role("document").child(table_group(2..4)))
    }
    let mut rt = Runtime::new((), two_docs, (300.0, 600.0), Env::new(true, 1.0));
    rt.frame(0.0);
    let tree = rt.accessibility_json();
    assert_eq!(with_role(&tree, "table").len(), 2, "a key names a node within one parent");
}

#[derive(Default)]
struct Long {
    groups: usize,
}

/// An 80-row table as a virtualized list of display groups of eight rows.
fn long_table(s: &Long, _: &mut Cx<Long>) -> El {
    col().key("scroller").w_full().h(200.0).scroll(ScrollSpec { stick_bottom: false }).child(
        col().key("doc").role("document").growth(GrowthSpec::default()).virtual_rows(s.groups, 160.0,
            |_: &Long, g| format!("g-{g}").into(),
            |_: &Long, g| table_group(g * 8..g * 8 + 8)),
    )
}

#[test]
fn a_virtualized_table_stays_one_table_as_it_scrolls() {
    let mut rt = Runtime::new(Long { groups: 10 }, long_table, (300.0, 200.0), Env::new(true, 1.0));
    for _ in 0..4 { rt.frame(0.0); }
    // Test builds check every update against a whole build (`a11y_check_sent`), so the node's
    // move to the next group built is sent as an incremental update and checked.
    rt.a11y_activate("Long");
    rt.a11y_update().expect("the whole tree");
    let tree = rt.accessibility_json();
    assert_eq!(with_role(&tree, "table").len(), 1, "{tree:#}");
    // A virtual row takes its list key.
    assert_eq!(with_role(&tree, "table")[0]["key"], "g-0");
    let (id, _) = rt.accessibility_tree().nodes.into_iter().find(|(_, n)| n.author_id() == Some("scroller")).unwrap();
    let to = ActionData::SetScrollOffset(accesskit::Point { x: 0.0, y: 1400.0 });
    assert!(rt.a11y_action(&ActionRequest { action: Ak::SetScrollOffset, target_tree: TreeId::ROOT, target_node: id, data: Some(to) }));
    let mut updates = 0;
    for _ in 0..4 {
        rt.frame(0.0);
        updates += usize::from(rt.a11y_update().is_some());
    }
    assert!(updates > 0, "scrolling the table sent updates");
    let tree = rt.accessibility_json();
    assert!(find(&tree, "g-0").is_none(), "the first group scrolled away and is not built");
    let tables = with_role(&tree, "table");
    assert_eq!(tables.len(), 1, "one table, led by the first group built: {tree:#}");
    let rows = kids(tables[0]);
    assert!(rows.len() >= 8 && rows.contains(&"r79"), "the mounted rows, through the last: {rows:?}");
}

/// The split table of `table_doc` in a scroll viewport, with its later group focusable.
fn scrolled_doc(_: &(), _: &mut Cx<()>) -> El {
    col().key("scroller").w_full().h(100.0).scroll(ScrollSpec { stick_bottom: false }).child(
        col().key("doc").role("document").w_full()
            .child(table_group(0..8))
            .child(table_group(8..12).focusable(true).label("Table end")),
    )
}

fn node_key(update: &accesskit::TreeUpdate, id: accesskit::NodeId, rt_tree: &accesskit::TreeUpdate) -> Option<String> {
    update.nodes.iter().chain(&rt_tree.nodes).find(|(n, _)| *n == id).and_then(|(_, n)| n.author_id().map(str::to_owned))
}

#[test]
fn a_scroll_keeps_focus_on_the_merged_node() {
    let mut rt = Runtime::new((), scrolled_doc, (300.0, 100.0), Env::new(true, 1.0));
    rt.frame(0.0);
    rt.window_focus(true);
    rt.key(KeyEvent { key: Key::Tab, mods: Default::default() });
    rt.frame(0.0);
    rt.a11y_activate("Doc");
    let full = rt.a11y_update().expect("the whole tree");
    assert_eq!(node_key(&full, full.focus, &full).as_deref(), Some("t-0"));
    rt.frame(0.0);
    assert!(rt.a11y_update().is_none(), "settled");
    rt.wheel(150.0, 50.0, 40.0);
    for _ in 0..3 { rt.frame(0.0); }
    let scrolled = rt.a11y_update().expect("scrolled");
    let changed: Vec<_> = scrolled.nodes.iter().filter_map(|(_, n)| n.author_id()).collect();
    assert_eq!(changed, ["scroller"], "a turn that only scrolled");
    assert_eq!(node_key(&scrolled, scrolled.focus, &rt.accessibility_tree()).as_deref(), Some("t-0"), "focus stays on the merged node, not the window");
}

#[derive(Default)]
struct Options {
    /// Whether the option's first part is built.
    first: bool,
}

/// A focused listbox whose active option is split in two, naming the later part.
fn options(s: &Options, _: &mut Cx<Options>) -> El {
    let part = |k: &str, words: &str| row().key(k.to_owned()).role("option").a11y_merge("one").h(20.0).child(text(words.to_owned()));
    let mut list = col().key("lb").role("listbox").label("Choices").focusable(true).active_descendant("one-b");
    if s.first { list = list.child(part("one-a", "One")); }
    col().w_full().child(list.child(part("one-b", "continued")).child(row().key("two").role("option").h(20.0).child(text("Two"))))
}

fn active_key(tree: &accesskit::TreeUpdate) -> Option<String> {
    let (_, lb) = tree.nodes.iter().find(|(_, n)| n.author_id() == Some("lb"))?;
    let id = lb.active_descendant()?;
    tree.nodes.iter().find(|(n, _)| *n == id).and_then(|(_, n)| n.author_id().map(str::to_owned))
}

#[test]
fn an_active_descendant_that_merged_away_names_its_node() {
    let mut rt = Runtime::new(Options { first: true }, options, (300.0, 200.0), Env::new(true, 1.0));
    rt.frame(0.0);
    assert_eq!(active_key(&rt.accessibility_tree()).as_deref(), Some("one-a"), "the active option's node, which the tree holds");
    // Test builds check every update against a whole build: the listbox follows the node.
    rt.a11y_activate("Options");
    rt.a11y_update().expect("the whole tree");
    rt.update(|s, _| s.first = false);
    for t in 1..4 { rt.frame(f64::from(t)); }
    rt.a11y_update().expect("the first part went");
    assert_eq!(active_key(&rt.accessibility_tree()).as_deref(), Some("one-b"));
}
