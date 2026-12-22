import {createViewer} from './pilotMesh.js'
const dialog=document.querySelector('#pilotDialog'),root=document.querySelector('#sampleRoot').attachShadow({mode:'open'})
const $=id=>root.querySelector('#'+id)
let ready, film
async function load(){
 root.innerHTML=await (await fetch('/next/pilot.html')).text()
 film=$('film')
 $('exit').onclick=()=>dialog.close()
 const data=async file=>new Float32Array(await(await fetch('/'+file+'.bin')).arrayBuffer())
 const [viewer,base,motion]=await Promise.all([createViewer($('mesh')),data('neutral'),data('motion'),film.readyState>=2?null:new Promise((ok,no)=>{film.onloadeddata=ok;film.onerror=no})])
 viewer.set(base)
 const size=motion.length/241
 function draw(t){
  const i=Math.max(0,Math.min(240,Math.floor(t*24+.0001)))
  const frame=motion.subarray(i*size,(i+1)*size-1)
  frame.gap=motion[(i+1)*size-1]
  viewer.sample(frame)
  $('seek').value=i
  $('time').textContent='0:'+String(Math.floor(i/24)).padStart(2,'0')+' / 0:10'
 }
 function tick(_,meta){draw(meta.mediaTime);film.requestVideoFrameCallback(tick)}
 film.requestVideoFrameCallback(tick)
 film.onplay=()=>$('toggle').textContent='Pause'
 film.onpause=()=>$('toggle').textContent='Play'
 film.onseeked=()=>draw(film.currentTime)
 $('toggle').onclick=()=>film.paused?film.play():film.pause()
 $('restart').onclick=()=>{film.currentTime=0;film.play()}
 $('seek').oninput=()=>{film.pause();film.currentTime=Number($('seek').value)/24}
 $('toggle').disabled=$('restart').disabled=$('seek').disabled=false
 $('toggle').textContent='Play'
 draw(0)
}
document.querySelector('#pilot').onclick=async()=>{
 if(!document.querySelector('video').hidden||document.querySelector('#play').getAttribute('aria-pressed')==='true'){
  document.querySelector('#detail').textContent='Stop the camera or motion before opening the sample.'
  return
 }
 dialog.showModal()
 dialog.scrollTop=0
 if($('wire')?.getAttribute('aria-pressed')==='false')$('wire').click()
 try{await (ready??=load());if(dialog.open){film.currentTime=0;await film.play()}}
 catch(e){console.error(e);root.querySelector('p').textContent='The sample could not load. Exit and refresh to try again.'}
}
dialog.onclose=()=>film?.pause()
