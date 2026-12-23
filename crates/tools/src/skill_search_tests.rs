use std::path::PathBuf;

use super::*;

fn skill(name: &str, description: &str) -> Skill {
    Skill {
        name: name.into(),
        description: description.into(),
        origin: "own".into(),
        path: PathBuf::from(name),
        model_invocable: true,
        user_invocable: true,
        category: None,
    }
}

fn library() -> Vec<Skill> {
    vec![
        skill(
            "playwright-skill",
            "Browser automation and end to end testing with Playwright",
        ),
        skill(
            "tdd",
            "Test-driven development: write the failing test first",
        ),
        skill(
            "color-system",
            "Build accessible color palettes and tonal scales",
        ),
        skill("find-bugs", "Hunt for bugs and vulnerabilities in a diff"),
        skill(
            "seo-audit",
            "Audit a website for search engine optimization",
        ),
        skill("docker-expert", "Containers, images and docker compose"),
        skill("slack-automation", "Automate Slack channels and messages"),
    ]
}

fn best(query: &str) -> Option<String> {
    let skills = library();
    search(&skills, query, 3)
        .first()
        .map(|hit| hit.skill.name.clone())
}

#[test]
fn a_plain_request_finds_the_skill_that_is_about_it() {
    assert_eq!(best("write tests first").as_deref(), Some("tdd"));
    assert_eq!(
        best("I need a colour palette").as_deref(),
        Some("color-system")
    );
    assert_eq!(
        best("check my website for search ranking").as_deref(),
        Some("seo-audit")
    );
    assert_eq!(best("browser testing").as_deref(), Some("playwright-skill"));
}

#[test]
fn an_exact_name_wins_and_a_misheard_one_still_finds_it() {
    assert_eq!(best("docker-expert").as_deref(), Some("docker-expert"));
    assert_eq!(best("dockr expert").as_deref(), Some("docker-expert"));
    assert_eq!(best("playwrigt").as_deref(), Some("playwright-skill"));
}

#[test]
fn a_query_of_filler_or_nothing_matches_nothing() {
    assert!(search(&library(), "", 5).is_empty());
    assert!(search(&library(), "please can you use a skill", 5).is_empty());
    assert!(search(&library(), "zzzz qqqq", 5).is_empty());
}

#[test]
fn forms_of_a_word_meet_and_a_rare_word_outweighs_a_common_one() {
    assert_eq!(stem("testing"), "test");
    assert_eq!(stem("tests"), "test");
    assert_eq!(stem("vulnerabilities"), "vulnerability");
    assert_eq!(stem("class"), "class");
    let skills = vec![
        skill("alpha", "build a thing for the web"),
        skill("beta", "build a thing for kubernetes"),
        skill("gamma", "build a thing for the cloud"),
    ];
    let hits = search(&skills, "build kubernetes", 3);
    assert_eq!(hits[0].skill.name, "beta");
}

#[test]
fn within_one_allows_one_slip_and_no_more() {
    assert!(within_one("docker", "dockr"));
    assert!(!within_one("docker", "dokcer"));
    assert!(within_one("docker", "docker"));
    assert!(!within_one("docker", "dock"));
}

#[test]
fn categories_come_from_the_author_or_the_words() {
    let skills = library();
    let named = |name: &str| category_of(skills.iter().find(|s| s.name == name).unwrap());
    assert_eq!(named("tdd"), "Testing & QA");
    assert_eq!(named("slack-automation"), "Integrations");
    assert_eq!(named("seo-audit"), "Marketing & SEO");
    assert_eq!(named("docker-expert"), "DevOps & Cloud");
    let mut own = skill("x", "test things");
    own.category = Some("Mine".into());
    assert_eq!(category_of(&own), "Mine");
    assert_eq!(category_of(&skill("zzz", "qqq")), "Other");
    assert_eq!(category_names().last(), Some(&"Other"));
}
