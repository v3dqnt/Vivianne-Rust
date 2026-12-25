use crate::*;

const DAY: u64 = 86_400;
const START: u64 = 20_788 * DAY; // 2026-12-01
const NOW: u64 = START + 5 * DAY + 100;

fn paise(n: u64) -> Money {
    Money::from_paise(n).expect("fits")
}

fn table() -> PriceTable {
    let cheap = Price {
        input: 100,
        cached_input: 10,
        output: 400,
    };
    let dear = Price {
        input: 1000,
        cached_input: 100,
        output: 4000,
    };
    PriceTable::new(vec![
        PriceVersion {
            model: "small".into(),
            effective_from: 0,
            tier: Tier::Economy,
            price: cheap,
        },
        PriceVersion {
            model: "big".into(),
            effective_from: 0,
            tier: Tier::Premium,
            price: dear,
        },
        PriceVersion {
            model: "big".into(),
            effective_from: NOW + 50,
            tier: Tier::Premium,
            price: Price {
                output: 8000,
                ..dear
            },
        },
    ])
}

fn ent() -> Entitlement {
    Entitlement {
        period: Period::utc_month(NOW),
        allowance: paise(1000),
        premium_allowance: paise(500),
        daily_cap: paise(1000),
        per_request_max: paise(600),
        max_open: 3,
    }
}

fn ledger() -> Ledger {
    Ledger::new(
        table(),
        Global {
            kill_switch: false,
            daily_ceiling: paise(100_000),
        },
        600,
    )
}

// 1000 input + 1000 output tokens at "small" reserves 1000*100 + 1000*400 micro-paise = 0.5 paise ... scaled up here.
fn ask(id: &str, model: &str, input: u64, out: u64) -> ReserveRequest {
    ReserveRequest {
        request_id: id.into(),
        user: "u1".into(),
        model: model.into(),
        input_tokens: input,
        max_output_tokens: out,
    }
}

#[test]
fn a_cost_is_tokens_times_the_price_per_million_with_nothing_rounded() {
    let price = Price {
        input: 1300,
        cached_input: 650,
        output: 5200,
    };
    // A million tokens at 1300 paise per million is 1300 paise.
    let cost = price.cost(&Usage {
        input: 1_000_000,
        cached_input: 0,
        output: 0,
    });
    assert_eq!(cost, Money::from_paise(1300));
    let mixed = price.cost(&Usage {
        input: 1,
        cached_input: 2,
        output: 3,
    });
    assert_eq!(mixed, Some(Money(1300 + 2 * 650 + 3 * 5200)));
    assert_eq!(Money(1).paise_ceil(), 1);
    assert_eq!(Money(0).paise_ceil(), 0);
}

#[test]
fn an_absurd_token_count_is_refused_not_wrapped() {
    let price = Price {
        input: 1300,
        cached_input: 0,
        output: 0,
    };
    assert_eq!(
        price.cost(&Usage {
            input: u64::MAX,
            cached_input: 0,
            output: 0
        }),
        None
    );
    let mut l = ledger();
    assert_eq!(
        l.reserve(&ent(), &ask("a", "small", u64::MAX, 1), NOW),
        Err(Refused::Overflow)
    );
}

#[test]
fn a_model_with_no_price_may_not_be_called() {
    assert_eq!(
        ledger().reserve(&ent(), &ask("a", "secret", 10, 10), NOW),
        Err(Refused::UnknownModel)
    );
}

#[test]
fn settling_charges_what_was_used_and_gives_back_the_rest() {
    let mut l = ledger();
    let held = l
        .reserve(&ent(), &ask("a", "small", 10_000, 10_000), NOW)
        .expect("held");
    assert_eq!(l.used("u1", &ent().period), held.amount);
    let event = l
        .settle(
            "a",
            Usage {
                input: 10_000,
                cached_input: 0,
                output: 100,
            },
            NOW + 5,
        )
        .expect("settled");
    assert_eq!(event.cost, Money(10_000 * 100 + 100 * 400));
    assert_eq!(l.used("u1", &ent().period), event.cost);
    assert_eq!(event.overrun, Money::ZERO);
    assert_eq!(l.open_for("u1", &ent().period), 0);
}

#[test]
fn the_same_request_id_is_one_hold_and_one_charge() {
    let mut l = ledger();
    let first = l
        .reserve(&ent(), &ask("a", "small", 1000, 1000), NOW)
        .expect("held");
    let again = l
        .reserve(&ent(), &ask("a", "small", 1000, 1000), NOW + 1)
        .expect("same hold");
    assert_eq!(first, again);
    assert_eq!(l.open_for("u1", &ent().period), 1);
    let one = l
        .settle(
            "a",
            Usage {
                input: 5,
                cached_input: 0,
                output: 5,
            },
            NOW + 2,
        )
        .expect("settled");
    let two = l
        .settle(
            "a",
            Usage {
                input: 9_999,
                cached_input: 0,
                output: 9_999,
            },
            NOW + 3,
        )
        .expect("same event");
    assert_eq!(one, two);
    assert_eq!(l.events().len(), 1);
    assert_eq!(
        l.reserve(&ent(), &ask("a", "small", 1, 1), NOW + 4),
        Err(Refused::AlreadyDone)
    );
}

