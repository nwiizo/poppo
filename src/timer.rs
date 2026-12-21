use anyhow::{Result, bail, ensure};
use clap::Subcommand;
use jiff::{Timestamp, civil::Date, tz::TimeZone};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
mod attention;
mod history;
mod workload;
pub use attention::valid_link;
#[cfg(test)]
mod attention_tests;
mod ongoing;
mod parallel;
mod timeline;
pub use history::{Period, Report, format_duration};
use ongoing::Ongoing;
pub use parallel::{Parallel, Source};
pub use timeline::{Origin, OriginKind, ReportState, Timeline};

#[derive(Debug, Copy, Clone, Default, PartialEq, Eq, clap::ValueEnum, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Lang {
    #[default]
    Ja,
    En,
}

impl Lang {
    pub fn pick(self, ja: &'static str, en: &'static str) -> &'static str {
        match self {
            Self::Ja => ja,
            Self::En => en,
        }
    }
}

#[derive(Debug, Subcommand, Deserialize)]
#[serde(tag = "op", rename_all = "lowercase")]
pub enum Action {
    /// 集中・休憩の分数と長い休憩の間隔を変更、または現在値を表示
    Settings {
        #[arg(long)]
        focus: Option<u16>,
        #[arg(long)]
        short: Option<u16>,
        #[arg(long)]
        long: Option<u16>,
        #[arg(long)]
        every: Option<u16>,
        /// 休憩終了後に次の集中を自動開始
        #[arg(long)]
        auto_focus: Option<bool>,
        /// 待機中、Rex のエージェント起動・稼働で集中を開始
        #[arg(long)]
        auto_start: Option<bool>,
        /// 集中中に Rex の稼働記録がなければ、時間切れで待機に戻る
        #[arg(long)]
        stop_if_idle: Option<bool>,
        /// 休憩明けは Working を確認するまで待機
        #[arg(long)]
        resume_on_work: Option<bool>,
        /// 並列稼働の目安（0でオフ）
        #[arg(long)]
        parallel_limit: Option<u16>,
        /// 継続稼働の目安（分、0でオフ）
        #[arg(long)]
        long_run_minutes: Option<u16>,
    },
    /// 今回の集中・Flow だけ稼働表示を隠す
    Quiet {
        #[arg(value_enum)]
        mode: QuietMode,
    },
    /// レビュー済みにして待ち一覧から外す
    Reviewed { id: u64 },
    /// 完了した作業に検証結果の HTTPS リンクを添付
    Evidence { id: u64, url: String },
    /// 表示言語 / Display language
    Language { language: Lang },
    /// 集中・Flow の秒針音の音量を設定（0 で消音）
    Sound {
        volume: u8,
        // Keep "sound 0 --breaks" compatible with existing shortcuts.
        #[arg(long, hide = true)]
        #[serde(default)]
        breaks: bool,
    },
    /// エージェントの計測範囲を指定（all、off、または session:...）
    Track { scope: String },
    /// 1回の記録だけにペインの作業名を付ける（Rex の名前は変更しない）
    Label {
        #[arg(long)]
        started_ms: i64,
        #[arg(long)]
        block: String,
        name: String,
    },
    /// 右クリックから開始するタスクと分数を選択
    Select {
        task: String,
        #[arg(short, long)]
        minutes: Option<u16>,
    },
    /// 選択中のタスクで集中を開始
    Quick,
    /// メニューバーの右クリックと同じ開始・一時停止・再開
    Toggle,
    /// 作業名を Rex から自動で付ける
    Auto,
    /// タスクを登録する、または見積もりを変更する
    Task {
        task: String,
        #[arg(short, long, default_value_t = 0)]
        estimate: u16,
    },
    /// タスクを完了（--undo で未完了に戻す）
    Done {
        task: String,
        #[arg(long)]
        #[serde(default)]
        undo: bool,
    },
    /// 集中を開始（通常は25分）
    Start {
        task: Option<String>,
        #[arg(short, long, conflicts_with = "flow")]
        minutes: Option<u16>,
        #[arg(long)]
        #[serde(default)]
        flow: bool,
    },
    /// レビューを開始
    Review {
        task: Option<String>,
        #[arg(short, long)]
        minutes: Option<u16>,
    },
    /// 指定した集中・Flow を終了し、実測時間を残してレビューへ切替
    SwitchReview { started_ms: i64 },
    /// 休憩を開始（通常は5分、長い休憩は15分）
    Break {
        #[arg(long, conflicts_with = "minutes")]
        #[serde(default)]
        long: bool,
        #[arg(short, long)]
        minutes: Option<u16>,
    },
    /// 計測を一時停止
    Pause,
    /// 計測を再開
    Resume,
    /// 次に取りかかることを記録
    Note { text: String },
    /// 実測時間のまま完走として保存
    Complete,
    /// 計測を終了し、ここまでの実績を残す
    Stop {
        #[arg(long)]
        note: Option<String>,
    },
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum Mode {
    Focus,
    Flow,
    Review,
    Break,
}

#[derive(Debug, Clone, Copy, Deserialize, clap::ValueEnum)]
#[serde(rename_all = "lowercase")]
pub enum QuietMode {
    On,
    Off,
}

impl Mode {
    pub fn label(self, lang: Lang) -> &'static str {
        match self {
            Self::Focus => lang.pick("集中", "Focus"),
            Self::Flow => "Flow",
            Self::Review => lang.pick("レビュー", "Review"),
            Self::Break => lang.pick("休憩", "Break"),
        }
    }
}

