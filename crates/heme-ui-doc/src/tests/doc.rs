//! `pkg/ui_doc/doc_tests.blood`.
use crate::*;
#[allow(unused_imports)]
use crate::tests_limit::*;

#[test]
fn snap_inside_a_combining_sequence_crlf_and_a_supplementary_zwj_cluster_before_slicing() {
rt::testing::check(|| {
// e + U+0301, CR LF, woman + U+200D + laptop, exclamation.
let text = "é\r\n👩‍💻!";
assert_eq!(boundary(text, 1, Edge::Before), 0);
assert_eq!(boundary(text, 2, Edge::After), 3);
assert_eq!(boundary(text, 4, Edge::Before), 3);
assert_eq!(boundary(text, 4, Edge::After), 5);
assert_eq!(boundary(text, 7, Edge::Before), 5);
assert_eq!(boundary(text, 9, Edge::After), 16);
assert_eq!(boundary(text, 100, Edge::After), 17);
let mut doc = Document::new(rt::owned(&text), HistoryLimit { edits: 64, bytes: 1_048_576 });
let range = Selection { anchor: 2, caret: 1 };
let delta = doc.apply(0, &Edit::Replace { selection: range, text: Str::lit("X") });
assert!(delta == (Some(EditDelta { at: 0, deleted_len: 3, inserted_len: 1, rev: 1 })));
assert_eq!(&*doc.text, "X\r\n👩‍💻!");
Ok(())
});
}

#[test]
fn one_splice_remaps_two_directional_panes_exactly_once_and_rejects_stale_base_edits() {
rt::testing::check(|| {
let mut doc = Document::new(Str::lit("abcd"), HistoryLimit { edits: 64, bytes: 1_048_576 });
let mut a = EditorSession::<u64> { owner: 10, selection: Selection { anchor: 1, caret: 3 }, scroll_y: 0.0, rev: 0 };
let mut b = EditorSession::<u64> { owner: 20, selection: Selection { anchor: 4, caret: 2 }, scroll_y: 31.0, rev: 0 };
let result = doc.apply(a.rev, &Edit::Replace { selection: a.selection, text: Str::lit("🍐") });
let expected = EditDelta { at: 1, deleted_len: 2, inserted_len: 4, rev: 1 };
assert!(result == Some(expected));
let Some(delta) = result else {
return Ok(());
};
let reversed = Selection { anchor: 6, caret: 5 };
assert!(remap_selection(b.selection, delta) == reversed);
assert!(a.remap(&doc, delta));
assert!(b.remap(&doc, delta));
assert!(a.selection == (Selection { anchor: 5, caret: 5 }));
assert!(b.selection == reversed);
assert!(b.owner == 20 && b.scroll_y == 31.0);
assert!(!b.remap(&doc, delta));
assert!(matches!(doc.apply(0, &Edit::Replace { selection: Selection { anchor: 0, caret: 0 }, text: Str::lit("old") }), None));
assert!(b.selection == reversed && a.rev == 1 && b.rev == 1);
assert!(doc.text == "a🍐d" && doc.rev == 1);
Ok(())
});
}

#[test]
fn inserting_a_joiner_resnaps_both_carets_to_the_far_edge_and_undo_restores_the_exact_seam() {
rt::testing::check(|| {
let mut doc = Document::new(Str::lit("👩💻"), HistoryLimit { edits: 64, bytes: 1_048_576 });
let mid = Selection { anchor: 4, caret: 4 };
let mut a = EditorSession::<u64> { owner: 1, selection: mid, scroll_y: 0.0, rev: 0 };
let mut b = EditorSession::<u64> { owner: 2, selection: mid, scroll_y: 0.0, rev: 0 };
let edit = doc.apply(0, &Edit::Replace { selection: mid, text: Str::lit("‍") });
assert!(edit == (Some(EditDelta { at: 4, deleted_len: 0, inserted_len: 3, rev: 1 })));
let Some(delta) = edit else {
return Ok(());
};
assert!(a.remap(&doc, delta));
assert!(b.remap(&doc, delta));
assert!(a.selection == (Selection { anchor: 11, caret: 11 }));
assert!(b.selection == a.selection);
assert_eq!(&*doc.text, "👩‍💻");
assert!(doc.apply(1, &Edit::Undo) == (Some(EditDelta { at: 4, deleted_len: 3, inserted_len: 0, rev: 2 })));
assert_eq!(&*doc.text, "👩💻");
assert!(doc.apply(2, &Edit::Redo) == (Some(EditDelta { at: 4, deleted_len: 0, inserted_len: 3, rev: 3 })));
assert_eq!(&*doc.text, "👩‍💻");
Ok(())
});
}

#[test]
fn history_evicts_the_oldest_edit_keeps_monotonic_revisions_and_discards_redo_on_a_branch() {
rt::testing::check(|| {
let mut doc = Document::new(Str::new(), HistoryLimit { edits: 1, bytes: 16 });
let first = Selection { anchor: 0, caret: 0 };
let end = Selection { anchor: 1, caret: 1 };
assert!(matches!(doc.apply(0, &Edit::Replace { selection: first, text: Str::lit("a") }), Some(_)));
assert!(matches!(doc.apply(1, &Edit::Replace { selection: end, text: Str::lit("b") }), Some(_)));
assert!(matches!(doc.apply(2, &Edit::Undo), Some(_)));
assert!(matches!(doc.apply(3, &Edit::Undo), None));
assert!(doc.text == "a" && doc.rev == 3);
assert!(matches!(doc.apply(3, &Edit::Replace { selection: end, text: Str::lit("c") }), Some(_)));
assert!(matches!(doc.apply(4, &Edit::Redo), None));
assert!(doc.text == "ac" && doc.rev == 4);
Ok(())
});
}

#[test]
fn the_byte_cap_evicts_the_oldest_splice_while_the_revision_keeps_climbing() {
rt::testing::check(|| {
let mut doc = Document::new(Str::new(), HistoryLimit { edits: 64, bytes: 6 });
assert!(doc.apply(0, &Edit::Replace { selection: Selection { anchor: 0, caret: 0 }, text: Str::lit("abc") }) == (Some(EditDelta { at: 0, deleted_len: 0, inserted_len: 3, rev: 1 })));
let at3 = Selection { anchor: 3, caret: 3 };
assert!(doc.apply(1, &Edit::Replace { selection: at3, text: Str::lit("de") }) == (Some(EditDelta { at: 3, deleted_len: 0, inserted_len: 2, rev: 2 })));
let at5 = Selection { anchor: 5, caret: 5 };
assert!(doc.apply(2, &Edit::Replace { selection: at5, text: Str::lit("f") }) == (Some(EditDelta { at: 5, deleted_len: 0, inserted_len: 1, rev: 3 })));
let at6 = Selection { anchor: 6, caret: 6 };
assert!(doc.apply(3, &Edit::Replace { selection: at6, text: Str::lit("g") }) == (Some(EditDelta { at: 6, deleted_len: 0, inserted_len: 1, rev: 4 })));
assert_eq!(&*doc.text, "abcdefg");
assert!(doc.apply(4, &Edit::Undo) == (Some(EditDelta { at: 6, deleted_len: 1, inserted_len: 0, rev: 5 })));
assert_eq!(&*doc.text, "abcdef");
assert!(doc.apply(5, &Edit::Undo) == (Some(EditDelta { at: 5, deleted_len: 1, inserted_len: 0, rev: 6 })));
assert_eq!(&*doc.text, "abcde");
assert!(doc.apply(6, &Edit::Undo) == (Some(EditDelta { at: 3, deleted_len: 2, inserted_len: 0, rev: 7 })));
assert_eq!(&*doc.text, "abc");
assert!(matches!(doc.apply(7, &Edit::Undo), None));
assert!(doc.text == "abc" && doc.rev == 7);
Ok(())
});
}

#[test]
fn an_edit_past_the_byte_cap_commits_but_leaves_no_history_behind() {
rt::testing::check(|| {
let mut doc = Document::new(Str::new(), HistoryLimit { edits: 8, bytes: 4 });
assert!(doc.apply(0, &Edit::Replace { selection: Selection { anchor: 0, caret: 0 }, text: Str::lit("abcdef") }) == (Some(EditDelta { at: 0, deleted_len: 0, inserted_len: 6, rev: 1 })));
assert!(doc.text == "abcdef" && doc.rev == 1);
assert!(matches!(doc.apply(1, &Edit::Undo), None));
assert!(matches!(doc.apply(1, &Edit::Redo), None));
assert!(doc.text == "abcdef" && doc.rev == 1);
let end = Selection { anchor: 6, caret: 6 };
assert!(matches!(doc.apply(1, &Edit::Replace { selection: end, text: Str::lit("z") }), Some(_)));
assert!(doc.apply(2, &Edit::Undo) == (Some(EditDelta { at: 6, deleted_len: 1, inserted_len: 0, rev: 3 })));
assert!(doc.text == "abcdef" && doc.rev == 3);
Ok(())
});
}

#[test]
fn stale_bases_offsets_past_the_end_and_no_op_splices_refuse_without_a_write() {
rt::testing::check(|| {
let mut doc = Document::new(Str::lit("abc"), HistoryLimit { edits: 64, bytes: 1_048_576 });
assert!(matches!(doc.apply(0, &Edit::Replace { selection: Selection { anchor: 1, caret: 1 }, text: Str::new() }), None));
assert!(matches!(doc.apply(0, &Edit::Replace { selection: Selection { anchor: 1, caret: 4 }, text: Str::lit("x") }), None));
assert!(matches!(doc.apply(0, &Edit::Replace { selection: Selection { anchor: 1, caret: 2 }, text: Str::lit("b") }), None));
assert!(matches!(doc.apply(5, &Edit::Replace { selection: Selection { anchor: 0, caret: 0 }, text: Str::lit("x") }), None));
assert!(matches!(doc.apply(0, &Edit::Undo), None) && matches!(doc.apply(0, &Edit::Redo), None));
assert!(doc.text == "abc" && doc.rev == 0);
assert!(doc.apply(0, &Edit::Replace { selection: Selection { anchor: 1, caret: 2 }, text: Str::lit("B") }) == (Some(EditDelta { at: 1, deleted_len: 1, inserted_len: 1, rev: 1 })));
assert!(doc.text == "aBc" && doc.rev == 1);
assert!(matches!(doc.apply(1, &Edit::Replace { selection: Selection { anchor: 1, caret: 2 }, text: Str::lit("B") }), None));
assert!(matches!(doc.apply(1, &Edit::Replace { selection: Selection { anchor: 2, caret: 2 }, text: Str::new() }), None));
assert!(doc.apply(1, &Edit::Undo) == (Some(EditDelta { at: 1, deleted_len: 1, inserted_len: 1, rev: 2 })));
assert!(doc.text == "abc" && doc.rev == 2);
Ok(())
});
}

