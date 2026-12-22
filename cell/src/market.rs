//! The ordering interface, with simulated sellers behind it. A caller asks for an item in the state it must arrive in;
//! a quote gives the price and the day; an order needs a named person and a ceiling; days pass only when the caller says
//! so; and what arrives may be late, short, in the wrong state or without its record. Nothing here reaches a real seller.
//!
//! Every accepted call that changes something is one line of a log, and opening a market replays its log. The troubles
//! are drawn from the seed and the order's own name, so the same calls always meet the same troubles.

use draw::{Draw, Xoshiro};
use place::value::{b, i, obj, s, Value};

pub struct Line {
    pub item: String,
    pub state: String,
    pub count: i64,
    pub cents_each: i64,
    pub seller: String,
    pub ready: i64,
}

pub struct Quote {
    pub id: String,
    pub day: i64,
    pub until: i64,
    pub lines: Vec<Line>,
    pub shipping: i64,
    pub total: i64,
}

pub struct Parcel {
    pub seller: String,
    pub promised: i64,
    pub ships: i64,
    pub arrives: i64,
    pub why_late: String,
    pub lines: Vec<Line>,
    pub received: bool,
}

pub struct Order {
    pub id: String,
    pub quote: String,
    pub day: i64,
    pub by: String,
    pub total: i64,
    pub parcels: Vec<Parcel>,
}

pub struct Market {
    pub world: Value,
    pub supply: Value,
    pub seed: u64,
    pub day: i64,
    pub quotes: Vec<Quote>,
    pub orders: Vec<Order>,
}

/// Cents as text, such as US$1,234.50.
pub fn money(cents: i64) -> String {
    format!("US${}.{:02}", place::value::int_thousands(cents / 100), cents % 100)
}

fn word(args: &Value, key: &str) -> Result<String, String> {
    match args.get(key) {
        Some(Value::Str(t)) if t.trim().len() > 0 => Ok(String::from(t.trim())),
        _ => Err(format!("give {} as text", key)),
    }
}

fn whole(args: &Value, key: &str) -> Result<i64, String> {
    match args.get(key) {
        Some(Value::Int(n)) => Ok(*n),
        _ => Err(format!("give {} as a whole number", key)),
    }
}

impl Market {
    pub fn new(world: Value, supply: Value, seed: u64) -> Market {
        Market { world, supply, seed, day: 0, quotes: Vec::new(), orders: Vec::new() }
    }

    fn offer(&self, item: &str, state: &str) -> Option<&Value> {
        for o in self.world.at("offers").list() {
            if o.at("item").text() == item && o.at("state").text() == state {
                return Some(o);
            }
        }
        None
    }

    /// The states that an item is offered in, for a refusal to name.
    fn states(&self, item: &str) -> Vec<String> {
        let mut out = Vec::new();
        for o in self.world.at("offers").list() {
            if o.at("item").text() == item {
                out.push(String::from(o.at("state").text()));
            }
        }
        out
    }

    /// The price of one, in cents: stage 2's rule, read at the break below the quantity.
    fn price(&self, offer: &Value, count: i64) -> i64 {
        let slope = self.supply.at("slope").at("values").at(offer.at("falls").text()).num();
        let mut at = 1.0;
        for t in self.supply.at("tiers").at("values").nums() {
            if (count as f64) >= t {
                at = t;
            }
        }
        let usd = offer.at("usd").num() * (1000.0f64 / at).powf(slope);
        let cents = (usd * 100.0).round() as i64;
        if cents < 1 { 1 } else { cents }
    }

    fn seller(&self, id: &str) -> &Value {
        self.world.at("sellers").at(id)
    }

    fn trouble(&self, name: &str) -> f64 {
        self.world.at("trouble").at(name).at("value").num()
    }

    /// Answers a call. A refusal leaves the market as it was.
    pub fn call(&mut self, tool: &str, args: &Value) -> Result<Value, String> {
        let said = match tool {
            "catalogue" => self.catalogue(args),
            "quote" => self.quote(args),
            "order" => self.order(args),
            "status" => self.status(args),
            "advance" => self.advance(args),
            "receive" => self.receive(args),
            "replace" => self.replace(args),
            _ => Err(format!("there is no tool called {}", tool)),
        }?;
        let mut fields = vec![("simulated", b(true)), ("day", i(self.day))];
        fields.push(("answer", said));
        Ok(obj(fields))
    }

