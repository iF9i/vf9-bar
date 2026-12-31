//! What programs answer when they are asked for their limits.
use super::{length, moment, num, percentage, secs, Money, Plan, Window};
use crate::date::DAY;
use serde_json::Value;

const MONTH: i64 = 30 * DAY;

/// What came of asking.
#[derive(Clone, Debug, PartialEq)]
pub enum Report {
    Limits(Plan),
    /// An answer, but with no limits: not signed in with a plan, or too old to give them in this form.
    Nothing,
    /// The question was taken for a conversation, which counts towards the limits. Never ask again.
    Spent,
}
fn report(id: &str, name: &str, windows: Vec<Window>, seen: i64) -> Report {
    match windows.is_empty() {
        true => Report::Nothing,
        false => Report::Limits(Plan { id: id.into(), name: name.into(), maker: name.into(), windows, seen, ..Default::default() }),
    }
}

/// The answer of Claude Code to `/usage`, one JSON object per line. It may have been cut off.
pub fn claude_report(jsonl: &str, seen: i64) -> Report {
    let lines: Vec<Value> = jsonl.lines().filter_map(|l| serde_json::from_str(l).ok()).collect();
    let spent = |v: &Value| {
        let more = |p: &str| v.pointer(p).and_then(Value::as_f64).is_some_and(|n| n > 0.0);
        more("/num_turns") || more("/total_cost_usd") || more("/message/usage/output_tokens")
    };
    if lines.iter().any(spent) {
        return Report::Spent;
    }
    let row = |l: &Value| {
        let label = match l.get("scope").filter(|s| !s.is_null()) {
            None => "",
            // Of a limit on something it does not name, nobody could tell that it is not on everything.
            Some(s) => ["/model/display_name", "/surface/display_name"].iter().find_map(|p| s.pointer(p)?.as_str()).filter(|n| !n.is_empty())?,
        };
        Some(Window {
            label: label.into(),
            used: percentage(l, &["percent"])?.clamp(0.0, 100.0),
            resets_at: l.get("resets_at").and_then(moment).unwrap_or(0),
            length: match l.get("group").and_then(Value::as_str) {
                Some("session") => 5 * 3600,
                Some("weekly") => 7 * DAY,
                Some("monthly") => MONTH,
                _ => 0,
            },
            worth: None,
        })
    };
    let limits = lines.iter().rev().find_map(|v| v.pointer("/usage_report/rate_limits"));
    let mut windows: Vec<_> = limits.and_then(|l| l.get("limits")?.as_array()).into_iter().flatten().filter_map(row).collect();
    if windows.is_empty() {
        windows.extend(limits.and_then(|l| allowance(l.get("extra_usage")?)));
    }
    report("claude", "Claude", windows, seen)
}
/// A seat of Claude Enterprise can have no limits over time, only an amount of money for the month, in cents. When that starts over is not said.
fn allowance(v: &Value) -> Option<Window> {
    if v.get("is_enabled")?.as_bool() != Some(true) {
        return None;
    }
    let most = num(v, &["monthly_limit"]).filter(|m| *m > 0.0);
    let used = most.and_then(|m| Some(num(v, &["used_credits"])? / m * 100.0)).or_else(|| num(v, &["utilization"]))?;
    let worth = most.zip(v.get("currency").and_then(Value::as_str)).and_then(|(m, c)| Money::new(m / 100.0, c));
    Some(Window { used: used.clamp(0.0, 100.0) as f32, length: MONTH, worth, ..Default::default() })
}