#[test]
fn a_reversed_range_deletes_the_same_span_and_keeps_direction_on_an_untouched_pane() {
rt::testing::check(|| {
let mut doc = Document::new(Str::lit("abcdef"), HistoryLimit { edits: 64, bytes: 1_048_576 });
let wide = Selection { anchor: 6, caret: 1 };
let pick = doc.apply(0, &Edit::Replace { selection: Selection { anchor: 5, caret: 2 }, text: Str::lit("-") });
assert!(pick == (Some(EditDelta { at: 2, deleted_len: 3, inserted_len: 1, rev: 1 })));
assert_eq!(&*doc.text, "ab-f");
let Some(delta) = pick else {
return Ok(());
};
assert!(remap_selection(wide, delta) == (Selection { anchor: 4, caret: 1 }));
let mut pane = EditorSession::<u64> { owner: 7, selection: wide, scroll_y: 2.0, rev: 0 };
assert!(pane.remap(&doc, delta));
assert!(pane.selection == (Selection { anchor: 4, caret: 1 }));
assert!(pane.owner == 7 && pane.scroll_y == 2.0);
Ok(())
});
}

#[test]
fn an_insertion_inside_a_scalar_snaps_down_to_the_cluster_start() {
rt::testing::check(|| {
let text = "🍐x";
assert_eq!(boundary(text, 2, Edge::Before), 0);
let mut doc = Document::new(rt::owned(&text), HistoryLimit { edits: 64, bytes: 1_048_576 });
let inside = Selection { anchor: 2, caret: 2 };
assert!(doc.apply(0, &Edit::Replace { selection: inside, text: Str::lit("!") }) == (Some(EditDelta { at: 0, deleted_len: 0, inserted_len: 1, rev: 1 })));
assert_eq!(&*doc.text, "!🍐x");
Ok(())
});
}

#[test]
fn a_skin_tone_and_a_flag_pair_are_replaced_whole_from_one_byte_inside() {
rt::testing::check(|| {
let text = "👍🏽🇫🇷!";
assert_eq!(boundary(text, 3, Edge::Before), 0);
assert_eq!(boundary(text, 11, Edge::After), 16);
let mut doc = Document::new(rt::owned(&text), HistoryLimit { edits: 64, bytes: 1_048_576 });
let one = doc.apply(0, &Edit::Replace { selection: Selection { anchor: 5, caret: 6 }, text: Str::lit("X") });
assert!(one == (Some(EditDelta { at: 0, deleted_len: 8, inserted_len: 1, rev: 1 })));
assert_eq!(&*doc.text, "X🇫🇷!");
let two = doc.apply(1, &Edit::Replace { selection: Selection { anchor: 4, caret: 4 }, text: Str::lit("Y") });
assert!(two == (Some(EditDelta { at: 1, deleted_len: 0, inserted_len: 1, rev: 2 })));
assert_eq!(&*doc.text, "XY🇫🇷!");
Ok(())
});
}

#[test]
fn deleting_one_byte_of_a_crlf_pair_removes_the_whole_break_and_undo_restores_it() {
rt::testing::check(|| {
let mut doc = Document::new(Str::lit("a\r\nb"), HistoryLimit { edits: 64, bytes: 1_048_576 });
assert_eq!(boundary("a\r\nb", 2, Edge::Before), 1);
let cut = doc.apply(0, &Edit::Replace { selection: Selection { anchor: 1, caret: 2 }, text: Str::new() });
assert!(cut == (Some(EditDelta { at: 1, deleted_len: 2, inserted_len: 0, rev: 1 })));
assert_eq!(&*doc.text, "ab");
assert!(doc.apply(1, &Edit::Undo) == (Some(EditDelta { at: 1, deleted_len: 0, inserted_len: 2, rev: 2 })));
assert_eq!(&*doc.text, "a\r\nb");
Ok(())
});
}

#[test]
fn a_pane_rejects_a_skipped_revision_and_a_replay_without_moving() {
rt::testing::check(|| {
let mut doc = Document::new(Str::lit("abcd"), HistoryLimit { edits: 64, bytes: 1_048_576 });
let mut a = EditorSession::<u64> { owner: 1, selection: Selection { anchor: 2, caret: 2 }, scroll_y: 0.0, rev: 0 };
let mut b = EditorSession::<u64> { owner: 2, selection: Selection { anchor: 2, caret: 2 }, scroll_y: 9.0, rev: 0 };
let first = doc.apply(0, &Edit::Replace { selection: Selection { anchor: 0, caret: 0 }, text: Str::lit("A") });
assert!(first == (Some(EditDelta { at: 0, deleted_len: 0, inserted_len: 1, rev: 1 })));
let Some(one) = first else {
return Ok(());
};
assert!(a.remap(&doc, one));
assert!(a.selection == (Selection { anchor: 3, caret: 3 }));
assert!(!a.remap(&doc, one));
let second = doc.apply(1, &Edit::Replace { selection: Selection { anchor: 4, caret: 4 }, text: Str::lit("B") });
assert!(second == (Some(EditDelta { at: 4, deleted_len: 0, inserted_len: 1, rev: 2 })));
let Some(two) = second else {
return Ok(());
};
assert!(!b.remap(&doc, two));
assert!(b.selection == (Selection { anchor: 2, caret: 2 }) && b.rev == 0 && b.scroll_y == 9.0);
assert!(a.remap(&doc, two));
assert!(a.rev == 2 && a.selection == (Selection { anchor: 3, caret: 3 }));
assert!(!a.remap(&doc, two));
assert!(!a.remap(&doc, one));
assert!(a.rev == 2 && a.selection == (Selection { anchor: 3, caret: 3 }));
Ok(())
});
}

#[test]
fn one_write_remaps_two_sessions_and_undo_then_redo_names_both_revisions() {
rt::testing::check(|| {
let mut doc = Document::new(Str::lit("hello"), HistoryLimit { edits: 64, bytes: 1_048_576 });
let mut a = EditorSession::<u64> { owner: 11, selection: Selection { anchor: 5, caret: 5 }, scroll_y: 0.0, rev: 0 };
let mut b = EditorSession::<u64> { owner: 12, selection: Selection { anchor: 0, caret: 0 }, scroll_y: 4.0, rev: 0 };
let typed = doc.apply(0, &Edit::Replace { selection: a.selection, text: Str::lit("!") });
assert!(typed == (Some(EditDelta { at: 5, deleted_len: 0, inserted_len: 1, rev: 1 })));
let Some(one) = typed else {
return Ok(());
};
assert!(a.remap(&doc, one) && b.remap(&doc, one));
assert!(a.selection == (Selection { anchor: 6, caret: 6 }));
assert!(b.selection == (Selection { anchor: 0, caret: 0 }) && b.rev == 1 && b.scroll_y == 4.0);
assert_eq!(&*doc.text, "hello!");
let undone = doc.apply(1, &Edit::Undo);
assert!(undone == (Some(EditDelta { at: 5, deleted_len: 1, inserted_len: 0, rev: 2 })));
let Some(two) = undone else {
return Ok(());
};
assert!(a.remap(&doc, two) && b.remap(&doc, two));
assert!(a.selection == (Selection { anchor: 5, caret: 5 }));
assert!(b.selection == (Selection { anchor: 0, caret: 0 }) && b.scroll_y == 4.0);
assert_eq!(&*doc.text, "hello");
let redone = doc.apply(2, &Edit::Redo);
assert!(redone == (Some(EditDelta { at: 5, deleted_len: 0, inserted_len: 1, rev: 3 })));
let Some(three) = redone else {
return Ok(());
};
assert!(a.remap(&doc, three) && b.remap(&doc, three));
assert!(a.selection == (Selection { anchor: 6, caret: 6 }));
assert!(doc.text == "hello!" && doc.rev == 3);
Ok(())
});
}

#[test]
fn a_new_branch_drops_redo_and_keeps_revisions_monotonic() {
rt::testing::check(|| {
let mut doc = Document::new(Str::lit("ab"), HistoryLimit { edits: 64, bytes: 1_048_576 });
let end2 = Selection { anchor: 2, caret: 2 };
assert!(doc.apply(0, &Edit::Replace { selection: end2, text: Str::lit("c") }) == (Some(EditDelta { at: 2, deleted_len: 0, inserted_len: 1, rev: 1 })));
let end3 = Selection { anchor: 3, caret: 3 };
assert!(doc.apply(1, &Edit::Replace { selection: end3, text: Str::lit("d") }) == (Some(EditDelta { at: 3, deleted_len: 0, inserted_len: 1, rev: 2 })));
assert_eq!(&*doc.text, "abcd");
assert!(doc.apply(2, &Edit::Undo) == (Some(EditDelta { at: 3, deleted_len: 1, inserted_len: 0, rev: 3 })));
assert_eq!(&*doc.text, "abc");
assert!(doc.apply(3, &Edit::Replace { selection: end3, text: Str::lit("Z") }) == (Some(EditDelta { at: 3, deleted_len: 0, inserted_len: 1, rev: 4 })));
assert_eq!(&*doc.text, "abcZ");
assert!(matches!(doc.apply(4, &Edit::Redo), None));
assert!(doc.apply(4, &Edit::Undo) == (Some(EditDelta { at: 3, deleted_len: 1, inserted_len: 0, rev: 5 })));
assert_eq!(&*doc.text, "abc");
assert!(doc.apply(5, &Edit::Undo) == (Some(EditDelta { at: 2, deleted_len: 1, inserted_len: 0, rev: 6 })));
assert_eq!(&*doc.text, "ab");
assert!(matches!(doc.apply(6, &Edit::Undo), None));
assert!(doc.text == "ab" && doc.rev == 6);
Ok(())
});
}