    fn catalogue(&self, args: &Value) -> Result<Value, String> {
        let only = match args.get("item") {
            Some(Value::Str(t)) => Some(t.clone()),
            _ => None,
        };
        let mut rows = Vec::new();
        for o in self.world.at("offers").list() {
            if let Some(item) = &only {
                if o.at("item").text() != item.as_str() {
                    continue;
                }
            }
            let seller = self.seller(o.at("seller").text());
            rows.push(obj(vec![
                ("item", s(o.at("item").text())),
                ("state", s(o.at("state").text())),
                ("what", s(o.at("what").text())),
                ("seller", s(seller.at("name").text())),
                ("least", i(o.at("moq").int())),
                ("days", i(o.at("factory_days").int() + seller.at("ships").int() + seller.at("transit").int())),
            ]));
        }
        if rows.len() == 0 {
            return Err(String::from("nobody offers that item; call catalogue with no item for the whole list"));
        }
        Ok(Value::List(rows))
    }

    fn quote(&mut self, args: &Value) -> Result<Value, String> {
        let asked = match args.get("lines") {
            Some(Value::List(rows)) if rows.len() > 0 => rows.clone(),
            _ => return Err(String::from("give lines: a list of {item, state, count}")),
        };
        let mut lines: Vec<Line> = Vec::new();
        for row in &asked {
            let item = word(row, "item")?;
            let state = word(row, "state")?;
            let count = whole(row, "count")?;
            let offer = match self.offer(&item, &state) {
                Some(o) => o,
                None => {
                    let states = self.states(&item);
                    if states.len() == 0 {
                        return Err(format!("nobody offers {}", item));
                    }
                    return Err(format!("nobody offers {} in the state {}; it is offered as: {}", item, state, states.join(", ")));
                }
            };
            let least = offer.at("moq").int();
            if count < least {
                return Err(format!("{} comes in {} or more, and {} were asked for", item, least, count));
            }
            for l in &lines {
                if l.item == item && l.state == state {
                    return Err(format!("{} as {} is on two lines; ask for the sum on one", item, state));
                }
            }
            let seller = String::from(offer.at("seller").text());
            let ready = self.day + offer.at("factory_days").int();
            let cents_each = self.price(offer, count);
            lines.push(Line { item, state, count, cents_each, seller, ready });
        }
        // One parcel a seller, which waits for the slowest of its lines.
        let mut shipping = 0;
        let mut total = 0;
        let mut last = 0;
        let mut rows = Vec::new();
        let mut seen: Vec<String> = Vec::new();
        for l in &lines {
            total += l.count * l.cents_each;
            if !seen.contains(&l.seller) {
                seen.push(l.seller.clone());
                shipping += (self.seller(&l.seller).at("shipping_usd").num() * 100.0).round() as i64;
            }
            let arrives = self.arrival(&lines, &l.seller);
            if arrives > last {
                last = arrives;
            }
            rows.push(obj(vec![
                ("item", s(&l.item)), ("state", s(&l.state)), ("count", i(l.count)), ("each", s(&money(l.cents_each))),
                ("line", s(&money(l.count * l.cents_each))), ("seller", s(self.seller(&l.seller).at("name").text())), ("arrives_day", i(arrives)),
            ]));
        }
        total += shipping;
        let id = format!("Q{}", self.quotes.len() + 1);
        let until = self.day + self.world.at("quote_days").at("value").int();
        let mut fields = vec![
            ("quote", s(&id)), ("lines", Value::List(rows)), ("shipping", s(&money(shipping))), ("total", s(&money(total))),
            ("total_cents", i(total)), ("complete_day", i(last)), ("valid_until_day", i(until)),
        ];
        if let Some(Value::Int(need)) = args.get("need_by_day") {
            fields.push(("in_time", b(last <= *need)));
            fields.push(("days_to_spare", i(*need - last)));
        }
        self.quotes.push(Quote { id, day: self.day, until, lines, shipping, total });
        Ok(obj(fields))
    }

    /// The day that a seller's parcel is promised for.
    fn arrival(&self, lines: &Vec<Line>, seller: &str) -> i64 {
        let mut ready = 0;
        for l in lines {
            if l.seller == seller && l.ready > ready {
                ready = l.ready;
            }
        }
        ready + self.seller(seller).at("ships").int() + self.seller(seller).at("transit").int()
    }

