//! Unit tests for `skills.rs`: front matter, ordering, plugin walks, duplicates and the body cap.

use super::*;

/// A scratch folder under the system temp folder, removed when the guard goes. It deletes only the folder it made.
struct Scratch(PathBuf);

impl Scratch {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "viv-skills-{tag}-{}",
            uuid::Uuid::new_v4().simple()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn write(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

fn skill_md(root: &Path, folder: &str, text: &str) {
    write(&root.join(folder).join("SKILL.md"), text);
}

fn only_roots(own: Option<PathBuf>) -> Roots {
    Roots {
        own,
        ..Roots::default()
    }
}

fn names(skills: &[Skill]) -> Vec<(&str, &str)> {
    skills
        .iter()
        .map(|s| (s.origin.as_str(), s.name.as_str()))
        .collect()
}

#[test]
fn front_matter_with_quotes_and_block_scalars() {
    let scratch = Scratch::new("quotes");
    let root = scratch.path().join("own");
    skill_md(
        &root,
        "single",
        "---\nname: 'Single Quoted'\ndescription: 'Says hi: twice'\n---\nBody.\n",
    );
    skill_md(
        &root,
        "double",
        "---\nname: \"Double\"\ndescription: \"Quoted \\\"text\\\"\"\n---\n",
    );
    skill_md(
        &root,
        "folded",
        "---\nname: folded\ndescription: >-\n  First part\n  second part\nmodel: ignored\n---\nBody\n",
    );
    skill_md(
        &root,
        "literal",
        "---\nname: literal\ndescription: |\n  Line one\n  Line two\n---\n",
    );
    let skills = discover(&only_roots(Some(root)));
    let by_name = |n: &str| {
        skills
            .iter()
            .find(|s| s.name == n)
            .unwrap()
            .description
            .clone()
    };
    assert_eq!(by_name("Single Quoted"), "Says hi: twice");
    assert_eq!(by_name("Double"), "Quoted \\\"text\\\"");
    assert_eq!(by_name("folded"), "First part second part");
    assert_eq!(skills.len(), 4);
    assert!(skills.iter().all(|s| s.origin == "own"));
}

#[test]
fn a_missing_name_takes_the_folder_name() {
    let scratch = Scratch::new("noname");
    let root = scratch.path().join("own");
    skill_md(&root, "my-folder", "---\ndescription: Does a thing\n---\n");
    let skills = discover(&only_roots(Some(root)));
    assert_eq!(skills[0].name, "my-folder");
    assert_eq!(skills[0].description, "Does a thing");
}

#[test]
fn a_missing_description_takes_the_first_body_line_capped() {
    let scratch = Scratch::new("nodesc");
    let root = scratch.path().join("own");
    let long = "x".repeat(300);
    skill_md(
        &root,
        "a",
        &format!("---\nname: a\n---\n\n   {long}  \nsecond\n"),
    );
    let skills = discover(&only_roots(Some(root)));
    assert_eq!(skills[0].description, "x".repeat(200));
}

#[test]
fn a_file_without_front_matter_uses_its_folder_and_first_line() {
    let scratch = Scratch::new("nofront");
    let root = scratch.path().join("own");
    skill_md(&root, "plain", "\n  Plain first line  \nmore\n");
    skill_md(&root, "unclosed", "---\nname: never closed\nno end here\n");
    let skills = discover(&only_roots(Some(root)));
    let plain = skills.iter().find(|s| s.name == "plain").unwrap();
    assert_eq!(plain.description, "Plain first line");
    let unclosed = skills.iter().find(|s| s.name == "unclosed").unwrap();
    assert_eq!(unclosed.description, "---");
}

#[test]
fn roots_sort_own_then_project_then_claude() {
    let scratch = Scratch::new("order");
    let base = scratch.path();
    let own = base.join("own");
    let project = base.join("project");
    let claude = base.join("claude");
    skill_md(&own, "b", "---\nname: b\ndescription: own b\n---\n");
    skill_md(&project, "a", "---\nname: a\ndescription: project a\n---\n");
    skill_md(&claude, "c", "---\nname: c\ndescription: claude c\n---\n");
    let roots = Roots {
        own: Some(own),
        claude: Some(claude),
        project: vec![project],
        plugins: Vec::new(),
        ..Roots::default()
    };
    let skills = discover(&roots);
    assert_eq!(
        names(&skills),
        vec![("own", "b"), ("project", "a"), ("claude", "c")]
    );
}

#[test]
fn plugin_skills_take_the_plugin_name_as_origin() {
    let scratch = Scratch::new("plugin");
    let cache = scratch.path().join("cache");
    skill_md(
        &cache
            .join("gpui-kit")
            .join("gpui-kit")
            .join("abc123")
            .join("skills"),
        "x",
        "---\nname: x\ndescription: nested\n---\n",
    );
    skill_md(
        &cache.join("zeta").join("skills"),
        "y",
        "---\nname: y\n---\n",
    );
    skill_md(
        &cache.join("node_modules").join("skills"),
        "hidden",
        "---\nname: hidden\n---\n",
    );
    let roots = Roots {
        plugins: vec![cache],
        ..Roots::default()
    };
    let skills = discover(&roots);
    assert_eq!(names(&skills), vec![("gpui-kit", "x"), ("zeta", "y")]);
    assert_eq!(skills[0].description, "nested");
}

#[test]
fn plugin_search_stops_at_the_depth_limit() {
    let scratch = Scratch::new("depth");
    let cache = scratch.path().join("cache");
    let mut shallow = cache.join("p");
    for _ in 0..7 {
        shallow.push("d");
    }
    skill_md(&shallow.join("skills"), "ok", "---\nname: ok\n---\n");
    let mut deep = cache.join("p");
    for _ in 0..8 {
        deep.push("d");
    }
    skill_md(
        &deep.join("skills"),
        "too-deep",
        "---\nname: too-deep\n---\n",
    );
    let roots = Roots {
        plugins: vec![cache],
        ..Roots::default()
    };
    let found: Vec<String> = discover(&roots).into_iter().map(|s| s.name).collect();
    assert_eq!(found, vec!["ok".to_owned()]);
}

#[test]
fn plugin_commands_become_namespaced_skills() {
    let scratch = Scratch::new("commands");
    let cache = scratch.path().join("cache");
    let plugin = cache.join("tools");
    skill_md(&plugin.join("skills"), "s", "---\nname: s\n---\n");
    write(
        &plugin.join("commands").join("review.md"),
        "---\ndescription: Reviews the diff\n---\nSteps.\n",
    );
    write(&plugin.join("commands").join("notes.txt"), "not a command");
    let loose = cache.join("loose");
    write(
        &loose.join("commands").join("alone.md"),
        "Only counts with skills.\n",
    );
    let roots = Roots {
        plugins: vec![cache],
        ..Roots::default()
    };
    let skills = discover(&roots);
    let command = skills.iter().find(|s| s.name == "tools:review").unwrap();
    assert_eq!(command.description, "Reviews the diff");
    assert_eq!(command.path, plugin.join("commands").join("review.md"));
    assert!(skills.iter().all(|s| s.name != "loose:alone"));
    assert!(skills.iter().all(|s| s.name != "tools:notes"));
    assert_eq!(skills.len(), 2);
}

#[test]
fn duplicate_names_keep_the_first_and_prefix_a_later_origin() {
    let scratch = Scratch::new("dupes");
    let base = scratch.path();
    let own = base.join("own");
    let claude = base.join("claude");
    let other = base.join("other");
    skill_md(&own, "same", "---\nname: same\ndescription: own\n---\n");
    skill_md(
        &claude,
        "same",
        "---\nname: same\ndescription: claude\n---\n",
    );
    skill_md(
        &other,
        "same",
        "---\nname: same\ndescription: second project\n---\n",
    );
    let roots = Roots {
        own: Some(own.clone()),
        claude: Some(claude),
        project: vec![other.clone()],
        plugins: Vec::new(),
        ..Roots::default()
    };
    let skills = discover(&roots);
    assert_eq!(
        names(&skills),
        vec![
            ("own", "same"),
            ("project", "project:same"),
            ("claude", "claude:same")
        ]
    );
    assert_eq!(skills[1].description, "second project");
    assert_eq!(skills[0].path, own.join("same").join("SKILL.md"));
}

#[test]
fn a_folder_with_the_same_name_in_one_origin_is_dropped() {
    let scratch = Scratch::new("sameorigin");
    let project_a = scratch.path().join("a");
    let project_b = scratch.path().join("b");
    skill_md(&project_a, "x", "---\nname: dup\n---\n");
    skill_md(&project_b, "y", "---\nname: dup\n---\n");
    let roots = Roots {
        project: vec![project_a, project_b],
        ..Roots::default()
    };
    assert_eq!(discover(&roots).len(), 1);
}

#[test]
fn read_body_strips_the_front_matter() {
    let scratch = Scratch::new("body");
    let root = scratch.path().join("own");
    skill_md(
        &root,
        "s",
        "---\nname: s\ndescription: d\n---\n\n# Title\nDo this.\n",
    );
    let skill = discover(&only_roots(Some(root))).remove(0);
    assert_eq!(read_body(&skill).unwrap(), "# Title\nDo this.\n");
}

#[test]
fn read_body_caps_the_text_at_256_kib() {
    let scratch = Scratch::new("cap");
    let root = scratch.path().join("own");
    let big = "a".repeat(400 * 1024);
    skill_md(&root, "big", &format!("---\nname: big\n---\n{big}"));
    let skill = discover(&only_roots(Some(root))).remove(0);
    let body = read_body(&skill).unwrap();
    assert_eq!(body.len(), 256 * 1024 - "---\nname: big\n---\n".len());
}

#[test]
fn hostile_bytes_and_missing_roots_never_panic() {
    let scratch = Scratch::new("hostile");
    let root = scratch.path().join("own");
    write(&root.join("bin").join("SKILL.md"), "");
    std::fs::write(
        root.join("bin").join("SKILL.md"),
        [0xff, 0xfe, b'-', 0x00, 0x80],
    )
    .unwrap();
    let roots = Roots {
        own: Some(root),
        claude: Some(scratch.path().join("missing")),
        project: vec![scratch.path().join("nowhere")],
        plugins: vec![scratch.path().join("gone")],
        ..Roots::default()
    };
    let skills = discover(&roots);
    assert_eq!(skills.len(), 1);
    assert_eq!(skills[0].name, "bin");
    let missing = Skill {
        name: "x".into(),
        description: String::new(),
        origin: "own".into(),
        path: scratch.path().join("absent.md"),
        model_invocable: true,
        user_invocable: true,
        category: None,
    };
    assert!(read_body(&missing).is_err());
}

#[test]
fn default_roots_point_at_the_workspace_and_the_home_folders() {
    let roots = default_roots(Some(Path::new("/work/project")));
    assert_eq!(roots.project.len(), 2);
    assert!(roots.project[0].ends_with(Path::new(".viv").join("skills")));
    assert!(roots.project[1].ends_with(Path::new(".claude").join("skills")));
    assert!(default_roots(None).project.is_empty());
}