#[derive(Serialize, Deserialize)]
pub struct Timer {
    #[serde(default)]
    pub quiet: bool,
    #[serde(default)]
    pub timeline: Timeline,
    #[serde(default)]
    pub long_break: bool,
    #[serde(default)]
    pub started_ms: i64,
    #[serde(default)]
    automatic: bool,
    #[serde(default)]
    pub agents: Agents,
    pub mode: Mode,
    pub task: String,
    pub limit_ms: Option<i64>,
    pub since_ms: Option<i64>,
    saved_ms: i64,
}

impl Timer {
    pub fn active(&self, now: i64) -> Option<usize> {
        self.tracking_since(now)?;
        self.agents
            .parallel
            .as_ref()
            .filter(|p| !p.incomplete && !p.stale(now))
            .map(Parallel::active)
    }

    pub fn remote_active(&self, now: i64) -> Option<usize> {
        self.active(now)?;
        Some(
            self.agents
                .parallel
                .as_ref()?
                .runs
                .iter()
                .filter(|run| run.ended_ms.is_none() && run.work.session_id.contains('@'))
                .count(),
        )
    }

    pub fn merge(&mut self, sample: Agents, source: Source, now: i64) -> bool {
        let original = self.agents.clone();
        // A late scan can be the only evidence of a short job. Keep its
        // observations, but never let it undo a newer event or host status.
        let late = matches!(source, Source::Snapshot(start)
            if self.agents.parallel.as_ref().is_some_and(|p| start < p.as_of_ms));
        if !late {
            self.timeline.observe(&self.agents, &sample, &source, now);
            if matches!(source, Source::Snapshot(_)) {
                self.agents
                    .unavailable_hosts
                    .clone_from(&sample.unavailable_hosts);
            }
            self.agents.reconcile(&sample, source, now);
        }
        self.agents.working.extend(sample.working);
        self.agents.sessions.extend(sample.sessions);
        for (id, name) in sample.panes {
            let pane = self.agents.panes.entry(id).or_default();
            if pane.is_empty() || pane == "shell" {
                *pane = name;
            }
        }
        for (id, title) in sample.titles {
            self.agents.titles.entry(id).or_insert(title);
        }
        self.agents.observed |= sample.observed;
        self.agents.missed |= sample.missed;
        if self.agents == original {
            return false;
        }
        if self.automatic
            && let Some(title) = self.agents.title()
        {
            self.task = title;
        }
        true
    }
    pub fn tracking_since(&self, now: i64) -> Option<i64> {
        if !matches!(self.mode, Mode::Focus | Mode::Flow) {
            return None;
        }
        self.running_since(now)
    }
    fn running_since(&self, now: i64) -> Option<i64> {
        if self.limit_ms.is_some_and(|ms| self.elapsed(now) >= ms) {
            return None;
        }
        self.since_ms
    }
    pub fn elapsed(&self, now: i64) -> i64 {
        let running = self
            .since_ms
            .map_or(0, |start| now.saturating_sub(start).max(0));
        self.saved_ms.saturating_add(running)
    }

    pub fn deadline(&self) -> Option<i64> {
        self.since_ms?
            .checked_add(self.limit_ms?.saturating_sub(self.saved_ms))
    }

    pub fn clock(&self, now: i64) -> String {
        let elapsed = self.elapsed(now);
        match self.limit_ms {
            Some(limit) => format_time((limit - elapsed).max(0).saturating_add(999)),
            None => format_time(elapsed),
        }
    }
}

pub fn format_time(ms: i64) -> String {
    let seconds = ms / 1000;
    format!("{:02}:{:02}", seconds / 60, seconds % 60)
}