/// The answer of the server in Codex to `account/rateLimits/read`.
pub fn codex_report(answer: &Value, seen: i64) -> Report {
    // Limits of a single model have names of their own.
    let plan = |l: &&Value| l.get("limitId").and_then(Value::as_str).is_none_or(|id| id.is_empty() || id == "codex");
    let Some(limits) = [answer.get("rateLimits"), answer.pointer("/rateLimitsByLimitId/codex")].into_iter().flatten().filter(|l| l.is_object()).find(plan) else { return Report::Nothing };
    let window = |limits: &Value, label: &str, k: &str, usual: i64| {
        let w = limits.get(k)?;
        Some(Window {
            label: label.into(),
            used: percentage(w, &["usedPercent"])?.clamp(0.0, 100.0),
            resets_at: num(w, &["resetsAt"]).map_or(0, secs),
            length: num(w, &["windowDurationMins"]).filter(|m| *m > 0.0).map_or(usual, |m| length(Some(m))),
            ..Default::default()
        })
    };
    let spending = || {
        let l = limits.get("individualLimit")?;
        // The most can also be the word `unlimited`, and then there is no share.
        let most = num(l, &["limit"])?;
        let used = if most > 0.0 { num(l, &["used"])? / most * 100.0 } else { 100.0 };
        let unit = if l.get("unit").and_then(Value::as_str) == Some("usd") { "USD" } else { "credits" };
        Some(Window { used: used.clamp(0.0, 100.0) as f32, resets_at: num(l, &["resetsAt"]).map_or(0, secs), length: MONTH, worth: Money::new(most, unit), ..Default::default() })
    };
    let main = limits;
    let mut windows: Vec<_> = [window(main, "", "primary", 5 * 3600), window(main, "", "secondary", 7 * DAY), spending()].into_iter().flatten().collect();
    for (id, l) in answer.get("rateLimitsByLimitId").and_then(Value::as_object).into_iter().flatten() {
        if id != "codex" && answer.pointer("/rateLimits/limitId").and_then(Value::as_str).is_none_or(|i| i == "codex") {
            let label = l.get("limitName").and_then(Value::as_str).filter(|s| !s.is_empty()).unwrap_or(id);
            windows.extend([window(l, label, "primary", 0), window(l, label, "secondary", 0)].into_iter().flatten());
        }
    }
    let text = |v: &Value, k: &str| v.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
    let credits = main.get("credits").map_or(String::new(), |c| {
        let has = |k: &str| c.get(k).and_then(Value::as_bool) == Some(true);
        if has("unlimited") {
            "∞".into()
        } else if has("hasCredits") {
            num(c, &["balance"]).map_or(String::new(), |n| format!("{:.0}", n.clamp(0.0, 1e12)))
        } else {
            String::new()
        }
    });
    let mut p = super::Service::Codex.plan(windows, seen);
    p.plan = match text(main, "planType").as_str() {
        // OpenAI sells two sizes of Pro, and calls the small one Lite only in here.
        "prolite" => "Pro 5x".into(),
        "pro" => "Pro 20x".into(),
        s => super::services::title(s),
    };
    p.credits = credits;
    p.spare = answer.pointer("/rateLimitResetCredits/availableCount").and_then(Value::as_u64).unwrap_or(0).min(999) as u32;
    if p.windows.is_empty() && p.credits.is_empty() {
        Report::Nothing
    } else {
        Report::Limits(p)
    }
}

#[cfg(test)]
mod tests {
    use super::super::merge;
    use super::*;

