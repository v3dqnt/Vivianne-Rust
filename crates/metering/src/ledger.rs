//! The budget rules, as a state machine over plain data: reserve before a call, settle after it, never overspend.
//! The server's SQL must behave the same way (one statement per reserve, so two parallel calls cannot both see the
//! same balance); this is the reference those rules are tested against. No clock, no storage: the caller passes `now`.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::money::Money;
use crate::period::{Period, day_of};
use crate::price::{Price, PriceTable, Tier, Usage};

/// What a person's plan allows in one billing period. The numbers come from the plan table, never from here.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entitlement {
    pub period: Period,
    pub allowance: Money,
    /// The part of `allowance` premium models may use; zero means none.
    pub premium_allowance: Money,
    pub daily_cap: Money,
    pub per_request_max: Money,
    /// Calls in flight at once.
    pub max_open: u32,
}

/// Limits for everyone together.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Global {
    /// Stops all new calls; calls already started settle normally.
    pub kill_switch: bool,
    pub daily_ceiling: Money,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReserveRequest {
    /// The idempotency key: a retry with the same id is the same call, never a second charge.
    pub request_id: String,
    pub user: String,
    pub model: String,
    pub input_tokens: u64,
    pub max_output_tokens: u64,
}

/// Money held for a call that has not finished. Priced when it was made, so a price change mid-call is not charged.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reservation {
    pub request_id: String,
    pub user: String,
    pub model: String,
    pub tier: Tier,
    pub price: Price,
    pub price_from: u64,
    pub amount: Money,
    pub period_start: u64,
    pub day: u64,
    /// The provider has been called, so cost may have been incurred even if no usage ever comes back.
    pub started: bool,
    pub expires_at: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Refused {
    #[error("new calls are switched off")]
    KillSwitch,
    #[error("the billing period is not in force")]
    PeriodEnded,
    #[error("that model is not available")]
    UnknownModel,
    #[error("the plan has no premium models")]
    NotInPlan,
    #[error("a call this large is not allowed")]
    PerRequestCap,
    #[error("too many calls at once")]
    Concurrency,
    #[error("the monthly allowance cannot cover it")]
    Allowance,
    #[error("the premium allowance cannot cover it")]
    PremiumAllowance,
    #[error("the daily limit is reached")]
    DailyCap,
    #[error("the service's daily spend limit is reached")]
    GlobalCeiling,
    #[error("the amount does not fit")]
    Overflow,
    #[error("that request already finished")]
    AlreadyDone,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Unknown {
    #[error("no such open request")]
    Request,
    #[error("the provider was already called; settle or let it expire")]
    Started,
    #[error("the amount does not fit")]
    Overflow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    /// Charged for the usage the provider reported.
    Settled,
    /// Never reached the provider: charged nothing.
    Released,
    /// Reached the provider, no usage came back in time: charged the reserved amount.
    Expired,
}

/// One line of the append-only record. Nothing here is ever changed afterwards.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Event {
    pub request_id: String,
    pub user: String,
    pub model: String,
    pub tier: Tier,
    pub kind: Kind,
    pub usage: Usage,
    pub reserved: Money,
    pub cost: Money,
    /// What the call cost beyond what was reserved (a provider ran past its output cap). Already in `cost`.
    pub overrun: Money,
    pub price_from: u64,
    pub at: u64,
}

#[derive(Debug, Clone, Default)]
struct Account {
    spent: Money,
    reserved: Money,
    premium_spent: Money,
    premium_reserved: Money,
    day: u64,
    day_used: Money,
    open: u32,
}

impl Account {
    fn used(&self) -> Money {
        self.spent.saturating_add(self.reserved)
    }

    fn premium_used(&self) -> Money {
        self.premium_spent.saturating_add(self.premium_reserved)
    }

    fn day_used_on(&self, day: u64) -> Money {
        if self.day == day {
            self.day_used
        } else {
            Money::ZERO
        }
    }
}

