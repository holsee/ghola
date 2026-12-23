"""Development coverage only. Setup and the application run without Python."""
from pathlib import Path
import os, time, subprocess as sp, shutil, struct
from urllib.request import urlopen,Request

os.environ['GHOLA_PORT']='19660'
os.environ['PATH']=str(Path('target/runtime').resolve())+os.pathsep+os.environ['PATH']
def node(script):
    sp.run(['node','--experimental-strip-types',script],check=True)
def compile_service():
    root=Path('target')/os.getenv('CARGO_BUILD_TARGET','')/'release'
    for name,flags in [('checks',['--test']),('covered',[])]:
        sp.check_call(['cargo','rustc','--release','--bin','studio','--features','native','--',*flags,'-C','instrument-coverage','--emit=link,obj=target/'+name+'.o','-Ccodegen-units=1'])
        shutil.copyfile(root/'studio.exe','target/'+name+'.exe')
    Path('target/checks.profraw').unlink(missing_ok=True)
    sp.run(['target/checks.exe'],check=True,env=dict(os.environ,LLVM_PROFILE_FILE='target/checks.profraw'))
def gate():
    folder='target/coverage'
    Path(folder).mkdir(exist_ok=True)
    for old in Path(folder).glob('*.json'):old.unlink()
    with open('target/service.log','w') as log:
        os.environ['NODE_V8_COVERAGE']=str(Path(folder).resolve())
        os.environ['GHOLA_COVERAGE']='1'
        node('bootstrap.ts')
        node('assets.ts')
        compile_service()
        for p in ['prepare','studio']:Path('target/'+p+'.profraw').unlink(missing_ok=True)
        sp.run(['target/covered.exe','prepare'],check=True,stderr=log,env=dict(os.environ,LLVM_PROFILE_FILE='target/prepare.profraw'))
        server=sp.Popen(['target/covered.exe','supervised'],stdin=sp.PIPE,stderr=log,env=dict(os.environ,LLVM_PROFILE_FILE='target/studio.profraw'))
        try:
            for _ in range(60):
                if server.poll() is not None:raise RuntimeError('Check target/service.log')
                try:
                    with urlopen('http://127.0.0.1:19660/',timeout=1):break
                except OSError:time.sleep(.5)
            else:raise TimeoutError('Service did not start')
            node('tests/browser.ts')
            node('tests/features.ts')
            folder_smoke=Path('target/smoke')
            folder_smoke.mkdir(exist_ok=True)
            jpg=Path('fixtures/0.jpg').read_bytes()
            (folder_smoke/'0.jpg').write_bytes(jpg)
            host='http://127.0.0.1:19660'
            with urlopen(Request(host+'/track',jpg,headers={'Origin':host})) as r:
                (folder_smoke/'0.bin').write_bytes(r.read()+struct.pack('<f',float(r.headers['X-Aperture'])))
            node('tests/player.ts')
            node('tests/gmr.ts')
        finally:
            server.communicate(b'quit\n',timeout=10)
            if server.returncode: raise RuntimeError('Studio failed during shutdown')
        node('tests/replay.ts')
        sp.run(['npm.cmd','run','probe'])
        sp.run([os.sys.executable,'-m','tests.gate'],check=True)
if __name__=='__main__':gate()
