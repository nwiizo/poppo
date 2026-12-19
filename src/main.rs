#[cfg(target_os = "macos")]
mod app;
#[cfg(target_os = "macos")]
mod chime;
#[cfg(target_os = "macos")]
mod controls;
#[cfg(target_os = "macos")]
mod diagnostics;
#[cfg(target_os = "macos")]
mod login;
mod markdown;
#[cfg(target_os = "macos")]
mod page;
mod rex;
mod store;
mod timer;
#[cfg(target_os = "macos")]
mod updates;

use anyhow::Result;
use clap::{Parser, Subcommand};
use timer::{Action, Mode, Period, format_duration, format_time};

#[derive(clap::Args)]
struct ReportPeriod {
    /// 終了日で集計（ローカル日付 YYYY-MM-DD、終了分のみ）
    #[arg(long, conflicts_with_all=["started_ms","quarter"],value_parser=Period::date)]
    date: Option<Period>,
    /// 暦年の四半期で集計（YYYY-Q1 〜 YYYY-Q4、終了分のみ）
    #[arg(long, conflicts_with="started_ms",value_parser=Period::quarter)]
    quarter: Option<Period>,
}

impl ReportPeriod {
    fn selected(&self) -> Option<Period> {
        self.date.or(self.quarter)
    }
}

#[derive(Parser)]
#[command(version, about)]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    /// 保存された要確認とレビュー待ちを表示
    Handoff {
        #[arg(long, conflicts_with = "markdown")]
        json: bool,
        #[arg(long)]
        markdown: bool,
    },
    /// 診断ログの保存先を表示
    #[cfg(target_os = "macos")]
    Logs,
    /// Mac へのログイン時に Poppo を起動する設定を確認・変更
    #[cfg(target_os = "macos")]
    Login {
        #[arg(value_enum, default_value = "status")]
        action: login::Action,
    },
    #[command(flatten)]
    Timer(Action),
    /// タイマーの状態と再開メモを表示
    Status {
        #[arg(long)]
        json: bool,
        /// 現在の計測を Markdown で出力
        #[arg(long, conflicts_with = "json")]
        markdown: bool,
    },
    /// 日別・四半期別の記録と Rex セッションごとの稼働時間を表示
    Report {
        #[command(flatten)]
        period: ReportPeriod,
        #[arg(long)]
        json: bool,
        #[arg(long, conflicts_with = "json")]
        markdown: bool,
        /// 開始時刻で1件を選択（過去の記録も可）
        #[arg(long, requires = "markdown")]
        started_ms: Option<i64>,
    },
    /// 日別・四半期別または指定した計測を Markdown としてコピー
    #[cfg(target_os = "macos")]
    Copy {
        #[command(flatten)]
        period: ReportPeriod,
        #[arg(long)]
        started_ms: Option<i64>,
    },
    /// 集中・Flow・休憩中の稼働エージェントを今すぐ確認
    Scan,
    /// Rex のセッション一覧を JSON で表示
    Sessions,
    /// Rex の確認待ちと作業中のペインを JSON で表示（--session all で全セッション）
    Inbox {
        #[arg(short, long, conflicts_with_all = ["current", "last", "started_ms"])]
        session: Option<String>,
        /// 計測中の集中・Flow で稼働したエージェントの現在の報告
        #[arg(long, conflicts_with_all = ["last", "started_ms"])]
        current: bool,
        /// 直近に終了した集中・Flow のエージェントを確認
        #[arg(long, conflicts_with = "started_ms")]
        last: bool,
        /// 指定した集中・Flow のエージェントを確認
        #[arg(long)]
        started_ms: Option<i64>,
        /// 入力待ち・承認待ち・エラーだけを最終更新の古い順に表示
        #[arg(long)]
        pending: bool,
    },
    /// 指定セッション内の Rex ペインにフォーカスする
    Jump {
        #[arg(short, long)]
        session: String,
        block: String,
    },
}

