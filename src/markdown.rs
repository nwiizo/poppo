use crate::{
    store,
    timer::{
        Agents, Entry, Lang, Mode, Period, State, Timeline, Timer, Working, format_duration,
        format_time, local_date,
    },
};
use anyhow::{Context, Result};
use jiff::{Timestamp, tz::TimeZone};
use std::fmt::Write;

pub enum Scope {
    Today,
    Period(Period),
    Current,
    Session(i64),
}

impl Scope {
    pub fn report(started_ms: Option<i64>, period: Option<Period>) -> Self {
        started_ms.map_or_else(|| period.map_or(Self::Today, Self::Period), Self::Session)
    }
}

pub fn export(scope: Scope) -> Result<String> {
    let snapshot = store::update(None)?;
    render(&snapshot.state, snapshot.now, scope)
}

#[cfg(target_os = "macos")]
pub fn copy(started_ms: Option<i64>, period: Option<Period>) -> Result<()> {
    let text = export(Scope::report(started_ms, period))?;
    write_text(&objc2_app_kit::NSPasteboard::generalPasteboard(), &text)
}

#[cfg(target_os = "macos")]
pub fn copy_handoff(state: &State) -> Result<()> {
    write_text(
        &objc2_app_kit::NSPasteboard::generalPasteboard(),
        &handoff(state)?,
    )
}

#[cfg(target_os = "macos")]
fn write_text(board: &objc2_app_kit::NSPasteboard, text: &str) -> Result<()> {
    use objc2_foundation::NSString;
    board.clearContents();
    anyhow::ensure!(
        board.setString_forType(
            &NSString::from_str(text),
            &NSString::from_str("public.utf8-plain-text")
        ),
        "クリップボードに書き込めません"
    );
    Ok(())
}

// Rex names are plain text, even when a title looks like Markdown or HTML.
fn plain(value: &str) -> String {
    let mut escaped = String::new();
    for c in value.chars() {
        match c {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '\\' | '|' | '*' | '_' | '[' | ']' | '`' | '~' => {
                escaped.push('\\');
                escaped.push(c);
            }
            c if c.is_control() => escaped.push(' '),
            _ => escaped.push(c),
        }
    }
    escaped
}

pub fn handoff(state: &State) -> Result<String> {
    let mut out = String::new();
    let lang = state.config.language;
    let q = &state.attention;
    for unknown in [false, true] {
        writeln!(
            out,
            "## {}",
            if unknown {
                lang.pick("未確認", "Unconfirmed")
            } else {
                lang.pick("要確認", "Pending")
            }
        )?;
        for row in q.pending.iter().filter(|p| p.actor.unknown == unknown) {
            writeln!(
                out,
                "- {} · {} · {}",
                row.kind.label(lang),
                plain(&row.actor.label()),
                local(row.since_ms, "%Y-%m-%d %H:%M")?
            )?;
        }
        if unknown {
            for actor in q.active.iter().filter(|a| a.unknown) {
                writeln!(out, "- {}", plain(&actor.label()))?;
            }
        }
        writeln!(out)?;
    }
    writeln!(out, "## {}", lang.pick("レビュー待ち", "To review"))?;
    for row in &q.reviews {
        writeln!(
            out,
            "- #{} · {} · {}",
            row.id,
            plain(&row.actor.label()),
            local(row.completed_ms, "%Y-%m-%d %H:%M")?
        )?;
        if let Some(url) = &row.evidence
            && crate::timer::valid_link(url)
        {
            writeln!(out, "  - <{url}>")?;
        }
    }
    Ok(out)
}

fn local(ms: i64, pattern: &str) -> Result<String> {
    Ok(Timestamp::from_millisecond(ms)?
        .to_zoned(TimeZone::system())
        .strftime(pattern)
        .to_string())
}

fn time(ms: i64) -> Result<String> {
    local(ms, "%H:%M:%S")
}

