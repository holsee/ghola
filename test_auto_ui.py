"""Synthetic camera test, including a full JAX fit. Never uses a device."""
from playwright.sync_api import sync_playwright,expect
from pathlib import Path
import os,time
base='http://127.0.0.1:'+(os.getenv('GHOLA_PORT') or os.getenv('GLOHA_PORT',os.getenv('FORMA_PORT','18658')))
with sync_playwright() as pw:
    browser=pw.chromium.launch(channel='msedge',args=['--enable-unsafe-swiftshader'])
    p=browser.new_page(viewport={'width':1460,'height':904})
    p.set_default_timeout(12000)
    errors=[]
    p.on('pageerror',lambda e:(print(e),errors.append(str(e))))
    p.route('**/fixture/*',lambda r:r.fulfill(path=Path('fixtures')/r.request.url.split('/')[-1]))
    p.add_init_script("""
    window.calls=0;window.mode='deny';
    navigator.mediaDevices.getUserMedia=async()=>{
      calls++;
      if(mode==='deny')throw Error('denied');
      const canvas=document.createElement('canvas');
      canvas.width=384;canvas.height=480;
      const ctx=canvas.getContext('2d'),pics=[];
      for(const i of [...Array(12).keys(),"13_0","0_-34"]){
        let img=new Image();img.src='/fixture/'+i+'.jpg';await img.decode();pics.push(img)
      }
      window.mock=canvas.captureStream(20)
      const timer=setInterval(()=>{
        if(!mock.active)clearInterval(timer)
        ctx.fillRect(0,0,384,480)
        if(mode!=='blank')ctx.drawImage(pics[typeof mode==='number'?mode:mode==='stuck'?0:Math.min(11,document.querySelector('progress').value)],0,0)
      },45)
      return mock
    }
    """)
    import json
    from urllib.request import urlopen
    sample=json.load(urlopen(base+'/demo/3'))
    original=sample['pair'][1][4]
    sample['pair'][1][4]=original-2
    p.route('**/demo/3',lambda route:route.fulfill(json=sample))
    from tests.instrument import instrument, collect
    instrument(p)
    p.goto(base)
    p.evaluate("mode=0")
    p.click('#samples button:nth-child(3)')
    expect(p.locator('#mode')).to_have_text('Sample 03')
    p.click('#precision')
    p.click('#demo')
    p.click('#keep')
    def start(cancel=False,decline=False):
        p.evaluate("mode=0")
        p.click('#camera')
        p.click('#overlay')
        expect(p.locator('#freeze')).to_be_enabled()
        if cancel:
            p.click('#freeze')
            expect(p.locator('#freeze')).to_have_text('Resume')
            p.evaluate("mode='blank'")
            p.click('#freeze')
            expect(p.locator('#status')).to_contain_text('Looking for one face')
            p.evaluate("mode=0")
            expect(p.locator('#freeze')).to_be_enabled()
        p.screenshot(path='auto-entry.png')
        p.click('#auto')
        assert not p.evaluate('mock.active')
        p.evaluate("mode='blank'" if cancel else "mode='follow'")
        p.click('#autoBegin')
        if cancel:
            expect(p.locator('#feedback')).to_contain_text('Center one face')
            p.click('#cancel')
            assert not p.evaluate('mock.active')
            return
        for k in range(1,8):
            try:expect(p.locator('progress')).to_have_attribute('value',str(k),timeout=14000)
            except Exception:
                print(p.inner_text('#capture'))
                raise
        assert not p.evaluate('mock.active')
        p.wait_for_selector('#inspectFit')
        print(p.inner_text('#inspectFit'))
        if decline:
            assert not p.is_visible('#acceptFit')
            p.screenshot(path='auto-decline.png')
            p.click('#discardFit')
            assert p.inner_text('#mode')=='Precision'
            return
        p.screenshot(path='auto-review.png')
        p.select_option('#checkAngle',index=1)
        p.click('#inspectFit tbody button >> nth=0')
        p.set_viewport_size({'width':390,'height':820})
        p.screenshot(path='auto-phone.png')
        assert p.evaluate("document.querySelector('#inspectFit').scrollWidth<=document.querySelector('#inspectFit').clientWidth")
        p.set_viewport_size({'width':1460,'height':904})
    start(True)
    start()
    assert p.evaluate('localStorage.length')==0
    p.click('#inspectFit tbody button >> nth=1')
    p.click('#acceptFit')
    assert p.evaluate('localStorage.length')==0
    p.click('#saveFit')
    saved=p.evaluate("JSON.parse(localStorage.getItem('ghola.refined.1'))")
    assert set(saved)<=set(['mesh','lens','ranges','baseline'])
    p.click('#undoFit')
    assert p.inner_text('#mode')=='Precision'
    collect(p,'test_auto_ui_first')
    p.reload()
    p.evaluate('mode=0')
    p.click('#loadFit')
    p.click('#camera')
    with p.expect_response('**/overlay') as response:p.click('#overlay')
    assert response.value.ok and float(response.value.request.headers['x-lens'])==saved['lens']
    p.click('#camera')
    p.on('dialog',lambda d:d.accept())
    p.click('#deleteFit')
    assert p.evaluate('localStorage.length')==0
    sample['pair'][1][4]=original
    p.click('#samples button:nth-child(3)')
    expect(p.locator('#mode')).to_have_text('Sample 03')
    p.click('#precision')
    p.click('#demo')
    p.click('#keep')
    start(decline=True)
    assert p.evaluate('localStorage.length')==0
    assert not errors,errors
    collect(p,'test_auto_ui')
    browser.close()
    print('PASS')