#[test]
fn a_stale_delta_behind_the_document_s_revision_is_refused_without_moving_the_pane() {
rt::testing::check(|| {
let mut doc = Document::new(Str::lit("abcd"), HistoryLimit { edits: 64, bytes: 1_048_576 });
let mut b = EditorSession::<u64> { owner: 3, selection: Selection { anchor: 2, caret: 1 }, scroll_y: 5.0, rev: 0 };
let first = doc.apply(0, &Edit::Replace { selection: Selection { anchor: 0, caret: 0 }, text: Str::lit("A") });
assert!(first == (Some(EditDelta { at: 0, deleted_len: 0, inserted_len: 1, rev: 1 })));
let Some(one) = first else {
return Ok(());
};
assert!(matches!(doc.apply(1, &Edit::Replace { selection: Selection { anchor: 5, caret: 5 }, text: Str::lit("B") }), Some(_)));
assert!(doc.rev == 2 && b.rev == 0);
assert!(!b.remap(&doc, one));
assert!(b.selection == (Selection { anchor: 2, caret: 1 }) && b.rev == 0 && b.scroll_y == 5.0);
Ok(())
});
}

#[test]
fn an_edit_past_the_byte_cap_also_wipes_the_undo_entries_already_kept() {
rt::testing::check(|| {
let mut doc = Document::new(Str::new(), HistoryLimit { edits: 8, bytes: 4 });
assert!(doc.apply(0, &Edit::Replace { selection: Selection { anchor: 0, caret: 0 }, text: Str::lit("ab") }) == (Some(EditDelta { at: 0, deleted_len: 0, inserted_len: 2, rev: 1 })));
let end = Selection { anchor: 2, caret: 2 };
assert!(doc.apply(1, &Edit::Replace { selection: end, text: Str::lit("cdefgh") }) == (Some(EditDelta { at: 2, deleted_len: 0, inserted_len: 6, rev: 2 })));
assert!(doc.text == "abcdefgh" && doc.rev == 2);
assert!(matches!(doc.apply(2, &Edit::Undo), None));
assert!(matches!(doc.apply(2, &Edit::Redo), None));
assert!(doc.text == "abcdefgh" && doc.rev == 2);
Ok(())
});
}

#[test]
fn a_delta_whose_insertion_does_not_fit_the_current_text_is_refused_without_moving_the_pane() {
rt::testing::check(|| {
let mut doc = Document::new(Str::lit("a"), HistoryLimit { edits: 64, bytes: 1_048_576 });
assert!(matches!(doc.apply(0, &Edit::Replace { selection: Selection { anchor: 1, caret: 1 }, text: Str::lit("b") }), Some(_)));
assert!(doc.text == "ab" && doc.rev == 1);
let mut pane = EditorSession::<u64> { owner: 4, selection: Selection { anchor: 1, caret: 0 }, scroll_y: 6.0, rev: 0 };
assert!(!pane.remap(&doc, EditDelta { at: 10, deleted_len: 0, inserted_len: 5, rev: 1 }));
assert!(!pane.remap(&doc, EditDelta { at: 0, deleted_len: 0, inserted_len: 5, rev: 1 }));
assert!(!pane.remap(&doc, EditDelta { at: u64::MAX, deleted_len: 0, inserted_len: 1, rev: 1 }));
assert!(pane.selection == (Selection { anchor: 1, caret: 0 }) && pane.rev == 0 && pane.scroll_y == 6.0);
assert!(pane.remap(&doc, EditDelta { at: 1, deleted_len: 0, inserted_len: 1, rev: 1 }));
assert!(pane.selection == (Selection { anchor: 2, caret: 0 }) && pane.rev == 1);
Ok(())
});
}

#[test]
fn a_pane_rejects_a_same_revision_delta_from_another_document_without_moving() {
rt::testing::check(|| {
let mut a = Document::new(Str::lit("ab"), HistoryLimit { edits: 64, bytes: 1_048_576 });
let mut b = Document::new(Str::lit("ab"), HistoryLimit { edits: 64, bytes: 1_048_576 });
let edit_a = a.apply(0, &Edit::Replace { selection: Selection { anchor: 2, caret: 2 }, text: Str::lit("x") });
let edit_b = b.apply(0, &Edit::Replace { selection: Selection { anchor: 0, caret: 0 }, text: Str::lit("x") });
assert!(edit_a == (Some(EditDelta { at: 2, deleted_len: 0, inserted_len: 1, rev: 1 })));
assert!(edit_b == (Some(EditDelta { at: 0, deleted_len: 0, inserted_len: 1, rev: 1 })));
let Some(delta_a) = edit_a else {
return Ok(());
};
let Some(delta_b) = edit_b else {
return Ok(());
};
let mut pane = EditorSession::<u64> { owner: 8, selection: Selection { anchor: 0, caret: 0 }, scroll_y: 3.0, rev: 0 };
assert!(!pane.remap(&a, delta_b));
assert!(!pane.remap(&a, EditDelta { at: 2, deleted_len: 1, inserted_len: 1, rev: 1 }));
assert!(!pane.remap(&a, EditDelta { at: 2, deleted_len: 0, inserted_len: 0, rev: 1 }));
assert!(pane.selection == (Selection { anchor: 0, caret: 0 }) && pane.rev == 0 && pane.scroll_y == 3.0);
assert!(pane.remap(&a, delta_a));
assert!(pane.selection == (Selection { anchor: 0, caret: 0 }) && pane.rev == 1 && pane.scroll_y == 3.0);
assert!(!pane.remap(&a, delta_a));
let undo_a_res = a.apply(1, &Edit::Undo);
let undo_b_res = b.apply(1, &Edit::Undo);
assert!(undo_a_res == (Some(EditDelta { at: 2, deleted_len: 1, inserted_len: 0, rev: 2 })));
assert!(undo_b_res == (Some(EditDelta { at: 0, deleted_len: 1, inserted_len: 0, rev: 2 })));
let Some(undo_a) = undo_a_res else {
return Ok(());
};
let Some(undo_b) = undo_b_res else {
return Ok(());
};
assert!(!pane.remap(&a, undo_b));
assert!(pane.selection == (Selection { anchor: 0, caret: 0 }) && pane.rev == 1);
assert!(pane.remap(&a, undo_a));
assert!(pane.selection == (Selection { anchor: 0, caret: 0 }) && pane.rev == 2);
let redo_a_res = a.apply(2, &Edit::Redo);
let redo_b_res = b.apply(2, &Edit::Redo);
assert!(redo_a_res == (Some(EditDelta { at: 2, deleted_len: 0, inserted_len: 1, rev: 3 })));
assert!(redo_b_res == (Some(EditDelta { at: 0, deleted_len: 0, inserted_len: 1, rev: 3 })));
let Some(redo_a) = redo_a_res else {
return Ok(());
};
let Some(redo_b) = redo_b_res else {
return Ok(());
};
assert!(!pane.remap(&a, redo_b));
assert!(pane.selection == (Selection { anchor: 0, caret: 0 }) && pane.rev == 2);
assert!(pane.remap(&a, redo_a));
assert!(pane.selection == (Selection { anchor: 0, caret: 0 }) && pane.rev == 3);
Ok(())
});
}

#[test]
fn a_pane_rejects_a_mismatched_same_revision_delta_when_history_is_disabled() {
rt::testing::check(|| {
let no_history = HistoryLimit { edits: 0, bytes: 0 };
let mut a = Document::new(Str::lit("ab"), no_history);
let mut b = Document::new(Str::lit("ab"), no_history);
let edit_a = a.apply(0, &Edit::Replace { selection: Selection { anchor: 2, caret: 2 }, text: Str::lit("x") });
let edit_b = b.apply(0, &Edit::Replace { selection: Selection { anchor: 0, caret: 0 }, text: Str::lit("x") });
assert!(edit_a == (Some(EditDelta { at: 2, deleted_len: 0, inserted_len: 1, rev: 1 })));
assert!(edit_b == (Some(EditDelta { at: 0, deleted_len: 0, inserted_len: 1, rev: 1 })));
assert!(a.undo_len() == 0 && b.undo_len() == 0);
let Some(delta_a) = edit_a else {
return Ok(());
};
let Some(delta_b) = edit_b else {
return Ok(());
};
let mut pane = EditorSession::<u64> { owner: 9, selection: Selection { anchor: 0, caret: 0 }, scroll_y: 7.0, rev: 0 };
assert!(!pane.remap(&a, delta_b));
assert!(pane.selection == (Selection { anchor: 0, caret: 0 }) && pane.rev == 0 && pane.scroll_y == 7.0);
assert!(pane.remap(&a, delta_a));
assert!(pane.selection == (Selection { anchor: 0, caret: 0 }) && pane.rev == 1 && pane.scroll_y == 7.0);
// Refused edits leave the retained latest delta intact for another pane at rev 0.
assert!(matches!(a.apply(1, &Edit::Replace { selection: Selection { anchor: 0, caret: 0 }, text: Str::new() }), None));
assert!(matches!(a.apply(1, &Edit::Undo), None));
let mut late = EditorSession::<u64> { owner: 10, selection: Selection { anchor: 0, caret: 0 }, scroll_y: 0.0, rev: 0 };
assert!(!late.remap(&a, delta_b));
assert!(late.remap(&a, delta_a));
assert!(late.selection == (Selection { anchor: 0, caret: 0 }) && late.rev == 1);
// Byte-cap eviction also preserves the latest committed delta.
let zero_bytes = HistoryLimit { edits: 4, bytes: 0 };
let mut c = Document::new(Str::lit("ab"), zero_bytes);
let mut d = Document::new(Str::lit("ab"), zero_bytes);
let edit_c = c.apply(0, &Edit::Replace { selection: Selection { anchor: 2, caret: 2 }, text: Str::lit("x") });
let edit_d = d.apply(0, &Edit::Replace { selection: Selection { anchor: 0, caret: 0 }, text: Str::lit("x") });
assert!(edit_c == (Some(EditDelta { at: 2, deleted_len: 0, inserted_len: 1, rev: 1 })));
assert!(edit_d == (Some(EditDelta { at: 0, deleted_len: 0, inserted_len: 1, rev: 1 })));
assert!(c.undo_len() == 0 && d.undo_len() == 0);
let Some(delta_c) = edit_c else {
return Ok(());
};
let Some(delta_d) = edit_d else {
return Ok(());
};
let mut pane_c = EditorSession::<u64> { owner: 11, selection: Selection { anchor: 0, caret: 0 }, scroll_y: 0.0, rev: 0 };
assert!(!pane_c.remap(&c, delta_d));
assert!(pane_c.selection == (Selection { anchor: 0, caret: 0 }) && pane_c.rev == 0);
assert!(pane_c.remap(&c, delta_c));
assert!(pane_c.selection == (Selection { anchor: 0, caret: 0 }) && pane_c.rev == 1);
Ok(())
});
}

