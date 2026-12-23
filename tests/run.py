"""Launch the loopback test service and guarantee cleanup on assertion failures."""
from pathlib import Path
import os,sys,time,subprocess as sp,tempfile
from urllib.request import urlopen

os.environ['GHOLA_PORT']='19659'
def node(script):
    sp.run(['node','--experimental-strip-types',script],check=True)
def run(script):
    sp.run([sys.executable,'-B','-m',script],check=True)
def gate():
    with tempfile.TemporaryDirectory(dir='target') as folder:
        os.environ['NODE_V8_COVERAGE']=str(Path(folder).resolve())
        os.environ['GHOLA_COVERAGE']='1'
        node('assets.ts')
        node('tests/browser.ts')
        run('tests.benchmark')
        # The model compatibility probe may report a failed allocation.
        sp.run(['npm.cmd','run','probe'])
        run('test_precision')
        run('test_auto_ui')
        run('tests.gate')

with open('target/service.log','w') as log:
    server=sp.Popen([sys.executable,'-B','server.py'],stderr=log)
    try:
        for _ in range(60):
            if server.poll() is not None:raise RuntimeError('Check target/service.log')
            try:
                with urlopen('http://127.0.0.1:19659/',timeout=1):break
            except OSError:time.sleep(.5)
        else:raise TimeoutError('Service did not start')
        for test in sys.argv[1:]:
            if test=='gate':gate()
            else:run(test)
    finally:
        server.terminate()
        server.wait()