    fn order(&mut self, args: &Value) -> Result<Value, String> {
        let id = word(args, "quote")?;
        let by = match word(args, "approved_by") {
            Ok(name) => name,
            Err(_) => return Err(String::from("an order needs approved_by: the person who said yes to this total")),
        };
        let ceiling = whole(args, "ceiling_cents")?;
        let mut at = None;
        let mut k = 0;
        while k < self.quotes.len() {
            if self.quotes[k].id == id {
                at = Some(k);
            }
            k += 1;
        }
        let Some(k) = at else {
            return Err(format!("there is no quote {}", id));
        };
        if self.day > self.quotes[k].until {
            return Err(format!("quote {} ran out on day {}; ask again", id, self.quotes[k].until));
        }
        if self.quotes[k].total > ceiling {
            return Err(format!("{} is over the ceiling of {} that {} gave", money(self.quotes[k].total), money(ceiling), by));
        }
        for o in &self.orders {
            if o.quote == id {
                return Err(format!("quote {} is ordered already, as {}", id, o.id));
            }
        }
        let name = format!("O{}", self.orders.len() + 1);
        let mut parcels = Vec::new();
        let mut done: Vec<String> = Vec::new();
        let wait = self.day - self.quotes[k].day;
        for l in &self.quotes[k].lines {
            if done.contains(&l.seller) {
                continue;
            }
            done.push(l.seller.clone());
            let mut lines = Vec::new();
            for m in &self.quotes[k].lines {
                if m.seller == l.seller {
                    lines.push(Line { item: m.item.clone(), state: m.state.clone(), count: m.count, cents_each: m.cents_each, seller: m.seller.clone(), ready: m.ready + wait });
                }
            }
            parcels.push(self.parcel(&name, &l.seller, lines));
        }
        let total = self.quotes[k].total;
        let mut rows = Vec::new();
        for p in &parcels {
            rows.push(obj(vec![("seller", s(self.seller(&p.seller).at("name").text())), ("promised_day", i(p.promised))]));
        }
        self.orders.push(Order { id: name.clone(), quote: id, day: self.day, by: by.clone(), total, parcels });
        Ok(obj(vec![("order", s(&name)), ("total", s(&money(total))), ("approved_by", s(&by)), ("parcels", Value::List(rows)),
            ("note", s("simulated: no order was placed with anyone, and nothing was paid"))]))
    }

    /// A seller's parcel, with the lateness that this order meets.
    fn parcel(&self, order: &str, seller: &str, lines: Vec<Line>) -> Parcel {
        let mut rng = Xoshiro::salted(self.seed, &format!("{}:{}", order, seller));
        let promised = self.arrival(&lines, seller);
        let transit = self.seller(seller).at("transit").int();
        let (mut ships, mut arrives, mut why) = (promised - transit, promised, String::new());
        let made = lines.iter().any(|l| l.ready > self.day);
        let days = |rng: &mut Xoshiro, name: &str| -> i64 {
            let v = self.world.at("trouble").at(name).at("values").nums();
            rng.integers(v[0] as i64, v[1] as i64 + 1)
        };
        // Both draws are made whatever the first one says, so that one trouble does not move another.
        let (slow, by_slow) = (rng.random() < self.trouble("slow"), days(&mut rng, "slow_days"));
        let (late, by_late) = (rng.random() < self.trouble("late"), days(&mut rng, "late_days"));
        if made && slow {
            ships += by_slow;
            arrives += by_slow;
            why = format!("the shop runs {} days over", by_slow);
        }
        if late {
            arrives += by_late;
            why = if why.len() > 0 { format!("{}, and the parcel is {} days late", why, by_late) } else { format!("the parcel is {} days late", by_late) };
        }
        Parcel { seller: String::from(seller), promised, ships, arrives, why_late: why, lines, received: false }
    }

    fn find(&self, args: &Value) -> Result<usize, String> {
        let id = word(args, "order")?;
        let mut k = 0;
        while k < self.orders.len() {
            if self.orders[k].id == id {
                return Ok(k);
            }
            k += 1;
        }
        Err(format!("there is no order {}", id))
    }

    fn status(&self, args: &Value) -> Result<Value, String> {
        let k = self.find(args)?;
        let mut rows = Vec::new();
        for p in &self.orders[k].parcels {
            // A delay is told once the seller knows of it: a shop's when it should have shipped, a carrier's on the day.
            let shipped_by = p.promised - self.seller(&p.seller).at("transit").int();
            let told = (p.ships > shipped_by && self.day >= shipped_by) || (p.arrives > p.promised && self.day >= p.promised);
            let state = if p.received { "received" } else if self.day >= p.arrives { "arrived" } else if self.day >= p.ships { "on the road" } else { "being made or packed" };
            let mut row = vec![("seller", s(self.seller(&p.seller).at("name").text())), ("state", s(state)), ("promised_day", i(p.promised))];
            row.push(("expected_day", i(if told { p.arrives } else { p.promised })));
            if told {
                row.push(("delay", s(&p.why_late)));
            }
            rows.push(obj(row));
        }
        Ok(obj(vec![("order", s(&self.orders[k].id)), ("parcels", Value::List(rows))]))
    }

