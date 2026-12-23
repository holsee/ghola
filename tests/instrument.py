"""Collect native TS source locations from instrumented browser fixtures."""
from pathlib import Path
import os

def instrument(page):
    if not os.environ.get('GHOLA_COVERAGE'):
        return
    for path in Path('target/instrumented').glob('*.js'):
        page.route('**/generated/'+path.name,lambda route:route.fulfill(path=Path('target/instrumented',route.request.url.split('/')[-1]),content_type='text/javascript'))

def collect(page,name):
    if os.environ.get('GHOLA_COVERAGE'):
        result=page.evaluate('JSON.stringify(globalThis.__coverage__)')
        Path('target',name+'.json').write_text(result,encoding='utf8')