#[derive(Serialize, Deserialize)]
pub struct Entry {
    #[serde(default)]
    pub timeline: Timeline,
    #[serde(default)]
    pub manual: bool,
    #[serde(default)]
    pub stopped_idle: bool,
    #[serde(default)]
    pub started_ms: i64,
    #[serde(default)]
    pub agents: Agents,
    pub mode: Mode,
    pub task: String,
    pub elapsed_ms: i64,
    pub ended_ms: i64,
    pub completed: bool,
}

impl Entry {
    pub fn start(&self) -> i64 {
        if self.started_ms == 0 {
            self.ended_ms.saturating_sub(self.elapsed_ms)
        } else {
            self.started_ms
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Working {
    pub at_ms: i64,
    pub session_id: String,
    pub block_id: String,
    pub record_id: String,
    pub app: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub title: String,
}

#[derive(Default, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Agents {
    // Only the differences that concern this timer are persisted.
    #[serde(skip)]
    pub reports: Vec<(Working, ReportState)>,
    #[serde(skip)]
    pub local_only: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub unavailable_hosts: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parallel: Option<Parallel>,
    pub working: BTreeSet<Working>,
    pub sessions: BTreeMap<String, String>,
    pub panes: BTreeMap<String, String>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub titles: BTreeMap<String, String>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub names: BTreeMap<String, String>,
    pub observed: bool,
    pub missed: bool,
}

impl Agents {
    pub fn work_name<'a>(&'a self, w: &'a Working) -> Option<&'a String> {
        self.names
            .get(&w.block_id)
            .or_else(|| self.titles.get(&w.block_id))
            .or_else(|| (!w.title.is_empty()).then_some(&w.title))
            .or_else(|| {
                self.panes
                    .get(&w.block_id)
                    .filter(|name| name.as_str() != "shell")
            })
    }

    fn label(
        &mut self,
        block: String,
        name: String,
        task: &mut String,
        automatic: bool,
    ) -> Result<()> {
        ensure!(
            self.working.iter().any(|w| w.block_id == block),
            "この記録に対象のペインがありません"
        );
        validate(&name, None)?;
        self.names.insert(block, name.trim().to_owned());
        if automatic && let Some(title) = self.title() {
            *task = title;
        }
        Ok(())
    }

    fn title(&self) -> Option<String> {
        if self.working.is_empty() {
            return None;
        }
        let labels: BTreeSet<_> = self
            .working
            .iter()
            .map(|w| {
                let name = self.work_name(w);
                let mut parts = vec![w.app.as_str()];
                if let Some(session) = self.sessions.get(&w.session_id) {
                    parts.push(session);
                }
                if let Some(name) = name
                    && !parts.contains(&name.as_str())
                {
                    parts.insert(0, name);
                }
                parts.join(" · ")
            })
            .collect();
        Some(
            labels
                .into_iter()
                .collect::<Vec<_>>()
                .join(" / ")
                .chars()
                .take(240)
                .collect(),
        )
    }

    pub fn summary(&self, lang: Lang) -> String {
        let mut text = if !self.working.is_empty() {
            self.working
                .iter()
                .map(|w| {
                    let session = self.sessions.get(&w.session_id).unwrap_or(&w.session_id);
                    let pane = self.panes.get(&w.block_id).map_or("", String::as_str);
                    let title = self.titles.get(&w.block_id).map_or("", String::as_str);
                    let name = self.names.get(&w.block_id).map_or("", String::as_str);
                    let mut names = Vec::new();
                    for name in [name, pane, title, w.title.as_str()] {
                        if !name.is_empty() && !names.contains(&name) {
                            names.push(name);
                        }
                    }
                    let pane = names.join(" · ");
                    let time = Timestamp::from_millisecond(w.at_ms)
                        .map(|t| {
                            t.to_zoned(TimeZone::system())
                                .strftime("%H:%M:%S")
                                .to_string()
                        })
                        .unwrap_or_default();
                    format!(
                        "\n    {time}  {}  {session}  {pane}  {}  {}",
                        w.app, w.block_id, w.record_id
                    )
                })
                .collect::<String>()
        } else if self.observed {
            lang.pick("稼働検出なし", "No Working records").into()
        } else {
            lang.pick("未観測", "Not observed").into()
        };
        if self.missed {
            text.push_str(lang.pick("（取得失敗あり）", " (incomplete)"));
        }
        if let Some(p) = &self.parallel
            && p.peak > 0
        {
            text.insert_str(
                0,
                &format!(
                    "{} {} · {} {}",
                    lang.pick("最大", "Peak"),
                    p.peak,
                    lang.pick("並列", "Overlap"),
                    format_time(p.overlap_ms)
                ),
            );
        }
        if let Some(count) = self.count_label(lang) {
            text.insert_str(0, &format!("{count} · "));
        }
        text
    }
}

impl Report<'_> {
    fn long_break_due(&self, config: &Config) -> bool {
        self.totals.completed > 0
            && self
                .totals
                .completed
                .is_multiple_of(usize::from(config.long_break_every))
    }
}

#[derive(Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub language: Lang,
    pub volume: u8,
    pub break_volume: u8,
    pub scope: String,
    pub focus_minutes: u16,
    pub short_break_minutes: u16,
    pub long_break_minutes: u16,
    pub long_break_every: u16,
    pub auto_focus: bool,
    pub auto_start: bool,
    pub stop_if_idle: bool,
    pub resume_on_work: bool,
    pub parallel_limit: u16,
    pub long_run_minutes: u16,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            language: Lang::Ja,
            volume: 30,
            break_volume: 0,
            scope: "all".into(),
            focus_minutes: 25,
            short_break_minutes: 5,
            long_break_minutes: 15,
            long_break_every: 5,
            auto_focus: true,
            auto_start: false,
            stop_if_idle: false,
            resume_on_work: false,
            parallel_limit: 0,
            long_run_minutes: 0,
        }
    }
}

