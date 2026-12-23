"""Run with python -m tests.benchmark after npm run build."""
from time import perf_counter
import subprocess as sp
from pathlib import Path
import sys,os
# Extract only baseline modules into an ignored folder. No service is started.
dest=Path('target/reference')
dest.mkdir(exist_ok=True)
for name in sp.check_output(['git','ls-tree','--name-only','acbe013'],text=True).splitlines():
    if name in {'auto_fit.py','guidance.py','native.py','observations.py','precision.py','predict.py','projection.py','refine.py','server.py','metrics.py'}:
        (dest/name).write_bytes(sp.check_output(['git','show','acbe013:'+name]))
sys.path.insert(0,str(dest.resolve()))
os.environ['GHOLA_REFERENCE']='1'
import server as s
from server import cv2, np

clip=cv2.VideoCapture('public/pilot.mp4')
Path("target/frames").mkdir(exist_ok=True)
live=[]
motion=[]
expected=[]
mapping=s.live_map()
with Path('target/inputs.bin').open('wb') as dest:
    for i in range(241):
        ok, frame=clip.read()
        assert ok
        small=cv2.resize(frame,(640,360),interpolation=cv2.INTER_AREA)
        jpeg=cv2.imencode('.jpg',small,[cv2.IMWRITE_JPEG_QUALITY,94])[1]
        Path('target/frames/%s.jpg'%i).write_bytes(jpeg.tobytes())
        t=perf_counter()
        decoded=cv2.imdecode(jpeg,cv2.IMREAD_COLOR)
        t1=perf_counter()
        _,b,pose,gap=s.detect(s.tracker(),decoded,with_gap=True)
        t2=perf_counter()
        expr=b.astype('f')@mapping
        x=.32*(b[14]+b[15]-b[13]-b[16])
        y=.25*(b[11]+b[12]-b[17]-b[18])
        eye=cv2.Rodrigues(np.array([y,x,0.]))[0]
        eyes=np.stack([eye,eye])
        start=perf_counter()
        expected.append(s.motion(expr,pose,eyes))
        packet=expected[-1].tobytes()
        end=perf_counter()
        live.append([(end-t)*1000,(t1-t)*1000,(t2-t1)*1000,(end-t2)*1000])
        np.append(expected[-1],gap).astype('<f4').tofile('target/frames/%s.bin'%i)
        motion.append((end-start)*1000)
        np.concatenate([expr,np.zeros(9),pose.ravel(),eyes.ravel()]).astype('<f4').tofile(dest)
clip.release()
print('Fast live and NumPy motion ms p50/p95',np.percentile(live,[50,95],axis=0),np.percentile(motion,[50,95]),flush=True)
sp.run(['node','--experimental-strip-types','tests/replay.ts','--reference'],check=True)
actual=np.fromfile('target/outputs.bin','<f4').reshape(241,-1)
print('Maximum packet error',np.max(abs(actual-expected)))
np.testing.assert_allclose(actual,expected,atol=1e-6)
cached=np.fromfile('public/motion.bin','<f4').reshape(241,-1)
reference=np.vstack([np.fromfile('target/frames/%s.bin'%i,'<f4') for i in range(241)])
print('Prepared motion max error',np.max(abs(cached-reference)))
np.testing.assert_allclose(cached,reference,atol=1e-6)
# Also time the complete original entry point including dispatch and packet serialization.
process_times=[]
for i in range(241):
    jpeg=Path('target/frames/%s.jpg'%i).read_bytes()
    start=perf_counter()
    packet,gap=s.process(jpeg,'/track')
    process_times.append((perf_counter()-start)*1000)
    np.testing.assert_allclose(np.frombuffer(packet,'<f4'),reference[i,:-1],atol=1e-6)
print('Original process() ms p50/p95',np.percentile(process_times,[50,95]))