pub(crate) fn render(state: &State, now: i64, scope: Scope) -> Result<String> {
    let lang = state.config.language;
    let mut out = String::new();
    let current = state.timer.as_ref();
    let mut period = Period::Day(local_date(now)?);
    match scope {
        Scope::Current => match current {
            Some(t) => live(&mut out, t, now, lang)?,
            None => writeln!(out, "{}", lang.pick("待機中", "Ready"))?,
        },
        Scope::Session(id) => {
            if let Some(t) = current.filter(|t| t.started_ms == id) {
                live(&mut out, t, now, lang)?;
            } else {
                let e = state
                    .history
                    .iter()
                    .rev()
                    .find(|e| e.start() == id)
                    .context("該当する計測がありません")?;
                finished(&mut out, e, lang)?;
            }
            period = Period::Day(local_date(id)?);
        }
        Scope::Today | Scope::Period(_) => {
            if let Scope::Period(p) = scope {
                period = p;
            }
            let day = state.report(period)?;
            writeln!(
                out,
                "**{}** · {} {} · {} {} · {} {} · {} {}",
                lang.pick("終了分", "Finished sessions"),
                Mode::Focus.label(lang),
                format_duration(day.totals.focus_ms),
                Mode::Review.label(lang),
                format_duration(day.totals.review_ms),
                Mode::Break.label(lang),
                format_duration(day.totals.break_ms),
                lang.pick("完走", "Completed"),
                day.totals.completed
            )?;
            let workload = day.workload.lines(lang);
            if !workload.is_empty() {
                writeln!(
                    out,
                    "\n## {}\n",
                    lang.pick(
                        "同時稼働数と確認待ち時間",
                        "Time waiting by active agent count"
                    )
                )?;
                for line in workload {
                    writeln!(out, "- {line}")?;
                }
            }
            if !day.sessions.is_empty() {
                writeln!(
                    out,
                    "\n## {}\n",
                    lang.pick("Rex セッション別の稼働時間", "Active time by Rex session")
                )?;
                for session in &day.sessions {
                    writeln!(
                        out,
                        "- {} · {} · {}",
                        plain(session.name),
                        plain(session.session_id),
                        session.duration(lang)
                    )?;
                }
            }
            if day.sessions_incomplete {
                writeln!(
                    out,
                    "\n{}",
                    lang.pick(
                        "一部の稼働時間を取得できませんでした。",
                        "Some activity could not be measured."
                    )
                )?;
            }
            if let Some(t) = current.filter(|_| matches!(scope, Scope::Today)) {
                live(&mut out, t, now, lang)?;
            }
            for e in day.entries {
                finished(&mut out, e, lang)?;
            }
        }
    }
    Ok(format!("# Poppo · {}\n\n{}\n", period, out.trim()))
}

fn live(out: &mut String, t: &Timer, now: i64, lang: Lang) -> Result<()> {
    let status = if t.since_ms.is_none() {
        lang.pick("一時停止中", "Paused")
    } else {
        lang.pick("計測中", "Running")
    };
    writeln!(
        out,
        "\n## {} · {} · {}\n\n**{}** · {} {}",
        time(t.started_ms)?,
        t.mode.label(lang),
        status,
        plain(&t.task),
        lang.pick("経過", "Elapsed"),
        format_time(t.elapsed(now))
    )?;
    timeline(out, &t.timeline, &t.agents, lang, now)?;
    if let Some(n) = t.active(now) {
        writeln!(out, "- {} {n}", lang.pick("稼働中", "Active"))?;
        if let Some(count @ 1..) = t.remote_active(now) {
            writeln!(out, "- {} {count}", lang.pick("うちリモート", "Remote"))?;
        }
    }
    if matches!(t.mode, Mode::Focus | Mode::Flow) {
        agents(out, &t.agents, &t.timeline, lang)?;
    }
    Ok(())
}

fn finished(out: &mut String, e: &Entry, lang: Lang) -> Result<()> {
    let status = if e.stopped_idle {
        lang.pick("完走・自動停止", "Completed · Auto-stopped")
    } else if e.manual {
        lang.pick("手動完走", "Marked complete")
    } else if e.completed {
        lang.pick("完了", "Completed")
    } else if e.mode == Mode::Flow {
        lang.pick("終了", "Finished")
    } else {
        lang.pick("途中終了", "Ended early")
    };
    writeln!(
        out,
        "\n## {} – {} · {} · {}\n\n**{}** · {} {}",
        time(e.start())?,
        time(e.ended_ms)?,
        e.mode.label(lang),
        status,
        plain(&e.task),
        lang.pick("実測", "Elapsed"),
        format_time(e.elapsed_ms)
    )?;
    timeline(out, &e.timeline, &e.agents, lang, e.ended_ms)?;
    if matches!(e.mode, Mode::Focus | Mode::Flow) {
        agents(out, &e.agents, &e.timeline, lang)?;
    }
    Ok(())
}