#[test]
fn parallel_calls_cannot_spend_the_same_balance_twice() {
    let mut l = ledger();
    // Each hold is 400 paise (1_000_000 tokens in at 100 per million is 100 paise; 1_000_000 out at 400 is 400).
    let big = |id| ask(id, "small", 0, 1_000_000);
    assert!(l.reserve(&ent(), &big("a"), NOW).is_ok());
    assert!(l.reserve(&ent(), &big("b"), NOW).is_ok());
    assert_eq!(l.reserve(&ent(), &big("c"), NOW), Err(Refused::Allowance));
    l.settle("a", Usage::default(), NOW + 1)
        .expect("settled for nothing");
    assert!(l.reserve(&ent(), &big("c"), NOW + 2).is_ok());
}

#[test]
fn a_refusal_changes_nothing() {
    let mut l = ledger();
    let before = l.used("u1", &ent().period);
    assert!(
        l.reserve(&ent(), &ask("a", "small", 0, 10_000_000), NOW)
            .is_err()
    );
    assert_eq!(l.used("u1", &ent().period), before);
    assert_eq!(l.open_for("u1", &ent().period), 0);
    assert!(l.events().is_empty());
    // And the same id is still free to try again.
    assert!(l.reserve(&ent(), &ask("a", "small", 10, 10), NOW).is_ok());
}

#[test]
fn one_call_may_not_exceed_the_per_request_cap() {
    let mut l = ledger();
    // 2_000_000 output tokens at 400 per million is 800 paise, over the 600 cap.
    assert_eq!(
        l.reserve(&ent(), &ask("a", "small", 0, 2_000_000), NOW),
        Err(Refused::PerRequestCap)
    );
}

#[test]
fn premium_models_draw_on_their_own_smaller_allowance() {
    let mut l = ledger();
    // "big": 100_000 output tokens at 4000 per million is 400 paise, within the 500 premium allowance.
    assert!(l.reserve(&ent(), &ask("a", "big", 0, 100_000), NOW).is_ok());
    assert_eq!(
        l.reserve(&ent(), &ask("b", "big", 0, 100_000), NOW),
        Err(Refused::PremiumAllowance)
    );
    // The economy model still has the rest of the monthly allowance.
    assert!(
        l.reserve(&ent(), &ask("c", "small", 0, 1_000_000), NOW)
            .is_ok()
    );
    let none = Entitlement {
        premium_allowance: Money::ZERO,
        ..ent()
    };
    assert_eq!(
        l.reserve(&none, &ask("d", "big", 1, 1), NOW),
        Err(Refused::NotInPlan)
    );
}

#[test]
fn the_daily_cap_resets_the_next_utc_day() {
    let mut l = ledger();
    let capped = Entitlement {
        daily_cap: paise(400),
        ..ent()
    };
    assert!(
        l.reserve(&capped, &ask("a", "small", 0, 1_000_000), NOW)
            .is_ok()
    );
    l.settle(
        "a",
        Usage {
            input: 0,
            cached_input: 0,
            output: 1_000_000,
        },
        NOW + 1,
    )
    .expect("settled");
    assert_eq!(
        l.reserve(&capped, &ask("b", "small", 0, 1_000_000), NOW + 2),
        Err(Refused::DailyCap)
    );
    assert!(
        l.reserve(&capped, &ask("b", "small", 0, 1_000_000), NOW + DAY)
            .is_ok()
    );
}

#[test]
fn the_kill_switch_and_the_global_ceiling_stop_everyone() {
    let mut l = ledger();
    l.set_global(Global {
        kill_switch: true,
        daily_ceiling: paise(100_000),
    });
    assert_eq!(
        l.reserve(&ent(), &ask("a", "small", 1, 1), NOW),
        Err(Refused::KillSwitch)
    );
    l.set_global(Global {
        kill_switch: false,
        daily_ceiling: paise(300),
    });
    assert_eq!(
        l.reserve(&ent(), &ask("a", "small", 0, 1_000_000), NOW),
        Err(Refused::GlobalCeiling)
    );
    assert!(
        l.reserve(&ent(), &ask("a", "small", 0, 500_000), NOW)
            .is_ok()
    );
}