#[derive(Debug)]
pub struct Ledger {
    prices: PriceTable,
    global: Global,
    ttl_secs: u64,
    accounts: HashMap<(String, u64), Account>,
    open: HashMap<String, Reservation>,
    done: HashMap<String, usize>,
    events: Vec<Event>,
    global_day: u64,
    global_used: Money,
}

impl Ledger {
    /// `ttl_secs` is how long a reservation may stay open before [`Ledger::expire`] settles it.
    #[must_use]
    pub fn new(prices: PriceTable, global: Global, ttl_secs: u64) -> Ledger {
        Ledger {
            prices,
            global,
            ttl_secs,
            accounts: HashMap::new(),
            open: HashMap::new(),
            done: HashMap::new(),
            events: Vec::new(),
            global_day: 0,
            global_used: Money::ZERO,
        }
    }

    pub fn set_global(&mut self, global: Global) {
        self.global = global;
    }

    /// Hold the most this call can cost. Refusing changes nothing; asking again with the same id returns the same hold.
    pub fn reserve(
        &mut self,
        ent: &Entitlement,
        req: &ReserveRequest,
        now: u64,
    ) -> Result<Reservation, Refused> {
        if let Some(held) = self.open.get(&req.request_id) {
            return Ok(held.clone());
        }
        if self.done.contains_key(&req.request_id) {
            return Err(Refused::AlreadyDone);
        }
        if self.global.kill_switch {
            return Err(Refused::KillSwitch);
        }
        if !ent.period.contains(now) {
            return Err(Refused::PeriodEnded);
        }
        let version = self
            .prices
            .at(&req.model, now)
            .ok_or(Refused::UnknownModel)?;
        let amount = version
            .price
            .ceiling(req.input_tokens, req.max_output_tokens)
            .ok_or(Refused::Overflow)?;
        let premium = version.tier == Tier::Premium;
        if premium && ent.premium_allowance == Money::ZERO {
            return Err(Refused::NotInPlan);
        }
        if amount > ent.per_request_max {
            return Err(Refused::PerRequestCap);
        }
        let day = day_of(now);
        let key = (req.user.clone(), ent.period.start);
        let account = self.accounts.get(&key).cloned().unwrap_or_default();
        if account.open >= ent.max_open {
            return Err(Refused::Concurrency);
        }
        if account.used().saturating_add(amount) > ent.allowance {
            return Err(Refused::Allowance);
        }
        if premium && account.premium_used().saturating_add(amount) > ent.premium_allowance {
            return Err(Refused::PremiumAllowance);
        }
        if account.day_used_on(day).saturating_add(amount) > ent.daily_cap {
            return Err(Refused::DailyCap);
        }
        let global_so_far = if self.global_day == day {
            self.global_used
        } else {
            Money::ZERO
        };
        if global_so_far.saturating_add(amount) > self.global.daily_ceiling {
            return Err(Refused::GlobalCeiling);
        }

        let held = Reservation {
            request_id: req.request_id.clone(),
            user: req.user.clone(),
            model: req.model.clone(),
            tier: version.tier,
            price: version.price,
            price_from: version.effective_from,
            amount,
            period_start: ent.period.start,
            day,
            started: false,
            expires_at: now.saturating_add(self.ttl_secs),
        };
        let account = self.accounts.entry(key).or_default();
        account.reserved = account.reserved.saturating_add(amount);
        if premium {
            account.premium_reserved = account.premium_reserved.saturating_add(amount);
        }
        if account.day != day {
            account.day = day;
            account.day_used = Money::ZERO;
        }
        account.day_used = account.day_used.saturating_add(amount);
        account.open += 1;
        if self.global_day != day {
            self.global_day = day;
            self.global_used = Money::ZERO;
        }
        self.global_used = self.global_used.saturating_add(amount);
        self.open.insert(held.request_id.clone(), held.clone());
        Ok(held)
    }

    /// The provider is about to be called: from here a crash is paid for, not forgiven.
    pub fn start(&mut self, request_id: &str) -> Result<(), Unknown> {
        self.open
            .get_mut(request_id)
            .map(|r| r.started = true)
            .ok_or(Unknown::Request)
    }