#[test]
fn offsets_near_the_top_of_u64_saturate_instead_of_wrapping() {
rt::testing::check(|| {
let grow = EditDelta { at: 0, deleted_len: 0, inserted_len: 1, rev: 1 };
assert_eq!(map_offset(u64::MAX, grow), u64::MAX);
assert!(remap_selection(Selection { anchor: u64::MAX, caret: 0 }, grow) == (Selection { anchor: u64::MAX, caret: 1 }));
let far = EditDelta { at: u64::MAX, deleted_len: 0, inserted_len: 1, rev: 1 };
assert_eq!(map_offset(u64::MAX, far), u64::MAX);
assert!(remap_selection(Selection { anchor: u64::MAX, caret: 0 }, far) == (Selection { anchor: u64::MAX, caret: 0 }));
let mut doc = Document::new(Str::lit("ab"), HistoryLimit { edits: 64, bytes: 1_048_576 });
let typed = doc.apply(0, &Edit::Replace { selection: Selection { anchor: 0, caret: 0 }, text: Str::lit("x") });
assert!(typed == Some(grow));
let Some(one) = typed else {
return Ok(());
};
let mut pane = EditorSession::<u64> { owner: 5, selection: Selection { anchor: u64::MAX, caret: 0 }, scroll_y: 0.0, rev: 0 };
assert!(pane.remap(&doc, one));
assert!(pane.selection == (Selection { anchor: 3, caret: 1 }) && pane.rev == 1);
Ok(())
});
}

pub(crate) fn make_change(rev: u64, deleted_len: u64, inserted_len: u64) -> Change {
Change { delta: EditDelta { at: 0, deleted_len, inserted_len, rev }, before_caret: 0, after_caret: 0, removed: Str::new(), inserted: Str::new() }
}

#[test]
fn trim_bulk_evicts_many_oldest_undo_entries_while_preserving_exact_order_and_byte_cap() {
rt::testing::check(|| {
let mut h = History::new(HistoryLimit { edits: 4, bytes: 100 });
for i in 1u64..25 {
h.undo.push(make_change(i, 0, 1));
}
trim_evict(&mut h);
assert!(h.undo_len() == 4 && h.redo_len() == 0);
assert!(h.undo[0].delta.rev == 21 && h.undo[1].delta.rev == 22);
assert!(h.undo[2].delta.rev == 23 && h.undo[3].delta.rev == 24);
assert_history_bytes(&h);
// Exact byte cap keeps the newest suffix summing to `bytes` (including a zero-byte boundary
// entry) and drops every older entry in one bulk prefix shift.
let mut b = History::new(HistoryLimit { edits: 64, bytes: 10 });
for i in 1u64..11 {
b.undo.push(make_change(i, 2, 1));
}
b.undo.push(make_change(11, 0, 0));
b.undo.push(make_change(12, 3, 1));
b.undo.push(make_change(13, 1, 2));
b.undo.push(make_change(14, 0, 3));
trim_evict(&mut b);
assert_eq!(b.undo_len(), 4);
assert!(b.undo[0].delta.rev == 11 && b.undo[1].delta.rev == 12);
assert!(b.undo[2].delta.rev == 13 && b.undo[3].delta.rev == 14);
assert_history_bytes(&b);
Ok(())
});
}

#[test]
fn trim_evicts_undo_before_redo_and_handles_overflowing_entry_costs_without_under_evicting() {
rt::testing::check(|| {
let mut h = History::new(HistoryLimit { edits: 4, bytes: 100 });
h.undo.push(make_change(1, 1, 0));
h.undo.push(make_change(2, 1, 0));
h.undo.push(make_change(3, 1, 0));
h.redo.push(make_change(4, 1, 0));
h.redo.push(make_change(5, 1, 0));
trim_evict(&mut h);
assert!(h.undo_len() == 2 && h.redo_len() == 2);
assert!(h.undo[0].delta.rev == 2 && h.undo[1].delta.rev == 3);
assert!(h.redo[0].delta.rev == 4 && h.redo[1].delta.rev == 5);
assert_history_bytes(&h);
// Byte cap empties all of undo (including zero-byte entries) before evicting oldest redo.
let mut r = History::new(HistoryLimit { edits: 10, bytes: 5 });
r.undo.push(make_change(1, 0, 0));
r.undo.push(make_change(2, 0, 0));
r.redo.push(make_change(3, 2, 2));
r.redo.push(make_change(4, 2, 1));
r.redo.push(make_change(5, 1, 1));
trim_evict(&mut r);
assert!(r.undo_len() == 0 && r.redo_len() == 2);
assert!(r.redo[0].delta.rev == 4 && r.redo[1].delta.rev == 5);
assert_history_bytes(&r);
let mut z = History::new(HistoryLimit { edits: 0, bytes: 100 });
z.undo.push(make_change(1, 0, 0));
z.redo.push(make_change(2, 0, 0));
trim_evict(&mut z);
assert!(z.undo_len() == 0 && z.redo_len() == 0);
assert_history_bytes(&z);
// Overflowing sums and a MAX byte cap stay exact without trapping or under-evicting.
let mut ov = History::new(HistoryLimit { edits: 10, bytes: 10 });
ov.undo.push(make_change(1, 1, 0));
ov.undo.push(make_change(2, u64::MAX, 0));
ov.undo.push(make_change(3, u64::MAX, 0));
trim_evict(&mut ov);
assert_eq!(ov.undo_len(), 0);
assert_history_bytes(&ov);
let mut max_cap = History::new(HistoryLimit { edits: 10, bytes: u64::MAX });
max_cap.undo.push(make_change(1, u64::MAX, 0));
max_cap.redo.push(make_change(2, 1, 0));
trim_evict(&mut max_cap);
assert!(max_cap.undo_len() == 0 && max_cap.redo_len() == 1);
assert_eq!(max_cap.redo[0].delta.rev, 2);
assert_history_bytes(&max_cap);
let mut single_ov = History::new(HistoryLimit { edits: 10, bytes: u64::MAX });
single_ov.undo.push(make_change(1, u64::MAX, 1));
trim_evict(&mut single_ov);
assert_eq!(single_ov.undo_len(), 0);
assert_history_bytes(&single_ov);
Ok(())
});
}

pub(crate) fn stack_bytes(stack: &Vec<Change>) -> u64 {
let mut sum: u64 = 0;
for i in 0..stack.len() as u64 {
let d: EditDelta = stack[i as usize].delta;
sum += d.deleted_len + d.inserted_len;
}
sum
}

pub(crate) fn assert_history_bytes(h: &History) {
assert_eq!(h.undo_bytes, stack_bytes(&h.undo));
assert_eq!(h.redo_bytes, stack_bytes(&h.redo));
assert!(h.undo_bytes <= h.limit.bytes && h.redo_bytes <= h.limit.bytes - h.undo_bytes);
}

