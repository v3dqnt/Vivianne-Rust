//! Tests for `builtin.rs`.

use super::*;

#[test]
fn a_notebook_cell_with_a_long_line_of_wide_characters_is_cut_without_panicking() {
    let cell = json!({ "cell_type": "code", "source": ["é".repeat(150)] });
    let out = read_notebook_summary("n.ipynb", json!({ "cells": [cell] }));
    assert!(!out.is_error, "{}", out.content);
    assert!(out.content.contains(&format!("{}...", "é".repeat(100))), "{}", out.content);
}