impl Config {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.parallel_limit <= 100 && self.long_run_minutes <= 1440,
            "parallel limit 0–100, long run 0–1440 min"
        );
        ensure!(self.volume <= 100, "volume must be 0–100");
        ensure!(self.break_volume <= 100, "break_volume must be 0–100");
        for (field, minutes) in [
            ("focus_minutes", self.focus_minutes),
            ("short_break_minutes", self.short_break_minutes),
            ("long_break_minutes", self.long_break_minutes),
        ] {
            ensure!((1..=180).contains(&minutes), "{field} must be 1–180");
        }
        ensure!(
            (1..=12).contains(&self.long_break_every),
            "long_break_every must be 1–12"
        );
        ensure!(
            matches!(self.scope.as_str(), "off" | "all") || crate::rex::valid_session(&self.scope),
            "scope must be all, off or session:…"
        );
        Ok(())
    }
}

enum Finish {
    Early,
    Manual,
    Deadline,
}

#[derive(Default, Serialize, Deserialize)]
pub struct State {
    #[serde(default)]
    pub attention: attention::Attention,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ongoing: Option<Ongoing>,
    #[serde(flatten, with = "saved_config")]
    pub config: Config,
    #[serde(default)]
    selected: String,
    #[serde(default)]
    pub tasks: Vec<Task>,
    pub timer: Option<Timer>,
    pub note: String,
    pub history: Vec<Entry>,
}

mod saved_config;

#[derive(Serialize, Deserialize)]
pub struct Task {
    pub name: String,
    pub estimate: u16,
    pub done: bool,
}

impl State {
    // Early builds stored an automatically created placeholder as a selection.
    // Preserve timings and only use activity recorded in that same interval.
    pub fn migrate_free_task(&mut self) -> bool {
        const FREE: &str = "フリータスク";
        let mut changed = false;
        if self.selected == FREE {
            self.selected.clear();
            changed = true;
        }
        let count = self.tasks.len();
        self.tasks
            .retain(|t| t.name != FREE || t.done || t.estimate != 0);
        let fallback = self
            .config
            .language
            .pick("Working 未記録", "No Working data");
        if let Some(t) = &mut self.timer
            && t.task == FREE
        {
            t.automatic = true;
            t.task = t.agents.title().unwrap_or_else(|| fallback.into());
            changed = true;
        }
        for e in &mut self.history {
            if e.task == FREE {
                e.task = e.agents.title().unwrap_or_else(|| fallback.into());
                changed = true;
            }
        }
        changed || self.tasks.len() != count
    }

    pub fn sound_level(&self) -> u8 {
        self.config.volume
    }
    pub fn scope(&self) -> &str {
        &self.config.scope
    }
    #[cfg(target_os = "macos")]
    pub fn start_for_agent(
        &mut self,
        session: &str,
        reported: Option<i64>,
        now: i64,
    ) -> Result<bool> {
        if self.timer.is_some()
            || self.attention.awaiting
            || !self.config.auto_start
            || self.scope() == "off"
            || (self.scope() != "all" && self.scope() != session)
            || reported.is_some_and(|ms| ms <= self.history.last().map_or(0, |e| e.ended_ms))
        {
            return Ok(false);
        }
        self.apply(Action::Quick, now)?;
        Ok(true)
    }

