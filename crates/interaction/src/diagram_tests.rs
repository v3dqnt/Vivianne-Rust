use super::*;

fn node(id: &str) -> Node {
    Node {
        id: id.to_owned(),
        label: id.to_uppercase(),
        kind: NodeKind::Box,
    }
}

fn edge(from: &str, to: &str) -> Edge {
    Edge {
        from: from.to_owned(),
        to: to.to_owned(),
        label: None,
        style: EdgeStyle::Solid,
    }
}

fn small() -> Diagram {
    Diagram {
        nodes: vec![node("a"), node("b")],
        edges: vec![edge("a", "b")],
        layout: Layout::LeftToRight,
    }
}

#[test]
fn a_small_diagram_passes_and_reads_as_text() {
    let diagram = small();
    assert_eq!(diagram.check(), Ok(()));
    assert_eq!(diagram.as_lines(), ["[A]", "[B]", "A -> B"]);
}

#[test]
fn every_limit_is_refused_with_a_reason() {
    let mut many = small();
    many.nodes = (0..=MAX_NODES).map(|i| node(&format!("n{i}"))).collect();
    assert!(many.check().unwrap_err().contains("at most 12 nodes"));

    let mut edges = small();
    edges.edges = (0..=MAX_EDGES).map(|_| edge("a", "b")).collect();
    assert!(edges.check().unwrap_err().contains("at most 20 edges"));

    let mut twice = small();
    twice.nodes.push(node("a"));
    assert!(twice.check().unwrap_err().contains("used twice"));

    let mut dangling = small();
    dangling.edges.push(edge("a", "zzz"));
    assert!(dangling.check().unwrap_err().contains("not a node"));

    let mut long = small();
    long.nodes[0].label = "x".repeat(MAX_LABEL + 1);
    assert!(long.check().is_err());

    let mut control = small();
    control.nodes[0].label = "a\u{7}b".to_owned();
    assert!(control.check().is_err());

    let mut odd_id = small();
    odd_id.nodes[0].id = "a b".to_owned();
    assert!(odd_id.check().is_err());

    let empty = Diagram {
        nodes: vec![],
        edges: vec![],
        layout: Layout::TopToBottom,
    };
    assert!(empty.check().is_err());
}

#[test]
fn an_unknown_field_or_kind_is_refused_when_read() {
    let extra = r#"{"nodes":[{"id":"a","label":"A","href":"http://x"}]}"#;
    assert!(serde_json::from_str::<Diagram>(extra).is_err());
    let kind = r#"{"nodes":[{"id":"a","label":"A","kind":"script"}]}"#;
    assert!(serde_json::from_str::<Diagram>(kind).is_err());
    let ok = r#"{"nodes":[{"id":"a","label":"A","kind":"store"}],"layout":"top_to_bottom"}"#;
    assert!(serde_json::from_str::<Diagram>(ok).is_ok());
}
