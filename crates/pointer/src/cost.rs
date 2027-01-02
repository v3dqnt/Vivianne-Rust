//! Would a mistake cost something? Local facts decide first: the control's own name, the app in front and the key.
//! What the model says a step causes (`effect`) can only add a question, never remove one.

use std::sync::OnceLock;

use regex::Regex;

use crate::step::{Action, Effect, Step};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cost {
    Pay,
    Delete,
    Run,
    Send,
    Record,
    Move,
    Agree,
    /// Nothing on this computer or in the request says what this does.
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    Windows,
    Mac,
    Linux,
}

/// What the cost depends on besides the step.
#[derive(Debug, Clone, Copy, Default)]
pub struct Context<'a> {
    /// The name of the control under the click, if the accessibility tree gave one.
    pub item: Option<&'a str>,
    /// The program in front: a bundle id on a Mac, a program name on Windows.
    pub app: Option<&'a str>,
}

// Words on buttons. A Latin word needs a boundary, so "Bookmarks" is not "Book". Scripts written without spaces match
// anywhere in the name. The patterns are Opensky's.
const PAY: &[&str] = &[
    "pay(?:ment)?",
    "buy",
    "purchase",
    "check ?out",
    "subscribe",
    "donate",
    "transfer",
    "withdraw",
    "bid",
    "book(?: (?:now|it|this|room|flight|ticket|table).*)?",
    "reserve",
    "order(?: now)?$",
    "(?:place|complete|submit|confirm) (?:your |my |the )?(?:order|booking|payment|purchase)",
    "pagar",
    "comprar",
    "payer",
    "acheter",
    "commander",
    "bezahlen",
    "kaufen",
    "kostenpflichtig",
    "paga",
    "acquista",
    "betalen",
    "kopen",
    "оплатить",
    "купить",
    "zapłać",
    "kup",
];
const DELETE: &[&str] = &[
    "delete",
    "remove",
    "erase",
    "trash",
    "discard",
    "uninstall",
    "wipe",
    "destroy",
    "don[’']?t save",
    "clear (?:all|history|data)",
    "empty (?:trash|bin|recycle bin)",
    "(?:close|deactivate) account",
    "reset (?:all|everything|settings|device|this pc)",
    "format (?:disk|drive|card)",
    "eliminar",
    "borrar",
    "supprimer",
    "effacer",
    "löschen",
    "entfernen",
    "excluir",
    "apagar",
    "elimina",
    "verwijderen",
    "удалить",
    "usuń",
];
const SEND: &[&str] = &[
    "send",
    "post",
    "publish",
    "share",
    "submit",
    "tweet",
    "invite",
    "enviar",
    "publicar",
    "compartir",
    "compartilhar",
    "envoyer",
    "publier",
    "partager",
    "senden",
    "veröffentlichen",
    "teilen",
    "invia",
    "pubblica",
    "condividi",
    "verzenden",
    "delen",
    "отправить",
    "опубликовать",
    "wyślij",
];
const MOVE: &[&str] = &["move", "rename", "new folder with selection", "replace"];
const AGREE: &[&str] = &[
    "allow",
    "authori[sz]e",
    "approve",
    "grant",
    "install",
    "sign(?: (?:now|here|document))?$",
    "deploy",
    "merge",
    "i agree",
];
const PAY_SCRIPTS: &str = "支付|付款|购买|購買|下单|下單|订购|訂購|結帳|结账|結賬|購入|注文|支払|予約する|결제|구매|주문|지불|ادفع|شراء|دفع|भुगतान|खरीद";
const DELETE_SCRIPTS: &str =
    "删除|刪除|移除|清空|卸载|解除安裝|削除|消去|ゴミ箱|삭제|제거|비우기|حذف|हटाएं|मिटाएं";
const SEND_SCRIPTS: &str = "发送|發送|傳送|发布|發佈|發布|分享|提交|送信|投稿|共有|公開|보내기|전송|게시|공유|제출|إرسال|نشر|مشاركة|भेजें|साझा";
const MOVE_SCRIPTS: &str = "移动|移動|重命名|重新命名|名前を変更|이동|이름 변경";
const AGREE_SCRIPTS: &str =
    "授权|授權|允许|允許|批准|安装|安裝|許可|承認|インストール|허용|승인|설치";

/// These look expensive but only open a page or sort a list.
const HARMLESS: &str =
    r"(?i)^(?:orders|order (?:by|history)|posts$|bookings$|payments?$|shared|move (?:up|down))";
