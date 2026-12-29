// The WebKit Reload menu item must restore the application, including IPC.
#[cfg(target_os = "macos")]
#[path = "../src/page.rs"]
mod page;

#[cfg(target_os = "macos")]
#[path = "../src/lean.rs"]
mod lean;

#[cfg(not(target_os = "macos"))]
fn main() {}

#[cfg(target_os = "macos")]
fn main() -> anyhow::Result<()> {
    use objc2_app_kit::NSWindowCollectionBehavior as Behavior;
    use page::Page;
    use serde_json::{Value, json};
    use std::time::{Duration, Instant};
    use tao::{
        event::Event,
        event_loop::{ControlFlow, EventLoopBuilder},
        platform::{
            macos::{ActivationPolicy, EventLoopExtMacOS},
            run_return::EventLoopExtRunReturn,
        },
        window::WindowBuilder,
    };
    use wry::WebViewExtMacOS;
    let mut event_loop = EventLoopBuilder::<String>::with_user_event().build();
    event_loop.set_activation_policy(ActivationPolicy::Prohibited);
    let build = |page: Page| -> anyhow::Result<_> {
        let window = WindowBuilder::new()
            .with_visible(false)
            .with_decorations(page == Page::Settings)
            .with_resizable(false)
            .with_always_on_top(page == Page::Panel)
            .with_inner_size(page.size())
            .build(&event_loop)?;
        let proxy = event_loop.create_proxy();
        let web = page
            .builder()
            .with_ipc_handler(move |request| {
                let _ = proxy.send_event(request.body().clone());
            })
            .build(&window)?;
        page.style(
            &web,
            objc2::MainThreadMarker::new().expect("WebKit main thread"),
        );
        let host = web.ns_window();
        if page == Page::Panel {
            let layer = host
                .contentView()
                .and_then(|view| view.layer())
                .expect("panel layer");
            assert!(!host.isOpaque());
            assert_eq!(layer.cornerRadius(), 24.0);
            assert!(layer.masksToBounds());
        }
        Ok((web, window))
    };
    let (panel, panel_window) = build(Page::Panel)?;
    let (settings, _settings_window) = build(Page::Settings)?;
    // WebKit launches a pair of processes and reloads both pages on cold starts.
    let deadline = Instant::now() + Duration::from_secs(60);
    let mut counts = [0; 2];
    let mut closed = [0; 2];
    let mut settings_return = Value::Null;
    let mut attention = Value::Null;
    let mut refreshed = false;
    let mut starts = Vec::new();
    let mut pause_actions = Vec::new();
    let mut end_actions = Vec::new();
    let mut resume_panel = Value::Null;
    let mut seconds = Value::Null;
    let mut timeline = Value::Null;
    let mut dates = Vec::new();
    let mut activity = Value::Null;
    let mut ranges = Value::Null;
    let mut chart = Value::Null;
    let mut handoff = Value::Null;
    let mut review = Value::Null;
    let mut automatic = Value::Null;
    let mut idle = Value::Null;
    let mut rounds = Vec::new();
    let mut scoped = Value::Null;
    let mut settings_changes = Vec::new();
    let mut login = Vec::new();
    let mut updates = Vec::new();
    let mut focused = Vec::new();
    let mut copies = Vec::new();
    let mut planned = Value::Null;
    let mut layouts = Vec::new();
    let mut appearances = Vec::new();
    let mut displays = Vec::new();
    let mut bar_checked = false;
    let mut sizes = Vec::new();
    let mut history = Value::Null;
    let mut earlier_requests = 0;
    let report = std::env::var_os("POPPO_TEST_REPORT")
        .map(std::fs::read)
        .transpose()?
        .map(|bytes| serde_json::from_slice::<Value>(&bytes))
        .transpose()?;
    if let Some(day) = &report {
        anyhow::ensure!(
            day["entries"]
                .as_array()
                .is_some_and(|entries| !entries.is_empty()),
            "POPPO_TEST_REPORT requires a nonempty poppo report --json file"
        );
    }
    event_loop.run_return(|event, _, control| {
        *control = ControlFlow::WaitUntil(deadline);
        if let Event::UserEvent(raw) = event {
            if let Ok(message) = serde_json::from_str::<Value>(&raw) {
                match message["kind"].as_str() {
                    Some("prepare") => planned = message["action"].clone(),
                    Some("layoutCheck") => layouts.push(message),
                    Some("appearance") => appearances.push(message["value"].clone()),
                    Some("display") => displays.push(message["value"].clone()),
                    Some("barCheck") => bar_checked=true,
                    Some("layout") if message["value"].is_string() => {
                        let layout:page::PanelLayout=serde_json::from_value(message["value"].clone()).unwrap();
                        sizes.push(layout);
                        panel_window.set_inner_size(layout.size());
                    }
                    Some("resumePanel") => resume_panel = message,
                    Some("seconds") => seconds = message,
                    Some("timeline")=>timeline=message,
                    Some("historyCheck")=>history=message,
                    Some("settingsReturn")=>settings_return=message,
                    Some("attentionCheck")=>attention=message,
                    Some("scriptError")=>panic!("WebKit test error: {message}"),
                    Some("earlier")=>earlier_requests+=1,
                    Some("login"|"loginitems")=>login.push(message),
                    Some("updates")=>updates.push(message["enabled"].clone()),
                    Some("day"|"copy") if message["date"].is_string()=>dates.push(message["date"].clone()),
                    Some("timer") if matches!(message["action"]["op"].as_str(),Some("pause"|"resume")) => pause_actions.push(message["action"].clone()),
                    Some("timer") if matches!(message["action"]["op"].as_str(),Some("stop"|"complete")) => end_actions.push(message["action"].clone()),
                    Some("timer") if message["action"]["op"]=="settings" => settings_changes.push(message["action"].clone()),
                    Some("timer") => starts.push((planned.clone(), message["action"].clone())),
                    Some("activity") => activity = message,
                    Some("ranges") => ranges = message,
                    Some("chart") => chart=message,
                    Some("handoff") => handoff = message,
                    Some("review") => review = message,
                    Some("automatic") => automatic = message,
                    Some("idle") => idle = message,
                    Some("round") => rounds.push(message["started_ms"].clone()),
                    Some("scoped") => scoped=message,
                    Some("rex") if message["request"]["op"] == "focus" => focused.push(message["request"].clone()),
                    Some("copy") => copies.push(message["started_ms"].clone()),
                    _ => {}
                }
            }
            let ready = match raw.as_str() {
                r#"{"kind":"ready"}"# => Some(0),
                r#"{"kind":"settingsready"}"# => Some(1),
                r#"{"kind":"hide"}"# => {closed[0]+=1;None},
                r#"{"kind":"closesettings"}"# => {closed[1]+=1;None},
                r#"{"kind":"rex","request":{"op":"sessions"}}"#=>{refreshed=true;None},
                _ => None,
            };
            if let Some(index)=ready {
                counts[index] += 1;
                let web = if index == 0 { &panel } else { &settings };
                if counts[index]==1 {
                    web.reload().expect("WebKit reload");
                } else {
                    if index==0 {
                        web.evaluate_script("window.onerror=(message,_,line)=>send('scriptError',{message,line})")
                            .expect("Report JavaScript test failures");
                        web.evaluate_script(r#"
                            (()=>{
                            window.receive({timer:null,selected:null,config:{long_break_every:5,short_break_minutes:5,long_break_minutes:15,volume:30},minutes:25,language:'en',today:{entries:[],completed:0,focus_ms:0,review_ms:0,break_ms:0}});
                            document.getElementById('reload').click();
                            const startButton = document.getElementById('start');
                            const duration = document.getElementById('minutes');
                            function checkTimer(name) {
                                const main=document.querySelector('main');
                                const clock=document.getElementById('clock');
                                const rect=clock.getBoundingClientRect();
                                send('layoutCheck',{name,overflow:main.scrollHeight-main.clientHeight,
                                    fits:main.scrollWidth<=main.clientWidth,
                                    centered:Math.abs(rect.left+rect.width/2-innerWidth/2)<1,
                                    readable:parseFloat(getComputedStyle(clock).fontSize)>=36});
                            }
                            checkTimer('ready');
                            duration.value = '40';
                            duration.dispatchEvent(new Event('change'));
                            if (startButton?.getClientRects().length && startButton.textContent === 'Start') {
                                startButton.click();
                                for (const mode of ['Flow','Review','Break']) {
                                    document.querySelector('button[data-mode="'+mode+'"]').click();
                                    startButton.click();
                                }
                            }
                            const work = {app:'Codex',session_id:'s',block_id:'block:a',at_ms:1000,ended_ms:null,title:'通知の修正'};
                            const runs = [work,{...work,app:'Claude Code',block_id:'block:b',at_ms:61000}];
                            const parallel = {runs,peak:3,overlap_ms:60000,as_of_ms:121000};
                            const agents = {working:runs,sessions:{s:'Test'},panes:{'block:a':'実装'},titles:{'block:a':'Poppo <UI>'},parallel};
                            const timer = {mode:'Flow',clock:'02:00',started_ms:1000,agents,active:2,remote_active:1};
                            window.receive({...state,now:121000,timer,scope:'all',language:'ja'});
                            checkTimer('live');
                            const wheel=document.getElementById('tickWheel');
                            const positions=[];
                            for(const [elapsed,paused] of [[59000,false],[59950,false],[60000,false],
                                [61000,false],[61000,true],[61000,false],[62000,false],[190000,false]]){
                                window.receive({...state,timer:{...timer,elapsed,paused}});
                                positions.push([wheel?.style.transform,wheel?.classList.contains('stepping')]);
                            }
                            const motion=[];
                            for(const mode of ['Focus','Break']){
                                const example={...timer,mode,started_ms:mode==='Focus'?10001:20001,limit:300000};
                                for(const elapsed of [0,1000]){
                                    window.receive({...state,timer:{...example,elapsed}});
                                    void wheel.getBoundingClientRect();
                                }
                                motion.push(parseFloat(getComputedStyle(wheel).transitionDuration));
                            }
                            const reduced=matchMedia('(prefers-reduced-motion:reduce)').matches;
                            send('seconds',{positions,motion,reduced});
                            window.receive({...state,timer});
                            document.querySelector('[data-page="rex"]').click();
                            const trio=['UI','Tests','Docs'].map((name,i)=>({...work,
                                block_id:'block:'+i,title:name+' の変更を確認',app:['Codex','Claude Code','Gemini CLI'][i]}));
                            const panes=Object.fromEntries(trio.map((w,i)=>[w.block_id,['UI','Tests','Docs'][i]]));
                            window.receive({...state,timer:{...timer,active:3,agents:{...agents,working:trio,
                                panes,parallel:{...parallel,runs:trio}}}});
                            const main=document.querySelector('main');
                            function checkRex(session) {
                                const rows=[...document.querySelectorAll('#liveRex .identity')];
                                send('layoutCheck',{name:'rex',overflow:main.scrollHeight-main.clientHeight,
                                    language:state.language,rows:rows.map(r=>r.offsetHeight),
                                    fits:main.scrollWidth<=main.clientWidth&&rows.length===3&&rows.every((r,i)=>
                                        r.title.includes(session)&&r.innerText.includes(trio[i].title)&&
                                        r.innerText.includes(trio[i].app)&&r.scrollHeight<=r.clientHeight)});
                            }
                            checkRex('Test');
                            // Long session metadata stays on one line, with the full name in the tooltip.
                            window.receive({...state,language:'en',timer:{...state.timer,agents:{
                                ...state.timer.agents,sessions:{s:'engineering-local'}}}});
                            checkRex('engineering-local');
                            window.receive({...state,language:'ja',timer});
                            const live=document.getElementById('rex').innerText;
                            document.querySelector('#liveRex .jump')?.click();
                            window.receive({focusError:'closed'});
                            document.querySelector('[data-page="timer"]').click();
                            const info = document.getElementById('activity');
                            const visible = info?.getClientRects().length>0;
                            document.querySelector('#activity .jump')?.click();
                            window.receive({focusError:'closed'});
                            (document.getElementById('activityHistory')||info)?.click();
                            document.getElementById('copyDay')?.click();
                            document.querySelector('#history .copyEntry')?.click();
                            document.querySelector('#history .jump')?.click();
                            window.receive({focusError:'closed'});
                            document.querySelectorAll('#activityTimeline .agentTrack .jump')[1]?.click();
                            window.receive({focusError:'closed'});
                            const tracks = document.querySelectorAll('#activityTimeline .agentTrack');
                            const bars = [...document.querySelectorAll('#activityTimeline .agentTrack .track button')];
                            const widths = bars.map(b=>b.getBoundingClientRect().width);
                            bars[1]?.click();
                            window.ipc.postMessage(JSON.stringify({kind:'activity',visible,
                                live,
                                tracks:tracks.length,widths,selected:document.activeElement?.innerText,
                                fits:document.querySelector('main').scrollWidth<=document.querySelector('main').clientWidth,
                                headerButtons:Array.from(document.querySelectorAll('header button'),b=>b.getAttribute('aria-label')),
                                hideStart:startButton.hidden,text:info?.innerText,
                                details:document.getElementById('history').innerText,
                                history:!document.getElementById('today').hidden}));
                            document.getElementById('popupDone')?.click();
                            const oldTimer={mode:'Break',task:'休憩',started_ms:-36000000,ended_ms:-35400000,elapsed_ms:600000,completed:true};
                            window.receive({...state,today:{...state.today,entries:[oldTimer]}});
                            const segments=()=>document.querySelectorAll('#activityTimeline .track button').length;
                            const latest=segments();
                            document.getElementById('range')?.click();
                            const full=segments();
                            const dayValue=document.getElementById('mapSession').value;
                            document.getElementById('range')?.click();
                            window.ipc.postMessage(JSON.stringify({kind:'ranges',latest,full,dayValue,again:segments()}));
                            const label=document.querySelector('.agentTrack .mapName');
                            const title=label.querySelector('.workName').textContent;
                            const subtitle=label.querySelector('small').textContent;
                            const stats=document.getElementById('mapStats')?.textContent;
                            const durations=()=>Array.from(document.querySelectorAll('.agentTrack .mapDuration'),d=>d.innerText);
                            const latestTimes=durations();
                            const earlierRun={...work,at_ms:2_000,ended_ms:31_000};
                            const moreRuns=[earlierRun,{...work,at_ms:46_000,ended_ms:57_000}];
                            const older={...timer,mode:'Focus',started_ms:1000,ended_ms:61000,elapsed_ms:60000,completed:true,task:'長い作業名',
                                agents:{...agents,working:[work],parallel:{...parallel,runs:moreRuns,as_of_ms:61000},names:{'block:a':'ライブラリの初期化処理を見直す作業'}}};
                            const legacy={...older,started_ms:-35000000,ended_ms:-34940000,agents:{...agents,parallel:null,working:[{app:'Codex',at_ms:-34999000,session_id:'s',block_id:'block:a'}]}};
                            const currentTimer={...timer,started_ms:111000,agents:{...agents,working:[work],parallel:{...parallel,runs:[{...work,at_ms:111000}]}}};
                            window.receive({...state,timer:currentTimer,today:{...state.today,entries:[older,legacy]}});
                            const picker=document.getElementById('mapSession');
                            function choose(start){
                                if(picker){picker.value=String(start);picker.dispatchEvent(new Event('change'))}
                            }
                            choose(1000);
                            const selectedTimes=durations();
                            const manual=document.querySelector('.agentTrack .workName').textContent;
                            const tallCard=document.getElementById('history').children[1];
                            tallCard.style.minHeight='800px';
                            document.getElementById('details').click();
                            const detailStart=document.activeElement?.dataset.start;
                            const headingVisible=tallCard.getBoundingClientRect().top>=document.getElementById('popupScroll')?.getBoundingClientRect().top-1;
                            document.getElementById('popupDone')?.click();
                            const countBars=document.querySelectorAll('.agentTrack .track button').length;
                            const labelWidth=document.querySelector('.agentTrack .mapName')?.getBoundingClientRect().width;
                            const compact=document.querySelector('main').scrollWidth<=document.querySelector('main').clientWidth;
                            choose(-35000000);
                            window.ipc.postMessage(JSON.stringify({kind:'chart',latestTimes,selectedTimes,countBars,labelWidth,compact,
                                title,subtitle,stats,manual,detailStart,headingVisible,
                                unknown:durations(),point:!!document.querySelector('.agentTrack .point')}));
                            window.receive({rex:{sessions:[]}});
                            const rest = {mode:'Break',started_ms:121000,clock:'00:01',task:'休憩'};
                            window.receive({...state,timer:rest,now:420000});
                            const quietBreak = document.getElementById('browser').hidden;
                            const entry={...rest,completed:true,ended_ms:421000,elapsed_ms:300000};
                            const active={...work,record_id:'',rounds:1,session_id:'session:a',block_id:'block:c'};
                            window.receive({...state,timer:null,now:421000,today:{...state.today,entries:[entry]},ongoing:{items:[active],as_of_ms:420000}});
                            // Break completion leaves History open. The user chooses Rex.
                            document.querySelector('[data-page="rex"]').click();
                            window.receive({rex:{sessions:[{session_id:'session:a',label:'A'},{session_id:'session:b',label:'B'}]}});
                            const first={block_id:'block:a',session_id:'session:a',session_label:'A',label:'設計',app:'Codex',state:'blocked',updated_ms:242000};
                            const second={...first,session_id:'session:b',session_label:'B',block_id:'block:b',label:'検証',state:'done',updated_ms:400000};
                            const third={...active,state:'working',label:'調査'};
                            const old={...second,block_id:'block:d',updated_ms:1000,label:'前日の作業'};
                            window.receive({session:'all',rex:{items:[first,second,third,old],unavailable:0}});
                            window.receive({...state,now:422000});
                            const rexPage=document.getElementById('rex');
                            window.ipc.postMessage(JSON.stringify({kind:'handoff',quietBreak,
                                shown:!rexPage.hidden,scope:document.getElementById('session').value,text:rexPage.innerText}));
                            document.querySelectorAll('#rexList button')[1]?.click();
                            window.receive({focusError:'closed'});
                            const permission={...first,label:'shell',block_id:'block:e',title:'Poppo <UI>',kind:'permission',updated_ms:null};
                            const failed={...first,block_id:'block:f',state:'error',label:'配布',updated_ms:20000};
                            const batch={session:'all',rex:{items:[failed,first,permission,second,third,old],unavailable:1}};
                            const list=document.getElementById('rexList');
                            const show=key=>document.querySelector('[data-filter="'+key+'"]')?.click();
                            window.receive(batch);
                            show('pending');
                            const pending=list.innerText;
                            const pendingCount=list.children.length;
                            const summary=rexPage.innerText;
                            const fits=rexPage.scrollWidth<=rexPage.clientWidth;
                            list.querySelector('button')?.click();
                            window.receive({focusError:'closed'});
                            show('done');
                            const done=list.innerText;
                            show('working');
                            const working=list.innerText;
                            show('pending');
                            document.getElementById('startReview')?.click();
                            window.receive({...state,now:482000,timer:{mode:'Review',started_ms:422000,clock:'24:00',task:'レビュー'}});
                            const during=rexPage.innerText;
                            window.receive({session:'all',rex:{items:[second,third,old],unavailable:0}});
                            const empty=rexPage.innerText;
                            show('all');
                            const cleared=list.innerText;
                            window.receive({...state,language:'en'});
                            window.receive(batch);
                            const english=rexPage.innerText;
                            window.ipc.postMessage(JSON.stringify({kind:'review',visible:pendingCount,pending,summary,fits,done,working,during,empty,cleared,english}));
                            const config={...state.config,auto_focus:true};
                            const completed={...timer,task:'前の実装',ended_ms:121000,completed:true,elapsed_ms:120000};
                            const today={...state.today,entries:[completed]};
                            window.receive({...state,language:'ja',config,today,timer:rest,now:420000});
                            const hint=document.getElementById('task').textContent;
                            const focus={...timer,mode:'Focus',started_ms:421000,task:'次の実装',clock:'25:00'};
                            window.receive({...state,today:{...today,entries:[entry,completed]},timer:focus,now:421000});
                            const timerView=!document.getElementById('timer').hidden;
                            document.querySelector('[data-page="rex"]').click();
                            const quiet=document.getElementById('browser').hidden;
                            document.getElementById('checkInbox')?.click();
                            const checking=!document.getElementById('browser').hidden;
                            window.receive({rex:{sessions:[]}});
                            window.receive({session:'all',rex:{items:[first,second],unavailable:0}});
                            const inboxText=rexPage.innerText;
                            window.receive({rexError:'Rex に接続できません'});
                            const fallback=rexPage.innerText;
                            document.getElementById('previousWork')?.click();
                            const selected=document.activeElement.innerText;
                            document.querySelector('[data-page="rex"]').click();
                            window.ipc.postMessage(JSON.stringify({kind:'automatic',hint,timerView,quiet,checking,inboxText,fallback,selected,quietAgain:document.getElementById('browser').hidden}));
                            document.querySelector('[data-page="today"]').click();
                            const prior=()=>document.querySelectorAll('#history article')[2];
                            const toggle=()=>prior().querySelector('.roundCheck')?.click();
                            const historyText=prior().innerText;
                            const count=document.querySelectorAll('#history .roundCheck').length;
                            toggle();
                            const reply={started_ms:1000,checked_ms:422000,items:[
                                {...first,recorded_name:'Poppo を構築する',title:'進行中の質問',kind:'permission'},
                                {...second,state:'unreported',recorded_name:'以前の作業'},
                                {...third,state:'unavailable',recorded_name:'記録済みの作業'}
                            ]};
                            window.receive({round:reply});
                            window.receive({...state,now:431000});
                            const liveRound=prior().innerText;
                            const links=prior().querySelectorAll('.roundReport .jump');
                            links[0]?.click();
                            window.receive({focusError:'closed'});
                            const fitsRound=prior().scrollWidth<=prior().clientWidth;
                            prior().querySelector('.refreshRound')?.click();
                            toggle();
                            window.receive({round:reply});
                            const restored=prior().innerText===historyText;
                            window.receive({...state,scope:'off'});
                            const off=!!document.querySelector('#history .roundCheck:not([hidden])');
                            window.ipc.postMessage(JSON.stringify({kind:'scoped',count,liveRound,links:links.length,fitsRound,restored,off}));
                            const idleFocus={...focus,active:0,remote_active:0,agents:{working:[],observed:true}};
                            window.receive({...state,scope:'all',config:{...config,stop_if_idle:true},timer:idleFocus});
                            const alert=document.getElementById('activityAgent').textContent;
                            const stopped={...idleFocus,ended_ms:481000,elapsed_ms:60000,completed:true,stopped_idle:true};
                            window.receive({...state,timer:null,now:481000,today:{...today,entries:[stopped]}});
                            window.ipc.postMessage(JSON.stringify({kind:'idle',alert,history:document.getElementById('history').textContent}));
                            document.querySelector('[data-page="timer"]').click();
                            const controls=document.getElementById('controls');
                            const ready=controls.querySelectorAll('button:not([hidden])').length===1&&!startButton.hidden;
                            const pausedModes=[];
                            const tickControls=[];
                            const endLabels=[];
                            for(const mode of ['Focus','Flow','Review','Break']){
                                const language=mode==='Focus'?'ja':'en';
                                const labels=[mode];
                                for(const paused of [false,true]){
                                    window.receive({...state,language,timer:{...idleFocus,mode,clock:'12:34',paused}});
                                    const buttons=[...controls.querySelectorAll('button:not([hidden])')];
                                    const center=buttons[1];
                                    checkTimer(mode+(paused?' paused':' running'));
                                    tickControls.push(document.getElementById('volume').getClientRects().length>0);
                                    const bounds=center?.getBoundingClientRect();
                                    const fits=buttons.every(b=>b.scrollWidth<=b.clientWidth);
                                    if(!paused){
                                        const ends=buttons.filter(b=>b!==center);
                                        endLabels.push(ends.map(b=>b.textContent));
                                        for(const button of ends)button.click();
                                    }
                                    if(bounds&&Math.abs(bounds.left+bounds.width/2-innerWidth/2)<1&&fits&&
                                       buttons[0].id==='finish'&&buttons.length===(mode==='Break'?2:3)){
                                        labels.push(center.innerText);
                                        center.click();
                                        center.dispatchEvent(new MouseEvent('click',{detail:2}));
                                    }
                                }
                                pausedModes.push(labels);
                            }
                            send('resumePanel',{ready,pausedModes,endLabels,tickControls});
                            const timeline={origin:{kind:'working',pane:'ポッポ実装'},pauses:[{started_ms:21000,ended_ms:31000}],
                                changes:[{work,state:'done'},{work:runs[1],state:'permission'}],
                                waits:[{work:{...work,at_ms:34000},kind:'permission',ended_ms:36000,resolved:true}],
                                gaps:[{host:'dev',started_ms:41000,ended_ms:48000}]};
                            const point={app:'Gemini CLI',block_id:'block:c',session_id:'s',at_ms:9000,title:'短時間の確認'};
                            const example={...older,timeline,elapsed_ms:50000,agents:{...older.agents,working:[work,point]}};
                            window.receive({...state,date:'2026-12-17',language:'ja',timer:{...timer,timeline},today:{...today,entries:[]}});
                            const chip=document.getElementById('resumeChanges');
                            const summaryText=chip?.innerText;
                            checkTimer('resumed');
                            chip?.click();
                            const linksCount=document.querySelectorAll('#changeList .jump').length;
                            document.querySelector('[data-page="today"]').click();
                            const calendar=document.getElementById('reportDate');
                            if(calendar){
                                calendar.value='2026-12-16';
                                calendar.dispatchEvent(new Event('change'));
                                window.receive({reportDate:calendar.value,day:{...today,entries:[example]}});
                                document.getElementById('copyDay').click();
                            }
                            const detail=document.getElementById('history').innerText;
                            const pieces=document.querySelectorAll('.timerTrack button').length;
                            const countCards=document.querySelectorAll('#history article').length;
                            document.getElementById('showToday')?.click();
                            window.ipc.postMessage(JSON.stringify({kind:'timeline',summaryText,linksCount,pieces,detail,countCards,back:calendar?.value}));
                            })();
                        "#).expect("Rex refresh and timer starts");
                        let entries = report.as_ref().map(|day| &day["entries"]);
                        web.evaluate_script(&format!("({})({})", include_str!("history.js"), json!(entries)))
                            .expect("History navigation");
                        web.evaluate_script(r#"
                            const returned={};
                            function returnFromSettings(tab) {
                                // The native close handler refreshes the snapshot first.
                                window.receive({...state,now:state.now+1000});
                                window.panelOpened('settings');
                                const visible=[...document.querySelectorAll('main > section')].filter(s=>!s.hidden);
                                if(visible.length!==1)throw Error('Expected one visible tab');
                                returned[tab]=visible[0].id;
                                window.panelOpened('settings');
                                if(visible[0].hidden)throw Error('Repeated return changed tabs');
                            }
                            // Given History, a normal reopen preserves the tab.
                            document.querySelector('[data-page="today"]').click();
                            window.panelOpened();
                            // Always exercise a scrolled past day, even with a one-entry report.
                            const past=Array.from({length:12},(_,i)=>({
                                mode:'Focus',task:'Poppo',completed:true,started_ms:6000000-i*60000,ended_ms:6060000-i*60000,
                                elapsed_ms:60000,agents:{working:[],panes:{},sessions:{}}
                            }));
                            showDay({reportDate:'2026-12-16',day:{...state.today,entries:past}});
                            const list=document.querySelector('main');
                            list.scrollTop=80;
                            const offset=list.scrollTop;
                            returnFromSettings('today');
                            const keptHistory=!$('today').hidden&&offset>0&&list.scrollTop===offset&&
                                $('reportDate').value==='2026-12-16';
                            showToday();
                            switchPage('rex');
                            returnFromSettings('rex');
                            switchPage('timer');
                            // Closing Settings from Timer shows the running clock.
                            window.receive({...state,timer:{mode:'Break',clock:'04:12',started_ms:state.now,elapsed:48}});
                            returnFromSettings('timer');
                            send('settingsReturn',{returned,keptHistory, clock:$('clock').textContent,
                                timer:!$('timer').hidden && $('today').hidden && $('clock').getClientRects().length>0});
                        "#).expect("Return from Settings");
                        web.evaluate_script(include_str!("attention.js")).expect("Attention after a break");
                        web.evaluate_script(include_str!("bar.js")).expect("Horizontal timer");
                    } else {
                        web.evaluate_script(r#"
                            const preferences={language:'ja',auto_focus:true,auto_start:false,stop_if_idle:false,volume:0,break_volume:0,scope:'all',short_break_minutes:5,long_break_minutes:15,focus_minutes:25,long_break_every:5};
                            window.receive(preferences);
                            const updater=document.getElementById('autoUpdate');
                            // Given a fresh install, changing the panel must leave the menu alone.
                            const style=value=>document.querySelector('input[name=timerStyle][value='+value+']');
                            const menu=document.getElementById('menuStyle');
                            const icon=document.getElementById('menuIcon');
                            const animate=document.getElementById('animate');
                            if(style('ring')?.checked&&menu?.value==='details'){
                                style('bar').click();
                                for(const value of ['bar','bartime','time','icon','details']){
                                    menu.value=value;
                                    menu.dispatchEvent(new Event('change'));
                                    if(!!icon.getClientRects().length!==['details','icon'].includes(value))
                                        send('scriptError',{message:'Unexpected icon control for '+value});
                                }
                                for(const value of ['clock','tomato','bird']){
                                    icon.value=value;
                                    icon.dispatchEvent(new Event('change'));
                                }
                                animate.click();
                                if(style('bar').checked)style('ring').click();
                            }
                            window.receive({appearance:'dark'});
                            const theme=value=>document.querySelector('input[name=appearance][value='+value+']');
                            if(theme('dark')?.checked){
                                theme('light').click();
                                theme('dark').click();
                            }
                            window.receive({updates:'off',version:'1.2.3',build:'456'});
                            const version=()=>document.getElementById('version')?.innerText;
                            const ja=version();
                            const fits=()=>document.documentElement.scrollWidth<=innerWidth &&
                                document.documentElement.scrollHeight<=innerHeight;
                            const fitsJa=fits();
                            if(!updater.checked&&updater.closest('label').innerText.includes('自動更新'))updater.click();
                            window.receive({updates:'pending',version:'1.2.3',build:'456'});
                            window.receive({...preferences,language:'en'});
                            // Given saved preferences, reloading and changing language preserve them.
                            if(menu){
                                window.receive({appearance:'dark',display:{timerStyle:'bar',menuStyle:'bartime',menuIcon:'clock',animate:true}});
                                if(!style('bar')?.checked||menu.value!=='bartime'||!menu.selectedOptions[0].textContent.includes('Bar')||
                                    icon.value!=='clock'||!animate.checked||icon.getClientRects().length)
                                    send('scriptError',{message:'Timer preferences did not reload in English'});
                            }
                            send('layoutCheck',{name:'settings',fits:fitsJa&&fits(),
                                ja,en:version(),
                                tickControls:document.querySelectorAll('input[type=range]').length,
                                overflow:document.documentElement.scrollHeight-innerHeight});
                            if(theme('dark')?.checked)theme('auto').click();
                            if(updater.checked&&updater.closest('label').innerText.includes('idle'))updater.click();
                            window.receive({updates:'unavailable',version:'1.2.3',build:null});
                            if(version()!=='Version 1.2.3')send('scriptError',{message:'Missing standalone version'});
                            updater.click();
                            window.receive(preferences);
                            const auto=document.getElementById('auto_focus');
                            if(auto?.checked)auto.click();
                            const launch=document.getElementById('auto_start');
                            if(launch&&!launch.checked)launch.click();
                            const idle=document.getElementById('stop_if_idle');
                            if(idle&&!idle.checked&&idle.closest('label').innerText.includes('停止'))idle.click();
                            window.receive({...preferences,language:'en',scope:'off',auto_start:true,stop_if_idle:true});
                            launch?.click();
                            idle?.click();
                            window.receive({...preferences,language:'en',auto_start:true,stop_if_idle:true});
                            if(launch?.checked&&launch.closest('label').innerText.includes('agent'))launch.click();
                            if(idle?.checked&&idle.closest('label').innerText.includes('activity'))idle.click();
                            const wait=document.getElementById('resume_on_work');
                            if(wait.closest('label').innerText.includes('after breaks'))wait.click();
                            window.receive({...preferences,resume_on_work:true,parallel_limit:3,long_run_minutes:20});
                            if(auto.disabled&&wait.checked&&wait.closest('label').innerText.includes('休憩後'))wait.click();
                            const limit=document.getElementById('parallel_limit');
                            if(limit.value==='3'){
                                limit.value='4';
                                limit.dispatchEvent(new Event('change'));
                            }
                            const atLogin=document.getElementById('atLogin');
                            if(atLogin){
                                window.receive({login:'disabled'});
                                if(!atLogin.checked)atLogin.click();
                                window.receive({login:'enabled'});
                                if(atLogin.checked)atLogin.click();
                                window.receive({login:'approval'});
                                const items=document.getElementById('loginItems');
                                if(!items.hidden)items.click();
                                window.receive({login:'unavailable'});
                                atLogin.click();
                            }
                            document.getElementById('done').click();
                            document.dispatchEvent(new KeyboardEvent('keydown',{key:'w',metaKey:true}));
                        "#).expect("Auto focus preference");
                    }
                    web.evaluate_script("document.dispatchEvent(new KeyboardEvent('keydown',{key:'Escape'}))").expect("Escape");
                }
            }
        }
        if (closed==[1,3] && refreshed && bar_checked) || Instant::now() >= deadline {
            *control = ControlFlow::Exit;
        }
    });
    anyhow::ensure!(
        counts == [2, 2],
        "Panel and settings must both initialize before and after reload. Received {counts:?}"
    );
    anyhow::ensure!(
        closed == [1, 3] && refreshed,
        "Escape in panel, Done/Command-W/Escape in Settings {closed:?} and Rex refresh {refreshed}"
    );
    assert_eq!(updates, [json!(true), json!(false)]);
    let policy = |web: &wry::WebView, page: Page| {
        let flags = web.ns_window().collectionBehavior();
        assert!(!flags.contains(Behavior::CanJoinAllSpaces), "{page:?}");
        let follows = flags.contains(Behavior::MoveToActiveSpace);
        let auxiliary = flags.contains(Behavior::FullScreenAuxiliary);
        assert!(
            follows && auxiliary,
            "{page:?} must follow the active Space: {flags:?}"
        );
        (follows, auxiliary)
    };
    let panel_policy = policy(&panel, Page::Panel);
    let settings_policy = policy(&settings, Page::Settings);
    if std::env::args().any(|arg| arg == "--verify-spaces") {
        let restored = |from: &str| match settings_return["returned"][from].as_str() {
            Some("timer") => ".timer",
            Some("rex") => ".rex",
            Some("today") => ".history",
            other => panic!("Invalid tab after closing Settings from {from}: {other:?}"),
        };
        lean::check_lean(
            "SettingsSpace.all_steps",
            include_str!("../lean/SettingsSpace.lean"),
            format!(
                "SettingsSpace.safe ⟨{panel_policy:?}, {settings_policy:?}, fun t => match t with
                 | .timer => {} | .rex => {} | .history => {}⟩ = true",
                restored("timer"),
                restored("rex"),
                restored("today")
            ),
        );
        eprintln!("Lean verified the native window policies and all three WebKit return tabs");
    }
    assert_eq!(
        settings_return,
        json!({"kind":"settingsReturn","keptHistory":true,"clock":"04:12","timer":true,
            "returned":{"timer":"timer","rex":"rex","today":"today"}})
    );
    assert_eq!(appearances, [json!("light"), json!("dark"), json!("auto")]);
    assert_eq!(displays.len(), 11);
    assert_eq!(
        displays[0],
        json!({"timerStyle":"bar","menuStyle":"details","menuIcon":"bird","animate":false})
    );
    assert_eq!(
        displays[10],
        json!({"timerStyle":"ring","menuStyle":"details","menuIcon":"bird","animate":true})
    );
    let values = |key: &str, from, to| {
        displays[from..to]
            .iter()
            .map(|v| v[key].as_str().unwrap())
            .collect::<Vec<_>>()
    };
    assert_eq!(
        values("menuStyle", 1, 6),
        ["bar", "bartime", "time", "icon", "details"]
    );
    assert_eq!(values("menuIcon", 6, 9), ["clock", "tomato", "bird"]);
    assert!(bar_checked, "Bar layout was never rendered");
    use page::PanelLayout::{Bar, Compact, History};
    assert!(
        sizes.ends_with(&[Bar, Compact, History, Bar, Compact]),
        "{sizes:?}"
    );
    assert_eq!(
        attention,
        json!({"kind":"attentionCheck","summary":"要確認 1 · 新着完了 1 · 継続 1 ›",
      "english":"1 pending · 1 new · 1 ongoing ›","fits":true,"queueOK":true,"limits":true,
      "hidden":true,"unchanged":true,"rest":true,"hours":true})
    );
    assert_eq!(layouts.len(), 14);
    for layout in &layouts {
        assert_eq!(layout["fits"], true, "{layout}");
        assert_eq!(layout["overflow"], 0, "{layout}");
        if layout["name"] == "settings" {
            assert_eq!(layout["tickControls"], 1);
            assert_eq!(layout["ja"], "バージョン 1.2.3（ビルド 456）");
            assert_eq!(layout["en"], "Version 1.2.3 (build 456)");
        }
        if layout["name"] != "settings" && layout["name"] != "rex" {
            assert_eq!(layout["centered"], true, "{layout}");
            assert_eq!(layout["readable"], true, "{layout}");
        }
    }
    eprintln!("WebKit history: {history}");
    assert_eq!(
        earlier_requests, 5,
        "Repeated clicks must share one request per page"
    );
    assert_eq!(history["correct"], true);
    assert_eq!(history["stable"], true);
    assert_eq!(history["quarter"], true, "{history}");
    for (name, passed) in history["popups"].as_object().expect("popup checks") {
        assert_eq!(passed, true, "History pop-up {name}: {history}");
    }
    assert_eq!(
        login,
        [
            json!({"kind":"login","enabled":true}),
            json!({"kind":"login","enabled":false}),
            json!({"kind":"loginitems"}),
        ]
    );
    assert_eq!(
        settings_changes,
        [
            json!({"op":"settings","auto_focus":false}),
            json!({"op":"settings","auto_start":true}),
            json!({"op":"settings","stop_if_idle":true}),
            json!({"op":"settings","auto_start":false}),
            json!({"op":"settings","stop_if_idle":false}),
            json!({"op":"settings","resume_on_work":true}),
            json!({"op":"settings","resume_on_work":false}),
            json!({"op":"settings","parallel_limit":4}),
        ]
    );
    assert!(
        chart["latestTimes"][0]
            .as_str()
            .is_some_and(|t| t.contains("02:00")),
        "{chart}"
    );
    assert!(chart["latestTimes"][1].as_str().unwrap().contains("01:00"));
    assert_eq!(chart["title"], "Poppo <UI>");
    assert!(chart["subtitle"].as_str().unwrap().contains("実装"));
    assert_eq!(chart["stats"], "最大 3 件 · 並列 01:00");
    assert_eq!(chart["manual"], "ライブラリの初期化処理を見直す作業");
    assert_eq!(chart["detailStart"], "1000");
    assert_eq!(chart["headingVisible"], true);
    assert_eq!(chart["countBars"], 2);
    assert!(
        chart["selectedTimes"][0]
            .as_str()
            .unwrap()
            .contains("00:40"),
        "{chart}"
    );
    assert!(chart["labelWidth"].as_f64().unwrap() > 160.);
    assert_eq!(chart["compact"], true);
    assert_eq!(chart["point"], true);
    assert!(!chart["unknown"][0].as_str().unwrap().contains("00:00"));
    assert_eq!(rounds, [json!(1000), json!(1000)], "{scoped}");
    assert_eq!(scoped["count"], 2);
    assert_eq!(scoped["links"], 1);
    assert_eq!(scoped["fitsRound"], true);
    assert_eq!(scoped["restored"], true);
    assert_eq!(scoped["off"], false);
    assert!(idle["alert"].as_str().unwrap().contains("停止"), "{idle}");
    assert!(
        idle["history"].as_str().unwrap().contains("自動停止"),
        "{idle}"
    );
    for label in [
        "承認待ち",
        "Poppo を構築する",
        "報告なし",
        "取得不可",
        "以前の作業",
    ] {
        assert!(
            scoped["liveRound"].as_str().unwrap().contains(label),
            "{scoped}"
        );
    }
    for flag in ["timerView", "quiet", "checking", "quietAgain"] {
        assert_eq!(automatic[flag], true, "{automatic}");
    }
    assert!(automatic["hint"].as_str().unwrap().contains("自動開始"));
    assert!(automatic["inboxText"].as_str().unwrap().contains("設計"));
    assert!(
        automatic["fallback"]
            .as_str()
            .unwrap()
            .contains("直前の記録")
    );
    assert!(automatic["selected"].as_str().unwrap().contains("前の実装"));
    assert_eq!(review["visible"], 3, "{review}");
    assert_eq!(review["fits"], true);
    let pending = review["pending"].as_str().unwrap();
    for label in ["配布", "承認待ち", "Poppo <UI>", "3分前", "設計"] {
        assert!(pending.contains(label), "{pending}");
    }
    assert!(!pending.contains("shell") && !pending.contains("調査"));
    assert!(review["summary"].as_str().unwrap().contains("取得失敗 1"));
    assert!(review["done"].as_str().unwrap().contains("検証"));
    assert!(!review["done"].as_str().unwrap().contains("設計"));
    assert!(review["working"].as_str().unwrap().contains("調査"));
    let during = review["during"].as_str().unwrap();
    assert!(
        during.contains("24:00") && during.contains("4分前"),
        "{during}"
    );
    assert!(
        review["empty"]
            .as_str()
            .unwrap()
            .contains("要確認の項目はありません")
    );
    assert!(!review["cleared"].as_str().unwrap().contains("前日の作業"));
    assert!(
        review["english"].as_str().unwrap().contains("4m ago"),
        "{review}"
    );
    let expected = [
        json!({"op":"start","task":null,"flow":false,"minutes":40}),
        json!({"op":"start","task":null,"flow":true,"minutes":null}),
        json!({"op":"review","task":null,"minutes":25}),
        json!({"op":"break","minutes":5,"long":false}),
        json!({"op":"review","task":null,"minutes":25}),
    ];
    assert_eq!(starts, expected.map(|action| (action.clone(), action)));
    assert_eq!(resume_panel["ready"], true, "{resume_panel}");
    assert_eq!(
        resume_panel["tickControls"],
        json!([true, true, true, true, false, false, false, false])
    );
    if seconds["reduced"] == true {
        assert_eq!(seconds["motion"], json!([0, 0]));
    } else {
        assert_eq!(seconds["motion"], json!([0.26, 1]));
    }
    assert_eq!(
        seconds["positions"],
        json!([
            ["rotate(354deg)", false],
            ["rotate(354deg)", false],
            ["rotate(360deg)", true],
            ["rotate(366deg)", true],
            ["rotate(6deg)", false],
            ["rotate(6deg)", false],
            ["rotate(12deg)", true],
            ["rotate(60deg)", false]
        ])
    );
    assert_eq!(
        resume_panel["endLabels"],
        json!([
            ["途中終了", "完走して休憩"],
            ["End early", "Finish & take a break"],
            ["End early", "Finish & take a break"],
            ["End early"]
        ])
    );
    assert_eq!(
        end_actions,
        [
            "stop", "complete", "stop", "complete", "stop", "complete", "stop"
        ]
        .map(|op| json!({"op":op}))
    );
    assert_eq!(
        resume_panel["pausedModes"],
        json!([
            ["Focus", "ストップ", "再開"],
            ["Flow", "Pause", "Resume"],
            ["Review", "Pause", "Resume"],
            ["Break", "Pause", "Resume"]
        ])
    );
    assert_eq!(pause_actions.len(), 8);
    assert_eq!(
        dates,
        [
            "2026-12-16",
            "2026-12-16",
            "2026-Q4",
            "2027-Q1",
            "2027-Q1",
            "2027-01-05"
        ]
    );
    assert_eq!(timeline["back"], "2026-12-17");
    assert_eq!(timeline["pieces"], 2, "{timeline}");
    assert_eq!(timeline["countCards"], 1);
    assert_eq!(timeline["linksCount"], 2);
    for word in ["完了 1", "要確認 1"] {
        assert!(
            timeline["summaryText"].as_str().unwrap().contains(word),
            "{timeline}"
        );
    }
    for word in [
        "一時停止",
        "00:10",
        "未観測",
        "dev",
        "承認待ち",
        "解消",
        "ポッポ実装",
        "Working",
        "2件・2区間",
        "短時間の確認",
    ] {
        assert!(
            timeline["detail"].as_str().unwrap().contains(word),
            "{timeline}"
        );
    }
    for pair in pause_actions.chunks(2) {
        assert_eq!(pair, [json!({"op":"pause"}), json!({"op":"resume"})]);
    }
    assert_eq!(activity["visible"], true);
    assert_eq!(activity["headerButtons"], json!(["設定"]));
    let live = activity["live"].as_str().unwrap();
    for value in [
        "稼働中 2",
        "リモート 1",
        "実装",
        "Codex",
        "Claude Code",
        "01:00",
    ] {
        assert!(live.contains(value), "{live}");
    }
    assert_eq!(activity["tracks"], 2);
    assert_eq!(
        ranges,
        json!({"kind":"ranges","latest":3,"full":4,"dayValue":"","again":3})
    );
    assert_eq!(activity["fits"], true);
    let widths = activity["widths"].as_array().unwrap();
    assert_eq!(widths.len(), 2);
    let first = widths[0].as_f64().unwrap();
    assert!(
        first > 100.0 && (first - 2.0 * widths[1].as_f64().unwrap()).abs() < 1.0,
        "{widths:?}"
    );
    assert!(
        activity["selected"]
            .as_str()
            .unwrap()
            .contains("Claude Code")
    );
    assert_eq!(activity["hideStart"], true);
    assert_eq!(activity["history"], true);
    let label = activity["text"].as_str().unwrap();
    for value in ["稼働 2", "最大 3", "リモート 1", "Codex", "実装", "02:00"] {
        assert!(label.contains(value), "{label}");
    }
    let details = activity["details"].as_str().unwrap();
    for value in [
        "並列 01:00",
        "Claude Code",
        "実装",
        "Poppo <UI>",
        "通知の修正",
        "02:00",
    ] {
        assert!(details.contains(value), "{details}");
    }
    assert_eq!(handoff["quietBreak"], true);
    assert_eq!(handoff["shown"], true);
    assert_eq!(handoff["scope"], "all");
    assert!(!handoff["text"].as_str().unwrap().contains("前日の作業"));
    for value in ["次の集中", "入力待ち", "設計", "検証", "完了", "07:01"] {
        assert!(
            handoff["text"].as_str().unwrap().contains(value),
            "{handoff}"
        );
    }
    assert_eq!(copies, [Value::Null, json!(1000)]);
    let targets = [
        ("s", "block:a"),
        ("s", "block:a"),
        ("s", "block:a"),
        ("s", "block:b"),
        ("session:b", "block:b"),
        ("session:a", "block:f"),
        ("session:a", "block:a"),
    ];
    assert_eq!(
        focused,
        targets.map(|(session, block)| json!({"op":"focus","session":session,"block":block}))
    );
    println!(
        "WebKit reload, Escape, Start, Pause, Resume, cross-session handoff and pane selection passed"
    );
    Ok(())
}