    fn advance(&mut self, args: &Value) -> Result<Value, String> {
        let days = whole(args, "days")?;
        if days < 1 || days > 365 {
            return Err(String::from("give days from 1 to 365"));
        }
        self.day += days;
        let mut news = Vec::new();
        for o in &self.orders {
            for p in &o.parcels {
                if !p.received && p.arrives <= self.day {
                    news.push(s(&format!("{}: the parcel from {} is here, since day {}", o.id, self.seller(&p.seller).at("name").text(), p.arrives)));
                }
            }
        }
        Ok(obj(vec![("today", i(self.day)), ("news", Value::List(news))]))
    }

    /// Opens every parcel of an order that has arrived, and says what is in it beside what was ordered.
    fn receive(&mut self, args: &Value) -> Result<Value, String> {
        let k = self.find(args)?;
        let mut rows = Vec::new();
        let mut opened = 0;
        let mut j = 0;
        while j < self.orders[k].parcels.len() {
            let here = !self.orders[k].parcels[j].received && self.orders[k].parcels[j].arrives <= self.day;
            if here {
                opened += 1;
                for l in &self.orders[k].parcels[j].lines {
                    rows.push(self.opened(&self.orders[k].id, l));
                }
                self.orders[k].parcels[j].received = true;
            }
            j += 1;
        }
        if opened == 0 {
            return Err(String::from("no parcel of this order has arrived that was not opened already"));
        }
        let mut good = true;
        for r in &rows {
            good = good && r.at("as_ordered").truth();
        }
        let mut waiting = 0;
        for p in &self.orders[k].parcels {
            if !p.received {
                waiting += 1;
            }
        }
        Ok(obj(vec![("order", s(&self.orders[k].id)), ("lines", Value::List(rows)), ("all_as_ordered", b(good)), ("parcels_still_to_come", i(waiting))]))
    }

    fn opened(&self, order: &str, l: &Line) -> Value {
        let mut rng = Xoshiro::salted(self.seed, &format!("{}:{}:{}", order, l.item, l.state));
        let (short, wrong, bare) = (rng.random() < self.trouble("short"), rng.random() < self.trouble("wrong_state"), rng.random() < self.trouble("no_record"));
        let count = if short { l.count - 1 } else { l.count };
        let mut faults = Vec::new();
        if short {
            faults.push(s(&format!("{} of {} came", count, l.count)));
        }
        let before = self.world.at("before");
        let mut off = 0;
        if wrong && before.has(&l.state) {
            off = 1;
            faults.push(s(&format!("1 came as {}, not as {}", before.at(&l.state).text(), l.state)));
        }
        if bare {
            faults.push(s("the record is missing"));
        }
        obj(vec![("item", s(&l.item)), ("state", s(&l.state)), ("ordered", i(l.count)), ("came", i(count)), ("in_state", i(count - off)),
            ("record", b(!bare)), ("as_ordered", b(faults.len() == 0)), ("faults", Value::List(faults))])
    }

    /// Asks a seller to make good what came short or in the wrong state. It costs nothing and takes the full time again.
    fn replace(&mut self, args: &Value) -> Result<Value, String> {
        let k = self.find(args)?;
        let item = word(args, "item")?;
        let mut found: Option<(String, String, String, i64)> = None;
        for p in &self.orders[k].parcels {
            for l in &p.lines {
                if l.item == item && p.received {
                    let got = self.opened(&self.orders[k].id, l);
                    let missing = l.count - got.at("in_state").int();
                    if missing > 0 {
                        found = Some((l.state.clone(), l.seller.clone(), self.orders[k].id.clone(), missing));
                    }
                }
            }
        }
        let Some((state, seller, from, missing)) = found else {
            return Err(format!("nothing of {} on this order came short or in the wrong state", item));
        };
        for o in &self.orders {
            if o.quote == format!("{}:{}", from, item) {
                return Err(format!("{} is being made good already, as {}", item, o.id));
            }
        }
        let factory = match self.offer(&item, &state) {
            Some(o) => o.at("factory_days").int(),
            None => 0,
        };
        let name = format!("O{}", self.orders.len() + 1);
        let line = Line { item: item.clone(), state, count: missing, cents_each: 0, seller: seller.clone(), ready: self.day + factory };
        let parcel = self.parcel(&name, &seller, vec![line]);
        let promised = parcel.promised;
        let by = self.orders[k].by.clone();
        self.orders.push(Order { id: name.clone(), quote: format!("{}:{}", from, item), day: self.day, by, total: 0, parcels: vec![parcel] });
        Ok(obj(vec![("order", s(&name)), ("item", s(&item)), ("count", i(missing)), ("promised_day", i(promised)), ("total", s(&money(0)))]))
    }
}

/// Whether a call changes the market, and so goes in the log.
pub fn changes(tool: &str) -> bool {
    tool == "quote" || tool == "order" || tool == "advance" || tool == "receive" || tool == "replace"
}