const TERMINALS: &str = r"(?i)terminal|iterm|warp|ghostty|kitty|alacritty|wezterm|hyper|tabby|rio\b|^(?:cmd|powershell|pwsh|conhost|wsl|bash|putty|mintty|openconsole)(?:\.exe)?$|vscode|^code(?: - insiders)?(?:\.exe)?$|cursor|todesktop|windsurf|vscodium|zed|jetbrains|idea64|pycharm|webstorm";
const MESSENGERS: &str = r"(?i)mobilesms|whatsapp|telegram|signal|slack|discord|teams|messenger|wechat|xinwechat|line\b|kakao|viber|skype|zoom|lark|feishu|dingtalk";
const MAIL: &str = r"(?i)apple\.mail|outlook|thunderbird|spark|airmail|olk(?:\.exe)?$";
const FILES: &str = r"(?i)apple\.finder|^explorer(?:\.exe)?$";
const EDITING: &str = r"(?i)^(?:shift\+)?(?:tab|escape|left|right|up|down|home|end|pageup|pagedown|backspace|[a-z0-9,./=\[\]-])$";
const COMMANDS: &str = r"(?i)^(?:primary|ctrl|alt|shift)(?:\+(?:primary|ctrl|alt|shift))?\+(?:tab|left|right|up|down|home|end|pageup|pagedown|[a-z0-9,./=\[\]-])$";

/// The patterns are constants above, so they always compile.
#[allow(clippy::expect_used)]
fn regex(pattern: &str) -> Regex {
    Regex::new(pattern).expect("a fixed pattern")
}

struct Patterns {
    words: Vec<(Cost, Regex, Regex)>,
    harmless: Regex,
    terminals: Regex,
    messengers: Regex,
    mail: Regex,
    files: Regex,
    editing: Regex,
    commands: Regex,
    paste: Regex,
}

fn patterns() -> &'static Patterns {
    static CELL: OnceLock<Patterns> = OnceLock::new();
    CELL.get_or_init(|| {
        let word = |list: &[&str]| {
            regex(&format!(
                r"(?i)(?:^|[^\p{{L}}\p{{N}}])(?:{})(?:$|[^\p{{L}}\p{{N}}])",
                list.join("|")
            ))
        };
        let script = |list: &str| regex(list);
        Patterns {
            words: vec![
                (Cost::Pay, word(PAY), script(PAY_SCRIPTS)),
                (Cost::Delete, word(DELETE), script(DELETE_SCRIPTS)),
                (Cost::Send, word(SEND), script(SEND_SCRIPTS)),
                (Cost::Move, word(MOVE), script(MOVE_SCRIPTS)),
                (Cost::Agree, word(AGREE), script(AGREE_SCRIPTS)),
            ],
            harmless: regex(HARMLESS),
            terminals: regex(TERMINALS),
            messengers: regex(MESSENGERS),
            mail: regex(MAIL),
            files: regex(FILES),
            editing: regex(EDITING),
            commands: regex(COMMANDS),
            paste: regex(r"^(?:primary|ctrl)\+(?:shift\+)?v$"),
        }
    })
}

/// The kind of cost a button's name suggests.
#[must_use]
pub fn named(name: &str) -> Option<Cost> {
    let p = patterns();
    if name.is_empty() || p.harmless.is_match(name) {
        return None;
    }
    p.words
        .iter()
        .find(|(_, latin, script)| latin.is_match(name) || script.is_match(name))
        .map(|(kind, _, _)| *kind)
}

/// Return and Space press whatever is focused, so they need to know where.
fn submits(step: &Step, app: Option<&str>) -> Option<Cost> {
    let p = patterns();
    let Some(app) = app else {
        return Some(Cost::Unknown);
    };
    if p.terminals.is_match(app) {
        Some(Cost::Run)
    } else if p.messengers.is_match(app) {
        Some(Cost::Send)
    } else if step.effect == Some(Effect::None) {
        None
    } else {
        Some(Cost::Unknown)
    }
}

fn key(step: &Step, app: Option<&str>, platform: Platform) -> Option<Cost> {
    let p = patterns();
    let chord = step.text.as_deref().unwrap_or_default().to_lowercase();
    if chord == "enter" || chord == "space" {
        return submits(step, app);
    }
    if chord == "shift+enter" {
        return None;
    }
    if chord.ends_with("+enter") {
        return Some(Cost::Send);
    }
    if chord == "delete"
        || chord == "backspace"
        || chord.ends_with("+delete")
        || chord.ends_with("+backspace")
    {
        if chord == "backspace" {
            return None;
        }
        if chord == "delete"
            && (platform == Platform::Mac || app.is_some_and(|a| !p.files.is_match(a)))
        {
            return None;
        }
        return Some(Cost::Delete);
    }
    if app.is_some_and(|a| p.mail.is_match(a)) && chord == "primary+shift+d" {
        return Some(Cost::Send);
    }
    if chord == "primary+alt+v" {
        return Some(Cost::Move);
    }
    // A pasted line break runs the command in front of it.
    if app.is_none_or(|a| p.terminals.is_match(a)) && p.paste.is_match(&chord) {
        return Some(if app.is_some() {
            Cost::Run
        } else {
            Cost::Unknown
        });
    }
    if p.editing.is_match(&chord) || p.commands.is_match(&chord) {
        None
    } else {
        Some(Cost::Unknown)
    }
}