#[test]
fn history_byte_counters_stay_exact_across_replace_undo_redo_branching_oversize_reset_and_u64_max() {
rt::testing::check(|| {
// Tight byte cap with nonzero deleted_len and inserted_len, undo/redo, and post-undo branch.
let mut doc = Document::new(Str::lit("ab"), HistoryLimit { edits: 4, bytes: 6 });
assert!(matches!(doc.apply(0, &Edit::Replace { selection: Selection { anchor: 0, caret: 1 }, text: Str::lit("XY") }), Some(_))); // del 1 + ins 2 = 3
assert_history_bytes(&doc.history);
assert!(doc.history.undo_bytes == 3 && doc.history.redo_bytes == 0);
assert!(matches!(doc.apply(1, &Edit::Replace { selection: Selection { anchor: 1, caret: 3 }, text: Str::lit("Z") }), Some(_))); // del 2 + ins 1 = 3 -> 6
assert_history_bytes(&doc.history);
assert!(doc.history.undo_bytes == 6 && doc.history.undo_len() == 2);
assert!(matches!(doc.apply(2, &Edit::Undo), Some(_)));
assert_history_bytes(&doc.history);
assert!(doc.history.undo_bytes == 3 && doc.history.redo_bytes == 3);
assert!(matches!(doc.apply(3, &Edit::Redo), Some(_)));
assert_history_bytes(&doc.history);
assert!(doc.history.undo_bytes == 6 && doc.history.redo_bytes == 0);
assert!(matches!(doc.apply(4, &Edit::Undo), Some(_)));
// Branching drops redo (3 -> 0) and fits the new 3-byte edit exactly at cap 6.
assert!(matches!(doc.apply(5, &Edit::Replace { selection: Selection { anchor: 0, caret: 2 }, text: Str::lit("Q") }), Some(_))); // del 2 + ins 1 = 3
assert_history_bytes(&doc.history);
assert!(doc.history.undo_bytes == 6 && doc.history.redo_bytes == 0 && doc.history.undo_len() == 2);
// Next 2-byte edit triggers eviction of oldest 3-byte entry -> 3 + 2 = 5.
assert!(matches!(doc.apply(6, &Edit::Replace { selection: Selection { anchor: 0, caret: 0 }, text: Str::lit("hi") }), Some(_)));
assert_history_bytes(&doc.history);
assert!(doc.history.undo_bytes == 5 && doc.history.undo_len() == 2);
// Oversize edit clears both undo and redo counters, then a cap-filling edit fits cleanly.
assert!(matches!(doc.apply(7, &Edit::Undo), Some(_)));
assert!(doc.history.undo_bytes == 3 && doc.history.redo_bytes == 2);
assert!(matches!(doc.apply(8, &Edit::Replace { selection: Selection { anchor: 0, caret: 0 }, text: Str::lit("1234567") }), Some(_)));
assert_history_bytes(&doc.history);
assert!(doc.history.undo_len() == 0 && doc.history.undo_bytes == 0 && doc.history.redo_bytes == 0);
assert!(matches!(doc.apply(9, &Edit::Replace { selection: Selection { anchor: 0, caret: 3 }, text: Str::lit("abc") }), Some(_))); // 3 + 3 = 6
assert_history_bytes(&doc.history);
assert!(doc.history.undo_len() == 1 && doc.history.undo_bytes == 6);
// u64.MAX cap: pushing a 1-byte edit onto full u64.MAX undo evicts cleanly; overflowing single entry drops.
let mut mh = History::new(HistoryLimit { edits: 10, bytes: u64::MAX });
remember(&mut mh, make_change(1, u64::MAX, 0));
assert_history_bytes(&mh);
assert!(mh.undo_bytes == u64::MAX && mh.undo_len() == 1);
trim(&mut mh);
assert_history_bytes(&mh);
assert_eq!(mh.undo_len(), 1);
remember(&mut mh, make_change(2, 0, 1));
assert_history_bytes(&mh);
assert!(mh.undo_len() == 1 && mh.undo_bytes == 1 && mh.undo[0].delta.rev == 2);
remember(&mut mh, make_change(3, u64::MAX, 1));
assert_history_bytes(&mh);
assert!(mh.undo_len() == 0 && mh.undo_bytes == 0);
// Synthetic overflowing white-box entries on Undo and Redo fall back to trim_evict without trapping.
let mut du = Document::new(Str::lit("ab"), HistoryLimit { edits: 10, bytes: u64::MAX });
du.history.undo.push(make_change(1, u64::MAX, 1));
assert!(matches!(du.apply(0, &Edit::Undo), Some(_)));
assert_history_bytes(&du.history);
assert!(du.history.undo_len() == 0 && du.history.redo_len() == 0);
let mut dr = Document::new(Str::lit("ab"), HistoryLimit { edits: 10, bytes: u64::MAX });
dr.history.redo.push(make_change(1, 1, u64::MAX));
assert!(matches!(dr.apply(0, &Edit::Redo), Some(_)));
assert_history_bytes(&dr.history);
assert!(dr.history.undo_len() == 0 && dr.history.redo_len() == 0);
// Direct shift_bytes guard arms: undo underflow, redo overflow, redo underflow, undo overflow, and u64.MAX round-trip.
let mut sg = History::new(HistoryLimit { edits: 10, bytes: u64::MAX });
sg.undo_bytes = 2;
sg.redo_bytes = 0;
assert!(!shift_bytes(&mut sg, make_change(1, 3, 0).delta, true));
assert!(sg.undo_bytes == 2 && sg.redo_bytes == 0);
sg.undo_bytes = 5;
sg.redo_bytes = u64::MAX - 2;
assert!(!shift_bytes(&mut sg, make_change(1, 3, 0).delta, true));
assert!(sg.undo_bytes == 5 && sg.redo_bytes == u64::MAX - 2);
sg.undo_bytes = 0;
sg.redo_bytes = 2;
assert!(!shift_bytes(&mut sg, make_change(1, 3, 0).delta, false));
assert!(sg.undo_bytes == 0 && sg.redo_bytes == 2);
sg.undo_bytes = u64::MAX - 2;
sg.redo_bytes = 5;
assert!(!shift_bytes(&mut sg, make_change(1, 3, 0).delta, false));
assert!(sg.undo_bytes == u64::MAX - 2 && sg.redo_bytes == 5);
sg.undo_bytes = u64::MAX;
sg.redo_bytes = 0;
assert!(shift_bytes(&mut sg, make_change(1, u64::MAX, 0).delta, true));
assert!(sg.undo_bytes == 0 && sg.redo_bytes == u64::MAX);
assert!(shift_bytes(&mut sg, make_change(1, u64::MAX, 0).delta, false));
assert!(sg.undo_bytes == u64::MAX && sg.redo_bytes == 0);
// 5th guard arm (individual delta overflow), zero-byte delta, split delta, and exact-cap saturation.
sg.undo_bytes = 7;
sg.redo_bytes = 9;
assert!(!shift_bytes(&mut sg, make_change(1, u64::MAX, 1).delta, true));
assert!(!shift_bytes(&mut sg, make_change(1, 1, u64::MAX).delta, false));
assert!(sg.undo_bytes == 7 && sg.redo_bytes == 9);
assert!(shift_bytes(&mut sg, make_change(1, 0, 0).delta, true));
assert!(sg.undo_bytes == 7 && sg.redo_bytes == 9);
sg.undo_bytes = 3;
sg.redo_bytes = u64::MAX - 3;
assert!(shift_bytes(&mut sg, make_change(1, 1, 2).delta, true));
assert!(sg.undo_bytes == 0 && sg.redo_bytes == u64::MAX);
assert!(shift_bytes(&mut sg, make_change(1, u64::MAX - 1, 1).delta, false));
assert!(sg.undo_bytes == u64::MAX && sg.redo_bytes == 0);
// Post-trim_evict edit after actually evicting an older undo entry while keeping redo non-empty.
let mut de = Document::new(Str::lit("abcd"), HistoryLimit { edits: 10, bytes: 5 });
de.history.undo.push(make_change(0, 4, 0)); // oldest: evicted (4 + 2 + 3 > 5)
de.history.undo.push(make_change(1, 2, 0)); // kept
de.history.redo.push(make_change(2, 2, 1)); // kept (2 + 3 == 5)
trim_evict(&mut de.history);
assert!(de.history.undo_len() == 1 && de.history.redo_len() == 1);
assert!(de.history.undo_bytes == 2 && de.history.redo_bytes == 3);
assert!(matches!(de.apply(0, &Edit::Replace { selection: Selection { anchor: 0, caret: 1 }, text: Str::lit("XY") }), Some(_))); // 3 bytes
assert_history_bytes(&de.history);
assert!(de.history.undo_len() == 2 && de.history.redo_len() == 0);
assert!(de.history.redo_bytes == 0 && de.history.undo_bytes == 5);
// Undo recovers exact counters via trim_evict when shift_bytes hits undo_bytes underflow, keeping surviving entries.
de.history.undo_bytes = 1;
assert!(matches!(de.apply(1, &Edit::Undo), Some(_)));
assert_history_bytes(&de.history);
assert!(de.history.undo_len() == 1 && de.history.redo_len() == 1);
assert!(de.history.undo_bytes == 2 && de.history.redo_bytes == 3);
// Symmetric Redo recovery (redo_bytes underflow) and Undo/Redo overflow recovery keep surviving entries.
de.history.redo_bytes = 1;
assert!(matches!(de.apply(2, &Edit::Redo), Some(_)));
assert_history_bytes(&de.history);
assert!(de.history.undo_len() == 2 && de.history.redo_len() == 0);
assert!(de.history.undo_bytes == 5 && de.history.redo_bytes == 0);
de.history.redo_bytes = u64::MAX - 1;
assert!(matches!(de.apply(3, &Edit::Undo), Some(_)));
assert_history_bytes(&de.history);
assert!(de.history.undo_len() == 1 && de.history.redo_len() == 1);
assert!(de.history.undo_bytes == 2 && de.history.redo_bytes == 3);
de.history.undo_bytes = u64::MAX - 1;
assert!(matches!(de.apply(4, &Edit::Redo), Some(_)));
assert_history_bytes(&de.history);
assert!(de.history.undo_len() == 2 && de.history.redo_len() == 0);
assert!(de.history.undo_bytes == 5 && de.history.redo_bytes == 0);
Ok(())
});
}

#[test]
fn document_line_count_counts_newline_delimited_lines_across_empty_trailing_lf_and_multi_block_text() {
rt::testing::check(|| {
assert_eq!(Document::new(Str::new(), HistoryLimit { edits: 64, bytes: 1_048_576 }).line_count(), 1);
assert_eq!(Document::new(Str::lit("a"), HistoryLimit { edits: 64, bytes: 1_048_576 }).line_count(), 1);
assert_eq!(Document::new(Str::lit("a\n"), HistoryLimit { edits: 64, bytes: 1_048_576 }).line_count(), 2);
assert_eq!(Document::new(Str::lit("a\nb"), HistoryLimit { edits: 64, bytes: 1_048_576 }).line_count(), 2);
assert_eq!(Document::new(Str::lit("\n\n"), HistoryLimit { edits: 64, bytes: 1_048_576 }).line_count(), 3);
let mut long: Str = Str::with_capacity(420);
for _i in 0u64..100 {
long.push_str("abc");
}
long.push_str("\n");
for _i in 0u64..30 {
long.push_str("xyz");
}
long.push_str("\n");
assert_eq!(Document::new(long, HistoryLimit { edits: 64, bytes: 1_048_576 }).line_count(), 3);
Ok(())
});
}