    /// Give the hold back: the call never reached the provider.
    pub fn release(&mut self, request_id: &str, now: u64) -> Result<Event, Unknown> {
        let Some(held) = self.open.get(request_id) else {
            return self.finished(request_id).ok_or(Unknown::Request);
        };
        if held.started {
            return Err(Unknown::Started);
        }
        let held = self.open.remove(request_id).ok_or(Unknown::Request)?;
        Ok(self.close(held, Kind::Released, Usage::default(), Money::ZERO, now))
    }

    /// Charge what the provider reported, at the price held when the call was reserved. Settling again returns the
    /// first result and changes nothing.
    pub fn settle(&mut self, request_id: &str, usage: Usage, now: u64) -> Result<Event, Unknown> {
        let Some(held) = self.open.get(request_id) else {
            return self.finished(request_id).ok_or(Unknown::Request);
        };
        let cost = held.price.cost(&usage).ok_or(Unknown::Overflow)?;
        let held = self.open.remove(request_id).ok_or(Unknown::Request)?;
        Ok(self.close(held, Kind::Settled, usage, cost, now))
    }

    /// Close every hold past its time. One that reached the provider is charged in full (cost may have been
    /// incurred); one that did not is free.
    pub fn expire(&mut self, now: u64) -> Vec<Event> {
        let mut late: Vec<String> = self
            .open
            .values()
            .filter(|r| r.expires_at <= now)
            .map(|r| r.request_id.clone())
            .collect();
        late.sort();
        let mut closed = Vec::new();
        for id in late {
            let Some(held) = self.open.remove(&id) else {
                continue;
            };
            let (kind, cost) = if held.started {
                (Kind::Expired, held.amount)
            } else {
                (Kind::Released, Money::ZERO)
            };
            closed.push(self.close(held, kind, Usage::default(), cost, now));
        }
        closed
    }

    /// Money spent and held this period: what the meter subtracts from the allowance.
    #[must_use]
    pub fn used(&self, user: &str, period: &Period) -> Money {
        self.accounts
            .get(&(user.to_owned(), period.start))
            .map_or(Money::ZERO, Account::used)
    }

    /// Calls in flight for this person this period.
    #[must_use]
    pub fn open_for(&self, user: &str, period: &Period) -> u32 {
        self.accounts
            .get(&(user.to_owned(), period.start))
            .map_or(0, |a| a.open)
    }

    #[must_use]
    pub fn events(&self) -> &[Event] {
        &self.events
    }

    fn finished(&self, request_id: &str) -> Option<Event> {
        self.done.get(request_id).map(|&i| self.events[i].clone())
    }

    fn close(
        &mut self,
        held: Reservation,
        kind: Kind,
        usage: Usage,
        cost: Money,
        now: u64,
    ) -> Event {
        let key = (held.user.clone(), held.period_start);
        let account = self.accounts.entry(key).or_default();
        account.reserved = account.reserved.saturating_sub(held.amount);
        account.spent = account.spent.saturating_add(cost);
        if held.tier == Tier::Premium {
            account.premium_reserved = account.premium_reserved.saturating_sub(held.amount);
            account.premium_spent = account.premium_spent.saturating_add(cost);
        }
        if account.day == held.day {
            account.day_used = account
                .day_used
                .saturating_sub(held.amount)
                .saturating_add(cost);
        }
        account.open = account.open.saturating_sub(1);
        if self.global_day == held.day {
            self.global_used = self
                .global_used
                .saturating_sub(held.amount)
                .saturating_add(cost);
        }
        let event = Event {
            request_id: held.request_id,
            user: held.user,
            model: held.model,
            tier: held.tier,
            kind,
            usage,
            reserved: held.amount,
            cost,
            overrun: cost.saturating_sub(held.amount),
            price_from: held.price_from,
            at: now,
        };
        self.done
            .insert(event.request_id.clone(), self.events.len());
        self.events.push(event.clone());
        event
    }
}