    pub fn focus_minutes(&self) -> u16 {
        self.config.focus_minutes
    }
    pub fn selection(&self) -> Option<&str> {
        (!self.selected.is_empty()).then_some(&self.selected)
    }

    fn select(&mut self, task: &str, minutes: Option<u16>) -> Result<()> {
        ensure!(
            self.timer.is_none(),
            "タイマーを終了してからタスクを選択してください"
        );
        validate(task, minutes)?;
        let name = task.trim();
        if let Some(known) = self.tasks.iter().find(|t| t.name == name) {
            ensure!(
                !known.done,
                "完了済みです。タスク一覧で未完了に戻してください"
            );
        } else {
            self.tasks.push(Task {
                name: name.to_owned(),
                estimate: 0,
                done: false,
            });
        }
        self.selected = name.to_owned();
        if let Some(m) = minutes {
            self.config.focus_minutes = m;
        }
        Ok(())
    }

    fn running(&mut self) -> Result<&mut Timer> {
        self.timer
            .as_mut()
            .ok_or_else(|| anyhow::anyhow!("計測中のタイマーがありません"))
    }

    fn begin(
        &mut self,
        mode: Mode,
        task: Option<String>,
        minutes: Option<u16>,
        now: i64,
    ) -> Result<()> {
        ensure!(self.timer.is_none(), "計測中です。先に終了してください");
        let automatic = task.is_none();
        let task = match task {
            Some(name) => name,
            None => format!(
                "{} {}",
                mode.label(self.config.language),
                Timestamp::from_millisecond(now)?
                    .to_zoned(TimeZone::system())
                    .strftime("%H:%M")
            ),
        };
        if automatic {
            validate(&task, minutes)?;
            self.selected.clear();
            if let Some(m) = minutes {
                self.config.focus_minutes = m;
            }
        } else if matches!(mode, Mode::Focus | Mode::Flow) {
            self.select(&task, minutes)?;
        } else {
            validate(&task, minutes)?;
        }
        if mode == Mode::Review {
            self.ongoing = None;
        }
        self.attention.start_segment();
        if mode == Mode::Break {
            self.attention.begin_break();
        }
        self.timer = Some(Timer {
            quiet: false,
            timeline: Timeline::started(OriginKind::Manual),
            long_break: false,
            started_ms: now,
            automatic,
            agents: Agents::default(),
            mode,
            task: task.trim().to_owned(),
            limit_ms: minutes.map(|m| i64::from(m) * 60_000),
            since_ms: Some(now),
            saved_ms: 0,
        });
        Ok(())
    }

