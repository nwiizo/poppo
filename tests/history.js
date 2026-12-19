// Exercise the actual WebKit document, including layout. Only timings and
// counts leave the web view, even when replaying a local CLI report.
function checkHistory(entries) {
  entries ??= Array.from({length:20},(_,i)=>({
    mode:'Focus',task:'Poppo',started_ms:6000000-i*60000,ended_ms:6060000-i*60000,
    elapsed_ms:60000,completed:true,agents:{working:[],panes:{},sessions:{}}
  }));
  const day={...state.today,entries};
  // A completed break in the latest report must not redirect a History refresh.
  window.receive({...state,more:true,timer:null,today:{...day,entries:[
    {mode:'Break',completed:true,started_ms:8000000,ended_ms:8060000,elapsed_ms:60000,task:'Break'},...entries]}});
  const stayedOnHistory=!$('today').hidden;
  window.receive({...state,more:true,timer:null,today:day});
  const main=document.querySelector('main');
  const dateMs=[],pageMs=[],tickMs=[];
  let correct=stayedOnHistory,stable=true;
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
  // Choose the last quarter, move across the year boundary, ignore a late
  // reply, copy the summary and drill down without rendering a quarter of cards.
  let quarter=false;
  const period=$('reportPeriod');
  if(period){
    showDay({reportDate:'2026-12-16',day});
    period.value='quarter';
    period.dispatchEvent(new Event('change'));
    $('nextPeriod').click();
    const quarterly={...day,entries:[],days:{'2027-01-05':{focus_ms:3600000,review_ms:0,break_ms:0}},
      sessions:[{session_id:'session:a',name:'Poppo <UI>',active_ms:3723000}]};
    window.receive({reportDate:'2026-Q4',day});
    window.receive({reportDate:'2027-Q1',day:quarterly});
    const summary=$('sessionTimes').textContent;
    quarter=$('reportYear').value==='2027' && $('reportQuarter').value==='1' &&
      $('history').childElementCount===0 && summary.includes('1:02:03') && summary.includes('Poppo <UI>');
    $('copyDay').click();
    $('quarterDays').querySelector('button')?.click();
    window.receive({reportDate:'2027-01-05',day});
    quarter &&= period.value==='day' && $('reportDate').value==='2027-01-05' &&
      $('history').children.length===entries.length;
    showToday();
  }
  send('historyCheck',{entries:entries.length,dateMs,pageMs,tickMs,correct,stable,quarter});
}