#[test]
fn map_offset_biased_and_map_offset_tracked_handle_inserts_replacements_deletions_and_saturation() {
rt::testing::check(|| {
// Pure insertion at 3: "abc" + "XY" + "def".
let ins = EditDelta { at: 3, deleted_len: 0, inserted_len: 2, rev: 1 };
assert!(map_offset_biased(2, ins, Edge::Before) == 2 && map_offset_biased(2, ins, Edge::After) == 2);
assert!(map_offset_biased(3, ins, Edge::Before) == 3 && map_offset_biased(3, ins, Edge::After) == 5);
assert!(map_offset_biased(4, ins, Edge::Before) == 6 && map_offset_biased(4, ins, Edge::After) == 6);
assert!(map_offset_tracked(3, ins, Edge::Before) == Some(3));
assert!(map_offset_tracked(3, ins, Edge::After) == Some(5));
// Replacement of [2, 5) ("cde") with "Z" (len 1).
let rep = EditDelta { at: 2, deleted_len: 3, inserted_len: 1, rev: 2 };
assert_eq!(map_offset_biased(1, rep, Edge::After), 1);
assert!(map_offset_biased(2, rep, Edge::Before) == 2 && map_offset_biased(2, rep, Edge::After) == 3);
assert!(map_offset_biased(3, rep, Edge::Before) == 2 && map_offset_biased(3, rep, Edge::After) == 3);
assert!(map_offset_biased(5, rep, Edge::Before) == 2 && map_offset_biased(5, rep, Edge::After) == 3);
assert!(map_offset_biased(6, rep, Edge::Before) == 4 && map_offset_biased(6, rep, Edge::After) == 4);
// map_offset matches .After across every boundary.
for p in 0u64..8 {
assert_eq!(map_offset(p, rep), map_offset_biased(p, rep, Edge::After));
}
// Tracked drops strictly interior offsets (3, 4) and retains edges (2, 5).
assert!(map_offset_tracked(1, rep, Edge::After) == Some(1));
assert!(map_offset_tracked(2, rep, Edge::Before) == Some(2));
assert!(map_offset_tracked(2, rep, Edge::After) == Some(3));
assert!(matches!(map_offset_tracked(3, rep, Edge::Before), None));
assert!(matches!(map_offset_tracked(4, rep, Edge::After), None));
assert!(map_offset_tracked(5, rep, Edge::Before) == Some(2));
assert!(map_offset_tracked(5, rep, Edge::After) == Some(3));
assert!(map_offset_tracked(6, rep, Edge::Before) == Some(4));
// Overflow / saturation guards (including at + deleted_len > u64.MAX).
let top_ins = EditDelta { at: u64::MAX, deleted_len: 0, inserted_len: 5, rev: 3 };
assert_eq!(map_offset_biased(u64::MAX, top_ins, Edge::Before), u64::MAX);
assert_eq!(map_offset_biased(u64::MAX, top_ins, Edge::After), u64::MAX);
let top_del = EditDelta { at: u64::MAX - 2, deleted_len: 10, inserted_len: 5, rev: 4 };
assert_eq!(map_offset_biased(u64::MAX - 1, top_del, Edge::Before), u64::MAX - 2);
assert_eq!(map_offset_biased(u64::MAX - 1, top_del, Edge::After), u64::MAX);
assert!(matches!(map_offset_tracked(u64::MAX - 1, top_del, Edge::Before), None));
assert!(map_offset_tracked(u64::MAX - 2, top_del, Edge::Before) == Some(u64::MAX - 2));
Ok(())
});
}

#[test]
fn remap_span_covers_exclusive_inclusive_partial_overlap_collapse_and_undo_round_trips() {
rt::testing::check(|| {
assert_eq!((ByteSpan { start: 2, end: 5 }).len(), 3);
assert_eq!((ByteSpan { start: 5, end: 5 }).len(), 0);
assert_eq!((ByteSpan { start: 7, end: 5 }).len(), 0);
// Empty and inverted inputs always return .None.
let noop = EditDelta { at: 0, deleted_len: 0, inserted_len: 0, rev: 1 };
assert!(matches!(remap_span(ByteSpan { start: 3, end: 3 }, noop, Edge::Before, Edge::After), None));
assert!(matches!(remap_span(ByteSpan { start: 4, end: 2 }, noop, Edge::Before, Edge::After), None));
// "hello world": mark on "world" [6, 11).
let world = ByteSpan { start: 6, end: 11 };
let hello_sp = ByteSpan { start: 0, end: 6 };
// Typing "!" at start (6) and "?" at end (11).
let ins_start = EditDelta { at: 6, deleted_len: 0, inserted_len: 1, rev: 1 };
assert!(remap_span(world, ins_start, Edge::After, Edge::Before) == (Some(ByteSpan { start: 7, end: 12 })));
assert!(remap_span(world, ins_start, Edge::Before, Edge::After) == (Some(ByteSpan { start: 6, end: 12 })));
let ins_end = EditDelta { at: 11, deleted_len: 0, inserted_len: 1, rev: 2 };
assert!(remap_span(world, ins_end, Edge::After, Edge::Before) == (Some(ByteSpan { start: 6, end: 11 })));
assert!(remap_span(world, ins_end, Edge::After, Edge::After) == (Some(ByteSpan { start: 6, end: 12 })));
// Replacing "world" [6, 11) with "earth" drops exclusive mark, keeps inclusive mark, leaves neighbor intact.
let rep_world = EditDelta { at: 6, deleted_len: 5, inserted_len: 5, rev: 3 };
assert!(matches!(remap_span(world, rep_world, Edge::After, Edge::Before), None));
assert!(remap_span(world, rep_world, Edge::Before, Edge::After) == (Some(ByteSpan { start: 6, end: 11 })));
assert!(remap_span(hello_sp, rep_world, Edge::After, Edge::Before) == (Some(ByteSpan { start: 0, end: 6 })));
// Deleting "world" completely drops even an inclusive mark.
let del_world = EditDelta { at: 6, deleted_len: 5, inserted_len: 0, rev: 4 };
assert!(matches!(remap_span(world, del_world, Edge::Before, Edge::After), None));
// Partial edit inside "world" ("or" -> "i") shrinks exclusive mark to "wild" [6, 10).
let inner = EditDelta { at: 7, deleted_len: 2, inserted_len: 1, rev: 5 };
assert!(remap_span(world, inner, Edge::After, Edge::Before) == (Some(ByteSpan { start: 6, end: 10 })));
// Overlapping edit across start ("llo wo" [2, 8) -> "XY") trims to surviving tail "rld" [4, 7).
let overlap_l = EditDelta { at: 2, deleted_len: 6, inserted_len: 2, rev: 6 };
assert!(remap_span(world, overlap_l, Edge::After, Edge::Before) == (Some(ByteSpan { start: 4, end: 7 })));
assert!(remap_span(world, overlap_l, Edge::Before, Edge::Before) == (Some(ByteSpan { start: 2, end: 7 })));
// Saturation collapse near u64.MAX returns .None instead of wrapping.
let sat = EditDelta { at: 0, deleted_len: 0, inserted_len: 4, rev: 7 };
assert!(matches!(remap_span(ByteSpan { start: u64::MAX - 2, end: u64::MAX }, sat, Edge::After, Edge::Before), None));
// End-to-end Document apply + undo round-trip preserves exclusive span on untouched word.
let mut doc = Document::new(Str::lit("hello world"), HistoryLimit { edits: 64, bytes: 1_048_576 });
let Some(d1) = doc.apply(0, &Edit::Replace { selection: Selection { anchor: 0, caret: 5 }, text: Str::lit("hi") }) else {
assert!(false);
return Ok(());
};
let Some(s1) = remap_span(world, d1, Edge::After, Edge::Before) else {
assert!(false);
return Ok(());
};
assert!(&doc.text[s1.start as usize..s1.end as usize] == "world");
let Some(d2) = doc.apply(1, &Edit::Undo) else {
assert!(false);
return Ok(());
};
let Some(s2) = remap_span(s1, d2, Edge::After, Edge::Before) else {
assert!(false);
return Ok(());
};
assert!(s2 == world && &doc.text[s2.start as usize..s2.end as usize] == "world");
Ok(())
});
}

pub(crate) fn exercise_doc_zero_alloc(clusters: &str, document: &mut Document, committed: EditDelta, history: &mut History) {
let _budget = AllocBudget::new(0);
assert_eq!((ByteSpan { start: 2, end: 7 }).len(), 5);
assert_eq!((ByteSpan { start: 4, end: 4 }).len(), 0);
assert_eq!((ByteSpan { start: 9, end: 4 }).len(), 0);
assert_eq!(boundary(clusters, 0, Edge::Before), 0);
assert_eq!(boundary(clusters, 100, Edge::After), 19);
assert_eq!(boundary(clusters, 17, Edge::Before), 17);
assert_eq!(boundary(clusters, 1, Edge::Before), 0);
assert_eq!(boundary(clusters, 2, Edge::After), 3);
assert_eq!(boundary(clusters, 4, Edge::Before), 3);
assert_eq!(boundary(clusters, 4, Edge::After), 5);
assert_eq!(snap(clusters, 3, Edge::Before), 3);
assert_eq!(snap(clusters, 7, Edge::Before), 5);
assert_eq!(snap(clusters, 9, Edge::After), 16);
assert_eq!(snap(&document.text, 2, Edge::Before), 0);
assert_eq!(snap(&document.text, 2, Edge::After), 11);
let shrink_delta = EditDelta { at: 2, deleted_len: 3, inserted_len: 1, rev: 2 };
let grow_delta = EditDelta { at: 2, deleted_len: 1, inserted_len: 4, rev: 3 };
let saturate_delta = EditDelta { at: u64::MAX - 1, deleted_len: 0, inserted_len: 4, rev: 4 };
assert_eq!(map_offset_biased(1, shrink_delta, Edge::After), 1);
assert_eq!(map_offset_biased(3, shrink_delta, Edge::Before), 2);
assert_eq!(map_offset_biased(3, shrink_delta, Edge::After), 3);
assert_eq!(map_offset_biased(6, shrink_delta, Edge::Before), 4);
assert_eq!(map_offset_biased(5, grow_delta, Edge::After), 8);
assert_eq!(map_offset_biased(u64::MAX, saturate_delta, Edge::After), u64::MAX);
assert!(matches!(map_offset_tracked(3, shrink_delta, Edge::Before), None));
assert!(map_offset_tracked(2, shrink_delta, Edge::Before) == Some(2));
assert!(map_offset_tracked(5, shrink_delta, Edge::After) == Some(3));
assert!(map_offset_tracked(6, shrink_delta, Edge::After) == Some(4));
assert_eq!(map_offset(3, shrink_delta), 3);
assert_eq!(map_offset(5, grow_delta), 8);
let shifted = remap_selection(Selection { anchor: 6, caret: 3 }, shrink_delta);
assert!(shifted == (Selection { anchor: 4, caret: 3 }));
assert!(matches!(remap_span(ByteSpan { start: 3, end: 3 }, shrink_delta, Edge::Before, Edge::After), None));
assert!(matches!(remap_span(ByteSpan { start: 5, end: 2 }, shrink_delta, Edge::Before, Edge::After), None));
assert!(matches!(remap_span(ByteSpan { start: 2, end: 5 }, shrink_delta, Edge::After, Edge::Before), None));
let inclusive = remap_span(ByteSpan { start: 2, end: 5 }, shrink_delta, Edge::Before, Edge::After);
assert!(inclusive == (Some(ByteSpan { start: 2, end: 3 })));
let grown = remap_span(ByteSpan { start: 4, end: 7 }, grow_delta, Edge::After, Edge::Before);
assert!(grown == (Some(ByteSpan { start: 7, end: 10 })));
let initial = Selection { anchor: 10, caret: 4 };
let expected = Selection { anchor: 13, caret: 11 };
assert!(reconcile(initial, 0, document, committed) == Some(expected));
assert!(matches!(reconcile(initial, 0, document, EditDelta { rev: 0, ..committed }), None));
assert!(matches!(reconcile(initial, 1, document, committed), None));
assert!(matches!(reconcile(initial, 1, document, EditDelta { rev: 2, ..committed }), None));
assert!(matches!(reconcile(initial, 0, document, EditDelta { at: 0, ..committed }), None));
let mut pane = EditorSession::<u64> { owner: 7, selection: initial, scroll_y: 12.5, rev: 0 };
assert!(pane.remap(document, committed));
assert!(pane.selection == expected);
assert_eq!(pane.rev, 1);
assert_eq!(pane.owner, 7);
assert!(pane.scroll_y == 12.5);
assert!(!pane.remap(document, committed));
// Exercise both the incremental update and the underflow recount back to the true count.
assert_eq!(document.newlines, 3);
shift_newlines(document, 1, 2);
assert_eq!(document.newlines, 4);
shift_newlines(document, 10, 0);
assert_eq!(document.newlines, 3);
let step_delta = EditDelta { at: 0, deleted_len: 2, inserted_len: 3, rev: 1 };
let overflow_delta = EditDelta { at: 0, deleted_len: u64::MAX, inserted_len: 1, rev: 2 };
history.undo_bytes = 5;
history.redo_bytes = 0;
assert!(!shift_bytes(history, overflow_delta, true));
assert!(shift_bytes(history, step_delta, true));
assert_eq!(history.undo_bytes, 0);
assert_eq!(history.redo_bytes, 5);
assert!(!shift_bytes(history, step_delta, true));
assert!(shift_bytes(history, step_delta, false));
assert_eq!(history.undo_bytes, 5);
assert_eq!(history.redo_bytes, 0);
assert!(!shift_bytes(history, step_delta, false));
history.redo_bytes = u64::MAX - 2;
assert!(!shift_bytes(history, step_delta, true));
history.undo_bytes = u64::MAX - 2;
history.redo_bytes = 5;
assert!(!shift_bytes(history, step_delta, false));
}

