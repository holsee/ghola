"""Black-box local service tests. Only synthetic GNM sample inputs are used."""
from urllib.request import Request,urlopen
from urllib.error import HTTPError
import time,os,cv2
import numpy as np
from pathlib import Path

base='http://127.0.0.1:'+(os.getenv('GHOLA_PORT') or os.getenv('GLOHA_PORT',os.getenv('FORMA_PORT','18658')))
def read(path,data=None,origin=base):
    req=Request(base+path,data,headers={'Origin':origin,'Content-Type':'image/jpeg'})
    with urlopen(req,timeout=30) as r:
        a=np.frombuffer(r.read(),'<f4')
        assert np.isfinite(a).all()
        return a

if __name__=='__main__':
    count=17821
    n=count*3
    groups=np.load('head.npz')['vertex_groups']
    def measures(v):
        eye=[v[groups[k]>.5].mean(0) for k in (14,15)]
        return np.array([np.linalg.norm(eye[0]-eye[1]),np.ptp(v[groups[36]>.5,0]),np.ptp(v[groups[5]>.5,0])])*1000
    vs=[]
    for i in range(1,5):
        blob=Path(f'public/image_{i:02}.jpg').read_bytes()
        t=time.perf_counter()
        data=read('/fit',blob)
        assert data.size==2*n+39
        assert np.allclose(data,read('/sample/'+str(i)),atol=1e-4)
        v=data[:n].reshape(-1,3)
        vs.append(v)
        print('portrait',i,'fit sec',round(time.perf_counter()-t,2),'eye spacing / nose region / upper lip mm',measures(v).round(2))
        tracked=read('/track',blob)
        assert tracked.size==n+27
        if i==1:
            direct=read('/regress',blob)
            assert np.allclose(direct,data[n+12:],atol=1e-4)
        print('live delta max mm',np.abs(tracked[27:]).max()*1000)
        a,b=[read(f'/motion/{i}/{k}') for k in (10,55)]
        assert len(a)==len(b)==n+27 and not np.allclose(a[27:],b[27:])
    diff=vs[0]-vs[1]
    rms=np.sqrt(np.mean((diff**2).sum(1)))*1000
    assert rms>1 and np.ptp([measures(v)[0] for v in vs])>1
    print('neutral vertex RMS distance 1 vs 2 mm',rms)
    blank=cv2.imencode('.jpg',np.zeros((160,160,3),np.uint8))[1].tobytes()
    for origin,code in [(base,422),('http://example.org',403)]:
        try:read('/fit',blank,origin)
        except HTTPError as e:assert e.code==code
        else:raise AssertionError('expected rejection')
    print('PASS')
