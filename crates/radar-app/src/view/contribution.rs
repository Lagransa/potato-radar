//! Settled facts only. The selection belongs to one battle and observer, never to a row number.
use super::parts::{HEADS, MARK, SAY};
use super::*;
use crate::lang::{fmt, t};
use radar_core::research::contribution::{local::Estimate, panel::{Panel, Row}};

/// A choice of whose page it is, and a line of a table.
const BUTTON: f32 = 32.0;
const TABLE_ROW: f32 = 36.0;

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct Pick {
    pub battle: u64,
    pub viewer: i64,
    pub account: i64,
}

#[derive(Clone, Copy, Default)]
pub struct Calculation {
    pub generation: u64,
    pub waiting: bool,
    pub failed: bool,
    pub value: Option<Estimate>,
}

fn verified<'a>(b: &Battle, r: &'a crate::review::Review) -> Option<(&'a Panel, u64)> {
    let p = r.contribution.as_ref()?;
    if !r.settled
        || !matches!(b.mode.as_str(), "pvp" | "ranked")
        || p.date != b.date_time
        || b.viewer()?.parse::<i64>().ok()? != p.viewer
        || p.rows.len() != b.everyone().count()
        || p.rows.len() > 24
    {
        return None;
    }
    for (i, row) in p.rows.iter().enumerate() {
        let team = if row.ally { &b.allies } else { &b.enemies };
        if row.account <= 0
            || p.rows[..i].iter().any(|v| v.account == row.account)
            || !team.players.iter().any(|v| {
                v.account_id.as_deref().and_then(|a| a.parse().ok()) == Some(row.account)
                    && v.ship.id.parse().ok() == Some(row.ship)
                    && v.is_self == (row.account == p.viewer)
            })
        {
            return None;
        }
    }
    Some((p, b.id()?.replace('_', "").parse().ok()?))
}

fn number(n: Option<u64>) -> String {
    int(n.map(|v| v as f64))
}
fn name(b: &Battle, account: i64, zh: bool) -> String {
    let Some(p) = b.player(account) else {
        return "–".into();
    };
    format!(
        "{} · {}",
        t(p.ship_name(zh)),
        if p.is_self {
            t("你").into_owned()
        } else {
            p.short_name()
        }
    )
}
fn rank(panel: &Panel, row: &Row, field: fn(&Row) -> Option<u64>) -> Option<usize> {
    let value = field(row)?;
    panel
        .rows
        .iter()
        .filter(|v| v.ally == row.ally)
        .try_fold(1, |n, v| Some(n + usize::from(field(v)? > value)))
}
/// `text` with its end, its middle or its start at `x`, cut to `room`; `line` is its baseline.
fn cell(pen: &mut Pen, text: &str, x: f32, line: f32, room: f32, align: Align, ink: Ink) {
    pen.cut(text, x, line, room.max(0.0), align, ink);
}
fn button(pen: &mut Pen, v: &View, at: Rect, label: &str, hit: Hit, active: bool, color: Color) {
    let ground = if active { color } else if v.hover == Some(hit) { HOVER } else { MARK };
    pen.fill(at.x, at.y, at.w, at.h, 6.0, ground);
    let ink = (NOTE, 600, if active { WHITE } else { SAY });
    cell(pen, label, at.x + at.w / 2.0, at.y + base(at.h, NOTE), at.w - S2, Align::Center, ink);
    pen.hit(at, hit);
}

pub(super) fn current(m: &Model) -> Option<(&Panel, u64)> {
    if m.playing || !(m.ended || m.past.is_some()) {
        return None;
    }
    verified(m.battle.as_ref()?, m.review.as_ref()?)
}

pub(crate) fn accepts(m: &Model, pick: Pick) -> bool {
    current(m).is_some_and(|(panel, id)| {
        pick.battle == id
            && panel.viewer == pick.viewer
            && panel.rows.iter().any(|r| r.account == pick.account)
    })
}

pub(super) fn link((panel, battle): (&Panel, u64), account: i64) -> Option<Pick> {
    panel.rows.iter().any(|p| p.account == account).then_some(Pick { battle, viewer: panel.viewer, account })
}

fn share(panel: &Panel, target: &radar_core::research::contribution::panel::Target) -> Option<f64> {
    Some(
        target.damage as f64 * 100.
            / panel
                .rows
                .iter()
                .find(|p| p.account == target.account)?
                .hp
                .filter(|&h| h > 0)? as f64,
    )
}

