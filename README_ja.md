# <img src="macos/Poppo.svg" alt="" width="44" align="absmiddle"> Poppo

[English](README.md) · 日本語

**Your agents work in parallel. Your attention doesn't.**

Poppo は [Rex](https://www.superlogical.com/rex) と連携する Mac のメニューバー用ポモドーロタイマー。複数の AI エージェントに作業を任せて、自分は目の前の1件に集中できる。ひと区切りついたら、入力や承認を待っている作業を選び、そのペインに直接戻れる。

鳥を右クリックすると、25分の集中が始まる。時間を決めずに作業するときは Flow を選ぶ。[自動開始](#rex-でエージェントが作業を始めたら集中を開始する)をオンにすると、Rex でのエージェントの起動や作業開始に合わせて計測が始まる。タイマーは Rex がなくても使える。

<img src="docs/images/timer.png" width="320" alt="ライトモードの集中タイマー。残り20分14秒で、エージェントが3件稼働中。"> <img src="docs/images/rex.png" width="320" alt="ダークモードのRexタブ。Codex、Claude Code、Gemini CLIの作業名と稼働時間がペインごとに並ぶ。">

*画面は3件のエージェントが同時に動いている例。* ペイン名と稼働時間は Poppo が自動で記録する。

## インストール

Poppo は無料のオープンソースソフトウェアで、macOS 12 以降の Apple Silicon と Intel Mac に対応している。アプリ、CLI、任意で使える Codex スキルを同梱。Rust のインストールは不要。**v0.1.4 は Apple の公証を受けていない**ため、初回起動時に macOS がアプリを止めることがある。

### Homebrew でアプリと CLI を入れる

```sh
brew install --cask nwiizo/tap/poppo
open /Applications/Poppo.app
```

Homebrew がアプリ内の実行ファイルに `poppo` コマンドのリンクを作る。アプリの保存先を変更している場合は、その場所から開く。手動で入れた旧版を使っている場合は、旧版を終了してから新しい方を開く。

### 初回起動

**CLI より先に Poppo.app を開く。** アプリと CLI は同じ実行ファイルを使う。今回の配布版はアドホック署名のため、Homebrew でインストールに成功しても、macOS が両方の起動を止めることがある。アプリが開かない場合や、CLI に `killed` と表示された場合は、[配布元と ZIP の SHA-256](https://github.com/nwiizo/poppo/releases/latest) を確認し、[Apple の案内](https://support.apple.com/ja-jp/guide/mac-help/mh40616/mac)を参照。入手したアプリを信頼できる場合に限り、「システム設定 → プライバシーとセキュリティ」で Poppo の起動を許可する。

メニューバーに鳥が表示されたら、ターミナルで次のコマンドを実行する。旧版も入っている場合は、`command -v poppo` が Homebrew の `$(brew --prefix)/bin/poppo` を指すか確認する。

```sh
poppo --version
poppo status
```

鳥を右クリックすると開始し、もう一度押すと一時停止する。左クリックで残り時間や記録、設定を開く。

### ZIP から入れる

1. [Poppo をダウンロード](https://github.com/nwiizo/poppo/releases/latest/download/Poppo-macOS-universal.zip)して展開する。
2. `Poppo.app` を「アプリケーション」に移動して開き、[初回起動](#初回起動)の手順を確認する。
3. CLI も使う場合は、次のコマンドでアプリ内の実行ファイルにリンクを作る。`~/.local/bin` を PATH に含めておく。

```sh
mkdir -p "$HOME/.local/bin"
ln -s /Applications/Poppo.app/Contents/MacOS/poppo "$HOME/.local/bin/poppo"
```

### Mac にログインしたら自動で起動する

macOS 13 以降では、設定で「ログイン時に Poppo を起動」をオンにする。初期状態では登録しない。macOS の許可が必要なときは「ログイン項目を開く」から設定できる。macOS 12 ではシステム環境設定の「ユーザとグループ」で Poppo をログイン項目に追加する。

```sh
poppo login       # 現在の登録状態
poppo login on    # 次回ログインから起動
poppo login off   # 自動起動を解除
```

ログイン時に Poppo を起動しても、その操作だけでは新しい集中を始めない。Rex のエージェントが動いたときに計測も始めたい場合は、設定の「エージェントの起動・稼働で集中を開始」もオンにする。

### 更新とアンインストール

設定画面の上部に、起動中のアプリのバージョンとビルド番号が表示される。CLI のバージョンは `poppo --version` で確認できる。

設定で「Poppo を自動更新」をオンにすると、Poppo の起動中に1日1回 GitHub Releases を確認する。初期値はオフ。この設定は macOS に保存する。[Sparkle](https://sparkle-project.org/documentation/) が更新情報と ZIP の署名を検証し、アプリとリンク先の CLI を一緒に更新する。

更新の準備ができても、集中・Flow・レビュー・休憩・一時停止中は再起動しない。タイマーが待機中で、パネルと設定画面を閉じた状態が15秒続くと再起動する。すでに準備が済んだ更新は、自動更新をオフにしてもアプリ終了時に適用される。macOS が許可を求める場合がある。

v0.1.1 以前を使っている場合は、自動更新に対応した版に一度手動で更新する。Poppo を終了してから、Homebrew 版は `brew upgrade --cask --greedy-auto-updates nwiizo/tap/poppo` を実行する。ZIP 版はアプリを新しいものと入れ替える。

同じ Mac、同じユーザー、同じ保存先なら、過去の履歴と一時停止中のタイマーをそのまま引き継ぐ。更新後は「記録」で以前に使った日を選ぶか、`poppo report --date YYYY-MM-DD --json` でその日の記録を確認できる。

削除するときは、ログイン時の起動をオフにして Poppo を終了する。Homebrew 版は `brew uninstall --cask poppo`、ZIP 版はアプリと自分で作ったリンクを削除する。設定と計測履歴は `~/Library/Application Support/Poppo/` に残る。

### 計測履歴と診断ログ

| 種類 | 保存先 | 内容 |
| --- | --- | --- |
| 設定・計測履歴 | `~/Library/Application Support/Poppo/state.json` | タイマー、設定、作業名、ペインの情報、稼働区間。診断ログの整理では削除しない |
| 診断ログ | `~/Library/Logs/Poppo/poppo.jsonl` | 起動、Rex の観測中断・復旧、音や画面のエラー。時刻・バージョン・イベント名の3項目だけを1行ずつ記録 |

`poppo logs` で診断ログのパスを確認できる。1 MiB を超える前に `poppo.1.jsonl` に切り替え、直前の1ファイルだけを残す。作業タイトル、ホスト名、会話、端末の出力は診断ログに書き込まない。検証用に `POPPO_HOME` を指定した場合は、その下の `state.json` と `logs/` を使う。

## 使い方

集中・Flow 中は確認待ちの一覧を隠している。手を止められるときに「Rex → 報告を見る → 要確認」を開くと、入力待ち・承認待ち・エラーに絞り込める。作業名を押すと該当ペインに移動する。休憩に入っても小窓は勝手に開かない。作業が重なった時間は「記録」の[稼働タイムライン](#稼働タイムライン)で振り返れる。

| 操作 | 動作 |
| --- | --- |
| メニューバーで右クリック | 待機中は開始。計測中は一時停止。もう一度押すと続きから再開 |
| 左クリック | 小窓を開閉。集中、Flow、レビュー、休憩を選べる |
| 開始 / Start | 小窓で選んだモードと時間で計測を開始 |
| ストップ / Pause | 時計の下で一時停止。時間とそれまでの稼働記録を保持する |
| 再開 / Resume | 一時停止中に「ストップ」と同じ場所に表示。集中・レビュー・休憩は残り時間から、Flow は経過時間の続きから再開 |
| 再開時 / At resume | 中断前に稼働していた作業に変化があれば時計の下に表示。押すと対象を Rex タブで確認できる |
| タイマー下の稼働数・最大数 | 記録の稼働タイムラインでエージェントごとの稼働時間を確認 |
| エージェント名 ↗ | タイマー、Rex 一覧、稼働タイムライン、記録の詳細から該当する Rex ペインを開く |
| 途中終了 / End early | ここまでの時間を記録して待機に戻る。完走回数はそのまま |
| 完走して休憩 / Finish & take a break | ここまでの時間を記録し、完走回数を1回増やして休憩を開始 |
| Rex | 集中・Flow 中は稼働中の全件を表示。「報告を見る」で確認待ちや完了を表示。名前から対象のペインへ移動 |
| レビュー開始 | 待機中に Rex の一覧からレビューを開始。画面を切り替えずに残り時間を確認 |
| 小窓の右上の設定ボタンまたは <kbd>⌘</kbd> + <kbd>,</kbd> | 今のデスクトップ（Space）に設定を別ウィンドウで開く。変更は自動保存 |
| 設定で「完了」、Esc、<kbd>⌘</kbd> + <kbd>W</kbd>、または閉じるボタン | デスクトップを切り替えず、設定を開く前のタブに戻る |
| 小窓で Esc・他のアプリへ移動 | 小窓や設定を閉じる。計測は継続 |
| 記録 / History | 計測中と本日終了分を新しい順に表示。日付を選ぶと、その日に終了した記録を表示 |
| Markdown をコピー / Copy Markdown | 表示中の日の記録をまとめてコピー。各回の「コピー」では、その計測だけをコピー |

初期値は集中25分、短い休憩5分、長い休憩15分。初期設定では集中・レビューの時間切れか手動完走で、休憩が自動で始まる。1日の完走5回ごとに長い休憩に入る。Flow は時間を決めずに計測する。

短い休憩の開始時は鳩時計の「ポッポー」が1回、長い休憩の開始時は2回鳴る。休憩中は秒針音が鳴らない。どちらも休憩が終わると1回鳴り、設定した分数の集中が自動で始まる。

通常の自動開始は設定の「休憩後に集中を自動開始」で切り替える。稼働を待つ設定は[休憩明けに作業へ戻る](#休憩明けに作業へ戻る)を参照。休憩中に「途中終了」を押すと、合図は鳴らず待機に戻る。右クリックで一時停止した休憩は、小窓の「再開」かもう一度右クリックで続けられる。Mac のスリープやアプリの終了中に休憩が終わった場合、次に Poppo が状態を確認した時点から集中を1回だけ開始する。

設定で日本語・英語、各時間、長い休憩の間隔、Rex の記録範囲を変更できる。設定した分数は次の計測から適用される。秒針音が鳴るのは集中・Flow の計測中だけ。設定で音量を0にするか `poppo sound 0` を実行すると、休憩の合図だけが鳴る。

### 外観を切り替える

タイマー内側の目盛りは毎秒1つ進む。集中中は秒針のように短く動き、短い休憩と長い休憩では1秒かけて滑らかに進む。一時停止すると目盛りも止まる。macOS の「視差効果を減らす」がオンのときは、アニメーションを省いて位置だけを更新する。

設定の「外観」で「自動」「ライト」「ダーク」を選べる。初期値の「自動」は macOS の外観に合わせて切り替わる。変更は小窓と設定画面の両方にすぐ反映され、この Mac に保存される。計測中の残り時間や過去の記録は変わらない。

### Rex でエージェントが作業を始めたら集中を開始する

設定の「Rex」で「エージェントの起動・稼働で集中を開始」をオンにする。初期値はオフ。Poppo が待機中に、記録対象のセッションでエージェントを起動すると、設定した分数の集中が始まる。開いたままの Codex や Claude Code に依頼して Working に変わった場合も対象になる。進捗の更新だけでは開始しない。休憩、レビュー、Flow、一時停止中を含め、すでにあるタイマーには触れない。「稼働の記録」をオフにすると自動開始も止まる。

Poppo の起動時や Rex への再接続時には、現在の Working を確認する。時刻付きの通知が遅れて届いても、直前の計測が終了した時刻以前の報告では再開しない。期限を過ぎたタイマーは先に確定し、新しい作業があれば確認時点から集中を開始する。過去の時間は加算しない。休憩後の自動開始は別に設定できる。

Rex の `process_changed` から Codex、Claude Code、Gemini CLI、OpenCode、Copilot、Cursor Agent、Pi の実行名を判別する。プロセス名を隠すラッパーや通常の SSH 端末の先では、起動を検出できない場合がある。起動後に入力を待つ間も集中タイマーは進む。稼働数に入るのは Working の報告があった区間だけ。

### エージェントが動かなかった回で止める

設定の「Rex」で「稼働記録がなければ集中終了時に停止」をオンにする。初期値はオフ。集中の開始から時間切れまでに Working を一度も記録しなければ、その回を完走として保存し、休憩に入らず待機に戻る。休憩の合図は鳴らない。記録と Markdown に「自動停止」、`poppo report --json` に `stopped_idle: true` が残る。

開始時にすでに稼働中だったエージェントや、途中で終了したエージェントも対象。記録範囲内でリモートを含めて1件でも稼働があれば休憩に進む。Rex に接続できず記録が0件のときも停止する。「稼働の記録」がオフのとき、手動完走、Flow、レビューには適用しない。

「エージェントの起動・稼働で集中を開始」もオンなら、待機に戻ったあとも新しい起動や Working で次の集中が始まる。

### リモートの稼働数

「すべてのセッション」では、この Mac と Rex に登録されたホストのセッションを合算する。たとえば「稼働 3　リモート 2」なら手元で1件、リモートで2件が動いている。「Rex」タブや記録のセッション名にホスト名を添える。取得できないホストがある場合は合計に「+」を付け、「Rex」タブに対象を表示する。Poppo は停止中のサーバーを自動で起動しない。

対象を絞る場合は設定でセッションを選ぶか、`poppo sessions` が返す `session_id` をそのまま `poppo track` に渡す。リモートの ID は `session:…@ホスト名` の形式。`poppo status --json` の `active` が合計、`remote_active` がリモートの内数。`timer.agents.unavailable_hosts` があれば一部の情報を取得できていない。リモートのペインへの移動には、この Mac の Rex アプリが移動先にも接続されていて、クライアントのラベルが一意に一致する必要がある。

## Working の読み方

- メニューバーの `×3` は現在3件が同時に Working という意味。`×0` は該当なし、`×–` は確認中か取得できない状態。小窓に現在数、今回の最大数、現在最も長く続いているエージェントの名前・ペイン・継続時間を表示する。
- 記録の「並列」は、同時に2件以上が Working だった時間の合計。3件が1分重なれば1分と数える。各行の時間はそのエージェントの連続稼働時間。同じペインの同じレコードが Working を繰り返しても1件として扱う。以前の履歴に稼働時間を推測して追加することはない。
- 集中・Flow を開始または再開すると対象のターミナルを照会する。すでに Working なら、その区間の開始時刻に記録する。最初から動いていたものは「開始時から稼働」と表示する。
- 常駐中は Rex の状態変更と報告の削除をイベントで受け取る。全セッションを記録するときは約5秒ごとに接続を確認し、接続が安定して直近の稼働状況が分かっていれば、手元の全ペインへの照会を約10秒ごとに抑える。切断や情報の遅れを検知したらその時点で再照会する。リモートの一括照会は計測開始時と約1分ごとに行う。`poppo scan` で直ちに照会できる。
- 手元とリモートのペインの状態は、[読み取り専用の Lua コード](src/rex/session_status.lua)でセッションごとにまとめて取得する。古いバージョンの Rex や応答に欠けがある場合はペインごとに照会する。初めて検出したエージェントの端末タイトルは別途取得する。
- 稼働数に **+** が付く場合は一部の接続先が未確認。接続に失敗すると、`poppo sessions` の `remote_issues` にエラーの種類、終了コード、所要時間（ミリ秒）が表示される。CLI で取得できてメニューバーに反映されない場合は、macOS の「システム設定 → プライバシーとセキュリティ → ローカルネットワーク」で Poppo の許可を確認する。
- リモートのセッション一覧取得とイベント接続は8秒まで待つ。接続できない間も手元の記録を続け、1分後、2分後、4分後、以後は5分ごとに再試行する。タイマーの計測中に `poppo scan` を実行するとすぐに再試行できる。
- 作業名には取得できた端末タイトル、プログラムの作業名、ペイン名の順で使えるものを選び、エージェントとセッション名を添える。各行でペイン名、端末タイトル、作業名、ID 末尾と子レコード ID を確認できる。古い記録に現在のタイトルを補うことはしない。
- 端末の出力、会話、プロンプト、Rex のメッセージ本文は取得しない。タイトルにはプログラムが設定した文字列が含まれる。これらの名前、タイトル、ID、タイマー情報はローカルに保存する。
- 稼働時間は集中・Flow 中に Rex で確認した Working の区間から求める目安。一時停止や記録範囲の変更で区切る。15秒を超えて更新が途切れた場合は最後の確認時点で区切る。本人の操作時間や CPU 使用時間は測らない。未報告の作業や切断中に完結した作業は記録できないことがある。
- 集計は終了日のローカル日付単位。集中時間には Flow と途中終了分を含め、一時停止時間を除く。完走には制限時間に達した集中・レビューと、手動完走を含める。

### 一時停止した作業に戻る

集中・Flow の再開時に、ストップしたときに Working だったエージェントを Rex に照会する。たとえば3件のうち1件が完了し、1件が承認を待ち、1件が稼働を続けていれば、時計の下に「再開時 · 完了 1 · 要確認 1」と表示する。押すと変化した2件を確認でき、名前から該当ペインへ移れる。

入力待ち・承認待ち・エラーを「要確認」にまとめる。報告が消えた場合や接続できない場合は「未確認」とする。中断前と再開時を比べるため、中断中に完了して同じペインで次の作業まで始まった場合は、途中の完了を表示できない。

### 稼働タイムライン

「記録」で「稼働タイムライン」を押すと、グラフをポップアップで拡大できる。グラフの棒や各記録の「詳細」を押すと、その回の作業をポップアップで確認できる。1日分をまとめて読むには、グラフ上部の「今日」または「全日」を選んで「詳細」を押す。「閉じる」か Esc で元の日付とスクロール位置に戻る。

<img src="docs/images/history.png" width="644" alt="10分5秒の集中のうち、Codexは10分5秒、Claude Codeは3分55秒、Gemini CLIは1分50秒稼働した。">

この例の「最大 3 件」は、3件すべてが同時に動いた時間帯があるという意味。「並列 04:50」は、2件以上が同時に動いた時間が合計4分50秒だったことを示す。

「記録」を開くと小窓が広がり、直近の集中・Flow を拡大して表示する。上部の日付と開始時刻で計測を選べる。稼働タイムラインの「今日」または「全日」でその日全体に切り替える。過去の日付から戻るには、日付の隣の「今日」を押す。

「日別」から「四半期」に切り替えると、年と四半期を選べる。1〜3月が Q1、4〜6月が Q2、7〜9月が Q3、10〜12月が Q4。左右の矢印で前後の日や四半期に移動できる。四半期の一覧で日付を押すと、その日の稼働タイムラインと記録一覧を開く。

「Rex セッション別の稼働時間」は、終了した集中・Flow のうち、各セッションで少なくとも1つのエージェントが動いた時間。同じセッションで2つのエージェントが同時に5分間動いても、5分と数える。別のセッションが同時に動くと、それぞれに時間が付くため、合計が集中時間を超えることがある。開始時刻しか残っていない場合は「不明」、一部だけ測れた場合は「≥」を付ける。

横軸は時刻。最上段はタイマーが進んでいた区間で、一時停止中は空白になる。各回の「一時停止」を開くと、中断の合計と個々の時間帯が分かる。エージェントの行では Working だった区間を青、稼働中の区間を緑と「● 稼働中」で示す。右端はその行の実測時間の合計。開始時刻しか残っていない記録は点と「時刻のみ」で示し、計測できた区間と混在する場合は合計に「≥」を付ける。

「詳細」を押すとその回の先頭に、棒を押すと該当する稼働記録に移動する。

各回には開始のきっかけを表示する。Rex から自動で始まった回は「Rex で起動」「Working を検出」と、取得できたセッション名、ペイン名、ID 末尾で作業を見分けられる。「2件・4区間」は、2件のエージェントが合わせて4区間稼働したという意味。セッション、ペイン、子レコード、アプリが同じなら、何度再開しても1件と数える。

入力待ち・承認待ちには観測できた時間帯と解消状況が残る。待っている間に計測を止めたり接続が切れたりした場合は「解消未確認」とする。Rex への照会に失敗した時間帯はホストごとに残し、復旧時にさかのぼって稼働時間に加えることはない。記録が0件の回も「稼働なし」「一部未確認」「未観測」を区別する。更新前の記録にない時刻や開始理由は推測で補わない。

各回の「いまの状況」を押すと、その回に動いたエージェントの最新の報告を Rex に問い合わせる。「更新」で再取得し、「稼働記録に戻る」で当時の記録に戻る。照会は現在の記録範囲内に限り、保存した記録は変更しない。

左側の名前を押すと、記録したセッション ID とペイン ID で移動先を確認し、Rex を前面に出す。すでにペインが閉じていれば小窓に案内を表示する。セッションの切り替えには、この Mac で起動中の Rex アプリと Rex の Remote Control が必要。Poppo から設定を変更することはない。

### 休憩明けに作業へ戻る

休憩中も Poppo は Rex の稼働を確認し、休憩が終わっても小窓は勝手に開かない。たとえば時計の下に「要確認 1 · 新着完了 1 · 継続 1」と出たら、そこを押してからペイン名を押すと Rex に戻れる。要確認も変化もなければ普段の表示が続く。

「Rex → 要確認とレビュー」では、入力待ち・承認待ち・エラーを古い順に表示する。接続が途切れた作業は「未確認」に分ける。追跡していた作業の完了を Rex が報告すると「レビュー待ち」に残る。ペインを開いた後も「確認済み」を押すまで残り、「Markdown をコピー」で名前と一緒に引き継げる。

待機中は「レビュー開始」を押す。集中・Flow の途中なら「この回を終了してレビューを開始」で、そこまでの時間を保存してレビューに切り替えられる。10分で3件を確認した場合のレビュー時間は合計10分。

- 設定の「休憩後は稼働を待って集中を開始」をオンにすると、対象の Working を1件以上確認してから集中を開始する。0件で取得できないホストがあれば「未確認」と表示して再確認する。手動でも開始できる。初期設定はオフ。稼働の記録が有効な間は「休憩後に集中を自動開始」より優先する。
- 集中・Flow の画面下部にある目のアイコンで、その回だけ稼働表示を隠せる。記録と音は続く。設定で並列数と継続分数の目安を指定すると、超えたときに Rex タブで分かる。どちらも0でオフ。
- 記録の「同時稼働数と確認待ち時間」で、何件の稼働中に入力・承認待ちがあったかを確認できる。2件が同じ5分間待ったときは5分と数える。休憩と一時停止は除く。接続できないホストがあるときは「総数不明」に分け、そのうち確認できた稼働数と待ち時間を内訳として表示する。

報告の「全件」「要確認」「完了」「稼働」を押すと、その場で絞り込める。入力・承認待ちとエラーは最終更新の古い順、完了は新しい順。時刻不明の報告は各グループの末尾に置く。表示する「更新」は Rex の最終報告からの経過時間。作業タイトルがなく、ペイン名が空か `shell` の場合は端末タイトルを使う。

初期設定では全セッションが対象。休憩明けは指定した記録範囲で、完了時刻が分かる報告を直前の計測開始以降に絞る。記録がオンのとき、報告一覧を表示している間は約15秒ごとに更新する。Rex に接続できない場合や報告が空の場合は、当日の直前の計測があれば保存済みの記録を開ける。

### 休憩をまたぐ稼働

同じセッション、ペイン、子レコード、プログラムで Working が続くと、次の集中・Flow に回数と継続時間を表示する。たとえば集中25分、休憩5分、次の集中2分の間ずっと動いていれば「2回 · 32:00」と表示する。人の集中実績は27分で、並列時間にも休憩を加えない。

通常の待機中は休憩終了時点の稼働と要確認のペインを追跡する。稼働を待って再開する設定では、新しいペインも確認する。途中終了、一時停止、レビュー開始、記録範囲の変更、Working の終了、観測の途切れで継続記録を区切る。短い状態変化を取り逃す可能性があり、継続時間は観測に基づく目安。

## CLI とスキル

```sh
poppo settings --resume-on-work true
poppo settings --parallel-limit 3 --long-run-minutes 45
poppo quiet on
poppo handoff --markdown
poppo handoff --json
```

`poppo handoff --json` の `reviews[].id` を指定し、`poppo evidence ID HTTPS_URL` でエージェントや CI が提供したテスト結果や差分へのリンクを追加できる。リンクは端末に保存され、引き継ぎにも含まれるので、認証情報入りの URL は使わない。確認後は `poppo reviewed ID` で一覧から外す。日別・四半期別の JSON では `workload.by_active` に同時稼働数ごとの時間、`workload.unknown_ms` に総数不明の時間が入る。`partial_by_active` は総数不明の時間の内訳。

```sh
open -a Poppo
poppo status --json
poppo start
poppo pause
poppo resume
poppo stop
poppo start --flow
poppo stop
poppo report --json
```

`poppo start` は名前を入力せずに集中を開始する。`poppo pause` は一時停止、`poppo resume` は再開。`poppo stop` は実測時間を保存して待機に戻る。途中でも完走に数えて休憩に入るには `poppo complete` を使う。メニューバーの右クリックと同じ切り替えは `poppo toggle`。

明示的な作業名は `poppo start "設計"` や `poppo select "設計"` で指定できる。選択済みの作業で始めるには `poppo quick`、自動命名に戻すときは待機中に `poppo auto`。常駐アプリを終了すると秒針音とイベント購読も止まる。CLI 単体でも開始・再開時に Rex を照会し、`poppo scan` で追加照会できる。

### Markdown で振り返る

```sh
poppo status --markdown
poppo report --markdown > poppo.md
poppo copy
poppo report --date 2026-12-16 --markdown
poppo report --date 2026-12-16 --json
poppo report --quarter 2026-Q4
poppo report --quarter 2026-Q4 --json
poppo copy --quarter 2026-Q4
poppo copy --date 2026-12-16
```

`status --markdown` は現在の状態、`report --markdown` と macOS の `copy` は今日の終了分と計測中の分を分けて出力する。`--date YYYY-MM-DD` を付けると、その日に終了した計測だけが対象になる。日付をまたいだ回は Mac の現地時刻で終了した日にまとめる。

`--quarter 2026-Q4` で10〜12月の終了分を集計する。日別と四半期の JSON は、`sessions` に Rex のセッション ID、名前、稼働時間 `active_ms`（ミリ秒、不明は `null`）、未計測の区間を含むかを示す `partial` を稼働時間の長い順に返す。四半期は `days` に日別の合計を返し、`entries` は空にする。個別の計測は `--date` で確認できる。

Markdown には開始理由、一時停止、確認待ち、未観測の時間帯、エージェント名、ペイン名、タイトル、稼働区間、最大並列数、並列時間を載せる。再開メモと Rex のメッセージ本文は含めない。タイトルや作業名を含むため、外部に共有する前に内容を確認する。

1件だけ出力するには `poppo report --markdown --started-ms STARTED_MS`、コピーするには `poppo copy --started-ms STARTED_MS` を使う。小窓では「以前の記録を表示」から過去の1件もコピーできる。

特定の計測で1ペインの作業名を補うには `poppo label --started-ms STARTED_MS --block BLOCK_ID "作業名"` を使う。値は `status --json` または `report --json` の `started_ms` と `agents.working[].block_id` から選ぶ。Rex の名前と他の計測は変わらない。

```sh
poppo settings
poppo settings --focus 25 --short 5 --long 15 --every 5
poppo settings --auto-focus true
poppo settings --auto-start true
poppo settings --auto-start false
poppo settings --stop-if-idle true
poppo settings --stop-if-idle false
poppo language ja
poppo sound 30
poppo sessions
poppo inbox --session all
poppo inbox --session all --pending
poppo inbox --current
poppo inbox --last --pending
poppo inbox --started-ms STARTED_MS
poppo track all
poppo --help
```

`inbox --current` は計測中、`--last` は終了した直近、`--started-ms` は指定した開始時刻の集中・Flow を対象にする。セッション、ペイン、子レコード、アプリが一致したエージェントの現在の報告を返す。現在の報告が別の作業を指す場合もある。該当する報告がない場合は `unreported`、取得に失敗した場合は `unavailable` とし、完了には数えない。

[Poppo スキル](skills/poppo/SKILL.md) は同じ CLI を使う。Rex の状態照会は端末への入力を行わない。`poppo jump --session SESSION_ID BLOCK_ID` は対象ペインへフォーカスを移す。

Codex でスキルを使う場合は、アプリに同梱したディレクトリをリンクする。次の例は `/Applications` にインストールした場合。

```sh
mkdir -p "$HOME/.codex/skills"
ln -s /Applications/Poppo.app/Contents/Resources/skills/poppo "$HOME/.codex/skills/poppo"
```

## アーキテクチャ

```mermaid
flowchart TB
    Menu["メニューバー"] --> Engine["Poppo のタイマー"]
    CLI["poppo CLI"] --> Engine
    Rex["Rex（ローカル・リモート）"] -->|ペインの稼働状況| Engine
    Engine <-->|読み書き| State[("state.json<br/>設定・タイマー・履歴")]
    Engine -->|診断イベント| Logs[("poppo.jsonl")]
```

メニューバーのアプリが起動している間、Poppo は追跡対象の Rex からイベントを受け取る。自動開始がオンでタイマーが待機中なら、対象のエージェントが起動したときに集中を開始する。CLI からも同じタイマーを操作できる。

[設計ガイド（英語）](docs/c4doc/README.md)では、[アプリ更新後も履歴が残る仕組み](docs/c4doc/storage.md)と[集中が自動で始まった理由の調べ方](docs/c4doc/session.md)を図からソースコードまでたどれる。図と読み順は [docs/c4.json](docs/c4.json) に定義している。

ガイドの更新には、`guide` コマンドを含む [cargo-c4doc](https://github.com/nwiizo/cargo-c4doc) を使う。`cargo c4doc guide --job explain_start` で自動開始の流れを、`cargo c4doc guide --source src/store.rs` で保存処理を参照するページを確認できる。`docs/c4.json` を編集したら、`cargo c4doc render --strict` で再生成し、`cargo c4doc render --strict --check` で検証する。

## 2026年の集中と設計判断

### 休憩明けに最初の1件を判断する

『Build High Value Software Systems』6・9・14章と『Architecture for Flow』3・5・8章を参考に、休憩明けにどの作業が自分の判断を待っているかを確かめる流れを見直した。Rex が返す最新の状態と Poppo が保存した稼働記録を分け、確認待ちの通知を増やさず、必要なときだけ同じ小窓で絞り込めるようにした。並列数は仕事の重なりを知る目安で、成果や人の集中度を表すものではない。

### 集中の長さとレビュー

25分を区切りとして提示し、続ける判断を利用者に残した。2026年の[大学生を対象にした休憩の比較研究](https://pubmed.ncbi.nlm.nih.gov/42510279/)では、自分で休憩を決めた条件で集中感や意欲が高かった。前年の[94人を対象にした3方式の比較](https://pubmed.ncbi.nlm.nih.gov/40723645/)では、疲労や意欲の変化の速さに差があっても、全体の水準には差が出なかった。対象は学習者であり、開発作業の最適な分数はこれらの研究からは決められない。そこで開始に迷うときは25分、区切りを自分で決めたいときは Flow を選べるようにした。

2026年の[開発者11人を対象にした職場観察のプレプリント](https://arxiv.org/abs/2610.33588)では、観察時間の平均33.4%をプロンプト作成と回答確認が占めた。切り替え頻度の個人差も大きい。Poppo は集中中にエージェントの動きを裏で記録し、確認はレビューにまとめられるようにした。振り返る際には、人の集中時間とエージェントの同時稼働を分けて読む。

### Be Focused Pro の設定をどう扱ったか

[Mac 版の公式機能一覧](https://apps.apple.com/us/app/be-focused-pro-focus-timer/id961632517?mt=12) と実機の設定画面を確認した。既存アプリの設定は変更しない。

| 分類 | 設定と理由 |
| --- | --- |
| 対応済み | メニューバーの残り時間と同時稼働数、一時停止・再開、集中と大小の休憩時間、休憩と次の集中の自動開始、長い休憩の周期、終了音、秒針音と音量、日別記録、ログイン時の起動 |
| 必要な人だけ | 終了音の選択、通知、ショートカット、離席時の休憩スキップ。現版の設定画面には含めていない |
| 今回は不要 | タスク一覧、見積もりや期限、タグ、日次目標、アプリやサイトのブロック、端末間同期。入力や管理を増やさず、手元で開始を決められるようにする |

## ビルドと検証

[Poppo の機能とユーザーストーリー](USER_STORIES.md) に、実装済みの15本のストーリーと Rex での検証結果、今後の機能案と受け入れ条件をまとめた。

ソースからビルドする場合は、macOS、Rust 1.92 以上、Xcode Command Line Tools、ImageMagick 7 を使う。
初回のアプリビルドでは、指定バージョンの Sparkle を取得し、SHA-256 を検証してから展開する。配布時は[リリース用スキル](.agents/skills/poppo-release/SKILL.md)と[署名・公証・配布の手順](macos/UPDATES.md)を参照。ローカルの ZIP は `sh macos/sparkle.sh inspect` で配布用の鍵を使わずに検査できる。

```sh
git clone https://github.com/nwiizo/poppo.git
cd poppo
sh macos/bundle.sh
open "$PWD/target/Poppo.app"
cargo fmt --all --check
cargo clippy --locked --workspace --all-targets --all-features -- -D warnings
cargo test --locked --workspace --all-targets
```

### Rex の照会を計測する

Cargo の `profiling` プロファイルはリリース用の最適化を保ち、デバッグ情報を dSYM に出力する。
[Samply](https://github.com/mstange/samply) を導入してから、以下の手順で起動中の Rex を照会する。
計測用の Flow と履歴は一時ディレクトリに保存され、普段のタイマーには影響しない。

```sh
cargo build --locked --profile profiling
(
  POPPO_HOME="$(mktemp -d)" || exit 1
  export POPPO_HOME
  target/profiling/poppo track all
  target/profiling/poppo start --flow
  /usr/bin/time -lp target/profiling/poppo scan
  samply record --save-only -o "$POPPO_HOME/scan.json.gz" target/profiling/poppo scan
  echo "$POPPO_HOME"
)
```

Poppo 本体のプロファイルには Rex の応答を待つ時間も含まれる。子プロセスを含む CPU 時間は
`time` の `user` と `sys` を足して確認する。記録したプロファイルや一時履歴は公開しない。

### タイマーの仕様を検証する

macOS で Quint、Earnest、elan と[指定版の Lean](lean-toolchain) を使う。通常のビルドには不要。

```sh
lean -E hasSorry lean/RexStart.lean
lean -E hasSorry lean/UpdateWindow.lean
lean -E hasSorry lean/SettingsSpace.lean
cargo test --locked --test reload -- --verify-spaces
earnest verify --no-cache quint/rex_start.qnt
earnest verify --no-cache quint/verification.qnt
cargo test --locked --bin poppo replay_quint -- --ignored --show-output
```

[Rex のモデル](quint/rex_start.qnt)では、1件のエージェントについて手動操作、通知の遅延、進捗の再送を扱う。[Lean の証明](lean/RexStart.lean)は期限を処理した後の任意の長さの有限な通知列を対象とする。休憩後に稼働を待つ設定では、稼働が0件の間は待機し、最初に確認した開始時刻を保つことも証明する。[自動更新のモデル](quint/verification.qnt)と[証明](lean/UpdateWindow.lean)では、15秒の待機と中断を扱う。[必須の7例](quint/required.txt)は、操作ごとに Rust と Lean の結果を照合する。実際の Rex の通信、時刻のない通知、macOS へのインストールは証明の範囲に含まれない。

[設定ウィンドウの証明](lean/SettingsSpace.lean)では、設定の開閉と利用者によるデスクトップ・タブの選択を何度繰り返しても、最後に選んだデスクトップとタブが保たれることを検証する。WebKit テストで両ウィンドウの Space 設定と、タイマー・Rex・記録の各タブから設定を閉じたときの戻り先を読み取る。`--verify-spaces` を付けると、その結果が証明の前提を満たすか Lean で照合する。macOS 自体の切り替え動作は[実機で確認する](macos/UPDATES.md#check-settings-across-spaces)。

記録の表示が遅いときは、記録がある日を選び、`poppo report --date YYYY-MM-DD --json` の出力をリポジトリの外に保存する。`POPPO_TEST_REPORT=/path/to/report.json cargo test --locked --test reload` で、日付の切り替え、以前の記録の追加、タイマーの更新を WebKit で各5回計測できる。出力にはペインのタイトルなどが含まれるため、外部に共有せず、確認後に削除する。

両アーキテクチャ向けの配布物は `target/Poppo-macOS-universal.zip` と同名の `.sha256` ファイルに書き出す。

```sh
rustup target add aarch64-apple-darwin x86_64-apple-darwin
sh macos/bundle.sh --universal
```

| 環境変数 | 用途 |
| --- | --- |
| `HOME` | Mac の保存先は `~/Library/Application Support/Poppo/state.json`。設定と履歴は同一のローカルデータとして管理 |
| `POPPO_HOME` | 検証用などで保存先ディレクトリを切り替える。アプリと CLI で同じ値を使う |
| `REX_BIN` | Rex CLI のパス。省略時は /Applications 内の Rex 同梱版、次に PATH の rex を使う |
| `REX_BLOCK` | Rex 内で `poppo inbox` の対象を省略したときに参照 |
| `CARGO_TARGET_DIR` | 設定時はアプリのビルド先にも使用 |

## ライセンス

[MIT License](LICENSE)