    fn win(used: f32, resets_at: i64, length: i64) -> Window {
        Window { used, resets_at, length, ..Default::default() }
    }
    /// One object is one line; here they are broken up to be read.
    fn told() -> String {
        r#"{"type":"system","subtype":"init"}
{"type":"assistant","message":{"model":"<synthetic>","usage":{"input_tokens":0,"output_tokens":0}},"usage_report":{"rate_limits":{"limits":[
{"kind":"session","group":"session","percent":32,"resets_at":"1970-01-02T04:30:00+00:00","scope":null},
{"kind":"weekly_all","group":"weekly","percent":41.5,"resets_at":"1970-01-05T07:00:00+00:00","scope":null},
{"kind":"weekly_scoped","group":"weekly","percent":7,"resets_at":null,"scope":{"model":{"id":null,"display_name":"Opus"},"surface":null}},
{"kind":"weekly_scoped","group":"weekly","percent":99,"resets_at":null,"scope":{"model":null}},
{"kind":"new","percent":null}],"extra_usage":{"is_enabled":true,"utilization":50}}}}
{"type":"result","subtype":"success","num_turns":0,"total_cost_usd":0,"result":"Current session: 32% used"}"#
            .replace("[\n", "[")
            .replace(",\n", ",")
    }
    #[test]
    fn reads_what_claude_code_reports() {
        let Report::Limits(p) = claude_report(&told(), 9) else { panic!() };
        assert_eq!((p.id.as_str(), p.maker.as_str(), p.seen), ("claude", "Claude", 9));
        assert_eq!(p.windows[..2], [win(32.0, DAY + 16200, 5 * 3600), win(41.5, 4 * DAY + 25200, 7 * DAY)]);
        assert_eq!((p.windows.len(), p.windows[2].label.as_str(), p.windows[2].used, p.windows[2].resets_at), (3, "Opus", 7.0, 0), "a limit on something without a name is left out");
        // It is the account the status line tells about, and the newer of the two counts.
        let line = super::super::claude(r#"{"rate_limits":{"five_hour":{"used_percentage":1,"resets_at":1}}}"#, 8).unwrap();
        assert_eq!(merge(vec![line, p.clone()]), [p]);
    }
    #[test]
    fn a_report_without_limits_is_nothing() {
        for t in ["", "error: unknown option", r#"{"type":"result","num_turns":0,"total_cost_usd":0}"#, r#"{"usage_report":{"rate_limits":null}}"#, r#"{"usage_report":{"rate_limits":{"limits":[]}}}"#]
        {
            assert_eq!(claude_report(t, 0), Report::Nothing, "{t}");
        }
    }
    #[test]
    fn notices_when_asking_was_not_free() {
        for (was, is) in [("\"num_turns\":0", "\"num_turns\":1"), ("0,\"result\"", "0.02,\"result\""), ("\"output_tokens\":0", "\"output_tokens\":3")] {
            assert!(told().contains(was));
            assert_eq!(claude_report(&told().replace(was, is), 0), Report::Spent, "{is}");
        }
        // Even if it was stopped before the end.
        assert_eq!(claude_report("{\"type\":\"assistant\",\"message\":{\"usage\":{\"output_tokens\":3}}}\n{\"type\":\"res", 0), Report::Spent);
    }
    #[test]
    fn a_seat_without_limits_over_time_has_money_for_the_month() {
        let of = |extra: &str| claude_report(&format!(r#"{{"usage_report":{{"rate_limits":{{"limits":[],"extra_usage":{extra}}}}}}}"#), 0);
        let on = r#"{"is_enabled":true,"monthly_limit":100000,"used_credits":25000,"utilization":25.0,"currency":"USD"}"#;
        let Report::Limits(p) = of(on) else { panic!() };
        assert_eq!(p.windows, [Window { worth: Money::new(1000.0, "USD"), ..win(25.0, 0, MONTH) }]);
        let Report::Limits(p) = of(r#"{"is_enabled":true,"utilization":104.2}"#) else { panic!() };
        assert_eq!(p.windows, [win(100.0, 0, MONTH)], "without the amounts only the share is known");
        for none in [&on.replace("true", "false"), r#"{"is_enabled":true,"monthly_limit":null,"utilization":null}"#, "null"] {
            assert_eq!(of(none), Report::Nothing, "{none}");
        }
    }
    #[test]
    fn reads_what_codex_answers() {
        let of = |t: &str| codex_report(&serde_json::from_str(t).unwrap(), 9);
        let limits =
            r#"{"limitId":"codex","primary":{"usedPercent":19,"windowDurationMins":300,"resetsAt":700},"secondary":{"usedPercent":3,"windowDurationMins":null,"resetsAt":null},"credits":null}"#;
        let model = r#"{"limitId":"codex_other","primary":{"usedPercent":99}}"#;
        let Report::Limits(p) = of(&format!(r#"{{"rateLimits":{model},"rateLimitsByLimitId":{{"codex":{limits},"codex_other":{model}}}}}"#)) else { panic!() };
        assert_eq!((p.id.as_str(), p.seen, &p.windows[..]), ("codex", 9, &[win(19.0, 700, 18000), win(3.0, 0, 7 * DAY)][..]));
        // Older versions only have the one.
        assert_eq!(of(&format!(r#"{{"rateLimits":{limits}}}"#)), Report::Limits(p));
        for none in ["null", "{}", r#"{"rateLimits":{"primary":null,"secondary":null}}"#, &format!(r#"{{"rateLimits":{model}}}"#)] {
            assert_eq!(of(none), Report::Nothing, "{none}");
        }
    }
    #[test]
    fn codex_can_have_a_limit_on_spending() {
        let of = |l: &str| codex_report(&serde_json::from_str(&format!(r#"{{"rateLimits":{{"primary":null,"individualLimit":{l}}}}}"#)).unwrap(), 0);
        let Report::Limits(p) = of(r#"{"unit":"usd","used":"12.50","limit":"50","remainingPercent":75,"resetsAt":900}"#) else { panic!() };
        assert_eq!(p.windows, [Window { worth: Money::new(50.0, "USD"), ..win(25.0, 900, MONTH) }]);
        assert_eq!(of(r#"{"unit":"usd","used":"12.50","limit":"unlimited","remainingPercent":100}"#), Report::Nothing);
        let Report::Limits(p) = of(r#"{"used":"1","limit":"0"}"#) else { panic!() };
        assert_eq!(p.windows[0].used, 100.0, "none at all is none left");
    }
}