#[test]
fn document_boundary_remap_and_counter_helpers_perform_zero_heap_allocations() {
rt::testing::check(|| {
// e + U+0301, CR LF, woman + U+200D + laptop, then ASCII tail "!xy" (19 bytes).
let clusters = "e\u{0301}\r\n\u{1F469}\u{200D}\u{1F4BB}!xy";
// Heap-backed text (> 23 bytes) whose seam fuses into one 11-byte ZWJ cluster on insert.
let mut document = Document::new(Str::lit("\u{1F469}\u{1F4BB}\nalpha\nbeta\ngamma"), HistoryLimit { edits: 64, bytes: 1_048_576 });
let seam = Selection { anchor: 4, caret: 4 };
let joiner_edit = Edit::Replace { selection: seam, text: Str::lit("\u{200D}") };
let Some(committed) = document.apply(0, &joiner_edit) else {
assert!(false);
return Ok(());
};
let mut history = History::new(HistoryLimit { edits: 4, bytes: u64::MAX });
exercise_doc_zero_alloc(clusters, &mut document, committed, &mut history);
Ok(())
});
}

pub(crate) fn apply_append_zero_alloc(document: &mut Document, text: &str) -> Option<EditDelta> {
let _budget = AllocBudget::new(0);
let end = document.len();
let base_rev = document.rev();
let selection = Selection { anchor: end, caret: end };
document.apply(base_rev, &Edit::Replace { selection, text: rt::owned(&text) })
}

pub(crate) fn apply_edit_zero_alloc(document: &mut Document, edit: &Edit) -> Option<EditDelta> {
let _budget = AllocBudget::new(0);
let base_rev = document.rev();
document.apply(base_rev, edit)
}

#[test]
fn short_tail_appends_with_spare_capacity_allocate_nothing() {
rt::testing::check(|| {
let mut seed = rt::text::repeat("0123456789abcde\n", 256);
assert_eq!(seed.len() as u64, 4096);
rt::text_reserve(&mut seed, 1024);
// Default HistoryLimit preallocates 64 undo slots, so 32 appends do not grow the undo Vec.
let mut document = Document::new(seed, HistoryLimit { edits: 64, bytes: 1_048_576 });
let pieces: [Str; 8] = [Str::lit("a"), Str::lit("b"), Str::lit("\n"), Str::lit("e"), Str::lit("\u{0301}"), Str::lit("\u{1F375}"), Str::lit("\r\n"), Str::lit("tail")];
let mut expected_len: u64 = 4096;
let mut expected_lines: u64 = 257;
let mut expected_rev: u64 = 0;
let allocs_before = heap_allocs();
let bytes_before = rt::perf::heap_bytes();
let copies_before = rt::perf::buffer_copies();
for _round in 0u64..4 {
for piece in pieces.iter() {
let Some(delta) = apply_append_zero_alloc(&mut document, piece) else {
assert!(false);
return Ok(());
};
expected_rev += 1;
assert_eq!(delta.at, expected_len);
assert_eq!(delta.deleted_len, 0);
assert_eq!(delta.inserted_len, piece.len() as u64);
assert_eq!(delta.rev, expected_rev);
expected_len += piece.len() as u64;
expected_lines += rt::bytes::count_byte(piece.as_bytes(), 10);
}
}
assert_eq!(heap_allocs(), allocs_before);
assert_eq!(rt::perf::heap_bytes(), bytes_before);
assert_eq!(rt::perf::buffer_copies(), copies_before);
assert_eq!(document.len(), expected_len);
assert_eq!(document.line_count(), expected_lines);
// A heap-backed >23-byte append into spare capacity only allocates the retained history copy,
// never the 4 KiB document prefix.
let long_tail = rt::text::repeat("abcd", 8);
let end = document.len();
let rev = document.rev();
let long_selection = Selection { anchor: end, caret: end };
let long_edit = Edit::Replace { selection: long_selection, text: long_tail.clone() };
let long_bytes_before = rt::perf::heap_bytes();
assert!(matches!(document.apply(rev, &long_edit), Some(_)));
assert!(rt::perf::heap_bytes() - long_bytes_before < 256);
assert!(document.text().ends_with(&*long_tail));
// Redoing a tail append reuses spare capacity without copying the existing prefix.
let undo_rev = document.rev();
assert!(matches!(document.apply(undo_rev, &Edit::Undo), Some(_)));
rt::text_reserve(&mut document.text, 128);
let redo_allocs = heap_allocs();
let redo_bytes = rt::perf::heap_bytes();
let redo_copies = rt::perf::buffer_copies();
assert!(matches!(apply_edit_zero_alloc(&mut document, &Edit::Redo), Some(_)));
assert_eq!(heap_allocs(), redo_allocs);
assert_eq!(rt::perf::heap_bytes(), redo_bytes);
assert_eq!(rt::perf::buffer_copies(), redo_copies);
assert!(document.text().ends_with(&*long_tail));
// Undoing a tail deletion also appends the removed suffix in place.
let before_delete = document.len();
let delete_span = Selection { anchor: before_delete - 4, caret: before_delete };
let delete_rev = document.rev();
assert!(matches!(document.apply(delete_rev, &Edit::Replace { selection: delete_span, text: Str::new() }), Some(_)));
rt::text_reserve(&mut document.text, 128);
let undo_allocs = heap_allocs();
let undo_bytes = rt::perf::heap_bytes();
let undo_copies = rt::perf::buffer_copies();
assert!(matches!(apply_edit_zero_alloc(&mut document, &Edit::Undo), Some(_)));
assert_eq!(heap_allocs(), undo_allocs);
assert_eq!(rt::perf::heap_bytes(), undo_bytes);
assert_eq!(rt::perf::buffer_copies(), undo_copies);
assert_eq!(document.len(), before_delete);
assert!(document.text().ends_with(&*long_tail));
Ok(())
});
}

#[test]
fn repeated_single_byte_appends_grow_geometrically_and_handle_static_initial_text() {
rt::testing::check(|| {
// Disabling history isolates document-buffer growth across SSO (<= 23 B) and heap classes.
let mut growing = Document::new(Str::new(), HistoryLimit { edits: 0, bytes: 0 });
let allocs_before = heap_allocs();
let bytes_before = rt::perf::heap_bytes();
for step in 0u64..4096 {
let edit = Edit::Replace { selection: Selection { anchor: step, caret: step }, text: Str::lit("z") };
assert!(matches!(growing.apply(step, &edit), Some(_)));
}
assert!(heap_allocs() - allocs_before <= 32);
assert!(rt::perf::heap_bytes() - bytes_before <= 32_768);
assert_eq!(growing.len(), 4096);
assert_eq!(&*growing.text(), &*rt::text::repeat("z", 4096));
// Appending onto a static literal > 23 bytes promotes cleanly to an owned heap buffer.
let literal = "static prefix longer than twenty-three bytes";
let mut from_literal = Document::new(Str::lit("static prefix longer than twenty-three bytes"), HistoryLimit { edits: 64, bytes: 1_048_576 });
let literal_len = from_literal.len();
let selection = Selection { anchor: literal_len, caret: literal_len };
assert!(matches!(from_literal.apply(0, &Edit::Replace { selection, text: Str::lit("!") }), Some(_)));
assert_eq!(&*from_literal.text(), "static prefix longer than twenty-three bytes!");
assert!(matches!(from_literal.apply(1, &Edit::Undo), Some(_)));
assert_eq!(&*from_literal.text(), AsRef::<str>::as_ref(&literal));
Ok(())
});
}

