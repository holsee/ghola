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
    from tests.instrument import instrument, collect
    instrument(p)
    p.goto(base)
    p.click('#precision')
    assert p.evaluate('calls')==0
    p.click('#demo')
    p.wait_for_selector('#review')
    p.wait_for_timeout(500)
    p.screenshot(path='comparison.png')
    for id in ['onlyA','onlyB','both','save','keep','reopen','revert']:
        p.click('#'+id)
    assert p.inner_text('#mode')=='Instant'
    collect(p,'test_precision_first')
    p.reload()
    p.click('#precision')
    p.click('#restore')
    p.click('#forget')
    p.click('#discard')
    assert p.evaluate('localStorage.length')==0
    p.click('#precision')
    p.click('#begin')
    p.wait_for_selector('#retry')
    p.click('#retry')
    p.evaluate("mode='blank'")
    p.click('#begin')
    expect(p.locator('#feedback')).to_contain_text('Center one face')
    p.click('#cancel')
    assert not p.evaluate('mock.active')
    print('demo, keep, revert, reload, delete, rejection, blank, cancellation passed')
    p.evaluate("mode='stuck'")
    p.click('#precision')
    p.click('#begin')
    expect(p.locator('#step')).to_contain_text('2 / 12')
    def check(mode,text):
        p.evaluate('value=>window.mode=value',mode)
        expect(p.locator('#feedback')).to_contain_text(text,timeout=9000)
    check(0,'Turn to your left')
    check(12,'little further to your left')
    p.wait_for_timeout(350)
    p.screenshot(path='guidance.png')
    p.set_viewport_size({'width':375,'height':667})
    p.wait_for_timeout(250)
    assert p.evaluate('document.querySelector("dialog").scrollHeight<=document.querySelector("dialog").clientHeight')
    p.screenshot(path='guidance-phone.png')
    p.set_viewport_size({'width':1460,'height':904})
    check(1,'Hold still')
    check(0,'Turn to your left')
    assert p.get_attribute('#hold','aria-valuenow')=='0'
    check(1,'Hold still')
    check('blank','Center one face')
    assert not p.is_visible('#turn b') and p.get_attribute('#hold','aria-valuenow')=='0'
    # Keep a record of brief feedback even if it changes during a screenshot.
    p.evaluate("""() => {
      window.captures = 0
      const feedback = document.querySelector('#feedback')
      new MutationObserver(() => {
        if (feedback.textContent.includes('Captured')) window.captures++
      }).observe(feedback, {childList:true, subtree:true, characterData:true})
    }""")
    count = p.evaluate('captures')
    check(1,'Hold still')
    p.wait_for_timeout(290)
    p.screenshot(path='aligned.png')
    p.wait_for_function('n => captures > n', arg=count)
    check(0,'Turn to your right')
    check(2,'Hold still')
    expect(p.locator('progress')).to_have_attribute('value','3')
    check(0,'Lift your chin')
    check(13,'Lower your chin')
    check(3,'Hold still')
    expect(p.locator('progress')).to_have_attribute('value','4')
    check(0,'Lower your chin')
    check(4,'Hold still')
    p.evaluate("mode='follow'")
    for i in range(5,13):
        try:expect(p.locator('progress')).to_have_attribute('value',str(i),timeout=9000)
        except Exception:
            print('failure',i,p.inner_text('#feedback'),p.inner_text('#step'))
            raise
        print('step',i)
    assert not p.evaluate('mock.active')
    p.wait_for_selector('#review',timeout=120000)
    print(p.inner_text('#review'))
    p.click('#keep')
    assert p.inner_text('#mode')=='Precision'
    p.click('#camera')
    expect(p.locator('#status')).to_contain_text('Live')
    assert p.inner_text('#mode')=='Precision'
    p.click('#camera')
    assert not p.evaluate('mock.active')
    assert not errors
    collect(p,'test_precision')
    browser.close()
    print('PASS')