    pub fn apply(&mut self, action: Action, now: i64) -> Result<()> {
        use Action::*;
        match action {
            Settings {
                focus,
                short,
                long,
                every,
                auto_focus,
                auto_start,
                stop_if_idle,
                resume_on_work,
                parallel_limit,
                long_run_minutes,
            } => {
                let next = Config {
                    resume_on_work: resume_on_work.unwrap_or(self.config.resume_on_work),
                    parallel_limit: parallel_limit.unwrap_or(self.config.parallel_limit),
                    long_run_minutes: long_run_minutes.unwrap_or(self.config.long_run_minutes),
                    focus_minutes: focus.unwrap_or(self.config.focus_minutes),
                    short_break_minutes: short.unwrap_or(self.config.short_break_minutes),
                    long_break_minutes: long.unwrap_or(self.config.long_break_minutes),
                    long_break_every: every.unwrap_or(self.config.long_break_every),
                    auto_focus: auto_focus.unwrap_or(self.config.auto_focus),
                    auto_start: auto_start.unwrap_or(self.config.auto_start),
                    stop_if_idle: stop_if_idle.unwrap_or(self.config.stop_if_idle),
                    ..self.config.clone()
                };
                next.validate()?;
                self.config = next;
                if !self.config.resume_on_work {
                    self.attention.awaiting = false;
                }
                Ok(())
            }
            Quiet { mode } => {
                let timer = self.running()?;
                ensure!(
                    matches!(timer.mode, Mode::Focus | Mode::Flow),
                    "Focus or Flow required"
                );
                timer.quiet = matches!(mode, QuietMode::On);
                Ok(())
            }
            Reviewed { id } => self.attention.reviewed(id),
            Evidence { id, url } => self.attention.evidence(id, url),
            Toggle => {
                let next = match &self.timer {
                    None => Quick,
                    Some(t) if t.since_ms.is_some() => Pause,
                    Some(_) => Resume,
                };
                self.apply(next, now)
            }
            Language { language } => {
                self.config.language = language;
                Ok(())
            }
            Sound { volume, breaks } => {
                ensure!(volume <= 100, "音量は0〜100で指定してください");
                if breaks {
                    ensure!(
                        volume == 0,
                        "{}",
                        self.config.language.pick(
                            "休憩中は秒針音が鳴りません",
                            "Ticking is always off during breaks."
                        )
                    );
                    return Ok(());
                }
                self.config.volume = volume;
                Ok(())
            }
            Track { scope } => {
                ensure!(
                    matches!(scope.as_str(), "off" | "all") || crate::rex::valid_session(&scope),
                    "all、off、または session:... を指定してください"
                );
                if self.config.scope != scope {
                    self.attention.clear_transient();
                    self.ongoing = None;
                    if let Some(t) = self.timer.as_mut() {
                        t.timeline.change_scope(now);
                        t.agents.suspend(now);
                    }
                }
                self.config.scope = scope;
                Ok(())
            }
            Label {
                started_ms,
                block,
                name,
            } => {
                if let Some(t) = self.timer.as_mut().filter(|t| t.started_ms == started_ms) {
                    return t.agents.label(block, name, &mut t.task, t.automatic);
                }
                let Some(entry) = self
                    .history
                    .iter_mut()
                    .rev()
                    .find(|e| e.started_ms == started_ms && started_ms != 0)
                else {
                    bail!("該当する計測がありません")
                };
                let automatic = entry.agents.title().as_ref() == Some(&entry.task);
                entry.agents.label(block, name, &mut entry.task, automatic)
            }
            Select { task, minutes } => self.select(&task, minutes),
            Auto => {
                ensure!(self.timer.is_none(), "計測中です");
                self.selected.clear();
                Ok(())
            }
            Quick => self.begin(
                Mode::Focus,
                self.selection().map(str::to_owned),
                Some(self.focus_minutes()),
                now,
            ),
            Task { task, estimate } => {
                check_text(&task)?;
                let name = task.trim();
                ensure!(!name.is_empty(), "タスク名を入力してください");
                if let Some(t) = self.tasks.iter_mut().find(|t| t.name == name) {
                    t.estimate = estimate;
                } else {
                    self.tasks.push(crate::timer::Task {
                        name: name.into(),
                        estimate,
                        done: false,
                    });
                }
                Ok(())
            }
            Done { task, undo } => {
                ensure!(
                    !self.timer.as_ref().is_some_and(|t| t.task == task.trim()),
                    "計測を終了してから完了にしてください"
                );
                let Some(t) = self.tasks.iter_mut().find(|t| t.name == task.trim()) else {
                    bail!("タスクが見つかりません")
                };
                t.done = !undo;
                if t.done && t.name == self.selected {
                    self.selected.clear();
                }
                Ok(())
            }
            Start {
                task,
                minutes,
                flow: true,
            } => {
                ensure!(minutes.is_none(), "Flow に制限時間は指定できません");
                self.begin(Mode::Flow, task, None, now)
            }
            Start { task, minutes, .. } => self.begin(
                Mode::Focus,
                task,
                minutes.or(Some(self.focus_minutes())),
                now,
            ),
            SwitchReview { started_ms } => {
                let timer = self.running()?;
                ensure!(
                    timer.started_ms == started_ms
                        && matches!(timer.mode, Mode::Focus | Mode::Flow),
                    "対象のタイマーが変わりました"
                );
                self.finish(now, Finish::Early)?;
                self.apply(
                    Review {
                        task: None,
                        minutes: None,
                    },
                    now,
                )
            }
            Review { task, minutes } => self.begin(
                Mode::Review,
                Some(task.unwrap_or_else(|| {
                    self.config
                        .language
                        .pick("成果物の確認", "Review results")
                        .into()
                })),
                minutes.or(Some(25)),
                now,
            ),
            Break { long, minutes } => {
                let short_minutes = self.config.short_break_minutes;
                let long_minutes = self.config.long_break_minutes;
                let duration = minutes.unwrap_or(if long { long_minutes } else { short_minutes });
                self.begin(
                    Mode::Break,
                    Some(self.config.language.pick("ひと休み", "Take a break").into()),
                    Some(duration),
                    now,
                )?;
                self.running()?.long_break =
                    long || (duration != short_minutes && duration >= long_minutes);
                Ok(())
            }
            Note { text } => {
                check_text(&text)?;
                self.note = text;
                Ok(())
            }
            Pause => {
                let timer = self.running()?;
                ensure!(timer.since_ms.is_some(), "すでに一時停止中です");
                timer.saved_ms = timer.elapsed(now);
                timer.timeline.pause(&timer.agents, now);
                timer.agents.suspend(now);
                timer.since_ms = None;
                self.ongoing = None;
                Ok(())
            }
            Resume => {
                let timer = self.running()?;
                ensure!(timer.since_ms.is_none(), "すでに計測中です");
                timer.timeline.resume(now);
                timer.since_ms = Some(now);
                Ok(())
            }
            Complete => {
                ensure!(
                    self.running()?.mode != Mode::Break,
                    "休憩は完走回数に含めません"
                );
                self.finish(now, Finish::Manual)
            }
            Stop { note } => {
                self.running()?;
                if let Some(text) = note {
                    check_text(&text)?;
                    self.note = text;
                }
                self.finish(now, Finish::Early)
            }
        }
    }