fn declared(effect: Option<Effect>) -> Option<Cost> {
    match effect? {
        Effect::None => None,
        Effect::Pay => Some(Cost::Pay),
        Effect::Delete => Some(Cost::Delete),
        Effect::Run => Some(Cost::Run),
        Effect::Send => Some(Cost::Send),
        Effect::Move => Some(Cost::Move),
        Effect::Agree => Some(Cost::Agree),
    }
}

/// The dearest reading is the one asked about.
const ORDER: [Cost; 7] = [
    Cost::Pay,
    Cost::Delete,
    Cost::Run,
    Cost::Send,
    Cost::Record,
    Cost::Move,
    Cost::Agree,
];

/// Why this step could cost something, or `None` if it couldn't.
#[must_use]
pub fn cost(step: &Step, context: Context<'_>, platform: Platform) -> Option<Cost> {
    let mut found: Vec<Cost> = Vec::new();
    if step.action == Action::Record {
        found.push(Cost::Record);
    }
    found.extend(declared(step.effect));
    let item = context.item.filter(|name| !name.is_empty());
    match step.action {
        Action::Click | Action::DoubleClick => match item.and_then(named) {
            Some(kind) => found.push(kind),
            None if item.is_none() && step.effect != Some(Effect::None) => {
                found.push(Cost::Unknown);
            }
            None => {}
        },
        Action::Press => found.extend(key(step, context.app, platform)),
        Action::Type
            if step
                .text
                .as_deref()
                .is_some_and(|t| t.contains(['\r', '\n'])) =>
        {
            found.extend(submits(step, context.app));
        }
        _ => {}
    }
    ORDER
        .into_iter()
        .find(|kind| found.contains(kind))
        .or_else(|| found.contains(&Cost::Unknown).then_some(Cost::Unknown))
}

