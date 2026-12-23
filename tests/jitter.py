"""Exercise the compiled viewer on synthetic data, including head-only filtering."""
import os
from playwright.sync_api import sync_playwright
import numpy as np
from scipy.spatial.transform import Rotation


def delta(packets):
    r=Rotation.from_matrix(packets[:,:9].reshape(-1,3,3).astype(float))
    return np.rad2deg((r[1:]*r[:-1].inv()).magnitude())


with sync_playwright() as pw:
    browser=pw.chromium.launch(channel='msedge')
    page=browser.new_page(permissions=[])
    page.goto('http://127.0.0.1:'+os.environ['GHOLA_PORT'])
    page.wait_for_selector('#samples button:enabled')
    result=page.evaluate("""async()=>{
      const {sample,neutral}=await import('/generated/core.js')
      const {stabilizeClip}=await import('/generated/stabilize.js')
      const data=new Float32Array(await(await fetch('/motion.bin')).arrayBuffer())
      const size=data.length/241,copy=data.slice()
      stabilizeClip(copy,size)
      const poses=[]
      for(let i=0;i<copy.length;i+=size){
        poses.push(Array.from(copy.subarray(i,i+9)))
        for(let j=i+9;j<i+size;j++)if(copy[j]!==data[j])throw Error('Changed expression')
      }
      let max=0
      async function compare(packet,response){
        const base=new Float32Array(await response.arrayBuffer())
        if(base.length!==packet.length)throw Error('Packet length mismatch')
        for(let i=0;i<base.length;i++)max=Math.max(max,Math.abs(base[i]-packet[i]))
      }
      for(let i=1;i<=4;i++){
        await compare(await sample(i),await fetch('/sample/'+i))
        await compare(await sample(i,27),await fetch('/motion/'+i+'/27'))
        const {pair}=await(await fetch('/demo/'+i)).json()
        await compare(await neutral(pair[1]),await fetch('/shape',{method:'POST',body:new Float32Array(pair[1])}))
      }
      return {poses,max}
    }""")
    browser.close()
a=delta(np.fromfile('public/motion.bin','<f4').reshape(241,-1))
b=delta(np.asarray(result['poses']))
print('Max sample, motion and profile discrepancy',result['max'])
assert result['max']<1e-5
for window in [slice(0,40),slice(44,80)]:
    print('Rotation degrees median/p95',np.percentile(a[window],[50,95]),np.percentile(b[window],[50,95]))
assert np.median(b[:40])<np.median(a[:40])
assert np.median(b[44:80])>.85*np.median(a[44:80])