// Pick one telling action, independently of the verdict, medals and estimated XP.
fn summary(b: &Battle, panel: &Panel, row: &Row, zh: bool) -> String {
    let mut lines = Vec::new();
    let lead = row
        .targets
        .iter()
        .flatten()
        .filter_map(|e| Some((share(panel, e)?, b.player(e.account)?)))
        .max_by(|a, b| a.0.total_cmp(&b.0));
    let spotting = row.spot.filter(|&n| {
        n > 0
            && (row.damage.is_some_and(|d| n > d)
                || rank(panel, row, |r| r.spot) == Some(1) && n >= 50000)
    });
    if let Some(n) = spotting {
        lines.push(fmt("灯一开，队友打了 {}。", &[&number(Some(n))]));
    } else if let Some((fraction, p)) = lead.filter(|(n, _)| *n >= 50.) {
        let target = t(p.ship_name(zh));
        lines.push(fmt(
            "光{}这一条，就吃了满血的 {}。",
            &[&target, &pct(Some(fraction), 1)],
        ));
    } else if let Some(n) = row.kills.filter(|&n| n >= 3) {
        lines.push(fmt("送了 {} 艘回港。", &[&n.to_string()]));
    } else if let Some(n) = row
        .captured
        .filter(|&n| n > 0 && rank(panel, row, |r| r.captured) == Some(1))
    {
        lines.push(fmt("圈没白蹲，占领拿了 {} 点。", &[&n.to_string()]));
    } else if let Some(n) = row
        .defended
        .filter(|&n| n > 0 && rank(panel, row, |r| r.defended) == Some(1))
    {
        lines.push(fmt("专拆对面的台，防守拿了 {} 点。", &[&n.to_string()]));
    } else if let Some(n) = row.planes.filter(|&n| n >= 15) {
        lines.push(fmt("对面少了 {} 架飞机。", &[&n.to_string()]));
    } else if let Some(n) = row.damage {
        let damage = number(Some(n));
        lines.push(if n > 0 && rank(panel, row, |r| r.damage) == Some(1) {
            fmt("全队打得最多，{} 伤害。", &[&damage])
        } else if let Some(k) = row.kills.filter(|&k| k > 0) {
            fmt("打了 {}，送走 {} 艘。", &[&damage, &k.to_string()])
        } else {
            fmt("打了 {} 伤害。", &[&damage])
        });
    } else if let Some(n) = row.spot {
        lines.push(fmt("侦察伤害 {}。", &[&number(Some(n))]));
    }
    if let Some(n) = row.raw {
        let amount = number(Some(n));
        lines.push(if let Some(r) = rank(panel, row, |p| p.raw) {
            fmt("裸经验 {}，队内第 {}。", &[&amount, &r.to_string()])
        } else {
            fmt("裸经验 {}。", &[&amount])
        });
    } else if let Some(n) = row.xp {
        lines.push(fmt("计分板经验 {}。", &[&number(Some(n))]));
    }
    if lines.is_empty() {
        return t("这局没留下个人数据。").into_owned();
    }
    lines.join(if crate::lang::now() == crate::lang::Lang::En {
        " "
    } else {
        ""
    })
}

pub(super) fn preview(m: &Model, account: i64, zh: bool) -> Option<(Pick, String)> {
    let (panel, battle) = current(m)?;
    let row = panel.rows.iter().find(|p| p.account == account)?;
    Some((
        Pick {
            battle,
            viewer: panel.viewer,
            account,
        },
        summary(m.battle.as_ref()?, panel, row, zh),
    ))
}

/// Text that breaks at `w`; `y` is its top. Returns its bottom.
pub(super) fn paragraph(pen: &mut Pen, text: &str, x: f32, y: f32, w: f32, ink: Ink) -> f32 {
    let lines = super::pen::wrap(text, w, &|s| pen.wide(s, ink));
    for (i, line) in lines.iter().enumerate() {
        pen.put(line, x, y + base(LH, ink.0) + i as f32 * LH, Align::Left, ink);
    }
    y + LH * lines.len() as f32
}