fn timeline(out: &mut String, t: &Timeline, a: &Agents, lang: Lang, now: i64) -> Result<()> {
    if let Some(origin) = &t.origin {
        writeln!(out, "- {}", plain(&origin.label(a, lang)))?;
    }
    let range = |start: i64, end: Option<i64>| -> Result<String> {
        let until = match end {
            Some(end) => time(end)?,
            None => lang.pick("継続中", "Ongoing").into(),
        };
        Ok(format!(
            "{} – {} ({})",
            time(start)?,
            until,
            format_time((end.unwrap_or(now) - start).max(0))
        ))
    };
    if !t.pauses.is_empty() {
        let total = t
            .pauses
            .iter()
            .map(|p| (p.ended_ms.unwrap_or(now) - p.started_ms).max(0))
            .sum();
        writeln!(
            out,
            "- {} {}{} · {}",
            lang.pick("一時停止", "Pauses"),
            t.pauses.len(),
            lang.pick("回", ""),
            format_time(total)
        )?;
    }
    for p in &t.pauses {
        writeln!(out, "  - {}", range(p.started_ms, p.ended_ms)?)?;
    }
    for wait in &t.waits {
        let name = a
            .work_name(&wait.work)
            .or_else(|| a.sessions.get(&wait.work.session_id))
            .unwrap_or(&wait.work.block_id);
        let result = if wait.resolved {
            lang.pick("解消", "Resolved")
        } else if wait.ended_ms.is_some() {
            lang.pick("解消未確認", "Resolution unknown")
        } else {
            lang.pick("未解消", "Pending")
        };
        writeln!(
            out,
            "- {} · {} · {} · {} · {}",
            wait.kind.label(lang),
            plain(&wait.work.app),
            plain(name),
            range(wait.work.at_ms, wait.ended_ms)?,
            result
        )?;
    }
    for gap in &t.gaps {
        let host = if gap.host.is_empty() {
            lang.pick("このMac", "This Mac")
        } else {
            &gap.host
        };
        writeln!(
            out,
            "- {} · {} · {}",
            lang.pick("未観測", "Not observed"),
            plain(host),
            range(gap.interval.started_ms, gap.interval.ended_ms)?
        )?;
    }
    Ok(())
}

fn agents(out: &mut String, a: &Agents, timeline: &Timeline, lang: Lang) -> Result<()> {
    if let Some(counts) = a.count_label(lang) {
        writeln!(out, "- {counts}")?;
    }
    if !a.unavailable_hosts.is_empty() {
        writeln!(
            out,
            "- {} {}",
            lang.pick("一部取得不可", "Incomplete"),
            plain(&a.unavailable_hosts.join(", "))
        )?;
    }
    if a.missed {
        writeln!(
            out,
            "- {}",
            lang.pick("Rex の取得失敗あり", "Incomplete Rex observations")
        )?;
    }
    if a.working.is_empty() {
        let status = timeline.coverage(a, lang);
        writeln!(out, "- Rex · {status}")?;
        return Ok(());
    }
    let parallel = a.parallel.as_ref().filter(|p| !p.runs.is_empty());
    if let Some(p) = parallel {
        writeln!(
            out,
            "- {} {} · {} {}",
            lang.pick("最大並列", "Peak"),
            p.peak,
            lang.pick("並列時間", "Overlap"),
            format_time(p.overlap_ms)
        )?;
    }
    writeln!(
        out,
        "\n| {} | {} | {} | {} |\n| --- | --- | --- | --- |",
        lang.pick("観測時刻", "Observed"),
        lang.pick("エージェント", "Agent"),
        lang.pick("セッション / ペイン", "Session / Pane"),
        lang.pick("作業名・タイトル", "Work / Title")
    )?;
    if let Some(p) = parallel {
        for run in &p.runs {
            let w = &run.work;
            let end = run.ended_ms.unwrap_or(p.as_of_ms);
            let mut interval = format!(
                "{} – {} ({})",
                time(w.at_ms)?,
                time(end)?,
                format_time((end - w.at_ms).max(0))
            );
            if let Some(span) = &run.span {
                write!(
                    interval,
                    " · {} {} ({})",
                    span.rounds,
                    lang.pick("回継続", "rounds"),
                    format_time((end - span.since_ms).max(0))
                )?;
            }
            agent_row(out, a, w, &interval)?;
        }
    }
    for w in a.unmeasured() {
        agent_row(out, a, w, &time(w.at_ms)?)?;
    }
    Ok(())
}

fn agent_row(out: &mut String, a: &Agents, w: &Working, interval: &str) -> Result<()> {
    let session = a.sessions.get(&w.session_id).unwrap_or(&w.session_id);
    let pane = a.panes.get(&w.block_id).unwrap_or(&w.block_id);
    let mut titles = Vec::new();
    for title in [
        a.names.get(&w.block_id),
        a.titles.get(&w.block_id),
        Some(&w.title),
    ]
    .into_iter()
    .flatten()
    {
        if !title.is_empty() && !titles.contains(&title.as_str()) {
            titles.push(title.as_str())
        }
    }
    let agent = if w.record_id.is_empty() {
        w.app.clone()
    } else {
        format!("{} / {}", w.app, w.record_id)
    };
    writeln!(
        out,
        "| {interval} | {} | {} / {} | {} |",
        plain(&agent),
        plain(session),
        plain(pane),
        plain(&titles.join(" · "))
    )?;
    Ok(())
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;
    use objc2_app_kit::NSPasteboard;
    use objc2_foundation::NSString;

    #[test]
    fn markdown_round_trips_on_an_isolated_pasteboard() {
        let board = NSPasteboard::pasteboardWithUniqueName();
        let text = render(&State::default(), 1000, Scope::Today).unwrap();
        write_text(&board, &text).unwrap();
        let pasted = board
            .stringForType(&NSString::from_str("public.utf8-plain-text"))
            .unwrap();
        assert_eq!(pasted.to_string(), text);
        board.clearContents();
    }
}