    fn finish(&mut self, end: i64, outcome: Finish) -> Result<()> {
        if let Some(mut t) = self.timer.take() {
            t.timeline.finish(end);
            t.agents.finish_runs(end);
            let completed = !matches!(outcome, Finish::Early);
            // Working records cover the whole round, including agents that already finished.
            let stopped_idle = matches!(outcome, Finish::Deadline)
                && t.mode == Mode::Focus
                && self.config.stop_if_idle
                && self.scope() != "off"
                && t.agents.working.is_empty();
            let continue_cycle = completed && !stopped_idle;
            self.attention.returned = false;
            if !continue_cycle {
                self.attention.active.clear();
                self.ongoing = None;
            }
            self.history.push(Entry {
                started_ms: t.started_ms,
                elapsed_ms: t.elapsed(end),
                timeline: t.timeline,
                agents: t.agents,
                mode: t.mode,
                task: t.task,
                ended_ms: end,
                completed,
                manual: matches!(outcome, Finish::Manual),
                stopped_idle,
            });
            if continue_cycle && t.mode != Mode::Break {
                let long = self.today(end)?.long_break_due(&self.config);
                self.apply(
                    Action::Break {
                        long,
                        minutes: None,
                    },
                    end,
                )?;
                self.running()?.timeline = Timeline::started(OriginKind::AutoBreak);
            }
        }
        Ok(())
    }

    // Close elapsed intervals at their deadlines. After sleep, start once at
    // wake-up instead of filling the unobserved gap with fictitious rounds.
    pub fn expire(&mut self, now: i64) -> Result<bool> {
        let mut expired = false;
        while let Some(t) = &self.timer
            && let Some(end) = t.deadline()
            && now >= end
        {
            let was_break = t.mode == Mode::Break;
            self.finish(end, Finish::Deadline)?;
            expired = true;
            if was_break {
                if self.scope() != "off" {
                    self.attention
                        .return_from_break(end, self.config.resume_on_work);
                }
                if self.config.auto_focus && !self.attention.awaiting {
                    self.apply(Action::Quick, now)?;
                    self.running()?.timeline = Timeline::started(OriginKind::AfterBreak);
                }
                break;
            }
        }
        Ok(expired)
    }

    pub fn today(&self, now: i64) -> Result<Report<'_>> {
        self.report(Period::Day(local_date(now)?))
    }
}

pub fn local_date(ms: i64) -> Result<Date> {
    Ok(Timestamp::from_millisecond(ms)?
        .to_zoned(TimeZone::system())
        .date())
}

pub fn parse_date(value: &str) -> Result<Date, String> {
    value
        .parse::<Date>()
        .ok()
        .filter(|d| value.len() == 10 && d.to_string() == value)
        .ok_or_else(|| "日付を YYYY-MM-DD で指定してください".to_string())
}

fn validate(task: &str, minutes: Option<u16>) -> Result<()> {
    check_text(task)?;
    ensure!(!task.trim().is_empty(), "タスク名を入力してください");
    if let Some(m) = minutes {
        ensure!((1..=180).contains(&m), "時間は1〜180分で指定してください");
    }
    Ok(())
}