/// Names over values, `per` to a line, across the inside of a card from `y`. Returns the bottom.
fn figures(pen: &mut Pen, named: &[(&str, Option<u64>, Option<f64>)], per: usize, y: f32) -> f32 {
    let (left, right) = pen.edges();
    let w = (right - left) / per as f32;
    let has_xp = named.iter().any(|(_, _, xp)| xp.is_some());
    let height = LH_NOTE + LH + if has_xp { LH_NOTE } else { 0.0 };
    for (i, &(name, value, xp)) in named.iter().enumerate() {
        let (x, y) = (left + (i % per) as f32 * w, y + (i / per) as f32 * (height + S2));
        cell(pen, &t(name), x, y + base(LH_NOTE, NOTE), w - S1, Align::Left, (NOTE, 400, MUTE));
        cell(pen, &number(value), x, y + LH_NOTE + base(LH, TITLE), w - S1, Align::Left, (TITLE, 600, INK));
        if let (Some(_), Some(points)) = (value, xp) {
            let label = if points == 0. { t("0 经验").into_owned() } else { fmt("约 {} 经验", &[&format!("{points:.1}")]) };
            let color = if points > 0.0 { US } else { MUTE };
            cell(pen, &label, x, y + LH_NOTE + LH + base(LH_NOTE, NOTE), w - S1, Align::Left, (NOTE, 500, color));
            let hint = match name {
                "直接伤害" => "直伤按打掉每艘目标的满血比例和双方等级差估算，再逐舰相加。下方可查每艘的直伤经验。",
                "侦察伤害" => "侦察按目标血量、等级差和多人的侦察份额估算。这里只列个人项，团队部分另算。",
                "占领点数" | "防守点数" => "占领和防守分开计算，权重随战斗规则变化。占领超过 60 点后，每点收益降低。",
                "潜在伤害" => "潜在伤害按本舰等级和舰种折算。实际承受的伤害不另加经验。",
                _ => "按目标等级与本舰的等级差折算。这里只列上限和胜负加成前的个人项。",
            };
            pen.say(Rect::new(x, y, w, height), "contribution", Words::Text(hint.into()), false, 0.0);
        }
    }
    y + named.len().div_ceil(per) as f32 * (height + S2) - S2
}

/// Don't display a rounded decimal that puts either result on the wrong
/// side of a half-point. Keep the rounded integers from the library.
fn before_rounding(e: &Estimate) -> String {
    let factor = if e.won { 1.5 } else { 1.0 };
    for digits in 2..=6 {
        let text = format!("{:.digits$}", e.unrounded);
        if let Ok(v) = text.parse::<f64>()
            && (v - f64::from(e.raw)).abs() < 0.5
            && (v * factor - f64::from(e.board)).abs() < 0.5
        {
            return text;
        }
    }
    e.unrounded.to_string()
}

