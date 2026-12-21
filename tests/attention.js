(()=>{
  const work={session_id:'session:test@lab',block_id:'block:1',app:'Codex',title:'Build'};
  const actor={session:'Project',pane:'Tests',work,at_break:true};
  const attention={returned:true,pending:[{...actor,kind:'permission',since_ms:state.now}],
    reviews:[{...actor,id:7,during_break:true,completed_ms:state.now,evidence:'https://example.org/run'}],
    active:[actor]};
  const timer={mode:'Focus',clock:'25:00',elapsed:0,started_ms:state.now+1,active:3,
    agents:{working:[],panes:{},sessions:{},parallel:{as_of_ms:state.now,
      runs:[{...work,at_ms:state.now-180000}]}}};
  const base={...state,scope:'all',language:'ja',timer,attention,
    config:{...state.config,parallel_limit:2,long_run_minutes:2}};
  window.receive(base);
  const chip=$('catchUp');
  const main=document.querySelector('main');
  const footerFits=()=>['tickControl','quit','level','hideActivity'].every(id=>{
    const rect=$(id).getBoundingClientRect();
    return rect.height>0&&rect.height<32&&rect.right<=innerWidth;
  });
  const summary=chip?.textContent;
  let fits=main.scrollHeight===main.clientHeight&&main.scrollWidth===main.clientWidth&&footerFits();
  chip?.click();
  const queue=$('queue');
  const requests=queue?.querySelectorAll('.jump');
  const queueOK=!!queue&&!queue.hidden&&!$('rex').hidden&&requests.length===2&&
    requests[0].textContent.includes('承認待ち')&&requests[0].textContent.includes('Tests')&&
    queue.innerText.includes('確認済み')&&queue.innerText.includes('検証結果')&&!$('switchReview').hidden;
  $('queueToggle')?.click();
  const limits=$('limitHint')?.innerText.includes('2')&&!!$('liveRex').querySelector('.overLimit');
  switchPage('timer');
  window.receive({...base,language:'en'});
  fits &&= footerFits()&&$('hideActivity').title==='Hide activity';
  const english=$('catchUp')?.textContent;
  window.receive({...base,timer:{...timer,quiet:true}});
  const hidden=$('activity').hidden&&!$('catchUp')&&$('liveRex').hidden;
  window.receive({...base,attention:{...attention,pending:[],reviews:[]}});
  const unchanged=!$('catchUp');
  window.receive({...base,timer:{...timer,mode:'Break'}});
  const rest=!$('catchUp')&&!!$('queueToggle')?.hidden;
  drawSummary({...state.today,workload:{by_active:{2:{waiting_ms:300000,elapsed_ms:600000}},unknown_ms:60000,
    partial_by_active:{1:{waiting_ms:45000,elapsed_ms:60000}}}});
  const hours=$('workload')?.textContent.includes('05:00')&&$('workload').textContent.includes('00:45');
  send('attentionCheck',{summary,fits,queueOK,limits,english,hidden,unchanged,rest,hours});
})();