fn main() -> Result<()> {
    let command = match Cli::parse().command {
        Some(cmd) => cmd,
        #[cfg(target_os = "macos")]
        None => return app::launch(),
        #[cfg(not(target_os = "macos"))]
        None => Command::Status {
            json: false,
            markdown: false,
        },
    };
    let settings = matches!(command, Command::Timer(Action::Settings { .. }));
    let report = matches!(command, Command::Report { .. });
    let report_period = match &command {
        Command::Report { period, .. } => period.selected(),
        _ => None,
    };
    let json = matches!(
        command,
        Command::Status { json: true, .. } | Command::Report { json: true, .. }
    );
    let action = match command {
        Command::Handoff { json, .. } => {
            let state = store::load()?.unwrap_or_default();
            if json {
                println!("{}", serde_json::to_string(&state.attention.handoff())?);
            } else {
                print!("{}", markdown::handoff(&state)?);
            }
            return Ok(());
        }
        #[cfg(target_os = "macos")]
        Command::Logs => {
            println!("{}", diagnostics::path()?.display());
            return Ok(());
        }
        #[cfg(target_os = "macos")]
        Command::Login { action } => {
            println!("{}", login::apply(action)?);
            return Ok(());
        }
        Command::Report {
            markdown: true,
            started_ms,
            ..
        } => {
            print!(
                "{}",
                markdown::export(markdown::Scope::report(started_ms, report_period))?
            );
            return Ok(());
        }
        Command::Status { markdown: true, .. } => {
            print!("{}", markdown::export(markdown::Scope::Current)?);
            return Ok(());
        }
        #[cfg(target_os = "macos")]
        Command::Copy { started_ms, period } => {
            return markdown::copy(started_ms, period.selected());
        }
        Command::Jump { session, block } => return rex::focus(&session, &block),
        Command::Sessions => {
            println!("{}", serde_json::to_string(&rex::sessions()?)?);
            return Ok(());
        }
        Command::Inbox {
            session,
            pending,
            current,
            last,
            started_ms,
        } => {
            let round = if current {
                Some(rex::Round::Current)
            } else if last {
                Some(rex::Round::Last)
            } else {
                started_ms.map(rex::Round::Started)
            };
            if let Some(round) = round {
                let mut report = rex::round_inbox(round)?;
                if pending {
                    report.inbox.retain_pending();
                }
                println!("{}", serde_json::to_string(&report)?);
                return Ok(());
            }
            let id = session
                .or_else(|| std::env::var("REX_BLOCK").ok())
                .ok_or_else(|| anyhow::anyhow!("Rex の外では --session を指定してください"))?;
            let mut inbox = rex::inbox(&id)?;
            if pending {
                inbox.retain_pending();
            }
            println!("{}", serde_json::to_string(&inbox)?);
            return Ok(());
        }
        Command::Timer(a) => Some(a),
        Command::Scan => {
            store::scan()?;
            None
        }
        _ => None,
    };
    let scan_at_start = matches!(
        action,
        Some(Action::Start { .. } | Action::Quick | Action::Toggle | Action::Resume)
    );
    let mut snapshot = store::update(action)?;
    if (scan_at_start || snapshot.expired)
        && snapshot.state.scope() != "off"
        && (snapshot.state.attention.awaiting
            || snapshot
                .state
                .timer
                .as_ref()
                .is_some_and(|t| t.tracking_since(snapshot.now).is_some()))
    {
        store::scan()?;
        snapshot = store::update(None)?;
    }
    let store::Snapshot {
        state,
        now,
        expired,
    } = snapshot;
    let lang = state.config.language;
    let history = || match report_period {
        Some(period) => state.report(period),
        None => state.today(now),
    };
    if settings {
        println!("{}", serde_json::to_string(&state.config)?);
        return Ok(());
    }
    if json {
        if report {
            println!("{}", serde_json::to_string(&history()?)?);
        } else {
            println!(
                "{}",
                serde_json::json!({
                    "timer":state.timer,"tasks":state.tasks,"note":state.note,
                    "minutes":state.focus_minutes(),"volume":state.sound_level(),"scope":state.scope(),
                    "selected":state.selection(),"now":now,"language":lang,
                    "active":state.timer.as_ref().and_then(|t|t.active(now)),
                    "remote_active":state.timer.as_ref().and_then(|t|t.remote_active(now)),
                    "ongoing":state.ongoing,
                    "attention":state.attention.handoff(),
                    "clock":state.timer.as_ref().map(|t|t.clock(now))
                })
            );
        }
        return Ok(());
    }
    if expired {
        println!("{}", lang.pick("時間になりました", "Time is up"));
    }
    if report {
        let day = history()?;
        println!(
            "{}  {} {}  {} {}  {} {}  {} {}",
            report_period.map_or_else(|| lang.pick("本日", "Today").to_string(), |d| d.to_string()),
            Mode::Focus.label(lang),
            format_duration(day.totals.focus_ms),
            Mode::Review.label(lang),
            format_duration(day.totals.review_ms),
            Mode::Break.label(lang),
            format_duration(day.totals.break_ms),
            lang.pick("完走", "Completed"),
            day.totals.completed
        );
        for line in day.workload.lines(lang) {
            println!("{line}");
        }
        if !day.sessions.is_empty() {
            println!(
                "{}",
                lang.pick("Rex セッション別の稼働時間", "Active time by Rex session")
            );
            for session in &day.sessions {
                println!(
                    "  {}  {}  [{}]",
                    session.duration(lang),
                    session.name,
                    session.session_id
                );
            }
        }
        if day.sessions_incomplete {
            println!(
                "{}",
                lang.pick(
                    "一部の稼働時間を取得できませんでした。",
                    "Some activity could not be measured."
                )
            );
        }
        for e in day.entries {
            println!(
                "{}  {}  {}{}",
                format_time(e.elapsed_ms),
                e.mode.label(lang),
                e.task,
                if e.stopped_idle {
                    format!(
                        "  {} ({})",
                        lang.pick("自動停止", "Auto-stopped"),
                        e.timeline.coverage(&e.agents, lang)
                    )
                } else {
                    String::new()
                }
            );
            if let Some(origin) = &e.timeline.origin {
                println!("  {}", origin.label(&e.agents, lang));
            }
            if matches!(e.mode, Mode::Focus | Mode::Flow) {
                println!("  Rex  {}", e.agents.summary(lang));
            }
        }
        return Ok(());
    }
    if let Some(t) = state.timer {
        let paused = if t.since_ms.is_none() {
            lang.pick("一時停止 ", "Paused ")
        } else {
            ""
        };
        println!(
            "{paused}{}  {}  {}",
            t.mode.label(lang),
            t.clock(now),
            t.task
        );
        if matches!(t.mode, Mode::Focus | Mode::Flow) {
            let mut count = t
                .active(now)
                .map(|n| format!("{} {n} · ", lang.pick("稼働", "Active")))
                .unwrap_or_default();
            if let Some(n @ 1..) = t.remote_active(now) {
                count.push_str(&format!("{} {n} · ", lang.pick("うちリモート", "Remote")));
            }
            if !t.agents.unavailable_hosts.is_empty() {
                count.push_str(&format!(
                    "{} {} · ",
                    lang.pick("一部取得不可", "Incomplete"),
                    t.agents.unavailable_hosts.join(", ")
                ));
            }
            println!("  Rex  {count}{}", t.agents.summary(lang));
        }
    } else if state.attention.awaiting {
        let message = if state.attention.incomplete {
            lang.pick("稼働状況は未確認 · 再確認中", "Activity unknown · Retrying")
        } else {
            lang.pick("Rex の稼働待ち", "Waiting for Rex activity")
        };
        println!("Poppo  {message}");
    } else {
        println!("Poppo  {}", lang.pick("待機中", "Ready"));
    }
    if !state.note.is_empty() {
        println!("{}  {}", lang.pick("再開メモ", "Next"), state.note);
    }
    Ok(())
}

#[cfg(all(test, target_os = "macos"))]
mod quint;
