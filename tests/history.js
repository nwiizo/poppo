// Exercise the actual WebKit document, including layout. Only timings and
// counts leave the web view, even when replaying a local CLI report.
function checkHistory(entries) {
  entries ??= Array.from({length:20},(_,i)=>({
    mode:'Focus',task:'Poppo',started_ms:6000000-i*60000,ended_ms:6060000-i*60000,
    elapsed_ms:60000,completed:true,agents:{working:[],panes:{},sessions:{}}
  }));
  const day={...state.today,entries};
  window.receive({...state,more:true,timer:null,today:day});
  const main=document.querySelector('main');
  const dateMs=[],pageMs=[],tickMs=[];
  let correct=true,stable=true;
  for(let request=1;request<=5;request++) {
    let start=performance.now();
    showDay({reportDate:'2026-12-16',day});
    void main.scrollHeight;
    dateMs.push(performance.now()-start);
    correct &&= $('history').children.length===entries.length;
    showToday();
    $('more').click();
    $('more').click();
    start=performance.now();
    window.receive({request,earlier:entries,more:false});
    void main.scrollHeight;
    pageMs.push(performance.now()-start);
    window.receive({request,earlier:entries,more:false});
    correct &&= $('older').children.length===entries.length;
    const timer={mode:'Break',clock:'05:00',started_ms:state.now,elapsed:0};
    window.receive({...state,timer});
    const previous=$('history').lastElementChild;
    start=performance.now();
    window.receive({...state,now:state.now+6000});
    void main.scrollHeight;
    tickMs.push(performance.now()-start);
    stable &&= previous===$('history').lastElementChild;
    window.receive({...state,timer:null});
  }
  send('historyCheck',{entries:entries.length,dateMs,pageMs,tickMs,correct,stable});
}