/// Show the library's two separately rounded results. The victory bonus is
/// applied to the floating point estimate, never to the rounded base XP.
fn calculation(pen: &mut Pen, row: &Row, e: &Estimate, mut y: f32) -> f32 {
    let (x, end) = pen.edges();
    let w = end - x;
    let note = (TEXT, 400, SAY);
    if let Some(p) = &e.parts {
        let extra = [
            ("防空伤害", p.aa_damage), ("拾取增益", p.pickups),
            ("发现鱼雷", p.torpedoes), ("发现机群", p.squadrons),
        ].into_iter().filter(|(_, value)| *value > 0.0)
            .map(|(name, value)| format!("{} {value:.1}", t(name))).collect::<Vec<_>>();
        if !extra.is_empty() {
            y = paragraph(pen, &fmt("个人项另含 {}。", &[&extra.join(" · ")]), x, y, w, note);
        }
    } else {
        y = paragraph(pen, &t("个人分项未通过核对，只显示合计。"), x, y, w, note);
    }
    let base = before_rounding(e);
    let [personal, team, fixed] = [e.personal, e.team, e.fixed].map(|value| format!("{value:.2}"));
    let fixed = if e.fixed < 0.0 { format!("({fixed})") } else { fixed };
    let total = if e.limited || e.floor { format!("{:.2}", e.regular) } else { base.clone() };
    let line = fmt("个人 {} + 团队 {} + 基础 {} ≈ {}", &[&personal, &team, &fixed, &total]);
    let start = y;
    y = paragraph(pen, &line, x, y, w, (BODY, 600, INK));
    pen.say(Rect::new(x, start, w, y - start), "contribution", Words::Text(
        "个人项合计上方各项经验，团队项按全队表现和本舰等级估算。各项已含舰船系数，显示时取近似值。".into()
    ), false, 0.0);
    if e.limited || e.floor {
        let rule = if e.floor { "常规值和上限 {} 取较低值，低于零按 0 计算。" } else { "常规值超过上限，按 {} 计算。" };
        let limit = if e.floor { format!("{:.2}", e.limit) } else { base.clone() };
        y = paragraph(pen, &fmt(rule, &[&limit]), x, y, w, note);
    }
    let lines = [
        ("估算裸经验", "", e.raw, row.raw),
        if e.won { ("胜方计分板", " × 1.5", e.board, row.xp) } else { ("负方计分板", " × 1", e.board, row.xp) },
    ].map(|(title, factor, amount, actual)| {
        let expr = format!("{base}{factor} → {}", number(Some(amount.into())));
        let delta = actual.map(|real| match u64::from(amount).cmp(&real) {
            std::cmp::Ordering::Equal => t("与实得相同").into_owned(),
            order => {
                let template = if order.is_gt() { "比实得多 {}" } else { "比实得少 {}" };
                fmt(template, &[&number(Some(u64::from(amount).abs_diff(real)))])
            }
        }).unwrap_or_default();
        [t(title).into_owned(), expr, delta]
    });
    let [label_w, math_w, diff_w] = [0, 1, 2].map(|k| pen.wide(&lines[0][k], note).max(pen.wide(&lines[1][k], note)));
    for [title, expr, delta] in lines {
        if label_w + math_w + diff_w + S4 * 2.0 <= w {
            let line = y + super::base(LH, TEXT);
            pen.put(&title, x, line, Align::Left, note);
            pen.put(&expr, x + label_w + S4, line, Align::Left, (TEXT, 400, INK));
            pen.put(&delta, end, line, Align::Right, (TEXT, 400, MUTE));
            y += LH;
        } else {
            y = paragraph(pen, &format!("{title}   {expr}    {delta}"), x, y, w, note);
        }
    }
    if let Some(n) = e.without_spot {
        y = paragraph(pen, &fmt("若去掉这人的侦察伤害，裸经验估算为 {}。", &[&number(Some(n.into()))]), x, y, w, note);
    }
    if e.fallback {
        y = paragraph(pen, &t("没有这条船的专属参数，按同级船估算。"), x, y, w, note);
    }
    y
}