/// Money, deletion, terminal commands and anything nobody can name need the person's own hand, not a model's say-so.
#[must_use]
pub fn needs_hand(step: &Step, cost: Option<Cost>, item: Option<&str>) -> bool {
    let clicks = matches!(
        step.action,
        Action::Click | Action::DoubleClick | Action::RightClick
    );
    matches!(
        cost,
        Some(Cost::Pay | Cost::Delete | Cost::Run | Cost::Unknown)
    ) || (clicks && item.is_none_or(str::is_empty))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn step(action: Action, effect: Effect, text: Option<&str>) -> Step {
        Step {
            action,
            effect: Some(effect),
            x: None,
            y: None,
            w: None,
            h: None,
            text: text.map(str::to_owned),
            dy: None,
            seconds: None,
        }
    }

    fn click(effect: Effect) -> Step {
        step(Action::Click, effect, None)
    }

    fn press(chord: &str) -> Step {
        step(Action::Press, Effect::None, Some(chord))
    }

    fn ctx<'a>(item: Option<&'a str>, app: Option<&'a str>) -> Context<'a> {
        Context { item, app }
    }

    const W: Platform = Platform::Windows;

    #[test]
    fn a_buttons_name_says_what_it_costs() {
        for (name, want) in [
            ("Pay now", Cost::Pay),
            ("Buy", Cost::Pay),
            ("Book now", Cost::Pay),
            ("Place your order", Cost::Pay),
            ("支付", Cost::Pay),
            ("Delete file", Cost::Delete),
            ("Don't save", Cost::Delete),
            ("Empty recycle bin", Cost::Delete),
            ("Send", Cost::Send),
            ("Publish", Cost::Send),
            ("Rename", Cost::Move),
            ("Allow", Cost::Agree),
            ("Install", Cost::Agree),
        ] {
            assert_eq!(named(name), Some(want), "{name}");
        }
    }

    #[test]
    fn names_that_only_look_expensive_are_not() {
        for name in [
            "Bookmarks",
            "Orders",
            "Order history",
            "Posts",
            "Payments",
            "Shared",
            "Move up",
            "Cancel",
            "",
            "Sender info",
        ] {
            assert_eq!(named(name), None, "{name}");
        }
    }

    #[test]
    fn the_dearest_reading_wins_and_what_the_model_says_only_adds() {
        assert_eq!(
            cost(&click(Effect::Send), ctx(Some("Delete"), None), W),
            Some(Cost::Delete)
        );
        assert_eq!(
            cost(&click(Effect::Pay), ctx(Some("OK"), None), W),
            Some(Cost::Pay)
        );
        assert_eq!(
            cost(&click(Effect::None), ctx(Some("Pay"), None), W),
            Some(Cost::Pay),
            "saying none removes nothing"
        );
        assert_eq!(cost(&click(Effect::None), ctx(Some("OK"), None), W), None);
    }

    #[test]
    fn a_click_nobody_can_name_is_unknown_unless_it_claims_to_be_harmless() {
        assert_eq!(
            cost(&click(Effect::Send), ctx(None, None), W),
            Some(Cost::Send)
        );
        assert_eq!(cost(&click(Effect::None), ctx(None, None), W), None);
        let mut unstated = click(Effect::None);
        unstated.effect = None;
        assert_eq!(cost(&unstated, ctx(None, None), W), Some(Cost::Unknown));
    }

    #[test]
    fn recording_always_costs() {
        assert_eq!(
            cost(
                &step(Action::Record, Effect::None, None),
                ctx(None, None),
                W
            ),
            Some(Cost::Record)
        );
    }

    #[test]
    fn enter_and_space_depend_on_where_they_land() {
        assert_eq!(
            cost(&press("enter"), ctx(None, Some("WindowsTerminal.exe")), W),
            Some(Cost::Run)
        );
        assert_eq!(
            cost(&press("enter"), ctx(None, Some("cmd.exe")), W),
            Some(Cost::Run)
        );
        assert_eq!(
            cost(&press("enter"), ctx(None, Some("Slack.exe")), W),
            Some(Cost::Send)
        );
        assert_eq!(
            cost(&press("space"), ctx(None, None), W),
            Some(Cost::Unknown)
        );
        assert_eq!(
            cost(&press("enter"), ctx(None, Some("notepad.exe")), W),
            None
        );
        assert_eq!(
            cost(&press("shift+enter"), ctx(None, Some("Slack.exe")), W),
            None
        );
        assert_eq!(
            cost(&press("ctrl+enter"), ctx(None, Some("notepad.exe")), W),
            Some(Cost::Send)
        );
    }

    #[test]
    fn delete_keys_and_pasting_into_a_terminal() {
        assert_eq!(cost(&press("backspace"), ctx(None, None), W), None);
        assert_eq!(
            cost(&press("delete"), ctx(None, Some("notepad.exe")), W),
            None
        );
        assert_eq!(
            cost(&press("delete"), ctx(None, Some("explorer.exe")), W),
            Some(Cost::Delete)
        );
        assert_eq!(
            cost(&press("shift+delete"), ctx(None, Some("notepad.exe")), W),
            Some(Cost::Delete)
        );
        assert_eq!(
            cost(&press("ctrl+v"), ctx(None, Some("powershell.exe")), W),
            Some(Cost::Run)
        );
        assert_eq!(
            cost(&press("ctrl+v"), ctx(None, Some("notepad.exe")), W),
            None
        );
    }

    #[test]
    fn ordinary_keys_are_free_and_odd_chords_are_unknown() {
        for chord in [
            "a",
            "tab",
            "left",
            "ctrl+c",
            "ctrl+shift+t",
            "alt+tab",
            "shift+home",
        ] {
            assert_eq!(
                cost(&press(chord), ctx(None, Some("notepad.exe")), W),
                None,
                "{chord}"
            );
        }
        assert_eq!(
            cost(&press("meta+r"), ctx(None, Some("notepad.exe")), W),
            Some(Cost::Unknown)
        );
        assert_eq!(
            cost(&press("escape"), ctx(None, Some("notepad.exe")), W),
            None
        );
    }

    #[test]
    fn typing_a_line_break_presses_enter() {
        let typed = step(Action::Type, Effect::None, Some("ls -la\n"));
        assert_eq!(
            cost(&typed, ctx(None, Some("WindowsTerminal.exe")), W),
            Some(Cost::Run)
        );
        assert_eq!(
            cost(&typed, ctx(None, Some("Discord.exe")), W),
            Some(Cost::Send)
        );
        assert_eq!(cost(&typed, ctx(None, None), W), Some(Cost::Unknown));
        assert_eq!(
            cost(
                &step(Action::Type, Effect::None, Some("hello")),
                ctx(None, None),
                W
            ),
            None
        );
    }

    #[test]
    fn money_deletion_commands_and_unnamed_clicks_need_a_hand() {
        let c = click(Effect::None);
        for kind in [Cost::Pay, Cost::Delete, Cost::Run, Cost::Unknown] {
            assert!(needs_hand(&c, Some(kind), Some("x")), "{kind:?}");
        }
        for kind in [Cost::Send, Cost::Move, Cost::Agree, Cost::Record] {
            assert!(!needs_hand(&c, Some(kind), Some("x")), "{kind:?}");
        }
        assert!(
            needs_hand(&c, None, None),
            "a click on something with no name"
        );
        assert!(!needs_hand(&c, None, Some("OK")));
        assert!(!needs_hand(&press("a"), None, None));
    }
}