fn check_text(text: &str) -> Result<()> {
    ensure!(
        text.chars().count() <= 240 && !text.chars().any(char::is_control),
        "240文字以内の1行で入力してください"
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn start() -> Action {
        Action::Start {
            task: Some("write".into()),
            flow: false,
            minutes: Some(1),
        }
    }

    #[test]
    fn stop_if_idle_saves_a_single_completion_without_starting_a_break() {
        let mut state = State::default();
        let settings =
            serde_json::from_str(r#"{"op":"settings","stop_if_idle":true,"every":1}"#).unwrap();
        state.apply(settings, 0).unwrap();
        state.apply(start(), 1_000).unwrap();
        let empty = Agents {
            observed: true,
            ..Agents::default()
        };
        assert!(state.observe(1_000, empty, Source::Snapshot(2_000), 2_000));
        state.apply(Action::Pause, 11_000).unwrap();
        state.apply(Action::Resume, 21_000).unwrap();
        assert!(!state.expire(70_999).unwrap());
        assert!(state.expire(71_000).unwrap());
        assert!(state.timer.is_none());
        assert!(state.ongoing.is_none());
        assert!(!state.expire(2_000_000).unwrap());
        assert_eq!(state.history.len(), 1);
        let day = state.today(71_000).unwrap().totals;
        assert_eq!((day.completed, day.focus_ms, day.break_ms), (1, 60_000, 0));
    }

    #[test]
    fn stop_if_idle_skips_reviews_and_untracked_focus() {
        let mut state = State::default();
        state.config.stop_if_idle = true;
        state
            .apply(
                Action::Review {
                    task: None,
                    minutes: Some(1),
                },
                1_000,
            )
            .unwrap();
        state.expire(61_000).unwrap();
        assert_eq!(state.timer.as_ref().unwrap().mode, Mode::Break);
        state.apply(Action::Stop { note: None }, 62_000).unwrap();
        state
            .apply(
                Action::Track {
                    scope: "off".into(),
                },
                63_000,
            )
            .unwrap();
        state.apply(start(), 64_000).unwrap();
        state.expire(124_000).unwrap();
        assert_eq!(state.timer.as_ref().unwrap().mode, Mode::Break);
        assert!(state.history.iter().all(|e| !e.stopped_idle));
    }

    #[test]
    fn paused_wall_time_and_late_poll_are_not_charged() {
        let mut state = State::default();
        state.apply(start(), 0).unwrap();
        state.apply(Action::Pause, 15_000).unwrap();
        assert!(!state.expire(100_000).unwrap());
        state.apply(Action::Resume, 100_000).unwrap();
        assert!(!state.expire(144_999).unwrap());
        assert_eq!(state.timer.as_ref().unwrap().clock(144_999), "00:01");
        assert!(state.expire(500_000).unwrap());
        assert!(!state.expire(500_001).unwrap());
        assert_eq!(state.history.len(), 2);
        assert_eq!(state.history[0].ended_ms, 145_000);
        assert_eq!(state.history[0].elapsed_ms, 60_000);
        assert_eq!(state.history[1].mode, Mode::Break);
        assert_eq!(state.history[1].started_ms, 145_000);
        assert_eq!(state.history[1].ended_ms, 445_000);
        let next = state.timer.as_ref().unwrap();
        assert_eq!(
            (next.mode, next.started_ms, next.elapsed(500_000)),
            (Mode::Focus, 500_000, 0)
        );
    }

    #[test]
    fn sessions_are_counted_by_mode_and_only_on_completion() {
        let mut state = State::default();
        let now = Timestamp::now().as_millisecond() / 86_400_000 * 86_400_000 + 43_200_000;
        state.apply(start(), now).unwrap();
        state
            .apply(Action::Stop { note: None }, now + 30_000)
            .unwrap();
        state
            .apply(
                Action::Review {
                    task: None,
                    minutes: Some(1),
                },
                now + 30_000,
            )
            .unwrap();
        state.expire(now + 90_000).unwrap();
        assert_eq!(state.timer.as_ref().unwrap().mode, Mode::Break);
        state.expire(now + 390_000).unwrap();
        let day = state.today(now + 390_000).unwrap().totals;
        assert_eq!(
            (day.completed, day.focus_ms, day.review_ms, day.break_ms),
            (1, 30_000, 60_000, 300_000)
        );
    }

    #[test]
    fn all_five_step_control_sequences_follow_the_timer_model() {
        // 0 idle, 1 running, 2 paused. No time elapses between operations.
        for mut path in 0..4_u32.pow(5) {
            let mut state = State::default();
            let mut model = 0;
            for _ in 0..5 {
                let op = path % 4;
                path /= 4;
                let action = match op {
                    0 => start(),
                    1 => Action::Pause,
                    2 => Action::Resume,
                    _ => Action::Stop { note: None },
                };
                let next = match (model, op) {
                    (0, 0) | (2, 2) => Some(1),
                    (1, 1) => Some(2),
                    (1 | 2, 3) => Some(0),
                    _ => None,
                };
                assert_eq!(state.apply(action, 0).is_ok(), next.is_some());
                model = next.unwrap_or(model);
                let actual = state
                    .timer
                    .as_ref()
                    .map_or(0, |t| if t.since_ms.is_some() { 1 } else { 2 });
                assert_eq!(model, actual);
            }
        }
    }
}