pub(super) fn draw(pen: &mut Pen, m: &Model, b: &Battle, v: &View, y: f32) -> Option<f32> {
    let (panel, battle) = current(m)?;
    let pick = |account| Pick { battle, viewer: panel.viewer, account };
    let selected = v.contribution?;
    let row = panel.rows.iter().find(|row| pick(row.account) == selected)?;
    let ((left, right), (x, end)) = (pen.pane, pen.edges());
    let w = end - x;

    // whose it is
    let top = pen.heading(y, "贡献面板", "");
    let card = pen.card(top);
    let mut y = top + S3;
    let group = |a: &Row| if a.account == panel.viewer { 0 } else if a.ally { 1 } else { 2 };
    let current = group(row);
    let tint = if row.ally { US } else { THEM };
    let mut members: Vec<_> = panel.rows.iter().filter(|v| group(v) == current).collect();
    members.sort_by_key(|p| std::cmp::Reverse(p.raw));
    let compact = w < 470.0 || v.size.1 < 570.0;
    let size = (w - 2.0 * S1) / 3.0;
    for (i, label) in ["自己", "队友", "对手"].iter().enumerate() {
        let Some(first) = panel.rows.iter().filter(|a| group(a) == i).max_by_key(|a| a.raw) else { continue };
        let id = if i == current { row.account } else { first.account };
        let at = Rect::new(x + i as f32 * (size + S1), y, size, BUTTON);
        button(pen, v, at, &t(label), Hit::Contribution(Some(pick(id))), i == current, if i == 2 { THEM } else { US });
    }
    y += BUTTON + S2;
    // a short or narrow window keeps the summary in sight: arrows instead of everybody's name
    let mut inset = 0.0;
    if compact && members.len() > 1 {
        let (i, n) = (members.iter().position(|p| p.account == row.account)?, members.len());
        for (at, label, j) in [(x, "‹", (i + n - 1) % n), (end - BUTTON, "›", (i + 1) % n)] {
            button(pen, v, Rect::new(at, y, BUTTON, BUTTON), label, Hit::Contribution(Some(pick(members[j].account))), false, tint);
        }
        inset = BUTTON + S2;
    } else if current != 0 {
        let cols = ((w / 149.0) as usize).clamp(2, 4);
        let width = (w + S1) / cols as f32;
        for (i, member) in members.iter().enumerate() {
            let at = Rect::new(x + (i % cols) as f32 * width, y + (i / cols) as f32 * (BUTTON + S1), width - S1, BUTTON);
            button(pen, v, at, &name(b, member.account, pen.zh), Hit::Contribution(Some(pick(member.account))), row.account == member.account, tint);
        }
        y += members.len().div_ceil(cols) as f32 * (BUTTON + S1) + S1;
    }
    cell(pen, &name(b, row.account, pen.zh), x + inset, y + base(BUTTON, HEAD), w - 2.0 * inset, Align::Left, (HEAD, 600, tint));
    y += BUTTON + S3;
    pen.grow(card, y - top);

    let parts = v.estimate.value.as_ref().and_then(|e| e.parts.as_ref());
    let note = "个人经验估算 · 上限前";
    let show_note = parts.is_some() && pen.width("1 · 贡献总结", (HEAD, 600, INK)) + S3 + pen.width(note, (TEXT, 400, MUTE)) <= w;
    let top = pen.heading(y, "1 · 贡献总结", if show_note { note } else { "" });
    let card = pen.card(top);
    y = paragraph(pen, &summary(b, panel, row, pen.zh), x, top + S3, w, (BODY, 400, INK)) + S3;
    let stats = [
        ("直接伤害", row.damage, parts.map(|p| p.damage)),
        ("侦察伤害", row.spot, parts.map(|p| p.spotting)),
        ("击沉", row.kills, parts.map(|p| p.kills)),
        ("首次发现", row.detected, parts.map(|p| p.detected)),
        ("占领点数", row.captured, parts.map(|p| p.captured)),
        ("防守点数", row.defended, parts.map(|p| p.defended)),
        ("击落飞机", row.planes, parts.map(|p| p.shot_down)),
        ("潜在伤害", row.potential, parts.map(|p| p.potential)),
    ];
    y = figures(pen, &stats, if w >= 460.0 { 4 } else { 2 }, y) + S3;
    pen.grow(card, y - top);

    let (title, top) = (Rect::new(x, y + S4, w, LH), pen.heading(y, "2 · 经验构成推算", ""));
    pen.say(title, "contribution", Words::Text("经验为非官方推算，不计入战绩。".into()), false, 0.0);
    let card = pen.card(top);
    y = figures(pen, &[("实得裸经验", row.raw, None), ("计分板经验", row.xp, None)], 2, top + S3) + S2;
    if let Some(e) = &v.estimate.value {
        pen.hairline(x, y, w);
        y = calculation(pen, row, e, y + S2);
    } else {
        let partial = b.mode != "pvp"
            || b.everyone().any(|p| p.is_bot() || p.ship.lesta || p.ship.stand_in.is_some())
            || panel.rows.len() != 24
            || panel.rows.iter().any(|r| r.targets.is_none() || r.spot.is_none() || r.hp.is_none() || r.xp.is_none() || r.raw.is_none());
        let why = if v.estimate.waiting {
            "正在算这局的经验…"
        } else if v.estimate.failed {
            "这笔账没核过，只看实得。拆分限 WG 15.11 的完整随机战。"
        } else if partial {
            "只推算资料齐全的 12 对 12 随机战。"
        } else if panel.packet.is_none() {
            "没找到能核对的原录像，这局只看实得。"
        } else {
            "本机没有可用的经验估算器。"
        };
        y = paragraph(pen, &t(why), x, y, w, (TEXT, 400, MUTE));
    }
    y += S3;
    pen.grow(card, y - top);

    let top = pen.heading(y, "3 · 逐舰明细", "");
    let total_hint = "合计经验只含该目标的直伤、侦察和击沉三项估算，未计上限和胜负加成。";
    if parts.is_some() {
        pen.say(Rect::new(x, y + S4, w, LH), "contribution", Words::Text(total_hint.into()), false, 0.0);
    }
    let card = pen.card(top);
    y = top + S2;
    let foe = |account| panel.rows.iter().any(|r| r.account == account && r.ally != row.ally);
    let targets = row.targets.as_ref().filter(|items| items.len() <= 12 && items.iter().all(|e| foe(e.account)));
    let quiet = (BODY, 400, MUTE);
    match targets {
        None => y = paragraph(pen, &t("逐舰明细缺失或未通过核对"), x, y + S1, w, quiet) + S1,
        Some(items) if items.is_empty() => y = paragraph(pen, &t("没有对敌伤害、侦察或击沉记录"), x, y + S1, w, quiet) + S1,
        Some(items) => {
            let heads = ["直接伤害", "侦察伤害", "占满血", "直伤经验", "侦察经验", "击沉经验", "合计经验"];
            let total_col = heads.len() - 1;
            let cols = if parts.is_some() { heads.len() } else { 3 };
            let min_w = heads[..cols].iter().map(|s| pen.width(s, HEADS) + S2).fold(76.0, f32::max);
            let table = w >= 148.0 + cols as f32 * min_w;
            let num = if table { ((w - 212.0) / cols as f32).clamp(min_w, min_w.max(100.0)) } else { w / 3.0 };
            let first = w - cols as f32 * num - S2;
            let edge = |k: usize| end - (cols - 1 - k) as f32 * num;
            // In compact rows the total sits beside the name, above two groups of three.
            let groups = if parts.is_some() { 2.0 } else { 1.0 };
            let height = if table { TABLE_ROW } else { LH + groups * (LH_NOTE + LH) + S3 };
            if table {
                let line = y + base(TABLE_ROW, TEXT);
                cell(pen, &t("目标舰"), x, line, first, Align::Left, HEADS);
                for (k, head) in heads[..cols].iter().enumerate() {
                    cell(pen, &t(head), edge(k), line, num - S1, Align::Right, HEADS);
                }
                if parts.is_some() {
                    pen.say(Rect::new(end - num, y, num, TABLE_ROW), "contribution", Words::Text(total_hint.into()), false, 0.0);
                }
                y += TABLE_ROW;
            }
            for (i, e) in items.iter().enumerate() {
                let mut label = name(b, e.account, pen.zh);
                if e.killed {
                    label = format!("{} · {label}", t("击沉"));
                }
                let xp = parts.and_then(|p| {
                    let slot = panel.rows.iter().position(|r| r.account == e.account)?;
                    p.by_target.get(slot)
                });
                let mut values = vec![number(Some(e.damage)), number(e.spot), pct(share(panel, e), 1)];
                if let Some(xp) = xp {
                    values.extend([xp.damage, xp.spotting, xp.kills, xp.total()].map(|n| format!("{:.1}", f64::from(n) / 10.0)));
                }
                let sum_ink = (TEXT, 600, INK);
                let hit = Hit::Contribution(Some(pick(e.account)));
                let rect = Rect::new(left, y, right - left, height);
                if v.hover == Some(hit) {
                    pen.fill(rect.x, rect.y, rect.w, rect.h, 0.0, HOVER);
                }
                if table || i > 0 {
                    pen.hairline(left, y, right - left);
                }
                if table {
                    let line = y + base(TABLE_ROW, TEXT);
                    cell(pen, &label, x, line, first, Align::Left, (TEXT, 600, SAY));
                    for (k, value) in values.iter().enumerate() {
                        let ink = if k == total_col { sum_ink } else { (TEXT, 400, INK) };
                        cell(pen, value, edge(k), line, num - S1, Align::Right, ink);
                    }
                } else {
                    let top = y + S3 / 2.0;
                    let line = top + base(LH, TEXT);
                    let mut room = w;
                    if let Some(total) = values.get(total_col) {
                        let sum = format!("{}  {total}", t("合计经验"));
                        let width = pen.wide(&sum, sum_ink);
                        cell(pen, &sum, end, line, w, Align::Right, sum_ink);
                        room -= width + S2;
                    }
                    cell(pen, &label, x, line, room, Align::Left, (TEXT, 600, SAY));
                    for (k, (head, value)) in heads[..total_col].iter().zip(&values).enumerate() {
                        let at = x + num * (k % 3) as f32;
                        let top = top + LH + (k / 3) as f32 * (LH_NOTE + LH);
                        cell(pen, &t(head), at, top + base(LH_NOTE, NOTE), num - S1, Align::Left, (NOTE, 400, MUTE));
                        cell(pen, value, at, top + LH_NOTE + base(LH, TEXT), num - S1, Align::Left, (TEXT, 400, INK));
                    }
                }
                pen.hit(rect, hit);
                pen.say(rect, "contribution", Words::Text("点击目标舰查看对方贡献".into()), false, 0.0);
                y = rect.bottom();
            }
        }
    }
    y += S2;
    pen.grow(card, y - top);

    Some(y)
}
