"""Run with python -m tests.benchmark after npm run build."""
from time import perf_counter
import subprocess as sp
from pathlib import Path
import server as s
from server import cv2, np

clip=cv2.VideoCapture('public/pilot.mp4')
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
        t=perf_counter()
        _,b,pose,gap=s.detect(s.tracker(),cv2.imdecode(jpeg,cv2.IMREAD_COLOR),with_gap=True)
        expr=b.astype('f')@mapping
        x=.32*(b[14]+b[15]-b[13]-b[16])
        y=.25*(b[11]+b[12]-b[17]-b[18])
        eye=cv2.Rodrigues(np.array([y,x,0.]))[0]
        eyes=np.stack([eye,eye])
        start=perf_counter()
        expected.append(s.motion(expr,pose,eyes))
        end=perf_counter()
        live.append((end-t)*1000)
        motion.append((end-start)*1000)
        np.concatenate([expr,np.zeros(9),pose.ravel(),eyes.ravel()]).astype('<f4').tofile(dest)
clip.release()
print('Fast live and NumPy motion ms p50/p95',np.percentile(live,[50,95]),np.percentile(motion,[50,95]),flush=True)
sp.run(['node','--experimental-strip-types','tests/replay.ts'],check=True)
actual=np.fromfile('target/outputs.bin','<f4').reshape(241,-1)
print('Maximum packet error',np.max(abs(actual-expected)))
np.testing.assert_allclose(actual,expected,atol=1e-6)