#[test]
fn only_so_many_calls_may_run_at_once() {
    let mut l = ledger();
    for id in ["a", "b", "c"] {
        assert!(l.reserve(&ent(), &ask(id, "small", 1, 1), NOW).is_ok());
    }
    assert_eq!(
        l.reserve(&ent(), &ask("d", "small", 1, 1), NOW),
        Err(Refused::Concurrency)
    );
}

#[test]
fn a_period_that_is_over_cannot_be_spent_in() {
    let mut l = ledger();
    let stale = Entitlement {
        period: Period {
            start: START - 40 * DAY,
            end: START - 10 * DAY,
        },
        ..ent()
    };
    assert_eq!(
        l.reserve(&stale, &ask("a", "small", 1, 1), NOW),
        Err(Refused::PeriodEnded)
    );
}

#[test]
fn a_hold_that_reached_the_provider_is_paid_for_when_it_expires_and_one_that_did_not_is_free() {
    let mut l = ledger();
    let paid = l
        .reserve(&ent(), &ask("a", "small", 1000, 1000), NOW)
        .expect("held");
    l.reserve(&ent(), &ask("b", "small", 1000, 1000), NOW)
        .expect("held");
    l.start("a").expect("started");
    assert!(l.expire(NOW + 599).is_empty());
    let closed = l.expire(NOW + 600);
    assert_eq!(closed.len(), 2);
    let a = closed.iter().find(|e| e.request_id == "a").expect("a");
    let b = closed.iter().find(|e| e.request_id == "b").expect("b");
    assert_eq!((a.kind, a.cost), (Kind::Expired, paid.amount));
    assert_eq!((b.kind, b.cost), (Kind::Released, Money::ZERO));
    assert_eq!(l.used("u1", &ent().period), paid.amount);
}

#[test]
fn a_call_that_has_started_cannot_be_released_for_free() {
    let mut l = ledger();
    l.reserve(&ent(), &ask("a", "small", 1, 1), NOW)
        .expect("held");
    l.start("a").expect("started");
    assert_eq!(l.release("a", NOW + 1), Err(Unknown::Started));
    l.reserve(&ent(), &ask("b", "small", 1, 1), NOW)
        .expect("held");
    assert_eq!(l.release("b", NOW + 1).expect("free").cost, Money::ZERO);
}

#[test]
fn a_price_change_during_a_call_does_not_reprice_it() {
    let mut l = ledger();
    // The dearer "big" price begins at NOW + 50; this call was held before it.
    l.reserve(&ent(), &ask("a", "big", 0, 1000), NOW)
        .expect("held");
    let event = l
        .settle(
            "a",
            Usage {
                input: 0,
                cached_input: 0,
                output: 1000,
            },
            NOW + 100,
        )
        .expect("settled");
    assert_eq!(event.cost, Money(1000 * 4000));
    // A call held after the change pays the new price.
    l.reserve(&ent(), &ask("b", "big", 0, 1000), NOW + 60)
        .expect("held");
    let later = l
        .settle(
            "b",
            Usage {
                input: 0,
                cached_input: 0,
                output: 1000,
            },
            NOW + 61,
        )
        .expect("settled");
    assert_eq!(later.cost, Money(1000 * 8000));
}

#[test]
fn a_provider_that_runs_past_its_cap_is_recorded_as_an_overrun() {
    let mut l = ledger();
    let held = l
        .reserve(&ent(), &ask("a", "small", 0, 1000), NOW)
        .expect("held");
    let event = l
        .settle(
            "a",
            Usage {
                input: 0,
                cached_input: 0,
                output: 2000,
            },
            NOW + 1,
        )
        .expect("settled");
    assert_eq!(event.cost, Money(2000 * 400));
    assert_eq!(event.overrun, event.cost.saturating_sub(held.amount));
    assert!(event.overrun > Money::ZERO);
}

#[test]
fn two_people_and_two_periods_never_share_a_balance() {
    let mut l = ledger();
    l.reserve(&ent(), &ask("a", "small", 1000, 1000), NOW)
        .expect("held");
    let other = ReserveRequest {
        user: "u2".into(),
        ..ask("b", "small", 1000, 1000)
    };
    l.reserve(&ent(), &other, NOW).expect("held");
    assert_eq!(l.open_for("u1", &ent().period), 1);
    assert_eq!(l.open_for("u2", &ent().period), 1);
    let next = Period::utc_month(START + 40 * DAY);
    assert_eq!(l.used("u1", &next), Money::ZERO);
}

#[test]
fn an_event_round_trips_through_json() {
    let mut l = ledger();
    l.reserve(&ent(), &ask("a", "small", 1, 1), NOW)
        .expect("held");
    let event = l
        .settle(
            "a",
            Usage {
                input: 1,
                cached_input: 0,
                output: 1,
            },
            NOW,
        )
        .expect("settled");
    let back: Event =
        serde_json::from_str(&serde_json::to_string(&event).expect("writes")).expect("reads");
    assert_eq!(back, event);
}
