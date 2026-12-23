"""Compare both live Fast paths on identical synthetic JPEG inputs."""
import os, base64, subprocess, sys, time
from playwright.sync_api import sync_playwright
os.environ['GHOLA_REFERENCE']='1'
import server as s
from server import cv2, np

def compare(page):
    page.goto('http://127.0.0.1:'+os.environ['GHOLA_PORT'])
    page.wait_for_selector('#samples button:enabled')
    movie=cv2.VideoCapture('public/pilot.mp4')
    errors=[]
    times=[]
    for i in range(241):
        ok, frame=movie.read()
        assert ok
        small=cv2.resize(frame,(640,360),interpolation=cv2.INTER_AREA)
        jpeg=cv2.imencode('.jpg',small,[cv2.IMWRITE_JPEG_QUALITY,94])[1].tobytes()
        started=time.perf_counter()
        packet,gap=s.process(jpeg,'/track')
        baseline=(time.perf_counter()-started)*1000
        result=page.evaluate("""async text=>{
           const {fast}=await import('/generated/fast.js')
           const blob=new Blob([Uint8Array.from(atob(text),c=>c.charCodeAt(0))],{type:'image/jpeg'})
           const t=performance.now()
           const packet=await fast(blob,[])
           const elapsed=performance.now()-t
           const url=await new Promise(resolve=>{const r=new FileReader();r.onload=()=>resolve(r.result);r.readAsDataURL(new Blob([packet]))})
           return [url.split(',')[1],packet.gap,elapsed]
        }""",base64.b64encode(jpeg).decode())
        current=np.frombuffer(base64.b64decode(result[0]),'<f4')
        delta=current-np.frombuffer(packet,'<f4')
        errors.append([abs(delta[:9]).max(),abs(delta[9:27]).max(),np.sqrt(np.mean(delta[27:]**2))*1000,abs(result[1]-gap)])
        times.append([baseline,result[2]])
        if i==0:print('cold times and errors',times[0],errors[0],flush=True)
    print('live p50/p95 ms python, browser',np.percentile(times,[50,95],axis=0))
    print('max head, eye, expression RMS mm, aperture',np.max(errors,axis=0))
    assert np.isfinite(errors).all()
    assert (np.max(errors,axis=0)<[.002,.005,.02,.001]).all()

with sync_playwright() as pw:
    browser=pw.chromium.launch(channel='msedge')
    page=browser.new_page(permissions=[])
    page.on('pageerror',lambda e:print(e))
    compare(page)
    browser.close()