pub(crate) fn flat_splice_reference(source: &str, start: u64, end: u64, insert: &str) -> Str {
let mut out = Str::with_capacity((source.len() as u64 - (end - start) + insert.len() as u64) as usize);
out.push_str(&source[..start as usize]);
out.push_str(insert);
out.push_str(&source[end as usize..source.len()]);
out
}

#[test]
fn in_place_append_matches_a_flat_splice_reference_across_mixed_edits_and_undo_redo() {
rt::testing::check(|| {
let corpus: [Str; 13] = [Str::new(), Str::lit("a"), Str::lit("\r"), Str::lit("\n"), Str::lit("\r\n"), Str::lit("e"), Str::lit("\u{0301}"), Str::lit("\u{1F1FA}\u{1F1F8}"), Str::lit("\u{1F1EF}"), Str::lit("\u{1F469}"), Str::lit("\u{200D}"), Str::lit("\u{1F4BB}"), Str::lit("thirty-byte-heap-payload-01234")];
let mut document = Document::new(Str::new(), HistoryLimit { edits: 512, bytes: 1_048_576 });
let mut model = Str::new();
let mut model_rev: u64 = 0;
let mut model_undo: Vec<(u64, Str, Str)> = Vec::new();
let mut model_redo: Vec<(u64, Str, Str)> = Vec::new();
let mut random_state: u64 = 0x9E37_79B9_7F4A_7C15;
for _step in 0u64..240 {
random_state = rt::hash::mix64(random_state ^ 0xD1B5_4A32_D192_ED03);
let action = random_state % 10;
let len = model.len() as u64;
if action < 4 {
// Tail append (including empty no-op and cluster-fusing pieces).
let piece = &corpus[((random_state >> 8u64) % corpus.len() as u64) as usize];
let selection = Selection { anchor: len, caret: len };
let edit = Edit::Replace { selection, text: rt::owned(&piece) };
let got = document.apply(model_rev, &edit);
if piece.is_empty() {
assert!(matches!(got, None));
} else {
model = flat_splice_reference(&model, len, len, piece);
model_rev += 1;
model_redo.clear();
model_undo.push((len, Str::new(), rt::owned(&piece)));
let want = EditDelta { at: len, deleted_len: 0, inserted_len: piece.len() as u64, rev: model_rev };
assert!(got == Some(want));
}
} else if action < 7 {
// Arbitrary (possibly reversed, mid-cluster, or out-of-bounds) replacement.
let anchor = (random_state >> 8u64) % (len + 2);
let caret = (random_state >> 20u64) % (len + 2);
let piece = &corpus[((random_state >> 32u64) % corpus.len() as u64) as usize];
let selection = Selection { anchor, caret };
let edit = Edit::Replace { selection, text: rt::owned(&piece) };
let got = document.apply(model_rev, &edit);
if anchor > len || caret > len {
assert!(matches!(got, None));
} else {
let raw_start = if anchor < caret {
anchor
} else {
caret
};
let raw_end = if anchor < caret {
caret
} else {
anchor
};
let start = snap(&model, raw_start, Edge::Before);
let end = if raw_end == raw_start {
start
} else {
snap(&model, raw_end, Edge::After)
};
if &model[start as usize..end as usize] == piece {
assert!(matches!(got, None));
} else {
let removed = Str::from(&model[start as usize..end as usize]);
model = flat_splice_reference(&model, start, end, piece);
model_rev += 1;
model_redo.clear();
model_undo.push((start, removed.clone(), rt::owned(&piece)));
let want = EditDelta { at: start, deleted_len: removed.len() as u64, inserted_len: piece.len() as u64, rev: model_rev };
assert!(got == Some(want));
}
}
} else if action == 7 {
// Stale revision is always refused without mutating text or history.
let stale = model_rev + 1;
let edit = Edit::Replace { selection: Selection { anchor: len, caret: len }, text: Str::lit("x") };
assert!(matches!(document.apply(stale, &edit), None));
} else if action == 8 {
let got = document.apply(model_rev, &Edit::Undo);
if model_undo.is_empty() {
assert!(matches!(got, None));
} else {
let (at, removed, inserted) = model_undo.pop().ok_or(NotFound {})?;
model = flat_splice_reference(&model, at, at + inserted.len() as u64, &removed);
model_rev += 1;
let want = EditDelta { at, deleted_len: inserted.len() as u64, inserted_len: removed.len() as u64, rev: model_rev };
model_redo.push((at, removed, inserted));
assert!(got == Some(want));
}
} else {
let got = document.apply(model_rev, &Edit::Redo);
if model_redo.is_empty() {
assert!(matches!(got, None));
} else {
let (at, removed, inserted) = model_redo.pop().ok_or(NotFound {})?;
model = flat_splice_reference(&model, at, at + removed.len() as u64, &inserted);
model_rev += 1;
let want = EditDelta { at, deleted_len: removed.len() as u64, inserted_len: inserted.len() as u64, rev: model_rev };
model_undo.push((at, removed, inserted));
assert!(got == Some(want));
}
}
assert_eq!(&*document.text(), &*model);
assert_eq!(document.rev(), model_rev);
assert_eq!(document.line_count(), rt::bytes::count_byte(model.as_bytes(), 10) + 1);
assert_eq!(document.undo_len(), model_undo.len() as u64);
assert_eq!(document.redo_len(), model_redo.len() as u64);
}
Ok(())
});
}

#[test]
fn short_non_append_edits_and_their_undo_and_redo_stay_inline_with_zero_allocations() {
rt::testing::check(|| {
// Default HistoryLimit preallocates 64 undo slots; std.text.reserve keeps <= 23 B inline.
let mut document = Document::new(Str::lit("abc"), HistoryLimit { edits: 64, bytes: 1_048_576 });
let allocs_before = heap_allocs();
let bytes_before = rt::perf::heap_bytes();
let middle = Edit::Replace { selection: Selection { anchor: 1, caret: 2 }, text: Str::lit("X") };
assert!(matches!(apply_edit_zero_alloc(&mut document, &middle), Some(_)));
assert_eq!(&*document.text(), "aXc");
assert!(matches!(apply_edit_zero_alloc(&mut document, &Edit::Undo), Some(_)));
assert_eq!(&*document.text(), "abc");
assert!(matches!(apply_edit_zero_alloc(&mut document, &Edit::Redo), Some(_)));
assert_eq!(&*document.text(), "aXc");
// Boundary of the 23-byte inline string representation, including undo of a short append.
let fill = Edit::Replace { selection: Selection { anchor: 1, caret: 2 }, text: Str::lit("01234567890123456789") };
assert!(matches!(apply_edit_zero_alloc(&mut document, &fill), Some(_)));
assert_eq!(document.len(), 22);
assert!(matches!(apply_append_zero_alloc(&mut document, "!"), Some(_)));
assert_eq!(document.len(), 23);
assert!(matches!(apply_edit_zero_alloc(&mut document, &Edit::Undo), Some(_)));
assert_eq!(document.len(), 22);
assert_eq!(heap_allocs(), allocs_before);
assert_eq!(rt::perf::heap_bytes(), bytes_before);
Ok(())
});
}

#[test]
fn undo_and_redo_restore_pre_edit_and_post_edit_carets_across_trimming() {
rt::testing::check(|| {
let cases: [(Str, u64, u64, Str, u64, u64); 8] = [(Str::lit("abcd"), 2, 2, Str::lit("XY"), 2, 4), (Str::lit("abcd"), 1, 2, Str::new(), 2, 1), (Str::lit("abcd"), 2, 1, Str::new(), 1, 1), (Str::lit("one two"), 4, 0, Str::new(), 0, 0), (Str::lit("abcdef"), 1, 4, Str::lit("X"), 4, 2), (Str::lit("abcdef"), 4, 1, Str::lit("X"), 1, 2), (Str::lit("Ae\u{0301}Z"), 3, 2, Str::new(), 1, 1), (Str::lit("\u{1F1FA}x\u{1F1F8}"), 5, 4, Str::new(), 4, 8)];
for (seed, a, c, repl, before_c, after_c) in cases.iter() {
let mut doc = Document::new(rt::owned(&seed), HistoryLimit { edits: 64, bytes: 1_048_576 });
let sel = Selection { anchor: *a, caret: *c };
assert!(matches!(doc.last_caret(), None));
assert!(matches!(doc.apply(0, &Edit::Replace { selection: sel, text: rt::owned(&repl) }), Some(_)));
let edited = doc.to_str();
assert!(doc.last_caret() == Some(*after_c));
assert!(matches!(doc.apply(0, &Edit::Undo), None));
assert!(doc.last_caret() == Some(*after_c));
assert!(matches!(doc.apply(1, &Edit::Undo), Some(_)));
assert_eq!(&*doc.text(), AsRef::<str>::as_ref(&seed));
assert!(doc.last_caret() == Some(*before_c));
assert!(matches!(doc.apply(2, &Edit::Redo), Some(_)));
assert_eq!(&*doc.text(), &*edited);
assert!(doc.last_caret() == Some(*after_c));
}
let mut d = Document::new(Str::lit("abcdef"), HistoryLimit { edits: 10, bytes: 3 });
let trims: [(u64, u64, u64); 3] = [(0, 0, 2), (1, 2, 0), (2, 1, 2)];
for &(rev, a, c) in trims.iter() {
let sel = Selection { anchor: a, caret: c };
assert!(matches!(d.apply(rev, &Edit::Replace { selection: sel, text: Str::new() }), Some(_)));
}
assert!(matches!(d.apply(3, &Edit::Undo), Some(_)));
assert!(d.last_caret() == Some(2));
assert!(matches!(d.apply(4, &Edit::Undo), Some(_)));
assert_eq!(&*d.text(), "cdef");
assert!(d.last_caret() == Some(0));
assert!(matches!(d.apply(5, &Edit::Undo), None));
assert!(d.last_caret() == Some(0));
let clear: Edit = Edit::Replace { selection: Selection { anchor: 4, caret: 0 }, text: Str::new() };
assert!(matches!(d.apply(5, &clear), Some(_)));
assert_eq!(d.undo_len(), 0);
assert_eq!(d.redo_len(), 0);
assert!(d.last_caret() == Some(0));
Ok(())
});
}
