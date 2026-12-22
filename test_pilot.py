"""Check sample playback and rasterized head using Edge with camera access blocked."""
import os
import cv2
import numpy as np
from playwright.sync_api import sync_playwright

base = 'http://127.0.0.1:' + os.getenv('GHOLA_PORT', '18658')
with sync_playwright() as pw:
    for software in (False, True):
        flags = ['--disable-background-networking', '--use-fake-device-for-media-stream']
        browser = pw.chromium.launch(channel='msedge', args=flags + (['--disable-webgl'] if software else []))
        page = browser.new_page(permissions=[], viewport=dict(width=1440, height=900))
        errors = []
        page.on('pageerror', lambda e: errors.append(str(e)))
        page.on('response', lambda r: errors.append(r.url) if r.status >= 400 else None)
        page.add_init_script("window.calls=0;navigator.mediaDevices.getUserMedia=()=>{calls++;throw Error('blocked')}")
        page.goto(base)
        page.click('#samples button:nth-child(2)')
        page.wait_for_timeout(500)
        mode = page.inner_text('#mode')
        page.click('#pilot')
        page.locator('#toggle:enabled').wait_for()
        film = page.locator('#film')
        film.evaluate('v=>new Promise(r=>{if(v.currentTime>.2)r();else v.ontimeupdate=()=>{if(v.currentTime>.2)r()}})')
        page.click('#toggle')
        assert film.evaluate('v=>v.paused')
        canvas = page.locator('#mesh canvas')
        assert (canvas.get_attribute('data-renderer') == 'software') == software

        def pixels():
            image = cv2.imdecode(np.frombuffer(canvas.screenshot(), np.uint8), 1).astype(float)
            blue = (image[:,:,0]-image[:,:,2] > 55).mean()
            assert blue > .07, blue
            return image

        start = pixels()
        page.locator('#seek').evaluate("(s)=>{s.value=81;s.dispatchEvent(new Event('input'))}")
        page.wait_for_timeout(500)
        assert abs(film.evaluate('v=>v.currentTime')-81/24) < .05
        turn = pixels()
        assert np.abs(turn-start).mean() > 2
        page.click('#pilotDialog #wire')
        assert np.abs(pixels()-turn).mean() > 1
        page.click('#restart')
        page.wait_for_timeout(550)
        assert film.evaluate('v=>!v.paused && v.currentTime>0 && v.currentTime<3')
        page.click('#exit')
        assert page.inner_text('#mode') == mode
        assert not errors and not page.evaluate('calls'), errors
        browser.close()
        print('Passed', 'software' if software else 'WebGL', mode)
