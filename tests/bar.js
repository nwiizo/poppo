// Given an active timer, switching styles changes only the presentation.
(()=>{
  const assert=(ok,message)=>{if(!ok)throw Error(message)};
  const main=document.querySelector('main');
  const ring=document.querySelector('.dial svg');
  const visible=el=>!!el?.getClientRects().length;
  const clock=$('clock').textContent;
  assert(visible(ring),'Default dial missing');
  const run=()=>{
    if(innerWidth<=innerHeight)return;
    window.removeEventListener('resize',run);
    assert(!visible(ring)&&visible($('bar'))&&$('clock').textContent===clock,'Style reset the timer');
    const base={...state,scope:'off',today:{...state.today,entries:[]}};
    const fits=()=>main.scrollWidth<=main.clientWidth&&main.scrollHeight<=main.clientHeight;
    const fraction=()=>$('barFill').getBoundingClientRect().width/$('bar').getBoundingClientRect().width;
    for(const language of ['ja','en']){
      window.receive({...base,language,timer:null});
      assert(fits()&&visible($('start'))&&visible($('minutes')),'Ready bar layout');
      for(const mode of ['Focus','Flow','Review','Break']){
        const flow=mode==='Flow';
        const timer={mode,limit:flow?null:120000,elapsed:30000,clock:flow?'00:30':'01:30',started_ms:1000};
        for(const paused of [false,true]){
          window.receive({...base,language,timer:{...timer,paused}});
          assert(Math.abs(fraction()-(flow ? 0.5 : 0.75))<.01,mode+' progress');
          assert(fits()&&visible($('pauseResume'))&&visible($('finish'))&&
            visible($('complete'))===(mode!=='Break'),language+' '+mode+' overflow');
        }
      }
    }
    switchPage('rex');
    switchPage('today');
    switchPage('timer');
    window.receive({timerStyle:'ring'});
    assert(visible(ring)&&!visible($('bar')),'Dial did not return');
    send('barCheck');
  };
  window.addEventListener('resize',run);
  window.receive({timerStyle:'bar'});
  run();
})();
